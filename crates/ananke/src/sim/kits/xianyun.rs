//! Xianyun (anemo, catalyst): her skill is a series of up to three leaps that ends with a plunge, and after her burst
//! the active character jumps high and can plunge, with a hit of the Starwicker on top.

use std::collections::BTreeMap;

use super::{PLAYER, abil, abil_info, abil_info_offset, attack_info, falls, hit, normal_cancel, one_stat, set, table};
use crate::num::{Real, num};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackCb, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::player::XIANYUN_JUMP_KEY;
use crate::sim::tables::{icd, xianyun as t};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Xianyun;

#[derive(Clone, Default)]
struct State {
    /// Leaps made in this skill.
    leaps: usize,
    /// The last leap; if she doesn't plunge after it, the cooldown is shorter.
    leapt: i32,
    /// The skill was free (C6) and gives no particles.
    free: bool,
    /// Enemies already hit by the leaps of this skill.
    touched: Vec<usize>,
    /// A1: stacks of every character.
    boost: Vec<i64>,
    /// A4: her attack, looked at every half a second.
    atk: f64,
    watch: i32,
    /// Plunges that the Starwicker still helps.
    help: i64,
}

crate::canon_struct!(State { leaps, free, touched, boost, atk, help } time { leapt, watch });

const CLOUD_KEY: &str = "cloud-transmogrification";
const BURST_KEY: &str = "xianyun-burst";
const PARTICLE_ICD_KEY: &str = "xianyun-particle-icd";
/// One plunge spends one stack, however many hits it has.
const LOSS_KEY: &str = "xianyun-burst-loss-icd";
const A1_KEY: &str = "xianyun-a1";
const A4_KEY: &str = "xianyun-a4-window";
const A4_ICD_KEY: &str = "xianyun-a4-icd";
const C2_KEY: &str = "xianyun-c2";
const C4_ICD_KEY: &str = "xianyun-c4-icd";
const C6_KEY: &str = "xianyun-c6";

const ATTACK_HITMARKS: [i32; 4] = [12, 14, 34, 38];
const CHARGE_HITMARK: i32 = 56;
/// How long she stays in the air after every leap.
const LEAP_TIME: [i32; 3] = [220, 238, 179];
const WAVE_HITMARKS: [i32; 3] = [35, 40, 46];
const WAVE_RADIUS: [f64; 3] = [4.0, 5.0, 6.5];
const BURST_TIME: i32 = 960;
const A1_TIME: i32 = 1200;

fn attack_frames() -> [Frames; 4] {
    use Action::*;
    let h = ATTACK_HITMARKS;
    [
        set(set(normal_cancel(h[0], 34), Attack, 17), Charge, 17),
        set(set(normal_cancel(h[1], 38), Attack, 24), Charge, 23),
        set(set(normal_cancel(h[2], 65), Attack, 40), Charge, 40),
        set(normal_cancel(h[3], 93), Attack, 91),
    ]
}

fn leap_frames(n: usize) -> Frames {
    use Action::*;
    match n {
        0 => table(244, &[(Attack, 221), (Skill, 14), (Burst, 40), (Dash, 39), (Jump, 41), (Walk, 43), (Swap, 36), (HighPlunge, 14), (LowPlunge, 14)]),
        1 => table(243, &[(Skill, 15), (Burst, 60), (Dash, 60), (Jump, 60), (Walk, 66), (Swap, 59), (HighPlunge, 15), (LowPlunge, 15)]),
        _ => table(178, &[(Skill, 128), (Burst, 126), (Dash, 130), (Jump, 129), (Walk, 125), (Swap, 126), (HighPlunge, 18), (LowPlunge, 18)]),
    }
}

