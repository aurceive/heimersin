//! Николь (пиро, катализатор): навык со щитом и атакой отряду, взрыв с проекциями от ударов активного
//! героя.

use crate::num::{Num, lit, num};
use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info_windup, normal_cancel, one_stat, pt, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, CbFn, Pos, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::{Kind, Mod, stat_fn};
use crate::sim::shield::{Shield, ShieldType};
use crate::sim::tables::{icd, nicole as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag, total_atk, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Nicole;

#[derive(Clone, Default)]
struct State {
    skill_buff: Num,
    projections: i32,
    a1_src: i32,
    /// C2: the frame of the last upgrade, by character; an older ticker stops.
    c2_src: [i32; 4],
    /// C4: hits left with Pathfinder's Blessing, by character.
    c4_hits: [i32; 4],
}

crate::canon_struct!(State { skill_buff, projections, c4_hits } time { a1_src, c2_src });

const PARTICLE_ICD_KEY: &str = "nicole-particle-icd";
const SKILL_BUFF_KEY: &str = "grace-of-kenosis";
const A1_KEY: &str = "guidance-of-theosis";
const BURST_KEY: &str = "silent-contemplation";
const BURST_ICD_KEY: &str = "nicole-burst-projection-icd";
const C1_ICD_KEY: &str = "nicole-c1-icd";
const C2_KEY: &str = "nicole-c2";
const C4_KEY: &str = "nicole-c4";
const C4_ICD_KEY: &str = "nicole-c4-icd";
const PROJECTION_HITMARK: i32 = 30;
const SKILL_HITMARK: i32 = 9;
const SKILL_DUR: i32 = 20 * 60;
const BURST_HITMARK: i32 = 108;
const CHARGE_HITMARK: i32 = 66;
const ATTACK_HITMARKS: [i32; 3] = [10, 8, 38];

fn attack_frames() -> [Frames; 3] {
    let f = |hit, all, attack, charge| set(set(normal_cancel(hit, all), Action::Attack, attack), Action::Charge, charge);
    [f(10, 26, 18, 19), f(8, 34, 22, 17), f(38, 67, 52, 52)]
}

pub fn new(sim: &mut Sim, c: usize, p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 3;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("nicole");
    ch.is_hexerei = super::hexerei(p);
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn info(c: usize, abil: &str, attack_tag: u8, element: Element, mult: f64) -> AttackInfo {
    AttackInfo {
        actor: c,
        abil: abil.into(),
        attack_tag,
        icd_tag: icd::TAG_NONE,
        icd_group: icd::GROUP_DEFAULT,
        strike_type: StrikeType::Default,
        element,
        durability: 25.0,
        mult: num(mult),
        ..Default::default()
    }
}

fn particle_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 30, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("nicole", 5.0, Element::Pyro, d);
    })
}

/// a1: ещё 300 атаки тому, на ком бафф навыка; `dur` меньше 0 — на весь остаток баффа.
fn a1_upgrade(sim: &mut Sim, c: usize, to: usize, dur: i32) {
    let left = sim.mod_duration(to, SKILL_BUFF_KEY);
    let dur = if dur < 0 { left } else { dur.min(left) };
    if dur == 0 {
        return;
    }
    let mut m = zero_stats();
    m[st::ATK] = num(300.0);
    sim.add_mod(to, Mod::stat_const(A1_KEY, dur, Some(st::ATK), m));
    let cons = sim.chars[c].cons;
    if cons >= 2 {
        let src = sim.f;
        st_of(sim, c).c2_src[to] = src;
        c2_tick(sim, c, to, src);
    }
    if cons >= 4 && !sim.status_active(to, C4_ICD_KEY) {
        sim.add_status(to, C4_ICD_KEY, 16 * 60, true);
        sim.add_status(to, C4_KEY, 20 * 60, true);
        st_of(sim, c).c4_hits[to] = 8;
    }
    // C6: when Nicole's own buff is upgraded, so are all the others
    if cons >= 6 && to == c {
        for i in (0..sim.chars.len()).filter(|&i| i != c) {
            a1_upgrade(sim, c, i, -1);
        }
    }
}

