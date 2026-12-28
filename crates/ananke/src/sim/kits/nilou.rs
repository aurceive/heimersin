//! Nilou (hydro, sword): three dance steps after the skill; in a squad of hydro and dendro only, bloom then makes
//! Bountiful Cores, which burst at once and grow with her HP.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, atk_spd_adjust, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, set, table};
use crate::num::{Num, Real, num};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, CbFn, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::{Kind, Mod, stat_fn};
use crate::sim::task::task;
use crate::sim::tables::{icd, nilou as t};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Nilou;

#[derive(Clone, Default)]
struct State {
    /// The next of the three dance steps.
    step: usize,
    /// The aura and the A4 that run now, by the frame they began.
    aura: i32,
    a4: i32,
    /// What A4 adds to Bountiful Cores.
    bonus: Num,
    /// The third step has yet to hit someone to give C4.
    c4_waits: bool,
}

crate::canon_struct!(State { step, bonus, c4_waits } time { aura, a4 });

/// How a step was made: with a normal attack or with the skill.
#[derive(Clone, Copy, PartialEq)]
enum Step {
    Sword,
    Whirl,
}

const PIROUETTE_KEY: &str = "pirouette";
const PRAYER_KEY: &str = "lunarprayer";
const AURA_KEY: &str = "tranquilityaura";
const CHALICE_KEY: &str = "nilou-a1";
const A4_KEY: &str = "nilou-a4";
const PARTICLE_ICD_KEY: &str = "nilou-pirouette-particle-icd";
const FIRST_PARTICLE_ICD_KEY: &str = "nilou-initial-particle-icd";
const ILLUSION: &str = "Luminous Illusion";

const SKILL_HITMARK: i32 = 16;
const BURST_HITMARK: i32 = 91;
const AEON_HITMARK: i32 = 121;

fn attack_frames() -> [Frames; 3] {
    let f = |hit, all, attack| set(normal_cancel(hit, all), Action::Attack, attack);
    [f(12, 24, 20), f(9, 27, 21), f(17, 58, 58)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 70.0;
    ch.normal_hit_num = 3;
    ch.skill_con = 5;
    ch.burst_con = 3;
    ch.body = super::body("nilou");
    ch.state = Box::new(State { aura: -1, a4: -1, ..Default::default() });
    Ok(())
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

/// Only hydro and dendro in the squad, and someone of dendro.
fn bloom_team(sim: &Sim) -> bool {
    sim.chars.iter().any(|x| x.element == Element::Dendro) && sim.chars.iter().all(|x| matches!(x.element, Element::Dendro | Element::Hydro))
}

// --- passives ---

/// Golden Chalice's Bounty for everyone after the third step.
fn chalice(sim: &mut Sim, c: usize) {
    if sim.chars[c].ascension < 1 || !bloom_team(sim) {
        return;
    }
    for i in 0..sim.chars.len() {
        sim.add_status(i, CHALICE_KEY, 1800, true);
    }
    if sim.chars[c].ascension < 4 {
        return;
    }
    for i in 0..sim.chars.len() {
        let m = Mod::react(A4_KEY, 1800, c, |sim, ai, &c| {
            if ai.attack_tag == tag::BLOOM && ai.icd_tag == icd::TAG_BOUNTIFUL_CORE_DAMAGE { state(sim, c).bonus } else { num(0.0) }
        });
        sim.add_mod(i, m.hitlag());
    }
    let src = sim.f;
    st_of(sim, c).a4 = src;
    sim.queue_char_task(c, (c, At(src)), count_a4, 30);
}

fn count_a4(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    if state(sim, c).a4 != src || !sim.status_active(c, A4_KEY) {
        return;
    }
    let bonus = ((sim.char_max_hp(c) - 30000.0) * 0.001 * 0.09).max(0.0).min(4.0);
    st_of(sim, c).bonus = bonus;
    sim.queue_char_task(c, (c, At(src)), count_a4, 30);
}

fn c2(sim: &mut Sim, a: &mut Args<'_>, _: &()) {
    let Args::Damage { target: TargetRef::Enemy(e), atk, amount, .. } = a else { return };
    let e = *e;
    if amount.val() == 0.0 || !sim.status_active(atk.info.actor, CHALICE_KEY) {
        return;
    }
    if atk.info.element == Element::Hydro {
        sim.enemy_add_resist_mod(e, "nilou-c2-hydro", 600, true, Element::Hydro, -0.35);
    } else if matches!(atk.info.attack_tag, tag::BLOOM | tag::DIRECT_LUNAR_BLOOM) {
        sim.enemy_add_resist_mod(e, "nilou-c2-dendro", 600, true, Element::Dendro, -0.35);
    }
}

/// C4 comes with the third step of the pirouette.
fn c4_cb(sim: &mut Sim, c: usize) -> Option<CbFn> {
    if sim.chars[c].cons < 4 || state(sim, c).step != 2 || !sim.status_active(c, PIROUETTE_KEY) {
        return None;
    }
    st_of(sim, c).c4_waits = true;
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || !std::mem::take(&mut st_of(sim, c).c4_waits) {
            return;
        }
        sim.add_energy(c, "nilou-c4", 15.0);
        let m = Mod::attack("nilou-c4", 480, (), |_, a, _, _| (a.info.attack_tag == tag::ELEMENTAL_BURST).then(|| one_stat(st::DMGP, 0.5)));
        sim.add_mod(c, m.hitlag());
    })
}

