//! Gaming (pyro, claymore): he dives from his skill for a part of his HP, and the lion of his burst makes the skill ready
//! again each time it comes back to him. Other plunging attacks are not here: in gcsim they need Xianyun.

use std::collections::BTreeMap;

use super::{abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, set, table, PLAYER};
use crate::num::num;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, CbFn, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::health::ROUNDING;
use crate::sim::mods::Mod;
use crate::sim::tables::{gaming as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Gaming;

#[derive(Clone, Default)]
struct State {
    /// How long the lion goes back to him.
    way: i32,
}

crate::canon_struct!(State { way });

const DIVE: &str = "Charmed Cloudstrider";
const DIVE_HITMARK: i32 = 32;
const BURST_KEY: &str = "gaming-q";
const LION_KEY: &str = "gaming-man-chai";
const A1_KEY: &str = "gaming-a1";
const C4_KEY: &str = "gaming-c4";
const PARTICLE_ICD_KEY: &str = "gaming-particle-icd";

const ATTACK_HITMARKS: [i32; 4] = [25, 18, 34, 48];

fn attack_frames() -> [Frames; 4] {
    let f = |hit, all, attack| set(normal_cancel(hit, all), Action::Attack, attack);
    [f(25, 39, 30), f(18, 46, 32), f(34, 86, 79), f(48, 89, 87)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 4;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.body = super::body("gaming");
    ch.state = Box::new(State::default());
    Ok(())
}

fn heal_share(sim: &mut Sim, c: usize, share: f64) {
    let amount = sim.char_max_hp(c) * share;
    sim.heal(c, c, amount);
}

fn healthy(sim: &Sim, c: usize) -> bool {
    sim.hp_ratio(c) >= 0.5 - ROUNDING
}

/// The lion sets out; when it is back and he is on the field, the skill is ready.
fn send_lion(sim: &mut Sim, &c: &usize) {
    if sim.status_active(c, LION_KEY) {
        return;
    }
    let way = sim.kit_state_ref::<State>(c).way;
    sim.add_status(c, LION_KEY, way, false);
    let back = |sim: &mut Sim, &c: &usize| {
        if sim.player.active == c {
            sim.reset_action_cooldown(c, Action::Skill);
            sim.delete_mod(c, LION_KEY);
            if sim.chars[c].cons >= 1 {
                heal_share(sim, c, 0.15);
            }
        }
    };
    sim.add_task(c, back, way);
}

/// A1: after a dive he heals himself five times a second for a while.
fn a1(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, A1_KEY) {
        sim.add_status(c, A1_KEY, 48, true);
        sim.queue_char_task(c, c, amity, 12);
    }
}

fn amity(sim: &mut Sim, &c: &usize) {
    if sim.status_active(c, A1_KEY) {
        heal_share(sim, c, 0.015);
        sim.queue_char_task(c, c, amity, 12);
    }
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 180, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("gaming", 2.0, Element::Pyro, d);
    }
}

fn c4(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, C4_KEY) {
        sim.add_status(c, C4_KEY, 12, true);
        sim.add_energy(c, C4_KEY, 2.0);
    }
}

/// The dive takes 15 % of his HP and never leaves less than 10 %.
fn pay(sim: &mut Sim, &c: &usize) {
    if sim.status_active(c, BURST_KEY) && sim.hp_above(c, 0.5) {
        send_lion(sim, &c);
    }
    if sim.hp_above(c, 0.1) {
        let share = (sim.hp_ratio(c) - 0.1).min(num(0.15));
        sim.drain(c, share);
    }
}

fn dive(sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
    if sim.player.last_action.typ != Action::Skill {
        return Err("he can only plunge after his skill".into());
    }
    sim.kit_state::<State>(c).way = p.get("man_chai_delay").copied().filter(|&d| d > 0).unwrap_or(92) as i32;
    let mut ai = hit(c, DIVE, tag::PLUNGE, Element::Pyro, t::SKILL[sim.chars[c].talent_skill() as usize]);
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = 150.0;
    ai.ignore_infusion = true;
    let ap = sim.circle_on_player(None, if sim.chars[c].cons >= 6 { 6.0 } else { 4.0 });
    let with = |on: bool, f: Option<CbFn>| f.filter(|_| on);
    let cbs = vec![
        cb(c, particles),
        with(sim.chars[c].ascension >= 1, cb(c, a1)),
        with(sim.chars[c].cons >= 4, cb(c, c4)),
    ];
    sim.queue_attack(ai, ap, DIVE_HITMARK, DIVE_HITMARK, cbs);
    sim.add_task(c, pay, DIVE_HITMARK + 1);
    use Action::*;
    let f = table(99, &[(Attack, 52), (Skill, 52), (Burst, 52), (Dash, DIVE_HITMARK), (Walk, 74), (Swap, 69)]);
    Ok(abil_info(f, DIVE_HITMARK, AnimState::PlungeAttack))
}

