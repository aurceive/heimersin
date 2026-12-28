//! Yanfei (pyro, catalyst): seals make her charged attack stronger, wider and cheaper.
//! Plunging attacks are not here: in gcsim she only plunges with the help of Xianyun.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, abil_info_offset, attack_info, hit, normal_cancel, one_stat, set, table};
use crate::num::num;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, Pos, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::shield::{Shield, ShieldType};
use crate::sim::tables::{icd, yanfei as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Yanfei;

#[derive(Clone, Default)]
struct State {
    /// They count only while the status of the seals lasts.
    seals: usize,
    /// The attacks that have already given a seal and the blast of A4.
    sealed: i32,
    blasted: i32,
}

crate::canon_struct!(State { seals } time { sealed, blasted });

const SEAL_KEY: &str = "yanfei-seal";
const BURST_KEY: &str = "yanfei-q";
const PARTICLE_ICD_KEY: &str = "yanfei-particle-icd";
const ATTACK_HITMARKS: [i32; 3] = [12, 16, 37];
const CHARGE_HITMARK: i32 = 63;

fn attack_frames() -> [Frames; 3] {
    let f = |hit, all, charge| set(normal_cancel(hit, all), Action::Charge, charge);
    [f(12, 26, 21), f(16, 28, 16), f(37, 73, 42)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 80.0;
    ch.normal_hit_num = 3;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.body = super::body("yanfei");
    ch.state = Box::new(State { sealed: -1, blasted: -1, ..State::default() });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn seals(sim: &Sim, c: usize) -> usize {
    if sim.status_active(c, SEAL_KEY) { sim.kit_state_ref::<State>(c).seals } else { 0 }
}

/// Adds `n` seals, three at most and four with C6, and renews the time of all.
fn add_seals(sim: &mut Sim, c: usize, n: usize) {
    let most = if sim.chars[c].cons >= 6 { 4 } else { 3 };
    let have = (seals(sim, c) + n).min(most);
    st_of(sim, c).seals = have;
    sim.add_status(c, SEAL_KEY, 600, true);
}

/// The skill and the burst give all the seals.
fn all_seals(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    let src = a.atk.source_frame;
    if a.target.kind() == TargetKind::Enemy && std::mem::replace(&mut st_of(sim, c).sealed, src) != src {
        add_seals(sim, c, 4);
    }
}

fn one_seal(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    let src = a.atk.source_frame;
    if a.target.kind() == TargetKind::Enemy && sim.player.active == c && std::mem::replace(&mut st_of(sim, c).sealed, src) != src {
        add_seals(sim, c, 1);
    }
}

/// A seal comes every second of the burst.
fn burst_seal(sim: &mut Sim, &c: &usize) {
    if sim.status_active(c, BURST_KEY) {
        add_seals(sim, c, 1);
        sim.add_task(c, burst_seal, 60);
    }
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 12, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("yanfei", 3.0, Element::Pyro, d);
    }
}

/// A4: a critical charged attack brings a blast.
fn a4(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    let src = a.atk.source_frame;
    if a.target.kind() != TargetKind::Enemy || sim.player.active != c || st_of(sim, c).blasted == src || !sim.crit_proc("yanfei-a4", 1.0) {
        return;
    }
    st_of(sim, c).blasted = src;
    let mut ai = hit(c, "Blazing Eye (A4)", tag::EXTRA, Element::Pyro, 0.8);
    ai.hitlag_factor = 0.05;
    ai.can_be_defense_halted = true;
    let ap = sim.combat.circle_on_target(Pos::Target(a.target), None, 3.5);
    sim.queue_attack(ai, ap, 10, 10, vec![]);
}

impl Kit for Yanfei {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::CharacterSwap, "yanfei-exit", c, |sim, a, &c| {
            if matches!(a, Args::Swap { prev, .. } if *prev == c) {
                sim.delete_mod(c, SEAL_KEY);
                sim.delete_mod(c, BURST_KEY);
            }
        });
        if sim.chars[c].cons >= 2 && sim.flags.damage_mode {
            let m = Mod::attack("yanfei-c2", -1, (), |sim, a, target, _| {
                let TargetRef::Enemy(e) = target else { return None };
                let e = &sim.combat.enemies[e];
                (a.info.attack_tag == tag::EXTRA && e.hp / e.max_hp < 0.5).then(|| one_stat(st::CR, 0.2))
            });
            sim.add_mod(c, m);
        }
        Ok(())
    }

    fn action_stam(&self, sim: &Sim, c: usize, a: Action, _p: &Params) -> f64 {
        match a {
            Action::Charge => 50.0 * (1.0 - if sim.chars[c].cons >= 1 { 0.25 } else { 0.15 } * seals(sim, c) as f64),
            _ => sim.default_action_stam(c, a),
        }
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let h = ATTACK_HITMARKS[n];
        let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Pyro, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.75);
        sim.queue_attack(ai, ap, h, h + p.get("travel").copied().unwrap_or(10) as i32, vec![cb(c, one_seal)]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = seals(sim, c);
        if sim.chars[c].ascension >= 1 {
            sim.add_mod(c, Mod::stat_const("yanfei-a1", 360, Some(st::PYROP), one_stat(st::PYROP, 0.05 * n as f64)).hitlag());
        }
        let mut ai = hit(c, "Charge Attack", tag::EXTRA, Element::Pyro, t::CHARGE[n][sim.chars[c].talent_attack() as usize]);
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 80.0;
        let windup = if matches!(sim.current_state(), AnimState::Idle | AnimState::Swap) { 0 } else { 16 };
        let ap = sim.combat.circle_on_target(sim.primary(), None, [2.5, 3.0, 3.5, 4.0, 4.0][n]);
        let blast = if sim.chars[c].ascension >= 4 { cb(c, a4) } else { None };
        let h = CHARGE_HITMARK - windup;
        sim.queue_attack(ai, ap, h, h, vec![blast]);
        sim.add_task(c, |sim, &c| sim.delete_mod(c, SEAL_KEY), 1);
        use Action::*;
        let f = table(79, &[(Charge, 78), (Skill, 63), (Burst, 63), (Dash, 51), (Jump, 49), (Swap, 59)]);
        Ok(abil_info_offset(f, 49, -windup, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Signed Edict", tag::ELEMENTAL_ART, Element::Pyro, t::SKILL[sim.chars[c].talent_skill() as usize]);
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 120.0;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 3.5);
        sim.queue_attack(ai, ap, 0, 32, vec![cb(c, particles), cb(c, all_seals)]);
        sim.set_cd_with_delay(c, Action::Skill, 540, 28);
        use Action::*;
        Ok(abil_info(table(46, &[(Charge, 35), (Burst, 43), (Dash, 29), (Jump, 34), (Swap, 44)]), 29, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let l = sim.chars[c].talent_burst() as usize;
        let m = Mod::attack(BURST_KEY, 900, t::BURST_BONUS[l], |_, a, _, &v| (a.info.attack_tag == tag::EXTRA).then(|| one_stat(st::DMGP, v)));
        sim.add_mod(c, m.hitlag());
        let mut ai = hit(c, "Done Deal", tag::ELEMENTAL_BURST, Element::Pyro, t::BURST[l]);
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 200.0;
        ai.durability = 50.0;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        let ap = sim.circle_on_player(None, 6.5);
        sim.queue_attack(ai, ap, 0, 24, vec![cb(c, all_seals)]);
        sim.add_task(c, burst_seal, 60);
        if sim.chars[c].cons >= 4 {
            let (src, hp) = (sim.f, sim.char_max_hp(c) * 0.45);
            sim.add_shield(Shield {
                owner: c,
                target: -1,
                typ: ShieldType::YanfeiC4,
                name: "Supreme Amnesty (Shield)",
                src,
                ele: Element::Pyro,
                hp,
                em_bonus: num(0.0),
                expires: src + 900,
            });
        }
        sim.set_cd(c, Action::Burst, 1200);
        sim.consume_energy(c, 5);
        use Action::*;
        Ok(abil_info(table(58, &[(Charge, 47), (Skill, 55), (Dash, 33), (Jump, 32), (Swap, 46)]), 32, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 4 } else { 0 }
    }
}
