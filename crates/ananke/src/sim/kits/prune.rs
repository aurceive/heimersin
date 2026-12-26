//! Прюн (анемо, катализатор): навык с повтором рассеянной стихией, колокол взрыва с ударами молота,
//! баффы отряду. Созвездия — все шесть.

use crate::num::{Num, num};
use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, normal_cancel, pt, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackInfo, CbFn, Pos, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev, REACTION_EVENTS};
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, prune as t};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, StrikeType, TargetKind, TargetRef, st, tag, total_atk, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Prune;

#[derive(Clone, Default)]
struct State {
    skill_ele: Element,
    burst_src: i32,
    a4_buff: Num,
    c2_buff: f64,
    c6_src: i64,
}

crate::canon_struct!(State { skill_ele, a4_buff, c2_buff, c6_src } time { burst_src });

const PARTICLE_ICD_KEY: &str = "prune-particle-icd";
const RECAST_KEY: &str = "prune-skill-recast-window";
const SKILL_SWIRL_ICD_KEY: &str = "prune-skill-swirl-check-icd";
const SKILL_ABIL: &str = "Ring-A-Ding-Ding! Hexhunter Chime DMG";
const BELL_ABIL: &str = "Witchlure Bell";
const BURST_KEY: &str = "prune-burst";
const A1_ICD_KEY: &str = "prune-a1-swirl-check-icd";
const A4_KEY: &str = "prune-tolling-rally";
const C1_ICD_KEY: &str = "prune-c1-icd";
const C4_ICD_KEY: &str = "prune-c4-icd";
const C6_WINDOW_KEY: &str = "prune-c6-window";
const C6_BUFF_KEY: &str = "prune-c6-active-buff";
const ATTACK_HITMARKS: [i32; 3] = [19, 24, 42];
const CHARGE_HITMARK: i32 = 46;
const SWIRLS: [(Ev, Element, &str); 5] = [
    (Ev::SwirlCryo, Element::Cryo, "cryo"),
    (Ev::SwirlElectro, Element::Electro, "electro"),
    (Ev::SwirlHydro, Element::Hydro, "hydro"),
    (Ev::SwirlPyro, Element::Pyro, "pyro"),
    (Ev::StellarSwirl, Element::Cryo, "stellar-swirl"),
];

fn attack_frames() -> [Frames; 3] {
    [
        set(set(normal_cancel(19, 47), Action::Attack, 23), Action::Walk, 43),
        set(set(normal_cancel(24, 54), Action::Attack, 49), Action::Charge, 50),
        set(normal_cancel(42, 84), Action::Attack, 63),
    ]
}

pub fn new(sim: &mut Sim, c: usize, p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 70.0;
    ch.normal_hit_num = 3;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("prune");
    ch.is_hexerei = super::hexerei(p);
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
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

fn enemy(a: &AttackCb<'_>) -> bool {
    a.target.kind() == TargetKind::Enemy
}

fn particle_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if !enemy(a) || sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 18, false);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("prune", 5.0, Element::Anemo, d);
    })
}

/// a4: урон остальным — от атаки Прюн сверх 2000.
fn a4_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if sim.chars[c].ascension < 4 || !enemy(a) {
            return;
        }
        let atk = total_atk(&sim.select_stat(c, true, &[st::BASE_ATK, st::ATKP, st::ATK]));
        st_of(sim, c).a4_buff = ((atk - 2000.0).max(0.0) * 0.00025).min(0.5);
        for i in (0..sim.chars.len()).filter(|&i| i != c) {
            let m = Mod::attack(A4_KEY, 5 * 60, c, |sim, atk, _, &c| {
                use tag::*;
                if !matches!(atk.info.attack_tag, ELEMENTAL_BURST | ELEMENTAL_ART | ELEMENTAL_ART_HOLD | NORMAL | EXTRA | PLUNGE) {
                    return None;
                }
                let mut m = zero_stats();
                m[st::DMGP] = state(sim, c).a4_buff;
                Some(m)
            });
            sim.add_mod(i, m.hitlag());
        }
    })
}

fn c1_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if sim.chars[c].cons < 1 || !enemy(a) || sim.status_active(c, C1_ICD_KEY) {
            return;
        }
        sim.add_status(c, C1_ICD_KEY, 108, false);
        sim.add_energy(c, "prune-c1", 2.0);
    })
}

