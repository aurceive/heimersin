//! Neuvillette (hydro, catalyst): his charged attack is a beam that hits many times and takes a share of his max HP.
//! Sourcewater Droplets make the beam start sooner and heal him. Everything of his but the normal attacks grows with
//! his max HP.
//!
//! In the game droplets fall at random points; here every one lies in the middle of its area. He reaches them all the
//! same, and the hits of the burst reach whatever is close to the target.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, normal_cancel, one_stat, pt, set, table};
use crate::num::{Num, num};
use crate::sim::action::{ActionInfo, Frames, removed_fn};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackInfo, AttackPattern, Gadget, GadgetTyp, Pos, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::geom::{Point, offset_point};
use crate::sim::mods::{Kind, Mod, stat_fn};
use crate::sim::tables::{icd, neuvillette as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Neuvillette;

#[derive(Clone, Default)]
struct State {
    /// The frame he came to the field: a beam cut short leaves what is left of the swap cooldown.
    came: i32,
    /// When the beam begins and how long it lasts; C6 makes it longer.
    beam: i32,
    beam_len: i32,
    /// Frames before the beam that the droplets have not taken away.
    evaluation: i32,
    /// How long the beam lasts up to its next hit, and the same if C6 comes to help after the last one is known.
    until_hit: i32,
    until_hit_c6: i32,
    /// The beam was stopped by the number of its hits: only some actions can follow.
    cut: bool,
    /// The skill has yet to hit someone and leave its droplets.
    drops: bool,
}

crate::canon_struct!(State { beam_len, evaluation, until_hit, until_hit_c6, cut, drops } time { came, beam });

const BEAM: &str = "Charged Attack: Equitable Judgment";
const PARTICLE_ICD_KEY: &str = "neuvillette-particle-icd";
const THORN_ICD_KEY: &str = "neuvillette-aligned-icd";
const C4_ICD_KEY: &str = "neuvillette-c4-icd";
const C6_ICD_KEY: &str = "neuvillette-c6-icd";

const ATTACK_HITMARKS: [i32; 3] = [19, 16, 32];
const ATTACK_RADII: [f64; 3] = [1.0, 1.0, 1.5];
const SKILL_HITMARK: i32 = 23;
const THORN_HITMARK: i32 = 60;
const BURST_HITMARKS: [i32; 3] = [95, 135, 154];
const SHORT_HITMARK: i32 = 27;

/// He can stop charging from this frame on; droplets are taken at the same time.
const CHARGE_START: i32 = 3;
const WINDUP: i32 = 14;
const EVALUATION: i32 = 209;
/// How much sooner the beam starts with one droplet and more.
const SOONER: [i32; 4] = [0, 57, 111, 209];
const BEAM_LEN: i32 = 173;
/// The swap is closed while the beam goes.
const NO_SWAP: i32 = i16::MAX as i32;

/// Reactions that give a stack of A1, each its own.
const A1: [(Ev, &str); 9] = [
    (Ev::Bloom, "neuvillette-a1-bloom"),
    (Ev::LunarBloom, "neuvillette-a1-lunarbloom"),
    (Ev::CrystallizeHydro, "neuvillette-a1-crystallize-hydro"),
    (Ev::ElectroCharged, "neuvillette-a1-electro-charged"),
    (Ev::LunarCharged, "neuvillette-a1-lunar-charged"),
    (Ev::LunarCrystallize, "neuvillette-a1-lunar-crystallize"),
    (Ev::Frozen, "neuvillette-a1-frozen"),
    (Ev::SwirlHydro, "neuvillette-a1-swirl-hydro"),
    (Ev::Vaporize, "neuvillette-a1-vaporize"),
];
const A1_MULT: [f64; 4] = [1.0, 1.1, 1.25, 1.6];

/// Where the droplets of the skill fall when the first enemy hit is close, farther and far.
const SKILL_DROPLETS: [[(f64, f64); 3]; 3] =
    [[(-1.0, 3.0), (0.0, 3.8), (1.0, 3.0)], [(-2.0, 7.0), (0.0, 8.0), (2.0, 7.0)], [(-3.0, 10.0), (0.0, 11.0), (3.0, 10.0)]];
const BURST_DROPLETS: [&[(f64, f64)]; 3] = [&[(0.0, 7.0), (-1.0, 7.5), (0.8, 6.5)], &[(-3.5, 7.5), (-2.5, 6.0)], &[(3.3, 6.0)]];
/// Where the two waterfalls strike: near the target, or before him if it is far.
const WATERFALLS: [(f64, (f64, f64)); 2] = [(1.5, (-3.0, 7.5)), (-1.5, (4.0, 6.0))];

fn attack_frames() -> [Frames; 3] {
    let f = |hit, all, attack, charge| set(set(normal_cancel(hit, all), Action::Attack, attack), Action::Charge, charge);
    [f(19, 36, 29, 20), f(16, 33, 31, 22), set(f(32, 62, 62, 51), Action::Walk, 61)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 70.0;
    ch.normal_hit_num = 3;
    ch.normal_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("neuvillette");
    ch.state = Box::new(State::default());
    Ok(())
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

/// A hydro hit that takes a share of his max HP.
fn hp_hit(sim: &Sim, c: usize, abil: impl Into<String>, attack_tag: u8, share: f64) -> AttackInfo {
    let mut ai = hit(c, abil, attack_tag, Element::Hydro, 0.0);
    ai.flat_dmg = sim.char_max_hp(c) * share;
    ai
}

/// Stacks of A1; C1 gives one for nothing.
fn stacks(sim: &Sim, c: usize) -> usize {
    let ch = &sim.chars[c];
    if ch.ascension < 1 {
        return 0;
    }
    let reactions = A1.iter().filter(|x| sim.status_active(c, x.1)).count();
    (reactions + (ch.cons >= 1) as usize).min(3)
}

/// A4: up to 30% of hydro damage for the HP above 30% of the max.
fn a4_bonus(sim: &Sim, c: usize) -> Num {
    ((sim.hp_ratio(c) - 0.3) * 0.6).max(0.0).min(0.3)
}

// --- droplets ---

fn drop_at(sim: &mut Sim, (x, y): (f64, f64)) {
    let p = &sim.combat.player;
    let mut g = Gadget::new(sim, offset_point(p.pos(), pt(x, y), p.direction), 1.0, GadgetTyp::SourcewaterDroplet);
    g.duration = 878;
    sim.add_gadget(g);
}

fn droplets_in(sim: &Sim, areas: &[AttackPattern]) -> Vec<i32> {
    let near = |g: &&Gadget| g.typ == GadgetTyp::SourcewaterDroplet && areas.iter().any(|a| g.base.within(a));
    sim.combat.gadgets.iter().flatten().filter(near).map(|g| g.base.key).collect()
}

/// The droplets he can take before the beam.
fn droplets(sim: &Sim) -> Vec<i32> {
    let ahead = sim.combat.circle_on_target_fan(PLAYER, None, 14.0, 80.0);
    droplets_in(sim, &[sim.box_on_player(Some(pt(0.0, -7.0)), 8.0, 18.0), ahead])
}

/// The droplets C6 can take during the beam.
fn droplets_c6(sim: &Sim) -> Vec<i32> {
    droplets_in(sim, &[sim.circle_on_player(None, 15.0)])
}

fn take(sim: &mut Sim, c: usize, key: i32) {
    sim.kill_gadget(key);
    sim.queue_char_task(c, c, |sim, &c| sim.heal_self_through(c, num(0.16)), 5);
}

fn take_three(sim: &mut Sim, c: usize) -> usize {
    let all = droplets(sim);
    let n = all.len().min(3);
    all[..n].iter().for_each(|&k| take(sim, c, k));
    n
}

// --- the beam ---

/// Frames between the previous hit of the beam and this one, counted from 1.
fn hit_delay(n: i64) -> i32 {
    match n {
        1 => 6,
        2 => 22,
        _ => 25,
    }
}

fn end_lag() -> Frames {
    use Action::*;
    table(51, &[(Walk, 36), (Charge, 30), (Swap, 27), (Burst, 0), (Skill, 0), (Dash, 0), (Jump, 0)])
}

fn beam_hit(sim: &mut Sim, c: usize) {
    let share = t::CHARGE_JUDGEMENT[sim.chars[c].talent_attack() as usize];
    let mut ai = hp_hit(sim, c, BEAM, tag::EXTRA, share);
    ai.flat_dmg = ai.flat_dmg * A1_MULT[stacks(sim, c)];
    ai.icd_tag = icd::TAG_EXTRA_ATTACK;
    ai.strike_type = StrikeType::Pierce;
    let ap = sim.box_on_player(None, 3.5, 15.0);
    let c6 = if sim.chars[c].cons >= 6 { cb(c, |sim, a, &c| c6_currents(sim, c, a.target.kind())) } else { None };
    sim.queue_attack(ai, ap, 0, 0, vec![c6]);
}

/// Hit number `n` of the beam that began at `src`, at most `max` of them (0 — while it lasts). `last` — the hit at the
/// very end.
fn tick(sim: &mut Sim, &(c, At(src), n, max, last): &(usize, At, i64, i64, bool)) {
    let s = state(sim, c);
    let (len, until_hit) = (s.beam_len, s.until_hit);
    if s.beam != src || sim.f > src + len {
        return;
    }
    if last {
        if sim.f == src + len {
            beam_hit(sim, c);
            sim.player.swap_cd = end_lag()[Action::Swap as usize];
        } else {
            // C6 has made the beam longer: the ordinary hit queued along with this one goes on
            let s = st_of(sim, c);
            s.until_hit = s.until_hit_c6;
        }
        return;
    }
    beam_hit(sim, c);
    if n == max {
        st_of(sim, c).cut = true;
        return;
    }
    let delay = hit_delay(n + 1);
    let next = sim.f - src + delay;
    sim.add_task((c, At(src), n + 1, max, false), tick, delay);
    if next > len {
        sim.add_task((c, At(src), n + 1, max, true), tick, len - until_hit);
        let s = st_of(sim, c);
        (s.until_hit, s.until_hit_c6) = (len, next);
    } else {
        st_of(sim, c).until_hit = next;
    }
}

/// The beam takes 8% of his max HP twice a second while he has more than half.
fn pay(sim: &mut Sim, c: usize, src: i32) {
    let s = state(sim, c);
    if s.beam != src || sim.f > src + s.beam_len {
        return;
    }
    if sim.hp_ratio(c) > 0.5 {
        sim.drain(c, 0.08);
    }
    sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| pay(sim, c, src), 30);
}

/// The frame he lets go of the charge: droplets are taken and the beginning of the beam is known.
fn judge(sim: &mut Sim, c: usize, max: i64) {
    let left = EVALUATION - SOONER[take_three(sim, c)];
    let src = sim.f + left;
    let s = st_of(sim, c);
    (s.evaluation, s.beam, s.beam_len) = (left, src, BEAM_LEN);
    if sim.chars[c].cons >= 6 {
        sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| c6_droplet(sim, c, src), left);
    }
    sim.player.swap_cd = NO_SWAP;
    sim.add_task((c, At(src), 1, max, false), tick, left + hit_delay(1));
    sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| pay(sim, c, src), left + 40);
}

