//! Skirk (cryo, sword): no energy, her burst runs on Serpent's Subtlety. The skill either gives it for the burst or,
//! pressed once, turns her attacks into cryo ones until the subtlety runs out; then the burst strengthens them.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, atk_spd_adjust, hit, normal_cancel, one_stat, pt, queue_own_hit, set, table};
use crate::num::Real;
use crate::sim::action::{ActionInfo, Frames, removed_fn};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackPattern, CbFn, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, skirk as t};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, StrikeType, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Skirk;

#[derive(Clone, Default)]
struct State {
    subtlety: f64,
    /// The Seven-Phase Flash that runs now, by the frame it began (−1 — none).
    flash: i32,
    /// Her last normal attack was made in the Flash.
    flashed: bool,
    /// Attacks the burst still strengthens and the rifts it has absorbed.
    strong: i32,
    strong_rifts: usize,
    /// Void Rifts on the ground, the oldest first.
    rifts: Vec<At>,
    /// How many steps of 9 frames the subtlety does not run out for.
    pause: i32,
    /// C6: stacks by her own time.
    c6: Vec<i32>,
}

crate::canon_struct!(State { subtlety, flashed, strong, strong_rifts, rifts, pause, c6 } time { flash });

const FLASH_KEY: &str = "seven-phase-flash";
const PARTICLE_ICD_KEY: &str = "skirk-particle-icd";
const HOLD_KEY: &str = "skirk-hold-e-anim";
const EXTINCTION_KEY: &str = "skirk-burst-extinction";
const EXTINCTION_ICD_KEY: &str = "skirk-burst-extinction-icd";
const EXTINCTION_ANIM_KEY: &str = "skirk-burst-extinction-anim";
const A1_ICD_KEY: &str = "skirk-a1-icd";
const A4_KEYS: [&str; 4] = ["deaths-crossing-char0", "deaths-crossing-char1", "deaths-crossing-char2", "deaths-crossing-char3"];
const C2_KEY: &str = "skirk-c2";
const C6_ICD_KEY: &str = "skirk-c6-icd";

const MAX_SUBTLETY: f64 = 100.0;
const FLASH_LEN: i32 = 754;
const RIFT_LEN: i32 = 1054;
const C6_LEN: i32 = 900;
const DASH_LEN: i32 = 11;
/// The first attack of a series has a windup; it is skipped after another attack.
const WINDUP: i32 = 2;

const RUIN_HITMARKS: [i32; 5] = [109, 111, 114, 125, 135];
const RUIN_FINAL: i32 = 158;

/// A4 by the number of other hydro and cryo characters whose hits she has seen.
const A4_ATTACK: [f64; 4] = [1.0, 1.1, 1.2, 1.7];
const A4_BURST: [f64; 4] = [1.0, 1.05, 1.15, 1.6];
const C4_ATK: [f64; 4] = [0.0, 0.1, 0.2, 0.4];

/// A hit of a normal attack: hitmark, hitlag, offset, width and height (0 — a circle of this radius).
type Swing = (i32, f64, f64, f64, f64);
const SWINGS: [&[Swing]; 5] = [
    &[(13, 0.02, 0.3, 2.0, 0.0)],
    &[(7, 0.03, -0.3, 2.2, 0.0)],
    &[(8, 0.03, -1.8, 2.5, 3.5), (22, 0.0, -1.8, 2.5, 3.5)],
    &[(11, 0.05, -1.0, 2.5, 6.0)],
    &[(35, 0.06, -0.3, 3.2, 0.0)],
];
const FLASH_SWINGS: [&[Swing]; 5] = [
    &[(12, 0.02, -0.4, 7.0, 5.0)],
    &[(11, 0.03, -0.4, 7.0, 3.5)],
    &[(11, 0.03, -0.4, 6.0, 3.5), (23, 0.0, -0.2, 6.0, 3.5)],
    &[(11, 0.03, -0.5, 5.0, 6.0), (27, 0.0, -0.5, 5.0, 6.0)],
    &[(25, 0.06, -0.4, 11.0, 6.0)],
];

fn cancels(hit: i32, all: i32, attack: i32, charge: i32) -> Frames {
    set(set(normal_cancel(hit, all), Action::Attack, attack), Action::Charge, charge)
}

