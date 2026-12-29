//! Yelan (hydro, bow): her burst throws dice along with normal attacks of the active character and strengthens their hits
//! the longer it lasts. Everything of hers grows with her max HP.

use std::collections::BTreeMap;

use super::watcher::{Watcher, watch};
use super::{PLAYER, abil_info, attack_info, hit, normal_cancel, one_stat, pt, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackInfo, AttackPattern, cb};
use crate::sim::data::At;
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, yelan as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Yelan;

#[derive(Clone, Default)]
struct State {
    /// The next charged shot is a Breakthrough Barb.
    breakthrough: bool,
    /// Frames a die of the burst flies.
    travel: i32,
    c2_icd: i32,
    /// Enemies marked while C4 lasts.
    c4: i32,
    /// Barbs shot under C6.
    c6: i32,
}

crate::canon_struct!(State { breakthrough, travel, c4, c6 } time {} until { c2_icd });

const BURST_KEY: &str = "yelanburst";
const BURST_ICD_KEY: &str = "yelanburstICD";
const PARTICLE_ICD_KEY: &str = "yelan-particle-icd";
const C4_KEY: &str = "yelan-c4-stacks";
const C6_KEY: &str = "yelan-c6";
const ATTACK_HITMARKS: [&[i32]; 4] = [&[13], &[13], &[18], &[15, 29]];
const SKILL_HITMARK: i32 = 35;
const BURST_HITMARK: i32 = 76;
const BARB_HITMARK: i32 = 32;
const BARB: &str = "Breakthrough Barb";

static DICE: Watcher = Watcher { status: BURST_KEY, icd: Some(BURST_ICD_KEY), delay: "yelan-n0", every: 60, on_active: false, fire: wave };

fn attack_frames() -> [Frames; 4] {
    [normal_cancel(13, 15), normal_cancel(13, 21), normal_cancel(18, 38), normal_cancel(29, 67)]
}

pub fn new(sim: &mut Sim, c: usize, p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 70.0;
    ch.normal_hit_num = 4;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("yelan");
    let breakthrough = p.get("breakthrough").is_none_or(|&x| x > 0);
    ch.state = Box::new(State { breakthrough, travel: 20, ..Default::default() });
    if sim.chars[c].cons >= 1 {
        sim.set_num_charges(c, Action::Skill, 2);
    }
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

/// A piercing hydro hit that takes a share of her max HP.
fn hp_hit(sim: &mut Sim, c: usize, abil: &str, attack_tag: u8, share: f64) -> AttackInfo {
    let mut ai = hit(c, abil, attack_tag, Element::Hydro, 0.0);
    ai.strike_type = StrikeType::Pierce;
    ai.flat_dmg = sim.char_max_hp(c) * share;
    ai
}

fn at_primary(sim: &Sim, r: f64) -> AttackPattern {
    sim.combat.circle_hit(PLAYER, sim.primary(), None, r)
}

fn wave(sim: &mut Sim, c: usize) {
    throw(sim, c);
    sim.add_status(c, BURST_ICD_KEY, 60, true);
}

/// Exquisite Throw: three dice, and one more with C2.
fn throw(sim: &mut Sim, c: usize) {
    let mut ai = hp_hit(sim, c, "Exquisite Throw", tag::ELEMENTAL_BURST, t::BURST_DICE[sim.chars[c].talent_burst() as usize]);
    ai.icd_tag = icd::TAG_YELAN_BURST;
    ai.icd_group = icd::GROUP_YELAN_BURST;
    let snap = sim.snapshot(c, &mut ai);
    let ap = at_primary(sim, 0.5);
    let travel = st_of(sim, c).travel;
    for i in 0..3 {
        sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap.clone(), travel + i * 6, vec![]);
    }
    if sim.chars[c].cons >= 2 && st_of(sim, c).c2_icd <= sim.f {
        st_of(sim, c).c2_icd = sim.f + 108;
        let ai = hp_hit(sim, c, "Exquisite Throw (C2)", tag::ELEMENTAL_BURST, 0.14);
        sim.queue_attack(ai, ap, 0, 17, vec![]);
    }
}

