//! Сахароза (анемо, катализатор): навык и взрыв с поглощением стихии, мастерство отряду. Созвездия —
//! все шесть.

use crate::num::{Num, num};
use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, normal_cancel, pt, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, AttackPattern, CbFn, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::mods::{Kind, Mod, stat_fn};
use crate::sim::tables::{icd, sucrose as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Sucrose;

#[derive(Clone, Default)]
struct State {
    absorb: Element,
    area: Option<AttackPattern>,
    a4_buff: Num,
    c4_count: i32,
    /// Кадр, до которого a1 этой стихии не обновляется.
    a1_icd: [i32; 5],
}

crate::canon_struct!(State { absorb, area, a4_buff, c4_count } time {} until { a1_icd });

const PARTICLE_ICD_KEY: &str = "sucrose-particle-icd";
const ATTACK_HITMARKS: [i32; 4] = [17, 18, 28, 28];
const CHARGE_HITMARK: i32 = 54;

fn attack_frames() -> [Frames; 4] {
    let f = |hit, all, attack, charge| set(set(normal_cancel(hit, all), Action::Attack, attack), Action::Charge, charge);
    [f(17, 28, 17, 20), f(18, 38, 26, 18), f(28, 46, 33, 28), f(28, 65, 51, 54)]
}

pub fn new(sim: &mut Sim, c: usize, p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 80.0;
    ch.normal_hit_num = 4;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("sucrose");
    ch.is_hexerei = super::hexerei(p);
    ch.state = Box::new(State::default());
    if ch.cons >= 1 {
        sim.set_num_charges(c, Action::Skill, 2);
    }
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

/// a4: остальным — пятая часть мастерства Сахарозы.
fn a4_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || sim.chars[c].ascension < 4 {
            return;
        }
        if sim.combat.enemies.len() > 1 {
            unimplemented!("sucrose a4 with several enemies: once per attack");
        }
        let v = sim.non_extra_stat(c, st::EM) * 0.20;
        st_of(sim, c).a4_buff = v;
        for i in (0..sim.chars.len()).filter(|&i| i != c) {
            let amount = stat_fn(c, |sim, &c| {
                let mut m = zero_stats();
                m[st::EM] = sim.kit_state_ref::<State>(c).a4_buff;
                Some(m)
            });
            sim.add_mod(i, Mod::new("sucrose-a4", 480, Kind::Stat { stat: Some(st::EM), extra: true, amount }).hitlag());
        }
    })
}

/// c4: каждая седьмая атака сокращает откат навыка на 1–6 с.
fn c4_cb(sim: &Sim, c: usize) -> Option<CbFn> {
    if sim.chars[c].cons < 4 {
        return None;
    }
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy {
            return;
        }
        let s = st_of(sim, c);
        s.c4_count += 1;
        if s.c4_count < 7 {
            return;
        }
        s.c4_count = 0;
        let v = (60.0 * (sim.roll_of(6) + 1.0)) as i32;
        sim.reduce_action_cooldown(c, Action::Skill, v);
    })
}

/// Урон ведьминого круга от навыка и взрыва.
fn hex_mod(key: &str, dur: i32, v: f64) -> Mod {
    Mod::attack(key, dur, v, |_, atk, _, &v| {
        use tag::*;
        if !matches!(atk.info.attack_tag, NORMAL | EXTRA | PLUNGE | ELEMENTAL_ART | ELEMENTAL_ART_HOLD | ELEMENTAL_BURST) {
            return None;
        }
        let mut m = zero_stats();
        m[st::DMGP] = num(v);
        Some(m)
    })
    .hitlag()
}

fn hexed(sim: &Sim, c: usize) -> bool {
    sim.chars[c].is_hexerei && sim.hexerei_count() >= 2
}

fn absorb_check(sim: &mut Sim, c: usize, count: i32, max: i32) {
    if count == max {
        return;
    }
    let area = sim.kit_state_ref::<State>(c).area.clone().expect("burst area");
    let found = [Element::Pyro, Element::Hydro, Element::Electro, Element::Cryo].into_iter().find(|&e| {
        (0..sim.combat.enemies.len()).any(|i| sim.combat.enemies[i].base.will_land(&area) && sim.aura_contains(TargetRef::Enemy(i), e))
    });
    let Some(e) = found else {
        sim.add_task((c, count + 1, max), |sim, &(c, count, max)| absorb_check(sim, c, count, max), 18);
        return;
    };
    st_of(sim, c).absorb = e;
    if sim.chars[c].cons >= 6 {
        let stat = e.dmg_stat().unwrap();
        for i in 0..sim.chars.len() {
            let mut m = zero_stats();
            m[stat] = num(0.20);
            if sim.chars[i].is_hexerei {
                m[stat] += 0.085714;
            }
            sim.add_mod(i, Mod::stat_const("sucrose-c6", 600, Some(stat), m).hitlag());
        }
    }
}

