//! Mavuika (pyro, claymore): her burst runs on fighting spirit instead of energy, and in Nightsoul's Blessing she
//! either lets the rings strike or rides the Flamestrider, whose charged attack spins around her.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, abil_info_offset, attack_info, hit, normal_cancel, one_stat, pt, set, table};
use crate::num::{Num, num};
use crate::sim::action::{ActionInfo, Frames, removed_fn};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackInfo, AttackPattern, GadgetTyp, Pos, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::geom::{Point, calc_direction};
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, mavuika as t};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Mavuika;

#[derive(Clone, Default)]
struct State {
    /// Fighting spirit: what the burst spends.
    spirit: f64,
    /// The spirit spent by the last burst.
    burst: f64,
    /// She rides the Flamestrider; otherwise the rings follow her.
    bike: bool,
    /// The blessing, the rings, the rings of C6 and A4 that run now, by the frame they began.
    blessing: i32,
    rings: i32,
    c6: i32,
    a4: i32,
    a4_stacks: i32,
    /// C6: the weakening of enemies by the rings is on for good.
    c2_on: bool,
    /// Normal attacks made on the bike before the last dash.
    saved: i64,
    can_plunge: bool,
    charge_cancel: bool,
    /// Dendro cores that appear during the charged attack are hit too.
    hears_cores: bool,
    spin: Spin,
}

/// The charged attack on the bike; it may last through several actions.
#[derive(Clone, Default)]
struct Spin {
    /// When it began (0 — it doesn't run) and when its last action did.
    start: i32,
    src: i32,
    /// How long it lasts by the actions made, and how much of its beginning was skipped.
    frames: i32,
    skipped: i32,
    /// The direction to the target when it began, in degrees.
    facing: f64,
    /// The frame of the attack when every target was last hit.
    last: Vec<(TargetRef, i32)>,
}

crate::canon_struct!(Spin { frames, skipped, facing, last } time { start, src });
crate::canon_struct!(State { spirit, burst, bike, a4_stacks, c2_on, saved, can_plunge, charge_cancel, hears_cores, spin } time { blessing, rings, c6, a4 });

/// What the spinning bike can hit, and the first and the last frame of every turn when it does.
#[derive(Clone, Copy)]
struct InReach {
    target: TargetRef,
    from: i32,
    to: i32,
}

const RECAST_KEY: &str = "mavuika-skill-recast-cd";
const PARTICLE_ICD_KEY: &str = "mavuika-particle-icd";
const BURST_KEY: &str = "mavuika-burst";
const SPIRIT_ICD_KEY: &str = "mavuika-fighting-spirit-na-icd";
const LOCKOUT_KEY: &str = "mavuika-cdc-lockout";
const A4_KEY: &str = "mavuika-a4";
const C6_ICD_KEY: &str = "mavuika-c6-icd";
const MAX_SPIRIT: f64 = 200.0;
const NORMALS: i64 = 4;
const BIKE_NORMALS: i64 = 5;
const SKILL_HITMARK: i32 = 16;
const BURST_HITMARK: i32 = 106;
const CHARGE_HITMARK: i32 = 79;
const PLUNGE_HITMARK: i32 = 37;

