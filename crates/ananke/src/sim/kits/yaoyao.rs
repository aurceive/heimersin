//! Yaoyao (dendro, polearm): her Yuegui throws radishes that hit an enemy or, when the active hero has 70 % HP or less,
//! fall at their feet and heal. No plunging attacks: gcsim has them only with Xianyun.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, set, table};
use crate::num::Num;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackInfo, AttackPattern, CbFn, Gadget, GadgetTyp, Pos, Snapshot, cb, gadget_fn};
use crate::sim::data::At;
use crate::sim::event::Ev;
use crate::sim::geom::{self, Point};
use crate::sim::mods::{Kind, Mod, stat_fn};
use crate::sim::tables::{icd, yaoyao as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, max_hp, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Yaoyao;

#[derive(Clone, Default)]
struct State {
    /// The Yuegui of the burst, all of them leave with it.
    jumping: Vec<i32>,
    /// A4 of every hero: the radish that the healing counts from.
    a4: [i32; 4],
}

crate::canon_struct!(State { jumping } time { a4 });

const BURST_KEY: &str = "yaoyaoburst";
const PARTICLE_ICD_KEY: &str = "skill-particle-icd";
const A4_KEY: &str = "yaoyao-a4";
const C1_ICD_KEY: &str = "yaoyao-c1-stam-icd";
const C2_ICD_KEY: &str = "yaoyao-c2-icd";
/// A radish lands in so many frames after the throw.
const FLIGHT: i32 = 12;

const ATTACK_HITMARKS: [&[i32]; 4] = [&[13], &[16], &[12, 31], &[21]];

fn attack_frames() -> [Frames; 4] {
    let f = |hit, all, a, ch| set(set(normal_cancel(hit, all), Action::Attack, a), Action::Charge, ch);
    [f(13, 28, 22, 22), f(16, 31, 22, 25), f(31, 51, 41, 37), set(normal_cancel(21, 59), Action::Walk, 54)]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 80.0;
    ch.normal_hit_num = 4;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.body = super::body("yaoyao");
    ch.state = Box::new(State::default());
    Ok(())
}

// --- radishes ---

/// The radish of the skill, or of the burst.
fn radish(sim: &Sim, c: usize, great: bool) -> AttackInfo {
    let mut ai = if great {
        hit(c, "Radish (Burst)", tag::ELEMENTAL_BURST, Element::Dendro, t::BURST_RADISH_D_M_G[sim.chars[c].talent_burst() as usize])
    } else {
        hit(c, "Radish (Skill)", tag::ELEMENTAL_ART, Element::Dendro, t::SKILL_RADISH_D_M_G[sim.chars[c].talent_skill() as usize])
    };
    (ai.icd_tag, ai.icd_group) =
        if great { (icd::TAG_ELEMENTAL_BURST, icd::GROUP_YAOYAO_RADISH_BURST) } else { (icd::TAG_ELEMENTAL_ART, icd::GROUP_YAOYAO_RADISH_SKILL) };
    ai.can_be_defense_halted = true;
    ai.is_deployable = true;
    ai
}

/// A radish bursts: during her burst any of them is the great one, and heals the whole party.
fn land(sim: &mut Sim, c: usize, at: Point, snap: Option<Snapshot>, thrown: bool) {
    let great = sim.status_active(c, BURST_KEY);
    let mut ai = radish(sim, c, great);
    let snap = snap.unwrap_or_else(|| sim.snapshot(c, &mut ai));
    let l = if great { sim.chars[c].talent_burst() } else { sim.chars[c].talent_skill() } as usize;
    let table = if great { t::BURST_RADISH_HEALING } else { t::SKILL_RADISH_HEALING };
    let amount = max_hp(&snap.stats) * table[0][l] + table[1][l];
    let bonus = snap.stats[st::HEAL];
    let area = sim.combat.circle_on_target(Pos::Point(at), None, 2.0);
    sim.add_task((c, area.clone(), amount, bonus, great), heal_near, 1);
    let mut cbs: Vec<Option<CbFn>> = vec![];
    if thrown {
        cbs.push(cb(c, particles));
    }
    if sim.chars[c].cons >= 2 && great {
        cbs.push(cb(c, c2));
    }
    sim.queue_attack_with_snap(ai, snap, area, 1, cbs);
}

fn heal_near(sim: &mut Sim, (c, area, amount, bonus, all): &(usize, AttackPattern, Num, Num, bool)) {
    let c = *c;
    if !sim.combat.player.within(area) {
        return;
    }
    let who = sim.player.active;
    if *all {
        sim.heal_all_with(c, *amount, *bonus);
    } else {
        sim.heal_with(c, who, *amount, *bonus);
    }
    if sim.chars[c].cons >= 1 {
        sim.add_mod(who, Mod::stat_const("yaoyao-c1", 480, Some(st::DENDROP), one_stat(st::DENDROP, 0.15)));
        if !sim.status_active(c, C1_ICD_KEY) {
            sim.restore_stam(15.0);
            sim.add_status(c, C1_ICD_KEY, 300, false);
        }
    }
    if sim.chars[c].ascension >= 4 {
        sim.add_status(who, A4_KEY, 300, true);
        let now = sim.f;
        sim.kit_state::<State>(c).a4[who] = now;
        sim.queue_char_task(c, (c, who, At(now)), a4, 60);
    }
}

fn a4(sim: &mut Sim, &(c, who, At(src)): &(usize, usize, At)) {
    if sim.kit_state_ref::<State>(c).a4[who] != src || !sim.status_active(who, A4_KEY) {
        return;
    }
    let amount = sim.char_max_hp(c) * 0.008;
    sim.heal(c, who, amount);
    sim.queue_char_task(c, (c, who, At(src)), a4, 60);
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 90, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("yaoyao", 1.0, Element::Dendro, d);
    }
}

