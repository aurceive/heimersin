//! Chasca (anemo, bow): she shoots from the air with six shells at once, and allies of the four reacting elements turn
//! some of them into their own.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info_windup, atk_spd_adjust, hit, normal_cancel, one_stat, pt, set, table};
use crate::num::{Real, num};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackCb, AttackInfo, CbFn, cb};
use crate::sim::data::At;
use crate::sim::event::Ev;
use crate::sim::mods::Mod;
use crate::sim::tables::{chasca as t, icd};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, StrikeType, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Chasca;

#[derive(Clone)]
struct State {
    /// The shells of the shot she is loading, and of the next one.
    loading: [Element; 6],
    next: [Element; 6],
    loaded: usize,
    /// The blessing still owes particles.
    particles: bool,
    /// C6: this shot is loaded at once and hits harder.
    instant: bool,
    /// Her own time when the blessing ended, from which she falls.
    fell: i32,
    blessing: i32,
    aim: i32,
    /// The shots after which C2 and C4 have already answered.
    c2: i32,
    c4: i32,
}

crate::canon_struct!(State { loading, next, loaded, particles, instant, fell } time { blessing, aim, c2, c4 });

const PLUNGE_KEY: &str = "chasca-plunge-available";
const C6_KEY: &str = "chasca-c6";
const C6_ICD_KEY: &str = "chasca-c6-icd";

const NEVER: i32 = i32::MIN / 2;
const MAX_POINTS: f64 = 80.0;
const ATTACK_HITMARKS: [&[i32]; 4] = [&[10], &[8], &[14, 20], &[39]];
const TAP_HITMARK: i32 = 11;
/// Frames before each shell of a shot flies out.
const SHELL_HITMARKS: [i32; 6] = [4, 7, 10, 13, 16, 19];
/// Frames of loading for one to six shells.
const LOAD: [i32; 6] = [21, 38, 56, 70, 91, 108];
const LOAD_C6: [i32; 6] = [14, 28, 42, 55, 69, 83];
const LOAD_C6_INSTANT: [i32; 6] = [1, 2, 2, 3, 3, 4];
/// Without the blessing shells still load for this long, and then she shoots and falls.
const LAST_LOAD: i32 = 10;
const AIM_FALL: i32 = 29;
const SHELLS_OF_BURST: [i32; 6] = [103, 139, 147, 153, 157, 160];
const ONLY_FALLING: &str = "only plunge after skill ends";

fn attack_frames() -> [Frames; 4] {
    let to_attack = |f, n| set(f, Action::Attack, n);
    [to_attack(normal_cancel(10, 27), 17), to_attack(normal_cancel(8, 29), 19), to_attack(normal_cancel(20, 53), 36), set(normal_cancel(39, 73), Action::Walk, 62)]
}

