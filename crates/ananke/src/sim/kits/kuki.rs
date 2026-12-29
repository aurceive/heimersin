//! Kuki Shinobu (electro, sword): for some of her HP she puts a ring around the active character that strikes and
//! heals; her burst strikes longer when her HP is low.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, set, table};
use crate::num::{Num, lit, pick_lt};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{CbFn, Pos, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, kuki as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Kuki;

#[derive(Clone)]
struct State {
    ring_src: i32,
}

crate::canon_struct!(State {} time { ring_src });

const RING_KEY: &str = "kuki-e";
const PARTICLE_ICD_KEY: &str = "kuki-particle-icd";
const C4_ICD_KEY: &str = "kuki-c4-icd";
const C6_ICD_KEY: &str = "kuki-c6-icd";
/// The skill does not take her HP below this share.
const DRAIN_FLOOR: f64 = 0.2;
const RING_TICK: i32 = 90;
const ATTACK_HITMARKS: [i32; 4] = [12, 13, 13, 23];
const ATTACK_HALT: [f64; 4] = [0.03, 0.03, 0.06, 0.1];

fn attack_frames() -> [Frames; 4] {
    let f = |hit, all, attack| set(normal_cancel(hit, all), Action::Attack, attack);
    [f(12, 23, 19), f(13, 27, 17), f(13, 50, 42), normal_cancel(23, 57)]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 4;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.body = super::body("kukishinobu");
    ch.state = Box::new(State { ring_src: -1 });
    Ok(())
}

fn particle_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 12, false);
        if sim.roll("kuki-particle", 0.45) {
            let d = sim.chars[c].particle_delay;
            sim.queue_particle("kuki", 1.0, Element::Electro, d);
        }
    })
}

/// `share` of her mastery that A4 adds to the ring.
fn a4(sim: &Sim, c: usize, share: f64) -> Num {
    if sim.chars[c].ascension >= 4 { sim.char_stat(c, st::EM) * share } else { lit(0.0) }
}

fn ring_tick(sim: &mut Sim, c: usize, src: i32) {
    if sim.kit_state::<State>(c).ring_src != src {
        return;
    }
    let lvl = sim.chars[c].talent_skill() as usize;
    let mut ai = hit(c, "Grass Ring of Sanctification", tag::ELEMENTAL_ART, Element::Electro, t::SKILLDOT[lvl]);
    ai.icd_tag = icd::TAG_ELEMENTAL_ART;
    ai.flat_dmg = a4(sim, c, 0.25);
    let ap = sim.combat.circle_on_target(PLAYER, None, 4.0);
    sim.queue_attack(ai, ap, 2, 2, vec![particle_cb(c)]);
    let amount = t::SKILLHEALPP[lvl] * sim.char_max_hp(c) + t::SKILLHEALFLAT[lvl] + a4(sim, c, 0.75);
    sim.heal(c, sim.player.active, amount);
    if sim.status_duration(RING_KEY) > 0 {
        sim.add_task((c, At(src)), |sim, &(c, At(src))| ring_tick(sim, c, src), RING_TICK);
    }
}

/// C4: once in five seconds an attack of the character under the ring calls a strike.
fn c4(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Damage { target, atk, .. } = a else { return };
    if sim.status_active(c, C4_ICD_KEY)
        || !matches!(atk.info.attack_tag, tag::NORMAL | tag::EXTRA | tag::PLUNGE)
        || atk.info.actor != sim.player.active
        || sim.status_duration(RING_KEY) == 0
    {
        return;
    }
    sim.add_status(c, C4_ICD_KEY, 300, true);
    let mut ai = hit(c, "Thundergrass Mark (C4)", tag::ELEMENTAL_ART, Element::Electro, 0.0);
    ai.flat_dmg = sim.char_max_hp(c) * 0.097;
    let ap = sim.combat.circle_on_target(Pos::Target(*target), None, 2.0);
    sim.queue_attack(ai, ap, 5, 5, vec![particle_cb(c)]);
}

