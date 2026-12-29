//! Traveler (pyro, sword): the tapped skill burns everything near the character on the field, the held one answers to the
//! hits of the party; both last while there are points of nightsoul.

use std::collections::BTreeMap;

use super::{abil_info, falls, hit, one_stat, table, traveler};
use crate::sim::action::ActionInfo;
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackCb, AttackInfo, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, luminepyro as t};
use crate::sim::types::{Action, AnimState, Element, Params, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct LuminePyro;

#[derive(Clone, Default)]
struct State {
    /// The skill whose blessing runs now, −1 without one.
    blessing: i32,
    /// C2: how many reactions have given points since the skill.
    c2: i32,
}

crate::canon_struct!(State { c2 } time { blessing });

const SCORCHING_KEY: &str = "travelerpyro-e";
const SCORCHING_ICD_KEY: &str = "travelerpyro-scorching-threshold-icd";
const PARTICLE_ICD_KEY: &str = "travelerpyro-particle-icd";
const A4_ICD_KEY: &str = "travelerpyro-a4-icd";
const C2_KEY: &str = "travelerpyro-c2";
const MAX_POINTS: f64 = 80.0;

/// Reactions of pyro that A4 and C2 answer to.
const PYRO: [(Ev, &str); 7] = [
    (Ev::Burning, "burning"),
    (Ev::Vaporize, "vaporize"),
    (Ev::Melt, "melt"),
    (Ev::Overload, "overload"),
    (Ev::Burgeon, "burgeon"),
    (Ev::SwirlPyro, "swirlpyro"),
    (Ev::CrystallizePyro, "crystallizepyro"),
];

pub fn new(sim: &mut Sim, c: usize, p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 70.0;
    ch.normal_hit_num = 5;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.body = super::body("luminepyro");
    ch.state = Box::new(State { blessing: -1, c2: 0 });
    traveler::story(sim, c, p);
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

// --- the blessing ---

fn enter(sim: &mut Sim, c: usize, src: i32) {
    let had = if sim.blessed(c) { 0.0 } else { sim.nightsoul(c) };
    st_of(sim, c).blessing = src;
    sim.enter_blessing(c, 42.0 + had, 720);
    sim.queue_char_task(c, (c, At(src)), burn, 6);
}

fn exit(sim: &mut Sim, c: usize) {
    sim.delete_mod(c, SCORCHING_KEY);
    sim.exit_blessing(c);
    sim.clear_nightsoul(c);
    st_of(sim, c).blessing = -1;
}

fn runs(sim: &Sim, c: usize, src: i32) -> bool {
    sim.kit_state_ref::<State>(c).blessing == src && sim.blessed(c)
}

/// Seven points a second.
fn burn(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    if !runs(sim, c, src) {
        return;
    }
    sim.change_nightsoul(c, -0.7, MAX_POINTS);
    if sim.nightsoul(c) <= 0.00001 {
        exit(sim, c);
    }
    sim.queue_char_task(c, (c, At(src)), burn, 6);
}

// --- the flames ---

fn flame(c: usize, abil: &'static str, icd_tag: u16, mult: f64) -> AttackInfo {
    let mut ai = hit(c, abil, tag::ELEMENTAL_ART, Element::Pyro, mult);
    ai.icd_tag = icd_tag;
    ai.additional_tags = vec![tag::NIGHTSOUL];
    ai
}

/// A1: the flames are wider while there are twenty points.
fn width(sim: &Sim, c: usize, narrow: f64, wide: f64) -> f64 {
    if sim.chars[c].ascension >= 1 && sim.nightsoul(c) >= 20.0 { wide } else { narrow }
}

fn blazing(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    if !runs(sim, c, src) {
        return;
    }
    let mult = t::BLAZING_THRESHOLD[sim.chars[c].talent_skill() as usize];
    let ai = flame(c, "Blazing Threshold DMG", icd::TAG_TRAVELER_BLAZING_THRESHOLD, mult);
    let ap = sim.circle_on_player(None, width(sim, c, 0.5, 3.0));
    sim.queue_attack(ai, ap, 0, 0, vec![cb(c, particles)]);
    sim.queue_char_task(c, (c, At(src)), blazing, 66);
}

fn scorching(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Damage { target: TargetRef::Enemy(_), atk, amount, .. } = a else { return };
    if matches!(atk.info.attack_tag, tag::BURNING | tag::SWIRL_HYDRO)
        || *amount == 0.0
        || sim.status_active(c, SCORCHING_ICD_KEY)
        || !sim.status_active(c, SCORCHING_KEY)
    {
        return;
    }
    let mult = t::SCORCHING_THRESHOLD[sim.chars[c].talent_skill() as usize];
    let ai = flame(c, "Scorching Threshold", icd::TAG_TRAVELER_SCORCHING_THRESHOLD, mult);
    let ap = sim.circle_on_player(None, width(sim, c, 1.5, 4.0));
    sim.queue_attack(ai, ap, 12, 12, vec![cb(c, particles)]);
    sim.add_status(c, SCORCHING_ICD_KEY, 180, true);
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 174, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("luminepyro", 1.0, Element::Pyro, d);
    }
}

/// The burst gives back seven points four times.
fn refill(sim: &mut Sim, &(c, n): &(usize, usize)) {
    sim.change_nightsoul(c, 7.0, MAX_POINTS);
    if let Some(&d) = [52, 59, 59].get(n) {
        sim.queue_char_task(c, (c, n + 1), refill, d);
    }
}

/// C6: with the blessing her sword is on fire.
fn on_fire(sim: &Sim, c: usize) -> bool {
    sim.chars[c].cons >= 6 && sim.blessed(c)
}

fn ignite(ai: &mut AttackInfo) {
    ai.element = Element::Pyro;
    ai.ignore_infusion = true;
    ai.additional_tags = vec![tag::NIGHTSOUL];
}

impl Kit for LuminePyro {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::EnemyDamage, "travelerpyro-scorching-threshold", c, scorching);
        let cons = sim.chars[c].cons;
        if sim.chars[c].ascension >= 4 {
            for (ev, name) in PYRO {
                sim.subscribe(ev, &format!("travelerpyro-a4-on{name}"), c, |sim, a, &c| {
                    let active = sim.player.active;
                    if matches!(a, Args::Hit { atk, .. } if atk.info.actor == active) && sim.blessed(c) && !sim.status_active(c, A4_ICD_KEY) {
                        sim.add_status(c, A4_ICD_KEY, 720, true);
                        sim.add_energy(c, "travelerpyro-a4-energy", 5.0);
                    }
                });
            }
            sim.subscribe(Ev::NightsoulBurst, "travelerpyro-a4-onnsburst", c, |sim, _, &c| sim.add_energy(c, "travelerpyro-a4-energy", 4.0));
        }
        if cons >= 1 {
            for i in 0..sim.chars.len() {
                let m = Mod::attack("travelerpyro-c1", -1, (c, i), |sim, _, _, &(c, i)| {
                    let more = if sim.blessed(i) { 0.09 } else { 0.0 };
                    (sim.player.active == i && sim.blessed(c)).then(|| one_stat(st::DMGP, 0.06 + more))
                });
                sim.add_mod(i, m);
            }
        }
        if cons >= 2 {
            for (ev, name) in PYRO {
                sim.subscribe(ev, &format!("travelerpyro-c2-on{name}"), c, |sim, _, &c| {
                    if sim.status_active(c, C2_KEY) && st_of(sim, c).c2 < 2 {
                        st_of(sim, c).c2 += 1;
                        sim.change_nightsoul(c, 14.0, MAX_POINTS);
                    }
                });
            }
        }
        if cons >= 6 {
            let m = Mod::attack("travelerpyro-c6", -1, (), |_, a, _, _| {
                let blow = matches!(a.info.attack_tag, tag::NORMAL | tag::EXTRA | tag::PLUNGE);
                (blow && a.info.additional_tags.contains(&tag::NIGHTSOUL)).then(|| one_stat(st::CD, 0.4))
            });
            sim.add_mod(c, m);
        }
        Ok(())
    }

    fn blessing_ends(&self, sim: &mut Sim, c: usize) {
        exit(sim, c);
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        sim.nightsoul_condition(c, fields)
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let fire = on_fire(sim, c);
        Ok(traveler::attack(sim, c, t::ATTACK, |ai| {
            if fire {
                ignite(ai);
            }
        }))
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let fire = on_fire(sim, c);
        Ok(traveler::charge(sim, c, t::CHARGE[1], |ai| {
            if fire {
                ignite(ai);
                ai.icd_tag = icd::TAG_TRAVELER_ENHANCED_CA;
            }
        }))
    }

    fn fall(&self, sim: &mut Sim, c: usize, p: &Params, high: bool) -> KResult<ActionInfo> {
        falls::with(sim, c, p, high, |sim, ai| {
            // gcsim leaves the hit on the way down as it is
            if ai.durability > 0.0 && on_fire(sim, c) {
                ignite(ai);
            }
            None
        })
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        if sim.chars[c].cons >= 2 {
            sim.add_status(c, C2_KEY, 720, true);
            st_of(sim, c).c2 = 0;
        }
        if p.get("hold").is_some_and(|&x| x > 0) {
            sim.queue_char_task(c, c, |sim, &c| enter(sim, c, sim.f), 48);
            sim.set_cd_with_delay(c, Skill, 1080, 48);
            let mult = t::HOLD_D_M_G[sim.chars[c].talent_skill() as usize];
            let ai = flame(c, "Flowfire Blade (Hold DMG)", icd::TAG_TRAVELER_HOLD_DMG, mult);
            let ap = sim.combat.circle_on_target(sim.primary(), None, 3.0);
            sim.queue_attack(ai, ap, 50, 50, vec![]);
            sim.add_status(c, SCORCHING_KEY, -1, false);
            let f = table(81, &[(Attack, 61), (Burst, 59), (Skill, 77), (Dash, 60), (Jump, 61), (Swap, 59)]);
            return Ok(abil_info(f, 59, AnimState::Skill));
        }
        let src = sim.f + 19;
        sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| enter(sim, c, src), 19);
        sim.set_cd_with_delay(c, Skill, 1080, 19);
        sim.queue_char_task(c, (c, At(src)), blazing, 24);
        sim.delete_mod(c, SCORCHING_KEY);
        Ok(abil_info(table(49, &[(Dash, 31), (Jump, 31), (Swap, 48)]), 31, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.set_cd(c, Action::Burst, 1080);
        sim.consume_energy(c, 19);
        if sim.chars[c].cons >= 4 {
            sim.add_mod(c, Mod::stat_const("travelerpyro-c4", 540, None, one_stat(st::PYROP, 0.2)).hitlag());
        }
        let mut ai = hit(c, "Plains Scorcher", tag::ELEMENTAL_BURST, Element::Pyro, t::BURST[sim.chars[c].talent_burst() as usize]);
        ai.additional_tags = vec![tag::NIGHTSOUL];
        let ap = sim.combat.circle_on_target(sim.primary(), None, 4.5);
        sim.queue_attack(ai, ap, 40, 40, vec![]);
        sim.queue_char_task(c, (c, 0), refill, 42);
        use Action::*;
        Ok(abil_info(table(49, &[(Skill, 48), (Swap, 47)]), 47, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 7 } else { 0 }
    }
}
