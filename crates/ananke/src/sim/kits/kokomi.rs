//! Sangonomiya Kokomi (hydro, catalyst): a jellyfish that heals and hits every two seconds, and a burst under which her
//! attacks grow with HP and heal everyone. She never crits.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, abil_info_offset, attack_info, hit, normal_cancel, one_stat, pt, set, table};
use crate::num::{Num, num};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, AttackPattern, CbFn, Snapshot, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::{Kind, Mod, stat_fn};
use crate::sim::tables::{icd, kokomi as t};
use crate::sim::types::{Action, AnimState, Element, Params, TargetKind, max_hp, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Kokomi;

#[derive(Clone, Default)]
struct State {
    /// The jellyfish: its hit, her stats when she called it, and where it is.
    jelly: Option<(AttackInfo, Snapshot, AttackPattern)>,
    called: i32,
    /// When she left the field after calling it (−1 — has not yet), and what the burst added to the jellyfish then.
    left: i32,
    held: Num,
    /// The last attack that has healed, by the frame it began.
    healed: i32,
}

crate::canon_struct!(State { jelly, held } time { called, left, healed });

const JELLY_KEY: &str = "kokomiskill";
const BURST_KEY: &str = "kokomiburst";
const PARTICLE_ICD_KEY: &str = "kokomi-particle-icd";
const C4_ICD_KEY: &str = "kokomi-c4-icd";

const SKILL_HITMARK: i32 = 24;
const CHARGE_HITMARK: i32 = 48;
const BURST_HITMARK: i32 = 49;
const ATTACK_HITMARKS: [i32; 3] = [2, 9, 26];

fn attack_frames() -> [Frames; 3] {
    let f = |hit, all, attack| set(normal_cancel(hit, all), Action::Attack, attack);
    let last = set(set(normal_cancel(26, 65), Action::Charge, 60), Action::Walk, 60);
    [set(f(2, 30, 14), Action::Charge, 19), f(9, 34, 30), last]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 70.0;
    ch.normal_hit_num = 3;
    ch.skill_con = 5;
    ch.burst_con = 3;
    ch.body = super::body("sangonomiyakokomi");
    ch.state = Box::new(State { left: -1, healed: -1, ..Default::default() });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn garment(sim: &Sim) -> bool {
    sim.status_duration(BURST_KEY) > 0
}

/// What the burst adds to a hit: a share of max HP.
fn bonus(sim: &Sim, c: usize, by: &[f64]) -> Num {
    if garment(sim) { sim.char_max_hp(c) * by[sim.chars[c].talent_burst() as usize] } else { num(0.0) }
}

/// C2 heals those at half of their HP or less by one more share.
fn c2(sim: &Sim, c: usize, to: usize, share: f64) -> f64 {
    if sim.chars[c].cons >= 2 && sim.hp_ratio(to) <= 0.5 { share } else { 0.0 }
}

// --- the jellyfish ---

fn jelly_tick(sim: &mut Sim, c: usize) {
    let s = sim.kit_state_ref::<State>(c);
    let (left, called, held) = (s.left, s.called, s.held);
    // leaving right after the call fixes the bonus as it was then
    let flat = if left > called && left < called + 100 { held } else { bonus(sim, c, t::BURST_BONUS_SKILL) };
    let Some((mut ai, snap, area)) = s.jelly.clone() else { return };
    ai.flat_dmg = flat;
    let particle = cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 60, false);
        if sim.roll("kokomi-particle", 0.67) {
            let d = sim.chars[c].particle_delay;
            sim.queue_particle("sangonomiyakokomi", 1.0, Element::Hydro, d);
        }
    });
    let stats = snap.stats;
    let near = sim.combat.player.within(&area);
    sim.queue_attack_with_snap(ai, snap, area, 0, vec![particle]);
    if near {
        let (l, to) = (sim.chars[c].talent_skill() as usize, sim.player.active);
        let share = t::SKILL_HEAL_PCT[l] + c2(sim, c, to, 0.045);
        sim.heal_with(c, to, max_hp(&stats) * share + t::SKILL_HEAL_FLAT[l], stats[st::HEAL]);
    }
}

fn jelly_ticks(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    if sim.status_duration(JELLY_KEY) == 0 || sim.kit_state_ref::<State>(c).called > src {
        return;
    }
    jelly_tick(sim, c);
    sim.add_task((c, At(src)), jelly_ticks, 120);
}

// --- under the burst ---

/// Her attacks heal everyone, once for each attack.
fn heal_cb(sim: &Sim, c: usize) -> Option<CbFn> {
    cb((c, At(sim.f)), |sim, a, &(c, At(began))| {
        if a.target.kind() != TargetKind::Enemy || !garment(sim) || st_of(sim, c).healed >= began {
            return;
        }
        st_of(sim, c).healed = began;
        let l = sim.chars[c].talent_burst() as usize;
        for to in 0..sim.chars.len() {
            let share = t::BURST_HEAL_PCT[l] + c2(sim, c, to, 0.006);
            let amount = sim.char_max_hp(c) * share + t::BURST_HEAL_FLAT[l];
            sim.heal(c, to, amount);
        }
        if sim.chars[c].cons >= 6 && (0..sim.chars.len()).any(|i| sim.hp_ratio(i) >= 0.8) {
            let amount = stat_fn((), |_, _| Some(one_stat(st::HYDROP, 0.4)));
            sim.add_mod(c, Mod::new("kokomi-c6", 240, Kind::Stat { stat: Some(st::HYDROP), extra: true, amount }));
        }
    })
}