/// The end of the lifeline: marks the enemies on its way and hits every one of them a frame later.
fn lifeline(sim: &mut Sim, c: usize, ai: &AttackInfo, marked: usize) {
    let n = marked.min(sim.combat.enemies.len());
    for e in 0..n {
        let particles = cb(c, |sim, a, &c| {
            if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
                sim.add_status(c, PARTICLE_ICD_KEY, 18, true);
                let d = sim.chars[c].particle_delay;
                sim.queue_particle("yelan", 4.0, Element::Hydro, d);
            }
        });
        let dice = cb(c, |sim, a, &c| {
            if a.target.kind() != TargetKind::Enemy {
                return;
            }
            if sim.roll("yelan-breakthrough", 0.34) {
                st_of(sim, c).breakthrough = true;
            }
            if sim.status_active(c, BURST_KEY) {
                throw(sim, c);
            }
        });
        let ap = sim.combat.single_target(sim.combat.enemies[e].base.key);
        sim.queue_attack(ai.clone(), ap, 1, 1, vec![particles, dice]);
    }
    if sim.chars[c].cons < 4 {
        return;
    }
    if n > 0 {
        st_of(sim, c).c4 += n as i32;
        sim.add_status(c, C4_KEY, 25 * 60, true);
    }
    let stacks = st_of(sim, c).c4;
    if stacks > 0 {
        for i in 0..sim.chars.len() {
            let m = one_stat(st::HPP, (stacks as f64 * 0.1).min(0.4));
            sim.add_stat_mod(i, Mod::stat_const("yelan-c4", 25 * 60, Some(st::HPP), m).hitlag());
        }
    }
}

/// A4: whoever is on the field deals more damage with every second of the burst.
fn a4(sim: &mut Sim, c: usize) {
    if sim.chars[c].ascension < 4 {
        return;
    }
    for i in 0..sim.chars.len() {
        let m = Mod::attack("yelan-a4", 15 * 60, (i, At(sim.f)), |sim, _, _, &(i, At(from))| {
            let bonus = (((sim.f - from) / 60) as f64 * 0.035 + 0.01).min(0.5);
            (sim.player.active == i).then(|| one_stat(st::DMGP, bonus))
        });
        sim.add_mod(i, m);
    }
}