impl Kit for Gaming {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension >= 4 {
            let m = Mod::stat("gaming-a4-heal-bonus", -1, Some(st::HEAL), c, |sim, &c| (!healthy(sim, c)).then(|| one_stat(st::HEAL, 0.2)));
            sim.add_mod(c, m);
            let m = Mod::attack("gaming-a4-dmg-bonus", -1, c, |sim, a, _, &c| {
                (a.info.abil == DIVE && healthy(sim, c)).then(|| one_stat(st::DMGP, 0.2))
            });
            sim.add_mod(c, m);
        }
        if sim.chars[c].cons >= 2 {
            sim.subscribe(Ev::Heal, "gaming-c2-on-heal", c, |sim, a, &c| {
                let Args::Heal { to, healed, gained, .. } = *a else { return };
                if to == c && healed - gained > ROUNDING {
                    sim.add_mod(c, Mod::stat_const("gaming-c2", 300, Some(st::ATKP), one_stat(st::ATKP, 0.2)).hitlag());
                }
            });
        }
        if sim.chars[c].cons >= 6 {
            let m = Mod::attack("gaming-c6", -1, (), |_, a, _, _| {
                (a.info.abil == DIVE).then(|| {
                    let mut m = zero_stats();
                    m[st::CR] = num(0.2);
                    m[st::CD] = num(0.4);
                    m
                })
            });
            sim.add_mod(c, m);
        }
        sim.subscribe(Ev::CharacterSwap, "gaming-exit", c, |sim, a, &c| {
            if matches!(a, Args::Swap { prev, .. } if *prev == c) {
                sim.delete_mod(c, BURST_KEY);
            }
        });
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let mut ai = melee_hit(c, n, StrikeType::Blunt, t::ATTACK[n][sim.chars[c].talent_attack() as usize], [0.10, 0.09, 0.12, 0.12][n]);
        ai.poise_dmg = [112.133003, 105.698997, 142.608002, 171.095001][n];
        let ap = match n {
            0 => sim.circle_on_player(Some(pt(0.0, 1.0)), 2.0),
            1 => sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, 1.0)), 2.0, 270.0),
            2 => sim.box_on_player(Some(pt(0.0, -1.7)), 2.5, 4.0),
            _ => sim.circle_on_player(Some(pt(0.0, 2.0)), 2.0),
        };
        let h = ATTACK_HITMARKS[n];
        sim.queue_attack(ai, ap, h, h, vec![]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn low_plunge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        dive(sim, c, p)
    }

    fn high_plunge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        dive(sim, c, p)
    }

    /// Only the leap: the hit is the plunge after it.
    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.set_cd_with_delay(c, Action::Skill, 360, 4);
        use Action::*;
        let f = table(64, &[(LowPlunge, 23), (HighPlunge, 23), (Jump, 63), (Walk, 62), (Swap, 63)]);
        Ok(abil_info(f, 23, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        sim.kit_state::<State>(c).way = p.get("man_chai_delay").copied().filter(|&d| d > 0).unwrap_or(100) as i32;
        let begin = |sim: &mut Sim, &c: &usize| {
            sim.add_status(c, BURST_KEY, 720, true);
            heal_share(sim, c, 0.3);
        };
        sim.add_task(c, begin, 36);
        sim.add_task(c, send_lion, 61);
        let mut ai = hit(c, "Suanni's Gilded Dance", tag::ELEMENTAL_BURST, Element::Pyro, t::BURST[sim.chars[c].talent_burst() as usize]);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        let ap = sim.circle_on_player(None, 5.0);
        sim.queue_attack(ai, ap, 60, 60, vec![]);
        sim.set_cd(c, Action::Burst, 900);
        sim.consume_energy(c, 7);
        use Action::*;
        let f = table(77, &[(Attack, 63), (Skill, 63), (Dash, 66), (Jump, 65), (Walk, 63)]);
        Ok(abil_info(f, 63, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if matches!(k, "xingqiu-n0" | "yelan-n0") { 18 } else { 0 }
    }
}
