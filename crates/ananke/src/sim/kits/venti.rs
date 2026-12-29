//! Venti (anemo, bow): the Stormeye, which takes one element and hits with it too. With two witches in the party
//! (Hexerei: Secret Rite) his arrows turn into wind while it lasts and prolong it, and a swirl of the character on the field
//! makes that character and the Stormeye stronger. gcsim does not have the Hexerei part: its numbers and rules come from the
//! talent texts and Stellar Optimizer.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, arrow, attack_info, hit, normal_cancel, one_stat, pt, table};
use crate::num::num;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, AttackPattern, CbFn, Pos, Snapshot, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::geom::{Point, offset_point};
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, venti as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Venti;

#[derive(Clone, Default)]
struct State {
    absorbed: Element,
    /// The middle of the Stormeye.
    at: Point,
    /// Stats of the last burst.
    snap: Snapshot,
    /// When the last burst was cast, and when its Stormeye is over.
    cast: i32,
    end: i32,
    /// Times his arrows have prolonged this Stormeye.
    longer: i32,
    /// The skill whose particles have already come.
    paid: i32,
}

crate::canon_struct!(State { absorbed, at, snap, longer } time { cast, paid } until { end });

const ATTACK_HITMARKS: [&[i32]; 6] = [&[17, 27], &[19], &[28], &[15, 28], &[17], &[49]];
/// The Stormeye opens this long after the cast and lasts for 8 seconds.
const OPENS: i32 = 93;
const C6_KEY: &str = "venti-c6-anemo";
const BREEZE_KEY: &str = "venti-c2-breeze";
const RITE_KEY: &str = "venti-secret-rite";

/// A windsunder arrow deals this part of the damage of a common one, by the level of normal attacks.
const WINDSUNDER: [f64; 15] = [1.6, 1.7, 1.8, 1.9, 2.0, 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7, 2.8, 2.9, 3.0];

fn attack_frames() -> [Frames; 6] {
    [normal_cancel(27, 30), normal_cancel(19, 38), normal_cancel(28, 33), normal_cancel(28, 31), normal_cancel(17, 22), normal_cancel(49, 98)]
}

