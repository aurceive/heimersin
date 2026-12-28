//! Keqing (electro, sword): she throws a stiletto and jumps to it, and then her weapon is electro for a while.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, queue_own_hit, set, table};
use crate::sim::action::{ActionInfo, Frames, normalized_fn};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, CbFn, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, keqing as t};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, StrikeType, TargetKind, st, tag, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Keqing;

const STILETTO_KEY: &str = "keqingstiletto";
const PARTICLE_ICD_KEY: &str = "keqing-particle-icd";
const C2_ICD_KEY: &str = "keqing-c2-icd";

const ATTACK_HITMARKS: [&[i32]; 5] = [&[10], &[10], &[14], &[11, 21], &[22]];
const CHARGE_HITMARKS: [i32; 2] = [21, 24];

fn attack_frames() -> [Frames; 5] {
    let f = |hit, all, attack| set(normal_cancel(hit, all), Action::Attack, attack);
    [f(10, 19, 15), f(10, 24, 16), f(14, 36, 27), f(21, 58, 31), normal_cancel(22, 66)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 40.0;
    ch.normal_hit_num = 5;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("keqing");
    Ok(())
}

/// C2: a hit on an enemy with electro may bring a particle.
fn c2(sim: &Sim, c: usize) -> Option<CbFn> {
    if sim.chars[c].cons < 2 {
        return None;
    }
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || sim.player.active != c || !sim.aura_contains(a.target, Element::Electro) || sim.status_active(c, C2_ICD_KEY) {
            return;
        }
        if sim.roll("keqing-c2", 0.5) {
            sim.add_status(c, C2_ICD_KEY, 300, true);
            let d = sim.chars[c].particle_delay;
            sim.queue_particle("keqing-c2", 1.0, Element::Electro, d);
        }
    })
}

/// C6: each kind of her actions gives its own bonus.
fn c6(sim: &mut Sim, c: usize, key: &'static str) {
    if sim.chars[c].cons >= 6 {
        sim.add_mod(c, Mod::stat_const(key, 480, Some(st::ELECTROP), one_stat(st::ELECTROP, 0.06)).hitlag());
    }
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 36, true);
        let n = if sim.roll("keqing-particles", 0.5) { 3.0 } else { 2.0 };
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("keqing", n, Element::Electro, d);
    }
}

/// She jumps to the stiletto.
fn recast(sim: &mut Sim, c: usize) -> ActionInfo {
    const HITMARK: i32 = 16;
    if sim.chars[c].cons >= 1 {
        let mut ai = hit(c, "Stellar Restoration (C1)", tag::ELEMENTAL_ART_HOLD, Element::Electro, 0.5);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        let start = sim.circle_on_player(None, 2.0);
        let end = sim.combat.circle_hit(PLAYER, sim.primary(), Some(pt(0.0, 1.5)), 2.0);
        sim.queue_attack(ai.clone(), start, 3, 3, vec![]);
        sim.queue_attack(ai, end, HITMARK, HITMARK, vec![]);
    }
    let mut ai = hit(c, "Stellar Restoration (Slashing)", tag::ELEMENTAL_ART, Element::Electro, t::SKILL_PRESS[sim.chars[c].talent_skill() as usize]);
    ai.icd_tag = icd::TAG_ELEMENTAL_ART;
    ai.strike_type = StrikeType::Slash;
    ai.durability = 50.0;
    ai.hitlag_halt_frames = 5.4;
    ai.hitlag_factor = 0.01;
    let ap = sim.circle_on_player(Some(pt(0.0, 1.0)), 3.0);
    sim.queue_attack(ai, ap, HITMARK, HITMARK, vec![cb(c, particles)]);
    if sim.chars[c].ascension >= 1 {
        sim.infuse_weapon(c, "keqing-a1", Element::Electro, 320, &[tag::NORMAL, tag::EXTRA, tag::PLUNGE]);
    }
    sim.delete_mod(c, STILETTO_KEY);
    use Action::*;
    abil_info(table(43, &[(Attack, 42), (Dash, HITMARK), (Jump, HITMARK), (Swap, 42)]), HITMARK, AnimState::Skill)
}