/// C2: while the upgraded buff lasts, enemies near have less resistance to the element of its holder.
fn c2_tick(sim: &mut Sim, c: usize, who: usize, src: i32) {
    if !sim.status_active(who, A1_KEY) || sim.kit_state_ref::<State>(c).c2_src[who] != src {
        return;
    }
    let ele = sim.chars[who].element;
    let area = sim.combat.circle_on_target(PLAYER, None, 10.0);
    for e in sim.combat.enemies_within(&area) {
        sim.enemy_add_resist_mod(e, &format!("nicole-c2-{}", ele.name()), 60, true, ele, -0.25);
    }
    sim.add_task((c, who, At(src)), |sim, &(c, who, At(src))| c2_tick(sim, c, who, src), 18);
}

/// C1: once in six seconds a hit of the active character calls a projection even without the burst.
fn c1_init(sim: &mut Sim, c: usize) {
    sim.subscribe(Ev::EnemyHit, "nicole-c1", c, |sim, a, &c| {
        let Args::Hit { target, atk } = a else { return };
        let who = atk.info.actor;
        if target.kind() != TargetKind::Enemy || who != sim.player.active || sim.status_active(c, C1_ICD_KEY) {
            return;
        }
        sim.add_status(c, C1_ICD_KEY, 6 * 60, true);
        sim.add_task(
            (c, who, *target),
            |sim, &(c, who, target)| {
                let mut ai = info(who, "Arcane Projection: Unity", tag::NONE, sim.chars[who].element, 6.0);
                ai.durability = 0.0;
                ai.flat_dmg = hex_flat(sim, c, who);
                let ap = sim.combat.circle_on_target(Pos::Target(target), None, 4.5);
                sim.queue_attack(ai, ap, 0, 0, vec![]);
            },
            PROJECTION_HITMARK,
        );
    });
}

/// C4: eight hits of a character with the blessing are stronger by a part of Nicole's ATK.
fn c4_init(sim: &mut Sim, c: usize) {
    sim.subscribe(Ev::EnemyHit, "nicole-c4-hook", c, |sim, a, &c| {
        let Args::Hit { target, atk } = a else { return };
        let who = atk.info.actor;
        let ok = matches!(atk.info.attack_tag, tag::NORMAL | tag::EXTRA | tag::PLUNGE | tag::ELEMENTAL_ART | tag::ELEMENTAL_ART_HOLD | tag::ELEMENTAL_BURST);
        if !ok || target.kind() != TargetKind::Enemy || !sim.status_active(who, C4_KEY) || sim.kit_state_ref::<State>(c).c4_hits[who] <= 0 {
            return;
        }
        st_of(sim, c).c4_hits[who] -= 1;
        atk.info.flat_dmg += 0.7 * sim.char_total_atk(c);
    });
}

/// Прибавка к проекции: герой ведьминого круга, когда их в отряде хотя бы двое.
fn hex_flat(sim: &Sim, c: usize, who: usize) -> Num {
    if sim.chars[c].is_hexerei && sim.hexerei_count() >= 2 && sim.chars[who].is_hexerei { sim.char_total_atk(c) * 3.0 } else { num(0.0) }
}

