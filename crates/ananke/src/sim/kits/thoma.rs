//! Thoma (pyro, polearm): a shield that every hit of his burst makes thicker; the burst answers to normal attacks.

use std::collections::BTreeMap;

use super::watcher::{Watcher, watch};
use super::{PLAYER, abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, queue_own_hit, set, table};
use crate::num::{Num, num};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, cb};
use crate::sim::event::Ev;
use crate::sim::mods::Mod;
use crate::sim::shield::{Shield, ShieldType};
use crate::sim::tables::{icd, thoma as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Thoma;

#[derive(Clone, Default)]
struct State {
    /// Stacks of shield strength (A1).
    stacks: i32,
    /// The last collapse has already given its shield.
    shielded: bool,
}

crate::canon_struct!(State { stacks, shielded });

const BURST_KEY: &str = "thoma-q";
const BURST_ICD_KEY: &str = "thoma-q-icd";
const A1_KEY: &str = "thoma-a1";
const A1_ICD_KEY: &str = "thoma-a1-icd";
const PARTICLE_ICD_KEY: &str = "thoma-particle-icd";

const ATTACK_HITMARKS: [&[i32]; 4] = [&[13], &[18], &[10, 23], &[20]];
const CHARGE_HITMARK: i32 = 27;

static COLLAPSE: Watcher =
    Watcher { status: BURST_KEY, icd: Some(BURST_ICD_KEY), delay: "xingqiu-n0", every: 60, on_active: false, fire: collapse };

fn attack_frames() -> [Frames; 4] {
    use Action::*;
    [set(normal_cancel(13, 21), Attack, 20), set(normal_cancel(18, 27), Charge, 25), set(normal_cancel(23, 32), Attack, 31), normal_cancel(20, 58)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 80.0;
    ch.normal_hit_num = 4;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.body = super::body("thoma");
    ch.state = Box::new(State::default());
    Ok(())
}

/// A shield from the skill replaces a weaker one, a shield from the burst adds to it.
fn shield(sim: &mut Sim, c: usize, name: &'static str, mut hp: Num, adds: bool) {
    if sim.chars[c].ascension >= 1 && !sim.status_active(c, A1_ICD_KEY) {
        let s = sim.kit_state::<State>(c);
        s.stacks = (s.stacks + 1).min(5);
        let strength = 0.05 * s.stacks as f64;
        sim.add_status(c, A1_ICD_KEY, 18, true);
        sim.add_shield_bonus(A1_KEY, 360, strength);
    }
    if let Some(old) = sim.shields.list.iter().find(|s| s.typ == ShieldType::ThomaSkill).map(|s| s.hp) {
        let l = sim.chars[c].talent_skill() as usize;
        let most = sim.char_max_hp(c) * t::SHIELDPPMAX[l] + t::SHIELDFLATMAX[l];
        hp = if adds { hp + old } else { hp.max(old) }.min(most);
    }
    let come = |sim: &mut Sim, &(c, name, hp): &(usize, &'static str, Num)| {
        let (src, expires) = (sim.f, sim.f + 480);
        sim.add_shield(Shield { owner: c, target: -1, typ: ShieldType::ThomaSkill, name, src, ele: Element::Pyro, hp, em_bonus: num(0.0), expires });
    };
    sim.add_task((c, name, hp), come, 1);
    if sim.chars[c].cons >= 6 {
        for i in 0..sim.chars.len() {
            let m = Mod::attack("thoma-c6", 360, (), |_, a, _, _| {
                matches!(a.info.attack_tag, tag::NORMAL | tag::EXTRA | tag::PLUNGE).then(|| one_stat(st::DMGP, 0.15))
            });
            sim.add_mod(i, m.hitlag());
        }
    }
}

/// Fiery Collapse: the hit that the burst sends after a normal attack.
fn collapse(sim: &mut Sim, c: usize) {
    let l = sim.chars[c].talent_burst() as usize;
    let mut ai = hit(c, "Fiery Collapse", tag::ELEMENTAL_BURST, Element::Pyro, t::BURSTPROC[l]);
    ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
    if sim.chars[c].ascension >= 4 {
        ai.flat_dmg = 0.022 * sim.char_max_hp(c);
    }
    sim.kit_state::<State>(c).shielded = false;
    let ap = sim.box_on_player(None, 4.5, 8.0);
    let landed = |sim: &mut Sim, _: &AttackCb<'_>, &c: &usize| {
        if !std::mem::replace(&mut sim.kit_state::<State>(c).shielded, true) {
            let l = sim.chars[c].talent_burst() as usize;
            let hp = sim.char_max_hp(c) * t::BURSTSHIELDPP[l] + t::BURSTSHIELDFLAT[l];
            shield(sim, c, "Thoma Burst", hp, true);
        }
    };
    sim.queue_attack(ai, ap, 0, 11, vec![cb(c, landed)]);
    sim.add_status(c, BURST_ICD_KEY, 60, true);
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 18, true);
        let n = if sim.roll("thoma-particles", 0.5) { 4.0 } else { 3.0 };
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("thoma", n, Element::Pyro, d);
    }
}

