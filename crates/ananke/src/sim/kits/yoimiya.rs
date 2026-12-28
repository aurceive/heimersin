//! Yoimiya (pyro, bow): her skill turns normal attacks into blazing arrows; the burst marks an enemy that then explodes
//! from the hits of the others.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, normal_cancel, one_stat, pt, table};
use crate::num::num;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackInfo, AttackPattern, Pos, Snapshot, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, yoimiya as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Yoimiya;

#[derive(Clone, Default)]
struct State {
    a1: i32,
    /// The burst has yet to mark an enemy.
    marks: bool,
}

crate::canon_struct!(State { a1, marks });

const SKILL_KEY: &str = "yoimiyaskill";
const PARTICLE_ICD_KEY: &str = "yoimiya-particle-icd";
const A1_KEY: &str = "yoimiya-a1";
const BLAZE_KEY: &str = "aurous-blaze";
const BLAZE_ICD_KEY: &str = "aurous-blaze-icd";

const HITMARKS: [&[i32]; 5] = [&[15, 24], &[17], &[25], &[11, 26], &[17]];
const BURST_HITMARK: i32 = 75;

fn attack_frames() -> [Frames; 5] {
    [(24, 35), (17, 26), (25, 39), (26, 44), (17, 52)].map(|(h, all)| normal_cancel(h, all))
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 5;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.body = super::body("yoimiya");
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn arrow(sim: &Sim) -> AttackPattern {
    sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -0.5)), 0.1, 1.0)
}

fn a1_stacks(sim: &Sim, c: usize) -> i32 {
    if sim.status_active(c, A1_KEY) { sim.kit_state_ref::<State>(c).a1 } else { 0 }
}

fn a1(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if sim.chars[c].ascension < 1 || a.target.kind() != TargetKind::Enemy || sim.player.active != c || !sim.status_active(c, SKILL_KEY) {
        return;
    }
    let stacks = (a1_stacks(sim, c) + 1).min(10);
    st_of(sim, c).a1 = stacks;
    sim.add_mod(c, Mod::stat_const(A1_KEY, 180, Some(st::PYROP), one_stat(st::PYROP, stacks as f64 * 0.02)));
}

/// The others get a share of attack; hers grows with the stacks of A1.
fn a4(sim: &mut Sim, &c: &usize) {
    let bonus = 0.1 + a1_stacks(sim, c) as f64 * 0.01;
    for i in (0..sim.chars.len()).filter(|&i| i != c) {
        sim.add_mod(i, Mod::stat_const("yoimiya-a4", 900, Some(st::ATKP), one_stat(st::ATKP, bonus)).hitlag());
    }
}

fn c2(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    let hers = sim.chars[c].cons >= 2 && a.target.kind() == TargetKind::Enemy && a.atk.info.element == Element::Pyro;
    if hers && sim.crit_proc("yoimiya-c2", 1.0) {
        sim.add_mod(c, Mod::stat_const("yoimiya-c2", 360, Some(st::PYROP), one_stat(st::PYROP, 0.25)));
    }
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 120, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("yoimiya", 1.0, Element::Pyro, d);
    }
}

fn mark(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    let TargetRef::Enemy(e) = a.target else { return };
    if std::mem::take(&mut st_of(sim, c).marks) {
        let dur = if sim.chars[c].cons >= 1 { 840 } else { 600 };
        sim.enemy_add_status(e, BLAZE_KEY, dur, true);
    }
}

fn blaze(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Damage { target: TargetRef::Enemy(e), atk, .. } = a else { return };
    let (e, f) = (*e, sim.f);
    let counts = matches!(atk.info.attack_tag, tag::NORMAL | tag::EXTRA | tag::PLUNGE | tag::ELEMENTAL_ART | tag::ELEMENTAL_ART_HOLD | tag::ELEMENTAL_BURST);
    let enemy = &sim.combat.enemies[e];
    if !counts || atk.info.actor == c || !enemy.status_active(BLAZE_KEY, f) || enemy.status_active(BLAZE_ICD_KEY, f) {
        return;
    }
    let ai = rocket(c, "Aurous Blaze (Explode)", t::BURST_EXPLODE[sim.chars[c].talent_burst() as usize], 60.0);
    let ap = sim.combat.circle_on_target(Pos::Target(TargetRef::Enemy(e)), None, 3.0);
    sim.queue_attack(ai, ap, 0, 1, vec![cb(c, c2)]);
    sim.enemy_add_status(e, BLAZE_ICD_KEY, 120, true);
    if sim.chars[c].cons >= 4 {
        sim.reduce_action_cooldown(c, Action::Skill, 72);
    }
}

fn rocket(c: usize, abil: &str, mult: f64, poise: f64) -> AttackInfo {
    let mut ai = hit(c, abil, tag::ELEMENTAL_BURST, Element::Pyro, mult);
    ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = poise;
    ai
}

