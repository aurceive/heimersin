//! Citlali (cryo, catalyst): her skill gives a shield and nightsoul points; with enough of them Itzpapa turns to
//! opal fire and strikes around the active character until the points run out.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, normal_cancel, one_stat, set, table};
use crate::num::{lit, num};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackInfo, Pos, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::shield::{Shield, ShieldType};
use crate::sim::tables::{citlali as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, TargetKind, TargetRef, st, tag, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Citlali;

#[derive(Clone, Default)]
struct State {
    /// The opal fire that burns now, by the frame it began.
    fire_src: i32,
    blades: i32,
    /// Points spent under C6.
    c6: f64,
}

crate::canon_struct!(State { blades, c6 } time { fire_src });

const FIRE_KEY: &str = "opal-fire-state";
const PARTICLE_ICD_KEY: &str = "citlali-particle-icd";
const A1_ICD_KEY: &str = "citlali-a1-ns-icd";
const C4_ICD_KEY: &str = "c4-skull-icd";
const MAX_POINTS: f64 = 100.0;
const C6_MAX: f64 = 40.0;
const ATTACK_HITMARKS: [i32; 3] = [16, 16, 36];
const CHARGE_HITMARK: i32 = 50;
const SKILL_HITMARK: i32 = 20;
const SKILL_LIFE: i32 = 20 * 60;
const STORM_EVERY: i32 = 59;
const BURST_HITMARK: i32 = 118;
const SKULL_HITMARK: i32 = 57;

fn attack_frames() -> [Frames; 3] {
    let f = |hit, all, attack, charge| set(set(normal_cancel(hit, all), Action::Attack, attack), Action::Charge, charge);
    [f(16, 38, 34, 33), f(16, 39, 37, 37), f(36, 52, 49, 50)]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 3;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("citlali");
    ch.state = Box::new(State { fire_src: -1, ..Default::default() });
    Ok(())
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

/// A cryo hit with nightsoul.
fn soul_hit(c: usize, abil: &str, attack_tag: u8, mult: f64) -> AttackInfo {
    let mut ai = hit(c, abil, attack_tag, Element::Cryo, mult);
    ai.additional_tags = vec![tag::NIGHTSOUL];
    ai
}

fn gain(sim: &mut Sim, c: usize, points: f64) {
    sim.change_nightsoul(c, points, MAX_POINTS);
    light(sim, c);
}

/// Opal fire begins at fifty points, or at any number with C6.
fn light(sim: &mut Sim, c: usize) {
    if !sim.blessed(c) || sim.status_active(c, FIRE_KEY) || sim.nightsoul(c) < 50.0 && sim.chars[c].cons < 6 {
        return;
    }
    sim.add_status(c, FIRE_KEY, -1, false);
    let src = sim.f;
    st_of(sim, c).fire_src = src;
    sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| storm(sim, c, src), STORM_EVERY);
    sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| burn(sim, c, src), 6);
}

fn put_out(sim: &mut Sim, c: usize) {
    st_of(sim, c).fire_src = -1;
    sim.delete_mod(c, FIRE_KEY);
}

fn burning(sim: &Sim, c: usize, src: i32) -> bool {
    state(sim, c).fire_src == src && sim.status_active(c, FIRE_KEY)
}

/// Eight points a second.
fn burn(sim: &mut Sim, c: usize, src: i32) {
    if !burning(sim, c, src) {
        return;
    }
    let spent = sim.change_nightsoul(c, -0.8, MAX_POINTS);
    if sim.chars[c].cons >= 6 {
        let s = st_of(sim, c);
        s.c6 = (s.c6 + spent).min(C6_MAX);
    } else if sim.nightsoul(c) < 0.001 {
        put_out(sim, c);
        return;
    }
    sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| burn(sim, c, src), 6);
}

fn storm(sim: &mut Sim, c: usize, src: i32) {
    if !burning(sim, c, src) {
        return;
    }
    let mut ai = soul_hit(c, "Frostfall Storm DMG", tag::ELEMENTAL_ART, t::FROSTFALL[sim.chars[c].talent_skill() as usize]);
    ai.icd_tag = icd::TAG_CITLALI_FROSTFALL_STORM;
    ai.icd_group = icd::GROUP_CITLALI_FROSTFALL_STORM;
    if sim.chars[c].ascension >= 4 {
        ai.flat_dmg = sim.char_stat(c, st::EM) * 0.9;
    }
    let ap = sim.combat.circle_on_target(PLAYER, None, 6.0);
    let c4 = if sim.chars[c].cons >= 4 { cb(c, |sim, _, &c| skull_c4(sim, c)) } else { None };
    sim.queue_attack(ai, ap, 0, 0, vec![c4]);
    sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| storm(sim, c, src), STORM_EVERY);
}