/// Every normal attack: hitmarks, hitlag, poise, offset, width and height (0 — a circle).
type Swing = (&'static [i32], f64, f64, f64, f64, f64);
const SWINGS: [Swing; 4] = [
    (&[21], 0.09, 107.0, 0.5, 2.2, 0.0),
    (&[14, 26], 0.05, 48.8, -1.3, 3.3, 4.3),
    (&[28, 33, 39], 0.0, 44.43, 0.5, 2.8, 5.0),
    (&[30], 0.1, 155.4, -0.8, 3.2, 0.0),
];
/// The same on the bike, with the larger area during the burst at the end.
type BikeSwing = (i32, f64, f64, f64, (f64, f64), (f64, f64));
const BIKE_SWINGS: [BikeSwing; 5] = [
    (19, 0.09, 76.6, 1.5, (3.2, 0.0), (3.7, 0.0)),
    (24, 0.08, 79.1, 1.85, (3.5, 0.0), (4.0, 0.0)),
    (31, 0.04, 93.6, 0.5, (3.0, 0.0), (3.7, 0.0)),
    (13, 0.03, 93.2, -0.8, (3.5, 4.5), (4.5, 5.5)),
    (37, 0.0, 121.7, 1.0, (4.0, 0.0), (4.7, 0.0)),
];

/// A turn of the bike takes this long; its first hit is possible at `SPIN_FIRST`, and hits on one target are
/// at least `SPIN_ICD` apart.
const TURN: i32 = 45;
const SPIN_FIRST: i32 = 34;
const SPIN_ICD: i32 = 42;
const SPIN_MIN: i32 = 50;
const SPIN_MAX: i32 = 375;
const FINAL_HITMARK: i32 = 45;
const WINDUP: i32 = 15;
/// The hit area is a circle of this radius that goes around her at this distance.
const SPIN_RADIUS: f64 = 3.0;
const SPIN_REACH: f64 = 4.0;
/// How long the bike takes to pass each quarter, from the fourth to the first.
const QUARTERS: [i32; 4] = [9, 7, 15, 14];

fn attack_frames() -> [Frames; 4] {
    let f = |hit, all, attack, charge| set(set(normal_cancel(hit, all), Action::Attack, attack), Action::Charge, charge);
    [f(21, 40, 31, 31), f(26, 50, 42, 42), f(39, 59, 46, 47), f(30, 61, 60, 61)]
}

fn bike_frames() -> [Frames; 5] {
    let f = |hit, all, attack, charge| set(set(normal_cancel(hit, all), Action::Attack, attack), Action::Charge, charge);
    [f(19, 39, 23, 33), f(24, 46, 32, 35), f(31, 50, 35, 40), f(13, 44, 27, 29), f(37, 70, 68, 64)]
}

fn final_frames() -> Frames {
    use Action::*;
    let h = FINAL_HITMARK;
    table(74, &[(Walk, 73), (Burst, h), (Dash, h), (Jump, h), (Swap, h), (Skill, h)])
}

pub fn new(sim: &mut Sim, c: usize, p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 0.0;
    ch.normal_hit_num = NORMALS;
    ch.skill_con = 5;
    ch.burst_con = 3;
    ch.body = super::body("mavuika");
    let spirit = p.get("start_energy").map_or(MAX_SPIRIT, |&x| (x as f64).clamp(0.0, MAX_SPIRIT));
    ch.state = Box::new(State { spirit, blessing: -1, ..Default::default() });
    Ok(())
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn param(p: &Params, k: &str, default: i64) -> i64 {
    p.get(k).copied().unwrap_or(default)
}

fn riding(sim: &Sim, c: usize) -> bool {
    state(sim, c).bike && sim.blessed(c)
}

fn max_points(sim: &Sim, c: usize) -> f64 {
    if sim.chars[c].cons >= 1 { 120.0 } else { 80.0 }
}

// --- fighting spirit ---

fn gain_spirit(sim: &mut Sim, c: usize, v: f64) {
    let c1 = sim.chars[c].cons >= 1;
    let s = st_of(sim, c);
    s.spirit = (s.spirit + if c1 { v * 1.25 } else { v }).min(MAX_SPIRIT);
    if c1 {
        sim.add_mod(c, Mod::stat_const("mavuika-c1", 600, None, one_stat(st::ATKP, 0.4)).hitlag());
    }
}

/// What the spirit spent by the burst adds to hits while the burst lasts.
fn burst_bonus(sim: &Sim, c: usize, per: &[f64]) -> Num {
    if !sim.status_active(c, BURST_KEY) {
        return num(0.0);
    }
    state(sim, c).burst * per[sim.chars[c].talent_burst() as usize] * sim.char_total_atk(c)
}

/// C2: hits on the bike are stronger by a share of ATK.
fn c2_bonus(sim: &Sim, c: usize, share: f64) -> Num {
    if sim.chars[c].cons < 2 || !state(sim, c).bike { num(0.0) } else { share * sim.char_total_atk(c) }
}

// --- the blessing ---

fn spend(sim: &mut Sim, c: usize, points: f64) {
    if sim.status_active(c, BURST_KEY) {
        return;
    }
    let max = max_points(sim, c);
    sim.change_nightsoul(c, -points, max);
    if sim.nightsoul(c) < 0.001 {
        exit(sim, c);
    }
}

fn exit(sim: &mut Sim, c: usize) {
    if !sim.blessed(c) {
        return;
    }
    sim.exit_blessing(c);
    sim.clear_nightsoul(c);
    let attacks = sim.current_state() == AnimState::NormalAttack;
    let s = st_of(sim, c);
    s.blessing = -1;
    let n = if s.bike && attacks { s.saved.min(3) } else { 0 };
    let ch = &mut sim.chars[c];
    (ch.normal_counter, ch.normal_hit_num) = (n, NORMALS);
}

fn enter_or_gain(sim: &mut Sim, c: usize, points: f64) {
    if sim.blessed(c) {
        let max = max_points(sim, c);
        sim.change_nightsoul(c, points, max);
        return;
    }
    sim.enter_blessing(c, points, -1);
    let src = sim.f;
    st_of(sim, c).blessing = src;
    sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| burn(sim, c, src), 6);
}

fn burn(sim: &mut Sim, c: usize, src: i32) {
    let s = state(sim, c);
    if s.blessing != src {
        return;
    }
    let mut v = 0.5;
    if s.bike {
        v += 0.4;
        if sim.current_state() == AnimState::ChargeAttack {
            v += 0.2;
        }
    }
    spend(sim, c, v);
    sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| burn(sim, c, src), 6);
}

// --- the rings and the bike ---

fn mount(sim: &mut Sim, c: usize) {
    st_of(sim, c).bike = true;
    let ch = &mut sim.chars[c];
    (ch.normal_hit_num, ch.normal_counter) = (BIKE_NORMALS, 0);
    if ch.cons >= 6 {
        let src = sim.f;
        st_of(sim, c).c6 = src;
        sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| c6_rings(sim, c, src), 180);
    }
}

fn dismount(sim: &mut Sim, c: usize) {
    let src = sim.f;
    let s = st_of(sim, c);
    (s.bike, s.rings) = (false, src);
    sim.chars[c].normal_hit_num = NORMALS;
    sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| rings(sim, c, src), 120);
    let cons = sim.chars[c].cons;
    if cons >= 2 && !st_of(sim, c).c2_on {
        st_of(sim, c).c2_on = cons >= 6;
        c2_weaken(sim, c);
    }
}

fn soul_hit(sim: &Sim, c: usize, abil: impl Into<String>, attack_tag: u8, per: &[f64]) -> AttackInfo {
    let mut ai = hit(c, abil, attack_tag, Element::Pyro, per[sim.chars[c].talent_skill() as usize]);
    ai.additional_tags = vec![tag::NIGHTSOUL];
    ai
}

fn blunt(ai: &mut AttackInfo, poise: f64) {
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = poise;
}

fn around(sim: &Sim, y: f64, r: f64) -> AttackPattern {
    sim.combat.circle_on_target(PLAYER, Some(pt(0.0, y)), r)
}

