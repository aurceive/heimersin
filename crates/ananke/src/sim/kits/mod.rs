//! Наборы умений персонажей. Факты (кадры, множители, правила) — из gcsim; код свой.

pub mod alyosha;
pub mod anastasya;
pub mod columbina;
pub mod danica;
pub mod durin;
pub mod faruzan;
pub mod flins;
pub mod ineffa;
pub mod luminecryo;
pub mod mitya;
pub mod mizuki;
pub mod nicole;
pub mod odette;
pub mod prune;
pub mod sandrone;
pub mod sucrose;
pub mod valeriy;
pub mod varka;
pub mod yaemiko;

use crate::num::Real;
use std::collections::BTreeMap;

use super::action::{ActionInfo, Frames, frames_all};
use super::character::{Body, Kit};
use super::combat::{AttackPattern, Pos};
use super::geom::Point;
use super::types::{Action, AnimState, TargetRef, WeaponClass, st};
use super::{Sim, SimResult};

/// Все герои, которых умеет ананке.
pub const HEROES: [&str; 19] = [
    "anastasya", "yaemiko", "danica", "odette", "varka", "prune", "nicole", "durin", "flins", "ineffa", "columbina", "sucrose", "sandrone",
    "mitya", "valeriy", "yumemizukimizuki", "luminecryo", "faruzan", "alyosha",
];

pub fn kit(key: &str) -> Option<&'static dyn Kit> {
    Some(match key {
        "danica" => &danica::Danica,
        "yaemiko" => &yaemiko::Yae,
        "odette" => &odette::Odette,
        "anastasya" => &anastasya::Anastasya,
        "varka" => &varka::Varka,
        "prune" => &prune::Prune,
        "nicole" => &nicole::Nicole,
        "durin" => &durin::Durin,
        "flins" => &flins::Flins,
        "columbina" => &columbina::Columbina,
        "ineffa" => &ineffa::Ineffa,
        "sucrose" => &sucrose::Sucrose,
        "sandrone" => &sandrone::Sandrone,
        "mitya" => &mitya::Mitya,
        "yumemizukimizuki" => &mizuki::Mizuki,
        "faruzan" => &faruzan::Faruzan,
        "luminecryo" => &luminecryo::LumineCryo,
        "valeriy" => &valeriy::Valeriy,
        "alyosha" => &alyosha::Alyosha,
        _ => return None,
    })
}

pub fn weapon_class(key: &str) -> Option<WeaponClass> {
    Some(match key {
        "danica" | "varka" | "sandrone" => WeaponClass::Claymore,
        "yaemiko" | "prune" | "nicole" | "columbina" | "sucrose" | "mitya" | "yumemizukimizuki" => WeaponClass::Catalyst,
        "odette" | "durin" | "valeriy" | "luminecryo" => WeaponClass::Sword,
        "anastasya" | "faruzan" => WeaponClass::Bow,
        "flins" | "ineffa" | "alyosha" => WeaponClass::Spear,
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
        "varka" => varka::new(sim, c, params),
        "prune" => prune::new(sim, c, params),
        "nicole" => nicole::new(sim, c, params),
        "durin" => durin::new(sim, c, params),
        "flins" => flins::new(sim, c, params),
        "columbina" => columbina::new(sim, c, params),
        "ineffa" => ineffa::new(sim, c, params),
        "sucrose" => sucrose::new(sim, c, params),
        "sandrone" => sandrone::new(sim, c, params),
        "mitya" => mitya::new(sim, c, params),
        "yumemizukimizuki" => mizuki::new(sim, c, params),
        "faruzan" => faruzan::new(sim, c, params),
        "luminecryo" => luminecryo::new(sim, c, params),
        "valeriy" => valeriy::new(sim, c, params),
        "alyosha" => alyosha::new(sim, c, params),
        _ => Err(format!("character {key} is not implemented yet")),
    }
}

pub(crate) fn body(key: &str) -> Body {
    match key {
        "odette" | "columbina" | "ineffa" | "sucrose" | "sandrone" | "yumemizukimizuki" | "faruzan" | "luminecryo" => Body::Girl,
        "varka" | "flins" | "valeriy" => Body::Male,
        "prune" => Body::Loli,
        "durin" | "mitya" | "alyosha" => Body::Boy,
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
    let spd = sim.char_stat(c, st::ATKSPD).pin();
    let t = table[n];
    ActionInfo::new((t, spd), |_, a, (t, spd)| atk_spd_adjust(t[a as usize], *spd), animation_length, can_queue_after, AnimState::NormalAttack)
}

/// То же с замахом: он прибавляется уже после скорости атаки.
pub fn attack_info_windup(sim: &Sim, c: usize, table: &[Frames], hitmark: i32, windup: i32) -> ActionInfo {
    let n = sim.chars[c].normal_counter as usize;
    let spd = sim.char_stat(c, st::ATKSPD).pin();
    let t = table[n];
    ActionInfo::new(
        (t, spd, windup),
        |_, a, (t, spd, w)| atk_spd_adjust(t[a as usize], *spd) + w,
        t[Action::Invalid as usize] + windup,
        hitmark + windup,
        AnimState::NormalAttack,
    )
}

/// Кадры умения, сдвинутые на `offset`.
pub fn abil_info_offset(t: Frames, can_queue_after: i32, offset: i32, state: AnimState) -> ActionInfo {
    ActionInfo::new((t, offset), |_, a, (t, o)| t[a as usize] + o, t[Action::Invalid as usize] + offset, can_queue_after + offset, state)
}

/// Таблица: все действия через `n`, перечисленные — через свои кадры.
pub fn table(n: i32, v: &[(Action, i32)]) -> Frames {
    v.iter().fold(abil(n), |t, &(a, n)| set(t, a, n))
}

/// В ведьмином круге ли персонаж: по умолчанию — да.
pub fn hexerei(p: &BTreeMap<String, i64>) -> bool {
    p.get("hexerei").copied().unwrap_or(1) != 0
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
