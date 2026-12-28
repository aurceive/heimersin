//! Vesna (anemo, sword): fifteen seconds of her own after the skill. In them her attacks are wind, call wind pinions and
//! gather Sword Essence, and the skill spends it on Windborne Sword, which grows to the third level; its Spirit Blades
//! are Stellar Swirl hits in the Radiance.
//!
//! gcsim does not have her. Multipliers are the game's, frames and hitlag come from Stellar Optimizer, and so does the
//! essence: six points make one. Radii and the frame of the particles are estimates. No plunging attacks.

use std::collections::BTreeMap;

use super::{abil_info, attack_info, hit, normal_cancel, one_stat, set, table};
use crate::num::num;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackInfo, CbFn, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::react::{STELLAR_SWIRL_ENABLE_KEY, STELLAR_SWIRL_KEY};
use crate::sim::tables::{icd, vesna as t};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Vesna;

#[derive(Clone, Default)]
struct State {
    /// The skill whose Armed for Action goes on.
    src: i32,
    /// The skill has yet to bring particles.
    pays: bool,
    /// When a blow last gave essence: once, however many enemies it hits.
    fed: i32,
    /// Sword Essence, six points each.
    points: i32,
    /// How many Windborne Swords this Armed for Action has seen, and how many of them at the highest level.
    swords: i32,
    highest: i32,
    /// C1: the next Windborne Sword at the highest level is free.
    free: bool,
    /// Stacks of Disciplinary Action: the frame each one came at.
    stacks: Vec<At>,
}

crate::canon_struct!(State { pays, points, swords, highest, free, stacks } time { src, fed });

const ARMED_KEY: &str = "vesna-armed";
const TRANSPOSE_KEY: &str = "vesna-c6-transpose";
const BONUS_KEY: &str = "vesna-stellar-bonus";
const C6_KEY: &str = "vesna-c6";

const ARMED_DUR: i32 = 929;
const ESSENCE: i32 = 6;
const MOST_STACKS: usize = 6;

const HITMARKS: [&[i32]; 6] = [&[13], &[19], &[10, 21], &[21], &[20], &[29]];
const HITLAG: [f64; 6] = [7.0, 7.0, 6.0, 5.0, 6.0, 9.0];
const POINTS: [i32; 6] = [1, 1, 1, 1, 1, 3];

