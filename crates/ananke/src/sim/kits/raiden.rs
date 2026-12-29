//! Raiden Shogun (electro, polearm): her Eye answers the damage of the party, the bursts of others charge her
//! own, and under it her attacks are burst damage that gives energy back.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, falls, hit, melee_hit, normal_cancel, one_stat, pt, queue_own_hit, set, table};
use crate::num::{Num, floor, lit, num};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{CbFn, Pos, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::{Kind, Mod};
use crate::sim::tables::falls::RAIDEN;
use crate::sim::tables::{icd, raiden as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Raiden;

#[derive(Clone)]
struct State {
    /// Resolve gathered now and spent by the last burst.
    resolve: f64,
    spent: f64,
    /// Electro bonus of A4.
    a4: Num,
    restored: i32,
    c4_waits: bool,
    c6_count: i32,
    burst_src: i32,
    /// The last action that began under the burst: C2 covers it to the end.
    burst_action: i32,
    a1_icd: i32,
    eye_icd: i32,
    restore_icd: i32,
    c6_icd: i32,
}

crate::canon_struct!(State { resolve, spent, a4, restored, c4_waits, c6_count } time { burst_src, burst_action } until { a1_icd, eye_icd, restore_icd, c6_icd });

const BURST_KEY: &str = "raidenburst";
const BURST_HITMARK: i32 = 98;
const EYE_KEY: &str = "raiden-e";
const PARTICLE_ICD_KEY: &str = "raiden-particle-icd";
const MAX_RESOLVE: f64 = 60.0;

const ATTACK_HITMARKS: [&[i32]; 5] = [&[14], &[9], &[14], &[14, 27], &[34]];
const SWORD_HITMARKS: [&[i32]; 5] = [&[12], &[13], &[11], &[22, 33], &[33]];
/// Hitlag, the same with the polearm and the sword; the fourth attack has none.
const ATTACK_HALT: [f64; 5] = [0.02, 0.02, 0.02, 0.0, 0.02];
/// Offset, width and length of the sword hits.
const SWORD_BOX: [&[(f64, f64, f64, f64)]; 5] = [
    &[(0.0, -0.1, 3.8, 4.8)],
    &[(1.0, -1.0, 9.8, 4.5)],
    &[(0.0, -0.1, 3.2, 4.3)],
    &[(1.0, 0.0, 11.0, 6.6), (0.3, -1.5, 4.5, 8.5)],
    &[(0.0, -0.1, 11.0, 5.5)],
];

fn attack_frames() -> [Frames; 5] {
    let f = |hit, all, attack| set(normal_cancel(hit, all), Action::Attack, attack);
    [f(14, 24, 18), f(9, 26, 13), f(14, 36, 26), f(27, 57, 41), normal_cancel(34, 50)]
}

fn sword_frames() -> [Frames; 5] {
    let f = |hit, all, attack| set(normal_cancel(hit, all), Action::Attack, attack);
    [f(12, 21, 19), f(13, 26, 16), f(11, 34, 16), f(33, 67, 44), normal_cancel(33, 59)]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 90.0;
    ch.normal_hit_num = 5;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("raidenshogun");
    ch.state = Box::new(State {
        resolve: 0.0,
        spent: 0.0,
        a4: lit(0.0),
        restored: 0,
        c4_waits: false,
        c6_count: 0,
        burst_src: -1,
        burst_action: -1,
        a1_icd: 0,
        eye_icd: 0,
        restore_icd: 0,
        c6_icd: 0,
    });
    Ok(())
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn add_resolve(sim: &mut Sim, c: usize, n: f64) {
    let s = sim.kit_state::<State>(c);
    s.resolve = (s.resolve + n).min(MAX_RESOLVE);
}

fn excess_er(sim: &Sim, c: usize) -> Num {
    (sim.non_extra_stat(c, st::ER) - 1.0).max(0.0)
}

fn a4(sim: &mut Sim, c: usize) {
    let bonus = excess_er(sim, c) * 0.4;
    sim.kit_state::<State>(c).a4 = bonus;
    sim.queue_char_task(c, c, |sim, &c| a4(sim, c), 30);
}

fn c4(sim: &mut Sim, c: usize) {
    if !std::mem::take(&mut sim.kit_state::<State>(c).c4_waits) {
        return;
    }
    for i in (0..sim.chars.len()).filter(|&i| i != c) {
        sim.add_stat_mod(i, Mod::stat_const("raiden-c4", 600, Some(st::ATKP), one_stat(st::ATKP, 0.3)).hitlag());
    }
}

/// The Eye strikes an enemy damaged by a character under it.
fn eye(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Damage { target, atk, amount } = a else { return };
    if state(sim, c).eye_icd > sim.f || !sim.status_active(atk.info.actor, EYE_KEY) {
        return;
    }
    if matches!(atk.info.attack_tag, tag::EC | tag::BURNING | tag::SWIRL_HYDRO) || *amount == 0.0 {
        return;
    }
    if atk.info.actor == c && atk.info.attack_tag == tag::ELEMENTAL_ART && atk.info.strike_type == StrikeType::Slash {
        return;
    }
    let mut ai = hit(c, "Eye of Stormy Judgement (Strike)", tag::ELEMENTAL_ART, Element::Electro, t::SKILL_TICK[sim.chars[c].talent_skill() as usize]);
    ai.icd_tag = icd::TAG_ELEMENTAL_ART;
    ai.strike_type = StrikeType::Slash;
    let ap = sim.combat.circle_on_target(Pos::Target(*target), None, 4.0);
    let particle = cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 48, true);
        if sim.roll("raiden-particle", 0.5) {
            let d = sim.chars[c].particle_delay;
            sim.queue_particle("raiden", 1.0, Element::Electro, d);
        }
    });
    sim.queue_attack(ai, ap, 5, 5, vec![particle]);
    sim.kit_state::<State>(c).eye_icd = sim.f + 54;
}