impl Kit for Yoimiya {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::CharacterSwap, "yoimiya-exit", c, |sim, a, &c| {
            if matches!(a, Args::Swap { prev, .. } if *prev == c) {
                sim.delete_mod(c, SKILL_KEY);
            }
        });
        sim.subscribe(Ev::EnemyDamage, "yoimiya-burst-check", c, blaze);
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let travel = p.get("travel").copied().unwrap_or(10) as i32;
        let n = sim.chars[c].normal_counter as usize;
        let lvl = sim.chars[c].talent_attack() as usize;
        let blazing = sim.status_active(c, SKILL_KEY);
        let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Physical, 0.0);
        ai.strike_type = StrikeType::Pierce;
        if blazing {
            ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        }
        let ap = arrow(sim);
        for (&h, mult) in HITMARKS[n].iter().zip(t::ATTACK[n]) {
            ai.mult = num(mult[lvl]);
            let energy = if blazing { cb(c, particles) } else { None };
            sim.queue_attack(ai.clone(), ap.clone(), h, h + travel, vec![energy, cb(c, a1), cb(c, c2)]);
        }
        if blazing && sim.chars[c].cons >= 6 && sim.roll("yoimiya-c6", 0.5) {
            ai.abil = format!("Kindling (C6) - N{n}");
            ai.element = Element::Pyro;
            ai.mult = num(t::ATTACK[n].iter().map(|m| m[lvl]).sum::<f64>() * 0.6);
            sim.queue_attack(ai, ap, 0, HITMARKS[n][0] + travel + 5, vec![cb(c, a1), cb(c, c2)]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], HITMARKS[n][HITMARKS[n].len() - 1]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn aimed(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let get = |k, d| p.get(k).copied().unwrap_or(d);
        let hold = get("hold", 1);
        let (h, len) = match hold {
            0 => (15, 26),
            1 => (86, 97),
            2 => (103, 114),
            3 => (121, 132),
            4 => (139, 150),
            h => return Err(format!("invalid hold param supplied, got {h}")),
        };
        let lvl = sim.chars[c].talent_attack() as usize;
        let mut ai = if hold == 0 {
            hit(c, "Aimed Shot", tag::EXTRA, Element::Physical, t::AIM[lvl])
        } else {
            hit(c, "Fully-Charged Aimed Shot", tag::EXTRA, Element::Pyro, t::FULLAIM[lvl])
        };
        ai.strike_type = StrikeType::Pierce;
        let mut kindling = ai.clone();
        ai.hit_weak_point = get("weakspot", 0) == 1;
        ai.hitlag_halt_frames = 7.2;
        ai.hitlag_factor = 0.01;
        ai.hitlag_on_headshot_only = true;
        ai.is_deployable = true;
        sim.queue_attack(ai, arrow(sim), h, h + get("travel", 10) as i32, vec![cb(c, c2)]);
        // under the skill there are no kindling arrows
        if !sim.status_active(c, SKILL_KEY) {
            kindling.icd_tag = icd::TAG_EXTRA_ATTACK;
            kindling.mult = num(t::AIM_EXTRA[lvl]);
            for i in 1..hold {
                kindling.abil = format!("Kindling Arrow {i}");
                let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.6);
                sim.queue_attack(kindling.clone(), ap, h, h + get("kindling_travel", 30) as i32, vec![cb(c, c2)]);
            }
        }
        Ok(abil_info(table(len, &[(Action::Dash, h), (Action::Jump, h)]), h, AnimState::Aim))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.add_status(c, SKILL_KEY, 611, true);
        sim.set_cd_with_delay(c, Action::Skill, 18 * 60, 11);
        use Action::*;
        Ok(abil_info(table(34, &[(Attack, 22), (Aim, 22), (Burst, 23), (Jump, 32), (Swap, 31)]), 22, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = rocket(c, "Aurous Blaze (Initial)", t::BURST[sim.chars[c].talent_burst() as usize], 220.0);
        ai.durability = 50.0;
        if sim.chars[c].ascension >= 4 {
            sim.add_task(c, a4, BURST_HITMARK);
        }
        let ap = sim.circle_on_player(None, 6.0);
        sim.queue_attack(ai, ap, 0, BURST_HITMARK, vec![cb(c, mark), cb(c, c2)]);
        sim.set_cd(c, Action::Burst, 15 * 60);
        sim.consume_energy(c, 5);
        st_of(sim, c).marks = true;
        use Action::*;
        Ok(abil_info(table(113, &[(Skill, 112), (Dash, 111), (Jump, 112), (Swap, 109)]), 109, AnimState::Burst))
    }

    /// The skill turns normal attacks into pyro ones and raises them.
    fn snapshot(&self, sim: &mut Sim, c: usize, ai: &mut AttackInfo) -> Snapshot {
        let s = sim.default_snapshot(c, ai);
        if ai.attack_tag == tag::NORMAL && sim.status_active(c, SKILL_KEY) {
            ai.element = Element::Pyro;
            ai.mult *= t::SKILL[sim.chars[c].talent_skill() as usize];
        }
        s
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 17 } else { 0 }
    }
}
