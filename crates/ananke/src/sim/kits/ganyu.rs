//! Ganyu (cryo, bow): the frostflake arrow with its bloom, the lotus, and the shards of ice that rain in her burst.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, abil_info_offset, attack_info, hit, normal_cancel, one_stat, pt, table};
use crate::sim::action::ActionInfo;
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackInfo, Pos, Snapshot, cb};
use crate::sim::data::At;
use crate::sim::geom::Point;
use crate::sim::mods::Mod;
use crate::sim::tables::{ganyu as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Ganyu;

#[derive(Clone, Default)]
struct State {
    /// The frame of the last frostflake arrow (−1 before the first) and of the last one C1 gave energy for.
    shot: i32,
    paid: i32,
    /// The lotus, on the ground and then in bloom, has yet to give particles.
    particles: [bool; 2],
    /// C4 stacks on every enemy.
    c4: Vec<i32>,
}

crate::canon_struct!(State { particles, c4 } time { shot, paid });

const MARK_KEY: &str = "ganyu-burst-mark";
const C4_KEY: &str = "ganyu-c4";
const C6_KEY: &str = "ganyu-c6";

const BURST_START: i32 = 122;
const SHARD_RADIUS: f64 = 2.5;
/// Frames of charging that C6 saves.
const C6_SKIP: i32 = 83;

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 6;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("ganyu");
    ch.state = Box::new(State { shot: -1, paid: -1, ..Default::default() });
    if ch.cons >= 2 {
        sim.set_num_charges(c, Action::Skill, 2);
    }
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

// --- the frostflake arrow ---

fn frostflake(sim: &mut Sim, (c, ai, travel): &(usize, AttackInfo, i32)) {
    let (c, mut ai) = (*c, ai.clone());
    let f = sim.f;
    let mut snap = sim.snapshot(c, &mut ai);
    let last = std::mem::replace(&mut st_of(sim, c).shot, f);
    if sim.chars[c].ascension >= 1 && last >= 0 && f < last + 300 {
        snap.stats[st::CR] += 0.2;
    }
    let c1 = || if sim.chars[c].cons >= 1 { cb((c, At(f)), c1_hit) } else { None };
    let mut bloom = ai.clone();
    bloom.abil = "Frostflake Arrow Bloom".into();
    bloom.mult = crate::num::num(t::FFB[sim.chars[c].talent_attack() as usize]);
    bloom.hit_weak_point = false;
    let (arrow_cb, bloom_cb) = (c1(), c1());
    let ap = sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -0.5)), 0.1, 1.0);
    sim.queue_attack_with_snap(ai, snap.clone(), ap, *travel, vec![arrow_cb]);
    let ap = sim.combat.circle_on_target(sim.primary(), None, 5.0);
    sim.queue_attack_with_snap(bloom, snap, ap, travel + 18, vec![bloom_cb]);
}

/// C1 takes cryo resistance and gives energy once for the arrow and its bloom.
fn c1_hit(sim: &mut Sim, a: &AttackCb<'_>, &(c, At(shot)): &(usize, At)) {
    let TargetRef::Enemy(e) = a.target else { return };
    sim.enemy_add_resist_mod(e, "ganyu-c1", 360, true, Element::Cryo, -0.15);
    if st_of(sim, c).paid < shot {
        st_of(sim, c).paid = shot;
        sim.add_energy(c, "ganyu-c1", 2.0);
    }
}

// --- the rain ---

/// The share of the rain's area in which a shard reaches the enemy: gcsim takes a random point between 0.5 and 9.5
/// from the middle, here every enemy is hit with this chance.
fn share(at: Point, enemy: Point, reach: f64) -> f64 {
    const N: i32 = 400;
    let near = (0..N).filter(|&k| {
        let r = (0.25 + (k as f64 + 0.5) / N as f64 * 90.0).sqrt();
        let a = k as f64 * 2.399963229728653;
        let (x, y) = (at.x + r * a.cos() - enemy.x, at.y + r * a.sin() - enemy.y);
        x * x + y * y <= reach * reach
    });
    near.count() as f64 / N as f64
}

fn shard(sim: &mut Sim, (c, i, ai, snap, at): &(usize, i32, AttackInfo, Snapshot, Point)) {
    let (c, at, f) = (*c, *at, sim.f);
    let area = sim.combat.circle_on_target(Pos::Point(at), None, 10.0);
    let inside = sim.combat.enemies_within(&area);
    let free: Vec<usize> = inside.iter().copied().filter(|&e| !sim.combat.enemies[e].status_active(MARK_KEY, f)).collect();
    if free.is_empty() {
        for e in 0..sim.combat.enemies.len() {
            let base = &sim.combat.enemies[e].base;
            let (key, p) = (base.key, share(at, base.pos(), SHARD_RADIUS + base.hitbox.r));
            if sim.roll("ganyu-shard", p) {
                sim.queue_attack_with_snap(ai.clone(), snap.clone(), sim.combat.single_target(key), 8, vec![]);
            }
        }
    } else {
        let e = if free.len() == 1 { free[0] } else { free[sim.roll_intn(free.len())] };
        let ap = sim.combat.circle_on_target(Pos::Point(sim.combat.enemies[e].base.pos()), None, SHARD_RADIUS);
        sim.enemy_add_status(e, MARK_KEY, 87, true);
        sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap, 8, vec![]);
    }
    if sim.chars[c].ascension >= 4 {
        let active = sim.player.active;
        sim.add_mod(active, Mod::stat_const("ganyu-field", 60, Some(st::CRYOP), one_stat(st::CRYOP, 0.2)).hitlag());
    }
    if sim.chars[c].cons >= 4 {
        for e in inside {
            let lingers = sim.combat.enemies[e].status_active(C4_KEY, f);
            sim.enemy_add_status(e, C4_KEY, 180, true);
            let all = &mut st_of(sim, c).c4;
            all.resize(all.len().max(e + 1), 0);
            if !lingers {
                all[e] = 0;
            }
            // one more stack in 3 seconds
            if i % 180 == 0 {
                all[e] = (all[e] + 1).min(5);
            }
        }
    }
}

