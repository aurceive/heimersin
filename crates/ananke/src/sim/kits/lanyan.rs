//! Lan Yan (anemo, catalyst): she leaps at the enemy for a shield and throws rings that take an element from them.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, normal_cancel, one_stat, pt, set, table};
use crate::num::{Num, num};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, Pos, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::shield::{Shield, ShieldType};
use crate::sim::tables::{icd, lanyan as t};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct LanYan;

#[derive(Clone)]
struct State {
    /// What the leap took from the enemy; anemo if nothing.
    element: Element,
    /// This skill has already found an enemy, and has already brought particles.
    leapt: bool,
    particles: bool,
}

crate::canon_struct!(State { element, leapt, particles });

const LEAP_KEY: &str = "leap-back";
const C2_ICD_KEY: &str = "lanyan-c2-icd";

const ATTACK_HITMARKS: [&[i32]; 4] = [&[11], &[17, 37], &[15, 21], &[40]];
const ATTACK_READY: [i32; 4] = [11, 30, 21, 40];

fn attack_frames() -> [Frames; 4] {
    use Action::*;
    [
        set(set(normal_cancel(11, 30), Attack, 20), Charge, 21),
        set(set(normal_cancel(37, 46), Charge, 30), Walk, 45),
        set(set(normal_cancel(21, 53), Charge, 37), Walk, 47),
        set(normal_cancel(40, 63), Charge, 50),
    ]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 4;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("lanyan");
    ch.state = Box::new(State { element: Element::Anemo, leapt: false, particles: false });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

// --- the shield ---

fn shield_hp(sim: &Sim, c: usize) -> Num {
    let l = sim.chars[c].talent_skill() as usize;
    sim.char_total_atk(c) * t::SHIELD_AMT[l] + t::SHIELD_FLAT[l]
}

fn shield(sim: &mut Sim, c: usize, ele: Element, hp: Num, expires: i32) {
    let name = "Swallow-Wisp Pinion Dance (Shield)";
    sim.add_shield(Shield { owner: c, target: -1, typ: ShieldType::LanyanShield, name, src: sim.f, ele, hp, em_bonus: num(0.0), expires });
}

fn new_shield(sim: &mut Sim, c: usize, ele: Element) {
    let hp = shield_hp(sim, c);
    shield(sim, c, ele, hp, sim.f + 750);
}

/// C2: normal attacks of the shielded character mend the shield.
fn mend(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Hit { atk, .. } = a else { return };
    if atk.info.actor != sim.player.active || atk.info.attack_tag != tag::NORMAL {
        return;
    }
    let Some(s) = sim.shields.list.iter().find(|s| s.typ == ShieldType::LanyanShield).cloned() else { return };
    if sim.status_active(c, C2_ICD_KEY) {
        return;
    }
    sim.add_status(c, C2_ICD_KEY, 120, true);
    let full = shield_hp(sim, c);
    shield(sim, c, s.ele, (full * 0.4 + s.hp).min(full), s.expires);
}

// --- the skill ---

fn leap(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() != TargetKind::Enemy || std::mem::replace(&mut st_of(sim, c).leapt, true) {
        return;
    }
    sim.add_status(c, LEAP_KEY, 66, true);
    let near = sim.circle_on_player(None, 4.0);
    let taken = if sim.chars[c].ascension >= 1 { sim.absorb_check(&near) } else { None };
    st_of(sim, c).element = taken.unwrap_or(Element::Anemo);
    let come = |sim: &mut Sim, &c: &usize| {
        let e = st_of(sim, c).element;
        new_shield(sim, c, e);
    };
    sim.add_task(c, come, 11);
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !std::mem::replace(&mut st_of(sim, c).particles, true) {
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("lanyan", 3.0, Element::Anemo, d);
    }
}

/// The attack or the skill right after the leap throws the rings.
fn rings(sim: &mut Sim, c: usize) -> ActionInfo {
    sim.delete_mod(c, LEAP_KEY);
    ring(sim, c, "Feathermoon Ring", [38, 62, 85]);
    if sim.chars[c].cons >= 1 && st_of(sim, c).element != Element::Anemo {
        ring(sim, c, "Feathermoon Ring (C1)", [38, 64, 90]);
    }
    use Action::*;
    abil_info(table(41, &[(Attack, 37), (Burst, 39), (Dash, 38), (Jump, 39)]), 37, AnimState::Skill)
}

/// A ring strikes three times, each time another enemy if there is one near.
fn ring(sim: &mut Sim, c: usize, abil: &str, hitmarks: [i32; 3]) {
    let mult = t::RING[sim.chars[c].talent_skill() as usize];
    let mut ai = hit(c, abil, tag::ELEMENTAL_ART, Element::Anemo, mult);
    ai.icd_tag = icd::TAG_LANYAN_RING_ATTACK;
    ai.icd_group = icd::GROUP_LANYAN_RING_ATTACK;
    ai.hitlag_factor = 0.01;
    ai.can_be_defense_halted = true;
    if sim.chars[c].ascension >= 4 {
        ai.flat_dmg = sim.char_stat(c, st::EM) * 3.09;
    }
    let e = st_of(sim, c).element;
    let mut taken = ai.clone();
    taken.abil = format!("{abil} ({})", e.name()).into();
    taken.icd_tag = icd::TAG_LANYAN_RING_ATTACK_MIX;
    taken.icd_group = icd::GROUP_LANYAN_RING_ATTACK_MIX;
    taken.element = e;
    taken.mult = num(mult) * 0.5;
    let TargetRef::Enemy(mut at) = sim.combat.primary_target() else { return };
    for h in hitmarks {
        let ap = sim.combat.single_target(sim.combat.enemies[at].base.key);
        sim.queue_attack(ai.clone(), ap.clone(), h, h, vec![cb(c, particles)]);
        if e != Element::Anemo {
            sim.queue_attack(taken.clone(), ap, h, h, vec![cb(c, particles)]);
        }
        let near = sim.combat.circle_on_target(Pos::Target(TargetRef::Enemy(at)), None, 8.0);
        let others: Vec<usize> = sim.combat.enemies_within(&near).into_iter().filter(|&i| i != at).collect();
        if !others.is_empty() {
            at = others[sim.roll_intn(others.len())];
        }
    }
}

impl Kit for LanYan {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].cons >= 2 {
            sim.subscribe(Ev::EnemyHit, "lanyan-c2", c, mend);
        }
        if sim.chars[c].cons >= 6 {
            sim.set_num_charges(c, Action::Skill, 2);
        }
        Ok(())
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if a == Action::Skill && sim.status_active(c, LEAP_KEY) {
            return (true, Failure::None);
        }
        sim.default_action_ready(c, a, p)
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if sim.status_active(c, LEAP_KEY) {
            return Ok(rings(sim, c));
        }
        let n = sim.chars[c].normal_counter as usize;
        let ap = match n {
            0 => sim.box_on_player(Some(pt(0.0, -0.2)), 2.2, 3.0),
            1 => sim.box_on_player(Some(pt(0.0, -0.2)), 2.3, 3.0),
            2 => sim.circle_on_player(Some(pt(0.0, 0.3)), 2.2),
            _ => sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, 0.5)), 2.4, 240.0),
        };
        for (i, &h) in ATTACK_HITMARKS[n].iter().enumerate() {
            let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Anemo, t::ATTACK[n][i][sim.chars[c].talent_attack() as usize]);
            ai.icd_tag = icd::TAG_NORMAL_ATTACK;
            ai.can_be_defense_halted = n != 2;
            if i == 0 {
                ai.hitlag_halt_frames = if n == 3 { 3.6 } else { 1.8 };
                ai.hitlag_factor = 0.01;
            }
            sim.queue_attack(ai, ap.clone(), h, h, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_READY[n]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Charged Attack", tag::EXTRA, Element::Anemo, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_EXTRA_ATTACK;
        ai.is_deployable = true;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 2.5);
        for h in [42, 49, 56] {
            sim.queue_attack(ai.clone(), ap.clone(), h, h, vec![]);
        }
        use Action::*;
        Ok(abil_info(table(70, &[(Attack, 41), (Skill, 44), (Burst, 44), (Dash, 59), (Walk, 59), (Swap, 45)]), 41, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        const DETECT: i32 = 7;
        if sim.status_active(c, LEAP_KEY) {
            return Ok(rings(sim, c));
        }
        let hold = p.get("hold").copied().unwrap_or(0).clamp(0, 610) as i32;
        *st_of(sim, c) = State { element: Element::Anemo, leapt: false, particles: false };
        let mut ai = hit(c, "Swallow-Wisp Pinion Dance: Detect", tag::NONE, Element::Physical, 0.0);
        ai.durability = 0.0;
        let ap = sim.box_on_player(None, 0.1, 5.0);
        sim.queue_attack(ai, ap, DETECT + hold, DETECT + hold, vec![cb(c, leap)]);
        // nobody there: the shield still comes, a little later
        let miss = |sim: &mut Sim, &c: &usize| {
            if !sim.has_shield(ShieldType::LanyanShield) {
                new_shield(sim, c, Element::Anemo);
            }
        };
        sim.add_task(c, miss, DETECT + hold + 15);
        sim.set_cd_with_delay(c, Action::Skill, 960, 4 + hold);
        let frames = |sim: &Sim, a: Action, &(c, hold): &(usize, i32)| {
            use Action::*;
            let f = if sim.status_active(c, LEAP_KEY) {
                table(80, &[(Attack, 33), (Skill, 33), (Burst, 79), (Dash, 77), (Jump, 79)])
            } else {
                table(49, &[(Attack, 45), (Burst, 46), (Dash, 47), (Jump, 47)])
            };
            f[a as usize] + hold
        };
        Ok(ActionInfo::new((c, hold), frames, 80 + hold, DETECT + hold, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Lustrous Moonrise", tag::ELEMENTAL_BURST, Element::Anemo, t::BURST[sim.chars[c].talent_burst() as usize]);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        ai.durability = 50.0;
        if sim.chars[c].ascension >= 4 {
            ai.flat_dmg = sim.char_stat(c, st::EM) * 7.74;
        }
        let ap = sim.combat.circle_on_target(sim.primary(), None, 6.0);
        for h in [30, 46, 51] {
            sim.queue_attack(ai.clone(), ap.clone(), h, h, vec![]);
        }
        sim.set_cd(c, Action::Burst, 900);
        sim.consume_energy(c, 4);
        if sim.chars[c].cons >= 4 {
            for i in 0..sim.chars.len() {
                sim.add_mod(i, Mod::stat_const("lanyan-c4", 720, Some(st::EM), one_stat(st::EM, 60.0)).hitlag());
            }
        }
        use Action::*;
        Ok(abil_info(table(100, &[(Attack, 75), (Skill, 75), (Dash, 72), (Swap, 75)]), 72, AnimState::Burst))
    }
}
