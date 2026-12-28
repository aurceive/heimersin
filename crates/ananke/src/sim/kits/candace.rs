//! Candace (hydro, spear): her burst infuses the weapons of the party with hydro and strengthens normal attacks that are
//! not physical. A1 (a resistance) does nothing here. No plunging attacks: gcsim has them only with Xianyun.

use std::collections::BTreeMap;

use super::{abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, set, table, PLAYER};
use crate::num::num;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::shield::{Shield, ShieldType};
use crate::sim::tables::{candace as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, WeaponClass, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Candace;

#[derive(Clone, Default)]
struct State {
    /// Waves of this burst that have already gone, three at most.
    waves: i32,
    /// The last burst: an older one no longer infuses.
    cast: i32,
}

crate::canon_struct!(State { waves } time { cast });

const BURST_KEY: &str = "candace-q";
const C6_ICD_KEY: &str = "candace-c6-icd";
const PARTICLE_ICD_KEY: &str = "candace-particle-icd";
const BURST_HITMARK: i32 = 33;
/// What a counter of an enemy's attack skips of the charged skill.
const PERFECT_SKIP: i32 = 55;

const ATTACK_HITMARKS: [&[i32]; 4] = [&[11], &[16], &[16, 39], &[43]];

fn attack_frames() -> [Frames; 4] {
    [
        set(normal_cancel(11, 32), Action::Attack, 20),
        normal_cancel(16, 33),
        set(normal_cancel(39, 48), Action::Charge, 43),
        normal_cancel(43, 69),
    ]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 4;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("candace");
    ch.state = Box::new(State::default());
    Ok(())
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &(c, n): &(usize, i32)) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 30, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("candace", n as f64, Element::Hydro, d);
    }
}

/// Keeps the weapon of the active hero in hydro while the burst lasts.
fn infuse(sim: &mut Sim, &(c, who, At(cast)): &(usize, usize, At)) {
    if sim.kit_state_ref::<State>(c).cast != cast || sim.player.active != who || !sim.status_active(c, BURST_KEY) {
        return;
    }
    if matches!(sim.chars[who].weapon.class, WeaponClass::Claymore | WeaponClass::Spear | WeaponClass::Sword) {
        sim.infuse_weapon(who, "candace-q-infuse", Element::Hydro, 60, &[tag::NORMAL, tag::EXTRA, tag::PLUNGE]);
    }
    sim.queue_char_task(c, (c, who, At(cast)), infuse, 30);
}

/// A hydro hit around the player, by her HP.
fn tide(sim: &mut Sim, c: usize, abil: &'static str, share: f64, delay: i32, hitlag: bool) {
    let mut ai = hit(c, abil, tag::ELEMENTAL_BURST, Element::Hydro, 0.0);
    ai.flat_dmg = sim.char_max_hp(c) * share;
    ai.hitlag_factor = if hitlag { 0.01 } else { 0.0 };
    ai.can_be_defense_halted = true;
    let ap = sim.circle_on_player(None, 3.5);
    sim.queue_attack(ai, ap, delay, delay, vec![]);
}

fn elemental_normal(tag: u8, ele: Element) -> bool {
    tag == tag::NORMAL && !matches!(ele, Element::Physical | Element::None)
}

