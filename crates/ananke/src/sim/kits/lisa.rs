//! Lisa (electro, catalyst): her attacks leave marks, up to three on an enemy, for the held skill to take.
//! C2 (defence while she holds the skill) does nothing here. No plunging attacks: gcsim has them only with Xianyun.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, abil_info_offset, attack_info, hit, normal_cancel, pt, set, table};
use crate::num::num;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackInfo, AttackPattern, CbFn, Pos, Snapshot, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::tables::{icd, lisa as t};
use crate::sim::types::{Action, AnimState, Element, Params, TargetKind, TargetRef, tag};
use crate::sim::{Sim, SimResult};

pub struct Lisa;

#[derive(Clone, Default)]
struct State {
    marks: BTreeMap<usize, i32>,
    /// C1: energy already given by the held skill, and which cast that was.
    c1_paid: i32,
    c1_src: i32,
    /// C4: how many bolts the last discharge had.
    bolts: i32,
    c6_ready: i32,
}

crate::canon_struct!(State { marks, c1_paid, bolts } time { c1_src } until { c6_ready });

const PARTICLE_ICD_KEY: &str = "lisa-particle-icd";
const HOLD: &str = "Violet Arc (Hold)";

const ATTACK_HITMARKS: [i32; 4] = [26, 18, 17, 31];
const HOLD_HITMARK: i32 = 117;
const ROSE_AT: i32 = 56;
const FIRST_TICK: i32 = 119;

fn attack_frames() -> [Frames; 4] {
    [
        normal_cancel(26, 30),
        set(normal_cancel(18, 24), Action::Attack, 20),
        set(normal_cancel(17, 40), Action::Charge, 34),
        normal_cancel(31, 57),
    ]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 80.0;
    ch.normal_hit_num = 4;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("lisa");
    ch.state = Box::new(State { c1_src: -1, ..State::default() });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn mark(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if let TargetRef::Enemy(e) = a.target {
        let n = st_of(sim, c).marks.entry(e).or_default();
        *n = (*n + 1).min(3);
    }
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 12, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("lisa", 5.0, Element::Electro, d);
    }
}

/// C1: the held skill gives two energy for every enemy hit, ten at most.
fn c1(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    let src = a.atk.source_frame;
    let s = st_of(sim, c);
    if std::mem::replace(&mut s.c1_src, src) != src {
        s.c1_paid = 0;
    }
    if a.target.kind() == TargetKind::Enemy && s.c1_paid < 5 {
        s.c1_paid += 1;
        sim.queue_char_task(c, c, |sim, &c| sim.add_energy(c, "lisa-c1", 2.0), 24);
    }
}

// --- the rose ---

type Rose = (usize, AttackInfo, Snapshot, AttackPattern);

/// Random places in a list of `n`, all different.
fn shuffled(sim: &mut Sim, n: usize) -> Vec<usize> {
    let mut m = vec![0; n];
    for i in 1..n {
        let j = sim.roll_intn(i + 1);
        m[i] = m[j];
        m[j] = i;
    }
    m
}

/// C4: how many bolts there are for so many targets.
fn bolts(sim: &mut Sim, targets: usize, first: bool, last: i32) -> i32 {
    let mut out_of = |one: f64, two: f64| {
        if sim.roll("lisa-c4", one) {
            1
        } else if two >= 1.0 || sim.roll("lisa-c4-two", two / (1.0 - one)) {
            2
        } else {
            3
        }
    };
    match (targets, first, last) {
        (0 | 1, ..) => targets as i32,
        (2, true, _) => out_of(0.6, 1.0),
        (2, false, _) => out_of(0.15, 1.0),
        (_, true, _) => out_of(0.55, 1.0),
        (_, _, 1) => out_of(0.2, 0.5),
        (_, _, 2) => out_of(0.25, 0.5),
        _ => out_of(0.5, 1.0),
    }
}

fn discharge(sim: &mut Sim, (rose, first): &(Rose, bool)) {
    let (c, ai, snap, area) = rose;
    let c = *c;
    let enemies = sim.combat.enemies_within(area);
    let at: Vec<Pos> = if sim.chars[c].cons < 4 {
        if enemies.is_empty() {
            return;
        }
        let k = if enemies.len() == 1 { 0 } else { sim.roll_intn(enemies.len()) };
        vec![Pos::Target(TargetRef::Enemy(enemies[k]))]
    } else {
        // the enemies first, then what else is there, like dendro cores
        let mut at: Vec<_> = shuffled(sim, enemies.len()).into_iter().take(3).map(|k| sim.combat.enemies[enemies[k]].base.pos()).collect();
        if at.len() < 3 {
            let others: Vec<_> = sim.combat.gadgets.iter().flatten().filter(|g| g.base.within(area)).map(|g| g.base.pos()).collect();
            let more = shuffled(sim, others.len()).into_iter().take(3 - at.len()).map(|k| others[k]);
            at.extend(more);
        }
        let last = st_of(sim, c).bolts;
        let n = bolts(sim, at.len(), *first, last);
        st_of(sim, c).bolts = n;
        at.truncate(n as usize);
        at.into_iter().map(Pos::Point).collect()
    };
    for p in at {
        let a4 = if sim.chars[c].ascension >= 4 {
            cb((), |sim, a, _| {
                if let TargetRef::Enemy(e) = a.target {
                    sim.enemy_add_def_mod(e, "lisa-a4", 600, true, -0.15);
                }
            })
        } else {
            None
        };
        let ap = sim.combat.circle_on_target(p, None, 1.0);
        sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap, 0, vec![a4]);
    }
}

