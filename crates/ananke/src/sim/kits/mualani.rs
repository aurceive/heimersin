//! Mualani (hydro, catalyst): under her skill she rides a shark board, gathers momentum by touching enemies on the way,
//! and spends it on the bite, which scales with her max HP.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, abil_info_offset, attack_info, hit, normal_cancel, one_stat, pt, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackCb, AttackInfo, AttackPattern, cb};
use crate::sim::data::At;
use crate::sim::event::Ev;
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, mualani as t};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, StrikeType, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Mualani;

#[derive(Clone, Default)]
struct State {
    /// The frame the running blessing began, −1 without one.
    blessing: i32,
    momentum: i32,
    puffers: i32,
    a4: i32,
    /// The blessing has yet to give particles, and C1 has yet to raise a bite.
    particles: bool,
    c1_waits: bool,
}

crate::canon_struct!(State { momentum, puffers, a4, particles, c1_waits } time { blessing });

/// She is on the board and touches those in her way.
const SURFING_KEY: &str = "mualani-surfing";
const PREY_KEY: &str = "marked-as-prey";
const MOMENTUM_ICD_KEY: &str = "mualani-momentum-icd";
const A4_KEY: &str = "mualani-a4";

const MAX_POINTS: f64 = 60.0;
const FULL: i32 = 3;
const BITE_HITMARKS: [i32; 4] = [7, 7, 7, 42];
const BURST_HITMARK: i32 = 108;

