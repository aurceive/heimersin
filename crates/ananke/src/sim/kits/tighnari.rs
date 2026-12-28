//! Tighnari (dendro, bow): his skill makes the next three wreath arrows fast, and each of them bursts into four homing ones.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, normal_cancel, one_stat, pt, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackInfo, AttackPattern, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, tighnari as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Tighnari;

#[derive(Clone, Default)]
struct State {
    /// Fast wreath arrows left.
    arrows: i32,
}

crate::canon_struct!(State { arrows });

const FAST_KEY: &str = "vijnanasuffusion";
const PARTICLE_ICD_KEY: &str = "tighnari-particle-icd";
const C4_KEY: &str = "tighnari-c4";

const ATTACK_HITMARKS: [&[i32]; 4] = [&[14], &[12], &[13, 25], &[28]];
const WREATH_HITMARK: i32 = 175;

fn attack_frames() -> [Frames; 4] {
    [normal_cancel(14, 26), normal_cancel(12, 23), normal_cancel(25, 37), normal_cancel(28, 68)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 40.0;
    ch.normal_hit_num = 4;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("tighnari");
    ch.state = Box::new(State::default());
    Ok(())
}

fn arrow(sim: &Sim) -> AttackPattern {
    sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -0.5)), 0.1, 1.0)
}

fn aimed_hit(c: usize, abil: &str, ele: Element, mult: f64, p: &Params) -> AttackInfo {
    let mut ai = hit(c, abil, tag::EXTRA, ele, mult);
    ai.strike_type = StrikeType::Pierce;
    ai.hit_weak_point = p.get("weakspot") == Some(&1);
    ai.hitlag_halt_frames = 7.2;
    ai.hitlag_factor = 0.01;
    ai.hitlag_on_headshot_only = true;
    ai.is_deployable = true;
    ai
}

fn wreath(sim: &mut Sim, c: usize, p: &Params) -> ActionInfo {
    let get = |k, d| p.get(k).copied().unwrap_or(d) as i32;
    let mut skip = 0;
    if sim.status_active(c, FAST_KEY) {
        skip = 142;
        let s = sim.kit_state::<State>(c);
        s.arrows -= 1;
        if s.arrows == 0 {
            sim.delete_mod(c, FAST_KEY);
        }
    }
    if sim.chars[c].cons >= 6 {
        skip += 54;
    }
    let skip = skip.min(WREATH_HITMARK);
    let (h, lands) = (WREATH_HITMARK - skip, WREATH_HITMARK - skip + get("travel", 10));
    let mult = t::WREATH[sim.chars[c].talent_attack() as usize];
    let ai = aimed_hit(c, "Fully-Charged Aimed Shot (Wreath Arrow)", Element::Dendro, mult, p);
    let ap = arrow(sim);
    sim.queue_attack(ai, ap, h, lands, vec![]);
    if sim.chars[c].ascension >= 1 {
        sim.add_task(c, |sim, &c| sim.add_mod(c, Mod::stat_const("tighnari-a1", 240, Some(st::EM), one_stat(st::EM, 50.0))), h + 1);
    }
    sim.add_task((c, get("wreath", 35)), bloom, lands);
    ActionInfo::new(skip, |_, a, &skip| table(183, &[(Action::Dash, WREATH_HITMARK), (Action::Jump, WREATH_HITMARK)])[a as usize] - skip, 183 - skip, h, AnimState::Aim)
}

/// The arrow bursts into homing ones.
fn bloom(sim: &mut Sim, &(c, travel): &(usize, i32)) {
    let mut ai = hit(c, "Clusterbloom Arrow", tag::EXTRA, Element::Dendro, t::CLUSTERBLOOM[sim.chars[c].talent_attack() as usize]);
    ai.icd_tag = icd::TAG_EXTRA_ATTACK;
    ai.icd_group = icd::GROUP_TIGHNARI;
    ai.strike_type = StrikeType::Pierce;
    let snap = sim.snapshot(c, &mut ai);
    let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 1.0);
    for _ in 0..4 {
        sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap.clone(), travel, vec![]);
    }
    if sim.chars[c].cons >= 6 {
        let mut ai = hit(c, "Karma Adjudged From the Leaden Fruit", tag::EXTRA, Element::Dendro, 1.5);
        ai.strike_type = StrikeType::Pierce;
        sim.queue_attack_with_snap(ai, snap, ap, travel, vec![]);
    }
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 18, true);
        let n = if sim.roll("tighnari-particles", 0.5) { 4.0 } else { 3.0 };
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("tighnari", n, Element::Dendro, d);
    }
}

/// C2: dendro damage while an enemy stands in the field of the skill, and for six seconds after.
fn c2(sim: &mut Sim, (c, area): &(usize, AttackPattern)) {
    for i in (0..480).step_by(30) {
        let tick = |sim: &mut Sim, (c, area): &(usize, AttackPattern)| {
            if !sim.combat.enemies_within(area).is_empty() {
                sim.add_mod(*c, Mod::stat_const("tighnari-c2", 360, Some(st::DENDROP), one_stat(st::DENDROP, 0.2)));
            }
        };
        sim.add_task((*c, area.clone()), tick, i);
    }
}

