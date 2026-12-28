//! Kujou Sara (electro, bow): the crowfeather of her aimed shot and her burst raise the attack of the active hero by a part
//! of her base attack.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, normal_cancel, one_stat, pt, table};
use crate::num::Real;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackPattern, CbFn, Pos, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::geom::{Point, degrees_to_dir, offset_point};
use crate::sim::mods::{Kind, Mod};
use crate::sim::tables::{icd, sara as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Sara;

/// Crowfeather Cover: the next full aimed shot is faster and leaves a feather.
const COVER_KEY: &str = "sara-e-cover";
const BUFF_KEY: &str = "sara-attack-buff";
const PARTICLE_ICD_KEY: &str = "sara-particle-icd";
const A4_ICD_KEY: &str = "sara-a4-icd";
const C1_ICD_KEY: &str = "sara-c1-icd";
const C6_KEY: &str = "sara-c6";

const ATTACK_HITMARKS: [i32; 5] = [14, 13, 19, 19, 32];
/// From the hit of the arrow to the thunder of the feather.
const FEATHER_DELAY: i32 = 90;

fn attack_frames() -> [Frames; 5] {
    let all = [25, 28, 37, 38, 45];
    std::array::from_fn(|n| normal_cancel(ATTACK_HITMARKS[n], all[n]))
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 80.0;
    ch.normal_hit_num = 5;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("kujousara");
    Ok(())
}

fn arrow(sim: &Sim) -> AttackPattern {
    sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -0.5)), 0.1, 1.0)
}

/// Thunder raises the attack of the active hero if they stand in it.
fn blessing(sim: &mut Sim, c: usize, area: AttackPattern, delay: i32) {
    let lands = |sim: &mut Sim, (c, area): &(usize, AttackPattern)| {
        let c = *c;
        if !sim.combat.player.will_land(area) {
            return;
        }
        let active = sim.player.active;
        let atk = sim.char_stat(c, st::BASE_ATK) * t::ATK_BUFF[sim.chars[c].talent_skill() as usize];
        let mut m = Mod::stat_const(BUFF_KEY, 360, Some(st::ATK), one_stat(st::ATK, atk)).hitlag();
        if let Kind::Stat { extra, .. } = &mut m.kind {
            *extra = true;
        }
        sim.add_mod(active, m);
        // it counts as a hit on the hero, without damage
        sim.drain_by_damage(active, 0.0);
        if sim.chars[c].cons >= 1 {
            c1(sim, c);
        }
        if sim.chars[c].cons >= 6 {
            let m = Mod::attack(C6_KEY, 360, (), |_, a, _, _| (a.info.element == Element::Electro).then(|| one_stat(st::CD, 0.6)));
            sim.add_mod(active, m.hitlag());
        }
    };
    sim.add_task((c, area), lands, delay);
}

fn c1(sim: &mut Sim, c: usize) {
    if !sim.status_active(c, C1_ICD_KEY) {
        sim.add_status(c, C1_ICD_KEY, 180, true);
        sim.reduce_action_cooldown(c, Action::Skill, 60);
    }
}

fn a4(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() != TargetKind::Enemy || sim.chars[c].ascension < 4 || sim.status_active(c, A4_ICD_KEY) {
        return;
    }
    sim.add_status(c, A4_ICD_KEY, 180, true);
    let e = (sim.non_extra_stat(c, st::ER) * 1.2).pin();
    for i in 0..sim.chars.len() {
        sim.add_energy(i, "sara-a4", e);
    }
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 6, false);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("kujousara", 3.0, Element::Electro, d);
    }
}