fn skull_c4(sim: &mut Sim, c: usize) {
    if sim.status_active(c, C4_ICD_KEY) {
        return;
    }
    sim.add_status(c, C4_ICD_KEY, 480, true);
    gain(sim, c, 16.0);
    sim.add_energy(c, "citlali-c4", 8.0);
    let mut ai = soul_hit(c, "Spiritvessel Skull DMG (C4)", tag::NONE, 0.0);
    ai.flat_dmg = sim.char_stat(c, st::EM) * 18.0;
    let ap = sim.combat.circle_on_target(sim.primary(), None, 3.5);
    sim.queue_attack(ai, ap, SKULL_HITMARK, SKULL_HITMARK, vec![]);
}

/// A1: melt and freeze bring points and make the enemy weaker to pyro and hydro.
fn a1(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Hit { target: TargetRef::Enemy(e), .. } = *a else { return };
    if !sim.blessed(c) {
        return;
    }
    if !sim.status_active(c, A1_ICD_KEY) {
        sim.add_status(c, A1_ICD_KEY, 480, true);
        gain(sim, c, 16.0);
        if sim.chars[c].cons >= 1 {
            st_of(sim, c).blades += 3;
        }
    }
    let by = if sim.chars[c].cons >= 2 { -0.4 } else { -0.2 };
    sim.enemy_add_resist_mod(e, "citlali-a1-hydro", 720, true, Element::Hydro, by);
    sim.enemy_add_resist_mod(e, "citlali-a1-pyro", 720, true, Element::Pyro, by);
}

/// The skill is out: the blessing, Itzpapa and a touch of cryo on the character.
fn summon(sim: &mut Sim, c: usize) {
    sim.set_cd(c, Action::Skill, 16 * 60);
    let points = sim.nightsoul(c) + 24.0;
    sim.enter_blessing(c, points, SKILL_LIFE);
    light(sim, c);
    sim.self_infusion(Element::Cryo, 25.0, 6);
}

fn add_shield(sim: &mut Sim, c: usize) {
    let lvl = sim.chars[c].talent_skill() as usize;
    let hp = sim.char_stat(c, st::EM) * t::SHIELD_E_M[lvl] + t::SHIELD_FLAT[lvl];
    let src = sim.f;
    sim.add_shield(Shield {
        owner: c,
        target: -1,
        typ: ShieldType::CitlaliSkill,
        name: "Dawnfrost Darkstar (Shield)",
        src,
        ele: Element::Cryo,
        hp,
        em_bonus: lit(0.0),
        expires: src + SKILL_LIFE,
    });
}