fn rings(sim: &mut Sim, c: usize, src: i32) {
    let s = state(sim, c);
    if s.rings != src || s.bike || !sim.blessed(c) {
        return;
    }
    let ai = soul_hit(sim, c, "Rings of Searing Radiance", tag::ELEMENTAL_ART, t::SKILL_RING);
    let ap = around(sim, 1.0, 6.0);
    let c6 = if sim.chars[c].cons >= 6 { cb(c, |sim, a, &c| c6_bike(sim, c, a.target)) } else { None };
    sim.queue_attack(ai, ap, 0, 0, vec![c6]);
    spend(sim, c, 3.0);
    sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| rings(sim, c, src), 120);
}

/// C2: enemies near the rings lose defense; with C6 the rings are always there.
fn c2_weaken(sim: &mut Sim, c: usize) {
    if sim.chars[c].cons < 6 && (state(sim, c).bike || !sim.blessed(c)) {
        return;
    }
    let ap = around(sim, 1.0, 6.0);
    for e in sim.combat.enemies_within(&ap) {
        sim.enemy_add_def_mod(e, "mavuika-c2", 30, true, -0.2);
    }
    sim.queue_char_task(c, c, |sim, &c| c2_weaken(sim, c), 18);
}

/// C6: the bike strikes where the rings have hit…
fn c6_bike(sim: &mut Sim, c: usize, target: TargetRef) {
    if target.kind() != TargetKind::Enemy || sim.status_active(c, C6_ICD_KEY) {
        return;
    }
    sim.add_status(c, C6_ICD_KEY, 30, true);
    let mut ai = soul_hit(sim, c, "Flamestrider (C6)", tag::ELEMENTAL_ART, t::SKILL);
    ai.mult = num(2.0);
    ai.durability = 0.0;
    blunt(&mut ai, 75.0);
    let ap = sim.combat.circle_on_target(Pos::Target(target), None, 6.0);
    sim.queue_attack(ai, ap, 3, 3, vec![]);
}

/// …and the rings while she rides.
fn c6_rings(sim: &mut Sim, c: usize, src: i32) {
    if state(sim, c).c6 != src || !riding(sim, c) {
        return;
    }
    let mut ai = soul_hit(sim, c, "Rings of Searing Radiance (C6)", tag::ELEMENTAL_ART, t::SKILL);
    ai.mult = num(4.0);
    ai.durability = 0.0;
    ai.strike_type = StrikeType::Pierce;
    let ap = around(sim, 1.0, 6.0);
    sim.queue_attack(ai, ap, 0, 0, vec![]);
    sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| c6_rings(sim, c, src), 180);
}

fn skill_hit(sim: &mut Sim, c: usize, bike: bool) {
    let abil = if bike { "The Named Moment (Flamestrider)" } else { "The Named Moment" };
    let mut ai = soul_hit(sim, c, abil, tag::ELEMENTAL_ART, t::SKILL);
    if bike {
        blunt(&mut ai, 75.0);
        ai.hitlag_factor = 0.05;
    }
    let ap = if bike { around(sim, 1.0, 6.0) } else { around(sim, 0.5, 5.0) };
    let particles = cb(c, |sim, a, &c| {
        if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
            sim.add_status(c, PARTICLE_ICD_KEY, 30, true);
            let d = sim.chars[c].particle_delay;
            sim.queue_particle("mavuika", 5.0, Element::Pyro, d);
        }
    });
    sim.queue_attack(ai, ap, SKILL_HITMARK, SKILL_HITMARK, vec![particles]);
}

/// Switches between the rings and the bike without the cooldown of the skill.
fn recast(sim: &mut Sim, c: usize) -> ActionInfo {
    sim.add_status(c, RECAST_KEY, 60, false);
    use Action::*;
    if state(sim, c).bike {
        dismount(sim, c);
        let f = table(38, &[(Attack, 27), (Charge, 28), (Burst, 28), (Skill, 28), (Dash, 37), (Swap, 24)]);
        abil_info(f, 27, AnimState::Skill)
    } else {
        mount(sim, c);
        let f = table(24, &[(Attack, 13), (Charge, 13), (Burst, 13), (Skill, 13), (Dash, 12), (Jump, 13)]);
        abil_info(f, 13, AnimState::Skill)
    }
}

// --- the charged attack on the bike ---

/// How long the points last for the charged attack, eleven a second.
fn points_last(sim: &Sim, c: usize) -> i32 {
    let since = (sim.f - state(sim, c).blessing) % 6;
    let left = (sim.nightsoul(c) / 1.1).ceil() as i32 * 6 - since;
    left + sim.chars[c].status_duration(BURST_KEY, sim.f)
}

/// How much of the beginning of the charged attack the action before it covers.
fn skipped_windup(sim: &mut Sim, c: usize, buffered: i32) -> i32 {
    let skipped = match sim.current_state() {
        AnimState::Dash => {
            if std::mem::take(&mut st_of(sim, c).charge_cancel) {
                return WINDUP;
            }
            WINDUP
        }
        AnimState::NormalAttack => WINDUP,
        AnimState::ChargeAttack if state(sim, c).spin.start == sim.f => WINDUP,
        AnimState::Burst => WINDUP,
        AnimState::Skill if sim.status_active(c, RECAST_KEY) => {
            if sim.chars[c].status_duration(RECAST_KEY, sim.f) > 45 { 13 } else { WINDUP }
        }
        AnimState::PlungeAttack => 13,
        _ => 0,
    };
    skipped.min(buffered)
}

fn spins(sim: &Sim, c: usize) -> bool {
    sim.current_state() == AnimState::ChargeAttack && state(sim, c).spin.start != 0
}

/// The final hit cannot begin in these parts of a turn.
fn final_delay(turn: i32) -> i32 {
    match turn {
        ..10 => 10 - turn,
        35.. => 55 - turn,
        _ => 0,
    }
}

