//! Jahoda (anemo, bow): her flask gathers the element that is on enemies, and under the Ascendant Gleam gives it back
//! with meowballs; the robots of her burst heal the character on the field and strike with such an element too.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, normal_cancel, one_stat, pt, set, table};
use crate::num::num;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackInfo, AttackPattern, Pos, cb};
use crate::sim::data::At;
use crate::sim::mods::{Kind, Mod, stat_fn};
use crate::sim::tables::{icd, jahoda as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Jahoda;

#[derive(Clone)]
struct State {
    /// What the flask has gathered, and how much of it.
    element: Element,
    gauge: i32,
    /// Where the flask looks for auras, and where the robots do.
    flask_area: Option<AttackPattern>,
    robot_area: Option<AttackPattern>,
    /// She is running with the flask since then.
    skill: i32,
    /// How long she ran.
    ran: i32,
    meowballs: i32,
    travel: i32,
    burst: i32,
}

crate::canon_struct!(State { element, gauge, flask_area, robot_area, ran, travel } time { skill, meowballs, burst });

const PURSUIT_KEY: &str = "jahoda-shadow-pursuit";
const MEOWBALL_KEY: &str = "jahoda-meowball";
const MEOWBALL_ENERGY_ICD_KEY: &str = "jahoda-meowball-flat-energy-icd";
const PARTICLE_ICD_KEY: &str = "jahoda-particle-icd";
const BURST_KEY: &str = "jahoda-burst-dot";

const NEVER: i32 = i32::MIN / 2;
const ATTACK_HITMARKS: [&[i32]; 3] = [&[14], &[15, 29], &[40]];
const WINDUP: i32 = 30;
const PURSUIT_MAX: i32 = 334;
const FULL_FLASK: i32 = 100;
const MEOWBALL_EVERY: i32 = 116;
const BURST_LIFE: i32 = 790;
/// The order in which elements are gathered.
const ORDER: [Element; 4] = [Element::Pyro, Element::Hydro, Element::Electro, Element::Cryo];

fn attack_frames() -> [Frames; 3] {
    let next = |f, attack, aim| set(set(f, Action::Attack, attack), Action::Aim, aim);
    [next(normal_cancel(14, 35), 30, 30), next(normal_cancel(29, 52), 48, 47), next(normal_cancel(40, 99), 88, 89)]
}

fn cancel_frames() -> Frames {
    use Action::*;
    table(48, &[(Attack, 43), (Aim, 42), (Burst, 42), (Dash, 41), (Walk, 44), (Swap, 41)])
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 70.0;
    ch.normal_hit_num = 3;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.moonsign = 1;
    ch.body = super::body("jahoda");
    ch.state = Box::new(State {
        element: Element::None,
        gauge: 0,
        flask_area: None,
        robot_area: None,
        skill: NEVER,
        ran: 0,
        meowballs: NEVER,
        travel: 0,
        burst: NEVER,
    });
    Ok(())
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

/// The first of these elements that is on any enemy in the area.
fn aura_in(sim: &Sim, area: &AttackPattern, order: impl IntoIterator<Item = Element>) -> Option<Element> {
    let near: Vec<_> = (0..sim.combat.enemies.len()).filter(|&e| sim.combat.enemies[e].base.will_land(area)).map(TargetRef::Enemy).collect();
    order.into_iter().find(|&x| near.iter().any(|&e| sim.aura_contains(e, x)))
}

// --- the flask ---

fn fill(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    let s = state(sim, c);
    if s.skill != src {
        return;
    }
    let own = s.element;
    let order = (own != Element::None).then_some(own).into_iter().chain(ORDER.into_iter().filter(move |&e| e != own));
    let found = s.flask_area.as_ref().and_then(|area| aura_in(sim, area, order));
    if let Some(e) = found {
        let s = st_of(sim, c);
        if own == Element::None {
            s.element = e;
        }
        // another element gives half as much
        s.gauge = (s.gauge + if s.element == e { 20 } else { 10 }).min(FULL_FLASK);
        if s.gauge == FULL_FLASK {
            sim.add_task((c, At(src)), drain, 4);
        }
    }
    sim.queue_char_task(c, (c, At(src)), fill, 30);
}

/// The end of the run: the flask bursts.
fn drain(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    if state(sim, c).skill != src {
        return;
    }
    let f = sim.f;
    let s = st_of(sim, c);
    s.ran = f - src;
    let full = s.gauge >= FULL_FLASK;
    if full {
        s.meowballs = f;
    }
    if sim.status_active(c, PURSUIT_KEY) {
        st_of(sim, c).skill = NEVER;
        sim.set_cd(c, Action::Skill, 15 * 60 + WINDUP);
        sim.delete_mod(c, PURSUIT_KEY);
    }
    let lvl = sim.chars[c].talent_skill() as usize;
    let (abil, mult, h) = if full { ("Filled Treasure Flask", t::FILLED_FLASK, 2) } else { ("Unfilled Treasure Flask", t::UNFILLED_FLASK, 4) };
    let mut ai = hit(c, abil, tag::ELEMENTAL_ART, Element::Anemo, mult[lvl]);
    ai.icd_tag = icd::TAG_ELEMENTAL_ART;
    let ap = sim.circle_on_player(Some(pt(0.0, 2.5)), 5.0);
    sim.queue_attack(ai, ap, 0, h, vec![cb(c, particles)]);
    if full && sim.moonsign_level() >= 2 {
        c6(sim, c);
        sim.add_task((c, At(f)), meowball, 129);
        sim.add_status(c, MEOWBALL_KEY, 129 + 9 * MEOWBALL_EVERY, false);
    }
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 30, false);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("jahoda", 4.0, Element::Anemo, d);
    }
}

