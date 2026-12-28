//! Alhaitham (dendro, sword): up to three mirrors turn his attacks into dendro and answer them with projection attacks.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, abil_info_offset, attack_info, falls, hit, melee_hit, normal_cancel, one_stat, pt, set, table};
use crate::num::num;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackCb, AttackInfo, Snapshot, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::tables::{alhaitham as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Alhaitham;

#[derive(Clone, Default)]
struct State {
    mirrors: i32,
    /// The frame from which the mirrors now run out, −1 without them.
    from: i32,
    /// The C2 stack that the next mirror renews.
    c2: usize,
}

crate::canon_struct!(State { mirrors, c2 } time { from });

const A1_ICD_KEY: &str = "alhaitham-a1-icd";
const C1_ICD_KEY: &str = "alhaitham-c1-icd";
const C2_KEYS: [&str; 4] = ["alhaitham-c2-1-stack", "alhaitham-c2-2-stack", "alhaitham-c2-3-stack", "alhaitham-c2-4-stack"];
const C6_KEY: &str = "alhaitham-c6";
const PROJECTION_ICD_KEY: &str = "alhaitham-projection-icd";
const PARTICLE_ICD_KEY: &str = "alhaitham-particle-icd";

/// A mirror runs out in this many frames, then the next one.
const MIRROR_FRAMES: i32 = 233;
const MAX_MIRRORS: i32 = 3;

fn attack_frames() -> [Frames; 5] {
    use Action::*;
    let f = |hit, all, attack, charge| set(set(normal_cancel(hit, all), Attack, attack), Charge, charge);
    [f(11, 29, 15, 23), f(13, 31, 22, 25), f(29, 55, 44, 45), f(21, 51, 30, 37), set(normal_cancel(35, 90), Attack, 67)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 70.0;
    ch.normal_hit_num = 5;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.body = super::body("alhaitham");
    ch.state = Box::new(State { from: -1, ..Default::default() });
    Ok(())
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

// --- mirrors ---

fn gain(sim: &mut Sim, c: usize, count: i32) {
    if count == 0 {
        return;
    }
    let f = sim.f;
    let had = state(sim, c).mirrors;
    let extra = (had + count - MAX_MIRRORS).max(0);
    let s = st_of(sim, c);
    s.mirrors = (had + count).min(MAX_MIRRORS);
    // the first mirror and every extra one start the time anew
    if had == 0 || extra > 0 && s.from != f {
        s.from = f;
        sim.add_task((c, At(f)), runs_out, MIRROR_FRAMES);
    }
    if sim.chars[c].cons >= 2 {
        for _ in 0..count {
            let s = st_of(sim, c);
            let key = C2_KEYS[s.c2];
            s.c2 = (s.c2 + 1) % C2_KEYS.len();
            sim.add_mod(c, Mod::stat_const(key, 480, Some(st::EM), one_stat(st::EM, 50.0)).hitlag());
        }
    }
    if sim.chars[c].cons >= 6 {
        for _ in 0..extra {
            if !sim.extend_status(c, C6_KEY, 360) {
                let mut m = zero_stats();
                (m[st::CR], m[st::CD]) = (num(0.1), num(0.7));
                sim.add_mod(c, Mod::stat_const(C6_KEY, 360, None, m).hitlag());
            }
        }
    }
}

fn runs_out(sim: &mut Sim, &(c, At(from)): &(usize, At)) {
    let s = st_of(sim, c);
    if s.from != from || s.mirrors == 0 {
        return;
    }
    s.mirrors -= 1;
    if s.mirrors > 0 {
        sim.add_task((c, At(from)), runs_out, MIRROR_FRAMES);
    }
}

fn skill_mirrors(sim: &mut Sim, &c: &usize) {
    let count = if state(sim, c).mirrors == 0 { 2 } else { 1 };
    gain(sim, c, count);
}

/// A1: a charged or plunging attack brings a mirror, before the projection attack counts them.
fn a1(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && sim.chars[c].ascension >= 1 && sim.status_duration(A1_ICD_KEY) == 0 {
        sim.add_global_status(A1_ICD_KEY, 720);
        gain(sim, c, 1);
    }
}

fn projection(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    let mirrors = state(sim, c).mirrors as usize;
    if mirrors == 0 || a.target.kind() != TargetKind::Enemy || sim.player.active != c || sim.status_active(c, PROJECTION_ICD_KEY) {
        return;
    }
    let lvl = sim.chars[c].talent_skill() as usize;
    let mut ai = hit(c, format!("Chisel-Light Mirror: Projection Attack {mirrors}"), tag::ELEMENTAL_ART, Element::Dendro, t::MIRROR_ATK[lvl]);
    ai.icd_tag = icd::TAG_ELEMENTAL_ART;
    ai.icd_group = icd::GROUP_ALHAITHAM_PROJECTION_ATTACK;
    ai.strike_type = if mirrors == 3 { StrikeType::Spear } else { StrikeType::Slash };
    ai.flat_dmg = sim.char_stat(c, st::EM) * t::MIRROR_EM[lvl];
    // one and two mirrors come from the left or from the right
    let right = mirrors < 3 && sim.roll("alhaitham-mirrors", 0.5);
    let (ap, snapshot, hitmarks): (_, i32, &[i32]) = match mirrors {
        3 => (sim.circle_on_player(Some(pt(0.0, 4.0)), 4.0), 26, &[32, 41, 51]),
        2 => (sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, -0.1)), 5.5, 180.0), 22, if right { &[26, 35] } else { &[28, 37] }),
        _ => (sim.box_on_player(None, 7.0, 3.0), 20, if right { &[40] } else { &[39] }),
    };
    for &h in hitmarks {
        sim.queue_attack(ai.clone(), ap.clone(), snapshot, h, vec![cb(c, c1), cb(c, particles)]);
    }
    sim.add_status(c, PROJECTION_ICD_KEY, 96, true);
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 90, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("alhaitham", 1.0, Element::Dendro, d);
    }
}