fn lotus_hit(sim: &mut Sim, a: &AttackCb<'_>, &(c, n): &(usize, usize)) {
    if matches!(a.target, TargetRef::Enemy(_)) && std::mem::take(&mut st_of(sim, c).particles[n]) {
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("ganyu", 2.0, Element::Cryo, d);
    }
}

impl Kit for Ganyu {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].cons >= 4 {
            for i in 0..sim.chars.len() {
                let m = Mod::attack(C4_KEY, -1, c, |sim, _, target, &c| {
                    let TargetRef::Enemy(e) = target else { return None };
                    if !sim.combat.enemies[e].status_active(C4_KEY, sim.f) {
                        return None;
                    }
                    let stacks = sim.kit_state_ref::<State>(c).c4.get(e).copied().unwrap_or(0);
                    Some(one_stat(st::DMGP, stacks as f64 * 0.05))
                });
                sim.add_mod(i, m);
            }
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let frames = [(13, 19), (14, 27), (20, 38), (26, 37), (21, 28), (22, 59)];
        let h = frames[n].0;
        let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Physical, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
        ai.strike_type = StrikeType::Pierce;
        let ap = sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -0.5)), 0.1, 1.0);
        sim.queue_attack(ai, ap, h, h + p.get("travel").copied().unwrap_or(10) as i32, vec![]);
        let f = frames.map(|(h, all)| normal_cancel(h, all));
        let r = attack_info(sim, c, &f, frames[n].1, h);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn aimed(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let get = |k, d| p.get(k).copied().unwrap_or(d);
        let travel = get("travel", 10) as i32;
        let lvl = sim.chars[c].talent_attack() as usize;
        let (name, ele, mult, h, len) = match get("hold", 2) {
            0 => ("Aimed Shot", Element::Physical, t::AIM[lvl], 15, 25),
            1 => ("Fully-Charged Aimed Shot", Element::Cryo, t::FULLAIM[lvl], 74, 85),
            2 => ("Frostflake Arrow", Element::Cryo, t::FFA[lvl], 103, 113),
            h => return Err(format!("invalid hold param supplied, got {h}")),
        };
        let mut ai = hit(c, name, tag::EXTRA, ele, mult);
        ai.strike_type = StrikeType::Pierce;
        ai.hit_weak_point = get("weakspot", 0) == 1;
        ai.hitlag_halt_frames = 7.2;
        ai.hitlag_on_headshot_only = true;
        ai.is_deployable = true;
        let mut skip = 0;
        if len == 113 {
            if sim.status_duration(C6_KEY) > 0 {
                sim.add_global_status(C6_KEY, 0);
                skip = C6_SKIP;
            }
            sim.add_task((c, ai, travel), frostflake, h - skip);
        } else {
            let ap = sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -0.5)), 0.1, 1.0);
            sim.queue_attack(ai, ap, h, h + travel, vec![]);
        }
        Ok(abil_info_offset(table(len, &[(Action::Dash, h), (Action::Jump, h)]), h, -skip, AnimState::Aim))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Ice Lotus", tag::ELEMENTAL_ART, Element::Cryo, t::LOTUS[sim.chars[c].talent_skill() as usize]);
        let snap = sim.snapshot(c, &mut ai);
        let ap = sim.combat.circle_on_target(PLAYER, None, 4.0);
        // she casts again only after the first of the two hits
        for (n, at) in [13, 373].into_iter().enumerate() {
            sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap.clone(), at, vec![cb((c, n), lotus_hit)]);
            sim.add_task((c, n), |sim, &(c, n)| st_of(sim, c).particles[n] = true, at - 1);
        }
        if sim.chars[c].cons >= 6 {
            sim.add_global_status(C6_KEY, 1800);
        }
        sim.set_cd_with_delay(c, Action::Skill, 600, 10);
        Ok(abil_info(table(28, &[(Action::Swap, 27)]), 27, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Celestial Shower", tag::ELEMENTAL_BURST, Element::Cryo, t::SHOWER[sim.chars[c].talent_burst() as usize]);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        let snap = sim.snapshot(c, &mut ai);
        let at = sim.combat.pos_of(PLAYER);
        for i in (0..900).step_by(18) {
            sim.add_task((c, i, ai.clone(), snap.clone(), at), shard, i + BURST_START);
        }
        sim.set_cd(c, Action::Burst, 900);
        sim.consume_energy(c, 3);
        use Action::*;
        Ok(abil_info(table(125, &[(Attack, 124), (Aim, 124), (Skill, 124), (Swap, 122)]), 122, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 10 } else { 0 }
    }
}