// --- the dance ---

fn first_particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, FIRST_PARTICLE_ICD_KEY) {
        sim.add_status(c, FIRST_PARTICLE_ICD_KEY, 6, true);
        let n = if sim.roll("nilou-particle", 0.5) { 2.0 } else { 1.0 };
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("nilou", n, Element::Hydro, d);
    }
}

fn particles(sim: &Sim, c: usize) -> Option<CbFn> {
    if !sim.status_active(c, PIROUETTE_KEY) {
        return None;
    }
    cb(c, |sim, a, &c| {
        if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
            sim.add_status(c, PARTICLE_ICD_KEY, 6, true);
            let d = sim.chars[c].particle_delay;
            sim.queue_particle("nilou", 1.0, Element::Hydro, d);
        }
    })
}

/// A step of the pirouette; the third one ends it.
fn pirouette(sim: &mut Sim, c: usize, how: Step) -> ActionInfo {
    let r = if how == Step::Sword { sword_step(sim, c) } else { whirl_step(sim, c) };
    if state(sim, c).step == 0 {
        if how == Step::Sword {
            sim.queue_char_task(c, c, |sim, &c| ends(sim, c, Step::Sword), 30);
        } else {
            sim.queue_char_task(c, c, |sim, &c| ends(sim, c, Step::Whirl), 40);
        }
    }
    r
}

fn ends(sim: &mut Sim, c: usize, how: Step) {
    chalice(sim, c);
    sim.delete_mod(c, PIROUETTE_KEY);
    if how == Step::Sword {
        sim.add_status(c, PRAYER_KEY, 480, true);
        return;
    }
    sim.add_status(c, AURA_KEY, if sim.chars[c].cons >= 1 { 1080 } else { 720 }, true);
    let src = sim.f;
    st_of(sim, c).aura = src;
    aura(sim, &(c, At(src)));
}

/// The aura wets enemies twice a second.
fn aura(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    if state(sim, c).aura != src || !sim.status_active(c, AURA_KEY) {
        return;
    }
    let mut ai = hit(c, "Tranquility Aura", tag::NONE, Element::Hydro, 0.0);
    ai.icd_tag = icd::TAG_NILOU_TRANQUILITY_AURA;
    ai.icd_group = icd::GROUP_NILOU;
    let ap = sim.circle_on_player(None, 2.5);
    sim.queue_attack(ai, ap, -1, 1, vec![]);
    sim.queue_char_task(c, (c, At(src)), aura, 30);
}

fn next_step(sim: &mut Sim, c: usize) {
    let s = st_of(sim, c);
    s.step = (s.step + 1) % 3;
}

fn step_hit(sim: &Sim, c: usize, abil: String, share: f64) -> crate::sim::combat::AttackInfo {
    let mut ai = hit(c, abil, tag::ELEMENTAL_ART, Element::Hydro, 0.0);
    ai.icd_tag = icd::TAG_ELEMENTAL_ART;
    ai.strike_type = StrikeType::Slash;
    ai.flat_dmg = sim.char_max_hp(c) * share;
    ai
}