fn c2_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if sim.chars[c].cons < 2 || !enemy(a) || !sim.status_active(c, BURST_KEY) {
            return;
        }
        let s = st_of(sim, c);
        s.c2_buff = (s.c2_buff + 0.05).min(0.40);
    })
}

/// c4: рикошет молота с тем же снимком статов — по другому врагу рядом, а если его нет, по тому же.
fn c4_cb(c: usize, ele: Element, attack_tag: u8) -> Option<CbFn> {
    cb((c, ele, attack_tag), |sim, a, &(c, ele, attack_tag)| {
        if sim.chars[c].cons < 4 || !enemy(a) || sim.status_active(c, C4_ICD_KEY) {
            return;
        }
        sim.add_status(c, C4_ICD_KEY, 6, false);
        if sim.combat.enemies.len() > 1 {
            unimplemented!("prune c4 with several enemies: a random one");
        }
        let mut ai = info(c, "Banehunter Oathhammer Ricochet (C4)", attack_tag, ele, 0.8);
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 15.0;
        ai.durability = 0.0;
        let ap = sim.combat.circle_on_target(Pos::Target(a.target), None, 1.5);
        sim.queue_attack_with_snap(ai, a.atk.snapshot.clone(), ap, 63, vec![a4_cb(c), c1_cb(c), c2_cb(c)]);
    })
}

fn bell_tick(sim: &mut Sim, c: usize, src: i32) {
    if state(sim, c).burst_src != src || !sim.status_active(c, BURST_KEY) {
        return;
    }
    let area = sim.combat.circle_on_target(PLAYER, None, 10.0);
    let Some(e) = sim.combat.closest_enemy_within(&area) else { return };
    let ai = info(c, BELL_ABIL, tag::ELEMENTAL_BURST, Element::Anemo, t::BURST_DOT[sim.chars[c].talent_burst() as usize]);
    let ap = sim.combat.circle_on_target(Pos::Target(TargetRef::Enemy(e)), None, 1.6);
    sim.queue_attack(ai, ap, 0, 0, vec![c2_cb(c)]);
    sim.add_task((c, At(src)), |sim, &(c, At(src))| bell_tick(sim, c, src), 117);
}

fn c6_tick(sim: &mut Sim, c: usize, src: i64) {
    if state(sim, c).c6_src != src {
        return;
    }
    let active = sim.player.active;
    for i in 0..sim.chars.len() {
        if i != c && i == active && sim.status_active(c, C6_WINDOW_KEY) && sim.status_active(i, A4_KEY) {
            sim.add_mod(i, Mod::stat_const(C6_BUFF_KEY, -1, Some(st::ATK), atk_flat()));
        } else {
            sim.delete_mod(i, C6_BUFF_KEY);
        }
    }
    if sim.status_active(c, C6_WINDOW_KEY) {
        sim.add_task((c, src), |sim, &(c, src)| c6_tick(sim, c, src), 30);
    }
}

fn atk_flat() -> crate::sim::types::Stats {
    let mut m = zero_stats();
    m[st::ATK] = num(350.0);
    m
}

fn recast(sim: &mut Sim, c: usize) -> KResult<ActionInfo> {
    let ele = state(sim, c).skill_ele;
    let mut ai = info(c, "Clang Clang! Witch-tribution Comes! DMG", tag::ELEMENTAL_ART, ele, t::SKILL_CONVERT[sim.chars[c].talent_skill() as usize]);
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = 75.0;
    ai.hitlag_factor = 0.01;
    ai.hitlag_halt_frames = 0.05 * 60.0;
    ai.can_be_defense_halted = true;
    let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 1.5)), 2.5);
    sim.queue_attack(ai, ap, 30, 30, vec![a4_cb(c), c1_cb(c), c2_cb(c), c4_cb(c, ele, tag::ELEMENTAL_ART)]);
    sim.delete_mod(c, RECAST_KEY);
    use Action::*;
    let f = table(82, &[(Attack, 65), (Charge, 76), (Skill, 69), (Burst, 67), (Dash, 67), (Jump, 66), (Swap, 65)]);
    Ok(abil_info(f, 65, AnimState::Skill))
}

