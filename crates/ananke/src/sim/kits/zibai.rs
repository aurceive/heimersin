//! Zibai (geo, sword): the skill starts her Lunar Phase Shift, where her attacks are geo and scale with defense.
//! She gathers radiance there and spends it on Spirit Steed's Stride, whose second hit is direct Lunar-Crystallize
//! damage. The shift ends after four strides, in fifteen seconds, or when she leaves the field.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, melee_hit, normal_cancel, pt, queue_own_hit, set, table};
use crate::num::num;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackEvent, CbFn, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::geo::LUNAR_CRYSTALLIZE_ENABLE_KEY;
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, zibai as t};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, StrikeType, TargetKind, TargetRef, st, tag, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Zibai;

#[derive(Clone, Default)]
struct State {
    radiance: f64,
    skill_src: i32,
    strides: i32,
    /// How much C6 elevates her lunar damage.
    c6: f64,
}

crate::canon_struct!(State { radiance, strides, c6 } time { skill_src });

const SKILL_KEY: &str = "zibai-skill";
const A1_KEY: &str = "zibai-a1";
const C1_KEY: &str = "zibai-c1";
const C4_KEY: &str = "zibai-c4";
const C6_KEY: &str = "zibai-c6";
const PARTICLE_ICD_KEY: &str = "zibai-particle-icd";
const HIT_ICD_KEY: &str = "zibai-radiance-na-icd";
const REACTION_ICD_KEY: &str = "zibai-radiance-lcr-icd";
const STRIDE_LUNAR: &str = "Spirit Steed's Stride (Lunar-Crystallize)";

const RADIANCE_MAX: f64 = 100.0;
const STRIDE_COST: f64 = 70.0;
const SKILL_HITMARK: i32 = 18;
const STRIDE_HITMARKS: [i32; 2] = [30, 34];
const BURST_HITMARK: i32 = 95;
const CHARGE_HITMARK: i32 = 32;

/// The last hit of every attack; the third one has two.
const ATTACK_HITMARKS: [i32; 4] = [11, 12, 27, 27];
const ATTACK_POISE: [f64; 4] = [52.9, 48.7, 32.3, 81.5];

fn attack_frames() -> [Frames; 4] {
    use Action::*;
    [
        set(set(normal_cancel(11, 40), Attack, 18), Charge, 21),
        set(set(normal_cancel(12, 36), Attack, 18), Walk, 29),
        set(set(normal_cancel(27, 45), Attack, 40), Walk, 40),
        set(normal_cancel(27, 67), Attack, 57),
    ]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 4;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.moonsign = 1;
    ch.body = super::body("zibai");
    ch.state = Box::new(State::default());
    Ok(())
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn add_radiance(sim: &mut Sim, c: usize, n: f64) {
    let k = if sim.chars[c].cons >= 6 { 1.5 } else { 1.0 };
    let s = st_of(sim, c);
    s.radiance = (s.radiance + n * k).min(RADIANCE_MAX);
}

fn shine(sim: &mut Sim, c: usize, src: i32) {
    if state(sim, c).skill_src != src || !sim.status_active(c, SKILL_KEY) {
        return;
    }
    add_radiance(sim, c, 1.0);
    sim.add_task((c, At(src)), |sim, &(c, At(src))| shine(sim, c, src), 6);
}

fn particle_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) && sim.roll("zibai-particle", 0.67) {
            sim.add_status(c, PARTICLE_ICD_KEY, 120, true);
            let d = sim.chars[c].particle_delay;
            sim.queue_particle("zibai", 1.0, Element::Geo, d);
        }
    })
}

fn radiance_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, HIT_ICD_KEY) {
            sim.add_status(c, HIT_ICD_KEY, 30, true);
            add_radiance(sim, c, 5.0);
        }
    })
}

/// The additional hit of the fourth attack.
fn fourth(sim: &mut Sim, c: usize) {
    let mut mult = t::SKILL_LAST_ATTACK_BONUS[sim.chars[c].talent_skill() as usize];
    if sim.chars[c].cons >= 4 && sim.status_active(c, C4_KEY) {
        sim.delete_mod(c, C4_KEY);
        mult *= 2.5;
    }
    let mut ai = hit(c, "Normal 4 (Lunar-Crystallize)", tag::DIRECT_LUNAR_CRYSTALLIZE, Element::Geo, mult);
    ai.ignore_infusion = true;
    ai.use_def = true;
    ai.ignore_def_percent = 1.0;
    let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 2.5)), 4.0);
    sim.queue_attack(ai, ap, 0, 0, vec![particle_cb(c), radiance_cb(c)]);
}