fn meowball_hit(sim: &Sim, c: usize, abil: &str) -> AttackInfo {
    hit(c, abil, tag::ELEMENTAL_ART, state(sim, c).element, t::MEOWBALL[sim.chars[c].talent_skill() as usize])
}

fn meowball(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    let s = state(sim, c);
    if s.meowballs != src || s.gauge <= 0 || !sim.status_active(c, MEOWBALL_KEY) {
        return;
    }
    let travel = s.travel;
    let spend = |sim: &mut Sim, &(c, At(src)): &(usize, At)| {
        let s = st_of(sim, c);
        if s.meowballs == src {
            s.gauge = (s.gauge - 10).max(0);
        }
    };
    sim.add_task((c, At(src)), spend, 0);
    let ai = meowball_hit(sim, c, "Meowball");
    let ap = sim.combat.circle_on_target(sim.primary(), None, 4.0);
    let c1 = if sim.chars[c].cons >= 1 { cb(c, bounce) } else { None };
    sim.queue_attack(ai, ap, 0, travel, vec![cb(c, meowball_energy), c1]);
    sim.add_task((c, At(src)), meowball, MEOWBALL_EVERY);
}

fn meowball_energy(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, MEOWBALL_ENERGY_ICD_KEY) {
        sim.add_energy(c, "jahoda-meowball-flat-energy", 2.0);
        sim.add_status(c, MEOWBALL_ENERGY_ICD_KEY, 210, true);
    }
}

/// C1: a meowball may jump once more, to another enemy if there is one.
fn bounce(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() != TargetKind::Enemy || sim.roll("jahoda-c1", 0.5) {
        return;
    }
    let near = sim.combat.circle_on_target(Pos::Target(a.target), None, 8.0);
    let others: Vec<_> = sim.combat.enemies_within(&near).into_iter().map(TargetRef::Enemy).filter(|&e| e != a.target).collect();
    let to = match others.len() {
        0 => a.target,
        1 => others[0],
        n => others[sim.roll_intn(n)],
    };
    let mut ai = meowball_hit(sim, c, "Meowball (C1)");
    ai.icd_tag = icd::TAG_JAHODA_CONS;
    ai.icd_group = icd::GROUP_JAHODA_CONS;
    let ap = sim.combat.circle_on_target(Pos::Target(to), None, 4.0);
    let after = state(sim, c).travel + 32;
    sim.queue_attack(ai, ap, 0, after, vec![]);
}

/// C6: critical hits for the characters with a moonsign.
fn c6(sim: &mut Sim, c: usize) {
    if sim.chars[c].cons < 6 {
        return;
    }
    let mut m = zero_stats();
    m[st::CR] = num(0.05);
    m[st::CD] = num(0.4);
    for i in 0..sim.chars.len() {
        if sim.chars[i].moonsign >= 1 {
            let amount = stat_fn(m, |_, m| Some(*m));
            sim.add_mod(i, Mod::new("jahoda-c6", 1200, Kind::Stat { stat: None, extra: true, amount }).hitlag());
        }
    }
}

// --- the robots ---

/// What the elements of the party change in the burst.
#[derive(Clone, Copy, Default)]
struct Robots {
    hard: bool,
    kind: bool,
    third: bool,
    quick: bool,
}

