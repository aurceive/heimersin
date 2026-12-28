//! Klee (pyro, catalyst): bombs, mines and sparks. Her Hexerei upgrades (the homework: three Explosive Sparks, stronger
//! C1, C2, C4 and C6) and the Secret Rite of two witches (the third attack throws a free Boom-Boom Strike, Boom Badges)
//! are not in gcsim: they follow the talent texts, and Stellar Optimizer for the frames.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, abil_info_offset, attack_info, hit, normal_cancel, one_stat, set, table};
use crate::sim::action::{ActionInfo, Frames, removed_fn};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, CbFn, Snapshot, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, klee as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Klee;

#[derive(Clone, Default)]
struct State {
    /// Explosive Sparks, while their status is on.
    sparks: i32,
    /// C1: failures in a row.
    failures: i32,
    /// The attack whose bomb has already left her hand, and the skill whose particles have come.
    thrown: i32,
    paid: i32,
    /// When Sparks 'n' Splash was cast.
    cast: i32,
    /// Her stats for its sparks.
    snap: Snapshot,
}

crate::canon_struct!(State { sparks, failures, snap } time { thrown, paid, cast });

const SPARK_KEY: &str = "a1-spark";
/// The burst lasts; leaving the field ends it.
const BURST_KEY: &str = "kleeq";
const BURST_LEN: i32 = 746;
const WAVES: [i32; 6] = [186, 294, 401, 503, 610, 718];
const HITMARKS: [i32; 3] = [16, 23, 37];
const BADGES: [(u8, &str); 3] = [(tag::NORMAL, "klee-badge-normal"), (tag::ELEMENTAL_ART, "klee-badge-skill"), (tag::ELEMENTAL_BURST, "klee-badge-burst")];

fn attack_frames() -> [Frames; 3] {
    use Action::*;
    let f = |h, len, own: [(Action, i32); 6]| own.into_iter().fold(normal_cancel(h, len), |f, (a, n)| set(f, a, n));
    [
        f(16, 34, [(Attack, 31), (Charge, 23), (Skill, 6), (Burst, 6), (Dash, 6), (Jump, 6)]),
        f(23, 41, [(Attack, 38), (Charge, 32), (Skill, 2), (Burst, 2), (Dash, 2), (Jump, 2)]),
        set(set(normal_cancel(37, 77), Charge, 49), Walk, 72),
    ]
}

pub fn new(sim: &mut Sim, c: usize, p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 3;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("klee");
    ch.is_hexerei = super::hexerei(p);
    ch.state = Box::new(State { thrown: -1, paid: -1, cast: -10_000, ..State::default() });
    sim.set_num_charges(c, Action::Skill, 2);
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn rite(sim: &Sim, c: usize) -> bool {
    sim.chars[c].is_hexerei && sim.hexerei_count() >= 2
}

fn bursting(sim: &Sim) -> bool {
    sim.status_duration(BURST_KEY) > 0
}

// --- Explosive Sparks ---

fn sparks(sim: &Sim, c: usize) -> i32 {
    if sim.status_active(c, SPARK_KEY) { sim.kit_state_ref::<State>(c).sparks } else { 0 }
}

/// The witch holds three of them.
fn add_spark(sim: &mut Sim, c: usize) {
    let have = sparks(sim, c);
    if sim.chars[c].ascension >= 1 && have < if sim.chars[c].is_hexerei { 3 } else { 1 } {
        st_of(sim, c).sparks = have + 1;
        sim.add_status(c, SPARK_KEY, 1800, true);
    }
}

/// A1: half of the hits of her bombs give one.
fn spark_cb(sim: &Sim, c: usize) -> Option<CbFn> {
    if sim.chars[c].ascension < 1 {
        return None;
    }
    cb(c, |sim, _, &c| {
        const ICD: &str = "a1-icd";
        if !sim.status_active(c, ICD) && sim.roll("klee-a1", 0.5) {
            sim.add_status(c, ICD, 300, true);
            add_spark(sim, c);
        }
    })
}

/// A charged attack leaves her hand and hits after `delay`; a spark makes it stronger.
fn strike(sim: &mut Sim, (c, abil, delay): &(usize, &'static str, i32)) {
    let (c, delay) = (*c, *delay);
    let mut ai = hit(c, *abil, tag::EXTRA, Element::Pyro, t::CHARGE[sim.chars[c].talent_attack() as usize]);
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = 180.0;
    let mut snap = sim.snapshot(c, &mut ai);
    let have = sparks(sim, c);
    if have > 0 {
        snap.stats[st::DMGP] += 0.5;
        if rite(sim, c) {
            let badges = BADGES.iter().filter(|b| sim.status_active(c, b.1)).count();
            ai.mult *= [1.0, 1.15, 1.3, 1.5][badges];
        }
        if !(sim.chars[c].cons >= 6 && rite(sim, c) && sim.roll("klee-c6-keep", 0.5)) {
            st_of(sim, c).sparks = have - 1;
            if have == 1 {
                sim.delete_mod(c, SPARK_KEY);
            }
        }
    }
    let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 3.0);
    let energy = if sim.chars[c].ascension >= 4 { cb(c, a4) } else { None };
    sim.queue_attack_with_snap(ai, snap, ap, delay, vec![energy]);
}

/// A4: energy to the party for a critical hit of the charged attack.
fn a4(sim: &mut Sim, a: &crate::sim::combat::AttackCb, &c: &usize) {
    const ICD: &str = "klee-a4-icd";
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, ICD) && sim.crit_proc("klee-a4", 1.0) {
        sim.add_status(c, ICD, 36, true);
        for i in 0..sim.chars.len() {
            sim.add_energy(i, "klee-a4", 2.0);
        }
    }
}