/// The frame of a turn when the bike passes this direction (degrees, counterclockwise from her right).
fn frame_of(theta: f64) -> i32 {
    let theta = (theta + 360.0) % 360.0;
    let quarter = ((theta / 90.0) as usize).min(3);
    let k = 3 - quarter;
    let before: i32 = QUARTERS[..k].iter().sum();
    let within = QUARTERS[k] as f64 * (1.0 - (theta - quarter as f64 * 90.0) / 90.0);
    // frames of a turn are counted from zero
    (before - 1).max(0) + within.round() as i32
}

/// The angle to the target she faces: 0 straight ahead, growing counterclockwise.
fn facing(sim: &Sim) -> f64 {
    let d = calc_direction(sim.combat.player.pos(), sim.combat.pos_of(sim.primary()));
    (720.0 - d.x.atan2(d.y).to_degrees()) % 360.0
}

/// When in every turn the bike touches a circle there, if it ever does.
fn touches(sim: &Sim, target: TargetRef, pos: Point, r: f64, facing: f64) -> Option<InReach> {
    let d = pos.sub(sim.combat.player.pos());
    let dist = d.dot(d).sqrt();
    let (inner, outer) = (SPIN_REACH - SPIN_RADIUS, SPIN_REACH + SPIN_RADIUS);
    if dist + r <= inner || dist - r >= outer {
        return None;
    }
    if r - dist > inner {
        return Some(InReach { target, from: 0, to: TURN });
    }
    let sum = SPIN_RADIUS + r;
    let half = ((SPIN_REACH * SPIN_REACH + dist * dist - sum * sum) / (2.0 * SPIN_REACH * dist)).acos().to_degrees();
    let angle = (d.y.atan2(d.x).to_degrees() - facing + 360.0) % 360.0;
    Some(InReach { target, from: frame_of(angle + half), to: frame_of(angle - half) })
}

fn face(sim: &mut Sim, c: usize) -> f64 {
    if state(sim, c).spin.frames == 0 {
        st_of(sim, c).spin.facing = facing(sim);
    }
    state(sim, c).spin.facing
}

fn in_reach(sim: &mut Sim, c: usize) -> Vec<InReach> {
    let area = sim.combat.circle_on_target(PLAYER, None, 8.0);
    let mut all: Vec<(TargetRef, Point, f64)> = vec![];
    for e in sim.combat.enemies_within(&area) {
        let b = &sim.combat.enemies[e].base;
        all.push((TargetRef::Enemy(e), b.pos(), b.hitbox.r));
    }
    for g in sim.combat.gadgets.iter().flatten() {
        if g.typ == GadgetTyp::DendroCore && g.base.alive && g.base.within(&area) {
            all.push((TargetRef::Gadget(g.base.key), g.base.pos(), g.base.hitbox.r));
        }
    }
    if all.is_empty() {
        return vec![];
    }
    let facing = face(sim, c);
    all.into_iter().filter_map(|(k, p, r)| touches(sim, k, p, r, facing)).collect()
}

fn last_hit(sim: &Sim, c: usize, t: TargetRef) -> i32 {
    state(sim, c).spin.last.iter().find(|x| x.0 == t).map_or(0, |x| x.1)
}

fn set_last_hit(sim: &mut Sim, c: usize, t: TargetRef, f: i32) {
    let last = &mut st_of(sim, c).spin.last;
    match last.iter_mut().find(|x| x.0 == t) {
        Some(x) => x.1 = f,
        None => last.push((t, f)),
    }
}

/// Frames of this action, `dur` long, when the target is hit.
fn hit_frames(sim: &Sim, c: usize, dur: i32, r: &InReach, last: i32) -> Vec<i32> {
    let spin = &state(sim, c).spin;
    let since = sim.f - (spin.start - spin.skipped);
    let mut total = SPIN_FIRST;
    if since >= total {
        total = since + (SPIN_ICD - (since - last)).max(0);
    }
    let mut turn = total % TURN;
    let mut out = vec![];
    while total <= dur + spin.frames {
        // on to the next moment when the bike is there
        let wait = if r.from <= r.to {
            if turn > r.to { r.from + TURN - turn } else { (r.from - turn).max(0) }
        } else if turn < r.from && turn > r.to {
            r.from - turn
        } else {
            0
        };
        total += wait;
        if wait > 0 {
            turn = r.from;
        }
        let mut f = total - since;
        if sim.f == spin.start {
            f += spin.skipped;
        }
        if (0..=dur).contains(&f) {
            out.push(f);
        }
        total += SPIN_ICD;
        turn = (turn + SPIN_ICD) % TURN;
    }
    out
}

fn spin_hit(sim: &mut Sim, c: usize, target: TargetRef) {
    let mut ai = soul_hit(sim, c, "Flamestrider Charged Attack (Cyclic)", tag::EXTRA, t::SKILL_CHARGE);
    ai.icd_tag = icd::TAG_MAVUIKA_FLAMESTRIDER;
    blunt(&mut ai, 60.0);
    ai.hitlag_factor = 0.01;
    ai.is_deployable = true;
    ai.ignore_infusion = true;
    ai.flat_dmg = burst_bonus(sim, c, t::BURST_C_A_BONUS) + c2_bonus(sim, c, 0.9);
    let ap = sim.combat.single_target(sim.combat.key_of(target));
    sim.queue_attack(ai, ap, 0, 0, vec![]);
}

/// Hits of the next `dur` frames on everything in reach.
fn spin_on(sim: &mut Sim, c: usize, dur: i32, skipped: i32, all: &[InReach], cores_once: bool) {
    for r in all {
        let last = last_hit(sim, c, r.target);
        if cores_once && last > 0 && r.target.kind() == TargetKind::Gadget {
            continue;
        }
        let frames = hit_frames(sim, c, dur, r, last);
        for &f in &frames {
            sim.add_task((c, r.target), |sim, &(c, t)| spin_hit(sim, c, t), f - skipped);
        }
        if let Some(f) = frames.last() {
            let at = f + state(sim, c).spin.frames;
            set_last_hit(sim, c, r.target, at);
        }
    }
}

