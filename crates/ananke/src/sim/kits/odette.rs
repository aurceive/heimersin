//! Одетта (крио, меч): двойник-танцор от навыка, повторный навык с ударом звёздной проводимости,
//! стаки a1 (бонус реакций, перетекающий к отряду), взрыв с бонусом звёздных реакций.

use crate::num::{Num, num};
use std::collections::BTreeMap;

use super::{PLAYER, abil, abil_info, attack_info, normal_cancel, pt, set};
use crate::sim::data::At;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackInfo, CbFn, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::geom::Point;
use crate::sim::mods::Mod;
use crate::sim::react::{POLESTAR_FIELD_KEY, STELLAR_CONDUCT_ENABLE_KEY};
use crate::sim::tables::{icd, odette as t};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, StrikeType, TargetKind, tag};
use crate::sim::{Sim, SimResult};

pub struct Odette;

#[derive(Clone, Default)]
struct State {
    dance_src: i32,
    next_atk: usize,
    a1_src: i32,
    a1_self: i64,
    a1_others: i64,
}

crate::canon_struct!(State { next_atk, a1_self, a1_others } time { dance_src, a1_src });

const STELLAR_BONUS_KEY: &str = "odette-stellar-bonus";
const STELLAR_SWIRL_ENABLE_KEY: &str = "stellar-swirl-enabled";
const SSW_KEY: &str = "stellar-swirl";
const STELLAR_TEXT: &str = " (Stellar-Conduct)";
const SWIRL_TEXT: &str = " (Stellar Swirl)";
const SKILL_HITMARK: i32 = 23;
const PARTICLE_ICD_KEY: &str = "odette-particle-icd";
const DANCE_KEY: &str = "odette-dance-double";
const DANCE_UPGRADE_KEY: &str = "odette-dance-double-upgrade";
const SKILL_FIRST_TICK: i32 = 134;
const RECAST_KEY: &str = "odette-skill-recast";
const RECAST_FINAL: i32 = 11 + 9 + 8 + 34;
const RECAST_FIRST_TICK: i32 = 52;
const TICK_DELAY: [i32; 2] = [109, 125];
const RECAST_DOT: [i32; 3] = [11, 11 + 9, 11 + 9 + 8];
const PLUME: usize = 0;
const A1_KEY: &str = "odette-a1";
const A1_TICK_RATE: f64 = 59.25;
const BURST_HITMARKS: [i32; 3] = [112, 112 + 16, 112 + 16 + 12];
const FINAL_HITMARK: i32 = 112 + 16 + 12 + 4;
const BURST_SUMMON: i32 = 1;
const BURST_FIRST_TICK: i32 = 252;
const SWANS_DREAM_KEY: &str = "odette-snow-swans-dream";
const CHARGE_HITMARK: i32 = 30;
const NORMAL_HIT_NUM: i64 = 5;

const ATTACK_HITMARKS: [&[i32]; 5] = [&[9], &[9], &[16, 16 + 15], &[15], &[15]];
const ATTACK_HALT: [&[f64]; 5] = [&[0.03], &[0.03], &[0.0, 0.03], &[0.05], &[0.00]];
const ATTACK_DEF_HALT: [&[bool]; 5] = [&[true], &[true], &[false, false], &[false], &[true]];
const ATTACK_HITBOXES: [&[f64]; 5] = [&[2.0], &[1.6], &[1.8], &[3.3, 4.5], &[3.7]];
const ATTACK_OFFSETS: [(f64, f64); 5] = [(0.0, 1.0), (0.0, 0.5), (0.0, 0.4), (-0.2, -0.6), (0.0, 0.4)];

fn attack_frames() -> [Frames; 5] {
    [
        set(set(normal_cancel(9, 25), Action::Attack, 17), Action::Walk, 19),
        set(set(normal_cancel(9, 23), Action::Attack, 19), Action::Charge, 21),
        set(set(normal_cancel(31, 69), Action::Attack, 54), Action::Walk, 63),
        set(set(normal_cancel(15, 85), Action::Attack, 53), Action::Charge, 73),
        set(normal_cancel(15, 70), Action::Attack, 62),
    ]
}