fn arc(sim: &mut Sim, c: usize, p: &Params) -> ActionInfo {
    use Action::*;
    let mut ai = hit(c, "Violet Arc (Press)", tag::ELEMENTAL_ART, Element::Electro, t::SKILL_PRESS[sim.chars[c].talent_skill() as usize]);
    if p.get("hold") != Some(&1) {
        ai.icd_tag = icd::TAG_LISA_ELECTRO;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 1.0);
        let on_field: Option<CbFn> = cb(c, |sim, a, &c| {
            if sim.player.active == c {
                mark(sim, a, &c);
            }
        });
        sim.queue_attack(ai, ap, 0, 22, vec![on_field]);
        sim.set_cd_with_delay(c, Skill, 60, 17);
        let f = table(40, &[(Attack, 37), (Charge, 38), (Dash, 35), (Jump, 20), (Swap, 20)]);
        return abil_info(f, 20, AnimState::Skill);
    }
    ai.abil = HOLD.into();
    ai.mult = num(0.0);
    ai.durability = 50.0;
    let area = sim.circle_on_player(None, 10.0);
    for e in sim.combat.enemies_within(&area) {
        let ap = sim.combat.circle_on_target(Pos::Target(TargetRef::Enemy(e)), None, 0.2);
        let cbs = vec![if sim.chars[c].cons >= 1 { cb(c, c1) } else { None }, cb(c, particles)];
        sim.queue_attack(ai.clone(), ap, 0, HOLD_HITMARK, cbs);
    }
    sim.set_cd_with_delay(c, Skill, 960, 114);
    let f = table(143, &[(Charge, 138), (Burst, 138), (Dash, 116), (Jump, 117), (Swap, 117)]);
    abil_info(f, 116, AnimState::Skill)
}

impl Kit for Lisa {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::EnemyHit, "lisa-skill-hold-mul", c, |sim, a, &c| {
            let Args::Hit { target: TargetRef::Enemy(e), atk } = a else { return };
            if atk.info.abil == HOLD {
                let n = st_of(sim, c).marks.remove(e).unwrap_or(0);
                atk.info.mult = num(t::SKILL_HOLD[n as usize][sim.chars[c].talent_skill() as usize]);
            }
        });
        if sim.chars[c].cons >= 6 {
            sim.subscribe(Ev::CharacterSwap, "lisa-c6", c, |sim, _, &c| {
                if sim.player.active != c || sim.f < st_of(sim, c).c6_ready {
                    return;
                }
                let area = sim.circle_on_player(None, 5.0);
                let (near, ready) = (sim.combat.enemies_within(&area), sim.f + 300);
                let s = st_of(sim, c);
                s.marks.extend(near.into_iter().map(|e| (e, 3)));
                s.c6_ready = ready;
            });
        }
        Ok(())
    }

    fn next_queue_item_is_valid(&self, sim: &Sim, c: usize, _k: usize, a: Action, _p: &Params) -> KResult<()> {
        let last = sim.player.last_action.typ == Action::Attack && sim.chars[sim.player.active].normal_counter == 0;
        if a == Action::Charge && last {
            return Err("need to use attack right before charge".into());
        }
        sim.default_next_queue_item_is_valid(c, a)
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let h = ATTACK_HITMARKS[n];
        let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Electro, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_LISA_ELECTRO;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 1.0);
        sim.queue_attack(ai, ap, h, h, vec![]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let held = sim.player.last_action.param.get("hold").is_some_and(|&h| h != 0);
        let windup = match sim.current_state() {
            AnimState::NormalAttack => 14,
            AnimState::Skill if held => 14,
            _ => 0,
        };
        let ai = hit(c, "Charge Attack", tag::EXTRA, Element::Electro, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        let ap = sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, 1.0)), 10.0, 40.0);
        let a1 = if sim.chars[c].ascension >= 1 { cb(c, mark) } else { None };
        sim.queue_attack(ai, ap, 70 - windup, 70 - windup, vec![a1]);
        use Action::*;
        let f = table(93, &[(Attack, 91), (Charge, 90), (Dash, 70), (Jump, 70), (Swap, 90)]);
        Ok(abil_info_offset(f, 70, -windup, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        Ok(arc(sim, c, p))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Lightning Rose (Initial)", tag::ELEMENTAL_BURST, Element::Electro, 0.1);
        ai.durability = 0.0;
        let area = sim.circle_on_player(None, 7.0);
        sim.queue_attack(ai.clone(), area.clone(), ROSE_AT, ROSE_AT, vec![]);
        ai.abil = "Lightning Rose (Tick)".into();
        ai.mult = num(t::BURST[sim.chars[c].talent_burst() as usize]);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        ai.durability = 25.0;
        let grow = |sim: &mut Sim, (c, ai, area): &(usize, AttackInfo, AttackPattern)| {
            let mut ai = ai.clone();
            let snap = sim.snapshot(*c, &mut ai);
            for i in 0..30 {
                let rose: Rose = (*c, ai.clone(), snap.clone(), area.clone());
                sim.add_task((rose, i == 0), discharge, FIRST_TICK + 30 * i - (ROSE_AT - 1));
            }
        };
        sim.add_task((c, ai, area), grow, ROSE_AT - 1);
        sim.add_task((), |sim, _| sim.add_global_status("lisaburst", 119 + 900), ROSE_AT);
        sim.consume_energy(c, 63);
        sim.set_cd_with_delay(c, Action::Burst, 1200, 53);
        use Action::*;
        let f = table(88, &[(Attack, 86), (Charge, 86), (Skill, 87), (Jump, 57), (Swap, 56)]);
        Ok(abil_info(f, 56, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" => 5,
            "yelan-n0" => 4,
            _ => 0,
        }
    }
}
