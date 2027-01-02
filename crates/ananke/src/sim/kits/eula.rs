//! Eula (cryo, claymore): Grimheart, the brands it buys, and the Lightfall Sword that her hits charge. The defence
//! that Grimheart gives is left out. gcsim has no charged attack of hers.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, queue_own_hit, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{CbFn, cb};
use crate::sim::event::Ev;
use crate::sim::mods::Mod;
use crate::sim::tables::{eula as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Eula;

#[derive(Clone, Default)]
struct State {
    /// Stacks of Grimheart, while their status is on.
    grimheart: i32,
    /// Charge of the Lightfall Sword.
    charge: i32,
}

crate::canon_struct!(State { grimheart, charge });

const GRIMHEART_KEY: &str = "eula-grimheart-duration";
/// The Lightfall Sword takes charge.
const SWORD_KEY: &str = "eula-q";
const ATTACK_HITMARKS: [&[i32]; 5] = [&[30], &[19], &[25, 42], &[17], &[29, 56]];

fn attack_frames() -> [Frames; 5] {
    [normal_cancel(30, 34), normal_cancel(19, 36), normal_cancel(42, 56), normal_cancel(17, 44), normal_cancel(56, 105)]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 80.0;
    ch.normal_hit_num = 5;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("eula");
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn grimheart(sim: &Sim, c: usize) -> i32 {
    if sim.status_active(c, GRIMHEART_KEY) { sim.kit_state_ref::<State>(c).grimheart } else { 0 }
}

fn add_grimheart(sim: &mut Sim, c: usize) {
    st_of(sim, c).grimheart = (grimheart(sim, c) + 1).min(2);
    sim.add_status(c, GRIMHEART_KEY, 1080, true);
}

/// Her hits charge the sword, once in a tenth of a second; C6 sometimes doubles the charge.
fn charge_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        const ICD: &str = "eula-q-stack-icd";
        let counts = a.target.kind() == TargetKind::Enemy && sim.player.active == c && a.damage != 0.0;
        if !counts || sim.status_duration(SWORD_KEY) == 0 || sim.status_active(c, ICD) {
            return;
        }
        sim.add_status(c, ICD, 6, false);
        let twice = sim.chars[c].cons >= 6 && sim.roll("eula-c6", 0.5);
        st_of(sim, c).charge += if twice { 2 } else { 1 };
    })
}

/// The sword falls.
fn lightfall(sim: &mut Sim, c: usize) {
    const HITMARK: i32 = 35;
    let n = std::mem::take(&mut st_of(sim, c).charge).min(30);
    let l = sim.chars[c].talent_burst() as usize;
    let mult = t::BURST_EXPLODE_BASE[l] + t::BURST_EXPLODE_STACK[l] * f64::from(n);
    let mut ai = hit(c, "Glacial Illumination (Lightfall)", tag::ELEMENTAL_BURST, Element::Physical, mult);
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = 400.0;
    ai.durability = 50.0;
    let ap = sim.combat.circle_on_target(PLAYER, None, 6.5);
    sim.queue_attack(ai, ap, HITMARK, HITMARK, vec![]);
    sim.add_global_status(SWORD_KEY, 0);
}

/// The held skill: brands for Grimheart, and a small sword for two stacks.
fn icetide(sim: &mut Sim, c: usize) -> ActionInfo {
    use Action::*;
    const HITMARK: i32 = 49;
    let l = sim.chars[c].talent_skill() as usize;
    let mut ai = hit(c, "Icetide Vortex (Hold)", tag::ELEMENTAL_ART, Element::Cryo, t::SKILL_HOLD[l]);
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = 150.0;
    ai.hitlag_halt_frames = 0.12 * 60.0;
    ai.hitlag_factor = 0.01;
    ai.can_be_defense_halted = true;
    let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 1.0)), 5.5);
    sim.queue_attack(ai, ap, HITMARK, HITMARK, vec![particle_cb(c, true), charge_cb(c)]);
    let n = grimheart(sim, c);
    for h in [79, 92].into_iter().take(n as usize) {
        let mut ai = hit(c, "Icetide Vortex (Icewhirl)", tag::ELEMENTAL_ART, Element::Cryo, t::ICEWHIRL[l]);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        let weaken = cb((n, t::RES_RED[l]), |sim, a, &(n, v)| {
            if let TargetRef::Enemy(e) = a.target {
                sim.enemy_add_resist_mod(e, "eula-icewhirl-shred-cryo", 420 * n, true, Element::Cryo, -v);
                sim.enemy_add_resist_mod(e, "eula-icewhirl-shred-phys", 420 * n, true, Element::Physical, -v);
            }
        });
        let cbs = vec![weaken, charge_cb(c)];
        let ap = sim.combat.circle_on_target(PLAYER, None, 3.5);
        // hitlag holds back only the second one
        if h == 79 {
            sim.queue_attack(ai, ap, h, h, cbs);
        } else {
            queue_own_hit(sim, c, ai, ap, h, cbs);
        }
    }
    if n == 2 && sim.chars[c].ascension >= 1 {
        let small = |sim: &mut Sim, &c: &usize| {
            let mult = 0.5 * t::BURST_EXPLODE_BASE[sim.chars[c].talent_burst() as usize];
            let mut ai = hit(c, "Icetide (Lightfall)", tag::ELEMENTAL_BURST, Element::Physical, mult);
            ai.strike_type = StrikeType::Blunt;
            ai.poise_dmg = 180.0;
            let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 2.0)), 6.5);
            sim.queue_attack(ai, ap, 58, 58, vec![charge_cb(c)]);
        };
        sim.queue_char_task(c, c, small, HITMARK + 1);
    }
    if n > 0 && sim.chars[c].cons >= 1 {
        sim.add_mod(c, Mod::stat_const("eula-c1", 360 * (n + 1), Some(st::PHYP), one_stat(st::PHYP, 0.3)).hitlag());
    }
    st_of(sim, c).grimheart = 0;
    sim.delete_mod(c, GRIMHEART_KEY);
    let cd = if sim.chars[c].cons >= 2 { 240 } else { 600 };
    sim.set_cd_with_delay(c, Skill, cd, 46);
    abil_info(table(100, &[(Attack, 77), (Burst, 77), (Dash, 75), (Jump, 75), (Walk, 75)]), 75, AnimState::Skill)
}