/// From the end of the blessing.
fn fall_frames() -> Frames {
    use Action::*;
    table(40, &[(Attack, 38), (Aim, 38), (LowPlunge, 2), (Burst, 39), (Walk, 38), (Swap, 37)])
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 4;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("chasca");
    let anemo = [Element::Anemo; 6];
    ch.state = Box::new(State {
        loading: anemo,
        next: anemo,
        loaded: 0,
        particles: false,
        instant: false,
        fell: 0,
        blessing: NEVER,
        aim: NEVER,
        c2: NEVER,
        c4: NEVER,
    });
    Ok(())
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

// --- the elements of shells ---

/// The elements of allies that turn shells: with repeats, and each once.
fn party_elements(sim: &Sim) -> (Vec<Element>, Vec<Element>) {
    let all: Vec<_> = sim.chars.iter().map(|x| x.element).filter(|e| matches!(e, Element::Pyro | Element::Hydro | Element::Cryo | Element::Electro)).collect();
    let mut once = Vec::new();
    for &e in &all {
        if !once.contains(&e) {
            once.push(e);
        }
    }
    (all, once)
}

fn any_of(sim: &mut Sim, l: &[Element]) -> Element {
    if l.len() == 1 { l[0] } else { l[sim.roll_intn(l.len())] }
}

/// Moves on to the next six shells and draws the ones after them.
fn draw_shells(sim: &mut Sim, c: usize) {
    let (all, once) = party_elements(sim);
    let mut next = [Element::Anemo; 6];
    if sim.chars[c].ascension >= 1 && !once.is_empty() {
        let c1 = sim.chars[c].cons >= 1;
        let chance = [0.333, 0.667, 1.0][once.len() - 1] + if c1 { 0.333 } else { 0.0 };
        if chance >= 1.0 || sim.roll("chasca-a1", chance) {
            next[2] = any_of(sim, &once);
            if c1 {
                next[1] = any_of(sim, &once);
            }
        }
    }
    let mut pool = all.clone();
    for (i, need) in [(3, 3), (4, 2), (5, 1)] {
        if all.len() >= need {
            let k = if pool.len() == 1 { 0 } else { sim.roll_intn(pool.len()) };
            next[i] = pool.swap_remove(k);
        }
    }
    let s = st_of(sim, c);
    s.loading = std::mem::replace(&mut s.next, next);
}

// --- the blessing ---

fn enter(sim: &mut Sim, c: usize) {
    let src = sim.f;
    sim.enter_blessing(c, MAX_POINTS, -1);
    let s = st_of(sim, c);
    (s.blessing, s.particles, s.instant) = (src, true, false);
    let ch = &mut sim.chars[c];
    ch.normal_hit_num = 1;
    ch.normal_counter = 0;
    sim.add_task((c, At(src)), points_with_time, 6);
}

fn points_with_time(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    if state(sim, c).blessing == src {
        spend(sim, c, 0.8);
        sim.add_task((c, At(src)), points_with_time, 6);
    }
}

fn spend(sim: &mut Sim, c: usize, points: f64) {
    sim.change_nightsoul(c, -points, MAX_POINTS);
    if sim.nightsoul(c) < 0.001 {
        exit(sim, c);
    }
}

fn exit(sim: &mut Sim, c: usize) {
    if !sim.blessed(c) {
        return;
    }
    match sim.current_state() {
        AnimState::Aim => sim.queue_char_task(c, c, |sim, &c| shoot(sim, c), LAST_LOAD),
        AnimState::Idle => sim.player.swap_cd = 37,
        _ => {}
    }
    sim.exit_blessing(c);
    sim.clear_nightsoul(c);
    let now = sim.chars[c].time_passed;
    let s = st_of(sim, c);
    (s.blessing, s.fell) = (NEVER, now);
    sim.set_cd(c, Action::Skill, 390);
    let ch = &mut sim.chars[c];
    ch.normal_hit_num = 4;
    ch.normal_counter = 0;
    sim.add_status(c, PLUNGE_KEY, 26, true);
}

/// An action in the air: when the blessing ends in the middle of it, what follows waits for the fall instead.
#[derive(Clone)]
struct InAir {
    c: usize,
    frames: Frames,
    /// Attack speed makes it shorter.
    quick: bool,
    /// Her own time at the beginning, and the frames before the next action can be asked for.
    start: i32,
    queue: i32,
    /// Frames before the fall itself.
    more: i32,
}

crate::canon_struct!(InAir { c, frames, quick, start, queue, more });

fn in_air(sim: &Sim, c: usize, frames: Frames, len: i32, queue: i32, state: AnimState) -> ActionInfo {
    let quick = state == AnimState::NormalAttack;
    let more = if state == AnimState::Aim { AIM_FALL } else { 0 };
    let d = InAir { c, frames, quick, start: sim.chars[c].time_passed, queue, more };
    let f = |sim: &Sim, a: Action, d: &InAir| {
        let own = d.frames[a as usize];
        if !sim.blessed(d.c) {
            return (self::state(sim, d.c).fell - d.start).max(d.queue) + fall_frames()[a as usize] + d.more;
        }
        if d.quick { atk_spd_adjust(own, sim.char_stat(d.c, st::ATKSPD).pin()) } else { own }
    };
    ActionInfo::new(d, f, len, queue, state)
}

// --- hits ---

fn shell(c: usize, abil: String, attack_tag: u8, ele: Element, mult: f64) -> AttackInfo {
    let mut ai = hit(c, abil, attack_tag, ele, mult);
    ai.additional_tags = vec![tag::NIGHTSOUL];
    ai
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && std::mem::take(&mut st_of(sim, c).particles) {
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("chasca", 5.0, Element::Anemo, d);
    }
}

/// C2 and C4: the first turned shell of a shot or of the burst gives a blow around the enemy.
fn answer(sim: &mut Sim, c: usize, abil: &str, ele: Element) {
    let ai = shell(c, abil.into(), tag::EXTRA, ele, 4.0);
    let ap = sim.combat.circle_on_target(sim.primary(), None, 5.0);
    sim.queue_attack(ai, ap, 0, 1, vec![]);
}

fn c2_cb(sim: &Sim, c: usize, src: i32) -> Option<CbFn> {
    (sim.chars[c].cons >= 2).then(|| {
        cb((c, At(src)), |sim, a, &(c, At(src))| {
            if std::mem::replace(&mut st_of(sim, c).c2, src) != src {
                answer(sim, c, "Shining Shadowhunt Shell (C2)", a.atk.info.element);
            }
        })
    })?
}

fn c4_cb(sim: &Sim, c: usize, src: i32) -> Option<CbFn> {
    (sim.chars[c].cons >= 4).then(|| {
        cb((c, At(src)), |sim, a, &(c, At(src))| {
            sim.add_energy(c, "chasca-c4", 1.5);
            if std::mem::replace(&mut st_of(sim, c).c4, src) != src {
                answer(sim, c, "Radiant Shadowhunt Shell (C4)", a.atk.info.element);
            }
        })
    })?
}

/// Lets out what has been loaded, the last shell first, over the enemies in turn.
fn shoot(sim: &mut Sim, c: usize) {
    let s = st_of(sim, c);
    if s.aim == NEVER {
        return;
    }
    s.aim = NEVER;
    let loaded = std::mem::take(&mut s.loaded);
    let shells = s.loading;
    let strong = std::mem::take(&mut s.instant);
    let enemies = sim.combat.enemies_within(&sim.circle_on_player(None, 10.0));
    if enemies.is_empty() {
        return;
    }
    let src = sim.f;
    for i in 0..loaded {
        let d = (c, shells[loaded - 1 - i], sim.combat.enemies[enemies[i % enemies.len()]].base.key, At(src), strong);
        sim.queue_char_task(c, d, shell_flies, SHELL_HITMARKS[i]);
    }
}

fn shell_flies(sim: &mut Sim, &(c, ele, target, At(src), strong): &(usize, Element, i32, At, bool)) {
    let lvl = sim.chars[c].talent_skill() as usize;
    let anemo = ele == Element::Anemo;
    let mut ai = if anemo {
        shell(c, "Shadowhunt Shell".into(), tag::EXTRA, ele, t::SKILL_SHADOWHUNT[lvl])
    } else {
        shell(c, format!("Shining Shadowhunt Shell ({})", ele.name()), tag::EXTRA, ele, t::SKILL_SHINING[lvl])
    };
    (ai.icd_tag, ai.icd_group) =
        if anemo { (icd::TAG_CHASCA_SHADOWHUNT, icd::GROUP_CHASCA_SHADOWHUNT) } else { (icd::TAG_CHASCA_SHINING, icd::GROUP_CHASCA_SHINING) };
    ai.hitlag_factor = 0.01;
    let mut snap = sim.snapshot(c, &mut ai);
    if strong {
        snap.stats[st::CD] += num(1.2);
    }
    let c2 = if anemo { None } else { c2_cb(sim, c, src) };
    let ap = sim.combat.single_target(target);
    sim.queue_attack_with_snap(ai, snap, ap, 0, vec![cb(c, particles), c2]);
}

fn aim_in_air(sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
    let count = p.get("bullets").copied().unwrap_or(6);
    if !(1..=6).contains(&count) {
        return Err("bullets must be from 1 to 6".into());
    }
    let c6 = sim.chars[c].cons >= 6;
    let instant = c6 && sim.status_active(c, C6_KEY);
    if instant && count < 6 {
        return Err("bullets must be 6 when c6 instant charge is active".into());
    }
    draw_shells(sim, c);
    let src = sim.f;
    let s = st_of(sim, c);
    (s.aim, s.loaded) = (src, 0);
    if instant {
        s.instant = true;
        sim.delete_mod(c, C6_KEY);
    }
    let times = match (c6, state(sim, c).instant) {
        (false, _) => LOAD,
        (true, false) => LOAD_C6,
        (true, true) => LOAD_C6_INSTANT,
    };
    // after these actions the way to the bow is already in their own frames
    let windup = match sim.current_state() {
        AnimState::NormalAttack | AnimState::Aim | AnimState::Skill | AnimState::Burst => 0,
        _ => 11,
    };
    let load = |sim: &mut Sim, &(c, At(src)): &(usize, At)| {
        let s = st_of(sim, c);
        if s.aim != src {
            return;
        }
        s.loaded += 1;
        let turned = s.loading[s.loaded - 1] != Element::Anemo;
        if turned && sim.chars[c].cons >= 6 && !sim.status_active(c, C6_ICD_KEY) {
            sim.add_status(c, C6_ICD_KEY, 180, true);
            sim.add_status(c, C6_KEY, 180, true);
        }
    };
    for time in &times[..count as usize] {
        sim.queue_char_task(c, (c, At(src)), load, time + windup);
    }
    let full = times[count as usize - 1] + windup;
    let all_in = |sim: &mut Sim, &(c, At(src)): &(usize, At)| {
        if state(sim, c).aim == src {
            shoot(sim, c);
        }
    };
    sim.queue_char_task(c, (c, At(src)), all_in, full);
    use Action::*;
    let f = table(19, &[(Aim, 18), (Burst, 14), (Dash, 0)]).map(|x| x + full);
    Ok(in_air(sim, c, f, full + 19 + 40, 1, AnimState::Aim))
}

impl Kit for Chasca {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        draw_shells(sim, c);
        if sim.chars[c].ascension >= 1 {
            let kinds = party_elements(sim).1.len() + usize::from(sim.chars[c].cons >= 2);
            let bonus = [0.0, 0.15, 0.35, 0.65, 0.65][kinds];
            let m = Mod::attack("chasca-a1", -1, bonus, |_, a, _, &bonus| (a.info.icd_tag == icd::TAG_CHASCA_SHINING).then(|| one_stat(st::DMGP, bonus)));
            sim.add_mod(c, m);
        }
        if sim.chars[c].ascension >= 4 {
            sim.subscribe(Ev::NightsoulBurst, "chasca-a4", c, |sim, _, &c| {
                let lvl = sim.chars[c].talent_skill() as usize;
                let once = party_elements(sim).1;
                let ai = if once.is_empty() {
                    shell(c, "Burning Shadowhunt Shell".into(), tag::EXTRA, Element::Anemo, 1.5 * t::SKILL_SHADOWHUNT[lvl])
                } else {
                    let e = any_of(sim, &once);
                    shell(c, format!("Burning Shadowhunt Shell ({})", e.name()), tag::EXTRA, e, 1.5 * t::SKILL_SHINING[lvl])
                };
                let ap = sim.combat.single_target(sim.combat.key_of(sim.combat.primary_target()));
                sim.queue_attack(AttackInfo { is_deployable: true, ..ai }, ap, 0, 60, vec![]);
            });
        }
        Ok(())
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if a == Action::Swap && sim.nightsoul(c) > 0.0 {
            return (false, Failure::SwapCd);
        }
        sim.default_action_ready(c, a, p)
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let before = sim.current_state();
        if sim.blessed(c) {
            let windup = if before == AnimState::NormalAttack { 0 } else { 7 };
            let mut ai = shell(c, "Multitarget Fire Tap".into(), tag::NORMAL, Element::Anemo, t::SKILL_N_A[sim.chars[c].talent_skill() as usize]);
            ai.icd_tag = icd::TAG_CHASCA_TAP;
            let ap = sim.combat.circle_hit_fan(PLAYER, sim.primary(), Some(pt(0.0, -3.0)), 8.0, 120.0);
            let tap = |sim: &mut Sim, (c, ai, ap): &(usize, AttackInfo, _)| {
                if sim.blessed(*c) {
                    sim.queue_attack(ai.clone(), Clone::clone(ap), 0, 0, vec![]);
                }
            };
            sim.queue_char_task(c, (c, ai, ap), tap, windup + TAP_HITMARK);
            sim.chars[c].advance_normal_index();
            use Action::*;
            let f = table(39, &[(Attack, 34), (Skill, 31), (Burst, TAP_HITMARK), (Dash, TAP_HITMARK)]);
            return Ok(in_air(sim, c, f, 39, 1, AnimState::NormalAttack));
        }
        let windup = if matches!(before, AnimState::NormalAttack | AnimState::Aim) { 0 } else { 5 };
        let travel = p.get("travel").copied().unwrap_or(10) as i32;
        let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Physical, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
        ai.strike_type = StrikeType::Pierce;
        let ap = sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -0.5)), 0.1, 1.0);
        for h in ATTACK_HITMARKS[n] {
            sim.queue_attack(ai.clone(), ap.clone(), windup + h, windup + h + travel, vec![]);
        }
        let r = attack_info_windup(sim, c, &attack_frames(), ATTACK_HITMARKS[n][ATTACK_HITMARKS[n].len() - 1], windup);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn aimed(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if sim.blessed(c) {
            return aim_in_air(sim, c, p);
        }
        let lvl = sim.chars[c].talent_attack() as usize;
        let (mut ai, h, len) = match p.get("hold").copied().unwrap_or(1) {
            0 => (hit(c, "Aimed Shot", tag::EXTRA, Element::Physical, t::AIM[lvl]), 14, 26),
            1 => (hit(c, "Fully-Charged Aimed Shot", tag::EXTRA, Element::Anemo, t::FULL_AIM[lvl]), 86, 96),
            h => return Err(format!("invalid hold param supplied, got {h}")),
        };
        ai.strike_type = StrikeType::Pierce;
        ai.hit_weak_point = p.get("weakspot") == Some(&1);
        ai.hitlag_halt_frames = 7.2;
        ai.hitlag_factor = 0.01;
        ai.hitlag_on_headshot_only = true;
        ai.is_deployable = true;
        let ap = sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -0.5)), 0.1, 1.0);
        sim.queue_attack(ai, ap, h, h + p.get("travel").copied().unwrap_or(10) as i32, vec![]);
        Ok(abil_info(table(len, &[(Action::Dash, h), (Action::Jump, h)]), h, AnimState::Aim))
    }

    fn dash(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if !sim.blessed(c) {
            return Ok(sim.default_dash(c, p));
        }
        spend(sim, c, 13.3);
        let d = sim.default_dash(c, p);
        let (len, jump) = (d.animation_length, d.can_queue_after);
        Ok(in_air(sim, c, table(len, &[(Action::Jump, jump)]), len, 1, AnimState::Dash))
    }

    fn jump(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if sim.blessed(c) {
            return Err("chasca jump in nightsoul blessing not implemented".into());
        }
        sim.default_jump(c, p)
    }

    /// Only from the air, right after the blessing.
    fn low_plunge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if !sim.status_active(c, PLUNGE_KEY) {
            return Err(ONLY_FALLING.into());
        }
        sim.delete_mod(c, PLUNGE_KEY);
        let lvl = sim.chars[c].talent_attack() as usize;
        if p.get("collision").copied().unwrap_or(0) > 0 {
            let mut ai = hit(c, "Plunge Collision", tag::PLUNGE, Element::Physical, t::PLUNGE[lvl]);
            ai.durability = 0.0;
            let ap = sim.circle_on_player(None, 1.5);
            sim.queue_attack(ai, ap, 44, 44, vec![]);
        }
        let ap = sim.circle_on_player(None, 3.0);
        sim.queue_attack(hit(c, "Low Plunge Attack", tag::PLUNGE, Element::Physical, t::LOW_PLUNGE[lvl]), ap, 50, 50, vec![]);
        use Action::*;
        Ok(abil_info(table(80, &[(Attack, 69), (Charge, 65), (Skill, 66), (Burst, 66), (Dash, 52), (Swap, 67)]), 50, AnimState::PlungeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if sim.blessed(c) {
            exit(sim, c);
            return Ok(abil_info(fall_frames(), 2, AnimState::Skill));
        }
        let ai = shell(c, "Spirit Reins, Shadow Hunt".into(), tag::ELEMENTAL_ART, Element::Anemo, t::SKILL_RESONANCE[sim.chars[c].talent_skill() as usize]);
        let ap = sim.circle_on_player(None, 5.5);
        sim.queue_attack(ai, ap, 3, 3, vec![]);
        enter(sim, c);
        use Action::*;
        let len = 586 + 37;
        Ok(in_air(sim, c, table(len, &[(Attack, 6), (Aim, 17), (Burst, 6), (Skill, 27), (Dash, 6)]), len, 6, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_burst() as usize;
        let ap = sim.combat.circle_on_target(sim.primary(), None, 6.0);
        let first = shell(c, "Galesplitting Soulseeker Shell".into(), tag::ELEMENTAL_BURST, Element::Anemo, t::BURST_GALESPLITTING[lvl]);
        sim.queue_attack(first, ap.clone(), 96, 96, vec![]);

        // two shells for every ally with a suitable element, in any order
        let all = party_elements(sim).0;
        let mut turned = [&all[..], &all[..]].concat();
        if all.iter().any(|&e| e != all[0]) {
            for i in (1..turned.len()).rev() {
                let j = sim.roll_intn(i + 1);
                turned.swap(i, j);
            }
        }
        let (enemies, src) = (sim.combat.enemies_within(&ap), sim.f);
        for (i, h) in SHELLS_OF_BURST.into_iter().enumerate() {
            let mut ai = match turned.get(i) {
                Some(&e) => shell(c, format!("Radiant Soulseeker Shell ({})", e.name()), tag::ELEMENTAL_BURST, e, t::BURST_RADIANT[lvl]),
                None => shell(c, "Soulseeker Shell".into(), tag::ELEMENTAL_BURST, Element::Anemo, t::BURST_SOULSEEKER[lvl]),
            };
            ai.icd_tag = icd::TAG_CHASCA_BURST;
            ai.icd_group = icd::GROUP_CHASCA_BURST;
            let c4 = if i < turned.len() { c4_cb(sim, c, src) } else { None };
            let ap = sim.combat.single_target(sim.combat.enemies[enemies[i % enemies.len()]].base.key);
            sim.queue_attack(ai, ap, h, h, vec![c4]);
        }
        sim.set_cd(c, Action::Burst, 900);
        sim.consume_energy(c, 3);
        use Action::*;
        if !sim.blessed(c) {
            return Ok(abil_info(table(114, &[(Attack, 99), (Aim, 100), (Skill, 102), (Dash, 101), (Jump, 100), (Swap, 98)]), 98, AnimState::Burst));
        }
        let falls = |sim: &mut Sim, &c: &usize| {
            if !sim.blessed(c) {
                sim.add_status(c, PLUNGE_KEY, 26, true);
            }
        };
        sim.queue_char_task(c, c, falls, 102);
        Ok(in_air(sim, c, table(111, &[(Attack, 106), (Skill, 104), (Dash, 103)]), 111, 102, AnimState::Burst))
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        match fields[0].as_str() {
            "nightsoul" => sim.nightsoul_condition(c, fields),
            f => Err(format!("invalid character condition: .chasca.{f}")),
        }
    }

    fn animation_start_delay(&self, sim: &Sim, c: usize, k: &str) -> i32 {
        match (k, sim.blessed(c)) {
            ("xingqiu-n0", true) => 5,
            ("xingqiu-n0", false) => 12,
            ("yelan-n0", false) => 5,
            _ => 0,
        }
    }
}
