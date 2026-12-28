//! Wanderer (anemo, catalyst): the skill lifts him into the air, where his attacks hit harder and the points of the flight
//! run out. The elements that the skill touches strengthen the flight, and his dash there fires wind arrows.

use std::collections::BTreeMap;

use super::{abil, abil_info, atk_spd_adjust, hit, normal_cancel, one_stat, set, table};
use crate::num::Real;
use crate::sim::action::{ActionInfo, Frames, removed_fn};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{CbFn, Pos, cb};
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, wanderer as t};
use crate::sim::types::{Action, AnimState, Element, Params, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Wanderer;

#[derive(Clone)]
struct State {
    points: i32,
    cap: i32,
    /// The chance of the next attack to bring Descent.
    chance: f64,
    /// Points that C6 has given in this flight, by fours.
    c6: i32,
    /// When an arrow last brought the hits of C6: one arrow brings them once.
    c6_at: i32,
}

crate::canon_struct!(State { points, cap, chance, c6 } time { c6_at });

const FLIGHT_KEY: &str = "windfavored-state";
/// He falls after the flight and can plunge.
const FALL_KEY: &str = "wanderer-plunge-available";
const PYRO_KEY: &str = "wanderer-a1-pyro";
const CRYO_KEY: &str = "wanderer-a1-cryo";
const ELECTRO_KEY: &str = "wanderer-a1-electro";
const C1_KEY: &str = "wanderer-c1-atkspd";
/// Descent: the next dash fires the arrows.
const DESCENT_KEY: &str = "wanderer-a4";
const DESCENT_WAIT_KEY: &str = "wanderer-a4-prevent";
const CHANCE: f64 = 0.16;
/// How long he falls.
const FALL: i32 = 26;
/// No swap while he flies.
const NO_SWAP: i32 = i16::MAX as i32;

const RELEASES: [&[i32]; 3] = [&[11], &[6], &[32, 41]];
const FLIGHT_RELEASES: [&[i32]; 3] = [&[15], &[3], &[32, 40]];

fn attack_frames() -> [Frames; 3] {
    use Action::*;
    let with = |f: Frames, more: &[(Action, i32)]| more.iter().fold(f, |f, &(a, n)| set(f, a, n));
    [
        with(normal_cancel(11, 35), &[(Attack, 26), (Charge, 24), (Skill, 12), (Burst, 12), (Dash, 12)]),
        with(normal_cancel(6, 39), &[(Attack, 18), (Charge, 27), (Skill, 5), (Burst, 5), (Dash, 6), (Jump, 5), (Swap, 5)]),
        with(normal_cancel(41, 76), &[(Attack, 64), (Charge, 50), (Skill, 33), (Burst, 33), (Dash, 34), (Jump, 34), (Swap, 33)]),
    ]
}

fn flight_frames() -> [Frames; 3] {
    use Action::*;
    let with = |f: Frames, more: &[(Action, i32)]| more.iter().fold(f, |f, &(a, n)| set(f, a, n));
    [
        with(normal_cancel(15, 43), &[(Attack, 30), (Charge, 31)]),
        with(normal_cancel(3, 34), &[(Attack, 17), (Charge, 23), (Skill, 4), (Burst, 6), (Dash, 5), (Jump, 5)]),
        with(normal_cancel(40, 70), &[(Attack, 54), (Charge, 53), (Skill, 33), (Burst, 33), (Jump, 33)]),
    ]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 3;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("wanderer");
    ch.state = Box::new(State { points: 0, cap: 100, chance: CHANCE, c6: 0, c6_at: -1 });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn flies(sim: &Sim, c: usize) -> bool {
    sim.status_active(c, FLIGHT_KEY)
}

// --- the flight ---

fn land(sim: &mut Sim, c: usize) -> i32 {
    for key in [FLIGHT_KEY, DESCENT_KEY, DESCENT_WAIT_KEY, PYRO_KEY, CRYO_KEY, ELECTRO_KEY, C1_KEY] {
        sim.delete_mod(c, key);
    }
    sim.player.swap_cd = FALL;
    let s = st_of(sim, c);
    (s.points, s.chance) = (0, CHANCE);
    sim.set_cd(c, Action::Skill, 360);
    sim.add_status(c, FALL_KEY, FALL, true);
    FALL
}

/// Without points he falls before the next action: the frames that takes.
fn land_if_spent(sim: &mut Sim, c: usize) -> i32 {
    if flies(sim, c) && st_of(sim, c).points <= 0 { land(sim, c) } else { 0 }
}

fn spend(sim: &mut Sim, &c: &usize) {
    if flies(sim, c) {
        st_of(sim, c).points -= 1;
        sim.add_task(c, spend, 6);
    }
}

/// A1: what an element gives to the flight.
fn gift(sim: &mut Sim, c: usize, e: Element) {
    match e {
        Element::Hydro => {
            let s = st_of(sim, c);
            s.cap += 20;
            s.points += 20;
        }
        Element::Pyro => sim.add_mod(c, Mod::stat_const(PYRO_KEY, 1200, Some(st::ATKP), one_stat(st::ATKP, 0.3)).hitlag()),
        Element::Cryo => sim.add_mod(c, Mod::stat_const(CRYO_KEY, 1200, Some(st::CR), one_stat(st::CR, 0.2)).hitlag()),
        _ => sim.add_status(c, ELECTRO_KEY, 1200, true),
    }
}

fn a1(sim: &mut Sim, c: usize) {
    let mut left = vec![Element::Pyro, Element::Hydro, Element::Electro, Element::Cryo];
    let area = sim.circle_on_player(None, 5.0);
    for _ in 0..2 {
        if let Some(e) = sim.absorb_check_in(&area, left.iter().copied()) {
            gift(sim, c, e);
            left.retain(|&x| x != e);
        }
    }
    // C4: one more at random
    if sim.chars[c].cons >= 4 && left.len() < 4 {
        let i = sim.roll_intn(left.len());
        gift(sim, c, left[i]);
    }
}

// --- what his attacks bring ---

/// The part of all his attacks: Descent, energy with electro, particles.
fn hits(sim: &Sim, c: usize) -> Vec<Option<CbFn>> {
    let asc = sim.chars[c].ascension;
    let descent = |sim: &mut Sim, _: &crate::sim::combat::AttackCb<'_>, &c: &usize| {
        const ICD: &str = "wanderer-a4-icd";
        if !flies(sim, c) || sim.status_active(c, DESCENT_KEY) || sim.status_active(c, ICD) {
            return;
        }
        sim.add_status(c, ICD, 6, true);
        let p = st_of(sim, c).chance;
        if !sim.roll("wanderer-a4", p) {
            st_of(sim, c).chance += 0.12;
            return;
        }
        st_of(sim, c).chance = CHANCE;
        sim.add_status(c, DESCENT_KEY, 1200, true);
        if sim.current_state() == AnimState::Dash {
            wind_arrows(sim, c);
        }
    };
    let energy = |sim: &mut Sim, _: &crate::sim::combat::AttackCb<'_>, &c: &usize| {
        const ICD: &str = "wanderer-a1-electro-icd";
        if sim.status_active(c, ELECTRO_KEY) && !sim.status_active(c, ICD) {
            sim.add_status(c, ICD, 12, true);
            sim.add_energy(c, "wanderer-a1-electro-energy", 0.8);
        }
    };
    vec![if asc >= 4 { cb(c, descent) } else { None }, if asc >= 1 { cb(c, energy) } else { None }]
}