fn c1(sim: &mut Sim, _: &AttackCb<'_>, &c: &usize) {
    if sim.chars[c].cons >= 1 && !sim.status_active(c, C1_ICD_KEY) {
        sim.reduce_action_cooldown(c, Action::Skill, 72);
        sim.add_status(c, C1_ICD_KEY, 60, true);
    }
}

fn plunge_hit(sim: &mut Sim, c: usize, h: i32) {
    let mut ai = hit(c, "Low Plunge Attack", tag::PLUNGE, Element::Dendro, t::LOW_PLUNGE[sim.chars[c].talent_attack() as usize]);
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = 100.0;
    let ap = sim.circle_on_player(Some(pt(0.0, 1.0)), 3.0);
    sim.queue_attack(ai, ap, h, h, vec![cb(c, a1), cb(c, projection)]);
}

impl Kit for Alhaitham {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::CharacterSwap, "alhaitham-exit", c, |sim, a, &c| {
            if matches!(a, Args::Swap { prev, .. } if *prev == c) {
                let s = st_of(sim, c);
                (s.mirrors, s.from) = (0, -1);
            }
        });
        if sim.chars[c].ascension >= 4 {
            let m = Mod::attack("alhaitham-a4", -1, c, |sim, a, _, &c| {
                let his = a.info.attack_tag == tag::ELEMENTAL_BURST || a.info.icd_group == icd::GROUP_ALHAITHAM_PROJECTION_ATTACK;
                his.then(|| one_stat(st::DMGP, (sim.char_stat(c, st::EM) * 0.001).min(1.0)))
            });
            sim.add_mod(c, m);
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        // hitmarks with the hitlag of each
        let hits: &[(i32, f64)] = [&[(11, 0.02)][..], &[(13, 0.02)], &[(15, 0.0), (29, 0.02)], &[(21, 0.0)], &[(35, 0.02)]][n];
        let strike = if n == 1 { StrikeType::Spear } else { StrikeType::Slash };
        let ap = match n {
            0 => sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, -0.1)), 2.5, 180.0),
            1 => sim.box_on_player(Some(pt(0.0, -0.1)), 2.0, 2.5),
            2 => sim.box_on_player(None, 2.0, 3.0),
            3 => sim.box_on_player(None, 3.0, 4.5),
            _ => sim.circle_on_player(Some(pt(0.0, 2.2)), 2.5),
        };
        for (i, &(h, halt)) in hits.iter().enumerate() {
            let mut ai = melee_hit(c, n, strike, t::ATTACK[n][i][sim.chars[c].talent_attack() as usize], halt);
            ai.can_be_defense_halted = halt > 0.0;
            sim.queue_attack(ai, ap.clone(), h, h, vec![cb(c, projection)]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], hits[hits.len() - 1].0);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        for (i, h) in [19, 27].into_iter().enumerate() {
            let mut ai = hit(c, format!("Charge {i}"), tag::EXTRA, Element::Physical, t::CHARGE[i][sim.chars[c].talent_attack() as usize]);
            ai.icd_tag = icd::TAG_EXTRA_ATTACK;
            ai.icd_group = icd::GROUP_ALHAITHAM_EXTRA_ATTACK;
            ai.strike_type = StrikeType::Slash;
            let ap = sim.circle_on_player(None, 2.5);
            sim.queue_attack(ai, ap, h, h, vec![cb(c, a1), cb(c, projection)]);
        }
        use Action::*;
        Ok(abil_info(table(64, &[(Attack, 50), (Skill, 50), (Burst, 50), (Dash, 27), (Jump, 27), (Swap, 48)]), 27, AnimState::ChargeAttack))
    }

    fn fall(&self, sim: &mut Sim, c: usize, p: &Params, high: bool) -> KResult<ActionInfo> {
        let level = sim.chars[c].talent_attack() as usize;
        let fall = falls::of("alhaitham").unwrap();
        Ok(falls::land(sim, c, p, high, &fall, level, |_, _| vec![cb(c, a1), cb(c, projection)]))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        let hold = p.get("hold").copied().unwrap_or(0) == 1;
        // when the mirrors appear, the hit, its distance, and what can follow and when
        let (name, mirrors, h, y, f, first) = if hold {
            ("Universality: An Elaboration on Form (Hold)", 23, 28, 2.0, table(87, &[(Attack, 86), (LowPlunge, 35), (Skill, 80), (Walk, 86), (Swap, 85)]), 35)
        } else {
            ("Universality: An Elaboration on Form", 15, 19, 1.0, table(44, &[(Attack, 27), (Skill, 28), (Burst, 28), (Dash, 33), (Jump, 33), (Swap, 36)]), 27)
        };
        sim.add_task(c, skill_mirrors, mirrors);
        let lvl = sim.chars[c].talent_skill() as usize;
        let mut ai = hit(c, name, tag::ELEMENTAL_ART, Element::Dendro, t::RUSH_ATK[lvl]);
        ai.flat_dmg = sim.char_stat(c, st::EM) * t::RUSH_EM[lvl];
        ai.hitlag_halt_frames = 0.04 * 60.0;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), Some(pt(0.0, y)), 2.25);
        sim.queue_attack(ai, ap, h, h, vec![]);
        sim.set_cd_with_delay(c, Skill, 18 * 60, mirrors);
        Ok(abil_info(f, first, AnimState::Skill))
    }

    fn low_plunge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let last = &sim.player.last_action;
        if last.typ != Action::Skill || last.param.get("hold") != Some(&1) {
            return falls::plunge(self, sim, c, p, false);
        }
        let skip = if p.get("short").copied().unwrap_or(0) > 0 { 20 } else { 0 };
        plunge_hit(sim, c, 38 - skip);
        use Action::*;
        Ok(abil_info_offset(table(70, &[(Attack, 49), (Skill, 50), (Burst, 50), (Dash, 40), (Swap, 58)]), 40, -skip, AnimState::PlungeAttack))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_burst() as usize;
        let mut ai = hit(c, "Particular Field: Fetters of Phenomena", tag::ELEMENTAL_BURST, Element::Dendro, t::BURST_ATK[lvl]);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        ai.flat_dmg = sim.char_stat(c, st::EM) * t::BURST_EM[lvl];
        let mirrors = std::mem::take(&mut st_of(sim, c).mirrors);
        let ap = sim.circle_on_player(Some(pt(0.0, 7.1)), 6.8);
        for i in 0..4 + 2 * mirrors {
            sim.queue_attack(ai.clone(), ap.clone(), 67, 94 + i * 21, vec![]);
        }
        sim.consume_energy(c, 6);
        sim.set_cd(c, Action::Burst, 18 * 60);
        let cons = sim.chars[c].cons;
        if cons >= 4 && mirrors > 0 {
            for i in (0..sim.chars.len()).filter(|&i| i != c) {
                sim.add_mod(i, Mod::stat_const("alhaitham-c4-loss", 900, Some(st::EM), one_stat(st::EM, 30.0 * mirrors as f64)).hitlag());
            }
        }
        let back = if cons >= 6 { MAX_MIRRORS } else { MAX_MIRRORS - mirrors };
        let come_back = |sim: &mut Sim, &(c, back): &(usize, i32)| {
            if sim.player.active != c || back == 0 {
                return;
            }
            gain(sim, c, back);
            if sim.chars[c].cons >= 4 {
                sim.add_mod(c, Mod::stat_const("alhaitham-c4-gain", 900, Some(st::DENDROP), one_stat(st::DENDROP, 0.1 * back as f64)).hitlag());
            }
        };
        sim.queue_char_task(c, (c, back), come_back, 184);
        use Action::*;
        Ok(abil_info(table(91, &[(Attack, 88), (Skill, 89), (Dash, 89), (Walk, 89), (Swap, 87)]), 87, AnimState::Burst))
    }

    /// Mirrors turn his attacks into dendro, and no infusion can change that.
    fn snapshot(&self, sim: &mut Sim, c: usize, ai: &mut AttackInfo) -> Snapshot {
        let s = sim.default_snapshot(c, ai);
        if matches!(ai.attack_tag, tag::NORMAL | tag::EXTRA | tag::PLUNGE) && state(sim, c).mirrors > 0 {
            ai.element = Element::Dendro;
        }
        s
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        match fields[0].as_str() {
            "mirrors" => Ok(Value::Int(state(sim, c).mirrors as i64)),
            "c2-stacks" => Ok(Value::Int(C2_KEYS.iter().filter(|k| sim.status_active(c, k)).count() as i64)),
            _ => Err(format!("invalid character condition: .{}.{}", sim.chars[c].key, fields.join("."))),
        }
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" => 14,
            "yelan-n0" => 7,
            _ => 0,
        }
    }
}