/// C1 shortens both cooldowns when a shielded character is hit; as in gcsim, that always happens.
impl Kit for Thoma {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension >= 1 {
            sim.subscribe(Ev::CharacterSwap, "thoma-a1-swap", c, |sim, _, &c| {
                sim.kit_state::<State>(c).stacks = 0;
                sim.shields.bonus.retain(|b| b.0 != A1_KEY);
            });
        }
        watch(sim, c, &COLLAPSE);
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let ap = match n {
            0 | 1 => sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, 0.8)), 2.0, 270.0),
            2 => sim.box_on_player(Some(pt(0.0, -1.0)), 2.6, 3.5),
            _ => sim.box_on_player(Some(pt(0.0, 0.5)), 2.2, 6.5),
        };
        let strike = if n == 3 { StrikeType::Spear } else { StrikeType::Slash };
        for (i, &h) in ATTACK_HITMARKS[n].iter().enumerate() {
            let mut ai = melee_hit(c, n, strike, t::ATTACK[n][i][sim.chars[c].talent_attack() as usize], [0.06, 0.09, 0.0, 0.0][n]);
            ai.can_be_defense_halted = n < 2;
            queue_own_hit(sim, c, ai, ap.clone(), h, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n][ATTACK_HITMARKS[n].len() - 1]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Charge", tag::EXTRA, Element::Physical, t::CHARGED[sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_EXTRA_ATTACK;
        ai.icd_group = icd::GROUP_POLE_EXTRA_ATTACK;
        ai.strike_type = StrikeType::Spear;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        ai.is_deployable = true;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.8);
        sim.queue_attack(ai, ap, CHARGE_HITMARK, CHARGE_HITMARK, vec![]);
        use Action::*;
        Ok(abil_info(table(64, &[(Dash, 34), (Jump, 34), (Swap, 63)]), CHARGE_HITMARK, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        const SHIELD: i32 = 9;
        const HITMARK: i32 = 11;
        let come = |sim: &mut Sim, &c: &usize| {
            let l = sim.chars[c].talent_skill() as usize;
            let hp = sim.char_max_hp(c) * t::SHIELDPP[l] + t::SHIELDFLAT[l];
            shield(sim, c, "Thoma Skill", hp, false);
        };
        sim.add_task(c, come, SHIELD);
        let mut ai = hit(c, "Blazing Blessing", tag::ELEMENTAL_ART, Element::Pyro, t::SKILL[sim.chars[c].talent_skill() as usize]);
        ai.strike_type = StrikeType::Slash;
        ai.hitlag_halt_frames = 3.6;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        let ap = sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, 1.0)), 3.0, 270.0);
        sim.queue_attack(ai, ap, HITMARK, HITMARK, vec![cb(c, particles)]);
        sim.add_task((), |sim, _| sim.self_infusion(Element::Pyro, 25.0, 30), SHIELD);
        let cd = if sim.chars[c].cons >= 1 { 720 } else { 900 };
        sim.set_cd_with_delay(c, Action::Skill, cd, SHIELD);
        use Action::*;
        Ok(abil_info(table(46, &[(Dash, 32), (Jump, 32), (Swap, 44)]), 32, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        const HITMARK: i32 = 40;
        let mut ai = hit(c, "Crimson Ooyoroi", tag::ELEMENTAL_BURST, Element::Pyro, t::BURST[sim.chars[c].talent_burst() as usize]);
        ai.durability = 50.0;
        let ap = sim.circle_on_player(None, 4.0);
        sim.queue_attack(ai, ap, HITMARK, HITMARK, vec![]);
        let cons = sim.chars[c].cons;
        sim.add_status(c, BURST_KEY, if cons >= 2 { 1080 } else { 900 }, true);
        if cons >= 4 {
            sim.add_task(c, |sim, &c| sim.add_energy(c, "thoma-c4", 15.0), 8);
        }
        sim.set_cd(c, Action::Burst, if cons >= 1 { 1020 } else { 1200 });
        sim.consume_energy(c, 7);
        use Action::*;
        Ok(abil_info(table(58, &[(Attack, 57), (Skill, 56), (Dash, 57), (Swap, 56)]), 56, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 11 } else { 0 }
    }
}