pub fn new(sim: &mut Sim, c: usize, p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 6;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("venti");
    ch.is_hexerei = super::hexerei(p);
    ch.state = Box::new(State { cast: -10_000, end: -1, paid: -1, ..State::default() });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

/// The Stormeye is here, and there are two witches in the party.
fn rite(sim: &Sim, c: usize) -> bool {
    let s = sim.kit_state_ref::<State>(c);
    sim.chars[c].is_hexerei && sim.f >= s.cast + OPENS && sim.f < s.end && sim.hexerei_count() >= 2
}

// --- the Stormeye ---

fn ode(c: usize, abil: &str, ele: Element, icd_tag: u16, mult: f64) -> AttackInfo {
    let mut ai = hit(c, abil, tag::ELEMENTAL_BURST, ele, mult);
    ai.icd_tag = icd_tag;
    ai.icd_group = icd::GROUP_VENTI;
    ai
}

/// C6: enemies hit by the Stormeye resist its element less; the witch hits them harder as well.
fn c6_cb(sim: &Sim, c: usize, ele: Element) -> Option<CbFn> {
    if sim.chars[c].cons < 6 {
        return None;
    }
    cb(ele, |sim, a, &ele| {
        if let TargetRef::Enemy(e) = a.target {
            sim.enemy_add_resist_mod(e, &format!("venti-c6-{}", ele.name()), 600, true, ele, -0.2);
        }
    })
}

fn tick(sim: &mut Sim, &(c, At(cast)): &(usize, At)) {
    let s = sim.kit_state_ref::<State>(c).clone();
    if s.cast != cast || sim.f >= s.end {
        return;
    }
    let mut ai = ode(c, "Wind's Grand Ode", Element::Anemo, icd::TAG_ELEMENTAL_BURST_ANEMO, t::BURST_DOT[sim.chars[c].talent_burst() as usize]);
    if sim.status_active(c, RITE_KEY) {
        ai.mult *= 1.35;
    }
    let ap = sim.combat.circle_on_target(Pos::Point(s.at), None, 4.0);
    let c6 = c6_cb(sim, c, Element::Anemo);
    sim.queue_attack_with_snap(ai, s.snap, ap, 0, vec![c6]);
}

/// Looks for an element to take, from the fourth tick on.
fn look(sim: &mut Sim, &(c, At(cast), left): &(usize, At, i32)) {
    let s = sim.kit_state_ref::<State>(c);
    if left == 0 || s.cast != cast {
        return;
    }
    let near = sim.combat.box_on_target(Pos::Point(s.at), Some(pt(0.0, -1.0)), 2.5, 2.5);
    match sim.absorb_check(&near) {
        Some(e) => {
            st_of(sim, c).absorbed = e;
            absorbed_tick(sim, &(c, At(cast), 0));
        }
        None => sim.add_task((c, At(cast), left - 1), look, 18),
    }
}

/// Fifteen hits of the taken element, three more for every second his arrows add, and none after the end.
fn absorbed_tick(sim: &mut Sim, &(c, At(cast), n): &(usize, At, i32)) {
    let s = sim.kit_state_ref::<State>(c).clone();
    if s.cast != cast || sim.f >= s.end || n >= 15 + 3 * s.longer {
        return;
    }
    let icd_tag = match s.absorbed {
        Element::Pyro => icd::TAG_ELEMENTAL_BURST_PYRO,
        Element::Hydro => icd::TAG_ELEMENTAL_BURST_HYDRO,
        Element::Electro => icd::TAG_ELEMENTAL_BURST_ELECTRO,
        _ => icd::TAG_ELEMENTAL_BURST_CRYO,
    };
    let ai = ode(c, "Wind's Grand Ode (Absorbed)", s.absorbed, icd_tag, t::BURST_ABSORB_DOT[sim.chars[c].talent_burst() as usize]);
    let ap = sim.combat.circle_on_target(Pos::Point(s.at), None, 6.0);
    let c6 = c6_cb(sim, c, s.absorbed);
    sim.queue_attack_with_snap(ai, s.snap, ap, 0, vec![c6]);
    sim.add_task((c, At(cast), n + 1), absorbed_tick, 24);
}

/// A4: energy when the Stormeye is over.
fn a4(sim: &mut Sim, &(c, At(cast)): &(usize, At)) {
    let s = sim.kit_state_ref::<State>(c);
    if s.cast != cast {
        return;
    }
    if sim.f < s.end {
        sim.add_task((c, At(cast)), a4, s.end + 1 - sim.f);
        return;
    }
    let e = s.absorbed;
    sim.add_energy(c, "venti-a4", 15.0);
    for i in 0..sim.chars.len() {
        if e != Element::None && sim.chars[i].element == e {
            sim.add_energy(i, "venti-a4", 15.0);
        }
    }
}

/// C4 of the witch: his skill and burst give the bonus to him and to the character on the field.
fn c4_rite(sim: &mut Sim, c: usize) {
    if sim.chars[c].cons < 4 || !sim.chars[c].is_hexerei {
        return;
    }
    for i in 0..sim.chars.len() {
        let m = Mod::stat("venti-c4", 600, Some(st::ANEMOP), (i, i == c), |sim, &(i, own)| (own || sim.player.active == i).then(|| one_stat(st::ANEMOP, 0.25)));
        sim.add_mod(i, m.hitlag());
    }
}

// --- arrows of the witch ---

/// Wind arrows fly through all the enemies ahead.
fn piercing(sim: &Sim) -> AttackPattern {
    sim.box_on_player(Some(pt(0.0, -0.5)), 1.0, 15.0)
}

fn wind_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        const ICD: &str = "venti-longer-icd";
        if a.target.kind() != TargetKind::Enemy {
            return;
        }
        if rite(sim, c) && sim.kit_state_ref::<State>(c).longer < 2 && !sim.status_active(c, ICD) {
            sim.add_status(c, ICD, 6, false);
            let s = st_of(sim, c);
            s.longer += 1;
            s.end += 60;
            sim.reduce_action_cooldown(c, Action::Burst, -30);
        }
        if sim.chars[c].cons >= 2 && sim.roll("venti-breeze", 0.25) {
            sim.add_status(c, BREEZE_KEY, 900, true);
        }
    })
}

