//! Clorinde (electro, sword): in the Night Vigil her pistolet shots build up a Bond of Life, and the lunges spend it.
//! Healing by others turns into the Bond then.

use std::collections::BTreeMap;

use super::{abil_info, add_stack, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, set, stacks, table};
use crate::num::num;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackInfo, AttackPattern, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::tables::{clorinde as t, icd};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, StrikeType, TargetKind, st, tag, total_atk};
use crate::sim::{Sim, SimResult};

pub struct Clorinde;

#[derive(Clone, Default)]
struct State {
    /// The count of normal attacks is now the count of pistolet shots.
    shots: bool,
    /// The Bond of Life was at least the max HP before the last change.
    bound: bool,
    /// Shades C6 may still call in this Night Vigil.
    shades: i32,
}

crate::canon_struct!(State { shots, bound, shades });

const VIGIL_KEY: &str = "clorinde-night-watch";
const PARTICLE_ICD_KEY: &str = "clorinde-particle-icd";
const ARKHE_ICD_KEY: &str = "clorinde-arkhe-icd";
const A1_KEY: &str = "clorinde-a1-buff";
const A4_KEY: &str = "clorinde-a4-buff";
const C1_ICD_KEY: &str = "clorinde-c1-icd";
const C6_ICD_KEY: &str = "clorinde-c6-icd";
const SHADE_ICD_KEY: &str = "clorinde-c6-shade-icd";

const BOND_BY_SHOT: f64 = 0.35;
/// What part of the Bond the lunges heal, below the max HP and from it on.
const HEAL_LOW: f64 = 1.04;
const HEAL_FULL: f64 = 1.1;
const SHOT_HITMARKS: [i32; 3] = [8, 8, 9];

fn attack_frames() -> [Frames; 5] {
    let f = |hit, all, attack| set(normal_cancel(hit, all), Action::Attack, attack);
    [f(18, 24, 19), f(12, 27, 12), f(32, 42, 40), f(23, 35, 32), normal_cancel(21, 60)]
}