fn wave_frames(n: usize) -> Frames {
    use Action::*;
    match n {
        0 => table(65, &[(Attack, 57), (Charge, 49), (Skill, 56), (Burst, 54), (Dash, 51), (Jump, 56), (Swap, 49)]),
        1 => table(70, &[(Attack, 60), (Charge, 54), (Skill, 55), (Burst, 61), (Dash, 55), (Jump, 62), (Swap, 53)]),
        _ => table(76, &[(Attack, 66), (Charge, 60), (Skill, 64), (Burst, 67), (Dash, 63), (Jump, 68), (Swap, 62)]),
    }
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 70.0;
    ch.normal_hit_num = 4;
    ch.skill_con = 5;
    ch.burst_con = 3;
    ch.body = super::body("xianyun");
    ch.state = Box::new(State { leapt: -1, watch: -1, ..State::default() });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn travel(p: &Params) -> i32 {
    p.get("travel").copied().unwrap_or(10) as i32
}

// --- the skill ---

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 12, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("xianyun", 5.0, Element::Anemo, d);
    }
}

/// A1: every enemy hit by the wave gives the whole party a stack for twenty seconds.
fn a1(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() != TargetKind::Enemy {
        return;
    }
    for i in 0..sim.chars.len() {
        sim.add_status(i, A1_KEY, A1_TIME, true);
        stack(sim, c, i, 1);
        sim.queue_char_task(i, (c, i), |sim, &(c, i)| stack(sim, c, i, -1), A1_TIME);
    }
}

fn stack(sim: &mut Sim, c: usize, i: usize, by: i64) {
    let n = &mut st_of(sim, c).boost[i];
    *n += by;
    let n = (*n).min(4);
    sim.chars[i].set_tag(A1_KEY, n);
}

/// C4: the wave heals the party, and the more leaps the better.
fn c4(sim: &mut Sim, a: &AttackCb<'_>, &(c, share): &(usize, f64)) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, C4_ICD_KEY) {
        let amount = sim.char_total_atk(c) * share;
        sim.heal_all(c, amount);
        sim.add_status(c, C4_ICD_KEY, 300, true);
    }
}

/// The plunge out of the leaps.
fn wave(sim: &mut Sim, c: usize) -> ActionInfo {
    let n = state(sim, c).leaps - 1;
    let land = |sim: &mut Sim, &(c, n): &(usize, usize)| {
        let cons = sim.chars[c].cons;
        let mut ai = hit(c, format!("Driftcloud Wave ({} Leaps)", n + 1), tag::PLUNGE, Element::Anemo, t::LEAP[n][sim.chars[c].talent_skill() as usize]);
        let mut snap = sim.snapshot(c, &mut ai);
        if cons >= 6 {
            snap.stats[st::CD] += [0.15, 0.35, 0.7][n];
        }
        let ap = sim.circle_on_player(None, WAVE_RADIUS[n]);
        let paid = if state(sim, c).free { None } else { cb(c, particles) };
        let a1 = if sim.chars[c].ascension >= 1 { cb(c, a1) } else { None };
        let c4 = if cons >= 4 { cb((c, [0.5, 0.8, 1.5][n]), c4) } else { None };
        sim.queue_attack_with_snap(ai, snap, ap, 0, vec![paid, a1, c4]);
        sim.delete_mod(c, CLOUD_KEY);
        let s = st_of(sim, c);
        s.leaps = 0;
        s.touched.clear();
        s.leapt = -1;
    };
    sim.queue_char_task(c, (c, n), land, WAVE_HITMARKS[n]);
    let f = wave_frames(n);
    abil_info(f, f[Action::Charge as usize], AnimState::PlungeAttack)
}

// --- the burst ---

fn watch_atk(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    if st_of(sim, c).watch == src {
        st_of(sim, c).atk = sim.char_total_atk(c).pin();
        sim.add_task((c, At(src)), watch_atk, 30);
    }
}

