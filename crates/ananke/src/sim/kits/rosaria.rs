//! Rosaria (cryo, spear): she steps behind the enemy, and her burst shares her critical rate with the party.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, queue_own_hit, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, CbFn, cb};
use crate::sim::mods::{Kind, Mod, stat_fn};
use crate::sim::tables::{icd, rosaria as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Rosaria;

/// C4: this skill has yet to give energy.
#[derive(Clone, Default)]
struct State {
    energy: bool,
}

crate::canon_struct!(State { energy });

const PARTICLE_ICD_KEY: &str = "rosaria-particle-icd";
const ATTACK_HITMARKS: [&[i32]; 5] = [&[9], &[13], &[19, 28], &[32], &[26, 40]];

fn attack_frames() -> [Frames; 5] {
    let f = |hit, all, attack| set(normal_cancel(hit, all), Action::Attack, attack);
    [f(9, 24, 19), f(13, 27, 23), f(28, 34, 31), f(32, 52, 44), normal_cancel(40, 66)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 5;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.body = super::body("rosaria");
    ch.state = Box::new(State::default());
    Ok(())
}

/// Critical hits of hers on the field: C1 quickens and strengthens normal attacks, and C4 gives energy once a skill.
fn on_crit(sim: &Sim, c: usize, skill: bool) -> Option<CbFn> {
    if sim.chars[c].cons < 1 {
        return None;
    }
    cb((c, skill), |sim, a, &(c, skill)| {
        if a.target.kind() != TargetKind::Enemy || sim.player.active != c || !sim.crit_proc("rosaria-c1", 1.0) {
            return;
        }
        let m = Mod::attack("rosaria-c1-dmg", 240, (), |_, a, _, _| (a.info.attack_tag == tag::NORMAL).then(|| one_stat(st::DMGP, 0.1)));
        sim.add_mod(c, m.hitlag());
        let m = Mod::stat("rosaria-c1-speed", 240, Some(st::ATKSPD), (), |sim, _| {
            (sim.current_state() == AnimState::NormalAttack).then(|| one_stat(st::ATKSPD, 0.1))
        });
        sim.add_mod(c, m.hitlag());
        if skill && sim.chars[c].cons >= 4 && std::mem::take(&mut sim.kit_state::<State>(c).energy) {
            sim.add_energy(c, "rosaria-c4", 5.0);
        }
    })
}

/// C6: the burst takes physical resistance.
fn c6(sim: &Sim, c: usize) -> Option<CbFn> {
    if sim.chars[c].cons < 6 {
        return None;
    }
    cb((), |sim, a, _| {
        if let TargetRef::Enemy(e) = a.target {
            sim.enemy_add_resist_mod(e, "rosaria-c6", 600, true, Element::Physical, -0.2);
        }
    })
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 36, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("rosaria", 3.0, Element::Cryo, d);
    }
}

/// The lance has landed.
fn lance(sim: &mut Sim, &c: &usize) {
    let l = sim.chars[c].talent_burst() as usize;
    let cbs = vec![on_crit(sim, c, false), c6(sim, c)];
    let mut ai = hit(c, "Rites of Termination (Initial 2)", tag::ELEMENTAL_BURST, Element::Cryo, t::BURST[1][l]);
    ai.hitlag_factor = 0.01;
    let ap = sim.circle_on_player(Some(pt(0.0, 3.0)), 6.0);
    sim.queue_attack(ai, ap, 0, 0, cbs.clone());
    let ai = hit(c, "Rites of Termination (DoT)", tag::ELEMENTAL_BURST, Element::Cryo, t::BURST_DOT[l]);
    let ap = sim.circle_on_player(Some(pt(0.0, 3.0)), 6.5);
    let dur = if sim.chars[c].cons >= 2 { 750 } else { 510 };
    for h in (120..dur).step_by(120) {
        sim.queue_attack(ai.clone(), ap.clone(), 0, h, cbs.clone());
    }
}

impl Kit for Rosaria {
    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let c1 = on_crit(sim, c, false);
        for (i, &h) in ATTACK_HITMARKS[n].iter().enumerate() {
            let at = |y| Some(pt(0.0, y));
            let (ap, halt) = match (n, i) {
                (0 | 1, _) => (sim.combat.circle_on_target_fan(PLAYER, at(0.5), 2.5, 270.0), 0.06),
                (2, _) => (sim.box_on_player(at(0.0), 2.2, 3.6), 0.03 * i as f64),
                (3, _) => (sim.circle_on_player(at(2.0), 2.3), 0.09),
                (_, 0) => (sim.box_on_player(at(0.0), 2.0, 3.0), 0.06),
                _ => (sim.circle_on_player(at(1.5), 2.5), 0.06),
            };
            let strike = if n == 2 { StrikeType::Spear } else { StrikeType::Slash };
            let mut ai = melee_hit(c, n, strike, t::ATTACK[n][i][sim.chars[c].talent_attack() as usize], halt);
            ai.can_be_defense_halted = !matches!((n, i), (2 | 4, 0));
            queue_own_hit(sim, c, ai, ap, h, vec![c1.clone()]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n][ATTACK_HITMARKS[n].len() - 1]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        const HITMARK: i32 = 22;
        let mut ai = hit(c, "Charge", tag::EXTRA, Element::Physical, t::NC[sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_EXTRA_ATTACK;
        ai.icd_group = icd::GROUP_POLE_EXTRA_ATTACK;
        ai.strike_type = StrikeType::Spear;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        ai.is_deployable = true;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.8);
        let c1 = on_crit(sim, c, false);
        sim.queue_attack(ai, ap, HITMARK, HITMARK, vec![c1]);
        use Action::*;
        Ok(abil_info(table(69, &[(Dash, HITMARK), (Jump, HITMARK), (Swap, 66)]), HITMARK, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        const HITMARK: i32 = 24;
        sim.kit_state::<State>(c).energy = true;
        let l = sim.chars[c].talent_skill() as usize;
        let crit = on_crit(sim, c, true);
        let mut ai = hit(c, "Ravaging Confession (Hit 1)", tag::ELEMENTAL_ART, Element::Cryo, t::SKILL[0][l]);
        ai.strike_type = StrikeType::Spear;
        ai.hitlag_halt_frames = 3.6;
        ai.hitlag_factor = 0.01;
        // she steps behind the enemy unless told that she cannot
        let behind = sim.chars[c].ascension >= 1 && p.get("nobehind") != Some(&1);
        let a1 = |sim: &mut Sim, a: &AttackCb<'_>, &c: &usize| {
            if a.target.kind() == TargetKind::Enemy {
                sim.add_mod(c, Mod::stat_const("rosaria-a1", 300, Some(st::CR), one_stat(st::CR, 0.12)).hitlag());
            }
        };
        let ap = sim.box_on_player(Some(pt(0.0, -1.0)), 2.0, 4.0);
        sim.queue_attack(ai, ap, HITMARK, HITMARK, vec![if behind { cb(c, a1) } else { None }, crit.clone()]);
        let mut ai = hit(c, "Ravaging Confession (Hit 2)", tag::ELEMENTAL_ART, Element::Cryo, t::SKILL[1][l]);
        ai.strike_type = StrikeType::Slash;
        ai.hitlag_halt_frames = 5.4;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        let ap = sim.circle_on_player(Some(pt(0.0, 0.5)), 2.8);
        queue_own_hit(sim, c, ai, ap, HITMARK + 14, vec![cb(c, particles), crit]);
        sim.set_cd_with_delay(c, Action::Skill, 360, 23);
        use Action::*;
        Ok(abil_info(table(51, &[(Dash, 38), (Jump, 40), (Swap, 50)]), 38, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Rites of Termination (Initial 1)", tag::ELEMENTAL_BURST, Element::Cryo, t::BURST[0][sim.chars[c].talent_burst() as usize]);
        ai.strike_type = StrikeType::Slash;
        ai.hitlag_halt_frames = 3.6;
        ai.hitlag_factor = 0.01;
        let ap = sim.circle_on_player(Some(pt(0.0, 0.5)), 3.5);
        let cbs = vec![on_crit(sim, c, false), c6(sim, c)];
        sim.queue_attack(ai, ap, 15, 15, cbs);
        sim.queue_char_task(c, c, lance, 56);
        if sim.chars[c].ascension >= 4 {
            let share = (sim.non_extra_stat(c, st::CR) * 0.15).min(0.15);
            for i in (0..sim.chars.len()).filter(|&i| i != c) {
                let amount = stat_fn(share, |_, &v| Some(one_stat(st::CR, v)));
                sim.add_mod(i, Mod::new("rosaria-a4", 600, Kind::Stat { stat: Some(st::CR), extra: true, amount }).hitlag());
            }
        }
        sim.set_cd(c, Action::Burst, 900);
        sim.consume_energy(c, 6);
        use Action::*;
        Ok(abil_info(table(70, &[(Dash, 57), (Jump, 59), (Swap, 69)]), 57, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 10 } else { 0 }
    }
}
