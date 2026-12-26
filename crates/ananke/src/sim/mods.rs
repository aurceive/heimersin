//! Модификаторы персонажей и врагов: статусы, прибавки к статам, к атаке, к перезарядке, бонусы
//! реакций, сопротивления и защита врагов. Ключ общий для всех видов: новый модификатор с тем же
//! ключом заменяет старый на его месте.

use super::Sim;
use super::combat::{AttackEvent, AttackInfo};
use super::data::{Canon, Data, Words};
use super::types::{Action, Element, Stats, TargetRef};
use crate::num::Num;

crate::fn_kind!(StatObj, StatFn, stat_fn, fn(sim: &Sim) -> Option<Stats>);
crate::fn_kind!(AttackObj, AttackFn, attack_fn, fn(sim: &Sim, atk: &AttackEvent, t: TargetRef) -> Option<Stats>);
crate::fn_kind!(CooldownObj, CooldownFn, cooldown_fn, fn(sim: &Sim, a: Action) -> f64);
crate::fn_kind!(AmountObj, AmountFn, amount_fn, fn(sim: &Sim) -> Num);
crate::fn_kind!(ReactObj, ReactFn, react_fn, fn(sim: &Sim, ai: &AttackInfo) -> Num);

#[derive(Clone)]
pub enum Kind {
    Status,
    /// `stat` — единственный стат, который меняет модификатор (`None` — любые).
    Stat { stat: Option<usize>, extra: bool, amount: StatFn },
    Attack(AttackFn),
    Cooldown(CooldownFn),
    DamageReduction(AmountFn),
    HealBonus(AmountFn),
    ReactBonus(ReactFn),
    Resist { ele: Element, value: f64 },
    Def { value: f64 },
}

#[derive(Clone)]
pub struct Mod {
    pub key: &'static str,
    /// Длительность; −1 — бессрочно.
    pub dur: i32,
    pub hitlag: bool,
    expiry: i32,
    extension: i32,
    pub kind: Kind,
}

impl Mod {
    pub fn new(key: &str, dur: i32, kind: Kind) -> Mod {
        Mod { key: super::event::name(key), dur, hitlag: false, expiry: 0, extension: 0, kind }
    }
    pub fn with_hitlag(key: &str, dur: i32, kind: Kind) -> Mod {
        Mod { hitlag: true, ..Mod::new(key, dur, kind) }
    }
    pub fn status(key: &str, dur: i32, hitlag: bool, f: i32) -> Mod {
        let mut m = Mod { hitlag, ..Mod::new(key, dur, Kind::Status) };
        m.expiry = if dur < 0 { -1 } else { f + dur };
        m
    }
    pub fn stat<D: Data>(key: &str, dur: i32, stat: Option<usize>, d: D, f: fn(&Sim, &D) -> Option<Stats>) -> Mod {
        Mod::new(key, dur, Kind::Stat { stat, extra: false, amount: stat_fn(d, f) })
    }
    /// Постоянная прибавка к статам.
    pub fn stat_const(key: &str, dur: i32, stat: Option<usize>, m: Stats) -> Mod {
        Mod::stat(key, dur, stat, m, |_, m| Some(*m))
    }
    pub fn attack<D: Data>(key: &str, dur: i32, d: D, f: fn(&Sim, &AttackEvent, TargetRef, &D) -> Option<Stats>) -> Mod {
        Mod::new(key, dur, Kind::Attack(attack_fn(d, f)))
    }
    pub fn react<D: Data>(key: &str, dur: i32, d: D, f: fn(&Sim, &AttackInfo, &D) -> Num) -> Mod {
        Mod::new(key, dur, Kind::ReactBonus(react_fn(d, f)))
    }
    pub fn hitlag(mut self) -> Mod {
        self.hitlag = true;
        self
    }
    pub fn expiry(&self) -> i32 {
        self.expiry + self.extension
    }
    /// Срок от текущего кадра (−1 остаётся бессрочным).
    pub fn set_expiry(&mut self, f: i32) {
        self.expiry = if self.dur == -1 { -1 } else { f + self.dur };
    }
    pub fn extend(&mut self, amt: i32) {
        self.extension += amt;
        if self.extension < 0 {
            self.extension = 0;
        }
    }
    /// Действует ли в кадре `f`.
    pub fn active(&self, f: i32) -> bool {
        self.expiry() > f || self.expiry() == -1
    }
}

/// Добавляет модификатор (срок уже выставлен); возвращает, заменил ли он действующий.
pub fn add(mods: &mut Vec<Mod>, m: Mod, f: i32) -> bool {
    match find(mods, m.key) {
        None => {
            mods.push(m);
            false
        }
        Some(i) => {
            let overwrote = mods[i].active(f);
            mods[i] = m;
            overwrote
        }
    }
}

/// Индекс последнего модификатора с ключом.
pub fn find(mods: &[Mod], key: &str) -> Option<usize> {
    mods.iter().rposition(|m| m.key == key)
}

/// Индекс и то, действует ли он (срок не раньше кадра `f`).
pub fn find_active(mods: &[Mod], key: &str, f: i32) -> Option<usize> {
    let i = find(mods, key)?;
    let e = mods[i].expiry();
    if e < f && e > -1 { None } else { Some(i) }
}

pub fn delete(mods: &mut Vec<Mod>, key: &str) {
    mods.retain(|m| m.key != key);
}

/// Продлевает модификаторы с учётом хитлага (заморозка цели или персонажа).
pub fn extend_hitlag(mods: &mut [Mod], ext: i32, f: i32) {
    for m in mods.iter_mut() {
        if m.hitlag && m.expiry() != -1 && m.expiry() > f {
            m.extend(ext);
        }
    }
}

impl Canon for Kind {
    fn canon(&self, w: &mut Words) {
        match self {
            Kind::Status => w.word(0),
            Kind::Stat { stat, extra, amount } => {
                w.word(1);
                stat.canon(w);
                extra.canon(w);
                amount.canon(w);
            }
            Kind::Attack(f) => {
                w.word(2);
                f.canon(w);
            }
            Kind::Cooldown(f) => {
                w.word(3);
                f.canon(w);
            }
            Kind::DamageReduction(f) => {
                w.word(4);
                f.canon(w);
            }
            Kind::HealBonus(f) => {
                w.word(5);
                f.canon(w);
            }
            Kind::ReactBonus(f) => {
                w.word(6);
                f.canon(w);
            }
            Kind::Resist { ele, value } => {
                w.word(7);
                ele.canon(w);
                value.canon(w);
            }
            Kind::Def { value } => {
                w.word(8);
                value.canon(w);
            }
        }
    }
}

crate::canon_struct!(Mod { key, dur, hitlag, extension, kind } time {} until { expiry });