fn open(sim: &mut Sim, &c: &usize) {
    let l = sim.chars[c].talent_burst() as usize;
    let ai = hit(c, "Stars Gather at Dusk (Initial)", tag::ELEMENTAL_BURST, Element::Anemo, t::BURST[l]);
    let ap = sim.circle_on_player(None, 7.0);
    sim.queue_attack(ai, ap, 0, 0, vec![]);
    let amount = sim.char_total_atk(c) * t::HEAL_INSTANT_P[l] + t::HEAL_INSTANT_FLAT[l];
    sim.heal_all(c, amount);
    sim.add_status(c, BURST_KEY, BURST_TIME, false);
    if sim.chars[c].cons >= 6 {
        sim.add_status(c, C6_KEY, BURST_TIME, true);
        sim.chars[c].set_tag(C6_KEY, 8);
    }
    for i in 0..sim.chars.len() {
        sim.add_status(i, XIANYUN_JUMP_KEY, BURST_TIME, false);
    }
    st_of(sim, c).help = 8;
    for n in 0..7 {
        let heal = |sim: &mut Sim, &c: &usize| {
            let l = sim.chars[c].talent_burst() as usize;
            let amount = sim.char_total_atk(c) * t::HEAL_DOT_P[l] + t::HEAL_DOT_FLAT[l];
            sim.heal_all(c, amount);
        };
        sim.add_task(c, heal, 4 + 150 * n);
    }
    if sim.chars[c].ascension >= 4 {
        let f = sim.f;
        st_of(sim, c).watch = f;
        watch_atk(sim, &(c, At(f)));
    }
}

/// The landing of the active character: the Starwicker hits too and spends a stack.
fn landed(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Attack(atk) = a else { return };
    // the plunges of Raiden's burst are its damage and not that of a plunge
    let plunge = atk.info.attack_tag == tag::PLUNGE || atk.info.abil.contains("Low Plunge") || atk.info.abil.contains("High Plunge");
    let k = sim.player.active;
    if !plunge || atk.info.durability == 0.0 || atk.info.actor != k || !sim.status_active(k, XIANYUN_JUMP_KEY) || state(sim, c).help <= 0 || sim.status_active(c, LOSS_KEY) {
        return;
    }
    sim.add_status(c, LOSS_KEY, 3, false);
    let mut ai = hit(c, "Starwicker", tag::ELEMENTAL_BURST, Element::Anemo, t::BURST_DOT[sim.chars[c].talent_burst() as usize]);
    ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
    let ap = sim.circle_on_player(None, 4.8);
    sim.queue_attack(ai, ap, 5, 5, vec![]);
    st_of(sim, c).help -= 1;
    if state(sim, c).help == 0 {
        for i in 0..sim.chars.len() {
            sim.delete_mod(i, XIANYUN_JUMP_KEY);
        }
    }
    sim.add_status(c, A4_KEY, 1, false);
}