impl Kit for Sara {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].cons >= 6 {
            // attack bonuses do not reach the parts of a lunar reaction
            sim.subscribe(Ev::SpecialReactionAttack, C6_KEY, (), |sim, a, _| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.attack_tag == tag::REACTION_LUNAR_CHARGE && sim.status_active(atk.info.actor, C6_KEY) {
                    atk.snapshot.stats[st::CD] += 0.6;
                }
            });
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Physical, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
        ai.strike_type = StrikeType::Pierce;
        let h = ATTACK_HITMARKS[n];
        let ap = arrow(sim);
        sim.queue_attack(ai, ap, h, h + p.get("travel").copied().unwrap_or(10) as i32, vec![]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn aimed(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let get = |k, d| p.get(k).copied().unwrap_or(d);
        let lvl = sim.chars[c].talent_attack() as usize;
        let covered = sim.chars[c].ascension >= 1 && sim.status_duration(COVER_KEY) > 0;
        let (name, ele, mult, h, len) = match (get("hold", 1), covered) {
            (0, _) => ("Aimed Shot", Element::Physical, t::AIM[lvl], 15, 25),
            (1, false) => ("Fully-Charged Aimed Shot", Element::Electro, t::FULLAIM[lvl], 86, 96),
            (1, true) => ("Fully-Charged Aimed Shot (A1)", Element::Electro, t::FULLAIM[lvl], 50, 60),
            (h, _) => return Err(format!("invalid hold param supplied, got {h}")),
        };
        let mut ai = hit(c, name, tag::EXTRA, ele, mult);
        ai.strike_type = StrikeType::Pierce;
        ai.hit_weak_point = get("weakspot", 0) == 1;
        ai.hitlag_halt_frames = 7.2;
        ai.hitlag_on_headshot_only = true;
        ai.is_deployable = true;
        let lands = h + get("travel", 10) as i32;
        let ap = arrow(sim);
        sim.queue_attack(ai, ap, h, lands, vec![]);
        if h == 50 {
            let mut ai = hit(c, "Tengu Juurai: Ambush", tag::ELEMENTAL_ART, Element::Electro, t::SKILL[sim.chars[c].talent_skill() as usize]);
            ai.strike_type = StrikeType::Pierce;
            let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 6.0);
            sim.queue_attack(ai, ap.clone(), h, lands + FEATHER_DELAY, vec![cb(c, a4), cb(c, particles)]);
            blessing(sim, c, ap, lands + FEATHER_DELAY + 1);
            sim.add_global_status(COVER_KEY, 0);
        }
        Ok(abil_info(table(len, &[(Action::Dash, h), (Action::Jump, h)]), h, AnimState::Aim))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.add_global_status(COVER_KEY, 18 * 60);
        if sim.chars[c].cons >= 2 {
            let mult = 0.3 * t::SKILL[sim.chars[c].talent_skill() as usize];
            let ai = hit(c, "Tengu Juurai: Ambush (C2)", tag::ELEMENTAL_ART, Element::Electro, mult);
            let ap = sim.circle_on_player(None, 6.0);
            sim.queue_attack(ai, ap.clone(), 50, 103, vec![cb(c, a4)]);
            blessing(sim, c, ap, 104);
        }
        sim.set_cd_with_delay(c, Action::Skill, 600, 7);
        use Action::*;
        Ok(abil_info(table(52, &[(Attack, 29), (Aim, 30), (Burst, 32), (Jump, 51), (Swap, 50)]), 29, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        const START: i32 = 47;
        let lvl = sim.chars[c].talent_burst() as usize;
        let c1_cb = |sim: &mut Sim, a: &AttackCb<'_>, &c: &usize| {
            if a.target.kind() == TargetKind::Enemy {
                c1(sim, c);
            }
        };
        let cbs: Vec<Option<CbFn>> = if sim.chars[c].cons >= 1 { vec![cb(c, c1_cb)] } else { vec![] };
        let (facing, middle) = (sim.combat.player.direction, sim.combat.pos_of(sim.primary()));
        let thunder = |sim: &mut Sim, name: &str, icd_tag, mult, at: Point, r, h| {
            let mut ai = hit(c, name, tag::ELEMENTAL_BURST, Element::Electro, mult);
            ai.icd_tag = icd_tag;
            let ap = sim.combat.circle_on_target(Pos::Point(at), None, r);
            sim.queue_attack(ai, ap.clone(), START, h, cbs.clone());
            blessing(sim, c, ap, h + 1);
        };
        thunder(sim, "Tengu Juurai: Titanbreaker", icd::TAG_NONE, t::BURST_MAIN[lvl], middle, 6.0, 51);
        let clusters = if sim.chars[c].cons >= 4 { 6 } else { 4 };
        for i in 0..clusters {
            let dir = degrees_to_dir((i * 360 / clusters) as f64).rotate(facing);
            for j in 0..6 {
                let at = offset_point(middle, pt(0.0, 3.6 + 1.35 * j as f64), dir);
                thunder(sim, "Tengu Juurai: Stormcluster", icd::TAG_ELEMENTAL_BURST, t::BURST_CLUSTER[lvl], at, 3.0, 100 + 18 * j);
            }
        }
        sim.set_cd_with_delay(c, Action::Burst, 20 * 60, START);
        sim.consume_energy(c, 50);
        use Action::*;
        Ok(abil_info(table(80, &[(Attack, 78), (Skill, 57), (Dash, 58), (Jump, 58), (Swap, 56)]), 56, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 14 } else { 0 }
    }
}