impl Kit for Prune {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        // a1: колокол рассеял стихию — удар молота этой стихией
        if sim.chars[c].ascension >= 1 {
            for (ev, ele, key) in SWIRLS {
                sim.subscribe(ev, &format!("prune-a1-{key}"), (c, ele), |sim, a, &(c, ele)| {
                    let Args::Hit { target, atk } = a else { return };
                    if target.kind() != TargetKind::Enemy || atk.info.actor != c || atk.info.abil != BELL_ABIL {
                        return;
                    }
                    if sim.status_active(c, A1_ICD_KEY) {
                        return;
                    }
                    sim.add_status(c, A1_ICD_KEY, 72, false);
                    let mut ai = info(c, "Banehunter Oathhammer (A1)", tag::ELEMENTAL_BURST, ele, 1.5);
                    ai.strike_type = StrikeType::Blunt;
                    ai.poise_dmg = 20.0;
                    ai.durability = 0.0;
                    let ap = sim.combat.circle_on_target(Pos::Target(*target), None, 2.3);
                    sim.queue_attack(ai, ap, 45, 45, vec![a4_cb(c), c1_cb(c), c4_cb(c, ele, tag::ELEMENTAL_BURST), c2_cb(c)]);
                });
            }
        }
        // ведьмин круг: реакция героя круга с баффом a4 — атака Прюн, а рассеивание — и ему
        if sim.chars[c].is_hexerei && sim.hexerei_count() >= 2 {
            for (ev, _) in REACTION_EVENTS {
                let swirl = matches!(ev, Ev::SwirlCryo | Ev::SwirlElectro | Ev::SwirlHydro | Ev::SwirlPyro);
                sim.subscribe(ev, "prune-hex", (c, swirl), |sim, a, &(c, swirl)| {
                    let Args::Hit { target, atk } = a else { return };
                    let who = atk.info.actor;
                    if target.kind() != TargetKind::Enemy || !sim.chars[who].is_hexerei || !sim.status_active(who, A4_KEY) {
                        return;
                    }
                    let mut m = zero_stats();
                    m[st::ATKP] = num(0.60);
                    sim.add_mod(c, Mod::stat_const("prune-hex-self-buff", 300, Some(st::ATKP), m).hitlag());
                    if swirl {
                        m[st::ATKP] = num(0.30);
                        sim.add_mod(who, Mod::stat_const("prune-hex-team-buff", 300, Some(st::ATKP), m).hitlag());
                    }
                });
            }
        }
        if sim.chars[c].cons >= 6 {
            for (ev, _) in REACTION_EVENTS {
                sim.subscribe(ev, "prune-c6-buff", c, |sim, a, &c| {
                    let Args::Hit { target, atk } = a else { return };
                    if target.kind() != TargetKind::Enemy || !sim.status_active(atk.info.actor, A4_KEY) {
                        return;
                    }
                    sim.add_mod(c, Mod::stat_const("prune-c6-self-buff", 330, Some(st::ATK), atk_flat()).hitlag());
                    sim.add_status(c, C6_WINDOW_KEY, 330, true);
                    let s = st_of(sim, c);
                    s.c6_src += 1;
                    let src = s.c6_src;
                    c6_tick(sim, c, src);
                });
            }
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let mut ai = info(c, &format!("Normal {n}"), tag::NORMAL, Element::Anemo, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = [54.7, 54.3, 76.5][n];
        ai.hitlag_factor = 0.01;
        ai.hitlag_halt_frames = 0.03 * 60.0;
        ai.can_be_defense_halted = true;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), Some(pt(0.0, [0.5, 0.5, 0.85][n])), [1.6, 1.6, 2.3][n]);
        sim.queue_attack(ai, ap, ATTACK_HITMARKS[n], ATTACK_HITMARKS[n], vec![]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let windup = if matches!(sim.current_state(), AnimState::Idle | AnimState::Swap) { 0 } else { 10 };
        let mut ai = info(c, "Charge Attack", tag::EXTRA, Element::Anemo, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 120.0;
        ai.hitlag_factor = 0.01;
        ai.hitlag_halt_frames = 0.03 * 60.0;
        ai.can_be_defense_halted = true;
        let ap = sim.combat.box_on_target(PLAYER, None, 3.0, 3.5);
        sim.queue_attack(ai, ap, CHARGE_HITMARK - windup, CHARGE_HITMARK - windup, vec![]);
        use Action::*;
        let f = table(116, &[(Attack, 96), (Charge, 97), (Skill, 97), (Burst, 97), (Dash, 46), (Jump, 46), (Swap, 95)]);
        Ok(ActionInfo::new((f, windup), |_, a, (f, w)| f[a as usize] - w, 116, CHARGE_HITMARK - windup, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if sim.status_active(c, RECAST_KEY) {
            return recast(sim, c);
        }
        st_of(sim, c).skill_ele = Element::None;
        let mut ai = info(c, SKILL_ABIL, tag::ELEMENTAL_ART, Element::Anemo, t::SKILL[sim.chars[c].talent_skill() as usize]);
        ai.hitlag_factor = 0.05;
        ai.hitlag_halt_frames = 0.02 * 60.0;
        let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 1.4)), 2.5);
        sim.queue_attack(ai, ap, 26, 26, vec![particle_cb(c)]);
        // подписки — при первом навыке, как в gcsim: от этого зависит их порядок
        for (ev, ele, key) in SWIRLS {
            sim.subscribe(ev, &format!("prune-skill-{key}"), (c, ele), |sim, a, &(c, ele)| {
                let Args::Hit { target, atk } = a else { return };
                if target.kind() != TargetKind::Enemy || atk.info.actor != c || atk.info.abil != SKILL_ABIL {
                    return;
                }
                if sim.status_active(c, SKILL_SWIRL_ICD_KEY) {
                    return;
                }
                sim.add_status(c, SKILL_SWIRL_ICD_KEY, 12, false);
                st_of(sim, c).skill_ele = ele;
                sim.add_status(c, RECAST_KEY, 364, true);
            });
        }
        sim.set_cd_with_delay(c, Action::Skill, 15 * 60, 25);
        use Action::*;
        let f = table(59, &[(Attack, 56), (Skill, 41), (Burst, 28), (Dash, 28), (Jump, 29), (Walk, 44), (Swap, 27)]);
        Ok(ActionInfo::new(
            (c, f),
            |sim, a, (c, f)| if a == Skill && sim.status_active(*c, RECAST_KEY) { 28 } else { f[a as usize] },
            59,
            27,
            AnimState::Skill,
        ))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let dur = 813 + if sim.chars[c].cons >= 6 { 240 } else { 0 };
        let ai = info(c, "The Bell Tolls! The Hunt Is On!", tag::ELEMENTAL_BURST, Element::Anemo, t::BURST[sim.chars[c].talent_burst() as usize]);
        let ap = sim.combat.circle_on_target(PLAYER, None, 6.5);
        sim.queue_attack(ai, ap, 34, 34, vec![]);
        sim.queue_char_task(
            c,
            (c, dur - 57),
            |sim, &(c, dur)| {
                sim.add_status(c, BURST_KEY, dur, false);
                if sim.chars[c].cons >= 2 {
                    st_of(sim, c).c2_buff = 0.10;
                    let m = Mod::stat("prune-c2", dur, Some(st::ATKP), c, |sim, &c| {
                        let mut m = zero_stats();
                        m[st::ATKP] = num(state(sim, c).c2_buff);
                        Some(m)
                    });
                    sim.add_mod(c, m.hitlag());
                }
            },
            57,
        );
        let src = sim.f;
        st_of(sim, c).burst_src = src;
        sim.add_task((c, At(src)), |sim, &(c, At(src))| bell_tick(sim, c, src), 137);
        sim.set_cd(c, Action::Burst, 18 * 60);
        sim.consume_energy(c, 18);
        use Action::*;
        let f = table(82, &[(Attack, 73), (Skill, 72), (Dash, 74), (Jump, 73), (Walk, 73), (Swap, 71)]);
        Ok(abil_info(f, 71, AnimState::Burst))
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if a == Action::Skill && sim.status_active(c, RECAST_KEY) {
            return (true, Failure::None);
        }
        sim.default_action_ready(c, a, p)
    }

    fn next_queue_item_is_valid(&self, sim: &Sim, c: usize, _k: usize, a: Action, _p: &Params) -> KResult<()> {
        if a == Action::Charge && sim.chars[c].normal_counter == 0 {
            return Err("need to use attack right before charge".into());
        }
        sim.default_next_queue_item_is_valid(c, a)
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" => 23,
            "yelan-n0" => 9,
            _ => 0,
        }
    }
}