/// Spins until the next hit on the target; returns how long that takes.
fn spin_to_hit(sim: &mut Sim, c: usize, skipped: i32, all: &[InReach], points: i32) -> i32 {
    let spin = &state(sim, c).spin;
    let mut dur = (points + skipped).min(SPIN_MAX - spin.frames);
    if spin.start == sim.f {
        dur = dur.max(SPIN_MIN);
    }
    let main = sim.combat.primary_target();
    if let Some(r) = all.iter().find(|r| r.target == main) {
        dur = hit_frames(sim, c, dur, r, last_hit(sim, c, main)).first().copied().unwrap_or(dur);
    }
    spin_on(sim, c, dur, skipped, all, false);
    dur
}

/// The final hit. `spent` frames of the spin are still ahead of it.
fn finish(sim: &mut Sim, c: usize, spent: i32, skipped: i32, segmented: bool) -> ActionInfo {
    let gone = state(sim, c).spin.frames + spent;
    let more = if gone > 0 { final_delay(gone % TURN) } else { SPIN_MIN };
    let ahead = spent + more;
    let hitmark = FINAL_HITMARK + ahead;
    let all = in_reach(sim, c);
    spin_on(sim, c, more, skipped, &all, true);
    let src = state(sim, c).spin.src;
    let strike = |sim: &mut Sim, &(c, At(src)): &(usize, At)| {
        let s = state(sim, c);
        if sim.player.active != c || s.spin.src != src || !s.bike {
            return;
        }
        let mut ai = soul_hit(sim, c, "Flamestrider Charged Attack (Final)", tag::EXTRA, t::SKILL_CHARGE_FINAL);
        ai.icd_tag = icd::TAG_MAVUIKA_FLAMESTRIDER;
        blunt(&mut ai, 120.0);
        ai.hitlag_factor = 0.01;
        ai.hitlag_halt_frames = 0.04 * 60.0;
        ai.ignore_infusion = true;
        ai.flat_dmg = burst_bonus(sim, c, t::BURST_C_A_BONUS) + c2_bonus(sim, c, 0.9);
        let ap = around(sim, 2.0, if sim.status_active(c, BURST_KEY) { 4.5 } else { 4.0 });
        sim.queue_attack(ai, ap, 0, 0, vec![]);
        st_of(sim, c).spin = Spin::default();
        sim.delete_mod(c, LOCKOUT_KEY);
    };
    sim.queue_char_task(c, (c, At(src)), strike, hitmark);
    let points = points_last(sim, c);
    if points <= hitmark {
        let burn_out = |sim: &mut Sim, &c: &usize| {
            let (all, max) = (sim.nightsoul(c), max_points(sim, c));
            sim.change_nightsoul(c, -all, max);
            exit(sim, c);
        };
        sim.queue_char_task(c, c, burn_out, points);
    }
    sim.add_task(c, |sim, &c| st_of(sim, c).hears_cores = false, ahead);
    let f = final_frames();
    let mut r = abil_info_offset(f, FINAL_HITMARK, ahead, AnimState::ChargeAttack);
    r.segmented = segmented;
    r
}

/// A dash cannot cut the charged attack short in some parts of every turn.
fn lockout(sim: &mut Sim, c: usize, start: i32) {
    if state(sim, c).spin.start != start {
        return;
    }
    sim.add_status(c, LOCKOUT_KEY, 9, true);
    sim.queue_char_task(c, (c, At(start)), |sim, &(c, At(start))| lockout(sim, c, start), TURN);
}

fn bike_charge(sim: &mut Sim, c: usize, p: &Params) -> ActionInfo {
    let hold = param(p, "hold", 0) as i32;
    let buffered = param(p, "buffered", WINDUP as i64) as i32;
    // the reach is counted before a new attack forgets where the last one faced
    let all = in_reach(sim, c);
    let segmented = spins(sim, c);
    let now = sim.f;
    let mut skipped = 0;
    if !segmented {
        let s = st_of(sim, c);
        s.spin = Spin { start: now, ..Default::default() };
        s.hears_cores = true;
        skipped = skipped_windup(sim, c, buffered);
        if skipped < WINDUP {
            // the full beginning counts as a normal attack for those who answer it
            let n = AnimState::NormalAttack;
            sim.emit(Ev::StateChange, &mut Args::StateChange { prev: n, next: n, segmented: false });
        }
        st_of(sim, c).spin.skipped = skipped;
        sim.delete_mod(c, LOCKOUT_KEY);
        sim.queue_char_task(c, (c, At(now)), |sim, &(c, At(now))| lockout(sim, c, now), 79 - skipped);
    }
    st_of(sim, c).spin.src = now;
    let points = points_last(sim, c);
    if param(p, "final", 0) == 1 {
        return finish(sim, c, 0, skipped, segmented);
    }
    let gone = state(sim, c).spin.frames;
    let main = sim.combat.primary_target();
    let mut dur;
    if hold > 0 && gone > 0 {
        dur = hold.min(TURN).min(points).min(SPIN_MAX - gone);
        spin_on(sim, c, dur, skipped, &all, true);
    } else if all.iter().any(|r| r.target == main) {
        dur = spin_to_hit(sim, c, skipped, &all, points);
    } else {
        dur = WINDUP + 2;
        spin_on(sim, c, dur, skipped, &all, true);
    }
    let gone = gone + dur;
    st_of(sim, c).spin.frames = gone;
    dur -= skipped;
    if dur >= points || gone >= SPIN_MAX {
        return finish(sim, c, dur, skipped, segmented);
    }
    let after = |sim: &mut Sim, &(c, At(now)): &(usize, At)| {
        if state(sim, c).spin.src == now {
            finish(sim, c, 0, 0, true);
        }
    };
    sim.queue_char_task(c, (c, At(now)), after, dur + 1);
    // other actions wait for the final hit
    use Action::*;
    let mut f = final_frames().map(|n| dur + final_delay(gone % TURN) + n);
    for a in [Charge, Burst, Skill, Dash, Jump, Swap] {
        f[a as usize] = dur;
    }
    let mut r = abil_info(f, dur, AnimState::ChargeAttack);
    r.segmented = segmented;
    r.on_removed = Some(removed_fn(c, |sim, next, &c| {
        if next != AnimState::ChargeAttack {
            let s = st_of(sim, c);
            s.spin = Spin::default();
            s.hears_cores = false;
        }
    }));
    r
}

