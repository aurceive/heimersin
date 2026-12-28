//! Emilie (dendro, spear): her Lumidouce Case hits by itself and gathers scents from burning enemies; two scents make it
//! stronger and then hit once more.

use std::collections::BTreeMap;

use super::{abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackInfo, AttackPattern, CbFn, Pos, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::geom::{self, Point};
use crate::sim::mods::Mod;
use crate::sim::tables::{emilie as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Emilie;

#[derive(Clone, Default)]
struct State {
    /// The case: when it was put, where, its level and scents.
    case: i32,
    at: Point,
    level: usize,
    scents: i32,
    /// Its level before the burst.
    before: usize,
    /// Frames its shot flies.
    travel: i32,
    /// C6: scents given, and the last attack that has given one, by the frame it began.
    c6: i32,
    c6_from: i32,
}

crate::canon_struct!(State { at, level, scents, before, travel, c6 } time { case, c6_from });

const CASE_KEY: &str = "lumidouce-case";
const SCENT_CD_KEY: &str = "lumidouce-scent-cd";
/// Without it the case falls back to the first level.
const SCENT_KEY: &str = "lumidouce-scent-reset";
const ARKHE_KEY: &str = "lumidouce-arkhe-cd";
const PARTICLE_ICD_KEY: &str = "skill-particle-icd";
const MARK_KEY: &str = "emilie-burst-mark";
const C1_ICD_KEY: &str = "emilie-c1-attack-icd";
const C6_KEY: &str = "emilie-c6";
const C6_ICD_KEY: &str = "emilie-c6-icd";
const A1_ABIL: &str = "Cleardew Cologne (A1)";

const TICK: i32 = 90;
const SCENT_TICK: i32 = 30;
const SCENT_LASTS: i32 = 480;
const BURST_TICK: i32 = 18;
const BURST_RADIUS: f64 = 12.0;
const DROP_RADIUS: f64 = 2.5;
const CHARGE_HITMARK: i32 = 26;

fn attack_frames() -> [Frames; 4] {
    let f = |hit, all, attack, charge| set(set(normal_cancel(hit, all), Action::Attack, attack), Action::Charge, charge);
    [f(11, 28, 20, 20), f(16, 32, 19, 22), f(33, 49, 40, 46), f(34, 71, 70, 71)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 50.0;
    ch.normal_hit_num = 4;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("emilie");
    ch.state = Box::new(State { case: -1, c6_from: -1, ..Default::default() });
    Ok(())
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

// --- the case ---

fn same_case(sim: &Sim, c: usize, src: i32) -> bool {
    state(sim, c).case == src && sim.status_active(c, CASE_KEY)
}

fn put_case(sim: &mut Sim, c: usize, level: usize, at: Point, after_burst: bool) {
    if sim.status_active(c, CASE_KEY) && state(sim, c).level == 3 {
        sim.add_status(c, SCENT_KEY, SCENT_LASTS, true);
        return;
    }
    let src = sim.f;
    let s = st_of(sim, c);
    (s.case, s.at, s.level) = (src, at, level);
    sim.add_status(c, CASE_KEY, 22 * 60, true);
    sim.queue_char_task(c, (c, At(src)), case_hit, TICK);
    sim.queue_char_task(c, (c, At(src)), smell, SCENT_TICK);
    sim.queue_char_task(c, (c, At(src)), collect, SCENT_TICK);
    if !after_burst {
        st_of(sim, c).scents = 0;
        sim.add_status(c, SCENT_KEY, SCENT_LASTS, true);
    }
}

fn case_hit(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    if !same_case(sim, c, src) {
        return;
    }
    let State { level, at, travel, .. } = *state(sim, c);
    let mult = t::SKILL_LUMIDOUCE[level - 1][sim.chars[c].talent_skill() as usize];
    let mut ai = hit(c, format!("Lumidouce Case (Level {level})"), tag::ELEMENTAL_ART, Element::Dendro, mult);
    ai.icd_tag = icd::TAG_EMILIE_LUMIDOUCE;
    ai.icd_group = icd::GROUP_EMILIE_LUMIDOUCE;
    let ap = sim.combat.circle_hit(Pos::Point(at), sim.primary(), None, 1.0);
    for wait in &[0, 18][..level] {
        sim.queue_attack(ai.clone(), ap.clone(), wait + travel, wait + travel, vec![cb(c, particles)]);
    }
    collect(sim, &(c, At(src)));
    sim.queue_char_task(c, (c, At(src)), case_hit, TICK);
}

/// A burning enemy near the case gives a scent, not more often than every two seconds.
fn smell(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    if !same_case(sim, c, src) {
        return;
    }
    if !sim.status_active(c, SCENT_CD_KEY) {
        let near = sim.combat.circle_on_target(Pos::Point(state(sim, c).at), None, 20.0);
        if sim.combat.enemies_within(&near).into_iter().any(|e| sim.burning(e)) {
            st_of(sim, c).scents += 1;
            sim.add_status(c, SCENT_CD_KEY, 120, true);
            sim.add_status(c, SCENT_KEY, SCENT_LASTS, true);
        }
    }
    sim.queue_char_task(c, (c, At(src)), smell, SCENT_TICK);
}

/// Two scents raise the case to the second level, and after that each two set off A1.
fn collect(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    if !same_case(sim, c, src) {
        return;
    }
    let kept = sim.status_active(c, SCENT_KEY);
    let s = st_of(sim, c);
    if !kept && s.level > 1 {
        (s.level, s.scents) = (1, 0);
    }
    if s.scents >= 2 {
        if s.level < 2 {
            s.level += 1;
            s.scents -= 2;
        } else {
            a1(sim, c);
        }
    }
    sim.queue_char_task(c, (c, At(src)), collect, SCENT_TICK);
}

fn a1(sim: &mut Sim, c: usize) {
    if sim.chars[c].ascension < 1 {
        return;
    }
    st_of(sim, c).scents -= 2;
    let ai = hit(c, A1_ABIL, tag::NONE, Element::Dendro, 6.0);
    let ap = sim.combat.circle_hit(Pos::Point(state(sim, c).at), sim.primary(), None, 3.0);
    sim.queue_attack(ai, ap, 18, 18, vec![cb(c, c2)]);
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 150, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("emilie", 1.0, Element::Dendro, d);
    }
}

// --- the burst ---

fn put_burst_case(sim: &mut Sim, c: usize) {
    let on = sim.status_active(c, CASE_KEY);
    let (src, at) = (sim.f, in_front(sim, 2.1));
    let s = st_of(sim, c);
    s.before = if on { s.level } else { 1 };
    (s.case, s.at, s.level) = (src, at, 3);
    let dur = if sim.chars[c].cons >= 4 { 288 } else { 168 };
    sim.add_status(c, CASE_KEY, dur, true);
    sim.add_status(c, SCENT_KEY, SCENT_LASTS, true);
    sim.queue_char_task(c, (c, At(src)), burst_hit, BURST_TICK);
    c6(sim, c);
}

fn burst_hit(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    if !same_case(sim, c, src) {
        return;
    }
    if let Some(at) = drop_point(sim, c) {
        let mut ai = hit(c, "Lumidouce Case (Level 3)", tag::ELEMENTAL_BURST, Element::Dendro, t::BURST_D_M_G[sim.chars[c].talent_burst() as usize]);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        let ap = sim.combat.circle_on_target(Pos::Point(at), None, DROP_RADIUS);
        sim.queue_attack(ai, ap, 12, 12, vec![cb(c, particles), cb(c, c2)]);
    }
    sim.queue_char_task(c, (c, At(src)), burst_hit, BURST_TICK);
}

/// Where the next drop falls: on an enemy that has not been hit for a while, otherwise anywhere around the case. `None` —
/// such a random drop falls past everyone.
fn drop_point(sim: &mut Sim, c: usize) -> Option<Point> {
    let around: AttackPattern = sim.combat.circle_on_target(Pos::Point(state(sim, c).at), None, BURST_RADIUS);
    let free: Vec<usize> = sim.combat.enemies_within(&around).into_iter().filter(|&e| !sim.combat.enemies[e].status_active(MARK_KEY, sim.f)).collect();
    if !free.is_empty() {
        let e = free[if free.len() > 1 { sim.roll_intn(free.len()) } else { 0 }];
        sim.enemy_add_status(e, MARK_KEY, if sim.chars[c].cons >= 4 { 24 } else { 42 }, true);
        return Some(sim.combat.enemies[e].base.pos());
    }
    let (near, far) = (0.25, BURST_RADIUS * BURST_RADIUS);
    let center = state(sim, c).at;
    if let Some(x) = sim.flags.fixed_rand {
        // the same point as gcsim: x and y are drawn first, then the distance
        let k = 2.0 * x - 1.0;
        let dir = if k == 0.0 { pt(0.0, 1.0) } else { pt(k, k) };
        let by = (near + x * (far - near)).sqrt() / dir.x.hypot(dir.y);
        return Some(center.add(pt(dir.x * by, dir.y * by)));
    }
    // the enemy stands next to the case, so the chance is the share of its area within reach
    let e = sim.combat.closest_enemy_within(&around)?;
    let body = &sim.combat.enemies[e].base;
    let (at, reach) = (body.pos(), body.hitbox.r + DROP_RADIUS);
    sim.roll("emilie-drop", ((reach * reach - near) / (far - near)).min(1.0)).then_some(at)
}

// --- constellations ---

fn c1_scent(sim: &mut Sim, c: usize) {
    if !sim.status_active(c, C1_ICD_KEY) {
        sim.add_status(c, C1_ICD_KEY, 174, true);
        st_of(sim, c).scents += 1;
    }
}

fn c2(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    let TargetRef::Enemy(e) = a.target else { return };
    if sim.chars[c].cons >= 2 && a.damage != 0.0 {
        sim.enemy_add_resist_mod(e, "emilie-c2", 600, true, Element::Dendro, -0.3);
    }
}

fn c6(sim: &mut Sim, c: usize) {
    if sim.chars[c].cons >= 6 && !sim.status_active(c, C6_ICD_KEY) {
        st_of(sim, c).c6 = 0;
        sim.add_status(c, C6_KEY, 300, true);
        sim.add_status(c, C6_ICD_KEY, 720, true);
    }
}

/// C6: her normal and charged attacks become dendro and stronger, and four of them give scents.
fn c6_attack(sim: &Sim, c: usize, ai: &mut AttackInfo) -> Option<CbFn> {
    if sim.chars[c].cons < 6 || !sim.status_active(c, C6_KEY) {
        return None;
    }
    ai.flat_dmg += sim.char_total_atk(c) * 3.0;
    ai.element = Element::Dendro;
    ai.ignore_infusion = true;
    cb((c, At(sim.f)), |sim, a, &(c, At(began))| {
        if a.target.kind() != TargetKind::Enemy || state(sim, c).c6_from >= began {
            return;
        }
        let s = st_of(sim, c);
        s.c6_from = began;
        s.scents += 1;
        s.c6 += 1;
        if s.c6 == 4 {
            sim.delete_mod(c, C6_KEY);
        }
    })
}

fn in_front(sim: &Sim, y: f64) -> Point {
    geom::offset_point(sim.combat.player.pos(), pt(0.0, y), sim.combat.player.direction)
}

impl Kit for Emilie {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension >= 4 {
            let m = Mod::attack("emilie-a4", -1, c, |sim, _, t, &c| {
                let TargetRef::Enemy(e) = t else { return None };
                sim.burning(e).then(|| one_stat(st::DMGP, (sim.char_total_atk(c) / 1000.0 * 0.15).min(0.36)))
            });
            sim.add_mod(c, m);
        }
        if sim.chars[c].cons < 1 {
            return Ok(());
        }
        if sim.chars[c].ascension >= 1 {
            let m = Mod::attack("emilie-c1", -1, (), |_, a, _, _| {
                (a.info.attack_tag == tag::ELEMENTAL_ART || a.info.abil == A1_ABIL).then(|| one_stat(st::DMGP, 0.2))
            });
            sim.add_mod(c, m);
        }
        sim.subscribe(Ev::Burning, "emilie-c1-on-burning", c, |sim, a, &c| {
            if matches!(a, Args::Hit { target: TargetRef::Enemy(_), .. }) {
                c1_scent(sim, c);
            }
        });
        sim.subscribe(Ev::EnemyDamage, "emilie-c1-on-damage", c, |sim, a, &c| {
            let Args::Damage { target: TargetRef::Enemy(e), atk, .. } = a else { return };
            if atk.info.element == Element::Dendro && sim.burning(*e) {
                c1_scent(sim, c);
            }
        });
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let (h, halt) = [(11, 0.06), (16, 0.06), (33, 0.06), (34, 0.09)][n];
        let strike = if n == 1 { StrikeType::Spear } else { StrikeType::Slash };
        let mut ai = melee_hit(c, n, strike, t::ATTACK[n][sim.chars[c].talent_attack() as usize], halt);
        let scent = c6_attack(sim, c, &mut ai);
        let at = Some(pt(0.0, 0.4));
        let ap = match n {
            1 => sim.combat.box_hit(sim.primary(), sim.primary(), None, 1.6, 3.0),
            _ => sim.combat.circle_on_target(sim.primary(), at, [2.0, 0.0, 2.5, 3.0][n]),
        };
        sim.queue_attack(ai, ap, h, h, vec![scent]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Charge", tag::EXTRA, Element::Physical, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_EXTRA_ATTACK;
        ai.strike_type = StrikeType::Slash;
        ai.hitlag_factor = 0.01;
        ai.hitlag_halt_frames = 5.4;
        ai.can_be_defense_halted = true;
        let scent = c6_attack(sim, c, &mut ai);
        let ap = sim.combat.box_hit(sim.primary(), sim.primary(), Some(pt(0.0, -1.2)), 3.3, 3.5);
        let h = CHARGE_HITMARK;
        sim.queue_attack(ai, ap, h, h, vec![scent]);
        use Action::*;
        Ok(abil_info(table(50, &[(Attack, 39), (Skill, 42), (Burst, 39), (Swap, 47)]), h, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        st_of(sim, c).travel = p.get("travel").copied().unwrap_or(5) as i32;
        let l = sim.chars[c].talent_skill() as usize;
        let ai = hit(c, "Lumidouce Case (Summon)", tag::ELEMENTAL_ART, Element::Dendro, t::SKILL_D_M_G[l]);
        let ap = sim.circle_on_player(Some(pt(0.0, 2.6)), 4.5);
        sim.queue_attack(ai, ap, 37, 37, vec![cb(c, c2)]);
        let put = |sim: &mut Sim, &c: &usize| {
            put_case(sim, c, 1, in_front(sim, 2.6), false);
            c6(sim, c);
        };
        sim.queue_char_task(c, c, put, 16);
        if !sim.status_active(c, ARKHE_KEY) {
            sim.add_status(c, ARKHE_KEY, 600, true);
            let mut ai = hit(c, "Spiritbreath Thorn", tag::ELEMENTAL_ART, Element::Dendro, t::SKILL_ARKE[l]);
            ai.durability = 0.0;
            let ap = sim.combat.circle_on_target(sim.primary(), Some(pt(0.0, 2.6)), 4.5);
            sim.queue_attack(ai, ap, 62, 62, vec![cb(c, c2)]);
        }
        sim.set_cd(c, Action::Skill, 14 * 60);
        use Action::*;
        Ok(abil_info(table(37, &[(Attack, 28), (Burst, 24), (Dash, 23), (Jump, 24), (Swap, 34)]), 23, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        st_of(sim, c).travel = p.get("travel").copied().unwrap_or(5) as i32;
        let longer = if sim.chars[c].cons >= 4 { 120 } else { 0 };
        sim.queue_char_task(c, c, |sim, &c| put_burst_case(sim, c), 96);
        // the case of the skill comes back afterwards
        let back = |sim: &mut Sim, &c: &usize| {
            let State { before, at, .. } = *state(sim, c);
            put_case(sim, c, before, at, true);
        };
        sim.queue_char_task(c, c, back, 306 + longer);
        sim.consume_energy(c, 9);
        sim.set_cd(c, Action::Burst, 810);
        use Action::*;
        Ok(abil_info(table(111, &[(Attack, 108), (Dash, 97), (Jump, 98), (Walk, 96), (Swap, 105)]), 96, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" => 15,
            "yelan-n0" => 6,
            _ => 0,
        }
    }
}