fn c2(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, C2_ICD_KEY) {
        sim.add_energy(c, "yaoyao-c2", 3.0);
        sim.add_status(c, C2_ICD_KEY, 48, false);
    }
}

// --- Yuegui ---

/// A Yuegui at `ahead` metres from the player: the first radish after half a second, then one in a second.
fn yuegui(sim: &mut Sim, c: usize, jumping: bool, ahead: f64) -> i32 {
    let mut ai = radish(sim, c, jumping);
    let snap = sim.snapshot(c, &mut ai);
    let p = &sim.combat.player;
    let pos = geom::offset_point(p.pos(), pt(0.0, ahead), p.direction);
    let mut g = Gadget::new(sim, pos, 0.5, GadgetTyp::Yuegui);
    g.duration = if jumping { -1 } else { 600 };
    g.think_interval = 29;
    g.area = Some(sim.combat.circle_on_target(Pos::Point(pos), None, 8.0));
    g.on_think = Some(gadget_fn((c, jumping, snap), |sim, key, (c, jumping, snap)| throw(sim, key, *c, *jumping, snap)));
    sim.add_gadget(g)
}

fn throw(sim: &mut Sim, key: i32, c: usize, jumping: bool, snap: &Snapshot) {
    let g = sim.combat.gadget_mut(key).expect("yuegui");
    g.think_interval = 60;
    let (area, src) = (g.area.clone().expect("yuegui"), g.src);
    let healthy = sim.hp_above(sim.player.active, 0.7);
    let at = match if healthy { sim.random_enemy_within(&area) } else { None } {
        Some(e) => sim.combat.enemies[e].base.pos(),
        None => sim.combat.player.pos(),
    };
    sim.queue_char_task(c, (c, at, snap.clone(), !jumping), |sim, (c, at, snap, thrown)| land(sim, *c, *at, Some(snap.clone()), *thrown), FLIGHT);
    // C6: a mega radish with the third one and with the sixth
    if !jumping && sim.chars[c].cons >= 6 && matches!((sim.f - src) / 60, 2 | 5) {
        let mut ai = hit(c, "Mega Radish", tag::NONE, Element::Dendro, 0.75);
        ai.can_be_defense_halted = true;
        ai.is_deployable = true;
        let area = sim.combat.circle_on_target(Pos::Point(at), None, 4.0);
        let (amount, bonus) = (sim.char_max_hp(c) * 0.075, sim.char_stat(c, st::HEAL));
        let heal = |sim: &mut Sim, (c, area, amount, bonus): &(usize, AttackPattern, Num, Num)| {
            if sim.combat.player.within(area) {
                let who = sim.player.active;
                sim.heal_with(*c, who, *amount, *bonus);
            }
        };
        sim.add_task((c, area.clone(), amount, bonus), heal, 20);
        sim.queue_attack_with_snap(ai, snap.clone(), area, 20, vec![]);
    }
}

fn burst_ends(sim: &mut Sim, &c: &usize) {
    sim.delete_mod(c, BURST_KEY);
    for key in std::mem::take(&mut sim.kit_state::<State>(c).jumping) {
        sim.kill_gadget(key);
    }
}

