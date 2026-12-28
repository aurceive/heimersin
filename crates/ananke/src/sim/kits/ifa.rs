//! Ifa (anemo, catalyst): he shoots and heals from the air, and the nightsoul points of the whole party strengthen
//! swirl, electro-charged and their lunar and stellar kin.

use std::collections::BTreeMap;

use super::{abil_info, atk_spd_adjust, attack_info, hit, normal_cancel, one_stat, set, table};
use crate::num::{Real, num};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackCb, AttackInfo, CbFn, cb};
use crate::sim::combat::{AttackPattern, Pos};
use crate::sim::data::At;
use crate::sim::event::Ev;
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, ifa as t};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Ifa;

#[derive(Clone)]
struct State {
    /// The blessing still owes particles.
    particles: bool,
    blessing: i32,
    /// When stamina was last spent before the flight: in the air it does not matter.
    stam_use: i32,
}

crate::canon_struct!(State { particles } time { blessing, stam_use });

const PLUNGE_KEY: &str = "ifa-plunge-available";
const TAP_HEAL_ICD_KEY: &str = "tonicshot-tap-healing-icd";
const HOLD_HEAL_ICD_KEY: &str = "tonicshot-hold-healing-icd";
const C1_ICD_KEY: &str = "ifa-c1-energy-icd";

const NEVER: i32 = i32::MIN / 2;
const MAX_POINTS: f64 = 80.0;
const ATTACK_HITMARKS: [i32; 3] = [10, 13, 42];
const TAP_EVERY: i32 = 54;
const HOLD_EVERY: i32 = 42;
const C6_MORE: i32 = 11;
const FLIGHT_PLUNGE_HITMARK: i32 = 39;
const PLUNGE_HITMARK: i32 = 38;
const MARKS_MAX: usize = 4;