impl Kit for Xianyun {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        let party = sim.chars.len();
        st_of(sim, c).boost = vec![0; party];
        for i in 0..party {
            let m = Mod::attack("xianyun-a1-buff", -1, (c, i), |sim, a, _, &(c, i)| {
                let n = state(sim, c).boost[i];
                (a.info.attack_tag == tag::PLUNGE && n > 0).then(|| one_stat(st::CR, 0.02 + 0.02 * n.min(4) as f64))
            });
            sim.add_mod(i, m);
        }
        if sim.chars[c].ascension >= 4 {
            sim.subscribe(Ev::EnemyHit, "xianyun-starwicker-hook", c, |sim, a, &c| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.attack_tag != tag::PLUNGE || atk.info.durability == 0.0 || !sim.status_active(c, A4_KEY) || sim.status_active(c, A4_ICD_KEY) {
                    return;
                }
                let (share, most) = if sim.chars[c].cons >= 2 { (4.0, 18000.0) } else { (2.0, 9000.0) };
                atk.info.flat_dmg += num((state(sim, c).atk * share).min(most));
                sim.add_status(c, A4_ICD_KEY, 24, true);
            });
        }
        if sim.chars[c].cons >= 1 {
            sim.set_num_charges(c, Action::Skill, 2);
        }
        sim.subscribe(Ev::ApplyAttack, "xianyun-starwicker-plunge-hook", c, landed);
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Anemo, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, if n == 3 { 1.0 } else { 0.8 });
        let h = ATTACK_HITMARKS[n];
        sim.queue_attack(ai, ap, h, h + travel(p), vec![]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let ai = hit(c, "Charge Attack", tag::EXTRA, Element::Anemo, t::CHARGED[sim.chars[c].talent_attack() as usize]);
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 3.0);
        let windup = if sim.current_state() == AnimState::NormalAttack { 14 } else { 0 };
        let h = CHARGE_HITMARK - windup;
        sim.queue_attack(ai, ap, h, h + travel(p), vec![]);
        use Action::*;
        let f = table(73, &[(Attack, 62), (Charge, 61), (Skill, 62), (Burst, 61), (Dash, CHARGE_HITMARK), (Jump, CHARGE_HITMARK), (Swap, CHARGE_HITMARK)]);
        Ok(abil_info_offset(f, CHARGE_HITMARK, -windup, AnimState::ChargeAttack))
    }

    /// The first leap, or the next one; a fourth starts a new skill.
    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if !sim.status_active(c, CLOUD_KEY) || state(sim, c).leaps == 3 {
            let free = sim.status_active(c, C6_KEY);
            if free {
                let left = sim.chars[c].tag(C6_KEY) - 1;
                sim.chars[c].set_tag(C6_KEY, left);
                if left <= 0 {
                    sim.delete_mod(c, C6_KEY);
                }
            } else {
                sim.set_cd(c, Action::Skill, 720);
            }
            let s = st_of(sim, c);
            s.leaps = 0;
            s.free = free;
            s.touched.clear();
        }
        if sim.chars[c].cons >= 2 {
            sim.add_mod(c, Mod::stat_const(C2_KEY, 900, Some(st::ATKP), one_stat(st::ATKP, 0.2)).hitlag());
        }
        let mut ai = hit(c, "Skyladder", tag::ELEMENTAL_ART, Element::Anemo, t::SKILL_PRESS[sim.chars[c].talent_skill() as usize]);
        ai.durability = 0.0;
        let near = sim.circle_on_player(None, 1.5);
        for e in sim.combat.enemies_within(&near) {
            if !state(sim, c).touched.contains(&e) {
                let ap = sim.combat.single_target(sim.combat.enemies[e].base.key);
                sim.queue_attack(ai.clone(), ap, 3, 3, vec![]);
                st_of(sim, c).touched.push(e);
            }
        }
        let (n, f) = (state(sim, c).leaps, sim.f);
        st_of(sim, c).leapt = f;
        let waste = |sim: &mut Sim, &(c, At(src)): &(usize, At)| {
            if state(sim, c).leapt == src {
                sim.reduce_action_cooldown(c, Action::Skill, 180);
            }
        };
        sim.queue_char_task(c, (c, At(f)), waste, LEAP_TIME[n]);
        sim.add_status(c, CLOUD_KEY, LEAP_TIME[n], true);
        st_of(sim, c).leaps += 1;
        let f = leap_frames(n);
        Ok(abil_info(f, f[Action::HighPlunge as usize], AnimState::Skill))
    }

    fn high_plunge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if sim.status_active(c, CLOUD_KEY) { Ok(wave(sim, c)) } else { falls::plunge(self, sim, c, p, true) }
    }

    fn low_plunge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if sim.status_active(c, CLOUD_KEY) { Ok(wave(sim, c)) } else { falls::plunge(self, sim, c, p, false) }
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.set_cd(c, Action::Burst, 1080);
        sim.consume_energy(c, 18);
        sim.queue_char_task(c, c, open, 75);
        let f = set(set(set(abil(101), Action::Jump, 103), Action::Charge, 102), Action::Swap, 99);
        let mut r = abil_info(f, 99, AnimState::Burst);
        r.animation_length = 103;
        Ok(r)
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        let cloud = sim.status_active(c, CLOUD_KEY);
        match a {
            Action::Skill if (cloud || sim.status_active(c, C6_KEY)) && state(sim, c).leaps < 3 => (true, Failure::None),
            Action::Attack | Action::Charge if cloud => (false, Failure::None),
            _ => sim.default_action_ready(c, a, p),
        }
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        match fields[0].as_str() {
            "adeptal-assistance" => Ok(Value::Int(state(sim, c).help)),
            _ => Err(format!("invalid character condition: .{}.{}", sim.chars[c].key, fields.join("."))),
        }
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, _k: &str) -> i32 {
        10
    }
}