fn particle_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        const ICD: &str = "wanderer-particle-icd";
        if a.target.kind() != TargetKind::Enemy || !flies(sim, c) || sim.status_active(c, ICD) {
            return;
        }
        sim.add_status(c, ICD, 120, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("wanderer", 1.0, Element::Anemo, d);
    })
}

/// A4: the arrows of a dash, if Descent is on.
fn wind_arrows(sim: &mut Sim, c: usize) -> bool {
    if !sim.status_active(c, DESCENT_KEY) || sim.status_active(c, DESCENT_WAIT_KEY) {
        return false;
    }
    sim.delete_mod(c, DESCENT_KEY);
    sim.add_status(c, DESCENT_WAIT_KEY, 20, true);
    let mult = if sim.status_active(c, C1_KEY) { 0.6 } else { 0.35 };
    let mut ai = hit(c, "Gales of Reverie", tag::NONE, Element::Anemo, mult);
    ai.icd_tag = icd::TAG_WANDERER_A4;
    ai.icd_group = icd::GROUP_WANDERER_A4;
    let ap = sim.combat.circle_hit(super::PLAYER, sim.primary(), None, 1.0);
    for release in [16, 18, 21, 25] {
        sim.queue_attack(ai.clone(), ap.clone(), release, release + 30, vec![]);
    }
    true
}