fn c4(sim: &mut Sim, em: f64) {
    for i in 0..sim.chars.len() {
        sim.add_mod(i, Mod::stat_const(C4_KEY, 480, Some(st::EM), one_stat(st::EM, em)).hitlag());
    }
}

impl Kit for Tighnari {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension >= 4 {
            let m = Mod::attack("tighnari-a4", -1, c, |sim, a, _, &c| {
                matches!(a.info.attack_tag, tag::EXTRA | tag::ELEMENTAL_BURST).then(|| one_stat(st::DMGP, (sim.char_stat(c, st::EM) * 0.0006).min(0.6)))
            });
            sim.add_mod(c, m);
        }
        if sim.chars[c].cons >= 1 {
            sim.add_mod(c, Mod::attack("tighnari-c1", -1, (), |_, a, _, _| (a.info.attack_tag == tag::EXTRA).then(|| one_stat(st::CR, 0.15))));
        }
        if sim.chars[c].cons >= 4 {
            sim.subscribe(Ev::Burst, C4_KEY, c, |sim, _, &c| {
                if sim.player.active == c {
                    c4(sim, 60.0);
                }
            });
            for ev in [Ev::Burning, Ev::Bloom, Ev::LunarBloom, Ev::Quicken, Ev::Spread] {
                sim.subscribe(ev, "tighnari-c4-reaction", c, |sim, a, &c| {
                    let Args::Hit { target, atk } = a else { return };
                    if target.kind() == TargetKind::Enemy && atk.info.actor == c && atk.info.attack_tag == tag::ELEMENTAL_BURST {
                        c4(sim, 120.0);
                    }
                });
            }
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let travel = p.get("travel").copied().unwrap_or(10) as i32;
        let ap = arrow(sim);
        for (i, &h) in ATTACK_HITMARKS[n].iter().enumerate() {
            let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Physical, t::ATTACK[n][i][sim.chars[c].talent_attack() as usize]);
            ai.strike_type = StrikeType::Pierce;
            sim.queue_attack(ai, ap.clone(), h, h + travel, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n][ATTACK_HITMARKS[n].len() - 1]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn aimed(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_attack() as usize;
        let hold = if sim.status_active(c, FAST_KEY) { 2 } else { p.get("hold").copied().unwrap_or(1) };
        let (ai, h, len) = match hold {
            0 => (aimed_hit(c, "Aimed Shot", Element::Physical, t::AIM[lvl], p), 14, 23),
            1 => (aimed_hit(c, "Fully-Charged Aimed Shot", Element::Dendro, t::FULLAIM[lvl], p), 86, 94),
            2 => return Ok(wreath(sim, c, p)),
            h => return Err(format!("invalid hold param supplied, got {h}")),
        };
        let ap = arrow(sim);
        sim.queue_attack(ai, ap, h, h + p.get("travel").copied().unwrap_or(10) as i32, vec![]);
        Ok(abil_info(table(len, &[(Action::Dash, h), (Action::Jump, h)]), h, AnimState::Aim))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        const RELEASE: i32 = 15;
        let lands = RELEASE + p.get("travel").copied().unwrap_or(5) as i32;
        let ai = hit(c, "Vijnana-Phala Mine", tag::ELEMENTAL_ART, Element::Dendro, t::SKILL[sim.chars[c].talent_skill() as usize]);
        let area = sim.combat.circle_hit(PLAYER, sim.primary(), None, 6.0);
        sim.queue_attack(ai, area.clone(), RELEASE, lands, vec![cb(c, particles)]);
        sim.set_cd_with_delay(c, Action::Skill, 720, 13);
        let ready = |sim: &mut Sim, &c: &usize| {
            sim.add_status(c, FAST_KEY, 720, false);
            sim.kit_state::<State>(c).arrows = 3;
        };
        sim.add_task(c, ready, 13);
        if sim.chars[c].cons >= 2 {
            sim.queue_char_task(c, (c, area), c2, lands);
        }
        use Action::*;
        Ok(abil_info(table(30, &[(Attack, 20), (Aim, 20), (Burst, 22), (Dash, 23), (Jump, 23), (Swap, 21)]), 20, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        const RELEASE: i32 = 77;
        let travel = p.get("travel").copied().unwrap_or(0) as i32;
        let lvl = sim.chars[c].talent_burst() as usize;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 1.0);
        let shafts = [(112, 147), (117, 153), (120, 160), (121, 161), (126, 171), (128, 175)];
        let mut ai = hit(c, "Tanglevine Shaft", tag::ELEMENTAL_BURST, Element::Dendro, t::BURST[lvl]);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        ai.strike_type = StrikeType::Pierce;
        let second = AttackInfo { abil: "Secondary Tanglevine Shaft".into(), mult: crate::num::num(t::BURST_SECOND[lvl]), ..ai.clone() };
        for (h, _) in shafts {
            sim.queue_attack(ai.clone(), ap.clone(), RELEASE, h + travel, vec![]);
        }
        for (h, next) in shafts {
            sim.queue_attack(second.clone(), ap.clone(), h + travel, next + travel, vec![]);
        }
        sim.consume_energy(c, 7);
        sim.set_cd(c, Action::Burst, 720);
        use Action::*;
        Ok(abil_info(table(118, &[(Attack, 114), (Aim, 114), (Skill, 117), (Dash, 117), (Swap, 115)]), 114, AnimState::Burst))
    }
}