/// Energy to the whole party for a sword hit, once a second and five times a burst; C6 — the same for cooldowns.
fn sword_cbs(c: usize) -> Vec<Option<CbFn>> {
    vec![
        cb(c, |sim, a, &c| {
            let f = sim.f;
            let s = sim.kit_state::<State>(c);
            if a.target.kind() != TargetKind::Enemy || f <= s.restore_icd || s.restored >= 5 {
                return;
            }
            s.restored += 1;
            s.restore_icd = f + 60;
            let a4 = if sim.chars[c].ascension >= 4 { floor(excess_er(sim, c) * 100.0) * 0.006 } else { 0.0 };
            let e = t::BURST_RESTORE[sim.chars[c].talent_burst() as usize] * (1.0 + a4);
            for i in 0..sim.chars.len() {
                sim.add_energy(i, "raiden-burst", e);
            }
        }),
        cb(c, |sim, _, &c| {
            let f = sim.f;
            if sim.chars[c].cons < 6 {
                return;
            }
            let s = sim.kit_state::<State>(c);
            if f < s.c6_icd || s.c6_count == 5 {
                return;
            }
            s.c6_icd = f + 60;
            s.c6_count += 1;
            for i in (0..sim.chars.len()).filter(|&i| i != c) {
                sim.char_reduce_cd(i, Action::Burst, 60);
            }
        }),
    ]
}

/// Talent multiplier of a sword hit with the resolve spent on the burst.
fn sword_mult(sim: &Sim, c: usize, m: &[f64]) -> Num {
    let lvl = sim.chars[c].talent_burst() as usize;
    num(m[lvl] + t::RESOLVE_BONUS[lvl] * state(sim, c).spent)
}

fn sword_attack(sim: &mut Sim, c: usize) -> ActionInfo {
    sim.kit_state::<State>(c).burst_action = sim.f;
    let n = sim.chars[c].normal_counter as usize;
    for (i, &hitmark) in SWORD_HITMARKS[n].iter().enumerate() {
        let strike = if n == 2 { StrikeType::Spear } else { StrikeType::Slash };
        let mut ai = melee_hit(c, n, strike, 0.0, ATTACK_HALT[n]);
        ai.abil = format!("Musou Isshin {n}").into();
        ai.attack_tag = tag::ELEMENTAL_BURST;
        ai.element = Element::Electro;
        ai.can_be_defense_halted = n != 3;
        ai.mult = sword_mult(sim, c, t::ATTACK_B[n][i]);
        let (x, y, w, h) = SWORD_BOX[n][i];
        let ap = sim.combat.box_on_target(PLAYER, Some(pt(x, y)), w, h);
        queue_own_hit(sim, c, ai, ap, hitmark, sword_cbs(c));
    }
    let f = sword_frames();
    let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], *SWORD_HITMARKS[n].last().unwrap());
    sim.chars[c].advance_normal_index();
    r
}