fn particle_cb(c: usize, hold: bool) -> Option<CbFn> {
    cb((c, hold), |sim, a, &(c, hold)| {
        let (key, icd, n) = if hold { ("eula-hold-particle-icd", 30, 2.0) } else { ("eula-press-particle-icd", 18, 1.0) };
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, key) {
            return;
        }
        sim.add_status(c, key, icd, true);
        let n = if sim.roll("eula-particle", 0.5) { n + 1.0 } else { n };
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("eula", n, Element::Cryo, d);
    })
}

impl Kit for Eula {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::CharacterSwap, "eula-exit", c, |sim, _, &c| {
            if sim.status_duration(SWORD_KEY) > 0 {
                lightfall(sim, c);
            }
        });
        // C4: an enemy below half of its HP
        if sim.chars[c].cons >= 4 {
            let m = Mod::attack("eula-c4", -1, (), |sim, a, t, _| {
                let TargetRef::Enemy(e) = t else { return None };
                (a.info.abil.ends_with("(Lightfall)") && sim.enemy_hp_below(e, 0.5)).then(|| one_stat(st::DMGP, 0.25))
            });
            sim.add_mod(c, m);
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        const HALT: [&[f64]; 5] = [&[0.09], &[0.12], &[0.0, 0.09], &[0.09], &[0.0, 0.12]];
        let n = sim.chars[c].normal_counter as usize;
        for (i, &h) in ATTACK_HITMARKS[n].iter().enumerate() {
            let mut ai = melee_hit(c, n, StrikeType::Blunt, t::AUTO[n][i][sim.chars[c].talent_attack() as usize], HALT[n][i]);
            ai.poise_dmg = [101.2, 105.8, 65.55, 129.95, 68.21][n];
            ai.can_be_defense_halted = HALT[n][i] > 0.0;
            let ap = if n == 4 {
                sim.combat.box_on_target(PLAYER, Some(pt(0.0, 0.0)), 2.0, 3.0)
            } else {
                let y = if n < 3 { 0.5 } else { 0.0 };
                sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, y)), 2.0, if n == 2 { 360.0 } else { 270.0 })
            };
            queue_own_hit(sim, c, ai, ap, h, vec![charge_cb(c)]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], *ATTACK_HITMARKS[n].last().expect("a hit"));
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        if p.get("hold").copied().unwrap_or(0) != 0 {
            return Ok(icetide(sim, c));
        }
        const HITMARK: i32 = 20;
        let mut ai = hit(c, "Icetide Vortex", tag::ELEMENTAL_ART, Element::Cryo, t::SKILL_PRESS[sim.chars[c].talent_skill() as usize]);
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 120.0;
        ai.hitlag_halt_frames = 0.09 * 60.0;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        let stack = cb(c, |sim, a, &c| {
            const ICD: &str = "eula-grimheart-icd";
            if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, ICD) {
                sim.add_status(c, ICD, 18, true);
                add_grimheart(sim, c);
            }
        });
        let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 1.0)), 3.5);
        sim.queue_attack(ai, ap, HITMARK, HITMARK, vec![stack, particle_cb(c, false), charge_cb(c)]);
        sim.set_cd_with_delay(c, Skill, 240, 16);
        Ok(abil_info(table(48, &[(Attack, 31), (Burst, 31), (Dash, 29), (Jump, 30), (Swap, 29)]), 29, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        const HITMARK: i32 = 100;
        /// The sword takes charge from here on, and falls here.
        const LIT: i32 = 117;
        const FALLS: i32 = 565;
        st_of(sim, c).charge = if sim.chars[c].cons >= 6 { 5 } else { 0 };
        let mut ai = hit(c, "Glacial Illumination (Initial)", tag::ELEMENTAL_BURST, Element::Cryo, t::BURST_INITIAL[sim.chars[c].talent_burst() as usize]);
        ai.strike_type = StrikeType::Blunt;
        ai.durability = 50.0;
        let ap = sim.combat.circle_on_target(PLAYER, None, 8.0);
        sim.queue_attack(ai, ap, HITMARK, HITMARK, vec![]);
        if sim.chars[c].ascension >= 4 {
            add_grimheart(sim, c);
            sim.reset_action_cooldown(c, Skill);
        }
        sim.add_task((), |sim, _| sim.add_global_status(SWORD_KEY, FALLS - LIT + 1), LIT);
        let falls = |sim: &mut Sim, &c: &usize| {
            if sim.status_duration(SWORD_KEY) > 0 {
                lightfall(sim, c);
            }
        };
        sim.add_task(c, falls, FALLS);
        sim.consume_energy(c, 107);
        sim.set_cd_with_delay(c, Burst, 1200, 97);
        Ok(abil_info(table(123, &[(Attack, 120), (Dash, 122), (Jump, 121), (Walk, 117), (Swap, 120)]), 117, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 22 } else { 0 }
    }
}