fn c4_cb(sim: &Sim, c: usize) -> Option<CbFn> {
    if sim.chars[c].cons < 4 {
        return None;
    }
    cb(c, |sim, a, &c| {
        if a.target.kind() == TargetKind::Enemy && garment(sim) && !sim.status_active(c, C4_ICD_KEY) {
            sim.add_status(c, C4_ICD_KEY, 12, true);
            sim.add_energy(c, "kokomi-c4", 0.8);
        }
    })
}

impl Kit for Kokomi {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        let mut passive = one_stat(st::HEAL, 0.25);
        passive[st::CR] = num(-1.0);
        sim.add_mod(c, Mod::stat_const("kokomi-passive", -1, None, passive));
        if sim.chars[c].ascension >= 4 {
            sim.subscribe(Ev::EnemyHit, "kokomi-a4", c, |sim, a, &c| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.actor == c && matches!(atk.info.attack_tag, tag::NORMAL | tag::EXTRA) && garment(sim) {
                    atk.info.flat_dmg += sim.char_stat(c, st::HEAL) * 0.15 * sim.char_max_hp(c);
                }
            });
        }
        sim.subscribe(Ev::CharacterSwap, "kokomi-exit", c, |sim, a, &c| {
            if matches!(a, Args::Swap { prev, .. } if *prev == c) {
                let held = bonus(sim, c, t::BURST_BONUS_SKILL);
                let f = sim.f;
                let s = st_of(sim, c);
                (s.left, s.held) = (f, held);
            }
            sim.status.remove(BURST_KEY);
        });
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let travel = p.get("travel").copied().unwrap_or(10) as i32;
        let h = ATTACK_HITMARKS[n];
        let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Hydro, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        ai.flat_dmg = bonus(sim, c, t::BURST_BONUS_NORMAL);
        let r = if garment(sim) { 1.2 } else { 0.7 };
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, r);
        let cbs = vec![heal_cb(sim, c), c4_cb(sim, c)];
        sim.queue_attack(ai, ap, h, h + travel, cbs);
        if n == 2 && sim.chars[c].cons >= 1 && garment(sim) {
            let mut ai = hit(c, "At Water's Edge (C1)", tag::NONE, Element::Hydro, 0.0);
            ai.flat_dmg = sim.char_max_hp(c) * 0.3;
            let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 1.2);
            sim.queue_attack(ai, ap, h, h + travel, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Charge", tag::EXTRA, Element::Hydro, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        ai.flat_dmg = bonus(sim, c, t::BURST_BONUS_CHARGE);
        // the windup is shorter right after a normal attack
        let windup = if sim.current_state() == AnimState::NormalAttack { 14 } else { 0 };
        let r = if garment(sim) { 4.0 } else { 3.5 };
        let ap = sim.combat.circle_on_target(sim.primary(), None, r);
        let h = CHARGE_HITMARK - windup;
        let cbs = vec![heal_cb(sim, c), c4_cb(sim, c)];
        sim.queue_attack(ai, ap, h, h, cbs);
        use Action::*;
        let f = table(76, &[(Attack, 62), (Charge, 62), (Skill, 62), (Burst, 62), (Dash, 48), (Jump, 48), (Swap, 62)]);
        Ok(abil_info_offset(f, CHARGE_HITMARK, -windup, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.add_global_status(JELLY_KEY, 12 * 60 + 30 + 1);
        let mut ai = hit(c, "Bake-Kurage", tag::ELEMENTAL_ART, Element::Hydro, t::SKILL_DMG[sim.chars[c].talent_skill() as usize]);
        let snap = sim.snapshot(c, &mut ai);
        let area = sim.circle_on_player(Some(pt(0.0, 3.0)), 6.0);
        let (held, src) = (bonus(sim, c, t::BURST_BONUS_SKILL), sim.f);
        let s = st_of(sim, c);
        (s.jelly, s.called, s.left, s.held) = (Some((ai, snap, area)), src, -1, held);
        sim.add_task(c, |sim, &c| jelly_tick(sim, c), SKILL_HITMARK);
        sim.add_task((c, At(src)), jelly_ticks, SKILL_HITMARK + 126);
        sim.set_cd_with_delay(c, Action::Skill, 20 * 60, 20);
        use Action::*;
        Ok(abil_info(table(61, &[(Dash, 29), (Jump, 29)]), SKILL_HITMARK, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Nereid's Ascension", tag::ELEMENTAL_BURST, Element::Hydro, 0.0);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        ai.durability = 50.0;
        ai.flat_dmg = sim.char_max_hp(c) * t::BURST_DMG[sim.chars[c].talent_burst() as usize];
        let ap = sim.circle_on_player(None, 5.0);
        sim.queue_attack(ai, ap, BURST_HITMARK, BURST_HITMARK, vec![]);
        sim.add_global_status(BURST_KEY, 600);
        let held = bonus(sim, c, t::BURST_BONUS_SKILL);
        st_of(sim, c).held = held;
        if sim.chars[c].ascension >= 1 {
            // A1: the jellyfish on the field stays for its full time again
            let refresh = |sim: &mut Sim, _: &()| {
                if sim.status_duration(JELLY_KEY) > 0 {
                    sim.add_global_status(JELLY_KEY, 12 * 60 + 1);
                }
            };
            sim.add_task((), refresh, 46);
        }
        if sim.chars[c].cons >= 4 {
            sim.add_mod(c, Mod::stat_const("kokomi-c4", 600, Some(st::ATKSPD), one_stat(st::ATKSPD, 0.1)));
        }
        sim.consume_energy(c, 57);
        sim.set_cd_with_delay(c, Action::Burst, 18 * 60, 46);
        use Action::*;
        let f = table(78, &[(Attack, 77), (Charge, 77), (Skill, 77), (Walk, 77), (Swap, 76)]);
        Ok(abil_info(f, 76, AnimState::Burst))
    }
}