fn c6_cb(sim: &Sim, c: usize) -> Option<CbFn> {
    if sim.chars[c].cons < 6 {
        return None;
    }
    cb(c, |sim, a, &c| {
        const ICD: &str = "wanderer-c6-icd";
        let now = sim.f;
        if !flies(sim, c) || st_of(sim, c).points <= 0 || st_of(sim, c).c6_at == now {
            return;
        }
        st_of(sim, c).c6_at = now;
        if st_of(sim, c).c6 < 5 && st_of(sim, c).points < 40 && !sim.status_active(c, ICD) {
            sim.add_status(c, ICD, 12, true);
            let s = st_of(sim, c);
            s.c6 += 1;
            s.points += 4;
        }
        let mut ai = hit(c, "Shugen: The Curtains’ Melancholic Sway", tag::NORMAL, Element::Anemo, a.atk.info.mult.pin() * 0.4);
        ai.icd_tag = icd::TAG_WANDERER_C6;
        ai.icd_group = icd::GROUP_WANDERER_C6;
        let ap = sim.combat.circle_on_target(Pos::Target(a.target), None, 2.0);
        sim.queue_attack(ai, ap, 8, 8, vec![]);
    })
}

/// The frames of an action that begins later or sooner than usual by `shift`.
fn shifted(f: Frames, spd: f64, shift: i32, queue: i32, state: AnimState) -> ActionInfo {
    let len = shift + f[Action::Invalid as usize];
    ActionInfo::new((f, spd, shift), |_, a, (f, spd, shift)| shift + atk_spd_adjust(f[a as usize], *spd), len, shift + queue, state)
}