fn attack_frames() -> [Frames; 3] {
    use Action::*;
    let with = |f, l: &[(Action, i32)]| l.iter().fold(f, |f, &(a, n)| set(f, a, n));
    [
        with(normal_cancel(10, 27), &[(Attack, 15), (Charge, 18)]),
        with(normal_cancel(13, 31), &[(Attack, 20), (Charge, 19)]),
        with(normal_cancel(42, 90), &[(Walk, 88), (Charge, 81)]),
    ]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 3;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("ifa");
    ch.state = Box::new(State { particles: false, blessing: NEVER, stam_use: 0 });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

// --- the blessing ---

fn points_with_time(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    if st_of(sim, c).blessing == src {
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
    sim.player.swap_cd = 37;
    sim.exit_blessing(c);
    sim.clear_nightsoul(c);
    st_of(sim, c).blessing = NEVER;
    sim.set_cd(c, Action::Skill, 450);
    sim.chars[c].normal_counter = 0;
    sim.player.last_stam_use = st_of(sim, c).stam_use;
    sim.add_status(c, PLUNGE_KEY, 26, true);
}

/// A1: how much of the points of the whole party counts.
fn bonus_points(sim: &Sim, c: usize) -> f64 {
    let all: f64 = (0..sim.chars.len()).map(|i| sim.nightsoul(i)).sum();
    if sim.chars[c].cons >= 2 { (all + (all - 60.0).max(0.0) * 3.0).min(200.0) } else { all.min(150.0) }
}

// --- the shots from the air ---

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && std::mem::take(&mut st_of(sim, c).particles) {
        let n = if sim.roll("ifa-particles", 0.3) { 5.0 } else { 4.0 };
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("ifa", n, Element::Anemo, d);
    }
}

fn heal(sim: &mut Sim, _: &AttackCb<'_>, &(c, hold): &(usize, bool)) {
    let key = if hold { HOLD_HEAL_ICD_KEY } else { TAP_HEAL_ICD_KEY };
    if sim.status_active(c, key) {
        return;
    }
    sim.add_status(c, key, 6, true);
    let lvl = sim.chars[c].talent_skill() as usize;
    let amount = sim.char_stat(c, st::EM) * t::SKILL_HEAL[lvl] + t::SKILL_HEAL_FLAT[lvl];
    for to in 0..sim.chars.len() {
        sim.heal(c, to, amount);
    }
}

fn c1(sim: &mut Sim, _: &AttackCb<'_>, &c: &usize) {
    if sim.chars[c].cons >= 1 && !sim.status_active(c, C1_ICD_KEY) {
        sim.add_energy(c, "ifa-c1-energy", 6.0);
        sim.add_status(c, C1_ICD_KEY, 480, true);
    }
}

/// Queues a shot that only flies out while the blessing lasts.
fn queue_shot(sim: &mut Sim, c: usize, abil: &str, mult: f64, delay: i32, travel: i32, cbs: Vec<Option<CbFn>>) {
    let mut ai = hit(c, abil, tag::NORMAL, Element::Anemo, mult);
    ai.additional_tags = vec![tag::NIGHTSOUL];
    ai.icd_tag = icd::TAG_IFA_SKILL;
    ai.icd_group = icd::GROUP_IFA_SKILL_HIT;
    let ap = sim.combat.circle_on_target(sim.primary(), None, 3.0);
    let shoot = |sim: &mut Sim, (c, ai, ap, travel, cbs): &(usize, AttackInfo, AttackPattern, i32, Vec<Option<CbFn>>)| {
        if sim.blessed(*c) {
            sim.queue_attack(ai.clone(), ap.clone(), *travel, *travel, cbs.clone());
        }
    };
    sim.queue_char_task(c, (c, ai, ap, travel, cbs), shoot, delay);
}

fn shot(sim: &mut Sim, c: usize, p: &Params, hold: bool) -> ActionInfo {
    let travel = p.get("travel").copied().unwrap_or(0) as i32;
    let cbs = vec![cb(c, particles), cb((c, hold), heal), cb(c, c1)];
    let mult = t::SKILL_DMG[sim.chars[c].talent_skill() as usize];
    queue_shot(sim, c, "Tonic Shot", mult, if hold { 1 } else { 3 }, travel, cbs);
    let mut f = if hold { set(normal_cancel(0, HOLD_EVERY), Action::Attack, TAP_EVERY) } else { set(normal_cancel(0, TAP_EVERY), Action::Charge, HOLD_EVERY) };
    let mut len = TAP_EVERY;
    if hold && sim.chars[c].cons >= 6 && sim.roll("ifa-c6", 0.5) {
        queue_shot(sim, c, "Tonic Shot C6", 1.2, C6_MORE + 1, 0, vec![]);
        f = f.map(|x| x + C6_MORE);
        len += C6_MORE;
    }
    let spd = sim.char_stat(c, st::ATKSPD).pin();
    ActionInfo::new((f, spd), |_, a, (f, spd)| atk_spd_adjust(f[a as usize], *spd), len, 0, AnimState::NormalAttack)
}

fn plunge_hits(sim: &mut Sim, c: usize, p: &Params, h: i32, flying: bool) {
    let lvl = sim.chars[c].talent_attack() as usize;
    let tags = if flying { vec![tag::NIGHTSOUL] } else { vec![] };
    if p.get("collision").copied().unwrap_or(0) > 0 {
        let mut ai = hit(c, "Plunge Collision", tag::PLUNGE, Element::Anemo, t::COLLISION[lvl]);
        ai.durability = 0.0;
        ai.additional_tags = tags.clone();
        let ap = sim.circle_on_player(None, 1.5);
        sim.queue_attack(ai, ap, PLUNGE_HITMARK - 6, PLUNGE_HITMARK - 6, vec![]);
    }
    let mut ai = hit(c, "Low Plunge Attack", tag::PLUNGE, Element::Anemo, t::PLUNGE_LOW[lvl]);
    ai.additional_tags = tags;
    let ap = sim.circle_on_player(None, 3.0);
    sim.queue_attack(ai, ap, h, h, vec![]);
}

/// The marks of the burst burst with the element that is on the enemy.
fn marks(sim: &mut Sim, (c, ap): &(usize, AttackPattern)) {
    for e in sim.combat.enemies_within(ap).into_iter().take(MARKS_MAX) {
        let target = TargetRef::Enemy(e);
        let Some(ele) = [Element::Pyro, Element::Hydro, Element::Electro, Element::Cryo].into_iter().find(|&x| sim.aura_contains(target, x)) else { continue };
        let mut ai = hit(*c, "Sedation Mark", tag::ELEMENTAL_BURST, ele, t::BURST_MARK[sim.chars[*c].talent_burst() as usize]);
        ai.additional_tags = vec![tag::NIGHTSOUL];
        ai.icd_tag = icd::TAG_IFA_SEDATION_MARK;
        ai.icd_group = icd::GROUP_IFA_SEDATION_MARK;
        let ap = sim.combat.circle_on_target(Pos::Target(target), None, 2.5);
        sim.queue_attack(ai, ap, 38, 38, vec![]);
    }
}

impl Kit for Ifa {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension >= 1 {
            for i in 0..sim.chars.len() {
                let m = Mod::react("ifa-a1", -1, c, |sim, ai, &c| {
                    let k = match ai.attack_tag {
                        tag::SWIRL_PYRO | tag::SWIRL_HYDRO | tag::SWIRL_ELECTRO | tag::SWIRL_CRYO | tag::EC => 0.015,
                        tag::REACTION_LUNAR_CHARGE | tag::DIRECT_LUNAR_CHARGED | tag::REACTION_STELLAR_SWIRL | tag::DIRECT_STELLAR_SWIRL => 0.002,
                        _ => return num(0.0),
                    };
                    num(if sim.blessed(c) { k * bonus_points(sim, c) } else { 0.0 })
                });
                sim.add_mod(i, m);
            }
        }
        if sim.chars[c].ascension >= 4 {
            sim.subscribe(Ev::NightsoulBurst, "ifa-a4", c, |sim, _, &c| {
                sim.add_mod(c, Mod::stat_const("ifa-a4", 600, Some(st::EM), one_stat(st::EM, 80.0)).hitlag());
            });
        }
        Ok(())
    }

    fn action_stam(&self, sim: &Sim, c: usize, a: Action, _p: &Params) -> f64 {
        if sim.blessed(c) { 0.0 } else { sim.default_action_stam(c, a) }
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if a == Action::Swap && sim.nightsoul(c) > 0.0 {
            return (false, Failure::SwapCd);
        }
        sim.default_action_ready(c, a, p)
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if sim.blessed(c) {
            return Ok(shot(sim, c, p, false));
        }
        let n = sim.chars[c].normal_counter as usize;
        let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Anemo, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        let ap = sim.combat.circle_on_target(sim.primary(), None, 0.7);
        super::queue_own_hit(sim, c, ai, ap, ATTACK_HITMARKS[n] + p.get("travel").copied().unwrap_or(0) as i32, vec![]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if sim.blessed(c) {
            return Ok(shot(sim, c, p, true));
        }
        const HITMARK: i32 = 45;
        let ai = hit(c, "Charge Attack", tag::EXTRA, Element::Anemo, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        let at = sim.combat.base(sim.combat.primary_target()).map(|t| t.pos()).unwrap_or_default();
        let ap = sim.combat.circle_on_target(Pos::Point(at), None, 1.5);
        let h = HITMARK + p.get("travel").copied().unwrap_or(0) as i32;
        sim.queue_attack(ai, ap, h, h, vec![]);
        use Action::*;
        Ok(abil_info(table(86, &[(Attack, 64), (Charge, 64), (Skill, 64), (Burst, 64), (Dash, HITMARK), (Jump, HITMARK), (Swap, 62)]), HITMARK, AnimState::ChargeAttack))
    }

    fn dash(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if !sim.blessed(c) {
            return Ok(sim.default_dash(c, p));
        }
        spend(sim, c, 13.5);
        sim.apply_dash_cd();
        use Action::*;
        Ok(abil_info(table(23, &[(Attack, 17), (Burst, 15), (Skill, 9)]), 9, AnimState::Dash))
    }

    fn jump(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if sim.blessed(c) {
            return Err("ifa jump in nightsoul blessing not implemented".into());
        }
        sim.default_jump(c, p)
    }

    /// Only from the air, right after the blessing.
    fn low_plunge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if !sim.status_active(c, PLUNGE_KEY) {
            return Err("only plunge after skill ends".into());
        }
        sim.delete_mod(c, PLUNGE_KEY);
        plunge_hits(sim, c, p, PLUNGE_HITMARK, false);
        use Action::*;
        let f = table(71, &[(Attack, 50), (Charge, 50), (Skill, PLUNGE_HITMARK), (Burst, 50), (Dash, 42), (Walk, 69), (Swap, 57)]);
        Ok(abil_info(f, PLUNGE_HITMARK, AnimState::PlungeAttack))
    }

    /// In the air: down, or with a plunge when held.
    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        if !sim.blessed(c) {
            let src = sim.f;
            sim.enter_blessing(c, MAX_POINTS, -1);
            let stam_use = sim.player.last_stam_use;
            *st_of(sim, c) = State { particles: true, blessing: src, stam_use };
            sim.add_task((c, At(src)), points_with_time, 4);
            let len = 589 + 42;
            return Ok(abil_info(table(len, &[(Attack, 31), (Charge, 28), (Skill, 17), (Burst, 5), (Dash, 28)]), 5, AnimState::Skill));
        }
        if p.get("hold") != Some(&1) {
            exit(sim, c);
            let f = table(44, &[(Attack, 43), (Burst, 42), (Jump, 43), (Walk, 41), (Swap, 42), (LowPlunge, 6)]);
            return Ok(abil_info(f, 6, AnimState::Skill));
        }
        sim.delete_mod(c, PLUNGE_KEY);
        plunge_hits(sim, c, p, FLIGHT_PLUNGE_HITMARK, true);
        let land = |sim: &mut Sim, &c: &usize| {
            exit(sim, c);
            sim.delete_mod(c, PLUNGE_KEY);
            sim.player.swap_cd = 0;
        };
        sim.add_task(c, land, FLIGHT_PLUNGE_HITMARK);
        let f = table(69, &[(Attack, 50), (Charge, 49), (Skill, FLIGHT_PLUNGE_HITMARK), (Burst, 49), (Dash, 44), (Jump, 58), (Swap, 55)]);
        Ok(abil_info(f, 44, AnimState::PlungeAttack))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        const HITMARK: i32 = 41;
        let mut ai = hit(c, "Compound Sedation Field", tag::ELEMENTAL_BURST, Element::Anemo, t::BURST_DMG[sim.chars[c].talent_burst() as usize]);
        ai.additional_tags = vec![tag::NIGHTSOUL];
        let ap = sim.combat.circle_on_target(sim.primary(), None, 6.0);
        sim.add_task((c, ap.clone()), marks, HITMARK);
        sim.queue_attack(ai, ap, HITMARK, HITMARK, vec![]);
        if sim.chars[c].cons >= 4 {
            sim.add_mod(c, Mod::stat_const("ifa-c4", 900, Some(st::EM), one_stat(st::EM, 100.0)).hitlag());
        }
        sim.set_cd(c, Action::Burst, 900);
        sim.consume_energy(c, 4);
        let frames = |sim: &Sim, a: Action, &c: &usize| {
            use Action::*;
            let f = if sim.blessed(c) {
                table(79, &[(Attack, 67), (Charge, 68), (Skill, 68), (Dash, 64)])
            } else {
                table(95, &[(Attack, 79), (Charge, 79), (Skill, 79), (Dash, 78), (Jump, 79), (Swap, 76)])
            };
            f[a as usize]
        };
        Ok(ActionInfo::new(c, frames, 95, 64, AnimState::Burst))
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        match fields[0].as_str() {
            "nightsoul" => sim.nightsoul_condition(c, fields),
            f => Err(format!("invalid character condition: .ifa.{f}")),
        }
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" => 7,
            "yelan-n0" => 4,
            _ => 0,
        }
    }
}