fn shot_frames() -> [Frames; 3] {
    let f = |hit, all, skill, burst| set(set(normal_cancel(hit, all), Action::Skill, skill), Action::Burst, burst);
    [f(8, 18, 11, 10), f(8, 17, 10, 10), f(9, 20, 11, 11)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 5;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.body = super::body("clorinde");
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn vigil(sim: &Sim, c: usize) -> bool {
    sim.status_active(c, VIGIL_KEY)
}

fn electro_hit(c: usize, abil: impl Into<String>, mult: f64) -> AttackInfo {
    let mut ai = hit(c, abil, tag::NORMAL, Element::Electro, mult);
    ai.icd_tag = icd::TAG_NORMAL_ATTACK;
    ai.ignore_infusion = true;
    ai
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 120, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("clorinde", 1.0, Element::Electro, d);
    }
}

// --- the Night Vigil ---

fn shot(sim: &mut Sim, c: usize) -> ActionInfo {
    let n = sim.chars[c].normal_counter;
    let lvl = sim.chars[c].talent_skill() as usize;
    let builds = sim.chars[c].hp_debt < 1.0;
    let (ai, ap) = if builds {
        (electro_hit(c, format!("Swift Hunt (Piercing Shot) {n}"), t::SKILL_ENHANCED_N_A[lvl]), sim.combat.box_on_target(sim.primary(), None, 2.0, 14.0))
    } else {
        (electro_hit(c, format!("Swift Hunt (Normal shot) {n}"), t::SKILL_N_A[lvl]), sim.combat.circle_on_target(sim.primary(), None, 0.6))
    };
    let fire = |sim: &mut Sim, (c, ai, ap, builds): &(usize, AttackInfo, AttackPattern, bool)| {
        let c = *c;
        sim.queue_attack(ai.clone(), ap.clone(), 0, 0, vec![cb(c, particles)]);
        surging_blade(sim, c);
        if *builds {
            sim.change_debt(c, num(BOND_BY_SHOT));
        }
    };
    let h = SHOT_HITMARKS[n as usize];
    sim.queue_char_task(c, (c, ai, ap, builds), fire, h);
    let frames = shot_frames();
    let r = attack_info(sim, c, &frames, frames[n as usize][Action::Invalid as usize], h);
    sim.chars[c].normal_counter = (n + 1) % 3;
    r
}

fn surging_blade(sim: &mut Sim, c: usize) {
    if sim.status_active(c, ARKHE_ICD_KEY) {
        return;
    }
    let mut ai = hit(c, "Surging Blade", tag::ELEMENTAL_ART, Element::Electro, t::ARKHE_DAMAGE[sim.chars[c].talent_skill() as usize]);
    ai.strike_type = StrikeType::Spear;
    ai.durability = 0.0;
    ai.hitlag_factor = 0.01;
    ai.can_be_defense_halted = true;
    let ap = sim.combat.circle_on_target(sim.primary(), None, 4.5);
    sim.queue_attack(ai, ap, 42, 42, vec![]);
    sim.add_status(c, ARKHE_ICD_KEY, 600, true);
}

fn lunge(sim: &mut Sim, c: usize) -> ActionInfo {
    let lvl = sim.chars[c].talent_skill() as usize;
    let debt = sim.chars[c].hp_debt;
    let (name, mult, r, hits, heals) = if debt >= 1.0 {
        ("Impale the Night (100%+ BoL)", t::SKILL_LUNGE_FULL_B_O_L[lvl], 0.8, 3, Some(HEAL_FULL))
    } else if debt < 1e-7 {
        ("Impale the Night (0% BoL)", t::SKILL_LUNGE_NO_B_O_L[lvl], 0.6, 1, None)
    } else {
        ("Impale the Night (<100% BoL)", t::SKILL_LUNGE_LOW_B_O_L[lvl], 0.8, 1, Some(HEAL_LOW))
    };
    let mut ai = electro_hit(c, name, mult);
    ai.strike_type = StrikeType::Slash;
    ai.hitlag_factor = 0.01;
    let ap = sim.combat.circle_on_target(sim.primary(), None, r);
    for _ in 0..hits {
        sim.queue_attack(ai.clone(), ap.clone(), 11, 11, vec![cb(c, particles)]);
    }
    if let Some(part) = heals {
        sim.queue_char_task(c, (c, part), |sim, &(c, part)| sim.heal_self_through(c, sim.chars[c].hp_debt * part), 6);
    }
    if hits == 3 && sim.chars[c].cons >= 6 && st_of(sim, c).shades > 0 {
        sim.queue_char_task(c, c, |sim, &c| shade(sim, c), 37);
    }
    use Action::*;
    abil_info(table(43, &[(Attack, 24), (Skill, 24), (Burst, 24), (Dash, 25), (Jump, 25), (Swap, 42)]), 24, AnimState::Skill)
}

// --- passives and constellations ---

/// A1 adds a part of her attack to her electro normal attacks and to the burst.
fn a1(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Hit { atk, .. } = a else { return };
    let i = &atk.info;
    if i.actor != c || !(i.attack_tag == tag::ELEMENTAL_BURST || i.attack_tag == tag::NORMAL && i.element == Element::Electro) {
        return;
    }
    let count = stacks(sim, c, A1_KEY);
    if count > 0 {
        let (part, most) = if sim.chars[c].cons >= 2 { (0.3, 2700.0) } else { (0.2, 1800.0) };
        atk.info.flat_dmg += (total_atk(&atk.snapshot.stats) * part * count as f64).min(most);
    }
}

/// A4: every change of a Bond that is at least her max HP raises the crit rate.
fn a4(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Debt { char, changed, .. } = *a else { return };
    if char != c {
        return;
    }
    let bound = sim.chars[c].hp_debt >= 1.0;
    if std::mem::replace(&mut st_of(sim, c).bound, bound) && changed {
        add_stack(sim, c, A4_KEY, 2, 900);
        let m = Mod::stat(A4_KEY, 900, None, c, |sim, &c| Some(one_stat(st::CR, stacks(sim, c, A4_KEY) as f64 * 0.1)));
        sim.add_mod(c, m.hitlag());
    }
}

fn c1(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Damage { atk, .. } = a else { return };
    if atk.info.actor != c || atk.info.attack_tag != tag::NORMAL || atk.info.element != Element::Electro || !vigil(sim, c) || sim.status_active(c, C1_ICD_KEY) {
        return;
    }
    sim.add_status(c, C1_ICD_KEY, 72, false);
    let mut ai = electro_hit(c, "Nightwatch Shade (C1)", 0.3);
    ai.icd_group = icd::GROUP_CLORINDE_ELEMENTAL_ART;
    ai.strike_type = StrikeType::Slash;
    ai.hitlag_factor = 0.01;
    let ap = sim.circle_on_player(Some(pt(0.0, -3.0)), 4.0);
    for _ in 0..2 {
        sim.queue_attack(ai.clone(), ap.clone(), 1, 1, vec![cb(c, particles)]);
    }
}

fn c6_begins(sim: &mut Sim, &c: &usize) {
    st_of(sim, c).shades = 6;
    if sim.chars[c].cons >= 6 && vigil(sim, c) && !sim.status_active(c, C6_ICD_KEY) {
        sim.add_status(c, C6_ICD_KEY, 720, true);
        sim.add_mod(c, Mod::stat_const("clorinde-c6-cr-bonus", 720, Some(st::CR), one_stat(st::CR, 0.1)));
        sim.add_mod(c, Mod::stat_const("clorinde-c6-cd-bonus", 720, Some(st::CD), one_stat(st::CD, 0.7)));
    }
}

fn shade(sim: &mut Sim, c: usize) {
    if !vigil(sim, c) || sim.status_active(c, SHADE_ICD_KEY) {
        return;
    }
    st_of(sim, c).shades -= 1;
    sim.add_status(c, SHADE_ICD_KEY, 60, true);
    let mut ai = electro_hit(c, "Glimbright Shade (C6)", 2.0);
    ai.icd_group = icd::GROUP_CLORINDE_ELEMENTAL_ART;
    ai.strike_type = StrikeType::Slash;
    let ap = sim.combat.circle_on_target(sim.primary(), None, 8.0);
    sim.queue_attack(ai, ap, 0, 0, vec![]);
}

impl Kit for Clorinde {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        let (asc, cons) = (sim.chars[c].ascension, sim.chars[c].cons);
        if asc >= 1 {
            for ev in [
                Ev::Overload, Ev::ElectroCharged, Ev::LunarCharged, Ev::Superconduct, Ev::StellarConduct, Ev::SwirlElectro,
                Ev::CrystallizeElectro, Ev::Hyperbloom, Ev::Quicken, Ev::Aggravate,
            ] {
                sim.subscribe(ev, "clorinde-a1", c, |sim, _, &c| add_stack(sim, c, A1_KEY, 3, 900));
            }
            sim.subscribe(Ev::EnemyHit, "clorinde-a1", c, a1);
        }
        if asc >= 4 {
            sim.subscribe(Ev::HpDebt, "clorinde-a4", c, a4);
        }
        if cons >= 1 {
            sim.subscribe(Ev::EnemyDamage, "clorinde-c1", c, c1);
        }
        if cons >= 4 {
            let m = Mod::attack("clorinde-c4-burst-bonus", -1, c, |sim, a, _, &c| {
                (a.info.attack_tag == tag::ELEMENTAL_BURST).then(|| one_stat(st::DMGP, (sim.chars[c].hp_debt * 2.0).min(2.0)))
            });
            sim.add_mod(c, m);
        }
        sim.subscribe(Ev::CharacterSwap, "clorinde-exit", c, |sim, a, &c| {
            if matches!(a, Args::Swap { prev, .. } if *prev == c) {
                sim.delete_mod(c, VIGIL_KEY);
            }
        });
        Ok(())
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if a == Action::Skill && vigil(sim, c) {
            return (true, Failure::None);
        }
        sim.default_action_ready(c, a, p)
    }

    fn next_queue_item_is_valid(&self, sim: &Sim, c: usize, _k: usize, a: Action, _p: &Params) -> KResult<()> {
        if a == Action::Charge && vigil(sim, c) {
            return Err("no charged attacks in the Night Vigil".into());
        }
        sim.default_next_queue_item_is_valid(c, a)
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let on = vigil(sim, c);
        // each kind of attack has a count of its own
        if std::mem::replace(&mut st_of(sim, c).shots, on) != on {
            sim.chars[c].normal_counter = 0;
        }
        if on {
            return Ok(shot(sim, c));
        }
        let n = sim.chars[c].normal_counter as usize;
        let hits: &[i32] = [&[18][..], &[12], &[23, 32], &[12, 18, 23], &[21]][n];
        // offset, hitlag and its factor
        let (y, halt, factor) = [(1.1, 0.03, 0.01), (1.3, 0.03, 0.01), (1.2, 0.03, 0.01), (1.3, 0.02, 0.05), (1.4, 0.03, 0.05)][n];
        for (i, &h) in hits.iter().enumerate() {
            let mut ai = melee_hit(c, n, StrikeType::Slash, t::ATTACK[n][i][sim.chars[c].talent_attack() as usize], halt);
            ai.hitlag_factor = factor;
            let at = Some(pt(0.0, y));
            let ap = if n == 3 { sim.box_on_player(at, 2.0, [3.5, 3.0, 3.0][i]) } else { sim.circle_on_player(at, [1.7, 1.9, 2.1, 0.0, 2.5][n]) };
            sim.queue_attack(ai, ap, h, h, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], hits[hits.len() - 1]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Charge", tag::EXTRA, Element::Physical, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        ai.hitlag_factor = 0.02;
        let ap = sim.circle_on_player(None, 4.1);
        sim.queue_attack(ai, ap, 38, 38, vec![]);
        use Action::*;
        Ok(abil_info(table(68, &[(Attack, 66), (Jump, 38), (Dash, 38), (Swap, 45)]), 38, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if vigil(sim, c) {
            sim.chars[c].normal_counter = 0;
            return Ok(lunge(sim, c));
        }
        sim.add_status(c, VIGIL_KEY, 456, true);
        sim.queue_char_task(c, c, c6_begins, 0);
        sim.set_cd_with_delay(c, Action::Skill, 16 * 60, 6);
        use Action::*;
        Ok(abil_info(table(33, &[(Attack, 31), (Skill, 32), (Dash, 6), (Jump, 25), (Swap, 25), (Walk, 32)]), 6, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_burst() as usize;
        let mut ai = hit(c, "Last Lightfall", tag::ELEMENTAL_BURST, Element::Electro, t::BURST_DAMAGE[lvl]);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        ai.strike_type = StrikeType::Slash;
        ai.hitlag_halt_frames = 0.1;
        let ap = sim.box_on_player(Some(pt(0.0, -1.0)), 11.2, 9.0);
        for h in [97, 103, 109, 115, 121] {
            sim.queue_attack(ai.clone(), ap.clone(), h, h, vec![]);
        }
        sim.set_cd(c, Action::Burst, 15 * 60);
        sim.consume_energy(c, 14);
        sim.queue_char_task(c, (c, t::BURST_B_O_L[lvl]), |sim, &(c, part)| sim.change_debt(c, num(part)), 13);
        use Action::*;
        let on = vigil(sim, c);
        let f = table(128, &[(Dash, 127), (Swap, 127)]);
        let f = if on { set(set(f, Attack, 127), Skill, 127) } else { f };
        Ok(abil_info(f, 127, AnimState::Burst))
    }

    fn heals_into_debt(&self, sim: &Sim, c: usize) -> Option<f64> {
        vigil(sim, c).then(|| if sim.chars[c].ascension >= 4 { 1.0 } else { 0.8 })
    }

    fn animation_start_delay(&self, sim: &Sim, c: usize, k: &str) -> i32 {
        match (k, vigil(sim, c)) {
            ("xingqiu-n0", true) => 10,
            ("xingqiu-n0", false) => 14,
            ("yelan-n0", true) => 5,
            ("yelan-n0", false) => 4,
            _ => 0,
        }
    }
}