/// A1: running and jumping in the burst drops a radish on an enemy nearby.
fn a1(sim: &mut Sim, &c: &usize) {
    if !sim.status_active(c, BURST_KEY) {
        return;
    }
    if matches!(sim.current_state(), AnimState::Dash | AnimState::Jump) {
        let area = sim.circle_on_player(None, 8.0);
        if let Some(e) = sim.random_enemy_within(&area) {
            let at = sim.combat.enemies[e].base.pos();
            sim.queue_char_task(c, (c, at), |sim, &(c, at)| land(sim, c, at, None, false), FLIGHT);
        }
    }
    sim.queue_char_task(c, c, a1, 36);
}

fn c4(sim: &mut Sim, c: usize) {
    if sim.chars[c].cons >= 4 {
        let em = (sim.char_max_hp(c) * 0.003).min(120.0);
        let amount = stat_fn(em, |_, &em| Some(one_stat(st::EM, em)));
        sim.add_mod(c, Mod::new("yaoyao-c4", 528, Kind::Stat { stat: Some(st::EM), extra: true, amount }).hitlag());
    }
}

impl Kit for Yaoyao {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::CharacterSwap, "yaoyao-exit", c, |sim, _, &c| {
            if sim.status_active(c, BURST_KEY) {
                burst_ends(sim, &c);
            }
        });
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        for (i, &h) in ATTACK_HITMARKS[n].iter().enumerate() {
            let halt = [[0.06, 0.0], [0.06, 0.0], [0.0, 0.01], [0.09, 0.0]][n][i];
            let mut ai = melee_hit(c, n, StrikeType::Slash, t::ATTACK[n][i][sim.chars[c].talent_attack() as usize], halt);
            ai.can_be_defense_halted = (n, i) != (2, 0);
            let ap = match n {
                0 => sim.box_on_player(Some(pt(0.0, 0.0)), 1.2, 3.0),
                3 => sim.circle_on_player(Some(pt(0.0, 0.5)), 2.2),
                _ => sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, 0.5)), 2.0, 270.0),
            };
            sim.queue_attack(ai, ap, h, h, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n][ATTACK_HITMARKS[n].len() - 1]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Charge", tag::EXTRA, Element::Physical, t::NC[sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_EXTRA_ATTACK;
        ai.icd_group = icd::GROUP_POLE_EXTRA_ATTACK;
        ai.strike_type = StrikeType::Spear;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        ai.is_deployable = true;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.8);
        sim.queue_attack(ai, ap, 24, 24, vec![]);
        use Action::*;
        Ok(abil_info(table(55, &[(Attack, 49), (Skill, 49), (Burst, 50), (Dash, 24), (Jump, 24), (Swap, 49)]), 24, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.add_task(c, |sim, &c| _ = yuegui(sim, c, false, 2.0), 63);
        sim.set_cd_with_delay(c, Action::Skill, 900, 15);
        c4(sim, c);
        use Action::*;
        Ok(abil_info(table(52, &[(Dash, 49), (Jump, 48), (Swap, 50)]), 48, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.set_cd(c, Action::Burst, 1200);
        sim.consume_energy(c, 7);
        let mut ai = hit(c, "Moonjade Descent", tag::ELEMENTAL_BURST, Element::Dendro, t::BURST_D_M_G[sim.chars[c].talent_burst() as usize]);
        ai.hitlag_halt_frames = 0.02 * 60.0;
        ai.hitlag_factor = 0.05;
        let ap = sim.circle_on_player(None, 3.0);
        sim.queue_attack(ai, ap, 16, 16, vec![]);
        for at in [104, 162, 221] {
            let jump = |sim: &mut Sim, &c: &usize| {
                if sim.status_active(c, BURST_KEY) {
                    let key = yuegui(sim, c, true, -2.0);
                    sim.kit_state::<State>(c).jumping.push(key);
                }
            };
            sim.add_task(c, jump, at);
        }
        sim.add_task(c, burst_ends, 360);
        sim.add_status(c, BURST_KEY, 360, false);
        c4(sim, c);
        if sim.chars[c].ascension >= 1 {
            sim.queue_char_task(c, c, a1, 36);
        }
        use Action::*;
        Ok(abil_info(table(63, &[(Attack, 58), (Skill, 57), (Dash, 58), (Jump, 57), (Swap, 56)]), 56, AnimState::Burst))
    }
}