/// A dendro core has appeared under the spinning bike.
fn new_core(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Hit { target: TargetRef::Gadget(key), .. } = *a else { return };
    if !state(sim, c).hears_cores || !state(sim, c).bike && !sim.blessed(c) {
        return;
    }
    let Some(g) = sim.combat.base(TargetRef::Gadget(key)) else { return };
    let (pos, r) = (g.pos(), g.hitbox.r);
    let facing = face(sim, c);
    let Some(r) = touches(sim, TargetRef::Gadget(key), pos, r, facing) else { return };
    let spin = &state(sim, c).spin;
    let left = spin.frames - (sim.f - spin.start);
    for f in hit_frames(sim, c, left, &r, 0) {
        sim.add_task((c, r.target), |sim, &(c, t)| spin_hit(sim, c, t), f);
    }
    let at = last_hit(sim, c, r.target) + sim.f;
    set_last_hit(sim, c, r.target, at);
}

// --- actions ---

fn bike_attack(sim: &mut Sim, c: usize) -> ActionInfo {
    let n = sim.chars[c].normal_counter as usize;
    let (h, halt, poise, y, small, large) = BIKE_SWINGS[n];
    let mut ai = hit(c, format!("Flamestrider Normal {n}"), tag::NORMAL, Element::Pyro, t::SKILL_ATTACK[n][sim.chars[c].talent_attack() as usize]);
    ai.additional_tags = vec![tag::NIGHTSOUL];
    ai.icd_tag = icd::TAG_MAVUIKA_FLAMESTRIDER;
    blunt(&mut ai, poise);
    ai.hitlag_factor = 0.01;
    ai.hitlag_halt_frames = halt * 60.0;
    ai.ignore_infusion = true;
    let ap = area(sim, y, if sim.status_active(c, BURST_KEY) { large } else { small });
    let strike = |sim: &mut Sim, (c, ai, ap): &(usize, AttackInfo, AttackPattern)| {
        let mut ai = ai.clone();
        ai.flat_dmg = burst_bonus(sim, *c, t::BURST_N_A_BONUS) + c2_bonus(sim, *c, 0.6);
        sim.queue_attack(ai, ap.clone(), 0, 0, vec![]);
        spend(sim, *c, 1.0);
    };
    sim.queue_char_task(c, (c, ai, ap), strike, h);
    let f = bike_frames();
    let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
    sim.chars[c].advance_normal_index();
    let saved = sim.chars[c].normal_counter;
    st_of(sim, c).saved = saved;
    r
}

fn area(sim: &Sim, y: f64, (w, h): (f64, f64)) -> AttackPattern {
    if h > 0.0 { sim.box_on_player(Some(pt(0.0, y)), w, h) } else { around(sim, y, w) }
}

fn a4_fades(sim: &mut Sim, c: usize, src: i32) {
    let fade = if sim.chars[c].cons >= 4 { 0 } else { 1 };
    let s = state(sim, c);
    if s.a4 != src || !sim.status_active(c, A4_KEY) || s.a4_stacks <= 0 {
        return;
    }
    st_of(sim, c).a4_stacks -= fade;
    sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| a4_fades(sim, c, src), 60);
}

fn sunfell(sim: &mut Sim, c: usize) {
    if sim.chars[c].ascension >= 4 {
        sim.add_status(c, A4_KEY, 20 * 60, true);
        let src = sim.f;
        let s = st_of(sim, c);
        (s.a4_stacks, s.a4) = (20, src);
        sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| a4_fades(sim, c, src), 60);
    }
    let mut ai = hit(c, "Sunfell Slice", tag::ELEMENTAL_BURST, Element::Pyro, t::BURST[sim.chars[c].talent_burst() as usize]);
    ai.additional_tags = vec![tag::NIGHTSOUL];
    blunt(&mut ai, 150.0);
    ai.hitlag_factor = 0.01;
    ai.flat_dmg = burst_bonus(sim, c, t::BURST_Q_BONUS) + c2_bonus(sim, c, 1.2);
    let ap = around(sim, 2.5, 7.0);
    sim.queue_attack(ai, ap, 0, 0, vec![]);
}

