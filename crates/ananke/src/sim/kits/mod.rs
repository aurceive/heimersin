//! Наборы умений персонажей. Факты (кадры, множители, правила) — из gcsim; код свой.

pub mod anastasya;
pub mod danica;
pub mod odette;
pub mod yaemiko;

use std::collections::BTreeMap;

use super::action::{ActionInfo, Frames, frames_all};
use super::character::{Body, Kit};
use super::combat::{AttackPattern, Pos};
use super::geom::Point;
use super::types::{Action, AnimState, TargetRef, WeaponClass, st};
use super::{Sim, SimResult};

pub fn kit(key: &str) -> Option<&'static dyn Kit> {
    Some(match key {
        "danica" => &danica::Danica,
        "yaemiko" => &yaemiko::Yae,
        "odette" => &odette::Odette,
        "anastasya" => &anastasya::Anastasya,
        _ => return None,
    })
}

pub fn weapon_class(key: &str) -> Option<WeaponClass> {
    Some(match key {
        "danica" => WeaponClass::Claymore,
        "yaemiko" => WeaponClass::Catalyst,
        "odette" => WeaponClass::Sword,
        "anastasya" => WeaponClass::Bow,
        _ => return None,
    })
}

/// Создание персонажа: энергия, число ударов обычной атаки, созвездия талантов, состояние.
pub fn new_char(sim: &mut Sim, c: usize, params: &BTreeMap<String, i64>) -> SimResult<()> {
    let key = sim.chars[c].key.clone();
    match key.as_str() {
        "danica" => danica::new(sim, c, params),
        "yaemiko" => yaemiko::new(sim, c, params),
        "odette" => odette::new(sim, c, params),
        "anastasya" => anastasya::new(sim, c, params),
        _ => Err(format!("character {key} is not implemented yet")),
    }
}

pub(crate) fn body(key: &str) -> Body {
    match key {
        "odette" => Body::Girl,
        _ => Body::Lady,
    }
}

// --- кадры ---

/// Все действия после `n` кадров.
pub fn abil(n: i32) -> Frames {
    frames_all(n)
}

/// Обычная атака: всё через `n`, но прицел, навык, взрыв, рывок, прыжок и смена — с попадания.
pub fn normal_cancel(hitmark: i32, n: i32) -> Frames {
    let mut t = frames_all(n);
    for a in [Action::Aim, Action::Skill, Action::Burst, Action::Dash, Action::Jump, Action::Swap] {
        t[a as usize] = hitmark;
    }
    t
}

pub fn set(mut t: Frames, a: Action, n: i32) -> Frames {
    t[a as usize] = n;
    t
}

pub fn atk_spd_adjust(f: i32, atkspd: f64) -> i32 {
    let a = atkspd.min(0.6);
    f - (a.min(0.1 + (a - 0.1) / 2.0) * f as f64) as i32
}

/// Кадры обычной атаки: по текущему удару и скорости атаки на момент начала.
pub fn attack_info(sim: &Sim, c: usize, table: &[Frames], animation_length: i32, can_queue_after: i32) -> ActionInfo {
    let n = sim.chars[c].normal_counter as usize;
    let spd = sim.char_stat(c, st::ATKSPD);
    let t = table[n];
    ActionInfo::new((t, spd), |_, a, (t, spd)| atk_spd_adjust(t[a as usize], *spd), animation_length, can_queue_after, AnimState::NormalAttack)
}

pub fn abil_info(t: Frames, can_queue_after: i32, state: AnimState) -> ActionInfo {
    ActionInfo::from_table(t, t[Action::Invalid as usize], can_queue_after, state)
}

// --- формы атак ---

pub const PLAYER: Pos = Pos::Target(TargetRef::Player);

pub fn pt(x: f64, y: f64) -> Point {
    super::geom::pt(x, y)
}

impl Sim {
    pub fn circle_on_player(&self, offset: Option<Point>, r: f64) -> AttackPattern {
        self.combat.circle_on_target(PLAYER, offset, r)
    }
    pub fn box_on_player(&self, offset: Option<Point>, w: f64, h: f64) -> AttackPattern {
        self.combat.box_on_target(PLAYER, offset, w, h)
    }
    pub fn primary(&self) -> Pos {
        Pos::Target(self.combat.primary_target())
    }
    /// Множитель таланта по таблице (уровень — индекс).
    pub fn tal(&self, t: &[f64], lvl: i64) -> f64 {
        t[lvl as usize]
    }
}