/// The charge let go too soon: droplets are taken, and the attack is an ordinary one.
fn short(sim: &mut Sim, c: usize, windup: i32) -> ActionInfo {
    let strike = |sim: &mut Sim, &c: &usize| {
        take_three(sim, c);
        let price = 50.0 * (1.0 + sim.stam_percent_mod(Action::Charge)).max(0.0);
        if sim.player.stam <= price {
            return;
        }
        sim.use_stam(price, Action::Charge);
        let mut ai = hit(c, "Charge Attack", tag::EXTRA, Element::Hydro, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        ai.strike_type = StrikeType::Pierce;
        let ap = sim.box_on_player(None, 3.0, 8.0);
        let d = SHORT_HITMARK - CHARGE_START;
        sim.queue_attack(ai, ap, d, d, vec![]);
    };
    sim.queue_char_task(c, c, strike, windup + CHARGE_START);
    use Action::*;
    let f = table(87, &[(Charge, 69), (Skill, 26), (Burst, 27), (Dash, 25), (Jump, 26), (Walk, 61), (Swap, 58)]);
    super::abil_info_offset(f, 25, windup, AnimState::ChargeAttack)
}

// --- constellations ---

fn c4(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Heal { to, .. } = *a else { return };
    if to != c || sim.player.active != c || sim.status_active(c, C4_ICD_KEY) {
        return;
    }
    sim.add_status(c, C4_ICD_KEY, 4 * 60, true);
    drop_at(sim, (0.0, 8.0));
}

/// C6: a droplet makes the beam a second longer when it is about to end.
fn c6_droplet(sim: &mut Sim, c: usize, src: i32) {
    let s = state(sim, c);
    if s.beam != src || sim.f > src + s.until_hit {
        return;
    }
    if src + s.beam_len - sim.f <= 60 {
        if let Some(&k) = droplets_c6(sim).first() {
            take(sim, c, k);
            st_of(sim, c).beam_len += 60;
        }
    }
    sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| c6_droplet(sim, c, src), 18);
}

