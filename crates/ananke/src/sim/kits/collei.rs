//! Collei (dendro, bow): a boomerang that comes back as a sprout, and a cat that leaps around the field.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, normal_cancel, one_stat, pt, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackInfo, AttackPattern, Pos, Snapshot, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::tables::{collei as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Collei;

#[derive(Clone, Default)]
struct State {
    /// Dendro reactions gave this burst a second of life so many times.
    extended: i32,
    /// The boomerang will leave a sprout, and the sprout is already longer (C2).
    sprout: bool,
    longer: bool,
    /// The boomerang of this skill has already brought particles and the C6 hit.
    particles: bool,
    c6: bool,
    sprout_src: i32,
}

crate::canon_struct!(State { extended, sprout, longer, particles, c6 } time { sprout_src });

const SKILL_KEY: &str = "collei-skill";
const SPROUT_KEY: &str = "collei-a1";
const BURST_KEY: &str = "collei-burst";
/// The hero has lately been inside the zone of the cat.
const ZONE_KEY: &str = "collei-a4-modcheck";

const ATTACK_HITMARKS: [i32; 4] = [16, 14, 22, 32];
const SKILL_RELEASE: i32 = 20;
const SKILL_RETURN: i32 = 157;

const REACTIONS: [Ev; 8] = [Ev::Burning, Ev::Quicken, Ev::Aggravate, Ev::Spread, Ev::Bloom, Ev::Hyperbloom, Ev::Burgeon, Ev::LunarBloom];

fn attack_frames() -> [Frames; 4] {
    [normal_cancel(16, 24), normal_cancel(14, 25), normal_cancel(22, 43), normal_cancel(32, 65)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 4;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.body = super::body("collei");
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn arrow(sim: &Sim) -> AttackPattern {
    sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -0.5)), 0.1, 1.0)
}

/// A dendro reaction of anyone in the team.
fn on_dendro(sim: &mut Sim, a: &mut Args<'_>, &(c, on_core): &(usize, bool)) {
    let Args::Hit { target, atk } = a else { return };
    if !on_core && target.kind() != TargetKind::Enemy {
        return;
    }
    let by = atk.info.actor;
    let (asc, cons) = (sim.chars[c].ascension, sim.chars[c].cons);
    let flying = sim.status_active(c, SKILL_KEY);
    if asc >= 1 && flying {
        st_of(sim, c).sprout = true;
    }
    if asc >= 4 && sim.status_active(c, BURST_KEY) && sim.status_active(by, ZONE_KEY) && st_of(sim, c).extended < 3 {
        sim.extend_status(c, BURST_KEY, 60);
        st_of(sim, c).extended += 1;
    }
    let grown = sim.status_active(c, SPROUT_KEY);
    if cons >= 2 && asc >= 1 && !st_of(sim, c).longer && (flying || grown) {
        st_of(sim, c).longer = true;
        if grown {
            sim.extend_status(c, SPROUT_KEY, 180);
        }
    }
}

fn sprout_hit(c: usize) -> AttackInfo {
    let mut ai = hit(c, "Floral Sidewinder (A1)", tag::ELEMENTAL_ART, Element::Dendro, 0.4);
    ai.icd_tag = icd::TAG_COLLEI_SPROUT;
    ai
}

fn grow(sim: &mut Sim, &c: &usize) {
    let src = sim.f;
    let s = st_of(sim, c);
    if !s.sprout {
        return;
    }
    s.sprout_src = src;
    let dur = if s.longer { 360 } else { 180 };
    sim.add_status(c, SPROUT_KEY, dur, true);
    let snap = sim.snapshot(c, &mut sprout_hit(c));
    sim.queue_char_task(c, (c, At(src), snap), sprout_tick, 86);
}

fn sprout_tick(sim: &mut Sim, (c, At(src), snap): &(usize, At, Snapshot)) {
    if !sim.status_active(*c, SPROUT_KEY) || st_of(sim, *c).sprout_src != *src {
        return;
    }
    let ap = sim.circle_on_player(None, 2.0);
    sim.queue_attack_with_snap(sprout_hit(*c), snap.clone(), ap, 0, vec![]);
    sim.add_task((*c, At(*src), snap.clone()), sprout_tick, 89);
}

fn boomerang(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if sim.chars[c].cons >= 6 && !st_of(sim, c).c6 {
        st_of(sim, c).c6 = true;
        let ai = hit(c, "Forest of Falling Arrows (C6)", tag::NONE, Element::Dendro, 2.0);
        let ap = sim.combat.circle_on_target(Pos::Target(a.target), None, 4.0);
        sim.queue_attack(ai, ap, 0, 22, vec![]);
    }
    if a.target.kind() == TargetKind::Enemy && !st_of(sim, c).particles {
        st_of(sim, c).particles = true;
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("collei", 3.0, Element::Dendro, d);
    }
}

fn cat_hit(sim: &Sim, c: usize, abil: &str, mult: &[f64]) -> AttackInfo {
    let mut ai = hit(c, abil, tag::ELEMENTAL_BURST, Element::Dendro, mult[sim.chars[c].talent_burst() as usize]);
    ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
    ai.icd_group = icd::GROUP_COLLEI_BURST;
    ai
}

