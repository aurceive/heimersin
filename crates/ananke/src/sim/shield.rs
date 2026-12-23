//! Щиты на игроке: тот же тип на ту же цель заменяет старый; срок истёк — щит снимается.
//! Урон по игроку (и по щитам) этапу 1 не нужен.

use super::event::{Args, Ev};
use super::types::Element;
use super::Sim;

/// Тип щита (по нему щит заменяется); номера — как в gcsim.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShieldType {
    Crystallize = 0,
    IneffaSkill = 23,
    NicoleSkill = 25,
    ValeriySkill = 26,
    DanicaSkill = 27,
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
    pub hp: f64,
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
            Some(i) => l[i] = s.clone(),
            None => l.push(s.clone()),
        }
        self.emit(Ev::Shielded, &mut Args::Shield(&s));
    }
    pub fn char_is_shielded(&self, c: usize) -> bool {
        let active = self.player.active;
        self.shields.list.iter().any(|v| (v.target == -1 && c == active) || v.target == c as i32)
    }
    pub fn add_shield_bonus(&mut self, key: &str, dur: i32, amount: f64) {
        let e = if dur < 0 { -1 } else { self.f + dur };
        let b = &mut self.shields.bonus;
        match b.iter().rposition(|m| m.0 == key) {
            Some(i) => b[i] = (key.to_string(), e, amount),
            None => b.push((key.to_string(), e, amount)),
        }
    }
    pub(super) fn shields_tick(&mut self) {
        let f = self.f;
        let mut broken = Vec::new();
        self.shields.list.retain(|s| {
            if s.expires == f {
                broken.push(s.clone());
                false
            } else {
                true
            }
        });
        for s in broken {
            self.emit(Ev::ShieldBreak, &mut Args::Shield(&s));
        }
    }
}

crate::canon_enum!(ShieldType);
crate::canon_struct!(Shield { owner, target, typ, name, ele, hp } time { src } until { expires });
impl crate::sim::data::Canon for Shields {
    fn canon(&self, w: &mut crate::sim::data::Words) {
        let Shields { list, bonus } = self;
        list.canon(w);
        crate::sim::data::canon_expiring(bonus, w);
    }
}