fn attack_frames() -> [Frames; 6] {
    use Action::*;
    [(13, 25, 14, 21), (19, 39, 33, 33), (21, 30, 24, 23), (21, 38, 31, 30), (20, 42, 40, 38), (29, 50, 50, 50)]
        .map(|(h, len, attack, charge)| set(set(normal_cancel(h, len), Attack, attack), Charge, charge))
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 6;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("vesna");
    ch.state = Box::new(State { src: -1, fed: -1, ..State::default() });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

/// Windborne Swords at the highest level in one Armed for Action.
fn most_swords(sim: &Sim, c: usize) -> i32 {
    if sim.chars[c].cons >= 1 { 4 } else { 3 }
}

/// After the last sword only its own blades still belong to Armed for Action.
fn armed(sim: &Sim, c: usize) -> bool {
    sim.status_active(c, ARMED_KEY) && state(sim, c).highest < most_swords(sim, c)
}

fn free_sword(sim: &Sim, c: usize) -> bool {
    let s = state(sim, c);
    s.free && s.swords >= 2
}

fn add_points(sim: &mut Sim, c: usize, n: i32) {
    let s = st_of(sim, c);
    s.points = (s.points + n).min(3 * ESSENCE);
}

fn disarm(sim: &mut Sim, c: usize) {
    if sim.status_active(c, ARMED_KEY) {
        sim.delete_mod(c, ARMED_KEY);
        st_of(sim, c).points = 0;
    }
}

// --- hits ---

/// The attack of Armed for Action gives essence, once for every blow.
fn essence_cb(sim: &Sim, c: usize, n: i32) -> Option<CbFn> {
    if !armed(sim, c) {
        return None;
    }
    cb((c, n), |sim, a, &(c, n)| {
        if a.target.kind() == TargetKind::Enemy && armed(sim, c) && state(sim, c).fed != sim.f {
            st_of(sim, c).fed = sim.f;
            add_points(sim, c, n);
        }
    })
}

/// Her attacks are wind in Armed for Action, and no other infusion takes that away.
fn infuse(sim: &Sim, c: usize, ai: &mut AttackInfo) {
    if armed(sim, c) {
        ai.element = Element::Anemo;
        ai.ignore_infusion = true;
    }
}

fn skill_hit(c: usize, abil: &str, mult: f64) -> AttackInfo {
    let mut ai = hit(c, abil, tag::ELEMENTAL_ART, Element::Anemo, mult);
    ai.icd_tag = icd::TAG_ELEMENTAL_ART;
    ai.icd_group = icd::GROUP_VESNA_SKILL;
    ai
}

fn pinion(sim: &mut Sim, c: usize, delay: i32) {
    if armed(sim, c) {
        let ai = skill_hit(c, "Wind Pinion", t::SKILL[9][sim.chars[c].talent_skill() as usize]);
        let ap = sim.combat.circle_on_target(sim.primary(), None, 3.0);
        sim.queue_attack(ai, ap, delay, delay, vec![]);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Blade {
    Second,
    Third,
    Last,
    Burst,
    Transpose,
}

crate::canon_enum!(Blade);

/// A Spirit Blade falls `delay` frames later and becomes a Stellar Swirl hit if the Radiance is there by then.
fn spirit(sim: &mut Sim, c: usize, delay: i32, blade: Blade) {
    sim.queue_char_task(c, (c, blade), spirit_falls, delay);
}

fn spirit_falls(sim: &mut Sim, &(c, blade): &(usize, Blade)) {
    let (skill, burst) = (sim.chars[c].talent_skill() as usize, sim.chars[c].talent_burst() as usize);
    let stellar = sim.status_active(c, STELLAR_SWIRL_KEY);
    let (abil, i) = match blade {
        Blade::Second => ("Windborne Sword Lv. 2 Spirit Blade", 3),
        Blade::Third => ("Windborne Sword Lv. 3 Spirit Blade", 5),
        Blade::Last => ("Windborne Sword Lv. 3 Spirit Blade Final Hit", 7),
        Blade::Burst => ("For the Tsaritsa!", 0),
        Blade::Transpose => ("Windborne Sword: Transpose Spirit Blade (C6)", 0),
    };
    let i = i + usize::from(stellar);
    let mut ai = match blade {
        Blade::Burst => hit(c, abil, tag::ELEMENTAL_BURST, Element::Anemo, t::BURST[i][burst]),
        Blade::Transpose => skill_hit(c, abil, 2.0),
        _ => skill_hit(c, abil, t::SKILL[i][skill]),
    };
    ai.mult = ai.mult * (1.0 + 0.1 * state(sim, c).stacks.len() as f64);
    let mut cbs = vec![];
    if blade == Blade::Transpose {
        ai.icd_tag = icd::TAG_ELEMENTAL_ART_HOLD;
        cbs.push(essence_cb(sim, c, 3));
    }
    if stellar {
        ai.abil += " (Stellar Swirl)";
        ai.attack_tag = tag::DIRECT_STELLAR_SWIRL;
        ai.durability = 0.0;
        ai.ignore_def_percent = 1.0;
    }
    let ap = sim.combat.circle_on_target(sim.primary(), None, if blade == Blade::Burst { 6.0 } else { 3.5 });
    sim.queue_attack(ai, ap, 0, 0, cbs);
}

// --- passives ---

/// A1: a stack for twenty seconds, six at most.
fn discipline(sim: &mut Sim, c: usize) {
    if sim.chars[c].ascension < 1 {
        return;
    }
    let now = At(sim.f);
    let s = st_of(sim, c);
    if s.stacks.len() == MOST_STACKS {
        s.stacks.remove(0);
    }
    s.stacks.push(now);
    let end = |sim: &mut Sim, &(c, At(src)): &(usize, At)| {
        let s = st_of(sim, c);
        if let Some(i) = s.stacks.iter().position(|x| x.0 == src) {
            s.stacks.remove(i);
        }
    };
    sim.queue_char_task(c, (c, now), end, 1200);
}

/// The party's Stellar Swirl is stronger by her attack.
fn bonus(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Hit { atk, .. } = a else { return };
    if matches!(atk.info.attack_tag, tag::DIRECT_STELLAR_SWIRL | tag::REACTION_STELLAR_SWIRL) {
        atk.info.base_dmg_bonus += (sim.char_total_atk(c) / 100.0 * 0.007).min(0.14);
    }
}

fn is_stellar_swirl(t: u8) -> bool {
    matches!(t, tag::DIRECT_STELLAR_SWIRL | tag::REACTION_STELLAR_SWIRL)
}

// --- C6 ---

fn transposed(sim: &Sim, c: usize) -> bool {
    sim.status_active(c, TRANSPOSE_KEY)
}

fn transpose(sim: &mut Sim, c: usize) -> ActionInfo {
    sim.delete_mod(c, TRANSPOSE_KEY);
    let mut ai = skill_hit(c, "Windborne Sword: Transpose (C6)", 1.5);
    ai.icd_tag = icd::TAG_ELEMENTAL_ART_HOLD;
    let ap = sim.combat.circle_on_target(sim.primary(), None, 3.0);
    sim.queue_attack(ai, ap, 30, 30, vec![]);
    pinion(sim, c, 40);
    spirit(sim, c, 45, Blade::Transpose);
    abil_info(table(60, &[]), 60, AnimState::Skill)
}

fn enter(sim: &mut Sim, c: usize) -> ActionInfo {
    use Action::*;
    let src = sim.f;
    let c1 = sim.chars[c].cons >= 1;
    let s = st_of(sim, c);
    (s.src, s.swords, s.highest, s.free, s.pays) = (src, 0, 0, c1, true);
    s.stacks.clear();
    add_points(sim, c, 2 * ESSENCE);
    if sim.chars[c].cons >= 2 {
        for _ in 0..MOST_STACKS {
            discipline(sim, c);
        }
    }
    sim.add_status(c, ARMED_KEY, ARMED_DUR, true);
    // what is left of the essence goes with the mode
    let end = |sim: &mut Sim, &(c, At(src)): &(usize, At)| {
        if state(sim, c).src == src && sim.kit_state::<State>(c).points > 0 && !sim.status_active(c, ARMED_KEY) {
            st_of(sim, c).points = 0;
        }
    };
    sim.queue_char_task(c, (c, At(src)), end, ARMED_DUR + 1);
    let mut ai = hit(c, "The Art of Victory", tag::ELEMENTAL_ART, Element::Anemo, t::SKILL[0][sim.chars[c].talent_skill() as usize]);
    ai.icd_group = icd::GROUP_VESNA_SKILL;
    let ap = sim.circle_on_player(None, 5.0);
    let particles = cb(c, |sim, a, &c| {
        if a.target.kind() == TargetKind::Enemy && std::mem::take(&mut st_of(sim, c).pays) {
            let d = sim.chars[c].particle_delay;
            sim.queue_particle("vesna", 5.0, Element::Anemo, d);
        }
    });
    sim.queue_attack(ai, ap, 29, 29, vec![particles]);
    sim.set_cd_with_delay(c, Skill, 1080, 29);
    abil_info(table(32, &[(Attack, 26), (Skill, 27), (Burst, 29), (Dash, 28), (Jump, 27), (Swap, 26)]), 26, AnimState::Skill)
}

fn windborne_sword(sim: &mut Sim, c: usize) -> ActionInfo {
    use Action::*;
    discipline(sim, c);
    let level = state(sim, c).swords.min(2);
    let s = st_of(sim, c);
    s.swords += 1;
    if level == 2 && s.free {
        s.free = false;
    } else {
        s.points -= ESSENCE;
    }
    if level < 2 {
        let (abil, h) = [("Windborne Sword Lv. 1", 9), ("Windborne Sword Lv. 2", 17)][level as usize];
        let ai = skill_hit(c, abil, t::SKILL[1 + level as usize][sim.chars[c].talent_skill() as usize]);
        let ap = sim.combat.circle_on_target(sim.primary(), None, 3.0);
        sim.queue_attack(ai, ap, h, h, vec![]);
        if level == 0 {
            return abil_info(table(27, &[(Skill, 25), (Burst, 25), (Dash, 25), (Jump, 24), (Swap, 9)]), 9, AnimState::Skill);
        }
        spirit(sim, c, 47, Blade::Second);
        return abil_info(table(49, &[(Skill, 39), (Burst, 40), (Dash, 40), (Jump, 42), (Swap, 17)]), 17, AnimState::Skill);
    }
    for d in [24, 33, 41, 50] {
        spirit(sim, c, d, Blade::Third);
    }
    spirit(sim, c, 70, Blade::Last);
    st_of(sim, c).highest += 1;
    if state(sim, c).highest == most_swords(sim, c) {
        st_of(sim, c).points = 0;
        let src = At(state(sim, c).src);
        let end = |sim: &mut Sim, &(c, At(src)): &(usize, At)| {
            if state(sim, c).src == src {
                sim.delete_mod(c, ARMED_KEY);
            }
        };
        sim.queue_char_task(c, (c, src), end, 71);
    }
    if sim.chars[c].cons >= 6 {
        sim.add_status(c, TRANSPOSE_KEY, 300, true);
    }
    abil_info(table(76, &[(Attack, 70), (Skill, 69), (Burst, 70), (Dash, 70), (Jump, 70), (Swap, 70)]), 69, AnimState::Skill)
}

impl Kit for Vesna {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.custom.insert(STELLAR_SWIRL_ENABLE_KEY.into(), 1.0);
        sim.subscribe(Ev::EnemyHit, BONUS_KEY, c, |sim, a, c| {
            if matches!(a, Args::Hit { atk, .. } if atk.info.attack_tag == tag::DIRECT_STELLAR_SWIRL) {
                bonus(sim, a, c);
            }
        });
        sim.subscribe(Ev::SpecialReactionAttack, "vesna-stellar-bonus-reaction", c, bonus);
        sim.subscribe(Ev::CharacterSwap, "vesna-leaves", c, |sim, a, &c| {
            if matches!(a, Args::Swap { prev, .. } if *prev == c) {
                disarm(sim, c);
                sim.delete_mod(c, TRANSPOSE_KEY);
                st_of(sim, c).stacks.clear();
            }
        });
        let cons = sim.chars[c].cons;
        if sim.chars[c].ascension >= 4 {
            let own = sim.chars.iter().filter(|x| matches!(x.element, Element::Anemo | Element::Cryo)).count() as f64;
            let k = if cons >= 4 { 3.0 } else { 1.0 };
            let mut stats = one_stat(st::ATKP, 0.06 * k * own);
            stats[st::EM] = num(25.0 * k * (sim.chars.len() as f64 - own));
            sim.add_mod(c, Mod::stat("vesna-a4", -1, None, (c, stats), |sim, (c, stats)| sim.status_active(*c, STELLAR_SWIRL_KEY).then_some(*stats)));
        }
        if cons >= 1 {
            let m = Mod::react("vesna-c1", -1, c, |sim, ai, &c| {
                num(if is_stellar_swirl(ai.attack_tag) && sim.status_active(c, ARMED_KEY) { 0.2 } else { 0.0 })
            });
            sim.add_mod(c, m);
        }
        if cons >= 2 {
            let m = Mod::stat("vesna-c2", -1, Some(st::ATKP), c, |sim, &c| {
                (state(sim, c).stacks.len() == MOST_STACKS).then(|| one_stat(st::ATKP, 0.4))
            });
            sim.add_mod(c, m);
        }
        if cons >= 6 {
            sim.subscribe(Ev::ApplyAttack, C6_KEY, c, |_, a, &c| {
                if let Args::Attack(atk) = a {
                    if atk.info.actor == c && atk.info.attack_tag == tag::DIRECT_STELLAR_SWIRL {
                        atk.info.elevation += 0.2;
                    }
                }
            });
            sim.subscribe(Ev::SpecialReactionAttack, C6_KEY, c, |_, a, &c| {
                if let Args::Hit { atk, .. } = a {
                    if atk.info.actor == c && atk.info.attack_tag == tag::REACTION_STELLAR_SWIRL {
                        atk.info.elevation += 0.2;
                    }
                }
            });
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if transposed(sim, c) {
            return Ok(transpose(sim, c));
        }
        let n = sim.chars[c].normal_counter as usize;
        let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Physical, t::AUTO[n][sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        ai.hitlag_halt_frames = HITLAG[n];
        infuse(sim, c, &mut ai);
        for &h in HITMARKS[n] {
            let ap = sim.circle_on_player(Some(super::pt(0.0, 1.0)), 2.5);
            let points = essence_cb(sim, c, POINTS[n]);
            sim.queue_attack(ai.clone(), ap, h, h, vec![points]);
        }
        pinion(sim, c, 30);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], HITMARKS[n][HITMARKS[n].len() - 1]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        let mut ai = hit(c, "Charge Attack", tag::EXTRA, Element::Physical, t::AUTO[6][sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_EXTRA_ATTACK;
        ai.hitlag_halt_frames = 2.0;
        infuse(sim, c, &mut ai);
        let ap = sim.circle_on_player(Some(super::pt(0.0, 1.5)), 3.0);
        let points = essence_cb(sim, c, 2);
        sim.queue_attack(ai, ap, 31, 31, vec![points]);
        pinion(sim, c, 30);
        Ok(abil_info(table(59, &[(Attack, 56), (Skill, 31), (Burst, 31), (Dash, 31), (Jump, 31), (Swap, 31)]), 31, AnimState::ChargeAttack))
    }

    /// Armed for Action, a Windborne Sword in it, or Transpose after the greatest of them.
    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        Ok(if transposed(sim, c) {
            transpose(sim, c)
        } else if armed(sim, c) {
            windborne_sword(sim, c)
        } else {
            enter(sim, c)
        })
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        discipline(sim, c);
        sim.queue_char_task(c, c, |sim, &c| add_points(sim, c, ESSENCE), 98);
        spirit(sim, c, 132, Blade::Burst);
        sim.set_cd(c, Burst, 900);
        sim.consume_energy(c, 7);
        Ok(abil_info(table(128, &[(Attack, 125), (Skill, 125), (Dash, 126), (Swap, 126), (Walk, 112)]), 112, AnimState::Burst))
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if a == Action::Skill && transposed(sim, c) {
            return (true, Failure::None);
        }
        if a == Action::Skill && armed(sim, c) {
            let ready = state(sim, c).points >= ESSENCE || free_sword(sim, c);
            return (ready, if ready { Failure::None } else { Failure::SkillCd });
        }
        sim.default_action_ready(c, a, p)
    }

    /// `.vesna.essence` — whole Sword Essence, `.vesna.sword` — the level of the next Windborne Sword.
    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        let s = state(sim, c);
        match fields[0].as_str() {
            "essence" => Ok(Value::Int(i64::from(s.points / ESSENCE))),
            "sword" => Ok(Value::Int(if armed(sim, c) { i64::from(s.swords.min(2)) + 1 } else { 0 })),
            _ => Err(format!("invalid character condition: .vesna.{}", fields.join("."))),
        }
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 9 } else { 0 }
    }
}