fn attack_frames() -> [Frames; 5] {
    [cancels(13, 27, 19, 20), cancels(7, 25, 18, 21), cancels(22, 43, 37, 30), cancels(11, 23, 19, 20), cancels(35, 72, 67, 48)]
}

fn flash_frames() -> [Frames; 5] {
    [cancels(12, 30, 12, 13), cancels(11, 43, 21, 12), cancels(23, 42, 31, 34), cancels(27, 60, 33, 40), cancels(25, 72, 51, 42)]
}

pub fn new(sim: &mut Sim, c: usize, p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 0.0;
    ch.normal_hit_num = 5;
    ch.skill_con = 5;
    ch.burst_con = 3;
    ch.body = super::body("skirk");
    let start = p.get("start_energy").or(p.get("start_serpents_subtlety"));
    let subtlety = start.map_or(MAX_SUBTLETY, |&x| (x as f64).clamp(0.0, MAX_SUBTLETY));
    ch.state = Box::new(State { subtlety, flash: -1, ..Default::default() });
    Ok(())
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn change(sim: &mut Sim, c: usize, by: f64) {
    let s = st_of(sim, c);
    s.subtlety = (s.subtlety + by).clamp(0.0, MAX_SUBTLETY);
}

fn a4_stacks(sim: &Sim, c: usize) -> usize {
    A4_KEYS.iter().filter(|k| sim.status_active(c, k)).count()
}

// --- the Flash ---

fn enter(sim: &mut Sim, c: usize) {
    let src = sim.f;
    st_of(sim, c).flash = src;
    sim.add_status(c, FLASH_KEY, FLASH_LEN, false);
    gain(sim, c);
    sim.add_task((c, At(src)), run_out, 12);
    sim.add_task((c, At(src)), |sim, &(c, At(src))| exit(sim, c, src), FLASH_LEN);
}

/// Subtlety from the skill.
fn gain(sim: &mut Sim, c: usize) {
    change(sim, c, 45.0);
    if sim.chars[c].cons >= 2 {
        change(sim, c, 10.0);
    }
}

/// The subtlety runs out by 7 a second; absorbed rifts stop that for a while.
fn run_out(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    if state(sim, c).flash != src {
        return;
    }
    if state(sim, c).pause == 0 {
        change(sim, c, -1.4);
        if state(sim, c).subtlety == 0.0 && sim.status_active(c, FLASH_KEY) {
            exit(sim, c, src);
        }
    }
    sim.add_task((c, At(src)), run_out, 12);
}

fn exit(sim: &mut Sim, c: usize, src: i32) {
    if state(sim, c).flash != src {
        return;
    }
    let s = st_of(sim, c);
    (s.flash, s.subtlety) = (-1, 0.0);
    for k in [C2_KEY, FLASH_KEY, EXTINCTION_KEY] {
        sim.delete_mod(c, k);
    }
    sim.set_cd(c, Action::Skill, 480);
}

// --- Void Rifts ---

/// A1: reactions with cryo leave rifts.
fn new_rift(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    if !matches!(a, Args::Hit { target, .. } if target.kind() == TargetKind::Enemy) || sim.status_active(c, A1_ICD_KEY) {
        return;
    }
    sim.add_status(c, A1_ICD_KEY, 150, true);
    // some of her actions absorb rifts all along
    if sim.status_active(c, HOLD_KEY) {
        absorbed(sim, c, 1);
    } else if sim.status_active(c, EXTINCTION_ANIM_KEY) {
        absorbed(sim, c, 1);
        let s = st_of(sim, c);
        s.strong_rifts = (s.strong_rifts + 1).min(3);
    } else {
        let now = At(sim.f);
        push(&mut st_of(sim, c).rifts, now);
    }
}

/// Three at most: a new one takes the place of the oldest.
fn push<T>(v: &mut Vec<T>, x: T) {
    if v.len() == 3 {
        v.remove(0);
    }
    v.push(x);
}

fn absorb(sim: &mut Sim, c: usize) -> usize {
    let now = sim.f;
    let n = std::mem::take(&mut st_of(sim, c).rifts).iter().filter(|x| x.0 + RIFT_LEN >= now).count();
    absorbed(sim, c, n);
    n
}

fn absorbed(sim: &mut Sim, c: usize, n: usize) {
    if n == 0 {
        return;
    }
    change(sim, c, n as f64 * 8.0);
    if state(sim, c).pause == 0 {
        sim.add_task(c, pause_step, 9);
    }
    let s = st_of(sim, c);
    s.pause = (s.pause + 2 * n as i32).min(6);
    let (cons, now) = (sim.chars[c].cons, sim.chars[c].time_passed);
    for _ in 0..n {
        if cons >= 1 {
            let mut ai = hit(c, "Far to Fall (C1)", tag::EXTRA, Element::Cryo, 5.0);
            ai.icd_tag = icd::TAG_SKIRK_CONS;
            let ap = sim.box_on_player(Some(pt(0.0, -3.0)), 4.0, 8.0);
            sim.queue_attack(ai, ap, 3, 3, vec![]);
        }
        if cons >= 6 {
            push(&mut st_of(sim, c).c6, now);
        }
    }
}

fn pause_step(sim: &mut Sim, &c: &usize) {
    let s = st_of(sim, c);
    s.pause -= 1;
    if s.pause > 0 {
        sim.add_task(c, pause_step, 9);
    }
}

// --- C6 ---

fn c6_hit(sim: &mut Sim, c: usize) {
    let now = sim.chars[c].time_passed;
    let stacks = &mut st_of(sim, c).c6;
    // stacks that are over go away with the one that is spent
    let Some(i) = stacks.iter().position(|x| x + C6_LEN >= now) else {
        stacks.clear();
        return;
    };
    stacks.drain(..=i);
    if sim.status_active(c, C6_ICD_KEY) {
        return;
    }
    // 0.2 s and two frames more: at 60 frames a second the third attack never does it twice
    sim.add_status(c, C6_ICD_KEY, 14, true);
    let mut ai = hit(c, "Havoc: Sever (Normal)", tag::NORMAL, Element::Cryo, 1.8 * A4_ATTACK[a4_stacks(sim, c)]);
    ai.icd_tag = icd::TAG_NORMAL_ATTACK;
    ai.strike_type = StrikeType::Slash;
    let ap = sim.circle_on_player(None, 5.0);
    for i in 1..=3 {
        sim.queue_attack(ai.clone(), ap.clone(), i * 3, i * 3, vec![]);
    }
}

fn c6_cb(sim: &Sim, c: usize, n: usize) -> Option<CbFn> {
    if sim.chars[c].cons < 6 || !matches!(n, 2 | 4) {
        return None;
    }
    cb(c, |sim, a, &c| {
        if a.target.kind() == TargetKind::Enemy {
            c6_hit(sim, c);
        }
    })
}

// --- bursts ---

/// Havoc: Ruin, the burst outside the Flash.
fn ruin(sim: &mut Sim, c: usize) -> ActionInfo {
    let (lvl, cons) = (sim.chars[c].talent_burst() as usize, sim.chars[c].cons);
    let extra = (state(sim, c).subtlety - 50.0).min(if cons >= 2 { 22.0 } else { 12.0 }).max(0.0);
    let a4 = A4_BURST[a4_stacks(sim, c)];
    let ap = sim.box_on_player(Some(pt(0.0, -5.0)), 14.0, 12.0);
    let slash = |abil, base: &[f64]| {
        let mut ai = hit(c, abil, tag::ELEMENTAL_BURST, Element::Cryo, (base[lvl] + extra * t::BURST_BONUS[lvl]) * a4);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        ai
    };
    for h in RUIN_HITMARKS {
        sim.queue_attack(slash("Havoc: Ruin (DoT)", t::BURST_DOT), ap.clone(), h, h, vec![]);
    }
    sim.queue_attack(slash("Havoc: Ruin (Final)", t::BURST_FINAL), ap, RUIN_FINAL, RUIN_FINAL, vec![]);
    if cons >= 6 {
        let now = sim.chars[c].time_passed;
        let n = std::mem::take(&mut st_of(sim, c).c6).iter().filter(|&&x| x + C6_LEN >= now).count();
        let mut ai = hit(c, "Havoc: Sever (Burst)", tag::ELEMENTAL_BURST, Element::Cryo, 7.5 * a4);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        let ap = sim.circle_on_player(None, 5.0);
        for _ in 0..n {
            sim.queue_attack(ai.clone(), ap.clone(), 12, 12, vec![]);
        }
    }
    sim.add_task(c, |sim, &c| st_of(sim, c).subtlety = 0.0, 7);
    sim.set_cd(c, Action::Burst, 900);
    use Action::*;
    abil_info(table(151, &[(Attack, 100), (Charge, 102), (Skill, 102), (Dash, 102), (Jump, 102), (Swap, 101)]), 100, AnimState::Burst)
}

/// Havoc: Extinction, the burst in the Flash: ten attacks are stronger.
fn extinction(sim: &mut Sim, c: usize) -> ActionInfo {
    sim.add_status(c, EXTINCTION_KEY, 750, false);
    st_of(sim, c).strong = 10;
    let n = absorb(sim, c);
    st_of(sim, c).strong_rifts = n;
    sim.add_status(c, EXTINCTION_ANIM_KEY, 41, true);
    if sim.chars[c].cons >= 2 {
        // the buff comes at the end of the burst: the hits of C1 made by it are without it
        let buff = |sim: &mut Sim, &c: &usize| {
            let m = Mod::stat(C2_KEY, 750, Some(st::ATKP), c, |sim, &c| sim.status_active(c, FLASH_KEY).then(|| one_stat(st::ATKP, 0.7)));
            sim.add_stat_mod(c, m);
        };
        sim.queue_char_task(c, c, buff, 39);
    }
    sim.set_cd(c, Action::Burst, 900);
    use Action::*;
    let mut r = abil_info(table(41, &[(Attack, 39), (Charge, 39), (Dash, 40), (Jump, 40), (Swap, 39)]), 39, AnimState::Burst);
    r.on_removed = Some(removed_fn(c, |sim, _, &c| sim.delete_mod(c, EXTINCTION_ANIM_KEY)));
    r
}

fn strengthen(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Hit { atk, .. } = a else { return };
    if atk.info.actor != c || atk.info.attack_tag != tag::NORMAL || state(sim, c).strong <= 0 {
        return;
    }
    if !sim.status_active(c, EXTINCTION_KEY) || sim.status_active(c, EXTINCTION_ICD_KEY) {
        return;
    }
    sim.add_status(c, EXTINCTION_ICD_KEY, 6, true);
    let s = st_of(sim, c);
    s.strong -= 1;
    let (over, rifts) = (s.strong <= 0, s.strong_rifts);
    if over {
        sim.delete_mod(c, EXTINCTION_KEY);
    }
    atk.snapshot.stats[st::DMGP] += t::BURST_D_M_G[rifts][sim.chars[c].talent_burst() as usize];
}

// --- attacks ---

fn swing(sim: &mut Sim, c: usize, flash: bool) -> ActionInfo {
    let n = sim.chars[c].normal_counter as usize;
    let before = sim.current_state();
    let ready = before == AnimState::NormalAttack || !flash && before == AnimState::Burst;
    let skipped = if n == 0 && ready { WINDUP } else { 0 };
    let ch = &sim.chars[c];
    let (swings, mults, lvl, frames) = if flash {
        (FLASH_SWINGS[n], t::SKILL_ATTACK[n], ch.talent_skill(), flash_frames()[n])
    } else {
        (SWINGS[n], t::ATTACK[n], ch.talent_attack(), attack_frames()[n])
    };
    let a4 = if flash { A4_ATTACK[a4_stacks(sim, c)] } else { 1.0 };
    let mut last = 0;
    for (&(h, halt, y, w, l), mult) in swings.iter().zip(mults) {
        let (abil, ele) = if flash { (format!("Normal (Skill) {n}"), Element::Cryo) } else { (format!("Normal {n}"), Element::Physical) };
        let mut ai = hit(c, abil, tag::NORMAL, ele, mult[lvl as usize] * a4);
        ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        ai.strike_type = StrikeType::Slash;
        ai.hitlag_factor = if halt > 0.0 { 0.01 } else { 0.0 };
        ai.hitlag_halt_frames = halt * 60.0;
        ai.ignore_infusion = flash;
        let ap: AttackPattern = if l > 0.0 { sim.box_on_player(Some(pt(0.0, y)), w, l) } else { sim.circle_on_player(Some(pt(0.0, y)), w) };
        let c6 = if flash { c6_cb(sim, c, n) } else { None };
        last = h - skipped;
        queue_own_hit(sim, c, ai, ap, last, vec![c6]);
    }
    st_of(sim, c).flashed = flash;
    sim.chars[c].advance_normal_index();
    let len = frames[Action::Invalid as usize] - skipped;
    // attack speed that comes during the attack already counts
    let cancel = |sim: &Sim, a: Action, (c, f, skipped): &(usize, Frames, i32)| atk_spd_adjust(f[a as usize], sim.char_stat(*c, st::ATKSPD).pin()) - skipped;
    ActionInfo::new((c, frames, skipped), cancel, len, last, AnimState::NormalAttack)
}

impl Kit for Skirk {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        let (asc, cons) = (sim.chars[c].ascension, sim.chars[c].cons);
        sim.subscribe(Ev::CharacterSwap, "skirk-exit", c, |sim, _, &c| {
            if sim.status_active(c, FLASH_KEY) {
                let src = state(sim, c).flash;
                exit(sim, c, src);
            }
        });
        sim.subscribe(Ev::EnemyDamage, "skirk-particles", c, |sim, a, &c| {
            let Args::Damage { atk, .. } = a else { return };
            if atk.info.actor == c && atk.info.element == Element::Cryo && !sim.status_active(c, PARTICLE_ICD_KEY) {
                sim.add_status(c, PARTICLE_ICD_KEY, 900, false);
                let d = sim.chars[c].particle_delay;
                sim.queue_particle("skirk", 4.0, Element::Cryo, d);
            }
        });
        sim.subscribe(Ev::EnemyHit, "skirk-burst-extinction-dmg", c, strengthen);
        if asc >= 1 {
            for (ev, key) in [
                (Ev::Frozen, "skirk-a1frozen"),
                (Ev::Superconduct, "skirk-a1superconduct"),
                (Ev::StellarConduct, "skirk-a1ssc"),
                (Ev::SwirlCryo, "skirk-a1cryo-swirl"),
                (Ev::StellarSwirl, "skirk-a1cryo-swirl"),
                (Ev::CrystallizeCryo, "skirk-a1cryo-crystallize"),
            ] {
                sim.subscribe(ev, key, c, new_rift);
            }
        }
        if asc >= 4 {
            sim.subscribe(Ev::EnemyHit, "deaths-crossing-hook", c, |sim, a, &c| {
                let Args::Hit { atk, .. } = a else { return };
                let who = atk.info.actor;
                let own = sim.chars[who].element;
                if who != c && atk.info.element == own && matches!(own, Element::Cryo | Element::Hydro) {
                    sim.add_status(c, A4_KEYS[who], 20 * 60, true);
                }
            });
        }
        // nobody but hydro and cryo characters, both there: everyone's skill is a level higher
        let has = |e| sim.chars.iter().any(|x| x.element == e);
        if sim.chars.iter().all(|x| matches!(x.element, Element::Hydro | Element::Cryo)) && has(Element::Hydro) && has(Element::Cryo) {
            sim.chars.iter_mut().for_each(|x| {
                x.tags.insert("skirk-talent-passive".into(), 1);
            });
        }
        if cons >= 4 {
            let m = Mod::stat("skirk-c4", -1, Some(st::ATKP), c, |sim, &c| Some(one_stat(st::ATKP, C4_ATK[a4_stacks(sim, c)])));
            sim.add_stat_mod(c, m);
        }
        Ok(())
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        let flash = sim.status_active(c, FLASH_KEY);
        match a {
            Action::Burst if !sim.flags.ignore_burst_energy && !flash && state(sim, c).subtlety < 50.0 => (false, Failure::InsufficientEnergy),
            Action::Skill if flash => (false, Failure::SkillCd),
            _ => sim.default_action_ready(c, a, p),
        }
    }

    fn next_queue_item_is_valid(&self, sim: &Sim, c: usize, _k: usize, a: Action, _p: &Params) -> KResult<()> {
        match a {
            // her charged attack needs no attack before it
            Action::Charge => Ok(()),
            Action::Skill if sim.status_active(c, FLASH_KEY) => Err("skirk: cannot use skill in seven-phase flash".into()),
            _ => sim.default_next_queue_item_is_valid(c, a),
        }
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let flash = sim.status_active(c, FLASH_KEY);
        Ok(swing(sim, c, flash))
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        // an attack begun in the Flash is finished as if it still lasted
        let series = sim.current_state() == AnimState::NormalAttack && sim.chars[c].normal_counter > 0 && state(sim, c).flashed;
        let ch = &sim.chars[c];
        if !sim.status_active(c, FLASH_KEY) && !series {
            let lvl = ch.talent_attack() as usize;
            let ap = sim.combat.circle_on_target(sim.primary(), None, 2.8);
            for ((i, mult), h) in t::CHARGE.iter().enumerate().zip([27, 34]) {
                let mut ai = hit(c, format!("Charge {i}"), tag::EXTRA, Element::Physical, mult[lvl]);
                ai.icd_tag = icd::TAG_EXTRA_ATTACK;
                ai.strike_type = StrikeType::Slash;
                sim.queue_attack(ai, ap.clone(), h, h, vec![]);
            }
            let f = table(53, &[(Attack, 43), (Charge, 43), (Skill, 43), (Burst, 43), (Dash, 27), (Jump, 28), (Swap, 42)]);
            return Ok(abil_info(f, 27, AnimState::ChargeAttack));
        }
        let lvl = ch.talent_skill() as usize;
        let ap = sim.combat.circle_on_target(PLAYER, None, 3.3);
        for ((i, mult), h) in t::SKILL_CHARGE.iter().enumerate().zip([28, 37, 46]) {
            let mut ai = hit(c, format!("Charge (Skill) {i}"), tag::EXTRA, Element::Cryo, mult[lvl]);
            ai.icd_tag = icd::TAG_EXTRA_ATTACK;
            ai.strike_type = StrikeType::Slash;
            ai.ignore_infusion = true;
            let rifts = cb(c, |sim, a, &c| {
                if a.target.kind() == TargetKind::Enemy {
                    absorb(sim, c);
                }
            });
            sim.queue_attack(ai, ap.clone(), h, h, vec![rifts]);
        }
        let f = table(54, &[(Charge, 53), (Burst, 43), (Dash, 27), (Jump, 28), (Walk, 52), (Swap, 42)]);
        Ok(abil_info(f, 27, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        if sim.status_active(c, FLASH_KEY) {
            return Err("skill cannot be used while in seven-phase flash".into());
        }
        let hold = p.get("hold").copied().unwrap_or(0) as i32;
        if hold <= 0 {
            sim.queue_char_task(c, c, |sim, &c| enter(sim, c), 19);
            let f = table(43, &[(Attack, 21), (Charge, 21), (Burst, 31), (Dash, 29), (Jump, 30), (Swap, 29)]);
            return Ok(abil_info(f, 21, AnimState::Skill));
        }
        let extra = hold.min(184) - 1;
        let take = |sim: &mut Sim, &c: &usize| {
            gain(sim, c);
            absorb(sim, c);
        };
        sim.queue_char_task(c, c, take, 18);
        sim.add_status(c, HOLD_KEY, extra, true);
        sim.set_cd_with_delay(c, Skill, 480, extra + 18);
        let f = table(18, &[(Swap, 15)]);
        Ok(super::abil_info_offset(f, 15, extra, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        Ok(if sim.status_active(c, FLASH_KEY) { extinction(sim, c) } else { ruin(sim, c) })
    }

    fn dash(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if !sim.status_active(c, FLASH_KEY) {
            return Ok(sim.default_dash(c, p));
        }
        sim.apply_dash_cd();
        let pay = |sim: &mut Sim, (c, p): &(usize, Params)| {
            let cost = sim.abil_stam_cost(*c, Action::Dash, p);
            sim.use_stam(cost, Action::Dash);
        };
        sim.add_task((c, p.clone()), pay, DASH_LEN);
        let jump = sim.dash_to_jump_length(c);
        Ok(ActionInfo::new(jump, |_, a, &jump| if a == Action::Jump { jump } else { DASH_LEN }, DASH_LEN, jump, AnimState::Dash))
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        let s = state(sim, c);
        match fields[0].as_str() {
            "serpents_subtlety" => Ok(Value::Float(s.subtlety)),
            "void_rifts" => Ok(Value::Int(s.rifts.iter().filter(|x| x.0 + RIFT_LEN >= sim.f).count() as i64)),
            "a4_stacks" => Ok(Value::Int(a4_stacks(sim, c) as i64)),
            "c6_stacks" => Ok(Value::Int(s.c6.iter().filter(|&&x| x + C6_LEN >= sim.chars[c].time_passed).count() as i64)),
            _ => Err(format!("invalid character condition: .{}.{}", sim.chars[c].key, fields.join("."))),
        }
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 12 } else { 0 }
    }
}