/// C6: two currents more every two seconds of the beam.
fn c6_currents(sim: &mut Sim, c: usize, target: TargetKind) {
    if target != TargetKind::Enemy || sim.status_active(c, C6_ICD_KEY) {
        return;
    }
    sim.add_status(c, C6_ICD_KEY, 120, true);
    let mut ai = hp_hit(sim, c, format!("{BEAM} (C6)"), tag::EXTRA, 0.1);
    ai.flat_dmg = ai.flat_dmg * A1_MULT[stacks(sim, c)];
    ai.icd_tag = icd::TAG_NEUVILLETTE_C6;
    ai.strike_type = StrikeType::Pierce;
    let ap = sim.combat.circle_on_target(sim.primary(), None, 0.5);
    sim.queue_attack(ai.clone(), ap.clone(), 29, 29, vec![]);
    sim.queue_attack(ai, ap, 29, 29, vec![]);
}

// --- the skill and the burst ---

fn thorn(sim: &mut Sim, c: usize, at: Point) {
    if sim.status_active(c, THORN_ICD_KEY) {
        return;
    }
    sim.add_status(c, THORN_ICD_KEY, 600, true);
    let mut ai = hit(c, "Spiritbreath Thorn (neuvillette)", tag::ELEMENTAL_ART, Element::Hydro, t::THORN[sim.chars[c].talent_skill() as usize]);
    ai.durability = 0.0;
    ai.strike_type = StrikeType::Spear;
    ai.hitlag_factor = 0.01;
    ai.can_be_defense_halted = true;
    let ap = sim.combat.circle_on_target(Pos::Point(at), None, 4.5);
    let d = THORN_HITMARK - SKILL_HITMARK;
    sim.queue_attack(ai, ap, d, d, vec![]);
}

