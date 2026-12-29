//! Bennett (pyro, sword): the burst field heals the character standing in it below 70% HP and raises the attack
//! above that (with C1 always).

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, queue_own_hit, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::num::Num;
use crate::sim::combat::{CbFn, cb};
use crate::sim::mods::Mod;
use crate::sim::tables::{bennett as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, WeaponClass, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Bennett;

const FIELD_KEY: &str = "bennett-field";
const FIELD_DUR: i32 = 126;
const BURST_START: i32 = 34;
const PRESS_ICD_KEY: &str = "bennett-press-particle-icd";
const HOLD_ICD_KEY: &str = "bennett-hold-particle-icd";
const ATTACK_HITMARKS: [i32; 5] = [13, 9, 13, 25, 24];
const ATTACK_HALT: [f64; 5] = [0.03, 0.03, 0.06, 0.09, 0.12];
const HOLD_HITMARKS: [[i32; 2]; 2] = [[45, 57], [112, 121]];

fn attack_frames() -> [Frames; 5] {
    let f = |hit, all, attack| set(normal_cancel(hit, all), Action::Attack, attack);
    [f(13, 33, 20), f(9, 27, 17), f(13, 46, 37), f(25, 48, 44), normal_cancel(24, 60)]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 5;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.particle_delay = 80;
    ch.body = super::body("bennett");
    Ok(())
}

fn particle_cb(c: usize, hold: bool) -> Option<CbFn> {
    cb((c, hold), |sim, a, &(c, hold)| {
        let (key, dur) = if hold { (HOLD_ICD_KEY, 90) } else { (PRESS_ICD_KEY, 18) };
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, key) {
            return;
        }
        sim.add_status(c, key, dur, true);
        let n = if hold || sim.roll("bennett-particle", 0.25) { 3.0 } else { 2.0 };
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("bennett", n, Element::Pyro, d);
    })
}

/// Skill cooldown: −20 % from A1, half in the field from A4.
fn skill_cd(sim: &Sim, c: usize, cd: i32) -> i32 {
    let asc = sim.chars[c].ascension;
    let cd = if asc < 1 { cd } else { (cd as f64 * 0.8) as i32 };
    if asc < 4 || !sim.status_active(c, FIELD_KEY) { cd } else { (cd as f64 * 0.5) as i32 }
}

fn field_tick(sim: &mut Sim, c: usize, heals: bool, healing: Num) {
    let cons = sim.chars[c].cons;
    let share = t::BURSTATK[sim.chars[c].talent_burst() as usize] + if cons >= 1 { 0.2 } else { 0.0 };
    let mut m = one_stat(st::ATK, share * sim.char_stat(c, st::BASE_ATK));
    if cons >= 6 {
        m[st::PYROP] = crate::num::num(0.15);
    }
    sim.self_infusion(Element::Pyro, 25.0, FIELD_DUR);
    let a = sim.player.active;
    if heals && sim.hp_ratio(a) < 0.7 {
        let lvl = sim.chars[c].talent_burst() as usize;
        let hp = sim.char_max_hp(c) * t::BURSTHPP[lvl] + t::BURSTHP[lvl];
        sim.heal_with(c, a, hp, healing);
    }
    if sim.hp_ratio(a) <= if cons >= 1 { 0.0 } else { 0.7 } {
        return;
    }
    if cons >= 6 && matches!(sim.chars[a].weapon.class, WeaponClass::Claymore | WeaponClass::Spear | WeaponClass::Sword) {
        sim.infuse_weapon(a, "bennett-fire-weapon", Element::Pyro, FIELD_DUR, &[tag::NORMAL, tag::EXTRA, tag::PLUNGE]);
    }
    let mut buff = Mod::stat_const(FIELD_KEY, FIELD_DUR, None, m).hitlag();
    if let crate::sim::mods::Kind::Stat { extra, .. } = &mut buff.kind {
        *extra = true;
    }
    sim.add_stat_mod(a, buff);
}

fn skill_hold(sim: &mut Sim, c: usize, level: usize, c4: bool) -> ActionInfo {
    let lvl = sim.chars[c].talent_skill() as usize;
    let mut ai = hit(c, format!("Passion Overload (Level {level})"), tag::ELEMENTAL_ART, Element::Pyro, 0.0);
    ai.strike_type = StrikeType::Slash;
    ai.hitlag_factor = 0.01;
    ai.can_be_defense_halted = true;
    for i in 0..2 {
        let mut ax = ai.clone();
        ax.mult = crate::num::num(t::SKILL_HOLD[level - 1][i][lvl]);
        ax.hitlag_halt_frames = 5.4;
        let ap = if i == 0 {
            sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.5)), 2.5)
        } else {
            sim.combat.box_on_target(PLAYER, None, 3.0, 3.0)
        };
        queue_own_hit(sim, c, ax, ap, HOLD_HITMARKS[level - 1][i], vec![particle_cb(c, true)]);
    }
    if level == 2 {
        ai.strike_type = StrikeType::Default;
        ai.mult = crate::num::num(t::EXPLOSION[lvl]);
        let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 1.0)), 3.5);
        sim.queue_attack(ai.clone(), ap, 166, 166, vec![particle_cb(c, true)]);
    } else if c4 {
        ai.mult = crate::num::num(t::SKILL_HOLD[0][1][lvl] * 1.35);
        ai.abil = "Passion Overload (C4)".into();
        ai.hitlag_halt_frames = 7.2;
        let ap = sim.combat.box_on_target(PLAYER, Some(pt(0.0, -1.0)), 3.0, 4.0);
        sim.queue_attack(ai, ap, 94, 94, vec![particle_cb(c, true)]);
    }
    use Action::*;
    // A4: no launch inside the field
    let grounded = sim.chars[c].ascension >= 4 && sim.status_active(c, FIELD_KEY);
    let f = match (level, c4) {
        (1, false) => table(98, &[(Burst, 97), (Dash, 65), (Jump, 66), (Swap, 96)]),
        (1, true) => table(107, &[(Dash, 95), (Jump, 95), (Swap, 106)]),
        _ if grounded => table(175, &[(Dash, 171), (Jump, 174), (Swap, 175)]),
        _ => table(343, &[(Skill, 339), (Burst, 339), (Dash, 231), (Jump, 340), (Swap, 337)]),
    };
    let (cd, delay) = if level == 1 { (450, 43) } else { (600, 110) };
    let cd = skill_cd(sim, c, cd);
    sim.set_cd_with_delay(c, Skill, cd, delay);
    abil_info(f, f[Dash as usize], AnimState::Skill)
}