impl Kit for Kuki {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        let cons = sim.chars[c].cons;
        if sim.chars[c].ascension >= 1 {
            // a pick and not `if`: the bonus does not change the course of the fight by itself
            let bonus = |sim: &Sim, &c: &usize| Some(one_stat(st::HEAL, pick_lt(lit(0.5), sim.hp_ratio(c), lit(0.0), lit(0.15))));
            sim.add_mod(c, Mod::stat("kuki-a1", -1, Some(st::HEAL), c, bonus));
        }
        if cons >= 4 {
            sim.subscribe(Ev::EnemyDamage, "kuki-c4", c, c4);
        }
        if cons >= 6 {
            sim.subscribe(Ev::PlayerHpDrain, "kuki-c6", c, |sim, a, &c| {
                if matches!(a, Args::Drain { share, .. } if **share <= 0.0) || sim.status_active(c, C6_ICD_KEY) || sim.hp_above(c, 0.25) {
                    return;
                }
                if sim.hp_ratio(c) <= 0.0 {
                    sim.chars[c].hp_ratio = 1.0 / sim.char_max_hp(c);
                }
                sim.add_status(c, C6_ICD_KEY, 3600, false);
                sim.add_mod(c, Mod::stat_const("kuki-c6", 900, Some(st::EM), one_stat(st::EM, 150.0)).hitlag());
            });
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let ai = melee_hit(c, n, StrikeType::Slash, t::AUTO[n][sim.chars[c].talent_attack() as usize], ATTACK_HALT[n]);
        let ap = match n {
            0 => sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 1.0)), 1.5),
            1 => sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.6)), 1.5),
            2 => sim.combat.box_on_target(PLAYER, Some(pt(0.0, -0.2)), 6.0, 3.3),
            _ => sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 1.2)), 2.2),
        };
        sim.queue_attack(ai, ap, ATTACK_HITMARKS[n], ATTACK_HITMARKS[n], vec![]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_attack() as usize;
        for (i, hitmark) in [14, 25].into_iter().enumerate() {
            let mut ai = hit(c, format!("Charge {i}"), tag::EXTRA, Element::Physical, t::CHARGE[i][lvl]);
            ai.icd_tag = icd::TAG_NORMAL_ATTACK;
            ai.strike_type = StrikeType::Slash;
            ai.hitlag_factor = 0.01;
            if i == 1 {
                ai.hitlag_halt_frames = 6.0;
                ai.can_be_defense_halted = true;
            }
            let ap = sim.combat.circle_on_target(PLAYER, None, 2.8);
            sim.queue_attack(ai, ap, hitmark, hitmark, vec![]);
        }
        use Action::*;
        Ok(abil_info(table(35, &[(Dash, 31), (Jump, 31), (Swap, 29)]), 25, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let hp = sim.hp_ratio(c);
        // at the floor nothing is left to take: the margin is for rounding
        if hp > DRAIN_FLOOR + 1e-9 {
            sim.drain(c, (0.3 * hp).min(hp - DRAIN_FLOOR));
        }
        let mut ai = hit(c, "Sanctifying Ring", tag::ELEMENTAL_ART, Element::Electro, t::SKILL[sim.chars[c].talent_skill() as usize]);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 30.0;
        ai.flat_dmg = sim.char_stat(c, st::EM) * 0.25;
        let ap = sim.combat.circle_on_target(PLAYER, None, 4.0);
        sim.queue_attack(ai, ap, 11, 11, vec![]);
        sim.add_task(
            c,
            |sim, &c| {
                let (src, dur) = (sim.f, if sim.chars[c].cons >= 2 { 900 } else { 720 });
                sim.add_global_status(RING_KEY, dur);
                sim.kit_state::<State>(c).ring_src = src;
                sim.add_task((c, At(src)), |sim, &(c, At(src))| ring_tick(sim, c, src), RING_TICK);
            },
            23,
        );
        sim.set_cd_with_delay(c, Action::Skill, 15 * 60, 7);
        use Action::*;
        Ok(abil_info(table(52, &[(Attack, 50), (Dash, 12), (Jump, 11), (Swap, 50)]), 11, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Gyoei Narukami Kariyama Rite", tag::ELEMENTAL_BURST, Element::Electro, 0.0);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        ai.flat_dmg = sim.char_max_hp(c) * t::BURST[sim.chars[c].talent_burst() as usize];
        let snap = sim.snapshot(c, &mut ai);
        let strikes = if !sim.hp_above(c, 0.5) { 12 } else { 7 };
        let r = if sim.chars[c].cons >= 1 { 6.0 } else { 4.0 };
        for i in 0..strikes {
            let ap = sim.combat.circle_on_target(sim.primary(), None, r);
            sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap, 50 + 17 * i, vec![]);
        }
        sim.consume_energy(c, 4);
        sim.set_cd(c, Action::Burst, 900);
        use Action::*;
        Ok(abil_info(table(63, &[(Attack, 62), (Skill, 62), (Swap, 62)]), 62, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 15 } else { 0 }
    }
}