impl Kit for Wanderer {
    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let delay = land_if_spent(sim, c);
        let n = sim.chars[c].normal_counter as usize;
        let last = sim.player.last_action.typ;
        let travel = p.get("travel").copied().unwrap_or(5) as i32;
        let (atk, skl) = (sim.chars[c].talent_attack() as usize, sim.chars[c].talent_skill() as usize);
        let (shift, name, more, radius, releases, f, queue) = if flies(sim, c) {
            let shift = match last {
                Action::Dash => -3,
                Action::Charge | Action::Jump => -2,
                _ => 0,
            };
            (shift, " (Windfavored)", t::SKILL_N_A_BONUS[skl], [2.5, 2.5, 3.0][n], FLIGHT_RELEASES[n], flight_frames()[n], [15, 3, 33][n])
        } else {
            let shift = match last {
                Action::Attack if n == 0 => 3,
                Action::Charge | Action::Burst => -2,
                _ => 0,
            };
            (shift + delay, "", 1.0, 1.0, RELEASES[n], attack_frames()[n], [11, 5, 33][n])
        };
        for (i, &r) in releases.iter().enumerate() {
            let mut ai = hit(c, format!("Normal {n}{name}"), tag::NORMAL, Element::Anemo, more * t::ATTACK[n][i][atk]);
            ai.icd_tag = icd::TAG_NORMAL_ATTACK;
            let ap = sim.combat.circle_hit(super::PLAYER, sim.primary(), None, radius);
            let mut cbs = hits(sim, c);
            cbs.extend([c6_cb(sim, c), particle_cb(c)]);
            sim.queue_attack(ai, ap, shift + r, shift + r + travel, cbs);
        }
        let spd = sim.char_stat(c, st::ATKSPD).pin();
        sim.chars[c].advance_normal_index();
        Ok(shifted(f, spd, shift, queue, AnimState::NormalAttack))
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        let delay = land_if_spent(sim, c);
        let last = sim.player.last_action.typ;
        let (atk, skl) = (sim.chars[c].talent_attack() as usize, sim.chars[c].talent_skill() as usize);
        let (shift, name, more, radius, hitmark, f) = if flies(sim, c) {
            let shift = match last {
                Attack => -4,
                Charge | Jump => -7,
                Burst => -2,
                Dash => -9,
                _ => 0,
            };
            let f = table(70, &[(Attack, 49), (Charge, 49), (Skill, 38), (Burst, 38), (Dash, 38), (Jump, 38)]);
            (shift, "Charge Attack (Windfavored)", t::SKILL_C_A_BONUS[skl], 3.5, 36, f)
        } else {
            let shift = match last {
                Attack => -2,
                LowPlunge => -4,
                _ => 0,
            };
            let f = table(69, &[(Attack, 51), (Charge, 50), (Skill, 49), (Burst, 49), (Dash, 37), (Jump, 37), (Swap, 47)]);
            (shift + delay, "Charge Attack", 1.0, 2.5, 34, f)
        };
        let ai = hit(c, name, tag::EXTRA, Element::Anemo, more * t::CHARGE[atk]);
        let ap = sim.combat.circle_on_target(sim.primary(), None, radius);
        let mut cbs = hits(sim, c);
        cbs.push(particle_cb(c));
        sim.queue_attack(ai, ap, shift + hitmark, shift + hitmark, cbs);
        let spd = sim.char_stat(c, st::ATKSPD).pin();
        Ok(shifted(f, spd, shift, f[Dash as usize], AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if flies(sim, c) {
            let fall = land(sim, c);
            return Ok(abil_info(set(abil(fall), Action::LowPlunge, 7), 7, AnimState::Idle));
        }
        sim.add_status(c, FLIGHT_KEY, 1200, true);
        sim.player.swap_cd = NO_SWAP;
        let s = st_of(sim, c);
        (s.points, s.cap, s.c6) = (100, 100, 0);
        sim.add_task(c, spend, 6);
        let ai = hit(c, "Hanega: Song of the Wind", tag::ELEMENTAL_ART, Element::Anemo, t::SKILL[sim.chars[c].talent_skill() as usize]);
        let ap = sim.circle_on_player(None, 6.0);
        sim.queue_attack(ai, ap, 2, 2, vec![]);
        if sim.chars[c].ascension >= 1 {
            a1(sim, c);
        }
        if sim.chars[c].cons >= 1 {
            sim.add_mod(c, Mod::stat_const(C1_KEY, 1200, None, one_stat(st::ATKSPD, 0.1)).hitlag());
        }
        Ok(abil_info(abil(28), 28, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        let delay = land_if_spent(sim, c);
        let in_flight = flies(sim, c);
        let mut name = "Kyougen: Five Ceremonial Plays".to_string();
        if in_flight {
            name += " (Windfavored)";
            if sim.chars[c].cons >= 2 {
                let s = st_of(sim, c);
                let more = (f64::from(s.cap - s.points) * 0.04).min(2.0);
                let m = Mod::attack("wanderer-c2-burstbonus", 145, more, |_, atk, _, &more| {
                    (atk.info.attack_tag == tag::ELEMENTAL_BURST).then(|| one_stat(st::DMGP, more))
                });
                sim.add_mod(c, m.hitlag());
            }
        }
        let mut ai = hit(c, name, tag::ELEMENTAL_BURST, Element::Anemo, t::BURST[sim.chars[c].talent_burst() as usize]);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        let ap = sim.combat.circle_on_target(sim.primary(), None, 5.0);
        for i in 0..5 {
            sim.queue_attack(ai.clone(), ap.clone(), delay + 55, delay + 92 + i * 6, vec![]);
        }
        sim.set_cd(c, Burst, 900);
        sim.consume_energy(c, 5);
        if !in_flight {
            let f = table(101, &[(Attack, 94), (Charge, 96), (Skill, 95), (Dash, 97), (Jump, 96), (Swap, 94)]);
            return Ok(shifted(f, 0.0, delay, 94, AnimState::Burst));
        }
        // the burst spends all points; the fall is in the frames of the swap
        sim.player.swap_cd = FALL;
        st_of(sim, c).points = 0;
        let f = table(145, &[(Attack, 117), (Charge, 119), (Dash, 119), (Jump, 119), (Walk, 117)]);
        let mut r = abil_info(f, 117, AnimState::Burst);
        r.on_removed = Some(removed_fn(c, |sim, next, &c| {
            if next == AnimState::Swap {
                land_if_spent(sim, c);
            }
        }));
        Ok(r)
    }

    /// Only from the air, right after the flight.
    fn low_plunge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        // he need not come down first
        let delay = if land_if_spent(sim, c) > 0 { 7 } else { 0 };
        if !sim.status_active(c, FALL_KEY) {
            return Err("only plunge after skill ends".into());
        }
        sim.delete_mod(c, FALL_KEY);
        let lvl = sim.chars[c].talent_attack() as usize;
        if p.get("collision").copied().unwrap_or(0) > 0 {
            let mut ai = hit(c, "Plunge Collision", tag::PLUNGE, Element::Anemo, t::PLUNGE[lvl]);
            ai.durability = 0.0;
            let ap = sim.circle_on_player(None, 1.5);
            sim.queue_attack(ai, ap, delay + 36, delay + 36, vec![]);
        }
        let ap = sim.circle_on_player(None, 3.0);
        sim.queue_attack(hit(c, "Low Plunge Attack", tag::PLUNGE, Element::Anemo, t::LOW_PLUNGE[lvl]), ap, delay + 41, delay + 41, vec![]);
        let f = table(72, &[(Attack, 65), (Charge, 64), (Burst, 65), (Dash, 41), (Swap, 57)]);
        Ok(shifted(f, 0.0, delay, 41, AnimState::PlungeAttack))
    }

    fn dash(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        let delay = land_if_spent(sim, c);
        if flies(sim, c) {
            if !wind_arrows(sim, c) {
                st_of(sim, c).points -= 15;
            }
            let f = table(24, &[(Attack, 21), (Charge, 21), (Skill, 5), (Dash, 22), (Jump, 22), (Walk, 22)]);
            return Ok(abil_info(f, 5, AnimState::Dash));
        }
        let start = |sim: &mut Sim, (c, p): &(usize, Params)| {
            sim.apply_dash_cd();
            sim.queue_dash_stamina(*c, p);
        };
        sim.add_task((c, p.clone()), start, delay);
        let len = sim.dash_length(c) + delay;
        Ok(abil_info(abil(len), len, AnimState::Dash))
    }

    fn jump(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        let delay = land_if_spent(sim, c);
        if flies(sim, c) {
            let mut r = abil_info(table(46, &[(Attack, 22), (Charge, 22), (Skill, 5), (Burst, 5), (Dash, 5), (Walk, 45)]), 5, AnimState::Jump);
            r.animation_length = 46;
            return Ok(r);
        }
        let len = delay + sim.default_jump(c, p)?.animation_length;
        Ok(abil_info(abil(len), len, AnimState::Jump))
    }

    fn walk(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let len = land_if_spent(sim, c) + p.get("f").copied().unwrap_or(1) as i32;
        Ok(abil_info(abil(len), len, AnimState::Walk))
    }

    fn action_stam(&self, sim: &Sim, c: usize, a: Action, _p: &Params) -> f64 {
        if flies(sim, c) { 0.0 } else { sim.default_action_stam(c, a) }
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        match fields[0].as_str() {
            "skydweller-points" => Ok(Value::Int(i64::from(sim.kit_state_ref::<State>(c).points.max(0)))),
            _ => Err(format!("invalid character condition: .wanderer.{}", fields.join("."))),
        }
    }

    fn animation_start_delay(&self, sim: &Sim, c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" && flies(sim, c) { 12 } else { 0 }
    }
}
