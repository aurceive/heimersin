//! Nefer (dendro, catalyst): blooms of the party become Lunar-Blooms. For nine seconds after her skill she spends verdant
//! dew on Phantasm Performance, `charge`, where her shades deal Lunar-Bloom damage. `charge[hold=N]` without dew slithers
//! for up to N frames, 150 at most, gathering dew faster with A4, and performs as soon as there is some.
//!
//! gcsim has her only in an open pull request, genshinsim/gcsim#3285. Multipliers are the game's, from Stellar Optimizer.
//! Frames are counted from recordings (docs/characters/nefer.md says by whom and what is still not measured); what
//! seeds and slithering do is from the pull request and the notes of its author. Radii are estimates.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, lunar_bloom, normal_cancel, one_stat, set, table};
use crate::num::Real;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::bloom::LUNAR_BLOOM_ENABLE_KEY;
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackCb, AttackInfo, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, nefer as t};
use crate::sim::types::{Action, AnimState, Element, Params, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Nefer;

#[derive(Clone, Default)]
struct State {
    /// The skill whose Shadow Dance goes on, −1 without one.
    dance: i32,
    performances: i32,
    /// Seeds of Deceit and Veils of Falsehood: the frame each one ends at, from the oldest.
    seeds: Vec<At>,
    veils: Vec<At>,
    /// Veils that the last burst has taken.
    absorbed: i32,
    /// The charged attack that goes on: the frame of it when its windup and slithering end, and whether it is a performance.
    from: i32,
    performing: bool,
}

crate::canon_struct!(State { performances, seeds, veils, absorbed, from, performing } time { dance });

const SEEDS_KEY: &str = "nefer-seeds";
const PARTICLE_ICD_KEY: &str = "nefer-particle-icd";
const EM_KEY: &str = "nefer-a1";
const C4_KEY: &str = "nefer-c4";
const A4_KEY: &str = "nefer-a4";
const DANCE: i32 = 540;
const PERFORMANCES: i32 = 3;
const SEEDS_COME: i32 = 900;
const SEED_LIFE: i32 = 720;
const SEEDS_MAX: usize = 5;
const C4_STAYS: i32 = 270;
const A4_LASTS: i32 = 300;
const REACH: f64 = 5.0;

/// Before every charged attack, except after what already counts it in its own frames.
const WINDUP: i32 = 20;
const SLITHER_MAX: i32 = 150;
const SLITHER_STAM: f64 = 18.15 / 60.0;
/// The dew is spent and the seeds are taken.
const DEW_SPENT: i32 = 9;
const PERFORMANCE: i32 = 105;

const ATTACK_HITMARKS: [&[i32]; 4] = [&[10], &[8], &[10, 26], &[22]];

fn attack_frames() -> [Frames; 4] {
    use Action::*;
    let f = |hit, all, v: &[(Action, i32)]| v.iter().fold(normal_cancel(hit, all), |t, &(a, n)| set(t, a, n));
    [
        f(10, 40, &[(Attack, 15), (Walk, 33)]),
        f(8, 38, &[(Attack, 20), (Walk, 34)]),
        f(26, 62, &[(Attack, 49), (Walk, 50)]),
        f(22, 63, &[(Attack, 51)]),
    ]
}

/// After the windup and slithering.
fn charge_frames() -> Frames {
    use Action::*;
    table(72, &[(Attack, 29), (Charge, 48), (Skill, 48), (Burst, 48), (Dash, 48), (Jump, 48), (Walk, 71), (Swap, 28)])
}

/// The same for the performance. The burst, a dash and a jump can cut it after her first hit. The skill cannot: it waits for
/// the whole animation or comes after the dash (docs/characters/nefer.md).
fn performance_frames() -> Frames {
    use Action::*;
    table(PERFORMANCE, &[(Attack, 69), (Charge, 65), (Skill, PERFORMANCE), (Burst, 10), (Dash, 10), (Jump, 10), (Swap, 68)])
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 4;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.moonsign = 1;
    ch.body = super::body("nefer");
    ch.state = Box::new(State { dance: -1, ..State::default() });
    Ok(())
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

// --- seeds and veils ---

fn alive(v: &[At], f: i32) -> usize {
    v.iter().filter(|e| e.0 > f).count()
}

/// Puts `n` more that live for `life` frames; the oldest go when there are more than `most`. Whether it is full now.
fn put(v: &mut Vec<At>, f: i32, n: usize, life: i32, most: usize) -> bool {
    v.retain(|e| e.0 > f);
    v.extend(std::iter::repeat_n(At(f + life), n));
    let full = v.len() >= most;
    v.drain(..v.len().saturating_sub(most));
    full
}

fn add_seeds(sim: &mut Sim, c: usize, n: usize) {
    let f = sim.f;
    put(&mut st_of(sim, c).seeds, f, n, SEED_LIFE, SEEDS_MAX);
}

/// C2: five veils instead of three, five seconds longer.
fn add_veils(sim: &mut Sim, c: usize, n: usize) {
    if n == 0 || sim.chars[c].ascension < 1 {
        return;
    }
    let (life, most, em) = if sim.chars[c].cons >= 2 { (840, 5, 200.0) } else { (540, 3, 100.0) };
    let f = sim.f;
    if put(&mut st_of(sim, c).veils, f, n, life, most) && sim.moonsign_level() >= 2 {
        sim.add_mod(c, Mod::stat_const(EM_KEY, 480, Some(st::EM), one_stat(st::EM, em)).hitlag());
    }
}

fn veils(sim: &Sim, c: usize) -> usize {
    alive(&state(sim, c).veils, sim.f)
}

/// Her charged attacks take the seeds around.
fn absorb(sim: &mut Sim, c: usize) {
    let f = sim.f;
    let n = alive(&std::mem::take(&mut st_of(sim, c).seeds), f);
    add_veils(sim, c, n);
}

/// The core becomes a seed: it does not burst and nothing sets it off.
fn core_to_seed(sim: &mut Sim, c: usize, key: i32) {
    if sim.combat.base(TargetRef::Gadget(key)).is_some() {
        sim.remove_gadget(key);
        add_seeds(sim, c, 1);
    }
}

// --- the Shadow Dance ---

fn dances(sim: &Sim, c: usize) -> bool {
    let s = state(sim, c);
    s.dance >= 0 && s.performances < PERFORMANCES
}

fn performs(sim: &Sim, c: usize) -> bool {
    dances(sim, c) && sim.player.dew.total() >= 1
}

/// C4: the enemies near lose resistance to dendro while she dances and a little longer.
fn c4(sim: &mut Sim, dur: i32) {
    let area = sim.combat.circle_on_target(PLAYER, None, 10.0);
    for e in sim.combat.enemies_within(&area) {
        sim.enemy_add_resist_mod(e, C4_KEY, dur, false, Element::Dendro, -0.2);
    }
}

fn start_dance(sim: &mut Sim, c: usize) {
    let now = sim.f;
    let s = st_of(sim, c);
    (s.dance, s.performances) = (now, 0);
    if sim.chars[c].cons >= 4 {
        sim.player.dew.faster = true;
        c4(sim, DANCE + C4_STAYS);
    }
    sim.queue_char_task(c, (c, At(now)), end_dance, DANCE);
}

fn end_dance(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    if src < 0 || state(sim, c).dance != src {
        return;
    }
    st_of(sim, c).dance = -1;
    if sim.chars[c].cons >= 4 {
        sim.player.dew.faster = false;
        c4(sim, C4_STAYS);
    }
}

/// The hit of the attack and of the mastery together.
fn both(sim: &Sim, c: usize, ai: &mut AttackInfo, atk: &[f64], em: &[f64], lvl: i64, k: f64) {
    ai.mult = crate::num::num(atk[lvl as usize] * k);
    ai.flat_dmg = sim.char_stat(c, st::EM) * (em[lvl as usize] * k);
}

/// The performance starts `after` frames from now, in the action that began at `act`. What cuts it cuts off her own
/// second hit; the shades finish theirs.
fn perform(sim: &mut Sim, c: usize, act: i32, after: i32) {
    let s = st_of(sim, c);
    s.performances += 1;
    let (last, src) = (s.performances == PERFORMANCES, s.dance);
    sim.queue_char_task(c, c, |sim, &c| first_strikes(sim, c), after + DEW_SPENT);
    sim.queue_char_task(c, (c, At(act)), |sim, &(c, At(act))| second_strike(sim, c, act), after + 57);
    if last {
        sim.queue_char_task(c, (c, At(src)), end_dance, after + PERFORMANCE);
    }
}

/// How much the veils make the performance stronger.
fn veiled(sim: &Sim, c: usize) -> f64 {
    1.0 + 0.08 * veils(sim, c) as f64
}

fn own_hit(sim: &Sim, c: usize, i: usize) -> AttackInfo {
    let mut ai = hit(c, format!("Phantasm Performance {} (Nefer)", i + 1), tag::EXTRA, Element::Dendro, 0.0);
    ai.icd_tag = icd::TAG_EXTRA_ATTACK;
    both(sim, c, &mut ai, t::SKILL[4 + 2 * i], t::SKILL[5 + 2 * i], sim.chars[c].talent_skill(), veiled(sim, c));
    ai
}

/// Everything but her own second hit.
fn first_strikes(sim: &mut Sim, c: usize) {
    sim.player.dew.spend(1);
    absorb(sim, c);
    let (cons, k, l) = (sim.chars[c].cons, veiled(sim, c), sim.chars[c].talent_skill() as usize);
    let more = if cons >= 1 { 0.6 } else { 0.0 };
    let mut hits = vec![(own_hit(sim, c, 0), 10)];
    for (i, at) in [25, 33, 57].into_iter().enumerate() {
        hits.push((lunar_bloom(c, &format!("Phantasm Performance {} (Shades)", i + 1), (t::SKILL[8 + i][l] + more) * k), at));
    }
    if cons >= 6 {
        hits.push((lunar_bloom(c, "Phantasm Performance (C6)", (1.2 + more) * k), PERFORMANCE + 1));
    }
    for (ai, at) in hits {
        let ap = sim.combat.circle_on_target(sim.primary(), None, REACH);
        sim.queue_attack(ai, ap, at - DEW_SPENT, at - DEW_SPENT, vec![]);
    }
}

fn second_strike(sim: &mut Sim, c: usize, act: i32) {
    if sim.current_state_start() != act {
        return;
    }
    // C1 makes it stronger only as Lunar-Bloom damage, which it is from C6
    let ai = if sim.chars[c].cons >= 6 { lunar_bloom(c, "Phantasm Performance 2 (Nefer)", (0.85 + 0.6) * veiled(sim, c)) } else { own_hit(sim, c, 1) };
    let ap = sim.combat.circle_on_target(sim.primary(), None, REACH);
    sim.queue_attack(ai, ap, 0, 0, vec![]);
}

/// The usual charged attack, `after` frames from now.
fn release(sim: &mut Sim, c: usize, after: i32) {
    const HIT: i32 = 24;
    let strike = |sim: &mut Sim, &c: &usize| {
        absorb(sim, c);
        let mut ai = hit(c, "Charge", tag::EXTRA, Element::Dendro, t::AUTO[4][sim.chars[c].talent_attack() as usize]);
        ai.hitlag_factor = 0.01;
        ai.hitlag_halt_frames = 0.07 * 60.0;
        let ap = sim.combat.box_hit(PLAYER, sim.primary(), None, 3.0, 6.0);
        sim.queue_attack(ai, ap, 0, 0, vec![]);
    };
    sim.queue_char_task(c, c, strike, after + HIT);
}

/// What the usual charged attack takes when it is let go.
fn charge_stam(sim: &Sim, c: usize) -> f64 {
    if dances(sim, c) { 25.0 } else { 50.0 }
}

/// A frame of slithering in the action that began at `act`: it takes seeds and stamina and ends with the performance as soon
/// as there is dew, or with the usual charged attack when the time or the stamina is over.
fn slither(sim: &mut Sim, &(c, At(act)): &(usize, At)) {
    sim.player.dew.slither = 0;
    if sim.player.active != c || sim.current_state_start() != act {
        return;
    }
    let Some(at) = sim.player.ani.info.as_ref().map(|i| i.time_passed as i32) else { return };
    let share = (1.0 + sim.stam_percent_mod(Action::Charge)).max(0.0);
    let performing = performs(sim, c);
    if performing || at >= state(sim, c).from || sim.player.stam < SLITHER_STAM * share {
        let s = st_of(sim, c);
        (s.from, s.performing) = (at, performing);
        let length = at + if performing { PERFORMANCE } else { charge_frames()[Action::Invalid as usize] };
        if let Some(i) = sim.player.ani.info.as_mut() {
            i.animation_length = length;
        }
        sim.player.ani.state_expiry = act + length;
        if performing {
            perform(sim, c, act, 0);
        } else {
            let cost = (charge_stam(sim, c) * share).min(sim.player.stam);
            sim.use_stam(cost, Action::Charge);
            release(sim, c, 0);
        }
        return;
    }
    absorb(sim, c);
    sim.use_stam(SLITHER_STAM * share, Action::Wait);
    if sim.chars[c].ascension >= 4 && dances(sim, c) && sim.status_active(c, A4_KEY) {
        // half as fast as the usual gathering, and that a tenth faster for every 100 of mastery above 500, up to a half
        sim.player.dew.slither = 500 + ((sim.char_stat(c, st::EM).pin() - 500.0).clamp(0.0, 500.0) * 0.5) as i32;
    }
    sim.queue_char_task(c, (c, At(act)), slither, 1);
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 30, false);
        let n = if sim.roll("nefer-particle", 0.67) { 3.0 } else { 2.0 };
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("nefer", n, Element::Dendro, d);
    }
}

