//! Dahlia (hydro, sword): his burst shields the character on the field and quickens their normal attacks.

use std::collections::BTreeMap;

use super::{abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, queue_own_hit, set, table};
use crate::num::{Num, num};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::shield::{Shield, ShieldType};
use crate::sim::tables::{dahlia as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Dahlia;

#[derive(Clone)]
struct State {
    /// Stacks for new shields, and how many this burst can still give.
    benison: i32,
    left: i32,
    /// Normal attacks towards the next stack.
    hits: i32,
    speed: Num,
}

crate::canon_struct!(State { benison, left, hits, speed });

const FAVOR_KEY: &str = "dahlia-favonian-favor";
const STACK_ICD_KEY: &str = "dahlia-na-stack-icd";
const A1_ICD_KEY: &str = "dahlia-a1-benison-stack-icd";
const A4_KEY: &str = "dahlia-a4-atk-speed";
const PARTICLE_ICD_KEY: &str = "dahlia-particle-icd";

const ATTACK_HITMARKS: [&[i32]; 4] = [&[15], &[13], &[14, 15], &[21]];

fn attack_frames() -> [Frames; 4] {
    let next = |f, n| set(set(f, Action::Attack, n), Action::Charge, n);
    [next(normal_cancel(15, 32), 21), next(normal_cancel(13, 34), 21), next(normal_cancel(15, 47), 39), set(normal_cancel(21, 71), Action::Walk, 62)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 4;
    ch.skill_con = 5;
    ch.burst_con = 3;
    ch.body = super::body("dahlia");
    ch.state = Box::new(State { benison: 0, left: 0, hits: 0, speed: num(0.0) });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

// --- the shield ---

fn shield(sim: &mut Sim, c: usize) {
    let l = sim.chars[c].talent_burst() as usize;
    let s = Shield {
        owner: c,
        target: -1,
        typ: ShieldType::DahliaBurst,
        name: "Radiant Psalter (Shield)",
        src: sim.f,
        ele: Element::Hydro,
        hp: sim.char_max_hp(c) * t::BURST_SHIELD_P_P[l] + t::BURST_SHIELD_FLAT[l],
        em_bonus: num(0.0),
        expires: -1,
    };
    sim.add_shield(s);
}

/// A stack gives a new shield if there is none.
fn new_shield(sim: &mut Sim, c: usize, delay: i32) {
    if st_of(sim, c).benison <= 0 || sim.mod_duration(c, FAVOR_KEY) < delay {
        return;
    }
    let come = |sim: &mut Sim, &c: &usize| {
        st_of(sim, c).benison -= 1;
        shield(sim, c);
        if sim.chars[c].cons >= 2 {
            sim.add_shield_bonus("dahlia-c2", 720, 0.25);
        }
    };
    sim.add_task(c, come, delay);
}

fn add_benison(sim: &mut Sim, c: usize, n: i32) {
    let s = st_of(sim, c);
    let n = n.min(s.left);
    if n <= 0 {
        return;
    }
    s.left -= n;
    s.benison += n;
    if sim.chars[c].cons >= 1 {
        sim.add_energy(c, "dahlia-c1", 2.5 * n as f64);
    }
    if !sim.has_shield(ShieldType::DahliaBurst) {
        new_shield(sim, c, 31);
    }
}

fn on_hit(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Hit { atk, .. } = a else { return };
    if atk.info.actor != sim.player.active || atk.info.attack_tag != tag::NORMAL || !sim.status_active(c, FAVOR_KEY) || sim.status_active(c, STACK_ICD_KEY) {
        return;
    }
    let s = st_of(sim, c);
    if s.left == 0 {
        return;
    }
    s.hits += 1;
    if s.hits == 4 {
        s.hits = 0;
        add_benison(sim, c, 1);
    }
    sim.add_status(c, STACK_ICD_KEY, 3, true);
}

// --- attack speed ---

/// While the character stays on the field, the bonus follows his max HP every half a second.
fn follow_hp(sim: &mut Sim, &(c, who): &(usize, usize)) {
    if sim.player.active != who || !sim.status_active(c, FAVOR_KEY) {
        return;
    }
    let speed = (sim.char_max_hp(c) * 0.001 * 0.005).min(0.2) + if sim.chars[c].cons >= 6 { 0.1 } else { 0.0 };
    st_of(sim, c).speed = speed;
    sim.queue_char_task(who, (c, who), follow_hp, 30);
}

fn on_swap(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Swap { prev, next } = *a else { return };
    if !sim.status_active(c, FAVOR_KEY) {
        return;
    }
    sim.delete_mod(prev, A4_KEY);
    if !sim.status_active(next, A4_KEY) {
        let m = Mod::stat(A4_KEY, -1, Some(st::ATKSPD), c, |sim, &c| {
            let attacks = sim.status_active(c, FAVOR_KEY) && sim.current_state() == AnimState::NormalAttack;
            attacks.then(|| one_stat(st::ATKSPD, sim.kit_state_ref::<State>(c).speed))
        });
        sim.add_mod(next, m);
    }
    follow_hp(sim, &(c, next));
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 30, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("dahlia", 3.0, Element::Hydro, d);
    }
}

/// His sixth constellation also brings the fallen back; nobody falls here.
impl Kit for Dahlia {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::EnemyHit, "dahlia-benison-stacks", c, on_hit);
        sim.subscribe(Ev::ShieldBreak, "dahlia-shield", c, |sim, a, &c| {
            if matches!(a, Args::Shield(s) if s.typ == ShieldType::DahliaBurst) {
                new_shield(sim, c, 26);
            }
        });
        if sim.chars[c].ascension >= 1 {
            sim.subscribe(Ev::Frozen, "dahlia-a1-onfrozen", c, |sim, a, &c| {
                let Args::Hit { target: TargetRef::Enemy(_), .. } = a else { return };
                if sim.status_active(c, FAVOR_KEY) && !sim.status_active(c, A1_ICD_KEY) {
                    sim.add_status(c, A1_ICD_KEY, 480, true);
                    add_benison(sim, c, 2);
                }
            });
        }
        if sim.chars[c].ascension >= 4 {
            sim.subscribe(Ev::CharacterSwap, A4_KEY, c, on_swap);
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        // offset and radius
        let areas: &[(f64, f64)] = [&[(0.5, 1.5)][..], &[(0.5, 1.7)], &[(0.3, 1.7), (0.4, 1.5)], &[(0.6, 2.2)]][n];
        for (i, &h) in ATTACK_HITMARKS[n].iter().enumerate() {
            let ai = melee_hit(c, n, StrikeType::Slash, t::ATTACK[n][i][sim.chars[c].talent_attack() as usize], [0.03, 0.03, 0.06, 0.09][n]);
            let ap = sim.circle_on_player(Some(pt(0.0, areas[i].0)), areas[i].1);
            queue_own_hit(sim, c, ai, ap, h, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n][ATTACK_HITMARKS[n].len() - 1]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        const HITMARK: i32 = 10;
        for (i, mult) in t::CHARGE.iter().enumerate() {
            let mut ai = hit(c, format!("Charge {i}"), tag::EXTRA, Element::Physical, mult[sim.chars[c].talent_attack() as usize]);
            ai.icd_tag = icd::TAG_NORMAL_ATTACK;
            ai.strike_type = StrikeType::Slash;
            let ap = sim.circle_on_player(None, 2.2);
            sim.queue_attack(ai, ap, HITMARK, HITMARK, vec![]);
        }
        use Action::*;
        Ok(abil_info(table(67, &[(Skill, 42), (Burst, 42), (Dash, HITMARK), (Jump, HITMARK), (Swap, 42)]), HITMARK, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        let (h, cd, f) = if p.get("short_hold").copied().unwrap_or(0) != 0 {
            (28, 21, table(55, &[(Attack, 35), (Burst, 35), (Skill, 37), (Dash, 33), (Jump, 32), (Swap, 33)]))
        } else {
            (27, 23, table(53, &[(Attack, 32), (Burst, 33), (Skill, 36), (Dash, 31), (Jump, 29), (Swap, 31)]))
        };
        let ai = hit(c, "Immersive Ordinance", tag::ELEMENTAL_ART, Element::Hydro, t::SKILL[sim.chars[c].talent_skill() as usize]);
        let ap = sim.circle_on_player(None, 3.0);
        sim.queue_attack(ai, ap, h, h, vec![cb(c, particles)]);
        sim.set_cd_with_delay(c, Skill, 540, cd);
        Ok(abil_info(f, f[Jump as usize], AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let s = st_of(sim, c);
        (s.left, s.benison, s.hits) = (4, 0, 0);
        let mut ai = hit(c, "Radiant Psalter", tag::ELEMENTAL_BURST, Element::Hydro, t::BURST[sim.chars[c].talent_burst() as usize]);
        ai.durability = 50.0;
        let ap = sim.circle_on_player(Some(pt(0.0, 0.8)), 5.5);
        sim.queue_attack(ai, ap, 30, 30, vec![]);
        sim.set_cd(c, Action::Burst, 900);
        sim.consume_energy(c, 8);
        let favor = |sim: &mut Sim, &c: &usize| {
            let dur = if sim.chars[c].cons >= 4 { 900 } else { 720 };
            sim.add_status(c, FAVOR_KEY, dur, true);
            let over = |sim: &mut Sim, &c: &usize| {
                if !sim.status_active(c, FAVOR_KEY) {
                    let next = sim.f + 1;
                    for s in sim.shields.list.iter_mut().filter(|s| s.typ == ShieldType::DahliaBurst) {
                        s.expires = next;
                    }
                }
            };
            sim.queue_char_task(c, c, over, dur);
            shield(sim, c);
            let who = sim.player.active;
            follow_hp(sim, &(c, who));
        };
        sim.add_task(c, favor, 31);
        use Action::*;
        Ok(abil_info(table(55, &[(Attack, 53), (Skill, 52), (Dash, 51), (Jump, 51), (Swap, 52)]), 51, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 10 } else { 0 }
    }
}