fn attack_frames() -> [Frames; 3] {
    use Action::*;
    let v: [(i32, i32, [i32; 7]); 3] = [(11, 33, [23, 22, 13, 11, 12, 13, 11]), (9, 32, [22, 24, 11, 11, 10, 10, 8]), (31, 67, [54, 52, 32, 33, 32, 34, 32])];
    v.map(|(h, all, n)| [Attack, Charge, Skill, Burst, Dash, Jump, Swap].into_iter().zip(n).fold(normal_cancel(h, all), |f, (a, n)| set(f, a, n)))
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 3;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("mualani");
    ch.state = Box::new(State { blessing: -1, ..Default::default() });
    Ok(())
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn soul_hit(c: usize, abil: impl Into<String>, attack_tag: u8) -> AttackInfo {
    AttackInfo { additional_tags: vec![tag::NIGHTSOUL], ..hit(c, abil, attack_tag, Element::Hydro, 0.0) }
}

// --- the blessing ---

fn enter(sim: &mut Sim, &c: &usize) {
    let src = sim.f;
    let momentum = if sim.chars[c].cons >= 2 { 2 } else { state(sim, c).momentum };
    let s = st_of(sim, c);
    *s = State { blessing: src, momentum, puffers: 0, a4: s.a4, particles: true, c1_waits: true };
    sim.enter_blessing(c, MAX_POINTS, -1);
    let on_board = |sim: &mut Sim, &(c, At(src)): &(usize, At)| {
        if state(sim, c).blessing == src {
            sim.add_status(c, SURFING_KEY, -1, false);
            points_with_time(sim, &(c, At(src)));
        }
    };
    sim.queue_char_task(c, (c, At(src)), on_board, 6);
}

fn exit(sim: &mut Sim, c: usize) {
    sim.exit_blessing(c);
    sim.set_cd(c, Action::Skill, 6 * 60);
    sim.reset_action_cooldown(c, Action::Attack);
    sim.delete_mod(c, SURFING_KEY);
    let s = st_of(sim, c);
    (s.blessing, s.momentum) = (-1, 0);
}

fn spend(sim: &mut Sim, c: usize, points: f64) {
    sim.change_nightsoul(c, -points, MAX_POINTS);
    if sim.nightsoul(c) <= 0.00001 {
        exit(sim, c);
    }
}

fn points_with_time(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    if state(sim, c).blessing == src {
        spend(sim, c, 1.0);
        sim.queue_char_task(c, (c, At(src)), points_with_time, 6);
    }
}

/// On the board she touches those before her while she moves.
fn surf(sim: &mut Sim, c: usize) {
    let moves = matches!(sim.current_state(), AnimState::Dash | AnimState::Jump | AnimState::Walk);
    if !moves || sim.player.active != c || !sim.blessed(c) || !sim.status_active(c, SURFING_KEY) {
        return;
    }
    let ap = sim.box_on_player(Some(pt(0.0, 0.9)), 0.0, 1.0);
    let f = sim.f;
    if !sim.combat.enemies.iter().any(|e| e.base.will_land(&ap) && !e.status_active(MOMENTUM_ICD_KEY, f)) {
        return;
    }
    let mut ai = hit(c, "Surfing Hit", tag::NONE, Element::Physical, 0.0);
    ai.strike_type = StrikeType::Spear;
    ai.durability = 100.0;
    ai.hitlag_factor = 0.01;
    ai.can_be_defense_halted = true;
    ai.is_deployable = true;
    sim.queue_attack(ai, ap, 0, 0, vec![cb(c, touch)]);
}

fn touch(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    let TargetRef::Enemy(e) = a.target else { return };
    if sim.combat.enemies[e].status_active(MOMENTUM_ICD_KEY, sim.f) {
        return;
    }
    sim.enemy_add_status(e, PREY_KEY, 600, true);
    sim.enemy_add_status(e, MOMENTUM_ICD_KEY, 42, false);
    let s = st_of(sim, c);
    s.momentum = (s.momentum + 1).min(FULL);
}

// --- the bite ---

fn bite(sim: &mut Sim, c: usize, p: &Params) -> ActionInfo {
    let travel = p.get("travel").copied().unwrap_or(10) as i32;
    let momentum = state(sim, c).momentum;
    sim.chars[c].normal_counter = 0;
    sim.queue_char_task(c, (c, momentum, travel), bite_lands, BITE_HITMARKS[momentum as usize]);
    use Action::*;
    let (f, first) = if momentum == FULL {
        (table(258, &[(Attack, 144), (Skill, 79), (Burst, 82), (Dash, 78), (Jump, 81), (Walk, 81)]), 78)
    } else {
        (table(215, &[(Attack, 109), (Skill, 39), (Burst, 40), (Dash, 40), (Jump, 40), (Walk, 39)]), 39)
    };
    abil_info(f, first, AnimState::NormalAttack)
}

fn bite_lands(sim: &mut Sim, &(c, momentum, travel): &(usize, i32, i32)) {
    st_of(sim, c).momentum = 0;
    let lvl = sim.chars[c].talent_skill() as usize;
    let surging = momentum == FULL;
    let mut mult = t::BITE[lvl] + t::MOMENTUM_BONUS[lvl] * momentum as f64;
    if surging {
        mult += t::SURGING_BITE[lvl] + c1(sim, c);
    }
    let TargetRef::Enemy(prey) = sim.combat.primary_target() else { return };
    let marked = |sim: &Sim, e: usize| sim.combat.enemies[e].status_active(PREY_KEY, sim.f);
    let mut others = vec![];
    if marked(sim, prey) {
        others = sim.combat.enemies_within(&sim.combat.circle_on_target(sim.primary(), None, 5.0));
        others.retain(|&e| e != prey && marked(sim, e));
        mult *= (1.0 - 0.14 * others.len() as f64).max(0.72);
    }
    let name = if surging { "Sharky's Surging Bite".into() } else { format!("Sharky's Bite ({momentum} momentum)") };
    let mut ai = soul_hit(c, name, tag::NORMAL);
    ai.flat_dmg = sim.char_max_hp(c) * mult;
    let puffer = if surging { cb(c, a1) } else { None };
    sim.queue_attack(ai.clone(), only(sim, prey), 0, 0, vec![cb(c, particles), cb((), unmark), puffer]);
    ai.abil = "Shark Missile".into();
    for e in others {
        sim.queue_attack(ai.clone(), only(sim, e), 0, travel, vec![cb((), unmark)]);
    }
    sim.set_cd(c, Action::Attack, 108);
}

fn only(sim: &Sim, e: usize) -> AttackPattern {
    sim.combat.single_target(sim.combat.enemies[e].base.key)
}

fn unmark(sim: &mut Sim, a: &AttackCb<'_>, _: &()) {
    if let TargetRef::Enemy(e) = a.target {
        sim.enemy_delete_status(e, PREY_KEY);
    }
}

fn particles(sim: &mut Sim, _: &AttackCb<'_>, &c: &usize) {
    if std::mem::take(&mut st_of(sim, c).particles) {
        let count = if sim.roll("mualani-particles", 0.5) { 5.0 } else { 4.0 };
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("mualani", count, Element::Hydro, d);
    }
}

// --- passives and constellations ---

/// A1: the surging bite brings a puffer, twice in a blessing at most.
fn a1(sim: &mut Sim, _: &AttackCb<'_>, &c: &usize) {
    if sim.chars[c].ascension < 1 || state(sim, c).puffers >= 2 {
        return;
    }
    st_of(sim, c).puffers += 1;
    let pick_up = |sim: &mut Sim, &c: &usize| {
        if !sim.blessed(c) {
            return;
        }
        sim.change_nightsoul(c, 20.0, MAX_POINTS);
        let cons = sim.chars[c].cons;
        if cons >= 2 {
            let s = st_of(sim, c);
            s.momentum = (s.momentum + 1).min(FULL);
            if s.puffers == 2 {
                for i in 1..=12 {
                    sim.queue_char_task(c, c, |sim, &c| _ = sim.change_nightsoul(c, 1.0, MAX_POINTS), i * 10);
                }
            }
        }
        if cons >= 4 {
            sim.add_energy(c, "mualani-c4", 8.0);
        }
    };
    sim.queue_char_task(c, c, pick_up, 20);
}

/// C1 raises the first surging bite of a blessing, C6 every one.
fn c1(sim: &mut Sim, c: usize) -> f64 {
    let cons = sim.chars[c].cons;
    let first = std::mem::take(&mut st_of(sim, c).c1_waits);
    if cons >= 6 || cons >= 1 && first { 0.66 } else { 0.0 }
}

impl Kit for Mualani {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension >= 4 {
            sim.subscribe(Ev::NightsoulBurst, "mualani-a4-nightsoul", c, |sim, _, &c| {
                let had = if sim.status_active(c, A4_KEY) { state(sim, c).a4 } else { 0 };
                st_of(sim, c).a4 = (had + 1).min(3);
                sim.add_status(c, A4_KEY, 20 * 60, true);
            });
        }
        if sim.chars[c].cons >= 4 {
            let m = Mod::attack("mualani-c4", -1, (), |_, a, _, _| (a.info.attack_tag == tag::ELEMENTAL_BURST).then(|| one_stat(st::DMGP, 0.75)));
            sim.add_mod(c, m);
        }
        sim.set_num_charges(c, Action::Attack, 1);
        sim.subscribe(Ev::CharacterSwap, "mualani-exit", c, |sim, _, &c| {
            if sim.blessed(c) {
                exit(sim, c);
            }
        });
        sim.subscribe(Ev::Tick, "mualani-surfing", c, |sim, _, &c| surf(sim, c));
        Ok(())
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if a == Action::Attack && sim.blessed(c) && sim.chars[c].charges(a) <= 0 {
            return (false, Failure::SkillCd);
        }
        sim.default_action_ready(c, a, p)
    }

    fn action_stam(&self, sim: &Sim, c: usize, a: Action, _p: &Params) -> f64 {
        if sim.blessed(c) { 0.0 } else { sim.default_action_stam(c, a) }
    }

    fn next_queue_item_is_valid(&self, sim: &Sim, c: usize, _k: usize, a: Action, _p: &Params) -> KResult<()> {
        if a == Action::Charge && sim.blessed(c) {
            return Err("need to use attack right before charge".into());
        }
        sim.default_next_queue_item_is_valid(c, a)
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if sim.blessed(c) {
            return Ok(bite(sim, c, p));
        }
        let n = sim.chars[c].normal_counter as usize;
        let (h, first) = [(11, 11), (9, 8), (31, 31)][n];
        let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Hydro, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        let ap = sim.combat.circle_on_target(sim.primary(), None, 0.7);
        sim.queue_attack(ai, ap, h, h, vec![]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], first);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        // after an attack, a skill or a burst the windup is already in the frames of that action
        let windup = match sim.current_state() {
            AnimState::Idle | AnimState::Dash | AnimState::Jump | AnimState::Walk | AnimState::Swap => 13,
            _ => 0,
        };
        let ai = hit(c, "Charge Attack", tag::EXTRA, Element::Hydro, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 1.0)), 3.5);
        sim.queue_attack(ai, ap, 71 + windup, 71 + windup, vec![]);
        use Action::*;
        let f = table(100, &[(Attack, 73), (Charge, 85), (Skill, 72), (Burst, 73), (Dash, 72), (Jump, 73), (Swap, 71)]);
        Ok(abil_info_offset(f, 71, windup, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        if sim.blessed(c) {
            exit(sim, c);
            let f = table(17, &[(Attack, 7), (Burst, 4), (Dash, 13), (Jump, 12), (Walk, 12), (Swap, 11)]);
            return Ok(abil_info(f, 4, AnimState::Skill));
        }
        sim.queue_char_task(c, c, enter, 2);
        let f = table(69, &[(Attack, 5), (Burst, 6), (Dash, 15), (Jump, 18), (Walk, 19), (Swap, 65)]);
        // the skill does not break a walk
        if sim.current_state() == AnimState::Walk {
            return Ok(abil_info(set(f, Walk, 2), 2, AnimState::Skill));
        }
        Ok(abil_info(f, 5, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let travel = p.get("travel").copied().unwrap_or(70) as i32;
        let ai = soul_hit(c, "Boomsharka-laka", tag::ELEMENTAL_BURST);
        let ap = sim.combat.circle_on_target(sim.primary(), None, 5.0);
        let stacks = if sim.status_active(c, A4_KEY) { state(sim, c).a4 } else { 0 };
        st_of(sim, c).a4 = 0;
        sim.delete_mod(c, A4_KEY);
        let fire = |sim: &mut Sim, (c, stacks, travel, ai, ap): &(usize, i32, i32, AttackInfo, AttackPattern)| {
            let mut ai = ai.clone();
            let snap = sim.snapshot(*c, &mut ai);
            let lands = |sim: &mut Sim, (c, stacks, ai, snap, ap): &(usize, i32, AttackInfo, _, AttackPattern)| {
                let mut ai = ai.clone();
                let mult = t::BURST[sim.chars[*c].talent_burst() as usize] + 0.15 * *stacks as f64;
                ai.flat_dmg = sim.char_max_hp(*c) * mult;
                sim.queue_attack_with_snap(ai, Clone::clone(snap), ap.clone(), 0, vec![]);
            };
            sim.add_task((*c, *stacks, ai, snap, ap.clone()), lands, *travel);
        };
        sim.queue_char_task(c, (c, stacks, travel, ai, ap), fire, BURST_HITMARK);
        sim.set_cd(c, Action::Burst, 15 * 60);
        sim.consume_energy(c, 11);
        use Action::*;
        let f = table(180, &[(Attack, 167), (Skill, 166), (Dash, 167), (Jump, 167), (Walk, 167), (Swap, BURST_HITMARK)]);
        Ok(abil_info(f, BURST_HITMARK, AnimState::Burst))
    }

    fn dash(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if !sim.blessed(c) {
            return Ok(sim.default_dash(c, p));
        }
        spend(sim, c, 10.0);
        use Action::*;
        Ok(abil_info(table(24, &[(Attack, 3), (Skill, 2), (Burst, 4), (Jump, 2), (Walk, 3), (Swap, 1)]), 1, AnimState::Dash))
    }

    fn jump(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if !sim.blessed(c) {
            return sim.default_jump(c, p);
        }
        // a jump out of a dash costs 24 with the dash
        let price = if sim.player.last_action.typ == Action::Dash { 14.0 } else { 2.0 };
        spend(sim, c, price);
        use Action::*;
        Ok(abil_info(table(54, &[(Attack, 4), (Burst, 50), (Dash, 49), (Jump, 50), (Walk, 47), (Swap, 48)]), 4, AnimState::Jump))
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        match fields[0].as_str() {
            "nightsoul" => sim.nightsoul_condition(c, fields),
            "momentum" => Ok(Value::Int(state(sim, c).momentum as i64)),
            _ => Err(format!("invalid character condition: .{}.{}", sim.chars[c].key, fields.join("."))),
        }
    }

    fn animation_start_delay(&self, sim: &Sim, c: usize, k: &str) -> i32 {
        let first = k == "xingqiu-n0";
        match (sim.blessed(c), state(sim, c).momentum == FULL) {
            (true, true) => if first { 44 } else { 37 },
            (true, false) => if first { 11 } else { 9 },
            _ => 11,
        }
    }
}