fn stride_hit(sim: &mut Sim, c: usize, i: usize) {
    let mut ai = hit(c, "Spirit Steed's Stride", tag::ELEMENTAL_ART, Element::Geo, t::SKILL_STRIDE[i][sim.chars[c].talent_skill() as usize]);
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = 75.0;
    ai.use_def = true;
    ai.hitlag_halt_frames = 0.02 * 60.0;
    ai.hitlag_factor = 0.01;
    let mut c1 = None;
    if i == 1 {
        ai.abil = STRIDE_LUNAR.into();
        ai.attack_tag = tag::DIRECT_LUNAR_CRYSTALLIZE;
        ai.durability = 0.0;
        ai.ignore_def_percent = 1.0;
        ai.poise_dmg = 50.0;
        if sim.chars[c].ascension >= 1 && sim.status_active(c, A1_KEY) {
            let share = if sim.chars[c].cons >= 2 && sim.moonsign_level() >= 2 { 5.5 } else { 0.6 };
            ai.flat_dmg = sim.char_total_def(c, false) * share;
        }
        // the bonus of C1 is for one stride, but for every enemy it hits
        c1 = cb(c, |sim, _, &c| sim.queue_char_task(c, c, |sim, &c| sim.delete_mod(c, C1_KEY), 1)).filter(|_| sim.status_active(c, C1_KEY));
    }
    let c4 = cb(c, |sim, a, &c| {
        if matches!(a.target, TargetRef::Enemy(_)) {
            sim.add_status(c, C4_KEY, 30 * 60, false);
        }
    });
    let cons = sim.chars[c].cons;
    let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 2.5)), 3.5);
    sim.queue_attack(ai, ap, 0, 0, vec![particle_cb(c), c4.filter(|_| cons >= 4), c1]);
}

fn stride(sim: &mut Sim, c: usize) -> ActionInfo {
    for (i, h) in STRIDE_HITMARKS.into_iter().enumerate() {
        sim.queue_char_task(c, (c, i), |sim, &(c, i)| stride_hit(sim, c, i), h);
    }
    sim.delete_mod(c, REACTION_ICD_KEY);
    let cons = sim.chars[c].cons;
    let s = st_of(sim, c);
    s.strides += 1;
    let last = s.strides >= if cons >= 1 { 5 } else { 4 };
    if cons >= 6 {
        s.c6 = (s.radiance - STRIDE_COST).max(0.0) * 0.016;
        s.radiance = 0.0;
        sim.add_status(c, C6_KEY, 3 * 60, true);
    } else {
        s.radiance = (s.radiance - STRIDE_COST).max(0.0);
    }
    if last {
        sim.delete_mod(c, SKILL_KEY);
    }
    use Action::*;
    abil_info(table(61, &[(Attack, 45), (Skill, 54), (Burst, 45), (Dash, 42), (Jump, 43), (Walk, 47)]), 42, AnimState::Skill)
}

fn c6(sim: &Sim, c: usize, atk: &mut AttackEvent) {
    if atk.info.actor == c && sim.status_active(c, C6_KEY) {
        atk.info.elevation += state(sim, c).c6;
    }
}