impl Kit for Candace {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        let a4 = sim.chars[c].ascension >= 4;
        for i in 0..sim.chars.len() {
            let m = Mod::attack("candace-q-dmg", -1, (c, a4), |sim, a, _, &(c, a4)| {
                if !elemental_normal(a.info.attack_tag, a.info.element) || !sim.status_active(c, BURST_KEY) {
                    return None;
                }
                let more = if a4 { sim.char_max_hp(c) * 0.005 / 1000.0 } else { num(0.0) };
                Some(one_stat(st::DMGP, more + 0.2))
            });
            sim.add_mod(i, m);
        }
        sim.subscribe(Ev::CharacterSwap, "candace-q-swap", c, |sim, a, &c| {
            let Args::Swap { next, .. } = *a else { return };
            if !sim.status_active(c, BURST_KEY) {
                return;
            }
            let cast = sim.kit_state_ref::<State>(c).cast;
            infuse(sim, &(c, next, At(cast)));
            if sim.kit_state_ref::<State>(c).waves < 3 {
                let share = t::BURST_WAVE_DMG[sim.chars[c].talent_burst() as usize];
                tide(sim, c, "Sacred Rite: Wagtail's Tide (Wave)", share, 1, true);
                sim.kit_state::<State>(c).waves += 1;
            }
        });
        if sim.chars[c].cons >= 6 {
            sim.subscribe(Ev::EnemyDamage, "candace-c6", c, |sim, a, &c| {
                let Args::Damage { target: TargetRef::Enemy(_), atk, amount, .. } = a else { return };
                let who = atk.info.actor;
                if who == c || who != sim.player.active || !elemental_normal(atk.info.attack_tag, atk.info.element) || *amount == 0.0 {
                    return;
                }
                if sim.status_active(c, BURST_KEY) && !sim.status_active(c, C6_ICD_KEY) {
                    sim.add_status(c, C6_ICD_KEY, 138, true);
                    tide(sim, c, "The Overflow (C6)", 0.15, 1, false);
                }
            });
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let ap = match n {
            0 => sim.circle_on_player(Some(pt(0.0, -0.3)), 2.5),
            1 => sim.box_on_player(Some(pt(0.0, -0.1)), 2.2, 3.0),
            2 => sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, 0.3)), 2.5, 270.0),
            _ => sim.box_on_player(Some(pt(0.0, -0.1)), 2.2, 7.0),
        };
        for (i, &h) in ATTACK_HITMARKS[n].iter().enumerate() {
            let strike = [StrikeType::Slash, StrikeType::Blunt, StrikeType::Slash, StrikeType::Spear][n];
            let halt = match (n, i) {
                (2, 0) => 0.0,
                (3, _) => 0.04,
                _ => 0.03,
            };
            let mut ai = melee_hit(c, n, strike, t::ATTACK[n][i][sim.chars[c].talent_attack() as usize], halt);
            ai.poise_dmg = [60.08, 59.76, 38.08, 94.8][n];
            ai.can_be_defense_halted = halt > 0.0;
            sim.queue_attack(ai, ap.clone(), h, h, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n][ATTACK_HITMARKS[n].len() - 1]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Charge", tag::EXTRA, Element::Physical, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_EXTRA_ATTACK;
        ai.icd_group = icd::GROUP_POLE_EXTRA_ATTACK;
        ai.strike_type = StrikeType::Spear;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        ai.is_deployable = true;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.8);
        sim.queue_attack(ai, ap, 0, 25, vec![]);
        use Action::*;
        Ok(abil_info(table(53, &[(Skill, 52), (Burst, 52), (Dash, 29), (Jump, 28), (Swap, 51)]), 28, AnimState::ChargeAttack))
    }

    /// `hold=1` is the charged skill; `perfect=1` is the same at once, by a counter of an enemy's attack.
    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let perfect = p.get("perfect").is_some_and(|&x| x != 0);
        let charged = perfect || p.get("hold").is_some_and(|&x| x > 0);
        let skip = if perfect { PERFECT_SKIP } else { 0 };
        let l = sim.chars[c].talent_skill() as usize;
        let abil = if charged { "Sacred Rite: Heron's Sanctum (Charged)" } else { "Sacred Rite: Heron's Sanctum" };
        let mut ai = hit(c, abil, tag::ELEMENTAL_ART, Element::Hydro, 0.0);
        ai.strike_type = StrikeType::Blunt;
        ai.flat_dmg = sim.char_max_hp(c) * t::SKILL_DMG[charged as usize][l];
        ai.poise_dmg = if charged { 300.0 } else { 150.0 };
        ai.hitlag_factor = 0.01;
        ai.hitlag_halt_frames = 0.05 * 60.0;
        ai.can_be_defense_halted = true;
        let (h, cd_at) = if charged { (91 - skip, 89) } else { (16, 14) };
        let ap = if charged { sim.circle_on_player(Some(pt(0.0, 0.3)), 4.0) } else { sim.box_on_player(Some(pt(0.0, -0.1)), 3.0, 4.5) };
        let mut cbs = vec![];
        if sim.chars[c].cons >= 2 {
            cbs.push(cb(c, |sim, _, &c| {
                sim.add_mod(c, Mod::stat_const("candace-c2", 900, Some(st::HPP), one_stat(st::HPP, 0.2)).hitlag());
            }));
        }
        cbs.push(cb((c, if charged { 3 } else { 2 }), particles));
        sim.queue_attack(ai, ap, h, h, cbs);
        let (src, hp) = (sim.f, sim.char_max_hp(c) * t::SKILL_SHIELD_PCT[l] + t::SKILL_SHIELD_FLAT[l]);
        sim.add_shield(Shield {
            owner: c,
            target: c as i32,
            typ: ShieldType::CandaceSkill,
            name: "Sacred Rite: Heron's Sanctum (Shield)",
            src,
            ele: Element::Hydro,
            hp,
            em_bonus: num(0.0),
            expires: src + h,
        });
        sim.set_cd_with_delay(c, Action::Skill, if charged && sim.chars[c].cons < 4 { 540 } else { 360 }, cd_at);
        use Action::*;
        let f = if charged {
            table(113, &[(Attack, 112), (Burst, 112), (Jump, 111), (Swap, 110)])
        } else {
            table(26, &[(Burst, 25), (Swap, 25)])
        };
        let mut r = abil_info(f.map(|n| n - skip), f[Swap as usize], AnimState::Skill);
        r.animation_length = f[Invalid as usize];
        Ok(r)
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let now = sim.f;
        *sim.kit_state::<State>(c) = State { waves: 0, cast: now };
        let share = t::BURST_DMG[sim.chars[c].talent_burst() as usize];
        tide(sim, c, "Sacred Rite: Wagtail's Tide (Initial)", share, BURST_HITMARK, true);
        let begin = |sim: &mut Sim, &c: &usize| {
            let dur = if sim.chars[c].cons >= 1 { 720 } else { 540 };
            sim.add_status(c, BURST_KEY, dur, true);
            let cast = sim.kit_state_ref::<State>(c).cast;
            infuse(sim, &(c, c, At(cast)));
        };
        sim.add_task(c, begin, BURST_HITMARK);
        sim.consume_energy(c, 4);
        sim.set_cd(c, Action::Burst, 900);
        use Action::*;
        Ok(abil_info(table(51, &[(Attack, 50), (Dash, 50), (Jump, 50), (Swap, 49)]), 49, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 14 } else { 0 }
    }
}
