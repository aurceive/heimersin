//! Lynette (anemo, sword): a thrust that heals her and then takes the health away second by second, and a box that hits
//! around and, once some element touches it, shoots with that element.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, abil_info_offset, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, queue_own_hit, set, table};
use crate::num::num;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, Gadget, GadgetTyp, Pos, cb, gadget_fn, gadget_hit_fn};
use crate::sim::event::{Args, Ev};
use crate::sim::geom::{Point, offset_point};
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, lynette as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Lynette;

const ATTACK_HITMARKS: [&[i32]; 4] = [&[17], &[13], &[23, 31], &[29]];
const BOX_DUR: i32 = 754;

fn attack_frames() -> [Frames; 4] {
    use Action::*;
    [
        set(set(normal_cancel(17, 30), Attack, 24), Charge, 25),
        set(set(normal_cancel(13, 27), Attack, 16), Charge, 25),
        set(normal_cancel(31, 47), Attack, 35),
        set(normal_cancel(29, 68), Attack, 60),
    ]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 70.0;
    ch.normal_hit_num = 4;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("lynette");
    Ok(())
}

// --- the thrust ---

fn thrust(sim: &mut Sim, &(c, reach): &(usize, f64)) {
    let l = sim.chars[c].talent_skill() as usize;
    let mut ai = hit(c, "Enigmatic Feint", tag::ELEMENTAL_ART, Element::Anemo, t::SKILL[l]);
    ai.strike_type = StrikeType::Spear;
    ai.hitlag_factor = 0.01;
    ai.can_be_defense_halted = true;
    let blade = AttackInfo { abil: "Surging Blade (lynette)".into(), durability: 0.0, mult: num(t::SKILL_ALIGNED[l]), ..ai.clone() };
    let landed = cb(c, |sim, a, &c| {
        // particles and healing come once for a thrust
        const ICD: &str = "lynette-particle-icd";
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, ICD) {
            return;
        }
        sim.add_status(c, ICD, 36, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("lynette", 4.0, Element::Anemo, d);
        let hp = sim.char_max_hp(c) * 0.25;
        sim.heal(c, c, hp);
        sim.queue_char_task(c, (c, 4), pay, 60);
    });
    let ap = sim.box_on_player(Some(pt(0.0, -0.5)), 1.8, reach);
    sim.queue_attack(ai, ap, 0, 0, vec![landed]);
    const ICD: &str = "lynette-aligned-icd";
    if !sim.status_active(c, ICD) {
        sim.add_status(c, ICD, 600, true);
        let after = if reach > 4.5 { 28 } else { 30 };
        let ap = sim.box_on_player(Some(pt(0.0, -0.3)), 1.2, 4.5);
        sim.queue_attack(blade, ap, after, after, vec![]);
    }
}

/// A part of her health goes every second.
fn pay(sim: &mut Sim, &(c, left): &(usize, i32)) {
    let share = sim.hp_ratio(c) * 0.06;
    sim.drain(c, share);
    if left > 1 {
        sim.queue_char_task(c, (c, left - 1), pay, 60);
    }
}

fn c6(sim: &mut Sim, &c: &usize) {
    if sim.chars[c].cons >= 6 {
        sim.infuse_weapon(c, "lynette-c6-infusion", Element::Anemo, 384, &[tag::NORMAL, tag::EXTRA, tag::PLUNGE]);
        sim.add_mod(c, Mod::stat_const("lynette-c6-buff", 384, None, one_stat(st::ANEMOP, 0.2)).hitlag());
    }
}

// --- the box ---

fn open_box(sim: &mut Sim, &(c, travel): &(usize, i32)) {
    let l = sim.chars[c].talent_burst() as usize;
    let p = &sim.combat.player;
    let at = offset_point(p.pos(), pt(0.0, 1.8), p.direction);
    let mut g = Gadget::new(sim, at, 1.0, GadgetTyp::BogglecatBox);
    g.duration = BOX_DUR;
    g.think_interval = 18;
    g.on_think = Some(gadget_fn((c, travel), |sim, key, &(c, travel)| {
        let Some(at) = sim.combat.gadget(key).map(|g| g.base.pos()) else { return };
        let near = sim.combat.circle_on_target(Pos::Point(at), None, 0.48);
        // cryo comes first for her
        if let Some(ele) = sim.absorb_check_in(&near, [Element::Cryo, Element::Pyro, Element::Hydro, Element::Electro]) {
            colour(sim, c, key, ele, travel);
        }
    }));
    g.on_hit = Some(gadget_hit_fn((c, travel), |sim, key, atk, &(c, travel)| {
        let me = TargetRef::Gadget(key);
        sim.emit(Ev::GadgetHit, &mut Args::Hit { target: me, atk });
        if atk.info.durability <= 0.0 {
            return;
        }
        atk.info.durability *= sim.will_apply_ele(me, atk.info.icd_tag, atk.info.icd_group, atk.info.actor);
        if atk.info.durability > 0.0 && matches!(atk.info.element, Element::Pyro | Element::Hydro | Element::Electro | Element::Cryo) {
            colour(sim, c, key, atk.info.element, travel);
        }
    }));
    let mut ai = hit(c, "Magic Trick: Astonishing Shift", tag::ELEMENTAL_BURST, Element::Anemo, t::BURST[l]);
    ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
    let ap = sim.circle_on_player(Some(pt(0.0, 1.5)), 4.5);
    sim.queue_attack(ai.clone(), ap, 4, 4, vec![]);
    ai.abil = "Bogglecat Box".into();
    ai.mult = num(t::BOGGLECAT[l]);
    let ap = sim.combat.circle_on_target(Pos::Point(at), None, 6.0);
    for h in (122..=BOX_DUR).step_by(59) {
        sim.queue_attack(ai.clone(), ap.clone(), h, h, vec![]);
    }
    sim.add_gadget(g);
}

