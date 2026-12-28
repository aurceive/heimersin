//! Nefer (dendro, catalyst): blooms of the party become Lunar-Blooms. For nine seconds after her skill she spends verdant
//! dew on Phantasm Performance, `charge`, where her shades deal Lunar-Bloom damage.
//!
//! gcsim does not have her. Multipliers are the game's, from Stellar Optimizer; the frames are its estimates, for nobody
//! has published them, and radii are estimates too. A4 is not here: the dew that slithering gives at mastery up to 500
//! is not known. A dash cuts the performance after her own hits, the shades finish it.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, lunar_bloom, normal_cancel, one_stat, set, table};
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
}

crate::canon_struct!(State { performances, seeds, veils, absorbed } time { dance });

const SEEDS_KEY: &str = "nefer-seeds";
const PARTICLE_ICD_KEY: &str = "nefer-particle-icd";
const EM_KEY: &str = "nefer-a1";
const C4_KEY: &str = "nefer-c4";
const DANCE: i32 = 540;
const PERFORMANCES: i32 = 3;
const SEEDS_COME: i32 = 900;
const SEED_LIFE: i32 = 360;
const SEEDS_MAX: usize = 5;
const C4_STAYS: i32 = 270;
const REACH: f64 = 5.0;

const ATTACK_HITMARKS: [&[i32]; 4] = [&[18], &[16], &[14, 26], &[24]];