/// Lets an arrow go; whether it is wind is decided now.
fn shoot(sim: &mut Sim, (c, ai, travel): &(usize, AttackInfo, i32)) {
    let (c, travel) = (*c, *travel);
    if !rite(sim, c) {
        let ap = arrow(sim);
        sim.queue_attack(ai.clone(), ap, 0, travel, vec![]);
        return;
    }
    let mut ai = ai.clone();
    ai.element = Element::Anemo;
    ai.icd_tag = icd::TAG_NORMAL_ATTACK;
    ai.mult *= WINDSUNDER[sim.chars[c].talent_attack() as usize];
    let ap = piercing(sim);
    sim.queue_attack(ai.clone(), ap.clone(), 0, travel, vec![wind_cb(c)]);
    const ICD: &str = "venti-c1-icd";
    if sim.chars[c].cons >= 1 && !sim.status_active(c, ICD) {
        sim.add_status(c, ICD, 15, false);
        ai.abil.push_str(" (C1)");
        ai.mult *= 0.2;
        // one application in a second and a half, on its own
        ai.icd_tag = icd::TAG_EXTRA_ATTACK;
        ai.icd_group = icd::GROUP_DURIN_BURST_WHITE;
        for _ in 0..2 {
            sim.queue_attack(ai.clone(), ap.clone(), 0, travel, vec![]);
        }
    }
}