impl Kit for Keqing {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].cons >= 4 {
            let own = |sim: &mut Sim, a: &mut Args<'_>, &(c, on_core): &(usize, bool)| {
                let Args::Hit { target, atk } = a else { return };
                if atk.info.actor == c && (on_core || target.kind() == TargetKind::Enemy) {
                    sim.add_mod(c, Mod::stat_const("keqing-c4", 600, Some(st::ATKP), one_stat(st::ATKP, 0.25)).hitlag());
                }
            };
            use Ev::*;
            for ev in [Overload, ElectroCharged, LunarCharged, Superconduct, StellarConduct, SwirlElectro, CrystallizeElectro, Quicken, Aggravate, Hyperbloom] {
                sim.subscribe(ev, "keqing-c4", (c, ev == Hyperbloom), own);
            }
        }
        Ok(())
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if a == Action::Skill && sim.status_active(c, STILETTO_KEY) {
            return (true, Failure::None);
        }
        sim.default_action_ready(c, a, p)
    }

    fn action_stam(&self, sim: &Sim, c: usize, a: Action, _p: &Params) -> f64 {
        if a == Action::Charge { 25.0 } else { sim.default_action_stam(c, a) }
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let ap = match n {
            0 => sim.combat.box_hit(PLAYER, PLAYER, Some(pt(0.0, 0.0)), 1.5, 2.2),
            // the last one flies to the enemy
            4 => sim.combat.circle_hit(PLAYER, sim.primary(), Some(pt(0.0, 0.0)), 0.8),
            _ => sim.combat.circle_hit(PLAYER, PLAYER, Some(pt(0.0, [0.0, 0.5, 1.0, 0.6][n])), [0.0, 1.5, 1.8, 1.5][n]),
        };
        let c2 = c2(sim, c);
        for (i, &h) in ATTACK_HITMARKS[n].iter().enumerate() {
            let halt = match (n, i) {
                (0 | 1, _) | (3, 1) => 0.03,
                (2, _) => 0.06,
                _ => 0.0,
            };
            let mut ai = melee_hit(c, n, StrikeType::Slash, t::ATTACK[n][i][sim.chars[c].talent_attack() as usize], halt);
            ai.can_be_defense_halted = halt > 0.0;
            queue_own_hit(sim, c, ai, ap.clone(), h, vec![c2.clone()]);
        }
        c6(sim, c, "keqing-c6-attack");
        let f = attack_frames();
        let mut r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n][ATTACK_HITMARKS[n].len() - 1]);
        if n == 0 {
            r.use_normalized_time = Some(normalized_fn((), |next, _| next == Action::Charge));
        }
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let c2 = c2(sim, c);
        for (i, h) in CHARGE_HITMARKS.into_iter().enumerate() {
            let mut ai = hit(c, format!("Charge {i}"), tag::EXTRA, Element::Physical, t::CHARGE[i][sim.chars[c].talent_attack() as usize]);
            ai.icd_tag = icd::TAG_NORMAL_ATTACK;
            ai.strike_type = StrikeType::Slash;
            let ap = sim.circle_on_player(Some(pt(0.0, [1.5, 1.8][i])), [2.2, 2.3][i]);
            sim.queue_attack(ai, ap, h, h, vec![c2.clone()]);
        }
        if sim.status_active(c, STILETTO_KEY) {
            sim.delete_mod(c, STILETTO_KEY);
            let mut ai = hit(c, "Thunderclap Slash", tag::ELEMENTAL_ART, Element::Electro, t::SKILL_C_A[sim.chars[c].talent_skill() as usize]);
            ai.icd_tag = icd::TAG_ELEMENTAL_ART;
            ai.strike_type = StrikeType::Slash;
            ai.durability = 50.0;
            let ap = sim.circle_on_player(None, 2.5);
            for h in CHARGE_HITMARKS {
                sim.queue_attack(ai.clone(), ap.clone(), h, h, vec![cb(c, particles)]);
            }
        }
        c6(sim, c, "keqing-c6-charge");
        use Action::*;
        Ok(abil_info(table(36, &[(Skill, 35), (Burst, 35), (Dash, 24), (Jump, 24), (Swap, 24)]), 24, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if sim.status_active(c, STILETTO_KEY) {
            return Ok(recast(sim, c));
        }
        let ai = hit(c, "Stellar Restoration", tag::ELEMENTAL_ART, Element::Electro, t::SKILL[sim.chars[c].talent_skill() as usize]);
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 1.6);
        sim.queue_attack(ai, ap, 25, 25, vec![]);
        c6(sim, c, "keqing-c6-skill");
        sim.add_status(c, STILETTO_KEY, 320, false);
        sim.set_cd_with_delay(c, Action::Skill, 450, 20);
        use Action::*;
        Ok(abil_info(table(37, &[(Attack, 36), (Skill, 35), (Dash, 21), (Jump, 21), (Swap, 28)]), 21, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if sim.chars[c].ascension >= 4 {
            let mut m = zero_stats();
            (m[st::CR], m[st::ER]) = (crate::num::num(0.15), crate::num::num(0.15));
            sim.add_mod(c, Mod::stat_const("keqing-a4", 480, None, m).hitlag());
        }
        let l = sim.chars[c].talent_burst() as usize;
        let ap = sim.circle_on_player(None, 8.0);
        let slashes = (82..162).step_by(11).map(|h| ("Starward Sword (Consecutive Slash)", t::BURST_DOT[l], h));
        let all = std::iter::once(("Starward Sword (Initial)", t::BURST_INITIAL[l], 56)).chain(slashes);
        for (abil, mult, h) in all.chain([("Starward Sword (Last Attack)", t::BURST_FINAL[l], 197)]) {
            let mut ai = hit(c, abil, tag::ELEMENTAL_BURST, Element::Electro, mult);
            ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
            ai.strike_type = StrikeType::Slash;
            sim.queue_attack(ai, ap.clone(), h, h, vec![]);
        }
        c6(sim, c, "keqing-c6-burst");
        sim.consume_energy(c, 55);
        sim.set_cd_with_delay(c, Action::Burst, 720, 52);
        use Action::*;
        Ok(abil_info(table(124, &[(Attack, 123), (Skill, 123), (Swap, 122)]), 122, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 8 } else { 0 }
    }
}