impl Kit for Yelan {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension >= 1 {
            let mut seen: Vec<Element> = vec![];
            for x in &sim.chars {
                if !seen.contains(&x.element) {
                    seen.push(x.element);
                }
            }
            let bonus = if seen.len() >= 4 { 0.3 } else { seen.len() as f64 * 0.06 };
            sim.add_stat_mod(c, Mod::stat_const("yelan-a1", -1, Some(st::HPP), one_stat(st::HPP, bonus)));
        }
        watch(sim, c, &DICE);
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let lvl = sim.chars[c].talent_attack() as usize;
        let travel = p.get("travel").copied().unwrap_or(10) as i32;
        let barbs = sim.chars[c].cons >= 6 && sim.status_active(c, C6_KEY);
        for (i, &hitmark) in ATTACK_HITMARKS[n].iter().enumerate() {
            let (ai, ap) = if barbs {
                let mut ai = hp_hit(sim, c, BARB, tag::EXTRA, t::BARB[lvl] * 1.56);
                ai.icd_tag = icd::TAG_EXTRA_ATTACK;
                st_of(sim, c).c6 += 1;
                if st_of(sim, c).c6 >= 5 {
                    sim.delete_mod(c, C6_KEY);
                }
                (ai, at_primary(sim, 4.0))
            } else {
                let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Physical, t::ATTACK[n][i][lvl]);
                ai.strike_type = StrikeType::Pierce;
                (ai, sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -0.5)), 0.1, 1.0))
            };
            sim.queue_attack(ai, ap, hitmark, hitmark + travel, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], *ATTACK_HITMARKS[n].last().unwrap());
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn aimed(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let get = |k, d| p.get(k).copied().unwrap_or(d);
        let lvl = sim.chars[c].talent_attack() as usize;
        let hold = get("hold", 1);
        let barb = hold == 1 && std::mem::take(&mut st_of(sim, c).breakthrough);
        let (mut ai, hitmark, len) = match hold {
            1 if barb => {
                let mut ai = hp_hit(sim, c, BARB, tag::EXTRA, t::BARB[lvl]);
                ai.icd_tag = icd::TAG_YELAN_BREAKTHROUGH;
                ai.icd_group = icd::GROUP_YELAN_BREAKTHROUGH;
                (ai, BARB_HITMARK, 42)
            }
            1 => (hit(c, "Fully-Charged Aimed Shot", tag::EXTRA, Element::Hydro, t::FULLAIM[lvl]), 86, 96),
            0 => (hit(c, "Aimed Shot", tag::EXTRA, Element::Physical, t::AIM[lvl]), 15, 25),
            h => return Err(format!("invalid hold param supplied, got {h}")),
        };
        ai.strike_type = StrikeType::Pierce;
        ai.hit_weak_point = get("weakspot", 0) == 1;
        let ap = if barb { at_primary(sim, 6.0) } else { sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -0.5)), 0.1, 1.0) };
        sim.queue_attack(ai, ap, hitmark, hitmark + get("travel", 10) as i32, vec![]);
        Ok(abil_info(table(len, &[(Action::Dash, hitmark), (Action::Jump, hitmark)]), hitmark, AnimState::Aim))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let mut ai = hp_hit(sim, c, "Lingering Lifeline", tag::ELEMENTAL_ART, t::SKILL[sim.chars[c].talent_skill() as usize]);
        ai.strike_type = StrikeType::Default;
        if !sim.status_active(c, C4_KEY) {
            st_of(sim, c).c4 = 0;
        }
        let marked = p.get("marked").copied().unwrap_or(1).max(0) as usize;
        sim.add_task((c, ai, marked), |sim, (c, ai, marked)| lifeline(sim, *c, ai, *marked), SKILL_HITMARK);
        sim.set_cd_with_delay(c, Action::Skill, 600, SKILL_HITMARK - 2);
        use Action::*;
        Ok(abil_info(table(42, &[(Burst, 41), (Dash, 41), (Jump, 41), (Swap, 40)]), 40, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let mut ai = hp_hit(sim, c, "Depth-Clarion Dice", tag::ELEMENTAL_BURST, t::BURST[sim.chars[c].talent_burst() as usize]);
        ai.durability = 50.0;
        ai.hitlag_halt_frames = 3.0;
        ai.hitlag_factor = 0.05;
        ai.is_deployable = true;
        if let Some(&x) = p.get("travel") {
            st_of(sim, c).travel = x as i32;
        }
        let ap = sim.combat.circle_on_target(PLAYER, Some(pt(-1.5, -1.7)), 6.0);
        sim.queue_attack(ai, ap, BURST_HITMARK, BURST_HITMARK, vec![]);
        let begin = |sim: &mut Sim, &c: &usize| {
            sim.add_status(c, BURST_KEY, 15 * 60, false);
            a4(sim, c);
        };
        sim.add_task(c, begin, BURST_HITMARK);
        if sim.chars[c].cons >= 6 {
            sim.add_status(c, C6_KEY, 20 * 60, false);
            st_of(sim, c).c6 = 0;
        }
        sim.set_cd(c, Action::Burst, 18 * 60);
        sim.consume_energy(c, 6);
        use Action::*;
        Ok(abil_info(table(93, &[(Skill, 92), (Jump, 91), (Swap, 90)]), 90, AnimState::Burst))
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        match fields[0].as_str() {
            "breakthrough" => Ok(Value::Int(sim.kit_state_ref::<State>(c).breakthrough as i64)),
            _ => Err(format!("invalid character condition: .{}.{}", sim.chars[c].key, fields.join("."))),
        }
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" => 9,
            "yelan-n0" => 6,
            _ => 0,
        }
    }
}