/// A1: by the element most characters have. C2: by the next one too.
fn robots(sim: &Sim, c: usize) -> Robots {
    let mut r = Robots::default();
    let ch = &sim.chars[c];
    if ch.ascension < 1 {
        return r;
    }
    let mut left = ORDER.map(|e| (e, sim.chars.iter().filter(|x| x.element == e).count())).to_vec();
    for _ in 0..if ch.cons >= 2 && sim.moonsign_level() >= 2 { 2 } else { 1 } {
        let most = left.iter().map(|x| x.1).max().unwrap_or(0);
        let Some(i) = left.iter().position(|x| x.1 == most && most > 0) else { break };
        match left.remove(i).0 {
            Element::Pyro => r.hard = true,
            Element::Hydro => r.kind = true,
            Element::Electro => r.third = true,
            _ => r.quick = true,
        }
    }
    r
}

fn robot_interval(sim: &Sim, c: usize) -> f64 {
    if robots(sim, c).quick { 126.0 } else { 140.0 }
}

fn heal(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    if state(sim, c).burst != src {
        return;
    }
    let lvl = sim.chars[c].talent_burst() as usize;
    let share = if robots(sim, c).kind { 1.2 } else { 1.0 };
    let active = sim.player.active;
    if sim.hp_above(active, 0.7) {
        if sim.chars[c].ascension >= 4 {
            sim.add_mod(active, Mod::stat_const("jahoda-a4", 360, Some(st::EM), one_stat(st::EM, 100.0)).hitlag());
        }
        // the one who has the smallest share of health
        let mut low = 0;
        for i in 1..sim.chars.len() {
            if sim.hp_ratio(i) < sim.hp_ratio(low) {
                low = i;
            }
        }
        let amount = (sim.char_total_atk(c) * t::BURST_ADDITIONAL_HEAL_P_P[lvl] + t::BURST_ADDITIONAL_HEAL_FLAT[lvl]) * share;
        sim.heal(c, low, amount);
    }
    let amount = (sim.char_total_atk(c) * t::BURST_HEAL_P_P[lvl] + t::BURST_HEAL_FLAT[lvl]) * share;
    sim.heal(c, active, amount);
}

/// A robot looks for an aura, and strikes with it to the end of the burst.
fn robot_looks(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    let s = state(sim, c);
    if s.burst != src || !sim.status_active(c, BURST_KEY) {
        return;
    }
    let Some(e) = s.robot_area.as_ref().and_then(|area| aura_in(sim, area, ORDER)) else {
        let again = (robot_interval(sim, c) / 3.0) as i32;
        sim.add_task((c, At(src)), robot_looks, again);
        return;
    };
    let mut ai = hit(c, "Purrsonal Coordinated Assistance Robot DMG", tag::ELEMENTAL_BURST, e, 0.0);
    ai.icd_tag = match e {
        Element::Pyro => icd::TAG_ELEMENTAL_BURST_PYRO,
        Element::Hydro => icd::TAG_ELEMENTAL_BURST_HYDRO,
        Element::Electro => icd::TAG_ELEMENTAL_BURST_ELECTRO,
        _ => icd::TAG_ELEMENTAL_BURST_CRYO,
    };
    ai.icd_group = icd::GROUP_JAHODA_BURST;
    let share = if robots(sim, c).hard { 1.3 } else { 1.0 };
    ai.flat_dmg = sim.char_total_atk(c) * t::BURST_SKILL[sim.chars[c].talent_burst() as usize] * share;
    if sim.chars[c].cons >= 4 {
        sim.add_energy(c, "jahoda-c4-flat-energy", 4.0);
    }
    sim.add_task((c, At(src), ai), robot_strikes, 41);
}

fn robot_strikes(sim: &mut Sim, (c, At(src), ai): &(usize, At, AttackInfo)) {
    if state(sim, *c).burst != *src || !sim.status_active(*c, BURST_KEY) {
        return;
    }
    let me = sim.combat.player.pos();
    let mut near: Vec<_> = (0..sim.combat.enemies.len()).filter(|&e| sim.combat.enemies[e].base.alive).collect();
    near.sort_by(|&a, &b| {
        let d = |e: usize| sim.combat.enemies[e].base.pos().sub(me).mag2();
        d(a).total_cmp(&d(b))
    });
    for e in near.into_iter().take(3) {
        let ap = sim.combat.circle_on_target(Pos::Target(TargetRef::Enemy(e)), None, 1.2);
        sim.queue_attack(ai.clone(), ap, 0, 0, vec![]);
    }
    let every = robot_interval(sim, *c) as i32;
    sim.add_task((*c, At(*src), ai.clone()), robot_strikes, every);
}