fn sword_step(sim: &mut Sim, c: usize) -> ActionInfo {
    let s = state(sim, c).step;
    let mut ai = step_hit(sim, c, format!("Sword Dance {s}"), t::SWORD_DANCE[s][sim.chars[c].talent_skill() as usize]);
    let ap = match s {
        0 => sim.box_on_player(None, 1.75, 2.2),
        1 => sim.circle_on_player(Some(pt(0.0, 0.5)), 1.8),
        _ => {
            ai.abil = ILLUSION.into();
            ai.strike_type = StrikeType::Pierce;
            sim.combat.circle_hit(PLAYER, sim.primary(), None, 2.0)
        }
    };
    let h = [14, 12, 35][s];
    let cbs = vec![c4_cb(sim, c), particles(sim, c)];
    sim.queue_attack(ai, ap, h, h, cbs);
    next_step(sim, c);
    let f = [set(normal_cancel(14, 20), Action::Attack, 18), normal_cancel(12, 23), set(normal_cancel(35, 60), Action::Attack, 55)][s];
    let spd = sim.char_stat(c, st::ATKSPD).pin();
    ActionInfo::new((f, spd), |_, a, (f, spd)| atk_spd_adjust(f[a as usize], *spd), f[Action::Invalid as usize], h, AnimState::NormalAttack)
}

fn whirl_step(sim: &mut Sim, c: usize) -> ActionInfo {
    let s = state(sim, c).step;
    let mut ai = step_hit(sim, c, format!("Whirling Steps {s}"), t::WHIRLING_STEPS[s][sim.chars[c].talent_skill() as usize]);
    let ap = match s {
        0 => sim.circle_on_player(Some(pt(0.0, 0.3)), 2.7),
        1 => sim.circle_on_player(Some(pt(0.0, 0.6)), 2.7),
        _ => {
            ai.abil = "Water Wheel".into();
            sim.box_on_player(Some(pt(0.2, -2.0)), 2.7, 5.2)
        }
    };
    let h = [21, 29, 43][s];
    let cbs = vec![c4_cb(sim, c), particles(sim, c)];
    sim.queue_attack(ai, ap, h, h, cbs);
    next_step(sim, c);
    use Action::*;
    let (f, first) = match s {
        0 => (table(33, &[(Attack, 27), (Skill, 27), (Dash, 26), (Jump, 27), (Swap, 31)]), 26),
        1 => (table(62, &[(Attack, 40), (Skill, 32), (Burst, 40), (Dash, 36), (Jump, 37)]), 32),
        _ => (table(63, &[(Dash, 57), (Jump, 57), (Swap, 61)]), 57),
    };
    abil_info(f, first, AnimState::Skill)
}

