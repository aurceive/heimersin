//! Щиты на игроке: тот же тип на ту же цель заменяет старый; срок истёк — щит снимается.
//! The only damage to them comes from reactions that hurt the active character too.

use super::event::{Args, Ev};
use super::types::Element;
use super::Sim;
use crate::num::Num;

/// Тип щита (по нему щит заменяется); номера — как в gcsim.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShieldType {
    Crystallize = 0,
    NoelleSkill = 1,
    NoelleA1 = 2,
    ZhongliJadeShield = 3,
    DionaSkill = 4,
    BeidouThunderShield = 5,
    BeidouC1 = 6,
    XinyanSkill = 7,
    YanfeiC4 = 10,
    YunjinSkill = 12,
    ThomaSkill = 13,
    CandaceSkill = 14,
    LaylaSkill = 15,
    BaizhuBurst = 16,
    KiraraSkill = 17,
    TravelerHydroC4 = 18,
    SigewinneC2 = 19,
    LanyanShield = 20,
    CitlaliSkill = 21,
    DahliaBurst = 22,
    IneffaSkill = 23,
    ColumbinaC1 = 24,
    NicoleSkill = 25,
    ValeriySkill = 26,
    DanicaSkill = 27,
    Bell = 99,
}

#[derive(Debug, Clone)]
pub struct Shield {
    pub owner: usize,
    /// −1 — на активного персонажа, иначе индекс персонажа.
    pub target: i32,
    pub typ: ShieldType,
    pub name: &'static str,
    pub src: i32,
    pub ele: Element,
    pub hp: Num,
    /// What the mastery of the owner adds to the strength (crystallize).
    pub em_bonus: Num,
    pub expires: i32,
}

#[derive(Clone, Default)]
pub struct Shields {
    pub list: Vec<Shield>,
    /// Прибавки к прочности: ключ, срок (−1 — бессрочно), доля.
    pub bonus: Vec<(String, i32, f64)>,
}

impl Sim {
    pub fn add_shield(&mut self, s: Shield) {
        let l = &mut self.shields.list;
        match l.iter().rposition(|v| v.typ == s.typ && v.target == s.target) {
            Some(i) => {
                let old = std::mem::replace(&mut l[i], s.clone());
                self.emit(Ev::ShieldReplaced, &mut Args::Shield(&old));
            }
            None => l.push(s.clone()),
        }
        self.emit(Ev::Shielded, &mut Args::Shield(&s));
    }
    pub fn char_is_shielded(&self, c: usize) -> bool {
        let active = self.player.active;
        self.shields.list.iter().any(|v| (v.target == -1 && c == active) || v.target == c as i32)
    }
    pub fn has_shield(&self, typ: ShieldType) -> bool {
        self.shields.list.iter().any(|v| v.typ == typ)
    }
    pub fn add_shield_bonus(&mut self, key: &str, dur: i32, amount: f64) {
        let e = if dur < 0 { -1 } else { self.f + dur };
        let b = &mut self.shields.bonus;
        match b.iter().rposition(|m| m.0 == key) {
            Some(i) => b[i] = (key.to_string(), e, amount),
            None => b.push((key.to_string(), e, amount)),
        }
    }
    /// Every shield of the character takes the whole damage; what the best of them let through is left.
    pub(super) fn damage_shields(&mut self, c: usize, damage: Num, ele: Element) -> Num {
        let (f, active) = (self.f, self.player.active);
        let bonus: f64 = self.shields.bonus.iter().filter(|m| m.1 > f || m.1 == -1).map(|m| m.2).sum();
        let mut left = damage;
        for mut s in std::mem::take(&mut self.shields.list) {
            if s.target == -1 && c == active || s.target == c as i32 {
                let same = if ele == Element::Geo { 1.5 } else if ele == s.ele { 2.5 } else { 1.0 };
                let strength = same * (1.0 + bonus + s.em_bonus);
                left = left.min((damage - s.hp * strength).max(0.0));
                s.hp = (s.hp - damage / strength).max(0.0);
                if s.typ == ShieldType::ZhongliJadeShield {
                    super::kits::zhongli::shield_hit(self, s.owner, damage);
                }
            }
            self.shields.list.push(s);
        }
        self.shields_end(|s| s.hp <= 0.0);
        left
    }
    pub(super) fn shields_tick(&mut self) {
        let f = self.f;
        self.shields_end(|s| s.expires == f);
    }
    /// Takes away the shields that are over. What a character does at the end of a shield comes while it still counts.
    fn shields_end(&mut self, over: impl Fn(&Shield) -> bool) {
        if !self.shields.list.iter().any(&over) {
            return;
        }
        if let Some(s) = self.shields.list.iter().find(|s| over(s) && s.typ == ShieldType::NoelleSkill) {
            super::kits::noelle::shield_ends(self, s.owner);
        }
        let list = std::mem::take(&mut self.shields.list);
        let (broken, rest): (Vec<_>, Vec<_>) = list.into_iter().partition(over);
        self.shields.list = rest;
        for s in broken {
            self.emit(Ev::ShieldBreak, &mut Args::Shield(&s));
        }
    }
}

crate::canon_enum!(ShieldType);
crate::canon_struct!(Shield { owner, target, typ, name, ele, hp, em_bonus } time { src } until { expires });
impl crate::sim::data::Canon for Shields {
    fn canon(&self, w: &mut crate::sim::data::Words) {
        let Shields { list, bonus } = self;
        list.canon(w);
        crate::sim::data::canon_expiring(bonus, w);
    }
}
