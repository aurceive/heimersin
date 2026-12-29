//! Aino (hydro, claymore): her burst throws water balls at the enemies near the place where she cast it, and with an Ascendant
//! Gleam they come twice as often.

use std::collections::BTreeMap;

use super::{abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, ring_share, set, table};
use crate::num::{Num, num};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackPattern, Pos, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::tables::{aino as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Aino;

const BURST_KEY: &str = "aino-q";
/// The same enemy is not chosen again for a while.
const MARK_KEY: &str = "aino-burst-mark";
const PARTICLE_ICD_KEY: &str = "aino-particle-icd";
const C1_KEY: &str = "aino-c1";
const C2_ICD_KEY: &str = "aino-c2-icd";
const C4_ICD_KEY: &str = "aino-c4-icd";
const C6_KEY: &str = "aino-c6";

const BURST_START: i32 = 123;
const BALL_DELAY: i32 = 10;

fn attack_frames() -> [Frames; 3] {
    let f = |hit, all, attack| set(normal_cancel(hit, all), Action::Attack, attack);
    [f(23, 48, 32), f(20, 75, 43), f(43, 93, 62)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 50.0;
    ch.normal_hit_num = 3;
    ch.skill_con = 5;
    ch.burst_con = 3;
    ch.moonsign = 1;
    ch.body = super::body("aino");
    Ok(())
}

fn a4(sim: &Sim, c: usize) -> Num {
    if sim.chars[c].ascension >= 4 { sim.char_stat(c, st::EM) * 0.5 } else { num(0.0) }
}

fn c1(sim: &mut Sim, c: usize) {
    if sim.chars[c].cons >= 1 {
        sim.add_status(c, C1_KEY, 900, true);
    }
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 36, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("aino", 3.0, Element::Hydro, d);
    }
}

fn c4(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && sim.chars[c].cons >= 4 && !sim.status_active(c, C4_ICD_KEY) {
        sim.add_status(c, C4_ICD_KEY, 600, true);
        sim.add_energy(c, "aino-c4", 10.0);
    }
}

/// `fast` is the burst with an Ascendant Gleam.
fn ball(sim: &mut Sim, (c, fast, area): &(usize, bool, AttackPattern)) {
    let (c, fast) = (*c, *fast);
    let mut ai = hit(c, "Cool Your Jets Ducky", tag::ELEMENTAL_BURST, Element::Hydro, t::BURST[sim.chars[c].talent_burst() as usize]);
    (ai.icd_tag, ai.icd_group) = if fast { (icd::TAG_AINO_BURST_MOON_HIT, icd::GROUP_AINO_BURST_MOON_HIT) } else { (icd::TAG_ELEMENTAL_BURST, icd::GROUP_DEFAULT) };
    ai.flat_dmg = a4(sim, c);
    let radius = if fast { 4.0 } else { 1.0 };
    let mut free = sim.combat.enemies_within(area);
    free.retain(|&e| !sim.combat.enemies[e].status_active(MARK_KEY, sim.f));
    if free.is_empty() {
        // instead of a random place: every enemy with the chance of a ball to reach them
        for e in 0..sim.combat.enemies.len() {
            let base = &sim.combat.enemies[e].base;
            let (key, p) = (base.key, ring_share(area.shape.pos(), (1.5, 9.0), base.pos(), radius + base.hitbox.r));
            if sim.roll("aino-ball", p) {
                sim.queue_attack(ai.clone(), sim.combat.single_target(key), 0, BALL_DELAY, vec![]);
            }
        }
        return;
    }
    let e = if free.len() == 1 { free[0] } else { free[sim.roll_intn(free.len())] };
    sim.enemy_add_status(e, MARK_KEY, 48, true);
    let ap = sim.combat.circle_on_target(Pos::Point(sim.combat.enemies[e].base.pos()), None, radius);
    sim.queue_attack(ai, ap, 0, BALL_DELAY, vec![]);
}

/// C2: hits of the active character call one more ball.
fn c2(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Hit { target: TargetRef::Enemy(e), atk } = a else { return };
    let active = sim.player.active;
    if active == c || atk.info.actor != active || !sim.status_active(c, BURST_KEY) || sim.status_active(c, C2_ICD_KEY) {
        return;
    }
    sim.add_status(c, C2_ICD_KEY, 300, true);
    let mut ai = hit(c, "Cool Your Jets Ducky (C2)", tag::ELEMENTAL_BURST, Element::Hydro, 0.25);
    ai.flat_dmg = sim.char_stat(c, st::EM) + a4(sim, c);
    let ap = sim.combat.circle_on_target(Pos::Target(TargetRef::Enemy(*e)), None, 1.5);
    sim.queue_attack(ai, ap, 0, BALL_DELAY, vec![]);
}

impl Kit for Aino {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        let cons = sim.chars[c].cons;
        if cons >= 2 {
            sim.subscribe(Ev::EnemyHit, "aino-c2", c, c2);
        }
        for i in 0..sim.chars.len() {
            if cons >= 1 {
                let m = Mod::stat("aino-c1-buff", -1, Some(st::EM), (c, i), |sim, &(c, i)| {
                    ((i == c || sim.player.active == i) && sim.status_active(c, C1_KEY)).then(|| one_stat(st::EM, 80.0))
                });
                sim.add_mod(i, m);
            }
            if cons >= 6 {
                let m = Mod::react("aino-c6-buff", -1, (c, i), |sim, ai, &(c, i)| {
                    let of = tag::is_lunar(ai.attack_tag) || matches!(ai.attack_tag, tag::EC | tag::BLOOM | tag::BOUNTIFUL_CORE);
                    let on = of && sim.player.active == i && sim.status_active(c, C6_KEY);
                    num(if !on { 0.0 } else if sim.moonsign_level() >= 2 { 0.35 } else { 0.15 })
                });
                sim.add_mod(i, m);
            }
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let hits: &[(i32, f64)] = [&[(23, 0.1)][..], &[(20, 0.1)], &[(35, 0.0), (43, 0.08)]][n];
        for (i, &(h, halt)) in hits.iter().enumerate() {
            let mut ai = melee_hit(c, n, StrikeType::Blunt, t::ATTACK[n][i][sim.chars[c].talent_attack() as usize], halt);
            ai.poise_dmg = [88.923, 88.512, 48.3][n];
            ai.can_be_defense_halted = halt > 0.0;
            let ap = match (n, i) {
                (2, 0) => sim.box_on_player(Some(pt(0.0, -1.0)), 2.5, 3.5),
                (1, _) => sim.circle_on_player(Some(pt(0.0, 0.8)), 2.0),
                _ => sim.circle_on_player(Some(pt(0.0, 0.5)), 2.0),
            };
            super::queue_own_hit(sim, c, ai, ap, h, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], hits[hits.len() - 1].0);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_skill() as usize;
        for (i, h) in [15, 33].into_iter().enumerate() {
            let mut ai = hit(c, format!("Musecatcher {i}"), tag::ELEMENTAL_ART, Element::Hydro, t::SKILL[i][lvl]);
            ai.icd_tag = icd::TAG_ELEMENTAL_ART;
            let ap = if i == 0 {
                sim.combat.circle_on_target(sim.primary(), Some(pt(0.0, 0.0)), 1.2)
            } else {
                ai.strike_type = StrikeType::Blunt;
                ai.poise_dmg = 60.0;
                ai.hitlag_halt_frames = 0.03 * 60.0;
                ai.hitlag_factor = 0.01;
                sim.circle_on_player(Some(pt(0.0, 1.2)), 3.5)
            };
            super::queue_own_hit(sim, c, ai, ap, h, vec![cb(c, particles), cb(c, c4)]);
        }
        sim.set_cd_with_delay(c, Action::Skill, 600, 13);
        c1(sim, c);
        use Action::*;
        Ok(abil_info(table(52, &[(Attack, 50), (Burst, 50), (Dash, 39), (Jump, 38), (Walk, 50), (Swap, 49)]), 38, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let fast = sim.chars[c].ascension >= 1 && sim.moonsign_level() >= 2;
        let area = sim.circle_on_player(None, 10.0);
        for i in (0..852).step_by(if fast { 42 } else { 90 }) {
            sim.add_task((c, fast, area.clone()), ball, i + BURST_START);
        }
        sim.queue_char_task(c, c, |sim, &c| sim.add_status(c, BURST_KEY, 840, false), BURST_START);
        sim.set_cd(c, Action::Burst, 810);
        sim.consume_energy(c, 5);
        c1(sim, c);
        if sim.chars[c].cons >= 6 {
            sim.add_status(c, C6_KEY, 900, true);
        }
        use Action::*;
        Ok(abil_info(table(60, &[(Attack, 55), (Charge, 55), (Skill, 55), (Dash, 56), (Jump, 56), (Swap, 54)]), 54, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" => 24,
            "yelan-n0" => 16,
            _ => 0,
        }
    }
}