impl Kit for Sucrose {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension < 1 {
            return Ok(());
        }
        for (k, (ev, ele, key)) in [
            (Ev::SwirlCryo, Element::Cryo, "cryo"),
            (Ev::StellarSwirl, Element::Cryo, "cryo"),
            (Ev::SwirlElectro, Element::Electro, "electro"),
            (Ev::SwirlHydro, Element::Hydro, "hydro"),
            (Ev::SwirlPyro, Element::Pyro, "pyro"),
        ]
        .into_iter()
        .enumerate()
        {
            sim.subscribe(ev, &format!("sucrose-a1-{key}"), (c, ele, k), |sim, a, &(c, ele, k)| {
                let Args::Hit { target, atk } = a else { return };
                let f = sim.f;
                if target.kind() != TargetKind::Enemy || atk.info.actor != c || f < st_of(sim, c).a1_icd[k] {
                    return;
                }
                st_of(sim, c).a1_icd[k] = f + 1;
                let mut m = zero_stats();
                m[st::EM] = num(50.0);
                for i in 0..sim.chars.len() {
                    if sim.chars[i].element == ele {
                        sim.add_mod(i, Mod::stat_const("sucrose-a1", 480, Some(st::EM), m).hitlag());
                    }
                }
            });
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let mut ai = info(c, &format!("Normal {n}"), tag::NORMAL, Element::Anemo, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, [1.0, 1.0, 1.0, 2.0][n]);
        let cbs = vec![c4_cb(sim, c)];
        sim.queue_attack(ai, ap, ATTACK_HITMARKS[n], ATTACK_HITMARKS[n], cbs);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let windup = if matches!(sim.current_state(), AnimState::NormalAttack | AnimState::ChargeAttack) { 15 } else { 0 };
        let ai = info(c, "Charge Attack", tag::EXTRA, Element::Anemo, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        let ap = sim.combat.box_on_target(PLAYER, Some(pt(0.0, -0.2)), 3.2, 7.5);
        let h = CHARGE_HITMARK;
        let cbs = vec![c4_cb(sim, c)];
        sim.queue_attack(ai, ap, h - windup, h - windup, cbs);
        use Action::*;
        let f = table(71, &[(Attack, 69), (Charge, 66), (Skill, 60), (Burst, 61), (Dash, h), (Jump, h), (Swap, h)]);
        Ok(ActionInfo::new((f, windup), |_, a, (f, w)| f[a as usize] - w, 71 - windup, h - windup, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let ai = info(c, "Astable Anemohypostasis Creation-6308", tag::ELEMENTAL_ART, Element::Anemo, t::SKILL[sim.chars[c].talent_skill() as usize]);
        let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 5.0)), 6.0);
        let particles = cb(c, |sim, a, &c| {
            if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
                return;
            }
            sim.add_status(c, PARTICLE_ICD_KEY, 24, false);
            let d = sim.chars[c].particle_delay;
            sim.queue_particle("sucrose", 4.0, Element::Anemo, d);
        });
        sim.queue_attack(ai, ap, 0, 42, vec![a4_cb(c), particles]);
        sim.set_cd_with_delay(c, Action::Skill, 900, 9);
        if hexed(sim, c) {
            for i in 0..sim.chars.len() {
                sim.add_mod(i, hex_mod("sucrose-hexerei-skill", 15 * 60, 0.0571428));
            }
        }
        use Action::*;
        let f = table(68, &[(Attack, 57), (Charge, 56), (Skill, 56), (Burst, 57), (Dash, 11), (Jump, 11), (Swap, 56)]);
        Ok(abil_info(f, 11, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let dur = if sim.chars[c].cons >= 2 { 480 } else { 360 };
        let lvl = sim.chars[c].talent_burst() as usize;
        let area = sim.combat.box_on_target(PLAYER, Some(pt(0.0, 4.0)), 2.5, 2.5);
        let s = st_of(sim, c);
        s.absorb = Element::None;
        s.area = Some(area);
        sim.add_global_status("sucroseburst", dur);
        let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 5.0)), 8.0);
        let mut ai = info(c, "Forbidden Creation-Isomer 75/Type II", tag::ELEMENTAL_BURST, Element::Anemo, t::BURST_DOT[lvl]);
        let snap = sim.snapshot(c, &mut ai);
        let mut abs = info(c, "Forbidden Creation-Isomer 75/Type II (Absorb)", tag::ELEMENTAL_BURST, Element::None, t::BURST_ABSORB[lvl]);
        let snap_abs = sim.snapshot(c, &mut abs);
        for i in (137..=dur + 5).step_by(113) {
            sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap.clone(), i, vec![a4_cb(c)]);
            sim.add_task(
                (c, abs.clone(), snap_abs.clone(), ap.clone()),
                |sim, (c, ai, snap, ap)| {
                    let e = st_of(sim, *c).absorb;
                    if e != Element::None {
                        let ai = AttackInfo { element: e, ..ai.clone() };
                        sim.queue_attack_with_snap(ai, snap.clone(), ap.clone(), 0, vec![]);
                    }
                },
                i,
            );
        }
        sim.add_task((c, dur / 18), |sim, &(c, max)| absorb_check(sim, c, 0, max), 136);
        sim.set_cd_with_delay(c, Action::Burst, 1200, 18);
        sim.consume_energy(c, 21);
        if hexed(sim, c) {
            for i in 0..sim.chars.len() {
                if sim.chars[i].is_hexerei {
                    sim.add_mod(i, hex_mod("sucrose-hexerei-burst", 20 * 60, 0.0714285));
                }
            }
        }
        use Action::*;
        let f = table(65, &[(Attack, 49), (Charge, 48), (Skill, 48), (Dash, 47), (Jump, 47), (Swap, 47)]);
        Ok(abil_info(f, 47, AnimState::Burst))
    }

    fn dash(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        // рывок отменяется навыком и взрывом сразу
        sim.default_dash(c, p);
        Ok(abil_info(table(24, &[(Action::Skill, 1), (Action::Burst, 1)]), 1, AnimState::Dash))
    }
}