impl Kit for Bennett {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].cons >= 2 {
            let m = Mod::stat("bennett-c2", -1, Some(st::ER), c, |sim, &c| (sim.hp_ratio(c) < 0.7).then(|| one_stat(st::ER, 0.3)));
            sim.add_stat_mod(c, m);
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let ai = melee_hit(c, n, StrikeType::Slash, t::ATTACK[n][sim.chars[c].talent_attack() as usize], ATTACK_HALT[n]);
        let at = |y| Some(pt(0.0, y));
        let ap = match n {
            0 | 1 => sim.combat.circle_on_target(PLAYER, at(0.8), 1.2),
            2 => sim.combat.circle_on_target_fan(PLAYER, at(0.6), 2.0, 30.0),
            3 => sim.combat.box_on_target(PLAYER, at(0.3), 1.0, 3.5),
            _ => sim.combat.circle_on_target(PLAYER, at(0.8), 2.0),
        };
        let hit = ATTACK_HITMARKS[n];
        sim.queue_attack(ai, ap, hit, hit, vec![]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], hit);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_attack() as usize;
        for (i, hitmark) in [10, 21].into_iter().enumerate() {
            let mut ai = hit(c, format!("Charge {i}"), tag::EXTRA, Element::Physical, t::CHARGE[i][lvl]);
            ai.icd_tag = icd::TAG_NORMAL_ATTACK;
            ai.strike_type = StrikeType::Slash;
            let ap = sim.combat.circle_on_target(PLAYER, None, 2.2);
            sim.queue_attack(ai, ap, hitmark, hitmark, vec![]);
        }
        use Action::*;
        Ok(abil_info(table(55, &[(Skill, 41), (Burst, 41), (Dash, 21), (Jump, 21), (Swap, 44)]), 21, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let get = |k| p.get(k).copied().unwrap_or(0);
        if get("hold_c4") == 1 && sim.chars[c].cons >= 4 {
            return Ok(skill_hold(sim, c, 1, true));
        }
        if let level @ 1..=2 = get("hold") {
            return Ok(skill_hold(sim, c, level as usize, false));
        }
        let lvl = sim.chars[c].talent_skill() as usize;
        let mut ai = hit(c, "Passion Overload (Press)", tag::ELEMENTAL_ART, Element::Pyro, t::SKILL[lvl]);
        ai.strike_type = StrikeType::Slash;
        ai.durability = 50.0;
        ai.hitlag_halt_frames = 5.4;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        let ap = sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, 0.8)), 2.5, 270.0);
        sim.queue_attack(ai, ap, 16, 16, vec![particle_cb(c, false)]);
        let cd = skill_cd(sim, c, 300);
        sim.set_cd_with_delay(c, Action::Skill, cd, 14);
        use Action::*;
        Ok(abil_info(table(42, &[(Dash, 22), (Jump, 23), (Swap, 41)]), 22, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.add_global_status("bennettburst", 720 + BURST_START);
        let lvl = sim.chars[c].talent_burst() as usize;
        let mut ai = hit(c, "Fantastic Voyage", tag::ELEMENTAL_BURST, Element::Pyro, t::BURST[lvl]);
        ai.durability = 50.0;
        let area = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.5)), 6.0);
        sim.queue_attack(ai, area.clone(), 37, 37, vec![]);
        let healing = sim.char_stat(c, st::HEAL);
        for i in 0..=12 {
            sim.add_task(
                (c, area.clone(), i > 0, healing),
                |sim, (c, area, heals, healing)| {
                    if sim.combat.player.within(area) {
                        field_tick(sim, *c, *heals, *healing);
                    }
                },
                i * 60 + BURST_START,
            );
        }
        sim.consume_energy(c, 36);
        sim.set_cd_with_delay(c, Action::Burst, 900, BURST_START);
        use Action::*;
        Ok(abil_info(table(53, &[(Dash, 49), (Jump, 50), (Swap, 51)]), 49, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 7 } else { 0 }
    }
}