// --- constellations ---

fn splash(sim: &Sim, c: usize, abil: &str, mult: f64) -> AttackInfo {
    let mut ai = hit(c, abil, tag::ELEMENTAL_BURST, Element::Pyro, mult * t::BURST[sim.chars[c].talent_burst() as usize]);
    ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
    ai.can_be_defense_halted = true;
    ai.is_deployable = true;
    ai
}

fn near_enemy(sim: &Sim, r: f64) -> crate::sim::combat::AttackPattern {
    sim.combat.circle_on_target(sim.primary(), None, r)
}

/// C1: a chance of one more spark, 10% and 8% more after every failure.
fn c1(sim: &mut Sim, c: usize, delay: i32) {
    if sim.chars[c].cons < 1 {
        return;
    }
    let p = 0.1 + 0.08 * f64::from(st_of(sim, c).failures);
    if !sim.roll("klee-c1", p.min(1.0)) {
        st_of(sim, c).failures += 1;
        return;
    }
    st_of(sim, c).failures = 0;
    let ai = splash(sim, c, "Sparks'n'Splash (C1)", 1.2);
    let ap = near_enemy(sim, 1.5);
    sim.queue_attack(ai, ap, 0, delay, vec![]);
    if sim.chars[c].is_hexerei {
        sim.add_mod(c, Mod::stat_const("klee-c1-atk", 720, Some(st::ATKP), one_stat(st::ATKP, 0.6)).hitlag());
    }
}

/// C2: less defence.
fn c2_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if let TargetRef::Enemy(e) = a.target
            && sim.chars[c].cons >= 2
        {
            sim.enemy_add_def_mod(e, "kleec2", 600, true, -0.233);
        }
    })
}

/// C4: the explosion at the end of the burst, twice as strong with her on the field.
fn c4(sim: &mut Sim, c: usize, here: bool) {
    if sim.chars[c].cons < 4 {
        return;
    }
    let mut ai = hit(c, "Sparkly Explosion (C4)", tag::NONE, Element::Pyro, 5.55);
    ai.durability = 50.0;
    ai.can_be_defense_halted = true;
    ai.is_deployable = true;
    let mut snap = sim.snapshot(c, &mut ai);
    if here {
        snap.stats[st::DMGP] += 1.0;
    }
    let ap = sim.combat.circle_on_target(PLAYER, None, 5.0);
    sim.queue_attack_with_snap(ai, snap, ap, 0, vec![]);
}

// --- normal attacks ---

/// The bomb flies when its time comes, or at once if she does something else.
fn throw(sim: &mut Sim, &(c, At(from), n, travel): &(usize, At, usize, i32)) {
    if std::mem::replace(&mut st_of(sim, c).thrown, from) == from {
        return;
    }
    let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Pyro, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
    ai.icd_tag = icd::TAG_KLEE_FIRE_DAMAGE;
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = [65.0, 65.0, 130.0][n];
    let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, [1.0, 1.0, 1.5][n]);
    let spark = spark_cb(sim, c);
    sim.queue_attack(ai, ap, 0, travel, vec![spark]);
    c1(sim, c, travel);
}

/// Secret Rite: with a spark the third attack brings a Boom-Boom Strike, and C6 can bring it to the others in the burst.
fn free_strike(sim: &mut Sim, c: usize, n: usize) {
    if !rite(sim, c) || sparks(sim, c) == 0 {
        return;
    }
    if n == 2 || sim.chars[c].cons >= 6 && bursting(sim) && sim.roll("klee-c6-strike", 0.4) {
        sim.add_task((c, "Boom-Boom Strike", 10), strike, 30);
        c1(sim, c, 20);
    }
}