/// Hit number `i` of the burst, each with its droplets.
fn burst_hit(sim: &mut Sim, (i, ai): &(usize, AttackInfo)) {
    let i = *i;
    BURST_DROPLETS[i].iter().for_each(|&p| drop_at(sim, p));
    let ap = if i == 0 {
        sim.circle_on_player(Some(pt(0.0, 1.0)), 8.0)
    } else {
        let (by_target, (x, y)) = WATERFALLS[i - 1];
        let (primary, near) = (sim.combat.primary_target(), sim.circle_on_player(None, 10.0));
        let b = sim.combat.base(primary).expect("primary target");
        let p = &sim.combat.player;
        let at = if b.within(&near) { offset_point(b.pos(), pt(by_target, 0.0), b.direction) } else { offset_point(p.pos(), pt(x, y), p.direction) };
        sim.combat.circle_on_target(Pos::Point(at), None, 5.0)
    };
    sim.queue_attack(ai.clone(), ap, 0, 0, vec![]);
}

fn not_after_cut(sim: &Sim, c: usize, what: &str) -> KResult<()> {
    if state(sim, c).cut { Err(format!("neuvillette: {what} cannot stop his charged attack")) } else { Ok(()) }
}

impl Kit for Neuvillette {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        let (asc, cons) = (sim.chars[c].ascension, sim.chars[c].cons);
        if asc >= 1 {
            for (ev, key) in A1 {
                sim.subscribe(ev, key, (c, key), |sim, a, &(c, key)| {
                    if matches!(a, Args::Hit { target, .. } if target.kind() == TargetKind::Enemy) {
                        sim.add_status(c, key, 30 * 60, true);
                    }
                });
            }
        }
        if asc >= 4 {
            let amount = stat_fn(c, |sim, &c| Some(one_stat(st::HYDROP, a4_bonus(sim, c))));
            sim.add_mod(c, Mod::new("neuvillette-a4", -1, Kind::Stat { stat: Some(st::HYDROP), extra: true, amount }));
        }
        if asc >= 1 && cons >= 2 {
            let m = Mod::attack("neuvillette-c2", -1, c, |sim, atk, _, &c| {
                atk.info.abil.contains(BEAM).then(|| one_stat(st::CD, 0.14 * stacks(sim, c) as f64))
            });
            sim.add_mod(c, m);
        }
        if cons >= 4 {
            sim.subscribe(Ev::Heal, "neuvillette-c4", c, c4);
        }
        sim.subscribe(Ev::CharacterSwap, "neuvillette-swap", c, |sim, a, &c| {
            if matches!(a, Args::Swap { next, .. } if *next == c) {
                st_of(sim, c).came = sim.f;
            }
        });
        Ok(())
    }

    fn action_stam(&self, sim: &Sim, c: usize, a: Action, _p: &Params) -> f64 {
        if a == Action::Charge { 0.0 } else { sim.default_action_stam(c, a) }
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        not_after_cut(sim, c, "a normal attack")?;
        let n = sim.chars[c].normal_counter as usize;
        let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Hydro, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        let ap = sim.combat.circle_on_target(sim.primary(), None, ATTACK_RADII[n]);
        let h = ATTACK_HITMARKS[n];
        sim.queue_attack(ai, ap, h, h, vec![]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        not_after_cut(sim, c, "another one")?;
        use AnimState::*;
        let windup = if matches!(sim.current_state(), Idle | Dash | Jump | Walk | Swap) { WINDUP } else { 0 };
        if p.get("short").is_some_and(|&x| x != 0) {
            return Ok(short(sim, c, windup));
        }
        let max = p.get("ticks").map_or(0, |&x| x.max(1));
        let s = st_of(sim, c);
        (s.beam_len, s.until_hit, s.evaluation) = (0, hit_delay(1), 0);
        let begin = windup + CHARGE_START;
        sim.queue_char_task(c, (c, max), |sim, &(c, max)| judge(sim, c, max), begin);
        let frames = |sim: &Sim, a: Action, &(c, begin): &(usize, i32)| {
            let s = state(sim, c);
            begin + s.evaluation + s.until_hit + end_lag()[a as usize]
        };
        // nothing limits how long C6 can hold the beam
        let mut r = ActionInfo::new((c, begin), frames, 1200, begin, ChargeAttack);
        r.on_removed = Some(removed_fn(c, |sim, next, &c| {
            if matches!(next, Skill | Burst | Dash | Jump) {
                sim.player.swap_cd = (sim.player.swap_icd - (sim.f - state(sim, c).came)).max(0);
            }
        }));
        Ok(r)
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let s = st_of(sim, c);
        (s.cut, s.drops) = (false, true);
        let ai = hp_hit(sim, c, "O Tears, I Shall Repay", tag::ELEMENTAL_ART, t::SKILL[sim.chars[c].talent_skill() as usize]);
        let at = sim.combat.pos_of(sim.primary());
        let ap = sim.combat.circle_on_target(Pos::Point(at), None, 6.0);
        let drops = cb(c, |sim, a, &c| {
            if a.target.kind() != TargetKind::Enemy || !std::mem::take(&mut st_of(sim, c).drops) {
                return;
            }
            let b = sim.combat.base(a.target).expect("the enemy hit");
            let me = Pos::Point(sim.combat.player.pos());
            let far = [5.0, 10.0].iter().take_while(|&&r| !b.within(&sim.combat.circle_on_target(me, None, r))).count();
            SKILL_DROPLETS[far].iter().for_each(|&p| drop_at(sim, p));
        });
        let particles = cb(c, |sim, a, &c| {
            if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
                sim.add_status(c, PARTICLE_ICD_KEY, 18, true);
                let d = sim.chars[c].particle_delay;
                sim.queue_particle("neuvillette", 4.0, Element::Hydro, d);
            }
        });
        sim.queue_attack(ai, ap, SKILL_HITMARK, SKILL_HITMARK, vec![drops, particles]);
        sim.queue_char_task(c, (c, at), |sim, &(c, at)| thorn(sim, c, at), SKILL_HITMARK);
        sim.set_cd_with_delay(c, Action::Skill, 12 * 60, 20);
        use Action::*;
        Ok(abil_info(table(42, &[(Charge, 21), (Burst, 30), (Dash, 29), (Jump, 32), (Walk, 41), (Swap, 29)]), 21, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        st_of(sim, c).cut = false;
        let lvl = sim.chars[c].talent_burst() as usize;
        for (i, h) in BURST_HITMARKS.into_iter().enumerate() {
            let (name, share) = if i == 0 { ("Skill DMG", t::BURST[lvl]) } else { ("Waterfall DMG", t::BURST_WATERFALL[lvl]) };
            let mut ai = hp_hit(sim, c, format!("O Tides, I Have Returned: {name}"), tag::ELEMENTAL_BURST, share);
            ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
            sim.queue_char_task(c, (i, ai), burst_hit, h);
        }
        sim.set_cd(c, Action::Burst, 18 * 60);
        sim.consume_energy(c, 4);
        use Action::*;
        Ok(abil_info(table(135, &[(Charge, 133), (Skill, 127), (Dash, 127), (Jump, 128), (Walk, 134), (Swap, 120)]), 120, AnimState::Burst))
    }

    fn dash(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        st_of(sim, c).cut = false;
        Ok(sim.default_dash(c, p))
    }

    fn jump(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        st_of(sim, c).cut = false;
        sim.default_jump(c, p)
    }

    fn walk(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        not_after_cut(sim, c, "walking")?;
        let f = p.get("f").copied().unwrap_or(1) as i32;
        Ok(ActionInfo::new(f, |_, _, &f| f, f, f, AnimState::Walk))
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        match fields[0].as_str() {
            "droplets" => Ok(Value::Int(droplets(sim).len() as i64)),
            "droplets-c6" => Ok(Value::Int(droplets_c6(sim).len() as i64)),
            _ => Err(format!("invalid character condition: .{}.{}", sim.chars[c].key, fields.join("."))),
        }
    }
}
