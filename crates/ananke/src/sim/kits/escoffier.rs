//! Escoffier (cryo, spear): the parfait of her skill hits off the field, her burst heals, and the more hydro and
//! cryo heroes are in the party, the weaker enemies are against both.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, queue_own_hit, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{CbFn, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::tables::{escoffier as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Escoffier;

#[derive(Clone, Default)]
struct State {
    /// The skill and the healing of A1 that run now, by the frame they began.
    skill: i32,
    a1: i32,
    /// Frames a scoop of the parfait flies.
    travel: i32,
    /// How many times C2, C4 and C6 can still work.
    c2: i64,
    c4: i64,
    c6: i64,
}

crate::canon_struct!(State { travel, c2, c4, c6 } time { skill, a1 });

const SKILL_KEY: &str = "escoffier-skill";
const PARTICLE_ICD_KEY: &str = "escoffier-particle-icd";
const BLADE_ICD_KEY: &str = "escoffier-aligned-icd";
const C1_KEY: &str = "escoffier-c1";
const C2_KEY: &str = "escoffier-c2";
const C6_ICD_KEY: &str = "escoffier-c6-icd";

const SKILL_HITMARK: i32 = 23;
const BLADE_HITMARK: i32 = 83;
/// The first scoop, the interval and how many there are.
const TICKS: (i32, f64, i32) = (148, 58.5, 21);
/// The same for the healing of A1.
const HEALS: (i32, f64, i32) = (157, 58.5, 9);
const CHARGE_HITMARK: i32 = 20;
const BURST_HITMARK: i32 = 92;
const BURST_HEAL: i32 = 97;
/// How much resistance A4 takes away for the number of hydro and cryo heroes.
const A4: [f64; 5] = [0.0, 0.05, 0.10, 0.15, 0.55];

