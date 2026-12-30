//! Xingqiu (hydro, sword): rain swords strike along with normal attacks of the active character. As in
//! gcsim, A1 (rain swords heal the character when they run out) is left out.

use std::collections::BTreeMap;

use super::watcher::{Watcher, watch};
use super::{PLAYER, abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, queue_own_hit, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{CbFn, cb};
use crate::sim::data::At;
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, xingqiu as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Xingqiu;

#[derive(Clone, Default)]
struct State {
    swords: usize,
    /// The next wave restores energy (C6).
    regen: bool,
    orbital: bool,
    /// Wave whose energy has already been restored.
    c6_src: i32,
    c2_icd: i32,
}

crate::canon_struct!(State { swords, regen, orbital } time { c6_src } until { c2_icd });

const BURST_KEY: &str = "xingqiuburst";
const BURST_ICD_KEY: &str = "xingqiu-burst-icd";
const ORBITAL_KEY: &str = "xingqiu-orbital";
const PARTICLE_ICD_KEY: &str = "xingqiu-particle-icd";
const ATTACK_HITMARKS: [&[i32]; 5] = [&[10], &[13], &[9, 19], &[17], &[18, 39]];
const ATTACK_HALT: [f64; 5] = [0.03, 0.03, 0.06, 0.06, 0.1];

static RAIN: Watcher =
    Watcher { status: BURST_KEY, icd: Some(BURST_ICD_KEY), delay: "xingqiu-n0", every: 60, on_active: false, fire: sword_wave };

fn attack_frames() -> [Frames; 5] {
    let f = |hit, all, attack| set(normal_cancel(hit, all), Action::Attack, attack);
    [f(10, 35, 18), f(13, 29, 24), f(19, 35, 26), f(17, 33, 28), normal_cancel(39, 66)]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 80.0;
    ch.normal_hit_num = 5;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("xingqiu");
    ch.state = Box::new(State { c6_src: -1, ..Default::default() });
    Ok(())
}

fn particle_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 60, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("xingqiu", 5.0, Element::Hydro, d);
    })
}

/// Rain swords around the character wet whoever touches them.
fn orbital(sim: &mut Sim, c: usize, dur: i32, delay: i32) {
    if !std::mem::replace(&mut sim.kit_state::<State>(c).orbital, true) {
        sim.queue_char_task(c, c, |sim, &c| orbital_tick(sim, c), delay);
    }
    sim.add_status(c, ORBITAL_KEY, dur, true);
}

fn orbital_tick(sim: &mut Sim, c: usize) {
    if !sim.status_active(c, ORBITAL_KEY) {
        sim.kit_state::<State>(c).orbital = false;
        return;
    }
    sim.lives_by(Some(c), ORBITAL_KEY);
    sim.queue_char_task(c, c, |sim, &c| orbital_tick(sim, c), 135);
    let ap = sim.combat.circle_on_target(PLAYER, None, 1.2);
    sim.queue_attack(hit(c, "Xingqiu Orbital", tag::NONE, Element::Hydro, 0.0), ap, -1, 1, vec![]);
}

fn sword_wave(sim: &mut Sim, c: usize) {
    let mut ai = hit(c, "Guhua Sword: Raincutter", tag::ELEMENTAL_BURST, Element::Hydro, t::BURST[sim.chars[c].talent_burst() as usize]);
    ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
    ai.strike_type = StrikeType::Pierce;
    let snap = sim.snapshot(c, &mut ai);
    let cons = sim.chars[c].cons;
    let State { swords, regen, .. } = *sim.kit_state_ref::<State>(c);
    let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.5);
    for i in 0..swords {
        let c2 = (cons >= 2).then(|| {
            crate::sim::combat::cb_fn(c, |sim, a, &c| {
                let TargetRef::Enemy(e) = a.target else { return };
                if sim.f < sim.kit_state_ref::<State>(c).c2_icd {
                    return;
                }
                sim.kit_state::<State>(c).c2_icd = sim.f + 1;
                sim.add_task(e, |sim, &e| sim.enemy_add_resist_mod(e, "xingqiu-c2", 240, true, Element::Hydro, -0.15), 1);
            })
        });
        let c6 = (regen && i == 0).then(|| {
            crate::sim::combat::cb_fn((c, At(sim.f)), |sim, a, &(c, src)| {
                if a.target.kind() != TargetKind::Enemy || sim.kit_state_ref::<State>(c).c6_src == src.0 {
                    return;
                }
                sim.kit_state::<State>(c).c6_src = src.0;
                sim.add_energy(c, "xingqiu-c6", 3.0);
            })
        });
        sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap.clone(), 20, vec![c2, c6]);
    }
    let s = sim.kit_state::<State>(c);
    s.swords = match swords {
        2 => 3,
        3 if cons >= 6 => 5,
        _ => 2,
    };
    s.regen = s.swords == 5;
    sim.add_status(c, BURST_ICD_KEY, 60, true);
}