fn frames_with(n: i32, s: &[(Action, i32)]) -> Frames {
    let mut f = abil(n);
    for &(a, v) in s {
        f = set(f, a, v);
    }
    f
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = NORMAL_HIT_NUM;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.body = super::body("odette");
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Radiance {
    None,
    Conduct,
    Swirl,
}

fn radiance(sim: &Sim, c: usize) -> Radiance {
    if sim.status_active(c, POLESTAR_FIELD_KEY) {
        Radiance::Conduct
    } else if sim.status_active(c, SSW_KEY) {
        Radiance::Swirl
    } else {
        Radiance::None
    }
}

fn special(sim: &Sim, c: usize) -> bool {
    sim.status_active(c, DANCE_KEY) && sim.status_active(c, RECAST_KEY)
}

fn glimmer(sim: &Sim, c: usize) -> Num {
    if sim.chars[c].ascension < 4 {
        return num(1.0);
    }
    let scaling = (sim.char_total_atk(c) - 1000.0).max(0.0);
    let buff = (scaling / 100.0 * 0.015).min(0.3);
    1.0 + buff
}

fn particle_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy {
            return;
        }
        if sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 12 * 60, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("odette", 5.0, Element::Cryo, d);
    })
}

fn a1_max(sim: &Sim, c: usize) -> i64 {
    4 + if sim.chars[c].cons >= 1 { 2 } else { 0 }
}

fn a1_ticker(sim: &mut Sim, c: usize, src: i32, frac: f64) {
    let s = sim.kit_state_ref::<State>(c);
    if s.a1_src != src || s.a1_self == 0 || s.a1_others == a1_max(sim, c) || !sim.status_active(c, DANCE_KEY) {
        return;
    }
    let delay_int = A1_TICK_RATE.trunc();
    let m = A1_TICK_RATE - delay_int;
    let frac = frac + m;
    let extra = frac.trunc();
    let new_frac = frac - extra;
    sim.queue_char_task(c, (c, At(src), new_frac), |sim, &(c, At(src), f)| a1_ticker(sim, c, src, f), (delay_int + extra) as i32);
    if sim.player.active == c {
        return;
    }
    let remove = if sim.chars[c].cons >= 1 { 2 } else { 1 };
    let reduce = if sim.chars[c].cons >= 6 { 0 } else { 1 };
    let max = a1_max(sim, c);
    let s = st_of(sim, c);
    let stacks = remove.min(s.a1_self);
    s.a1_self -= stacks * reduce;
    s.a1_others = (s.a1_others + stacks).min(max);
}

fn start_dance(sim: &mut Sim, c: usize, first: usize, first_delay: i32, refresh: bool) {
    let src = sim.f;
    st_of(sim, c).dance_src = src;
    sim.add_status(c, DANCE_KEY, 1262, false);
    sim.add_task((c, At(src), first), |sim, &(c, At(src), t)| dance_ticker(sim, c, src, t), first_delay);
    if !refresh && sim.chars[c].ascension >= 1 {
        let max = a1_max(sim, c);
        let f = sim.f;
        let s = st_of(sim, c);
        s.a1_self = max;
        s.a1_others = 0;
        s.a1_src = f;
        a1_ticker(sim, c, f, 0.0);
    }
    if sim.chars[c].cons >= 2 {
        unimplemented!("odette c2");
    }
}