fn attack_frames() -> [Frames; 3] {
    let f = |hit, all, attack, charge| set(set(normal_cancel(hit, all), Action::Attack, attack), Action::Charge, charge);
    [f(7, 22, 17, 20), f(16, 30, 29, 21), set(normal_cancel(40, 62), Action::Walk, 61)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 3;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("escoffier");
    ch.state = Box::new(State::default());
    Ok(())
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

/// The frame of event number `i` of a series.
fn at((first, every, _): (i32, f64, i32), i: i32) -> i32 {
    first + (every * i as f64).ceil() as i32
}

fn is_ours(e: Element) -> bool {
    matches!(e, Element::Hydro | Element::Cryo)
}

/// A4: enemies she hits lose resistance to hydro and cryo.
fn a4(sim: &Sim, c: usize) -> Option<CbFn> {
    if sim.chars[c].ascension < 4 {
        return None;
    }
    let shred = A4[sim.chars.iter().filter(|x| is_ours(x.element)).count()];
    cb(shred, |sim, a, &shred| {
        if let TargetRef::Enemy(e) = a.target {
            sim.enemy_add_resist_mod(e, "escoffier-a4-shred-cryo", 720, true, Element::Cryo, -shred);
            sim.enemy_add_resist_mod(e, "escoffier-a4-shred-hydro", 720, true, Element::Hydro, -shred);
        }
    })
}

/// A scoop of the parfait on the target.
fn scoop(sim: &mut Sim, c: usize, abil: &str, mult: f64, r: f64) {
    let mut ai = hit(c, abil, tag::ELEMENTAL_ART, Element::Cryo, mult);
    ai.icd_tag = icd::TAG_ELEMENTAL_ART;
    ai.icd_group = icd::GROUP_ESCOFFIER_SKILL;
    let ap = sim.combat.circle_on_target(sim.primary(), None, r);
    let shred = a4(sim, c);
    let travel = state(sim, c).travel;
    sim.queue_attack(ai, ap, 0, travel, vec![shred]);
}

/// A1: heals the hero on the field; with C4 the healing can be stronger and bring energy.
fn a1_heal(sim: &mut Sim, c: usize) {
    let mut scale = 1.3824;
    if sim.chars[c].cons >= 4 && state(sim, c).c4 > 0 {
        let cr = sim.char_stat(c, st::CR);
        if sim.roll("escoffier-c4", cr) {
            sim.add_energy(c, "escoffier-c4", 2.0);
            st_of(sim, c).c4 -= 1;
            scale += 1.0;
        }
    }
    let hp = scale * sim.char_total_atk(c);
    let to = sim.player.active;
    sim.heal(c, to, hp);
}

/// C1: with nobody but hydro and cryo heroes in the party, cryo crits are stronger after her skill or burst.
fn c1(sim: &mut Sim, c: usize) {
    if sim.chars[c].cons < 1 || sim.chars[c].ascension < 4 || !sim.chars.iter().all(|x| is_ours(x.element)) {
        return;
    }
    for i in 0..sim.chars.len() {
        let m = Mod::attack(C1_KEY, 900, (), |_, atk, _, _| (atk.info.element == Element::Cryo).then(|| one_stat(st::CD, 0.6)));
        sim.add_mod(i, m.hitlag());
    }
}

/// C2: cryo hits of the hero on the field grow with her ATK.
fn c2(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Hit { atk, .. } = a else { return };
    let who = atk.info.actor;
    if who == c || sim.player.active != who || !sim.status_active(c, C2_KEY) || state(sim, c).c2 <= 0 || atk.info.element != Element::Cryo {
        return;
    }
    if matches!(atk.info.attack_tag, tag::NORMAL | tag::EXTRA | tag::PLUNGE | tag::ELEMENTAL_ART | tag::ELEMENTAL_ART_HOLD | tag::ELEMENTAL_BURST) {
        st_of(sim, c).c2 -= 1;
        atk.info.flat_dmg += 2.4 * sim.char_total_atk(c);
    }
}

/// C6: attacks of the hero on the field call one more scoop.
fn c6(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Hit { atk, .. } = a else { return };
    if sim.player.active != atk.info.actor
        || !matches!(atk.info.attack_tag, tag::NORMAL | tag::EXTRA | tag::PLUNGE)
        || !sim.status_active(c, SKILL_KEY)
        || state(sim, c).c6 <= 0
        || sim.status_active(c, C6_ICD_KEY)
    {
        return;
    }
    sim.add_status(c, C6_ICD_KEY, 30, true);
    scoop(sim, c, "Special-Grade Frozen Parfait (C6)", 5.0, 4.0);
    st_of(sim, c).c6 -= 1;
}

impl Kit for Escoffier {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        let cons = sim.chars[c].cons;
        if cons >= 1 && sim.chars[c].ascension >= 4 {
            sim.subscribe(Ev::SpecialReactionAttack, "escoffier-c1-on-stellar", (), |sim, a, _| {
                let Args::Hit { atk, .. } = a else { return };
                if tag::is_stellar_react(atk.info.attack_tag) && sim.status_active(atk.info.actor, C1_KEY) {
                    atk.snapshot.stats[st::CD] += 0.6;
                }
            });
        }
        if cons >= 2 {
            sim.subscribe(Ev::EnemyHit, "escoffier-c2-on-dmg", c, c2);
        }
        if cons >= 6 {
            sim.subscribe(Ev::EnemyHit, "escoffier-c6-on-nacp", c, c6);
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let lvl = sim.chars[c].talent_attack() as usize;
        let strike = if n == 1 { StrikeType::Spear } else { StrikeType::Slash };
        let (hitmarks, areas): (&[i32], _) = match n {
            0 => (&[7], vec![sim.box_on_player(None, 1.6, 3.0)]),
            1 => (&[16], vec![sim.circle_on_player(Some(pt(0.0, 0.7)), 2.0)]),
            _ => (&[27, 40], vec![sim.circle_on_player(Some(pt(0.0, 0.8)), 2.5), sim.circle_on_player(Some(pt(0.0, 0.4)), 2.5)]),
        };
        for ((ap, &h), mult) in areas.into_iter().zip(hitmarks).zip(t::ATTACK[n]) {
            queue_own_hit(sim, c, melee_hit(c, n, strike, mult[lvl], 0.06), ap, h, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], hitmarks[hitmarks.len() - 1]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Charge", tag::EXTRA, Element::Physical, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        ai.icd_group = icd::GROUP_POLE_EXTRA_ATTACK;
        ai.strike_type = StrikeType::Slash;
        ai.hitlag_halt_frames = 0.1;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        let ap = sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -1.2)), 3.3, 3.5);
        sim.queue_attack(ai, ap, CHARGE_HITMARK, CHARGE_HITMARK, vec![]);
        use Action::*;
        let f = table(65, &[(Attack, 53), (Skill, 52), (Burst, 52), (Dash, CHARGE_HITMARK), (Jump, CHARGE_HITMARK), (Swap, 52)]);
        Ok(abil_info(f, CHARGE_HITMARK, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_skill() as usize;
        let src = sim.f;
        let s = st_of(sim, c);
        (s.skill, s.travel) = (src, p.get("travel").copied().unwrap_or(5) as i32);
        let mut ai = hit(c, "Low-Temperature Cooking", tag::ELEMENTAL_ART, Element::Cryo, t::SKILL_INITAL[lvl]);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        ai.icd_group = icd::GROUP_ESCOFFIER_SKILL;
        let particles = cb(c, |sim, a, &c| {
            if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
                sim.add_status(c, PARTICLE_ICD_KEY, 12, false);
                let d = sim.chars[c].particle_delay;
                sim.queue_particle("escoffier", 4.0, Element::Cryo, d);
            }
        });
        let (ap, shred) = (sim.circle_on_player(None, 5.0), a4(sim, c));
        sim.queue_attack(ai, ap, SKILL_HITMARK, SKILL_HITMARK, vec![particles, shred]);

        for i in 0..TICKS.2 {
            let tick = |sim: &mut Sim, &(c, At(src)): &(usize, At)| {
                if state(sim, c).skill == src {
                    let mult = t::SKILL_DOT[sim.chars[c].talent_skill() as usize];
                    scoop(sim, c, "Frosty Parfait", mult, 1.5);
                }
            };
            sim.add_task((c, At(src)), tick, at(TICKS, i));
        }
        sim.add_status(c, SKILL_KEY, at(TICKS, TICKS.2 - 1), false);

        let blade = |sim: &mut Sim, &c: &usize| {
            if sim.status_active(c, BLADE_ICD_KEY) {
                return;
            }
            sim.add_status(c, BLADE_ICD_KEY, 600, true);
            let mult = t::ARKHE[sim.chars[c].talent_skill() as usize];
            let mut ai = hit(c, "Surging Blade (escoffier)", tag::ELEMENTAL_ART, Element::Cryo, mult);
            ai.durability = 0.0;
            ai.strike_type = StrikeType::Spear;
            let (ap, shred) = (sim.circle_on_player(None, 5.0), a4(sim, c));
            sim.queue_attack(ai, ap, 0, 0, vec![shred]);
        };
        sim.queue_char_task(c, c, blade, BLADE_HITMARK);
        sim.set_cd_with_delay(c, Action::Skill, 15 * 60, 22);

        c1(sim, c);
        if sim.chars[c].cons >= 2 {
            sim.add_status(c, C2_KEY, 900, true);
            st_of(sim, c).c2 = 5;
        }
        st_of(sim, c).c6 = 6;
        use Action::*;
        Ok(abil_info(table(35, &[(Attack, 32), (Burst, 32), (Walk, 32), (Swap, 31)]), 31, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Scoring Cuts", tag::ELEMENTAL_BURST, Element::Cryo, t::BURST[sim.chars[c].talent_burst() as usize]);
        ai.durability = 50.0;
        let strike = |sim: &mut Sim, (c, ai): &(usize, crate::sim::combat::AttackInfo)| {
            let (ap, shred) = (sim.circle_on_player(Some(pt(0.0, 1.0)), 7.0), a4(sim, *c));
            sim.queue_attack(ai.clone(), ap, 0, 0, vec![shred]);
        };
        sim.queue_char_task(c, (c, ai), strike, BURST_HITMARK);
        let heal = |sim: &mut Sim, &c: &usize| {
            let lvl = sim.chars[c].talent_burst() as usize;
            let hp = t::BURST_HEAL_FLAT[lvl] + t::BURST_HEAL_PER[lvl] * sim.char_total_atk(c);
            (0..sim.chars.len()).for_each(|i| sim.heal(c, i, hp));
        };
        sim.queue_char_task(c, c, heal, BURST_HEAL);
        if sim.chars[c].ascension >= 1 {
            let src = sim.f;
            let more = sim.chars[c].cons >= 4;
            let s = st_of(sim, c);
            (s.a1, s.c4) = (src, if more { 7 } else { 0 });
            for i in 0..HEALS.2 + if more { 6 } else { 0 } {
                let tick = |sim: &mut Sim, &(c, At(src)): &(usize, At)| {
                    if state(sim, c).a1 == src {
                        a1_heal(sim, c);
                    }
                };
                sim.queue_char_task(c, (c, At(src)), tick, at(HEALS, i));
            }
        }
        sim.set_cd(c, Action::Burst, 15 * 60);
        sim.consume_energy(c, 5);
        c1(sim, c);
        Ok(abil_info(table(110, &[(Action::Skill, 109), (Action::Swap, 108)]), 108, AnimState::Burst))
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        let s = state(sim, c);
        match fields[0].as_str() {
            "c2-count" => Ok(Value::Int(s.c2)),
            "c4-count" => Ok(Value::Int(s.c4)),
            "c6-count" => Ok(Value::Int(s.c6)),
            _ => Err(format!("invalid character condition: .{}.{}", sim.chars[c].key, fields.join("."))),
        }
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 11 } else { 0 }
    }
}