impl Kit for Xingqiu {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension >= 4 {
            sim.add_stat_mod(c, Mod::stat_const("xingqiu-a4", -1, Some(st::HYDROP), one_stat(st::HYDROP, 0.2)));
        }
        watch(sim, c, &RAIN);
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let lvl = sim.chars[c].talent_attack() as usize;
        for (i, &hit) in ATTACK_HITMARKS[n].iter().enumerate() {
            let ai = melee_hit(c, n, StrikeType::Slash, t::ATTACK[n][i][lvl], ATTACK_HALT[n]);
            let ap = match (n, i) {
                (0 | 1, _) => sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.8)), 1.5),
                (2, _) => sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.6)), 1.5),
                (3, _) | (4, 0) => sim.combat.box_on_target(PLAYER, None, 1.0, 2.0),
                _ => sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.8)), 2.0),
            };
            queue_own_hit(sim, c, ai, ap, hit, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], *ATTACK_HITMARKS[n].last().unwrap());
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_attack() as usize;
        for (i, hitmark) in [8, 20].into_iter().enumerate() {
            let mut ai = hit(c, "Charge", tag::EXTRA, Element::Physical, t::CA[i][lvl]);
            ai.icd_tag = icd::TAG_NORMAL_ATTACK;
            ai.strike_type = StrikeType::Slash;
            let ap = sim.combat.circle_on_target(PLAYER, None, 2.2);
            sim.queue_attack(ai, ap, hitmark, hitmark, vec![]);
        }
        use Action::*;
        Ok(abil_info(table(58, &[(Skill, 32), (Burst, 32), (Dash, 20), (Jump, 20), (Swap, 31)]), 20, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_skill() as usize;
        // C4: stronger under the burst
        let k = if sim.chars[c].cons >= 4 && sim.status_active(c, BURST_KEY) { 1.5 } else { 1.0 };
        for (i, hitmark) in [12, 31].into_iter().enumerate() {
            let mut ai = hit(c, format!("Guhua Sword: Fatal Rainscreen {i}"), tag::ELEMENTAL_ART, Element::Hydro, t::RAINSCREEN[i][lvl] * k);
            ai.strike_type = StrikeType::Slash;
            ai.hitlag_halt_frames = 1.2;
            ai.hitlag_factor = 0.01;
            ai.can_be_defense_halted = true;
            let ap = if i == 0 {
                sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.8)), 3.0)
            } else {
                sim.combat.box_on_target(PLAYER, Some(pt(0.0, -1.5)), 3.5, 4.5)
            };
            queue_own_hit(sim, c, ai, ap, hitmark, vec![particle_cb(c)]);
        }
        orbital(sim, c, 900, 43);
        sim.set_cd_with_delay(c, Action::Skill, 1260, 10);
        use Action::*;
        Ok(abil_info(table(67, &[(Skill, 65), (Dash, 31), (Jump, 34)]), 31, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let dur = if sim.chars[c].cons >= 2 { 1080 } else { 900 };
        sim.add_status(c, BURST_KEY, dur + 33, true);
        orbital(sim, c, dur, 18);
        let s = sim.kit_state::<State>(c);
        s.swords = 2;
        s.regen = false;
        sim.set_cd(c, Action::Burst, 1200);
        sim.consume_energy(c, 3);
        use Action::*;
        Ok(abil_info(table(40, &[(Attack, 33), (Skill, 33), (Dash, 33), (Jump, 33)]), 18, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 7 } else { 0 }
    }
}