fn dance_ticker(sim: &mut Sim, c: usize, src: i32, typ: usize) {
    if st_of(sim, c).dance_src != src || !sim.status_active(c, DANCE_KEY) {
        return;
    }
    let lvl = sim.chars[c].talent_skill() as usize;
    let mut ai = AttackInfo {
        actor: c,
        attack_tag: tag::ELEMENTAL_ART,
        icd_tag: icd::TAG_NONE,
        icd_group: icd::GROUP_DEFAULT,
        strike_type: StrikeType::Default,
        element: Element::Cryo,
        durability: 25.0,
        ..Default::default()
    };
    let mut offset = Point::default();
    if typ == PLUME {
        ai.abil = "\"Plume\" Dance Move".into();
        ai.mult = num(t::PLUME[lvl]);
    } else {
        ai.abil = "\"Wing\" Dance Move".into();
        ai.mult = num(t::WING[lvl]);
        offset = pt(0.0, 1.0);
    }
    let ap = sim.combat.circle_on_target(sim.primary(), Some(offset), 4.0);
    sim.queue_attack(ai, ap.clone(), 0, 0, vec![]);
    let next = (typ + 1) % 2;
    st_of(sim, c).next_atk = next;
    sim.add_task((c, At(src), next), |sim, &(c, At(src), t)| dance_ticker(sim, c, src, t), TICK_DELAY[typ]);
    if !sim.status_active(c, DANCE_UPGRADE_KEY) {
        return;
    }
    let r = radiance(sim, c);
    if r == Radiance::None {
        return;
    }
    let (base, ssc, ssw) = if typ == PLUME {
        ("\"Plume\" Dance Move", t::PLUME_SSC, t::PLUME_S_SW)
    } else {
        ("\"Wing\" Dance Move", t::WING_SSC, t::WING_S_SW)
    };
    let mult = if r == Radiance::Conduct { ssc[lvl] } else { ssw[lvl] };
    let mut st_ai = AttackInfo {
        actor: c,
        icd_tag: icd::TAG_NONE,
        icd_group: icd::GROUP_DEFAULT,
        strike_type: StrikeType::Default,
        element: Element::Cryo,
        ignore_def_percent: 1.0,
        mult: num(mult * glimmer(sim, c)),
        ..Default::default()
    };
    if r == Radiance::Conduct {
        st_ai.attack_tag = tag::DIRECT_STELLAR_CONDUCT;
        st_ai.abil = format!("{base}{STELLAR_TEXT}");
    } else {
        st_ai.attack_tag = tag::DIRECT_STELLAR_SWIRL;
        st_ai.abil = format!("{base}{SWIRL_TEXT}");
    }
    sim.queue_attack(st_ai, ap, 0, 0, vec![]);
}

fn skill_recast(sim: &mut Sim, c: usize) -> ActionInfo {
    let lvl = sim.chars[c].talent_skill() as usize;
    let ai = AttackInfo {
        actor: c,
        abil: "Coda at Dawn's Tolling".into(),
        attack_tag: tag::ELEMENTAL_ART,
        icd_tag: icd::TAG_ODETTE_DANCE_DUO,
        icd_group: icd::GROUP_ODETTE_DANCE_DUO,
        strike_type: StrikeType::Default,
        element: Element::Cryo,
        durability: 25.0,
        mult: num(t::CODA_DO_T[lvl]),
        ..Default::default()
    };
    let ap = sim.circle_on_player(Some(pt(0.0, 0.5)), 4.2);
    for d in RECAST_DOT {
        sim.queue_attack(ai.clone(), ap.clone(), d, d, vec![particle_cb(c)]);
    }
    sim.queue_char_task(c, c, |sim, &c| {
            let lvl = sim.chars[c].talent_skill() as usize;
            let mut f = AttackInfo {
                actor: c,
                abil: format!("Coda at Dawn's Tolling{STELLAR_TEXT}"),
                attack_tag: tag::DIRECT_STELLAR_CONDUCT,
                icd_tag: icd::TAG_NONE,
                icd_group: icd::GROUP_DEFAULT,
                strike_type: StrikeType::Default,
                element: Element::Cryo,
                mult: num(t::CODA_SSC[lvl] * glimmer(sim, c)),
                hitlag_halt_frames: 2.4,
                hitlag_factor: 0.01,
                ignore_def_percent: 1.0,
                ..Default::default()
            };
            if radiance(sim, c) == Radiance::Swirl {
                f.abil = format!("Coda at Dawn's Tolling{SWIRL_TEXT}");
                f.attack_tag = tag::DIRECT_STELLAR_SWIRL;
                f.mult = num(t::CODA_S_SW[lvl] * glimmer(sim, c));
            }
            let ap = sim.circle_on_player(None, 4.6);
            sim.queue_attack(f, ap, 0, 0, vec![particle_cb(c)]);
            sim.add_status(c, DANCE_UPGRADE_KEY, 20 * 60, false);
            if sim.chars[c].cons >= 1 {
                unimplemented!("odette c1");
            }
        },
        RECAST_FINAL,
    );
    let src = sim.f;
    st_of(sim, c).dance_src = src;
    sim.add_task((c, At(src)), |sim, &(c, At(src))| dance_ticker(sim, c, src, PLUME), RECAST_FINAL + RECAST_FIRST_TICK);
    sim.set_cd(c, Action::SpecialSkill, 15 * 60);
    sim.delete_mod(c, RECAST_KEY);
    let fr = frames_with(
        76,
        &[(Action::Attack, 75), (Action::Burst, 76), (Action::Dash, 74), (Action::Jump, 75), (Action::Walk, 75), (Action::Swap, 74)],
    );
    abil_info(fr, fr[Action::Swap as usize], AnimState::Skill)
}