impl Kit for Mavuika {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        let (cons, ascension) = (sim.chars[c].cons, sim.chars[c].ascension);
        sim.subscribe(Ev::CharacterSwap, "mavuika-exit", c, |sim, _, &c| {
            sim.delete_mod(c, BURST_KEY);
            if riding(sim, c) {
                dismount(sim, c);
            }
        });
        sim.subscribe(Ev::NightsoulConsume, "mavuika-fighting-spirit-ns", c, |sim, a, &c| {
            if let Args::Nightsoul { amount, .. } = *a {
                if amount >= 1e-7 {
                    gain_spirit(sim, c, amount);
                }
            }
        });
        sim.subscribe(Ev::EnemyDamage, "mavuika-fighting-spirit-na", c, |sim, a, &c| {
            let Args::Damage { target: TargetRef::Enemy(_), atk, .. } = a else { return };
            if atk.info.attack_tag == tag::NORMAL && !sim.status_active(c, SPIRIT_ICD_KEY) {
                sim.add_status(c, SPIRIT_ICD_KEY, 6, true);
                gain_spirit(sim, c, 1.5);
            }
        });
        sim.subscribe(Ev::DendroCore, "mavuika-bike-gadget-check", c, new_core);
        if ascension >= 1 {
            sim.subscribe(Ev::NightsoulBurst, "mavuika-a1", c, |sim, _, &c| {
                sim.add_mod(c, Mod::stat_const("mavuika-a1", 600, None, one_stat(st::ATKP, 0.3)).hitlag());
            });
        }
        if cons >= 2 {
            let m = Mod::stat("mavuika-c2-base-atk", -1, None, c, |sim, &c| sim.blessed(c).then(|| one_stat(st::BASE_ATK, 200.0)));
            sim.add_mod(c, m);
        }
        if ascension >= 4 {
            for i in 0..sim.chars.len() {
                let m = Mod::attack("mavuika-a4-buff", -1, (c, i), |sim, _, _, &(c, i)| {
                    if sim.player.active != i || !sim.status_active(c, A4_KEY) {
                        return None;
                    }
                    let s = state(sim, c);
                    let full = s.burst * 0.002 + if sim.chars[c].cons >= 4 { 0.1 } else { 0.0 };
                    Some(one_stat(st::DMGP, full * (s.a4_stacks as f64 / 20.0)))
                });
                sim.add_mod(i, m);
            }
        }
        Ok(())
    }

    fn action_stam(&self, sim: &Sim, c: usize, a: Action, _p: &Params) -> f64 {
        match a {
            Action::Charge | Action::Dash if riding(sim, c) => 0.0,
            Action::Charge => 50.0,
            _ => sim.default_action_stam(c, a),
        }
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        match a {
            Action::Burst if !sim.flags.ignore_burst_energy && state(sim, c).spirit < 100.0 => return (false, Failure::InsufficientEnergy),
            Action::Skill if param(p, "recast", 0) != 0 && !sim.status_active(c, RECAST_KEY) => return (true, Failure::None),
            Action::Charge if riding(sim, c) && !spins(sim, c) => {
                // without points for the beginning she has to wait for the charged attack on foot
                let buffered = param(p, "buffered", WINDUP as i64) as i32;
                let windup = WINDUP - skipped_windup(sim, c, buffered);
                if points_last(sim, c) < windup {
                    return (false, Failure::InsufficientStamina);
                }
            }
            _ => {}
        }
        sim.default_action_ready(c, a, p)
    }

    fn next_queue_item_is_valid(&self, sim: &Sim, c: usize, k: usize, a: Action, _p: &Params) -> KResult<()> {
        if state(sim, c).charge_cancel {
            if k != c {
                return Err("cannot swap, Mavuika must perform a Biked charge attack after a dash cancel".into());
            }
            if !sim.blessed(c) {
                return Err("nightsoul blessing expired before Mavuika could perform charge cancel".into());
            }
            if sim.current_state() != AnimState::Dash {
                return Err("cannot allow Mavuika to go into idle during charge-cancelled dash".into());
            }
            if a != Action::Charge {
                return Err(format!("cannot perform action {}, Mavuika must perform a Biked charge attack after a dash cancel", a.name()));
            }
        }
        sim.default_next_queue_item_is_valid(c, a)
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if riding(sim, c) {
            return Ok(bike_attack(sim, c));
        }
        let n = sim.chars[c].normal_counter as usize;
        let (hits, halt, poise, y, w, h) = SWINGS[n];
        let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Physical, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        blunt(&mut ai, poise);
        ai.hitlag_factor = 0.01;
        ai.hitlag_halt_frames = halt * 60.0;
        ai.can_be_defense_halted = true;
        let ap = area(sim, y, (w, h));
        for &h in hits {
            sim.queue_attack(ai.clone(), ap.clone(), h, h, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], hits[hits.len() - 1]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if riding(sim, c) {
            return Ok(bike_charge(sim, c, p));
        }
        if sim.current_state() == AnimState::Dash && state(sim, c).charge_cancel {
            return Err("can only cancel a dash with a biked charge".into());
        }
        let mut ai = hit(c, "Charge", tag::EXTRA, Element::Physical, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        blunt(&mut ai, 120.0);
        ai.hitlag_factor = 0.01;
        ai.hitlag_halt_frames = 0.15 * 60.0;
        ai.can_be_defense_halted = true;
        let ap = around(sim, 0.3, 3.3);
        sim.queue_attack(ai, ap, CHARGE_HITMARK, CHARGE_HITMARK, vec![]);
        use Action::*;
        let f = table(99, &[(Attack, 98), (Charge, 98), (Dash, 79), (Jump, 79), (Skill, 98), (Walk, 98)]);
        Ok(abil_info(f, CHARGE_HITMARK, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let hold = param(p, "hold", 0) > 0;
        if param(p, "recast", 0) != 0 {
            if hold {
                return Err("cannot hold E while recasting".into());
            }
            if !sim.blessed(c) {
                return Err("cannot recast E while not in nightsoul blessing".into());
            }
            if sim.raw_charges(c, Action::Skill) >= 1 {
                return Err("cannot recast E while skill is available".into());
            }
            return Ok(recast(sim, c));
        }
        use Action::*;
        let again = riding(sim, c);
        skill_hit(sim, c, again || hold);
        let (f, can_queue) = if again {
            (table(39, &[(Attack, 27), (Charge, 27), (Burst, 27), (Dash, 25), (Jump, 27), (Swap, 24)]), 24)
        } else if hold {
            mount(sim, c);
            (table(43, &[(Dash, 42), (Jump, 42), (Swap, 34)]), 34)
        } else {
            dismount(sim, c);
            (table(28, &[(Attack, 18), (Charge, 19), (Skill, 19), (Burst, 18), (Swap, 24)]), 18)
        };
        sim.set_cd_with_delay(c, Skill, 15 * 60, 18);
        if again {
            sim.add_status(c, RECAST_KEY, 60, false);
        } else if hold {
            sim.add_task(c, |sim, &c| sim.add_status(c, RECAST_KEY, 60, false), 24);
        }
        // the frames after a plunge are measured to the recast; the skill itself takes longer
        let after_plunge = match sim.current_state() {
            AnimState::PlungeAttack if state(sim, c).bike => 19,
            AnimState::PlungeAttack => 14,
            _ => 0,
        };
        let max = max_points(sim, c);
        enter_or_gain(sim, c, max);
        Ok(abil_info_offset(f, can_queue, after_plunge, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let s = st_of(sim, c);
        s.burst = std::mem::take(&mut s.spirit);
        mount(sim, c);
        sim.queue_char_task(c, c, |sim, &c| enter_or_gain(sim, c, 10.0), 87);
        sim.queue_char_task(c, c, |sim, &c| sim.add_status(c, BURST_KEY, 7 * 60, true), BURST_HITMARK - 1);
        sim.queue_char_task(c, c, |sim, &c| sunfell(sim, c), BURST_HITMARK);
        sim.set_cd(c, Action::Burst, 18 * 60);
        use Action::*;
        let f = table(141, &[(Swap, 116), (Attack, 116), (Charge, 116), (Skill, 116), (Dash, 116), (Jump, 116)]);
        Ok(abil_info(f, 116, AnimState::Burst))
    }

    fn dash(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if !riding(sim, c) {
            return Ok(sim.default_dash(c, p));
        }
        let collision = param(p, "collision", 1) != 0;
        let travel = if collision { param(p, "travel", 6).clamp(2, 24) as i32 } else { 2 };
        let cancel = param(p, "charge_cancel", 0) != 0 && !sim.status_active(c, LOCKOUT_KEY);
        st_of(sim, c).charge_cancel = cancel;
        if collision {
            let mut ai = soul_hit(sim, c, "Flamestrider Sprint", tag::NONE, t::SKILL_DASH);
            ai.icd_tag = icd::TAG_MAVUIKA_FLAMESTRIDER;
            blunt(&mut ai, 75.0);
            ai.is_deployable = true;
            let ap = around(sim, 1.0, 1.2);
            sim.queue_char_task(c, (ai, ap), |sim, (ai, ap)| sim.queue_attack(ai.clone(), ap.clone(), 0, 0, vec![]), travel);
        }
        spend(sim, c, 10.0);
        if sim.current_state() == AnimState::NormalAttack {
            let n = sim.chars[c].normal_counter;
            st_of(sim, c).saved = n;
        }
        sim.apply_dash_cd();
        use Action::*;
        let late = travel.max(20);
        let charge = if cancel { travel } else { late };
        let f = table(24, &[(Charge, charge), (Attack, travel.max(18)), (Skill, late), (Burst, late), (Swap, travel), (Jump, travel)]);
        Ok(abil_info(f, travel, AnimState::Dash))
    }

    fn jump(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if !riding(sim, c) || sim.current_state() != AnimState::Walk {
            return sim.default_jump(c, p);
        }
        st_of(sim, c).can_plunge = true;
        sim.queue_char_task(c, c, |sim, &c| st_of(sim, c).can_plunge = false, 42);
        Ok(abil_info(table(42, &[(Action::LowPlunge, 16)]), 16, AnimState::Jump))
    }

    fn low_plunge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if !state(sim, c).can_plunge {
            return Err("low_plunge can only be used while airborne".into());
        }
        use Action::*;
        let h = PLUNGE_HITMARK;
        if sim.blessed(c) {
            let mut ai = soul_hit(sim, c, "Flamestrider Plunge", tag::PLUNGE, t::SKILL_PLUNGE);
            ai.icd_tag = icd::TAG_MAVUIKA_FLAMESTRIDER;
            blunt(&mut ai, 150.0);
            ai.hitlag_factor = 0.1;
            let ap = around(sim, 1.0, 5.0);
            sim.queue_attack(ai, ap, h, h, vec![]);
            let f = table(77, &[(Attack, 60), (Charge, 60), (Skill, 41), (Burst, 61), (Dash, 41), (Jump, 76), (Swap, 75)]);
            return Ok(abil_info(f, 41, AnimState::PlungeAttack));
        }
        let lvl = sim.chars[c].talent_attack() as usize;
        if param(p, "collision", 0) > 0 {
            let mut ai = hit(c, "Plunge Collision", tag::PLUNGE, Element::Physical, t::COLLISION[lvl]);
            ai.strike_type = StrikeType::Slash;
            ai.durability = 0.0;
            let ap = around(sim, 1.0, 1.0);
            sim.queue_attack(ai, ap, h - 6, h - 6, vec![]);
        }
        let mut ai = hit(c, "Low Plunge", tag::PLUNGE, Element::Physical, t::LOW_PLUNGE[lvl]);
        blunt(&mut ai, 150.0);
        let ap = around(sim, 1.0, 3.0);
        sim.queue_attack(ai, ap, h, h, vec![]);
        let f = table(80, &[(Attack, 51), (Charge, 52), (Skill, 37), (Burst, 51), (Dash, 37), (Walk, 79), (Swap, 62)]);
        Ok(abil_info(f, 37, AnimState::PlungeAttack))
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        match fields[0].as_str() {
            "nightsoul" => sim.nightsoul_condition(c, fields),
            "fightingspirit" => Ok(Value::Float(state(sim, c).spirit)),
            _ => Err(format!("invalid character condition: .{}.{}", sim.chars[c].key, fields.join("."))),
        }
    }

    fn animation_start_delay(&self, sim: &Sim, c: usize, k: &str) -> i32 {
        if !riding(sim, c) && matches!(k, "xingqiu-n0" | "yelan-n0") { 22 } else { 0 }
    }
}