fn attack_frames() -> [Frames; 4] {
    let f = |hit, all, a, ch| set(set(normal_cancel(hit, all), Action::Attack, a), Action::Charge, ch);
    [f(18, 32, 26, 30), f(16, 34, 27, 30), f(26, 48, 40, 42), normal_cancel(24, 62)]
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

/// One hit of the performance: how much the veils add is known when it starts.
fn perform(sim: &mut Sim, c: usize) -> ActionInfo {
    sim.player.dew.spend(1);
    let s = st_of(sim, c);
    s.performances += 1;
    let (last, src) = (s.performances == PERFORMANCES, s.dance);
    let cons = sim.chars[c].cons;
    let l = sim.chars[c].talent_skill();
    let k = 1.0 + 0.08 * veils(sim, c) as f64;
    let more = if cons >= 1 { 0.6 } else { 0.0 };

    let mut hits = vec![];
    for (i, at) in [22, 40].into_iter().enumerate() {
        let abil = format!("Phantasm Performance {} (Nefer)", i + 1);
        if i == 1 && cons >= 6 {
            hits.push((lunar_bloom(c, &abil, (0.85 + more) * k), at));
            continue;
        }
        let mut ai = hit(c, abil, tag::EXTRA, Element::Dendro, 0.0);
        ai.icd_tag = icd::TAG_EXTRA_ATTACK;
        both(sim, c, &mut ai, t::SKILL[4 + 2 * i], t::SKILL[5 + 2 * i], l, k);
        hits.push((ai, at));
    }
    for (i, at) in [58, 74, 96].into_iter().enumerate() {
        hits.push((lunar_bloom(c, &format!("Phantasm Performance {} (Shades)", i + 1), (t::SKILL[8 + i][l as usize] + more) * k), at));
    }
    if cons >= 6 {
        hits.push((lunar_bloom(c, "Phantasm Performance (C6)", (1.2 + more) * k), 104));
    }
    for (ai, at) in hits {
        let ap = sim.combat.circle_on_target(sim.primary(), None, REACH);
        sim.queue_attack(ai, ap, at, at, vec![]);
    }
    if last {
        sim.queue_char_task(c, (c, At(src)), end_dance, 100);
    }
    use Action::*;
    abil_info(table(100, &[(Attack, 96), (Skill, 96), (Burst, 96), (Dash, 60), (Swap, 96)]), 60, AnimState::ChargeAttack)
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 30, false);
        let n = if sim.roll("nefer-particle", 0.67) { 3.0 } else { 2.0 };
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("nefer", n, Element::Dendro, d);
    }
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
                if let Args::Hit { target: TargetRef::Gadget(key), .. } = *a
                    && sim.status_active(c, SEEDS_KEY)
                {
                    core_to_seed(sim, c, key);
                }
            });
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

    fn action_stam(&self, sim: &Sim, c: usize, a: Action, _p: &Params) -> f64 {
        match a {
            Action::Charge if performs(sim, c) => 0.0,
            Action::Charge if dances(sim, c) => 25.0,
            _ => sim.default_action_stam(c, a),
        }
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        for &h in ATTACK_HITMARKS[n] {
            let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Dendro, t::AUTO[n][sim.chars[c].talent_attack() as usize]);
            ai.icd_tag = icd::TAG_NORMAL_ATTACK;
            ai.hitlag_factor = 0.01;
            ai.hitlag_halt_frames = [0.04, 0.04, 0.03, 0.04][n] * 60.0;
            let ap = sim.combat.box_hit(PLAYER, sim.primary(), None, 2.5, 6.0);
            sim.queue_attack(ai, ap, h, h, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n][ATTACK_HITMARKS[n].len() - 1]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        absorb(sim, c);
        if performs(sim, c) {
            return Ok(perform(sim, c));
        }
        const HIT: i32 = 52;
        let mut ai = hit(c, "Charge", tag::EXTRA, Element::Dendro, t::AUTO[4][sim.chars[c].talent_attack() as usize]);
        ai.hitlag_factor = 0.01;
        ai.hitlag_halt_frames = 0.08 * 60.0;
        let ap = sim.combat.box_hit(PLAYER, sim.primary(), None, 3.0, 6.0);
        sim.queue_attack(ai, ap, HIT, HIT, vec![]);
        use Action::*;
        Ok(abil_info(table(66, &[(Attack, 62), (Skill, 62), (Burst, 62), (Dash, HIT), (Swap, 62)]), HIT, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Senet Strategy", tag::ELEMENTAL_ART, Element::Dendro, 0.0);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        let l = sim.chars[c].talent_skill();
        both(sim, c, &mut ai, t::SKILL[0], t::SKILL[1], l, 1.0);
        let ap = sim.combat.circle_on_target(PLAYER, None, REACH);
        sim.queue_attack(ai, ap, 18, 18, vec![cb(c, particles)]);
        start_dance(sim, c);
        if sim.chars[c].ascension >= 1 && sim.moonsign_level() >= 2 {
            sim.add_status(c, SEEDS_KEY, SEEDS_COME, false);
            for key in sim.dendro_cores() {
                core_to_seed(sim, c, key);
            }
        }
        if sim.chars[c].cons >= 2 {
            add_veils(sim, c, 2);
        }
        sim.set_cd(c, Action::Skill, 540);
        use Action::*;
        Ok(abil_info(table(40, &[(Charge, 30), (Attack, 34), (Burst, 34), (Swap, 36)]), 30, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let taken = veils(sim, c) as i32;
        let s = st_of(sim, c);
        s.absorbed = taken;
        s.veils.clear();
        let l = sim.chars[c].talent_burst();
        for (i, at) in [70, 100].into_iter().enumerate() {
            let mut ai = hit(c, format!("Sacred Vow {}", i + 1), tag::ELEMENTAL_BURST, Element::Dendro, 0.0);
            ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
            both(sim, c, &mut ai, t::BURST[2 * i], t::BURST[2 * i + 1], l, 1.0);
            let ap = sim.combat.circle_on_target(sim.primary(), None, REACH);
            sim.queue_attack(ai, ap, at, at, vec![]);
        }
        sim.set_cd(c, Action::Burst, 900);
        sim.consume_energy(c, 5);
        use Action::*;
        Ok(abil_info(table(115, &[(Attack, 112), (Skill, 112), (Swap, 110)]), 110, AnimState::Burst))
    }
}