impl Kit for Nicole {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::EnemyHit, "nicole-burst-hook", c, |sim, a, &c| {
            let Args::Hit { target, atk } = a else { return };
            let who = atk.info.actor;
            if target.kind() != TargetKind::Enemy || who != sim.player.active || sim.kit_state_ref::<State>(c).projections >= 4 {
                return;
            }
            if !sim.status_active(c, BURST_KEY) || sim.status_active(c, BURST_ICD_KEY) {
                return;
            }
            sim.add_status(c, BURST_ICD_KEY, 3 * 60, true);
            st_of(sim, c).projections += 1;
            sim.add_task(
                (c, who, *target),
                |sim, &(c, who, target)| {
                    let mult = t::BURST_PROJECTION[sim.chars[c].talent_burst() as usize];
                    let mut ai = info(who, "Arcane Projection", tag::NONE, sim.chars[who].element, mult);
                    ai.durability = 0.0;
                    ai.flat_dmg = hex_flat(sim, c, who);
                    // у Альбедо, Рэйзора, Сахарозы и Кли проекция бьёт из другого места
                    let off = if sim.chars[who].key == "sucrose" { pt(-1.5, 2.5) } else { pt(-2.5, 2.5) };
                    let ap = sim.combat.circle_on_target(Pos::Target(target), Some(off), 4.5);
                    sim.queue_attack(ai, ap, 0, 0, vec![]);
                },
                PROJECTION_HITMARK,
            );
        });
        if sim.chars[c].ascension >= 1 {
            sim.subscribe(Ev::CharacterSwap, "nicole-a1", c, |sim, a, &c| {
                let Args::Swap { prev, next } = a else { return };
                let (prev, next) = (*prev, *next);
                if prev != c && sim.chars[c].cons < 6 {
                    sim.delete_mod(prev, A1_KEY);
                }
                let src = sim.f;
                st_of(sim, c).a1_src = src;
                if next == c {
                    return;
                }
                let delay = if sim.chars[next].is_hexerei { 0 } else { 3 * 60 };
                sim.queue_char_task(
                    c,
                    (c, next, At(src)),
                    |sim, &(c, next, At(src))| {
                        if sim.kit_state_ref::<State>(c).a1_src == src {
                            a1_upgrade(sim, c, next, -1);
                        }
                    },
                    delay,
                );
            });
        }
        // a4: стихийный удар активного героя усиливает и саму Николь
        sim.subscribe(Ev::EnemyHit, "nicole-a4", c, |sim, a, &c| {
            let Args::Hit { target, atk } = a else { return };
            if target.kind() != TargetKind::Enemy || atk.info.actor != sim.player.active {
                return;
            }
            if matches!(atk.info.element, Element::None | Element::Physical | Element::Frozen | Element::Quicken) {
                return;
            }
            let dur = if sim.chars[c].cons >= 6 { -1 } else { 8 * 60 };
            a1_upgrade(sim, c, c, dur);
        });
        let cons = sim.chars[c].cons;
        if cons >= 1 {
            c1_init(sim, c);
        }
        if cons >= 4 {
            c4_init(sim, c);
        }
        if cons >= 6 {
            sim.subscribe(Ev::EnemyHit, "nicole-c6-hook", c, |sim, a, _| {
                let Args::Hit { atk, .. } = a else { return };
                if sim.status_active(atk.info.actor, A1_KEY) {
                    atk.info.ignore_def_percent += 0.4;
                }
            });
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let windup = match sim.current_state() {
            AnimState::NormalAttack if n == 0 => 7,
            AnimState::ChargeAttack => 3,
            _ => 0,
        };
        let mut ai = info(c, &format!("Normal {n}"), tag::NORMAL, Element::Pyro, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        let ap = match n {
            0 => sim.combat.box_on_target(sim.primary(), Some(pt(0.0, -1.0)), 4.0, 2.0),
            1 => sim.combat.circle_on_target(sim.primary(), None, 2.0),
            _ => sim.combat.circle_on_target(sim.primary(), None, 2.5),
        };
        sim.queue_attack(ai, ap, ATTACK_HITMARKS[n] + windup, ATTACK_HITMARKS[n] + windup, vec![]);
        let r = attack_info_windup(sim, c, &attack_frames(), ATTACK_HITMARKS[n], windup);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let windup = if sim.current_state() == AnimState::Idle { 2 } else { 0 };
        sim.add_task(
            c,
            |sim, &c| {
                let ai = info(c, "Charge", tag::EXTRA, Element::Pyro, t::CHARGE[sim.chars[c].talent_attack() as usize]);
                let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 3.0);
                sim.queue_attack(ai, ap, 0, 0, vec![]);
            },
            CHARGE_HITMARK,
        );
        use Action::*;
        let h = CHARGE_HITMARK;
        let f = table(99, &[(Skill, h), (Burst, h), (Dash, h), (Jump, h), (Swap, h)]);
        Ok(ActionInfo::new((f, windup), |_, a, (f, w)| f[a as usize] - w, 99 - windup, h - windup, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_skill() as usize;
        let ai = info(c, "Revelation: Uncreated Light", tag::ELEMENTAL_ART, Element::Pyro, t::SKILL[lvl]);
        let ap = sim.combat.circle_on_target(PLAYER, None, 5.0);
        sim.queue_attack(ai, ap, SKILL_HITMARK, SKILL_HITMARK, vec![particle_cb(c)]);
        // старые баффы снимаются до снимка атаки
        for i in 0..sim.chars.len() {
            sim.delete_mod(i, SKILL_BUFF_KEY);
        }
        if sim.chars[c].ascension >= 1 {
            for i in 0..sim.chars.len() {
                sim.delete_mod(i, A1_KEY);
            }
        }
        for i in 0..sim.chars.len() {
            sim.delete_mod(i, C2_KEY);
        }
        sim.queue_char_task(
            c,
            c,
            |sim, &c| {
                let lvl = sim.chars[c].talent_skill() as usize;
                let hp = t::SKILL_SHIELD_ATK[lvl] * sim.char_total_atk(c) + t::SKILL_SHIELD_FLAT[lvl];
                let f = sim.f;
                sim.add_shield(Shield {
                    owner: c,
                    target: -1,
                    typ: ShieldType::NicoleSkill,
                    name: "Shield of Blazing Light (Shield)",
                    src: f,
                    ele: Element::Pyro,
                    // щит урона не меняет
                    hp,
                    em_bonus: lit(0.0),
                    expires: f + 20 * 60,
                });
                let atk = total_atk(&sim.select_stat(c, true, &[st::BASE_ATK, st::ATKP, st::ATK]));
                st_of(sim, c).skill_buff = (atk * t::SKILL_BUFF_RATIO[lvl]).min(t::SKILL_BUFF_MAX[lvl]);
                for i in 0..sim.chars.len() {
                    let amount = stat_fn(c, |sim, &c| {
                        let mut m = zero_stats();
                        m[st::ATK] = sim.kit_state_ref::<State>(c).skill_buff;
                        Some(m)
                    });
                    sim.add_mod(i, Mod::new(SKILL_BUFF_KEY, SKILL_DUR, Kind::Stat { stat: Some(st::ATK), extra: true, amount }));
                    if sim.chars[c].cons >= 2 {
                        sim.add_mod(i, Mod::stat_const(C2_KEY, SKILL_DUR, Some(st::ATK), one_stat(st::ATK, 300.0)));
                    }
                }
            },
            SKILL_HITMARK - 1,
        );
        sim.set_cd(c, Action::Skill, 16 * 60);
        use Action::*;
        let f = table(42, &[(Attack, 40), (Charge, 40), (Skill, 33), (Burst, 32), (Dash, 34), (Jump, 32), (Swap, 31)]);
        Ok(abil_info(f, 31, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.delete_mod(c, BURST_KEY);
        let ai = info(c, "Revelation: Ladder of Divine Ascent", tag::ELEMENTAL_BURST, Element::Pyro, t::BURST_INITIAL[sim.chars[c].talent_burst() as usize]);
        sim.consume_energy(c, 12);
        sim.set_cd(c, Action::Burst, 15 * 60);
        let ap = sim.combat.circle_on_target(sim.primary(), None, 6.5);
        sim.queue_attack(ai, ap, BURST_HITMARK, BURST_HITMARK, vec![]);
        sim.queue_char_task(
            c,
            c,
            |sim, &c| {
                st_of(sim, c).projections = 0;
                sim.add_status(c, BURST_KEY, 20 * 60, true);
            },
            BURST_HITMARK + 1,
        );
        use Action::*;
        let f = table(128, &[(Attack, 117), (Charge, 120), (Skill, 116), (Dash, 118), (Jump, 117), (Swap, 113)]);
        Ok(abil_info(f, 113, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" => 8,
            "yelan-n0" => 5,
            _ => 0,
        }
    }
}