impl Kit for Citlali {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        let (cons, ascension) = (sim.chars[c].cons, sim.chars[c].ascension);
        if ascension >= 1 {
            sim.subscribe(Ev::Melt, "citlali-a1-onmelt", c, a1);
            sim.subscribe(Ev::Frozen, "citlali-a1-onfrozen", c, a1);
        }
        if ascension >= 4 {
            sim.subscribe(Ev::NightsoulBurst, "citlali-a4-ns-gain", c, |sim, _, &c| gain(sim, c, 4.0));
        }
        if cons >= 1 {
            // a stellar blade strengthens a hit of the active character
            sim.subscribe(Ev::EnemyHit, "citlali-c1-on-dmg", c, |sim, a, &c| {
                let Args::Hit { atk, .. } = a else { return };
                let by_active = atk.info.actor != c && atk.info.actor == sim.player.active;
                let own = matches!(
                    atk.info.attack_tag,
                    tag::NORMAL | tag::EXTRA | tag::ELEMENTAL_ART | tag::ELEMENTAL_ART_HOLD | tag::ELEMENTAL_BURST | tag::PLUNGE
                );
                if by_active && own && state(sim, c).blades > 0 {
                    atk.info.flat_dmg += sim.char_stat(c, st::EM) * 2.0;
                    st_of(sim, c).blades -= 1;
                }
            });
        }
        if cons >= 2 {
            sim.add_stat_mod(c, Mod::stat_const("citlali-c2-em", -1, Some(st::EM), one_stat(st::EM, 125.0)));
            for i in (0..sim.chars.len()).filter(|&i| i != c) {
                let m = Mod::stat("citlali-c2-em", -1, Some(st::EM), (c, i), |sim, &(c, i)| {
                    let on = sim.player.active == i && (sim.has_shield(ShieldType::CitlaliSkill) || sim.blessed(c));
                    on.then(|| one_stat(st::EM, 250.0))
                });
                sim.add_stat_mod(i, m);
            }
        }
        if cons >= 6 {
            for i in (0..sim.chars.len()).filter(|&i| i != c) {
                let m = Mod::stat("citlali-c6", -1, None, c, |sim, &c| {
                    let mut m = zero_stats();
                    m[st::PYROP] = num(0.015 * state(sim, c).c6);
                    m[st::HYDROP] = m[st::PYROP];
                    Some(m)
                });
                sim.add_mod(i, m.hitlag());
            }
            let m = Mod::attack("citlali-c6", -1, c, |sim, _, _, &c| Some(one_stat(st::DMGP, 0.025 * state(sim, c).c6)));
            sim.add_mod(c, m.hitlag());
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let travel = p.get("travel").copied().unwrap_or(10) as i32;
        let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Cryo, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.8);
        let h = ATTACK_HITMARKS[n];
        sim.queue_attack(ai, ap, h, h + travel, vec![]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let travel = p.get("travel").copied().unwrap_or(10) as i32;
        let ai = hit(c, "Charge Attack", tag::EXTRA, Element::Cryo, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.8);
        sim.queue_char_task(c, (ai, ap, travel), |sim, (ai, ap, travel)| sim.queue_attack(ai.clone(), ap.clone(), 0, *travel, vec![]), CHARGE_HITMARK);
        use Action::*;
        let f = table(56, &[(Attack, 49), (Charge, 52), (Skill, 52), (Burst, 51), (Dash, 45), (Jump, 46), (Swap, 50)]);
        Ok(abil_info(f, 45, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let ai = soul_hit(c, "Obsidian Tzitzimitl DMG", tag::ELEMENTAL_ART, t::SKILL[sim.chars[c].talent_skill() as usize]);
        let particles = cb(c, |sim, a, &c| {
            if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
                sim.add_status(c, PARTICLE_ICD_KEY, 18, false);
                let d = sim.chars[c].particle_delay;
                sim.queue_particle("citlali", 5.0, Element::Cryo, d);
            }
        });
        let ap = sim.combat.circle_on_target(PLAYER, None, 6.0);
        sim.queue_attack(ai, ap, SKILL_HITMARK, SKILL_HITMARK, vec![particles]);
        sim.queue_char_task(c, c, |sim, &c| summon(sim, c), 18);
        sim.queue_char_task(c, c, |sim, &c| add_shield(sim, c), 37);
        if sim.chars[c].cons >= 1 {
            st_of(sim, c).blades = 10;
        }
        if sim.chars[c].cons >= 6 {
            let points = sim.nightsoul(c);
            sim.change_nightsoul(c, -points, MAX_POINTS);
            st_of(sim, c).c6 = points.min(C6_MAX);
        }
        use Action::*;
        let f = table(50, &[(Attack, 42), (Charge, 42), (Burst, 41), (Dash, 49), (Jump, 49), (Swap, 41)]);
        Ok(abil_info(f, 41, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_burst() as usize;
        let mut ice = soul_hit(c, "Ice Storm DMG", tag::ELEMENTAL_BURST, t::ICE_STORM[lvl]);
        ice.durability = 50.0;
        if sim.chars[c].ascension >= 4 {
            ice.flat_dmg = sim.char_stat(c, st::EM) * 12.0;
        }
        sim.consume_energy(c, 8);
        sim.set_cd(c, Action::Burst, 15 * 60);
        sim.queue_char_task(c, c, |sim, &c| gain(sim, c, 24.0), 115);
        let ap = sim.combat.circle_on_target(sim.primary(), None, 6.5);
        sim.queue_attack(ice, ap, BURST_HITMARK, BURST_HITMARK, vec![]);
        // a skull over each of three enemies
        let near = sim.combat.circle_on_target(PLAYER, None, 7.0);
        for e in sim.combat.enemies_within(&near).into_iter().take(3) {
            let mut skull = soul_hit(c, "Spiritvessel Skull DMG", tag::ELEMENTAL_BURST, t::SPIRIT_VESSEL[lvl]);
            skull.icd_tag = icd::TAG_CITLALI_SPIRIT_VESSEL;
            let strike = |sim: &mut Sim, (c, e, ai): &(usize, usize, AttackInfo)| {
                gain(sim, *c, 3.0);
                let ap = sim.combat.circle_on_target(Pos::Target(TargetRef::Enemy(*e)), None, 3.5);
                sim.queue_attack(ai.clone(), ap, 0, 0, vec![]);
            };
            let at = BURST_HITMARK + SKULL_HITMARK + 30 + sim.roll_intn(31) as i32;
            sim.queue_char_task(c, (c, e, skull), strike, at);
        }
        use Action::*;
        let f = table(113, &[(Attack, 112), (Charge, 112), (Skill, 111), (Dash, 112), (Walk, 112), (Swap, 110)]);
        Ok(abil_info(f, 110, AnimState::Burst))
    }

    fn blessing_ends(&self, sim: &mut Sim, c: usize) {
        let s = st_of(sim, c);
        (s.c6, s.blades) = (0.0, 0);
        put_out(sim, c);
        sim.exit_blessing(c);
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        let s = state(sim, c);
        match fields[0].as_str() {
            "stellar-blade" => Ok(Value::Int(s.blades as i64)),
            "opal-fire" => Ok(Value::Bool(sim.status_active(c, FIRE_KEY))),
            "c6-stacks" => Ok(Value::Float(s.c6)),
            "nightsoul" => sim.nightsoul_condition(c, fields),
            _ => Err(format!("invalid character condition: .{}.{}", sim.chars[c].key, fields.join("."))),
        }
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" => 13,
            "yelan-n0" => 3,
            _ => 0,
        }
    }
}