fn stellar_reaction(t: u8) -> bool {
    t == tag::DIRECT_STELLAR_CONDUCT || t == tag::DIRECT_STELLAR_SWIRL || t == tag::REACTION_STELLAR_SWIRL
}

impl Kit for Odette {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.custom.insert(STELLAR_CONDUCT_ENABLE_KEY.into(), 1.0);
        sim.custom.insert(STELLAR_SWIRL_ENABLE_KEY.into(), 1.0);
        sim.subscribe(Ev::EnemyHit, STELLAR_BONUS_KEY, c, |sim, a, &c| {
            let Args::Hit { atk, .. } = a else { return };
            if atk.info.attack_tag != tag::DIRECT_STELLAR_CONDUCT && atk.info.attack_tag != tag::DIRECT_STELLAR_SWIRL {
                return;
            }
            let bonus = (sim.char_total_atk(c) / 100.0 * 0.007).min(0.14);
            atk.info.base_dmg_bonus += bonus;
        });
        sim.subscribe(Ev::SpecialReactionAttack, &format!("{STELLAR_BONUS_KEY}-reaction"), c, |sim, a, &c| {
            let Args::Hit { atk, .. } = a else { return };
            if atk.info.attack_tag != tag::REACTION_STELLAR_SWIRL {
                return;
            }
            let bonus = (sim.char_total_atk(c) / 100.0 * 0.007).min(0.14);
            atk.info.base_dmg_bonus += bonus;
        });
        // a1
        if sim.chars[c].ascension >= 1 {
            let key = format!("{A1_KEY}-buff");
            sim.add_mod(
                c,
                Mod::react(&key, -1, c, |sim, ai, &c| {
                    if !stellar_reaction(ai.attack_tag) || !sim.status_active(c, DANCE_KEY) {
                        return num(0.0);
                    }
                    num(sim.kit_state_ref::<State>(c).a1_self as f64 * 0.15)
                }),
            );
            for i in 0..sim.chars.len() {
                if i == c {
                    continue;
                }
                sim.add_mod(
                    i,
                    Mod::react(&key, -1, c, |sim, ai, &c| {
                        if !stellar_reaction(ai.attack_tag) || !sim.status_active(c, DANCE_KEY) {
                            return num(0.0);
                        }
                        num(sim.kit_state_ref::<State>(c).a1_others as f64 * 0.15)
                    }),
                );
            }
        }
        if sim.chars[c].cons >= 2 {
            return Err("odette c2+ is not implemented yet".into());
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let lvl = sim.chars[c].talent_attack() as usize;
        for (i, mult) in t::ATTACK[n].iter().enumerate() {
            let ai = AttackInfo {
                abil: format!("Normal {n}"),
                actor: c,
                attack_tag: tag::NORMAL,
                icd_tag: icd::TAG_NORMAL_ATTACK,
                icd_group: icd::GROUP_DEFAULT,
                strike_type: StrikeType::Slash,
                element: Element::Physical,
                durability: 25.0,
                mult: num(mult[lvl]),
                hitlag_factor: 0.01,
                hitlag_halt_frames: ATTACK_HALT[n][i] * 60.0,
                can_be_defense_halted: ATTACK_DEF_HALT[n][i],
                ..Default::default()
            };
            let (ox, oy) = ATTACK_OFFSETS[n];
            let off = Some(pt(ox, oy));
            let ap = if n == 3 {
                sim.box_on_player(off, ATTACK_HITBOXES[n][0], ATTACK_HITBOXES[n][1])
            } else {
                sim.circle_on_player(off, ATTACK_HITBOXES[n][0])
            };
            sim.queue_char_task(c, (ai, ap), |sim, (ai, ap)| sim.queue_attack(ai.clone(), ap.clone(), 0, 0, vec![]), ATTACK_HITMARKS[n][i]);
        }
        let fr = attack_frames();
        let hm = ATTACK_HITMARKS[n];
        let info = attack_info(sim, c, &fr, fr[n][Action::Invalid as usize], hm[hm.len() - 1]);
        sim.chars[c].advance_normal_index();
        Ok(info)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_attack() as usize;
        let ai = AttackInfo {
            abil: "Charge".into(),
            actor: c,
            attack_tag: tag::EXTRA,
            icd_tag: icd::TAG_NORMAL_ATTACK,
            icd_group: icd::GROUP_DEFAULT,
            strike_type: StrikeType::Slash,
            element: Element::Physical,
            durability: 25.0,
            mult: num(t::CHARGE[lvl]),
            ..Default::default()
        };
        let ap = sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(-0.2, -0.6)), 3.3, 4.8);
        sim.queue_attack(ai, ap, CHARGE_HITMARK, CHARGE_HITMARK, vec![]);
        let fr = frames_with(
            83,
            &[
                (Action::Attack, 83),
                (Action::Skill, 57),
                (Action::Burst, 58),
                (Action::Dash, CHARGE_HITMARK),
                (Action::Jump, CHARGE_HITMARK),
                (Action::Walk, 82),
                (Action::Swap, CHARGE_HITMARK),
            ],
        );
        Ok(abil_info(fr, CHARGE_HITMARK, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if special(sim, c) {
            return Ok(skill_recast(sim, c));
        }
        let lvl = sim.chars[c].talent_skill() as usize;
        let ai = AttackInfo {
            actor: c,
            abil: "Adagio: Phantom Night Dancers".into(),
            attack_tag: tag::ELEMENTAL_ART,
            icd_tag: icd::TAG_NONE,
            icd_group: icd::GROUP_DEFAULT,
            strike_type: StrikeType::Default,
            element: Element::Cryo,
            durability: 25.0,
            mult: num(t::SKILL[lvl]),
            ..Default::default()
        };
        let ap = sim.circle_on_player(None, 4.0);
        sim.queue_attack(ai, ap, SKILL_HITMARK, SKILL_HITMARK, vec![particle_cb(c)]);
        sim.queue_char_task(c, c, |sim, &c| start_dance(sim, c, PLUME, SKILL_FIRST_TICK, false), 23);
        sim.add_status(c, RECAST_KEY, 394, true);
        sim.set_cd_with_delay(c, Action::Skill, 15 * 60, 14);
        let fr = frames_with(
            42,
            &[(Action::Attack, 41), (Action::Skill, 41), (Action::Burst, 41), (Action::Dash, 40), (Action::Walk, 41), (Action::Swap, 40)],
        );
        Ok(abil_info(fr, fr[Action::Swap as usize], AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_burst() as usize;
        let ai = AttackInfo {
            actor: c,
            abil: "Presto: Bluebird Finale (Slash)".into(),
            attack_tag: tag::ELEMENTAL_BURST,
            icd_tag: icd::TAG_ELEMENTAL_BURST,
            icd_group: icd::GROUP_DEFAULT,
            strike_type: StrikeType::Default,
            element: Element::Cryo,
            durability: 25.0,
            mult: num(t::BURST[lvl]),
            ..Default::default()
        };
        let ap = sim.circle_on_player(None, 7.0);
        for (i, &d) in BURST_HITMARKS.iter().enumerate() {
            let mut a = ai.clone();
            if i == 0 {
                a.strike_type = StrikeType::Blunt;
                a.poise_dmg = 30.0;
            }
            let ap = ap.clone();
            sim.queue_char_task(c, (a, ap), |sim, (a, ap)| sim.queue_attack(a.clone(), ap.clone(), 0, 0, vec![]), d);
        }
        let ap2 = ap.clone();
        sim.queue_char_task(c, (c, ap2), |sim, (c, ap2)| {
                let c = *c;
                let lvl = sim.chars[c].talent_burst() as usize;
                let f = AttackInfo {
                    actor: c,
                    abil: "Presto: Bluebird Finale (Final)".into(),
                    attack_tag: tag::ELEMENTAL_BURST,
                    icd_tag: icd::TAG_ELEMENTAL_BURST,
                    icd_group: icd::GROUP_DEFAULT,
                    strike_type: StrikeType::Default,
                    element: Element::Cryo,
                    durability: 25.0,
                    mult: num(t::BURST_FINAL[lvl]),
                    ..Default::default()
                };
                sim.queue_attack(f, ap2.clone(), 0, 0, vec![]);
                let buff = t::BURST_BUFF[lvl];
                let m = Mod::react(SWANS_DREAM_KEY, 20 * 60, buff, |_, ai, &buff| {
                    if stellar_reaction(ai.attack_tag) { num(buff) } else { num(0.0) }
                })
                .hitlag();
                sim.add_mod(c, m);
                if sim.chars[c].cons >= 4 {
                    unimplemented!("odette c4");
                }
            },
            FINAL_HITMARK,
        );
        let (next, refresh) = if sim.status_active(c, DANCE_KEY) {
            (st_of(sim, c).next_atk, true)
        } else {
            (PLUME, false)
        };
        sim.queue_char_task(c, (c, next, refresh), |sim, &(c, next, refresh)| start_dance(sim, c, next, BURST_FIRST_TICK, refresh), BURST_SUMMON);
        sim.add_status(c, RECAST_KEY, 6 * 60 + BURST_SUMMON, false);
        sim.consume_energy(c, 7);
        sim.set_cd_with_delay(c, Action::Burst, 15 * 60, 0);
        let fr = frames_with(
            126,
            &[(Action::Attack, 108), (Action::Skill, 107), (Action::Dash, 108), (Action::Jump, 109), (Action::Swap, 106)],
        );
        Ok(abil_info(fr, fr[Action::Swap as usize], AnimState::Burst))
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if a == Action::Skill && special(sim, c) {
            if sim.chars[c].charges(Action::SpecialSkill) > 0 {
                return (true, Failure::None);
            }
            return (false, Failure::SkillCd);
        }
        sim.default_action_ready(c, a, p)
    }

    fn cd_action(&self, sim: &Sim, c: usize, a: Action) -> Action {
        if a == Action::Skill && special(sim, c) { Action::SpecialSkill } else { a }
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        let s = sim.kit_state_ref::<State>(c);
        match fields[0].as_str() {
            "a1-stacks-self" => Ok(Value::Int(if sim.status_active(c, DANCE_KEY) { s.a1_self } else { 0 })),
            "a1-stacks-other" => Ok(Value::Int(if sim.status_active(c, DANCE_KEY) { s.a1_others } else { 0 })),
            _ => Err(format!("invalid character condition: .{}.{}", sim.chars[c].key, fields.join("."))),
        }
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 12 } else { 0 }
    }
}