fn sword_charge(sim: &mut Sim, c: usize) -> ActionInfo {
    sim.kit_state::<State>(c).burst_action = sim.f;
    for (i, hitmark) in [24, 32].into_iter().enumerate() {
        let mut ai = hit(c, format!("Musou Isshin (Charge Attack {i})"), tag::ELEMENTAL_BURST, Element::Electro, 0.0);
        ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        ai.strike_type = StrikeType::Slash;
        ai.mult = sword_mult(sim, c, t::CHARGE_SWORD[i]);
        ai.hitlag_factor = 0.01;
        if i == 1 {
            ai.hitlag_halt_frames = 1.2;
            ai.can_be_defense_halted = true;
        }
        let ap = sim.combat.box_on_target(PLAYER, Some(pt(0.0, -0.1)), 7.5, 8.0);
        queue_own_hit(sim, c, ai, ap, hitmark, sword_cbs(c));
    }
    use Action::*;
    abil_info(table(56, &[(Dash, 32), (Jump, 32)]), 32, AnimState::ChargeAttack)
}

impl Kit for Raiden {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::EnemyDamage, "raiden-eye", c, eye);
        if sim.chars[c].ascension >= 1 {
            sim.subscribe(Ev::ParticleReceived, "raiden-particle-stacks", c, |sim, _, &c| {
                let f = sim.f;
                let s = sim.kit_state::<State>(c);
                if s.a1_icd <= f {
                    s.a1_icd = f + 180;
                    add_resolve(sim, c, 2.0);
                }
            });
        }
        if sim.chars[c].ascension >= 4 {
            let amount = crate::sim::mods::stat_fn(c, |sim, &c| Some(one_stat(st::ELECTROP, state(sim, c).a4)));
            sim.add_mod(c, Mod::new("raiden-a4", -1, Kind::Stat { stat: Some(st::ELECTROP), extra: true, amount }));
            a4(sim, c);
        }
        sim.subscribe(Ev::EnergyBurst, "raiden-stacks", c, |sim, a, &c| {
            let Args::EnergyBurst { char, cost, .. } = *a else { return };
            if sim.player.active == c {
                return;
            }
            let c1 = match sim.chars[char].element {
                _ if sim.chars[c].cons < 1 => 1.0,
                Element::Electro => 1.8,
                _ => 1.2,
            };
            add_resolve(sim, c, t::RESOLVE_STACK_GAIN[sim.chars[c].talent_burst() as usize] * cost * c1);
        });
        sim.subscribe(Ev::CharacterSwap, "raiden-burst-clear", c, |sim, a, &c| {
            let Args::Swap { prev, .. } = *a else { return };
            if prev == c && sim.status_active(c, BURST_KEY) {
                sim.delete_mod(c, BURST_KEY);
                c4(sim, c);
            }
        });
        if sim.chars[c].cons >= 2 {
            sim.subscribe(Ev::EnemyHit, "raiden-c2-hook", c, |sim, a, &c| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.actor == c && (sim.status_active(c, BURST_KEY) || sim.current_state_start() == state(sim, c).burst_action) {
                    atk.info.ignore_def_percent += 0.6;
                }
            });
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if sim.status_active(c, BURST_KEY) {
            return Ok(sword_attack(sim, c));
        }
        let n = sim.chars[c].normal_counter as usize;
        let lvl = sim.chars[c].talent_attack() as usize;
        for (i, &hitmark) in ATTACK_HITMARKS[n].iter().enumerate() {
            let mut ai = melee_hit(c, n, StrikeType::Slash, t::ATTACK[n][i][lvl], ATTACK_HALT[n]);
            ai.can_be_defense_halted = n != 3;
            let ap = match n {
                0 => sim.combat.box_on_target(PLAYER, Some(pt(0.0, -0.2)), 1.8, 2.8),
                1 => sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, 0.5)), 2.5, 270.0),
                2 => sim.combat.box_on_target(PLAYER, Some(pt(0.0, -1.2)), 1.8, 4.0),
                3 => sim.combat.circle_on_target(PLAYER, Some(pt([-0.5, 0.3][i], 0.7)), 2.8),
                _ => sim.combat.circle_on_target(PLAYER, None, 3.0),
            };
            queue_own_hit(sim, c, ai, ap, hitmark, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], *ATTACK_HITMARKS[n].last().unwrap());
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if sim.status_active(c, BURST_KEY) {
            return Ok(sword_charge(sim, c));
        }
        let mut ai = hit(c, "Charge Attack", tag::EXTRA, Element::Physical, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_EXTRA_ATTACK;
        ai.strike_type = StrikeType::Slash;
        ai.hitlag_halt_frames = 1.2;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        let ap = sim.combat.box_on_target(PLAYER, Some(pt(0.0, -0.1)), 2.8, 4.8);
        sim.queue_attack(ai, ap, 22, 22, vec![]);
        use Action::*;
        Ok(abil_info(table(37, &[(Dash, 22), (Jump, 22), (Swap, 36)]), 22, AnimState::ChargeAttack))
    }

    fn fall(&self, sim: &mut Sim, c: usize, p: &Params, high: bool) -> KResult<ActionInfo> {
        if !sim.status_active(c, BURST_KEY) {
            return falls::plain(sim, c, p, high);
        }
        sim.kit_state::<State>(c).burst_action = sim.f;
        let level = sim.chars[c].talent_burst() as usize;
        Ok(falls::land(sim, c, p, high, &RAIDEN, level, |sim, ai| {
            ai.attack_tag = tag::ELEMENTAL_BURST;
            ai.mult += t::RESOLVE_BONUS[level] * state(sim, c).spent;
            vec![]
        }))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_skill() as usize;
        let ai = hit(c, "Eye of Stormy Judgement", tag::ELEMENTAL_ART, Element::Electro, t::SKILL[lvl]);
        let ap = sim.combat.circle_on_target(PLAYER, None, 5.0);
        sim.queue_attack(ai, ap, 51, 51, vec![]);
        for i in 0..sim.chars.len() {
            let bonus = t::SKILL_BURST_BONUS[lvl] * sim.chars[i].energy_max;
            let give = |sim: &mut Sim, &(i, bonus): &(usize, f64)| {
                let m = Mod::attack(EYE_KEY, 1500, bonus, |_, atk, _, &bonus| {
                    (atk.info.attack_tag == tag::ELEMENTAL_BURST).then(|| one_stat(st::DMGP, bonus))
                });
                sim.add_mod(i, m.hitlag());
            };
            sim.add_task((i, bonus), give, 66);
        }
        sim.set_cd_with_delay(c, Action::Skill, 600, 6);
        use Action::*;
        Ok(abil_info(table(37, &[(Dash, 17), (Jump, 17), (Swap, 36)]), 17, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let src = sim.f;
        let c4_waits = sim.chars[c].cons >= 4;
        let s = sim.kit_state::<State>(c);
        (s.burst_src, s.burst_action) = (src, src);
        (s.restored, s.restore_icd, s.c6_count, s.c6_icd) = (0, 0, 0, 0);
        s.c4_waits |= c4_waits;
        sim.add_status(c, BURST_KEY, 420 + BURST_HITMARK, true);
        if c4_waits {
            let end = |sim: &mut Sim, &(c, At(src)): &(usize, At)| {
                if state(sim, c).burst_src == src {
                    c4(sim, c);
                }
            };
            sim.queue_char_task(c, (c, At(src)), end, 420 + BURST_HITMARK);
        }
        let blow = |sim: &mut Sim, &c: &usize| {
            let s = sim.kit_state::<State>(c);
            s.spent = std::mem::take(&mut s.resolve);
            let spent = s.spent;
            let lvl = sim.chars[c].talent_burst() as usize;
            let mult = t::BURST_BASE[lvl] + t::RESOLVE_BASE_BONUS[lvl] * spent;
            let mut ai = hit(c, "Musou Shinsetsu", tag::ELEMENTAL_BURST, Element::Electro, mult);
            ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
            ai.strike_type = StrikeType::Slash;
            ai.durability = 50.0;
            let ap = sim.combat.box_on_target(PLAYER, Some(pt(0.0, -0.1)), 13.0, 8.0);
            sim.queue_attack(ai, ap, 0, 0, vec![]);
        };
        sim.add_task(c, blow, BURST_HITMARK);
        sim.set_cd(c, Action::Burst, 1080);
        sim.consume_energy(c, 8);
        use Action::*;
        Ok(abil_info(table(112, &[(Attack, 111), (Skill, 111), (Dash, 111), (Swap, 110)]), 110, AnimState::Burst))
    }

    fn action_stam(&self, sim: &Sim, c: usize, a: Action, _p: &Params) -> f64 {
        match a {
            Action::Charge if sim.status_active(c, BURST_KEY) => 20.0,
            Action::Charge => 25.0,
            _ => sim.default_action_stam(c, a),
        }
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 13 } else { 0 }
    }
}