impl Kit for Venti {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        let witch = sim.chars[c].is_hexerei;
        if sim.chars[c].cons >= 4 && !witch {
            sim.subscribe(Ev::ParticleReceived, "venti-c4", c, |sim, _, &c| {
                if sim.player.active == c {
                    sim.add_mod(c, Mod::stat_const("venti-c4", 600, Some(st::ANEMOP), one_stat(st::ANEMOP, 0.25)).hitlag());
                }
            });
        }
        if sim.chars[c].cons >= 6 && witch {
            let m = Mod::attack("venti-c6-crit", -1, (), |sim, _, target, _| match target {
                TargetRef::Enemy(e) if sim.combat.enemies[e].status_active(C6_KEY, sim.f) => Some(one_stat(st::CD, 1.0)),
                _ => None,
            });
            sim.add_mod(c, m);
        }
        if witch && sim.hexerei_count() >= 2 {
            for ev in [Ev::SwirlHydro, Ev::SwirlCryo, Ev::SwirlElectro, Ev::SwirlPyro, Ev::StellarSwirl] {
                sim.subscribe(ev, "venti-secret-rite", c, |sim, a, &c| {
                    let Args::Hit { atk, .. } = a else { return };
                    let who = atk.info.actor;
                    if who == sim.player.active && rite(sim, c) {
                        sim.add_status(c, RITE_KEY, 240, true);
                        sim.add_mod(who, Mod::stat_const("venti-secret-rite-dmg", 240, Some(st::DMGP), one_stat(st::DMGP, 0.5)).hitlag());
                    }
                });
            }
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let travel = p.get("travel").copied().unwrap_or(10) as i32;
        let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Physical, 0.0);
        ai.strike_type = StrikeType::Pierce;
        for (i, &h) in ATTACK_HITMARKS[n].iter().enumerate() {
            ai.mult = num(t::ATTACK[n][i][sim.chars[c].talent_attack() as usize]);
            sim.add_task((c, ai.clone(), travel), shoot, h);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], *ATTACK_HITMARKS[n].last().expect("an arrow"));
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn aimed(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let get = |k, d| p.get(k).copied().unwrap_or(d);
        let l = sim.chars[c].talent_attack() as usize;
        let (mut ai, h, len) = match get("hold", 1) {
            0 => (hit(c, "Aimed Shot", tag::EXTRA, Element::Physical, t::AIM[l]), 15, 23),
            1 => (hit(c, "Fully-Charged Aimed Shot", tag::EXTRA, Element::Anemo, t::FULLAIM[l]), 86, 94),
            h => return Err(format!("invalid hold param supplied, got {h}")),
        };
        ai.icd_tag = icd::TAG_EXTRA_ATTACK;
        ai.icd_group = icd::GROUP_VENTI;
        ai.strike_type = StrikeType::Pierce;
        ai.hit_weak_point = get("weakspot", 0) == 1;
        ai.hitlag_halt_frames = 0.12 * 60.0;
        ai.hitlag_on_headshot_only = true;
        ai.is_deployable = true;
        let travel = get("travel", 10) as i32;
        let ap = arrow(sim);
        sim.queue_attack(ai.clone(), ap.clone(), h, h + travel, vec![]);
        if sim.chars[c].cons >= 1 {
            ai.abil.push_str(" (C1)");
            ai.mult /= 3.0;
            for _ in 0..2 {
                sim.queue_attack(ai.clone(), ap.clone(), h, h + travel, vec![]);
            }
        }
        Ok(abil_info(table(len, &[(Action::Dash, h), (Action::Jump, h)]), h, AnimState::Aim))
    }

    fn high_plunge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        const HITMARK: i32 = 58;
        let last = &sim.player.last_action;
        if !(last.char == c && last.typ == Action::Skill && last.param.get("hold").copied().unwrap_or(0) != 0) {
            return Err("high_plunge should be preceded by hold skill".into());
        }
        let mut ai = hit(c, "High Plunge", tag::PLUNGE, Element::Physical, t::HIGH_PLUNGE[sim.chars[c].talent_attack() as usize]);
        ai.strike_type = StrikeType::Pierce;
        ai.ignore_infusion = true;
        let ap = sim.circle_on_player(None, 3.5);
        sim.queue_attack(ai, ap, HITMARK, HITMARK, vec![]);
        Ok(abil_info(super::abil(HITMARK), HITMARK, AnimState::PlungeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        let l = sim.chars[c].talent_skill() as usize;
        let hold = p.get("hold").copied().unwrap_or(0) != 0;
        let mut ai = if hold {
            hit(c, "Skyward Sonnett (Hold)", tag::ELEMENTAL_ART, Element::Anemo, t::SKILL_HOLD[l])
        } else {
            hit(c, "Skyward Sonnett (Press)", tag::ELEMENTAL_ART, Element::Anemo, t::SKILL_PRESS[l])
        };
        ai.strike_type = StrikeType::Pierce;
        ai.durability = 50.0;
        if !hold && sim.status_active(c, BREEZE_KEY) {
            sim.delete_mod(c, BREEZE_KEY);
            ai.mult *= 3.0;
        }
        c4_rite(sim, c);
        let landed = cb((c, At(sim.f), hold), |sim, a, &(c, At(cast), hold)| {
            let TargetRef::Enemy(e) = a.target else { return };
            if sim.chars[c].cons >= 2 {
                let v = if sim.chars[c].is_hexerei { -0.24 } else { -0.12 };
                sim.enemy_add_resist_mod(e, "venti-c2-anemo", 600, true, Element::Anemo, v);
                sim.enemy_add_resist_mod(e, "venti-c2-phys", 600, true, Element::Physical, v);
            }
            // once for a cast
            if std::mem::replace(&mut st_of(sim, c).paid, cast) != cast {
                let d = sim.chars[c].particle_delay;
                sim.queue_particle("venti", if hold { 4.0 } else { 3.0 }, Element::Anemo, d);
            }
        });
        if hold {
            let ap = sim.combat.circle_on_target(PLAYER, None, 6.0);
            sim.queue_attack(ai, ap, 0, 74, vec![landed]);
            sim.set_cd_with_delay(c, Skill, 900, 34);
            return Ok(abil_info(table(289, &[(HighPlunge, 116)]), 116, AnimState::Skill));
        }
        let ap = sim.combat.circle_on_target(sim.primary(), None, 3.0);
        sim.queue_attack(ai, ap, 0, 51, vec![landed]);
        sim.set_cd_with_delay(c, Skill, 360, 21);
        Ok(abil_info(table(98, &[(Attack, 22), (Aim, 22), (Skill, 22), (Burst, 22), (Dash, 22), (Jump, 22)]), 22, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let f = sim.f;
        let at = offset_point(sim.combat.player.pos(), pt(0.0, 5.0), sim.combat.player.direction);
        let s = st_of(sim, c);
        *s = State { at, cast: f, end: f + OPENS + 480, paid: s.paid, ..State::default() };
        let open = |sim: &mut Sim, &c: &usize| {
            let mut ai = ode(c, "Wind's Grand Ode", Element::Anemo, icd::TAG_ELEMENTAL_BURST_ANEMO, 0.0);
            let snap = sim.snapshot(c, &mut ai);
            st_of(sim, c).snap = snap;
            if sim.chars[c].is_hexerei && sim.chars[c].cons >= 2 {
                sim.add_status(c, BREEZE_KEY, 900, true);
                sim.reset_action_cooldown(c, Action::Skill);
            }
            c4_rite(sim, c);
        };
        sim.add_task(c, open, 104);
        // twenty hits, and five more if his arrows prolong it for two seconds
        for i in 0..25 {
            sim.add_task((c, At(f)), tick, 106 + 24 * i);
        }
        sim.add_task((c, At(f), 21), look, 178);
        if sim.chars[c].ascension >= 4 {
            sim.add_task((c, At(f)), a4, 574);
        }
        sim.set_cd_with_delay(c, Action::Burst, 900, 81);
        sim.consume_energy(c, 84);
        Ok(abil_info(table(95, &[(Action::Jump, 94), (Action::Swap, 93)]), 93, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 9 } else { 0 }
    }
}