/// The box takes the colour of the element: until its end it shoots, and her burst is stronger (A4).
fn colour(sim: &mut Sim, c: usize, key: i32, ele: Element, travel: i32) {
    let Some(g) = sim.combat.gadget(key) else { return };
    let (at, left) = (g.base.pos(), BOX_DUR - (sim.f - g.src));
    let mut ai = hit(c, "Vivid Shot", tag::ELEMENTAL_BURST, ele, t::VIVID[sim.chars[c].talent_burst() as usize]);
    ai.icd_tag = icd::TAG_ELEMENTAL_BURST_ANEMO;
    ai.strike_type = StrikeType::Pierce;
    for h in (134..=left).step_by(134) {
        sim.add_task((ai.clone(), at, travel), shoot, h);
    }
    if sim.chars[c].ascension >= 4 {
        sim.add_mod(c, Mod::attack("lynette-a4", left, (), |_, a, _, _| (a.info.attack_tag == tag::ELEMENTAL_BURST).then(|| one_stat(st::DMGP, 0.15))));
    }
    sim.kill_gadget(key);
}

fn shoot(sim: &mut Sim, (ai, at, travel): &(AttackInfo, Point, i32)) {
    let area = sim.combat.circle_on_target(Pos::Point(*at), None, 15.0);
    let Some(e) = sim.random_enemy_within(&area) else { return };
    let ap = sim.combat.circle_on_target(Pos::Target(TargetRef::Enemy(e)), None, 1.0);
    for _ in 0..if sim.chars[ai.actor].cons >= 2 { 2 } else { 1 } {
        sim.queue_attack(ai.clone(), ap.clone(), 0, *travel, vec![]);
    }
}

impl Kit for Lynette {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].cons >= 4 {
            sim.set_num_charges(c, Action::Skill, 2);
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let ap = match n {
            0 => sim.circle_on_player(Some(pt(0.0, 0.3)), 2.0),
            1 => sim.box_on_player(Some(pt(0.0, -0.3)), 1.8, 2.8),
            2 => sim.box_on_player(None, 1.5, 2.5),
            _ => sim.box_on_player(None, 2.2, 2.5),
        };
        for (i, &h) in ATTACK_HITMARKS[n].iter().enumerate() {
            let halt = if i == 0 { [0.03, 0.03, 0.06, 0.0][n] } else { 0.0 };
            let mut ai = melee_hit(c, n, StrikeType::Slash, t::ATTACK[n][i][sim.chars[c].talent_attack() as usize], halt);
            ai.can_be_defense_halted = i == 0 && n < 3;
            queue_own_hit(sim, c, ai, ap.clone(), h, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], *ATTACK_HITMARKS[n].last().expect("a hit"));
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        for (i, h) in [12, 13].into_iter().enumerate() {
            let mut ai = hit(c, format!("Charge {i}"), tag::EXTRA, Element::Physical, t::CHARGE[i][sim.chars[c].talent_attack() as usize]);
            ai.icd_tag = icd::TAG_NORMAL_ATTACK;
            ai.strike_type = StrikeType::Slash;
            let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.8)), 2.2);
            sim.queue_attack(ai, ap, h, h, vec![]);
        }
        use Action::*;
        Ok(abil_info(table(51, &[(Attack, 42), (Skill, 31), (Burst, 32), (Dash, 13), (Jump, 13), (Swap, 13)]), 13, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        let hold = p.get("hold").copied().unwrap_or(0).min(150) as i32;
        if hold > 0 {
            let hold = hold + 34;
            sim.queue_char_task(c, (c, 5.0), thrust, hold + 16);
            sim.queue_char_task(c, c, c6, hold + 5);
            sim.set_cd_with_delay(c, Skill, 720, hold + 14);
            let f = table(41, &[(Attack, 29), (Skill, 29), (Burst, 29), (Dash, 28), (Jump, 31), (Swap, 27)]);
            return Ok(abil_info_offset(f, 27, hold, AnimState::Skill));
        }
        sim.queue_char_task(c, (c, 4.5), thrust, 28);
        sim.queue_char_task(c, c, c6, 17);
        sim.set_cd_with_delay(c, Skill, 720, 26);
        Ok(abil_info(table(58, &[(Attack, 43), (Skill, 44), (Burst, 45), (Dash, 44), (Jump, 43), (Swap, 42)]), 42, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        sim.add_task((c, p.get("vivid_travel").copied().unwrap_or(15) as i32), open_box, 14);
        sim.set_cd(c, Action::Burst, 1080);
        if sim.chars[c].ascension >= 1 {
            let mut kinds: Vec<Element> = Vec::new();
            for ch in &sim.chars {
                if !kinds.contains(&ch.element) {
                    kinds.push(ch.element);
                }
            }
            let v = 0.04 + 0.04 * kinds.len() as f64;
            for i in 0..sim.chars.len() {
                sim.add_mod(i, Mod::stat_const("lynette-a1", 600, Some(st::ATKP), one_stat(st::ATKP, v)).hitlag());
            }
        }
        sim.consume_energy(c, 6);
        use Action::*;
        Ok(abil_info(table(56, &[(Attack, 55), (Dash, 46), (Jump, 44), (Walk, 50), (Swap, 43)]), 43, AnimState::Burst))
    }
}