/// `charge[hold=N]`: how long she may slither.
fn held(p: &Params) -> i32 {
    p.get("hold").map_or(0, |&n| n.clamp(0, SLITHER_MAX as i64) as i32)
}

impl Kit for Nefer {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.custom.insert(LUNAR_BLOOM_ENABLE_KEY.into(), 1.0);
        sim.set_num_charges(c, Action::Skill, 2);
        let (cons, gleam) = (sim.chars[c].cons, sim.moonsign_level() >= 2);
        sim.subscribe(Ev::EnemyHit, "nefer-lunarbloom-bonus", (c, cons >= 6 && gleam), |sim, a, &(c, c6)| {
            let Args::Hit { atk, .. } = a else { return };
            if atk.info.attack_tag == tag::DIRECT_LUNAR_BLOOM {
                atk.info.base_dmg_bonus += (sim.char_stat(c, st::EM) * 0.000175).min(0.14);
                if c6 && atk.info.actor == c {
                    atk.info.elevation += 0.15;
                }
            }
        });
        if sim.chars[c].ascension >= 1 && gleam {
            sim.subscribe(Ev::DendroCore, "nefer-seeds", c, |sim, a, &c| {
                let Args::Hit { target: TargetRef::Gadget(key), .. } = *a else { return };
                if sim.status_active(c, SEEDS_KEY) {
                    core_to_seed(sim, c, key);
                } else {
                    // seeds left from before share the five places with cores and are older
                    let (f, room) = (sim.f, SEEDS_MAX.saturating_sub(sim.dendro_cores().len()));
                    put(&mut st_of(sim, c).seeds, f, 0, 0, room);
                }
            });
        }
        if sim.chars[c].ascension >= 4 {
            sim.subscribe(Ev::LunarBloom, "nefer-a4", c, |sim, _, &c| sim.add_status(c, A4_KEY, A4_LASTS, true));
        }
        let m = Mod::attack("nefer-veils", -1, c, |sim, a, _, &c| {
            let bonus = t::BURST[4][sim.chars[c].talent_burst() as usize] * state(sim, c).absorbed as f64;
            (a.info.attack_tag == tag::ELEMENTAL_BURST).then(|| one_stat(st::DMGP, bonus))
        });
        sim.add_mod(c, m);
        sim.subscribe(Ev::CharacterSwap, "nefer-exit", c, |sim, a, &c| {
            if matches!(a, Args::Swap { prev, .. } if *prev == c) {
                let src = state(sim, c).dance;
                end_dance(sim, &(c, At(src)));
            }
        });
        Ok(())
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        let s = state(sim, c);
        match fields[0].as_str() {
            "shadow-dance" => Ok(Value::Bool(dances(sim, c))),
            "performances" => Ok(Value::Int(if s.dance >= 0 { (PERFORMANCES - s.performances) as i64 } else { 0 })),
            "veils" => Ok(Value::Int(veils(sim, c) as i64)),
            "seeds" => Ok(Value::Int(alive(&s.seeds, sim.f) as i64)),
            _ => Err(format!("invalid character condition: .{}.{}", sim.chars[c].key, fields.join("."))),
        }
    }

    fn action_stam(&self, sim: &Sim, c: usize, a: Action, p: &Params) -> f64 {
        match a {
            // slithering is paid for as it goes
            Action::Charge if performs(sim, c) || held(p) > 0 => 0.0,
            Action::Charge => charge_stam(sim, c),
            _ => sim.default_action_stam(c, a),
        }
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        for &h in ATTACK_HITMARKS[n] {
            let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Dendro, t::AUTO[n][sim.chars[c].talent_attack() as usize]);
            ai.icd_tag = icd::TAG_NORMAL_ATTACK;
            ai.hitlag_factor = 0.01;
            ai.hitlag_halt_frames = [0.035, 0.035, 0.03, 0.05][n] * 60.0;
            let ap = sim.combat.box_hit(PLAYER, sim.primary(), None, 2.5, 6.0);
            sim.queue_attack(ai, ap, h, h, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n][ATTACK_HITMARKS[n].len() - 1]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        // the frames from an attack, a burst or another charged attack to this one were counted with the windup
        let windup = if matches!(sim.current_state(), AnimState::NormalAttack | AnimState::ChargeAttack | AnimState::Burst) { 0 } else { WINDUP };
        let (now, performing, hold) = (sim.f, performs(sim, c), held(p));
        let from = windup + if performing { 0 } else { hold };
        let s = st_of(sim, c);
        (s.from, s.performing) = (from, performing);
        if performing {
            perform(sim, c, now, windup);
        } else if hold > 0 {
            sim.queue_char_task(c, (c, At(now)), slither, windup.max(1));
        } else {
            release(sim, c, windup);
        }
        let frames = |sim: &Sim, a, &(c, usual, performance): &(usize, Frames, Frames)| {
            let s = state(sim, c);
            s.from + if s.performing { performance[a as usize] } else { usual[a as usize] }
        };
        let (usual, performance) = (charge_frames(), performance_frames());
        let length = from + if performing { PERFORMANCE } else { usual[Action::Invalid as usize] };
        Ok(ActionInfo::new((c, usual, performance), frames, length, windup + 10, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Senet Strategy", tag::ELEMENTAL_ART, Element::Dendro, 0.0);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        let l = sim.chars[c].talent_skill();
        both(sim, c, &mut ai, t::SKILL[0], t::SKILL[1], l, 1.0);
        let ap = sim.combat.circle_on_target(PLAYER, None, REACH);
        sim.queue_attack(ai, ap, 24, 24, vec![cb(c, particles)]);
        start_dance(sim, c);
        if sim.chars[c].ascension >= 1 && sim.moonsign_level() >= 2 {
            sim.add_status(c, SEEDS_KEY, SEEDS_COME, true);
            for key in sim.dendro_cores() {
                core_to_seed(sim, c, key);
            }
        }
        if sim.chars[c].cons >= 2 {
            add_veils(sim, c, 2);
        }
        sim.set_cd_with_delay(c, Action::Skill, 540, 22);
        use Action::*;
        let f = table(52, &[(Attack, 26), (Charge, 29), (Skill, 71), (Burst, 26), (Dash, 38), (Jump, 38), (Walk, 34), (Swap, 25)]);
        Ok(abil_info(f, 25, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let taken = veils(sim, c) as i32;
        let s = st_of(sim, c);
        s.absorbed = taken;
        s.veils.clear();
        let l = sim.chars[c].talent_burst();
        for (i, at) in [101, 145].into_iter().enumerate() {
            let mut ai = hit(c, format!("Sacred Vow {}", i + 1), tag::ELEMENTAL_BURST, Element::Dendro, 0.0);
            ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
            both(sim, c, &mut ai, t::BURST[2 * i], t::BURST[2 * i + 1], l, 1.0);
            let ap = sim.combat.circle_on_target(sim.primary(), None, REACH);
            sim.queue_attack(ai, ap, at, at, vec![]);
        }
        sim.set_cd(c, Action::Burst, 900);
        sim.consume_energy(c, 7);
        use Action::*;
        let f = table(131, &[(Attack, 119), (Skill, 119), (Dash, 120), (Jump, 120), (Walk, 119), (Swap, 118)]);
        let frames = |sim: &Sim, a, &(c, f): &(usize, Frames)| if a == Charge && performs(sim, c) { 124 } else { f[a as usize] };
        Ok(ActionInfo::new((c, f), frames, 131, 118, AnimState::Burst))
    }
}