impl Kit for Jahoda {
    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let travel = p.get("travel").copied().unwrap_or(10) as i32;
        let ap = sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -0.5)), 0.1, 1.0);
        for (i, &h) in ATTACK_HITMARKS[n].iter().enumerate() {
            let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Physical, t::ATTACK[n][i][sim.chars[c].talent_attack() as usize]);
            ai.strike_type = StrikeType::Pierce;
            ai.hitlag_factor = 0.01;
            sim.queue_attack(ai, ap.clone(), h, h + travel, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n][ATTACK_HITMARKS[n].len() - 1]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn aimed(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_attack() as usize;
        let (mut ai, h) = match p.get("hold").copied().unwrap_or(1) {
            0 => (hit(c, "Aimed Shot", tag::EXTRA, Element::Physical, t::AIM[lvl]), 15),
            1 => (hit(c, "Fully-Charged Aimed Shot", tag::EXTRA, Element::Anemo, t::FULLAIM[lvl]), 85),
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
        Ok(abil_info(table(h, &[]), h, AnimState::Aim))
    }

    /// She runs with the flask until it is full, the time is up or the skill is pressed again.
    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        let src = sim.f;
        if sim.status_active(c, PURSUIT_KEY) {
            let run = state(sim, c).skill;
            sim.add_task((c, At(run)), drain, 0);
            return Ok(abil_info(cancel_frames(), 41, AnimState::Skill));
        }
        let area = sim.circle_on_player(None, 5.0);
        let s = st_of(sim, c);
        s.travel = p.get("travel").copied().unwrap_or(13) as i32;
        (s.skill, s.meowballs, s.element, s.gauge, s.flask_area) = (src, NEVER, Element::None, 0, Some(area));
        s.ran = PURSUIT_MAX;
        sim.delete_mod(c, MEOWBALL_KEY);
        let run = |sim: &mut Sim, &(c, At(src)): &(usize, At)| {
            sim.add_status(c, PURSUIT_KEY, PURSUIT_MAX, false);
            sim.queue_char_task(c, (c, At(src)), fill, 7);
            sim.add_task((c, At(src)), drain, PURSUIT_MAX);
        };
        sim.add_task((c, At(src)), run, WINDUP);
        let frames = |sim: &Sim, a: Action, &(c, At(src)): &(usize, At)| {
            let s = state(sim, c);
            match s.skill == src {
                true if a == Skill => 12 + WINDUP,
                true => sim.f - src + cancel_frames()[a as usize],
                false => s.ran + cancel_frames()[a as usize],
            }
        };
        Ok(ActionInfo::new((c, At(src)), frames, WINDUP + PURSUIT_MAX + 48, 41, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if sim.status_active(c, PURSUIT_KEY) {
            return Err("burst called in skill state".into());
        }
        let src = sim.f;
        let area = sim.circle_on_player(None, 5.0);
        let s = st_of(sim, c);
        (s.burst, s.robot_area) = (src, Some(area));
        sim.add_status(c, BURST_KEY, BURST_LIFE, false);
        let ai = hit(c, "Hidden Aces: Seven Tools of the Hunter", tag::ELEMENTAL_BURST, Element::Anemo, t::BURST[sim.chars[c].talent_burst() as usize]);
        let ap = sim.circle_on_player(Some(pt(0.0, 1.0)), 5.0);
        sim.queue_attack(ai, ap, 0, 43, vec![]);
        let heals = |sim: &mut Sim, &(c, At(src)): &(usize, At)| {
            for i in (0..BURST_LIFE - 12).step_by(87) {
                sim.add_task((c, At(src)), heal, i);
            }
        };
        sim.queue_char_task(c, (c, At(src)), heals, 12);
        if sim.moonsign_level() >= 2 {
            for k in 0..if robots(sim, c).third { 3 } else { 2 } {
                sim.add_task((c, At(src)), robot_looks, 6 + 41 * k);
            }
        }
        sim.set_cd_with_delay(c, Action::Burst, 1080, 1);
        sim.consume_energy(c, 13);
        use Action::*;
        Ok(abil_info(table(55, &[(Attack, 48), (Skill, 53), (Dash, 54), (Jump, 54), (Swap, 36)]), 36, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" => 13,
            "yelan-n0" => 11,
            _ => 0,
        }
    }
}