impl Kit for Nilou {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        let (asc, cons) = (sim.chars[c].ascension, sim.chars[c].cons);
        sim.subscribe(Ev::CharacterSwap, "nilou-exit", c, |sim, _, &c| {
            sim.delete_mod(c, PIROUETTE_KEY);
            sim.delete_mod(c, PRAYER_KEY);
            st_of(sim, c).step = 0;
        });
        if cons >= 1 {
            let m = Mod::attack("nilou-c1", -1, (), |_, a, _, _| (a.info.abil == ILLUSION).then(|| one_stat(st::DMGP, 0.65)));
            sim.add_mod(c, m);
        }
        if cons >= 2 {
            sim.subscribe(Ev::EnemyDamage, "nilou-c2", (), c2);
        }
        if cons >= 6 {
            for (key, stat, per, max) in [("nilou-c6-cr", st::CR, 0.006, 0.3), ("nilou-c6-cd", st::CD, 0.012, 0.6)] {
                let amount = stat_fn((c, stat, per, max), |sim, &(c, stat, per, max)| Some(one_stat(stat, (sim.char_max_hp(c) * 0.001 * per).min(max))));
                sim.add_mod(c, Mod::new(key, -1, Kind::Stat { stat: Some(stat), extra: true, amount }));
            }
        }
        if asc >= 1 && bloom_team(sim) {
            sim.subscribe(Ev::DendroCore, "nilou-a1-cores", (), |sim, a, _| {
                let Args::Hit { target: TargetRef::Gadget(key), atk } = a else { return };
                if sim.status_active(atk.info.actor, CHALICE_KEY) {
                    sim.make_core_bountiful(*key, atk.info.actor);
                }
            });
            sim.subscribe(Ev::PlayerHit, "nilou-a1", (), |sim, a, _| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.element != Element::Dendro || !sim.status_active(sim.player.active, CHALICE_KEY) {
                    return;
                }
                for i in 0..sim.chars.len() {
                    sim.add_mod(i, Mod::stat_const("nilou-a1-em", 600, Some(st::EM), one_stat(st::EM, 100.0)).hitlag());
                }
            });
        }
        Ok(())
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if a == Action::Skill && sim.status_active(c, PIROUETTE_KEY) { (true, Failure::None) } else { sim.default_action_ready(c, a, p) }
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if sim.status_active(c, PIROUETTE_KEY) {
            return Ok(pirouette(sim, c, Step::Sword));
        }
        if sim.status_active(c, PRAYER_KEY) {
            return Ok(sword_step(sim, c));
        }
        let n = sim.chars[c].normal_counter as usize;
        let (h, halt) = [(12, 0.03), (9, 0.03), (17, 0.06)][n];
        let ai = melee_hit(c, n, StrikeType::Slash, t::AUTO[n][sim.chars[c].talent_attack() as usize], halt);
        let ap = match n {
            0 => sim.box_on_player(None, 1.5, 2.2),
            1 => sim.circle_on_player(Some(pt(0.0, 0.5)), 1.5),
            _ => sim.circle_on_player(Some(pt(0.0, 0.5)), 2.1),
        };
        sim.queue_attack(ai, ap, h, h, vec![]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        for (i, h) in [26, 27].into_iter().enumerate() {
            let mut ai = hit(c, format!("Charge {i}"), tag::EXTRA, Element::Physical, t::CHARGE[i][sim.chars[c].talent_attack() as usize]);
            ai.icd_tag = icd::TAG_NORMAL_ATTACK;
            ai.strike_type = StrikeType::Slash;
            let ap = sim.circle_on_player(Some(pt(0.0, 0.5)), 2.3);
            sim.queue_attack(ai, ap, h, h, vec![]);
        }
        use Action::*;
        Ok(abil_info(table(43, &[(Attack, 42), (Dash, 27), (Jump, 27), (Swap, 27)]), 27, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if sim.status_active(c, PIROUETTE_KEY) {
            return Ok(pirouette(sim, c, Step::Whirl));
        }
        let mut ai = step_hit(sim, c, "Dance of Haftkarsvar".into(), t::SKILL[sim.chars[c].talent_skill() as usize]);
        ai.strike_type = StrikeType::Default;
        let ap = sim.circle_on_player(None, 2.5);
        sim.queue_attack(ai, ap, SKILL_HITMARK, SKILL_HITMARK, vec![cb(c, first_particles)]);
        st_of(sim, c).step = 0;
        sim.add_status(c, PIROUETTE_KEY, 600, true);
        sim.set_cd(c, Action::Skill, 18 * 60);
        use Action::*;
        Ok(abil_info(table(22, &[(Attack, 19), (Skill, 19), (Dash, 17), (Jump, 17), (Swap, 21)]), 17, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Dance of Abzendegi: Distant Dreams, Listening Spring", tag::ELEMENTAL_BURST, Element::Hydro, 0.0);
        ai.strike_type = StrikeType::Slash;
        ai.flat_dmg = sim.char_max_hp(c) * t::BURST[sim.chars[c].talent_burst() as usize];
        let ap = sim.circle_on_player(None, 3.0);
        // everyone it has hit takes one more hit later
        let aeon = cb(c, |sim, a, &c| {
            let TargetRef::Enemy(e) = a.target else { return };
            sim.enemy_add_status(e, "lingeringaeon", AEON_HITMARK, false);
            let later = task((c, e), |sim, &(c, e)| {
                let mut ai = hit(c, "Lingering Aeon", tag::ELEMENTAL_BURST, Element::Hydro, 0.0);
                ai.flat_dmg = sim.char_max_hp(c) * t::BURST_AEON[sim.chars[c].talent_burst() as usize];
                let ap = sim.combat.single_target(sim.combat.enemies[e].base.key);
                sim.queue_attack(ai, ap, 0, 0, vec![]);
            });
            sim.queue_enemy_task(e, later, AEON_HITMARK);
        });
        sim.queue_attack(ai, ap, BURST_HITMARK, BURST_HITMARK, vec![aeon]);
        sim.consume_energy(c, 4);
        sim.set_cd(c, Action::Burst, 18 * 60);
        use Action::*;
        Ok(abil_info(table(110, &[(Attack, 108), (Skill, 108), (Jump, 109), (Swap, 107)]), 107, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 11 } else { 0 }
    }
}