// --- the burst ---

fn wave(sim: &mut Sim, &c: &usize) {
    if !bursting(sim) {
        return;
    }
    let snap = sim.kit_state_ref::<State>(c).snap.clone();
    let shoot = |sim: &mut Sim, delay| {
        let ai = splash(sim, c, "Sparks'n'Splash", 1.0);
        let ap = near_enemy(sim, 1.5);
        sim.queue_attack_with_snap(ai, snap.clone(), ap, delay, vec![]);
    };
    shoot(sim, 0);
    shoot(sim, 12);
    if sim.roll("klee-wave-2", 0.3) {
        shoot(sim, 12);
    }
    shoot(sim, 24);
    if sim.roll("klee-wave-3", 0.5) {
        shoot(sim, 24);
    }
}

impl Kit for Klee {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::CharacterSwap, "klee-exit", c, |sim, _, &c| {
            if bursting(sim) {
                sim.add_global_status(BURST_KEY, 0);
                st_of(sim, c).cast = -10_000;
                c4(sim, c, false);
            }
        });
        if rite(sim, c) {
            sim.subscribe(Ev::EnemyDamage, "klee-badges", c, |sim, a, &c| {
                let Args::Damage { atk, amount, .. } = a else { return };
                if atk.info.actor != c || *amount == 0.0 {
                    return;
                }
                if let Some(b) = BADGES.iter().find(|b| b.0 == atk.info.attack_tag) {
                    sim.add_status(c, b.1, 1200, true);
                }
            });
        }
        Ok(())
    }

    /// Secret Rite: nothing breaks her series in the burst.
    fn keeps_series(&self, sim: &Sim, c: usize) -> bool {
        rite(sim, c) && bursting(sim)
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let mut f = attack_frames();
        let mut h = HITMARKS[n];
        // the bomb comes out nine frames later after these
        if matches!(sim.current_state(), AnimState::Dash | AnimState::Skill | AnimState::Burst) {
            h += 9;
            for (i, v) in f[0].iter_mut().enumerate() {
                if ![Action::Burst, Action::Dash, Action::Jump, Action::Skill].iter().any(|&a| a as usize == i) {
                    *v += 9;
                }
            }
        }
        let first = f[n].into_iter().min().expect("frames");
        let mut r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], first);
        let d = (c, At(sim.f), n, p.get("travel").copied().unwrap_or(10) as i32);
        r.on_removed = Some(removed_fn(d, |sim, next, d| {
            if matches!(next, AnimState::Skill | AnimState::Burst | AnimState::Dash | AnimState::Jump) {
                throw(sim, d);
            }
        }));
        r.queue_action(d, throw, h);
        free_strike(sim, c, n);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        let travel = p.get("travel").copied().unwrap_or(10) as i32;
        let windup = match sim.current_state() {
            AnimState::NormalAttack if matches!(sim.chars[c].normal_counter, 1 | 2) => 14,
            AnimState::Skill => 14,
            _ => 0,
        };
        sim.add_task((c, "Charge", 15 + travel), strike, 61 - windup);
        c1(sim, c, 76 - windup + travel);
        let f = table(113, &[(Attack, 59), (Charge, 59), (Skill, 59), (Burst, 59), (Dash, 31), (Jump, 30), (Swap, 104)]);
        Ok(abil_info_offset(f, 30, -windup, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        const THROW: i32 = 33;
        let get = |k, d| p.get(k).copied().unwrap_or(d) as i32;
        let l = sim.chars[c].talent_skill() as usize;
        let witch = sim.chars[c].is_hexerei;
        if witch {
            add_spark(sim, c);
        }
        // both hits take her stats now
        let mut bounce = hit(c, "Jumpy Dumpty (Bounce)", tag::ELEMENTAL_ART, Element::Pyro, t::JUMPY[l]);
        bounce.icd_tag = icd::TAG_KLEE_FIRE_DAMAGE;
        bounce.strike_type = StrikeType::Blunt;
        bounce.poise_dmg = 40.0;
        let mut mine = hit(c, "Jumpy Dumpty (Mine)", tag::ELEMENTAL_ART, Element::Pyro, t::MINE[l]);
        mine.icd_tag = icd::TAG_KLEE_FIRE_DAMAGE;
        mine.can_be_defense_halted = true;
        mine.is_deployable = true;
        let bounce_snap = sim.snapshot(c, &mut bounce);
        let mine_snap = sim.snapshot(c, &mut mine);
        let f = table(
            75,
            &[(Attack, 66), (Charge, 69), (Skill, 68), (Burst, if get("release", 1) == 0 { 5 } else { 34 }), (Dash, 37), (Jump, 35), (Swap, 74)],
        );
        let first = f.into_iter().min().expect("frames");
        let mut r = abil_info(f, first, AnimState::Skill);
        let counts = (get("bounce", 1), get("mine", 2), get("mine_delay", 240));
        let d = (c, At(sim.f), counts, (bounce, bounce_snap), (mine, mine_snap));
        let thrown = |sim: &mut Sim, (c, from, counts, bounce, mine): &(usize, At, (i32, i32, i32), (AttackInfo, Snapshot), (AttackInfo, Snapshot))| {
            let (c, from, (bounces, mines, mine_delay)) = (*c, *from, *counts);
            let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 4.0);
            let particles = cb((c, from), |sim, a, &(c, At(from))| {
                if a.target.kind() == TargetKind::Enemy && std::mem::replace(&mut st_of(sim, c).paid, from) != from {
                    let d = sim.chars[c].particle_delay;
                    sim.queue_particle("klee", 4.0, Element::Pyro, d);
                }
            });
            // the homework: every hit of the skill lowers defence
            let c2 = if sim.chars[c].is_hexerei { c2_cb(c) } else { None };
            let spark = spark_cb(sim, c);
            for i in 0..bounces.min(3) as usize {
                let mut ai = bounce.0.clone();
                if i == 2 {
                    ai.durability = 50.0;
                }
                let cbs = vec![spark.clone(), particles.clone(), c2.clone()];
                sim.queue_attack_with_snap(ai, bounce.1.clone(), ap.clone(), [71, 111, 140][i] - THROW, cbs);
            }
            let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 2.0);
            for _ in 0..mines {
                sim.queue_attack_with_snap(mine.0.clone(), mine.1.clone(), ap.clone(), mine_delay - THROW, vec![c2_cb(c)]);
            }
            c1(sim, c, 71 - THROW);
            sim.set_cd(c, Action::Skill, 1200);
        };
        r.queue_action(d, thrown, THROW);
        Ok(r)
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let witch = sim.chars[c].is_hexerei;
        sim.add_global_status(BURST_KEY, BURST_LEN);
        let now = sim.f;
        st_of(sim, c).cast = now;
        if witch {
            add_spark(sim, c);
        }
        let aim = |sim: &mut Sim, &c: &usize| {
            let mut ai = splash(sim, c, "Sparks'n'Splash", 1.0);
            let snap = sim.snapshot(c, &mut ai);
            st_of(sim, c).snap = snap;
        };
        sim.add_task(c, aim, 100);
        for start in WAVES {
            sim.add_task(c, wave, start);
        }
        if sim.chars[c].cons >= 6 {
            for at in [326, 506, 686] {
                let energy = |sim: &mut Sim, &c: &usize| {
                    if bursting(sim) {
                        for i in (0..sim.chars.len()).filter(|&i| i != c) {
                            sim.add_energy(i, "klee-c6", 3.0);
                        }
                    }
                };
                sim.add_task(c, energy, at);
            }
            for i in 0..sim.chars.len() {
                let v = if witch && i == c { 0.5 } else { 0.1 };
                sim.add_mod(i, Mod::stat_const("klee-c6", 1500, Some(st::PYROP), one_stat(st::PYROP, v)).hitlag());
            }
        }
        if witch && sim.chars[c].cons >= 4 {
            let end = |sim: &mut Sim, &(c, At(cast)): &(usize, At)| {
                if sim.kit_state_ref::<State>(c).cast == cast {
                    c4(sim, c, true);
                }
            };
            sim.add_task((c, At(now)), end, BURST_LEN);
        }
        c1(sim, c, WAVES[0]);
        sim.set_cd_with_delay(c, Action::Burst, 900, 9);
        sim.consume_energy(c, 12);
        use Action::*;
        Ok(abil_info(table(139, &[(Dash, 103), (Jump, 104), (Walk, 102), (Swap, 101)]), 101, AnimState::Burst))
    }

    fn action_stam(&self, sim: &Sim, c: usize, a: Action, _p: &Params) -> f64 {
        match a {
            Action::Charge if sparks(sim, c) > 0 => 0.0,
            Action::Charge => 50.0,
            _ => sim.default_action_stam(c, a),
        }
    }
}