impl Kit for Zibai {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        let (cons, ascension) = (sim.chars[c].cons, sim.chars[c].ascension);
        sim.subscribe(Ev::CharacterSwap, "zibai-exit", c, |sim, a, &c| {
            if matches!(a, Args::Swap { prev, .. } if *prev == c) {
                sim.delete_mod(c, SKILL_KEY);
                if sim.chars[c].cons >= 4 {
                    sim.delete_mod(c, C4_KEY);
                    sim.chars[c].reset_normal_counter();
                }
            }
        });
        // gcsim forgets that this needs the full moonsign
        if sim.moonsign_level() >= 2 {
            sim.subscribe(Ev::LunarCrystallize, "zibai-radiance-lcr", c, |sim, a, &c| {
                let enemy = matches!(a, Args::Hit { target: TargetRef::Enemy(_), .. });
                if enemy && sim.status_active(c, SKILL_KEY) && !sim.status_active(c, REACTION_ICD_KEY) {
                    sim.add_status(c, REACTION_ICD_KEY, 4 * 60, true);
                    add_radiance(sim, c, 35.0);
                }
            });
        }
        if ascension >= 1 {
            sim.subscribe(Ev::MoondriftHarmony, "zibai-a1", c, |sim, _, &c| sim.add_status(c, A1_KEY, 4 * 60, true));
        }
        if ascension >= 4 {
            let others = |e: Element| sim.chars.iter().enumerate().filter(|&(i, x)| i != c && x.element == e).count() as f64;
            let mut m = zero_stats();
            (m[st::DEFP], m[st::EM]) = (num(0.15 * others(Element::Geo)), num(60.0 * others(Element::Hydro)));
            sim.add_mod(c, Mod::stat_const("zibai-a4", -1, None, m));
        }
        sim.custom.insert(LUNAR_CRYSTALLIZE_ENABLE_KEY.into(), 1.0);
        for (ev, key, of) in [
            (Ev::EnemyHit, "zibai-lcr-bonus", tag::DIRECT_LUNAR_CRYSTALLIZE),
            (Ev::SpecialReactionAttack, "zibai-lcr-bonus-reaction", tag::REACTION_LUNAR_CRYSTALLIZE),
        ] {
            sim.subscribe(ev, key, (c, of), |sim, a, &(c, of)| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.attack_tag == of {
                    atk.info.base_dmg_bonus += (sim.char_total_def(c, false) / 100.0 * 0.007).min(0.14);
                }
            });
        }
        if cons >= 1 {
            let m = Mod::react("zibai-c1-buff", -1, c, |sim, ai, &c| {
                num(if ai.actor == c && ai.abil == STRIDE_LUNAR && sim.status_active(c, C1_KEY) { 2.2 } else { 0.0 })
            });
            sim.add_mod(c, m);
        }
        if cons >= 2 {
            for i in 0..sim.chars.len() {
                let m = Mod::react("zibai-c2-buff", -1, c, |sim, ai, &c| {
                    let lunar = matches!(ai.attack_tag, tag::DIRECT_LUNAR_CRYSTALLIZE | tag::REACTION_LUNAR_CRYSTALLIZE);
                    num(if lunar && sim.status_active(c, SKILL_KEY) { 0.3 } else { 0.0 })
                });
                sim.add_mod(i, m);
            }
        }
        if cons >= 6 {
            sim.subscribe(Ev::ApplyAttack, "zibai-c6-direct", c, |sim, a, &c| {
                let Args::Attack(atk) = a else { return };
                if atk.info.attack_tag == tag::DIRECT_LUNAR_CRYSTALLIZE {
                    c6(sim, c, atk);
                }
            });
            sim.subscribe(Ev::SpecialReactionAttack, "zibai-c6-reaction", c, |sim, a, &c| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.attack_tag == tag::REACTION_LUNAR_CRYSTALLIZE {
                    c6(sim, c, atk);
                }
            });
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let shift = sim.status_active(c, SKILL_KEY);
        let (normal, geo) = (sim.chars[c].talent_attack() as usize, sim.chars[c].talent_skill() as usize);
        for i in 0..t::ATTACK[n].len() {
            let halt = match (n, i) {
                (0, _) => 0.01,
                (2, 1) => if shift { 0.02 } else { 0.01 },
                (3, _) => 0.03,
                _ => 0.02,
            };
            let ap = match n {
                0 => sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.65)), 2.0),
                1 => sim.combat.box_on_target(PLAYER, Some(pt(0.0, -0.1)), 2.0, 3.3),
                2 => sim.combat.box_on_target(PLAYER, Some(pt(0.0, [0.2, -0.2][i])), 3.6, 2.5),
                _ => sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.9)), 2.8),
            };
            let at = if (n, i) == (2, 0) { 17 } else { ATTACK_HITMARKS[n] };
            if shift {
                let mut ai = melee_hit(c, n, StrikeType::Blunt, t::SKILL_ATTACK[n][i][geo], halt);
                ai.can_be_defense_halted = i == 0;
                ai.poise_dmg = ATTACK_POISE[n];
                ai.element = Element::Geo;
                ai.ignore_infusion = true;
                ai.use_def = true;
                let more = n == 3 && sim.moonsign_level() >= 2;
                sim.queue_char_task(
                    c,
                    (c, ai, ap, more),
                    |sim, (c, ai, ap, more)| {
                        let c = *c;
                        sim.queue_attack(ai.clone(), ap.clone(), 0, 0, vec![particle_cb(c), radiance_cb(c)]);
                        if *more {
                            sim.queue_char_task(c, c, |sim, &c| fourth(sim, c), 20);
                        }
                    },
                    at,
                );
            } else {
                let mut ai = melee_hit(c, n, StrikeType::Slash, t::ATTACK[n][i][normal], halt);
                ai.can_be_defense_halted = i == 0;
                queue_own_hit(sim, c, ai, ap, at, vec![]);
            }
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let shift = sim.status_active(c, SKILL_KEY);
        for i in 0..2 {
            let mut ai = if shift {
                hit(c, "Charge", tag::EXTRA, Element::Geo, t::SKILL_CHARGE[i][sim.chars[c].talent_skill() as usize])
            } else {
                hit(c, "Charge", tag::EXTRA, Element::Physical, t::CHARGE[i][sim.chars[c].talent_attack() as usize])
            };
            ai.icd_tag = icd::TAG_NORMAL_ATTACK;
            ai.strike_type = if shift { StrikeType::Blunt } else { StrikeType::Slash };
            ai.poise_dmg = if shift { 60.0 } else { 0.0 };
            (ai.ignore_infusion, ai.use_def) = (shift, shift);
            // the scale of the hitlag is its time, as in gcsim
            (ai.hitlag_factor, ai.hitlag_halt_frames) = [(0.0, 0.0), (0.06, 0.06 * 60.0)][i];
            ai.can_be_defense_halted = i == 1;
            let (y, r) = [(1.4, 2.3), (1.6, 2.4)][i];
            let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, y)), r);
            sim.queue_attack(ai, ap, CHARGE_HITMARK, CHARGE_HITMARK, vec![]);
        }
        use Action::*;
        let f = table(72, &[(Skill, 70), (Burst, 70), (Dash, CHARGE_HITMARK), (Jump, CHARGE_HITMARK), (Swap, 69)]);
        Ok(abil_info(f, CHARGE_HITMARK, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if sim.status_active(c, SKILL_KEY) {
            return Ok(stride(sim, c));
        }
        let ai = hit(c, "Lunar Phase Shift (0 dmg)", tag::NONE, Element::Physical, 0.0);
        let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 1.3)), 3.1);
        sim.queue_attack(crate::sim::combat::AttackInfo { durability: 0.0, ..ai }, ap, SKILL_HITMARK, SKILL_HITMARK, vec![]);
        sim.add_status(c, SKILL_KEY, 15 * 60 + SKILL_HITMARK, true);
        sim.set_cd_with_delay(c, Action::Skill, 18 * 60, SKILL_HITMARK);
        let src = sim.f;
        let s = st_of(sim, c);
        s.strides = 0;
        s.skill_src = src;
        sim.queue_char_task(
            c,
            (c, At(src)),
            |sim, &(c, At(src))| {
                shine(sim, c, src);
                if sim.chars[c].ascension >= 1 {
                    sim.add_status(c, A1_KEY, 4 * 60, true);
                }
                if sim.chars[c].cons >= 1 {
                    add_radiance(sim, c, 100.0);
                    sim.add_status(c, C1_KEY, 15 * 60, true);
                }
            },
            SKILL_HITMARK,
        );
        use Action::*;
        let f = table(52, &[(Attack, 28), (Skill, 28), (Burst, 29), (Dash, 27), (Jump, 27), (Walk, 41)]);
        Ok(abil_info(f, 27, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_burst() as usize;
        for (i, mult) in t::BURST.iter().enumerate() {
            let mut ai = hit(c, "Burst", tag::ELEMENTAL_BURST, Element::Geo, mult[lvl]);
            ai.strike_type = StrikeType::Blunt;
            ai.poise_dmg = 75.0;
            ai.use_def = true;
            if i == 1 {
                ai.abil = "Burst (Lunar-Crystallize)".into();
                ai.attack_tag = tag::DIRECT_LUNAR_CRYSTALLIZE;
                ai.durability = 0.0;
                ai.ignore_def_percent = 1.0;
                ai.poise_dmg = 100.0;
            }
            let ap = sim.combat.circle_on_target(PLAYER, None, 6.7);
            sim.queue_attack(ai, ap, BURST_HITMARK, BURST_HITMARK, vec![]);
        }
        sim.extend_status(c, SKILL_KEY, 102);
        sim.set_cd(c, Action::Burst, 15 * 60);
        sim.consume_energy(c, 7);
        use Action::*;
        let f = table(103, &[(Attack, 97), (Skill, 98), (Dash, 98), (Jump, 99), (Swap, 96)]);
        Ok(abil_info(f, 96, AnimState::Burst))
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if a == Action::Skill && sim.status_active(c, SKILL_KEY) {
            let ok = state(sim, c).radiance >= STRIDE_COST;
            return (ok, if ok { Failure::None } else { Failure::InsufficientStamina });
        }
        sim.default_action_ready(c, a, p)
    }

    /// C4: under the shift the series of attacks goes on after anything else.
    fn keeps_series(&self, sim: &Sim, c: usize) -> bool {
        sim.chars[c].cons >= 4 && sim.status_active(c, SKILL_KEY)
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        match fields[0].as_str() {
            "radiance" => Ok(if sim.status_active(c, SKILL_KEY) { Value::Float(state(sim, c).radiance) } else { Value::Int(0) }),
            _ => Err(format!("invalid character condition: .{}.{}", sim.chars[c].key, fields.join("."))),
        }
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" => 18,
            "yelan-n0" => 7,
            _ => 0,
        }
    }
}