fn leap(sim: &mut Sim, (c, snap): &(usize, Snapshot)) {
    if !sim.status_active(*c, BURST_KEY) {
        return;
    }
    let ap = sim.circle_on_player(None, 4.0);
    sim.queue_attack_with_snap(cat_hit(sim, *c, "Trump-Card Kitty (Leap)", t::BURST_LEAP), snap.clone(), ap, 0, vec![]);
    sim.add_task((*c, snap.clone()), leap, 30);
}

/// The heroes stand where the cat was thrown, so whoever is on the field is in the zone.
fn zone_tick(sim: &mut Sim, &c: &usize) {
    if sim.status_active(c, BURST_KEY) {
        sim.add_status(sim.player.active, ZONE_KEY, 60, true);
        sim.add_task(c, zone_tick, 30);
    }
}

impl Kit for Collei {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        for ev in REACTIONS {
            sim.subscribe(ev, "collei-a1", (c, matches!(ev, Ev::Hyperbloom | Ev::Burgeon)), on_dendro);
        }
        if sim.chars[c].cons >= 1 {
            sim.add_mod(c, Mod::stat("collei-c1", -1, Some(st::ER), c, |sim, &c| (sim.player.active != c).then(|| one_stat(st::ER, 0.2))));
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let h = ATTACK_HITMARKS[n];
        let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Physical, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
        ai.strike_type = StrikeType::Pierce;
        let ap = arrow(sim);
        sim.queue_attack(ai, ap, h, h + p.get("travel").copied().unwrap_or(10) as i32, vec![]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn aimed(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_attack() as usize;
        let (abil, ele, mult, h, len) = match p.get("hold").copied().unwrap_or(1) {
            0 => ("Aimed Shot", Element::Physical, t::AIM[lvl], 15, 26),
            1 => ("Fully-Charged Aimed Shot", Element::Dendro, t::FULLAIM[lvl], 86, 96),
            h => return Err(format!("invalid hold param supplied, got {h}")),
        };
        let mut ai = hit(c, abil, tag::EXTRA, ele, mult);
        ai.strike_type = StrikeType::Pierce;
        ai.hit_weak_point = p.get("weakspot") == Some(&1);
        ai.hitlag_halt_frames = 7.2;
        ai.hitlag_factor = 0.01;
        ai.hitlag_on_headshot_only = true;
        ai.is_deployable = true;
        let ap = arrow(sim);
        sim.queue_attack(ai, ap, h, h + p.get("travel").copied().unwrap_or(10) as i32, vec![]);
        Ok(abil_info(table(len, &[(Action::Dash, h), (Action::Jump, h)]), h, AnimState::Aim))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Floral Brush", tag::ELEMENTAL_ART, Element::Dendro, t::SKILL[sim.chars[c].talent_skill() as usize]);
        ai.strike_type = StrikeType::Slash;
        ai.can_be_defense_halted = true;
        ai.is_deployable = true;
        let ap = sim.circle_on_player(None, 2.0);
        for h in [34, 138] {
            sim.queue_attack(ai.clone(), ap.clone(), SKILL_RELEASE, h, vec![cb(c, boomerang)]);
        }
        sim.add_task(c, |sim, &c| sim.add_status(c, SKILL_KEY, SKILL_RETURN - SKILL_RELEASE, false), SKILL_RELEASE);
        let sprout = sim.chars[c].cons >= 2 && sim.chars[c].ascension >= 1;
        let s = st_of(sim, c);
        (s.sprout, s.longer, s.particles, s.c6) = (sprout, false, false, false);
        sim.add_task(c, grow, SKILL_RETURN);
        sim.set_cd_with_delay(c, Action::Skill, 720, SKILL_RELEASE);
        use Action::*;
        Ok(abil_info(table(68, &[(Attack, 65), (Aim, 65), (Skill, 67), (Dash, 54), (Jump, 53), (Swap, 66)]), 53, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        const LANDS: i32 = 25;
        let ai = cat_hit(sim, c, "Trump-Card Kitty (Explosion)", t::BURST_EXPLOSION);
        let ap = sim.circle_on_player(None, 5.5);
        sim.queue_attack(ai, ap, LANDS, LANDS, vec![]);
        let land = |sim: &mut Sim, &c: &usize| {
            st_of(sim, c).extended = 0;
            sim.add_status(c, BURST_KEY, 378, false);
            let mut ai = cat_hit(sim, c, "Trump-Card Kitty (Explosion)", t::BURST_EXPLOSION);
            let snap = sim.snapshot(c, &mut ai);
            sim.add_task((c, snap), leap, 68 - LANDS);
            zone_tick(sim, &c);
        };
        sim.add_task(c, land, LANDS);
        if sim.chars[c].cons >= 4 {
            for i in (0..sim.chars.len()).filter(|&i| i != c) {
                sim.add_mod(i, Mod::stat_const("collei-c4", 720, Some(st::EM), one_stat(st::EM, 60.0)).hitlag());
            }
        }
        sim.set_cd(c, Action::Burst, 900);
        sim.consume_energy(c, 7);
        use Action::*;
        Ok(abil_info(table(67, &[(Attack, 65), (Aim, 65), (Swap, 66)]), 65, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 11 } else { 0 }
    }
}
