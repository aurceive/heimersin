//! Xiangling (pyro, polearm): Guoba breathes fire four times, the pyronado circles the active character.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, queue_own_hit, set, table};
use crate::num::num;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, CbFn, Gadget, GadgetTyp, Pos, Snapshot, cb, gadget_fn, gadget_hit_fn};
use crate::sim::geom;
use crate::sim::mods::Mod;
use crate::sim::react::Reactable;
use crate::sim::tables::{icd, xiangling as t};
use crate::sim::types::{Action, AnimState, AuraMod, Element, Params, StrikeType, TargetKind, TargetRef, ZERO_DUR, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Xiangling;

#[derive(Clone, Default)]
struct State {
    /// Frames Guoba has lived.
    guoba_age: i32,
    /// Normal attack whose C2 has already been put on an enemy.
    c2_src: i32,
}

crate::canon_struct!(State { guoba_age } time { c2_src });

const PARTICLE_ICD_KEY: &str = "xiangling-particle-icd";
const C2_KEY: &str = "xiangling-c2";
const GUOBA_AURA: f64 = 20.0;
const ATTACK_HITMARKS: [&[i32]; 5] = [&[12], &[8], &[11, 18], &[5, 15, 24, 29], &[21]];
const ATTACK_HALT: [&[f64]; 5] = [&[0.03], &[0.03], &[0.03, 0.0], &[0.0, 0.0, 0.0, 0.03], &[0.09]];
const ATTACK_BOX: [&[(f64, f64)]; 5] =
    [&[(1.2, 3.0)], &[(1.6, 3.3)], &[(1.6, 3.3), (1.2, 3.3)], &[(1.2, 3.3), (1.2, 3.3), (1.2, 3.3), (1.2, 3.3)], &[(1.6, 3.3)]];

fn attack_frames() -> [Frames; 5] {
    let f = |hit, all, charge| set(normal_cancel(hit, all), Action::Charge, charge);
    [normal_cancel(12, 20), normal_cancel(8, 17), f(18, 28, 24), f(29, 37, 34), normal_cancel(21, 70)]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 80.0;
    ch.normal_hit_num = 5;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("xiangling");
    ch.state = Box::new(State { c2_src: -1, ..Default::default() });
    Ok(())
}

fn guoba_cb(c: usize) -> Vec<Option<CbFn>> {
    vec![
        cb(c, |sim, a, &c| {
            if let (TargetRef::Enemy(e), true) = (a.target, sim.chars[c].cons >= 1) {
                sim.enemy_add_resist_mod(e, "xiangling-c1", 360, true, Element::Pyro, -0.15);
            }
        }),
        cb(c, |sim, a, &c| {
            if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
                return;
            }
            sim.add_status(c, PARTICLE_ICD_KEY, 60, false);
            let d = sim.chars[c].particle_delay;
            sim.queue_particle("xiangling", 1.0, Element::Pyro, d);
        }),
    ]
}

fn spawn_guoba(sim: &mut Sim, c: usize, ai: &AttackInfo, a4_delay: i64) {
    let mut ai = ai.clone();
    let snap = sim.snapshot(c, &mut ai);
    let p = &sim.combat.player;
    let mut g = Gadget::new(sim, geom::offset_point(p.pos(), pt(0.0, 1.3), p.direction), 0.2, GadgetTyp::Guoba);
    g.duration = 438;
    g.think_interval = 1;
    g.aura = Some(Box::new(Reactable::new()));
    g.on_think = Some(gadget_fn((c, ai, snap), |sim, key, (c, ai, snap)| guoba_tick(sim, key, *c, ai, snap)));
    g.on_hit = Some(gadget_hit_fn((), |sim, key, atk, _| guoba_hit(sim, key, atk)));
    sim.kit_state::<State>(c).guoba_age = 0;
    sim.add_status(c, "xianglingguoba", 438, false);
    sim.add_gadget(g);
    if a4_delay >= 0 && sim.chars[c].ascension >= 4 {
        // whoever is active picks the chili pepper up
        let pick = |sim: &mut Sim, _: &()| {
            let a = sim.player.active;
            sim.add_stat_mod(a, Mod::stat_const("xiangling-a4", 600, Some(st::ATKP), one_stat(st::ATKP, 0.10)).hitlag());
        };
        sim.add_task((), pick, 438 + a4_delay.min(600) as i32);
    }
}

fn guoba_tick(sim: &mut Sim, key: i32, c: usize, ai: &AttackInfo, snap: &Snapshot) {
    let s = sim.kit_state::<State>(c);
    s.guoba_age += 1;
    if !matches!(s.guoba_age, 103 | 203 | 303 | 403) {
        return;
    }
    // for half a second Guoba itself is on fire and can be swirled or absorbed
    let me = TargetRef::Gadget(key);
    sim.set_aura_durability(me, AuraMod::Pyro, GUOBA_AURA, 0);
    sim.add_task(
        me,
        |sim, &me| {
            if sim.combat.base(me).is_some() {
                sim.set_aura_durability(me, AuraMod::Pyro, 0.0, 0);
            }
        },
        31,
    );
    let pos = sim.combat.pos_of(Pos::Target(me));
    let dir = match sim.combat.closest_enemy(pos) {
        None => geom::DEFAULT_DIR,
        Some(i) => geom::calc_direction(pos, sim.combat.enemies[i].base.pos()),
    };
    sim.combat.base_mut(me).expect("guoba").direction = dir;
    let range = if sim.chars[c].ascension >= 1 { 5.0 * 1.2 } else { 5.0 };
    let ap = sim.combat.circle_on_target_fan(Pos::Target(me), None, range, 60.0);
    sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap, 10, guoba_cb(c));
}

/// Only the skills of Sucrose and Faruzan are known to swirl Guoba.
fn guoba_hit(sim: &mut Sim, key: i32, atk: &mut crate::sim::combat::AttackEvent) {
    let me = TargetRef::Gadget(key);
    let have = sim.aura_dur(me, AuraMod::Pyro);
    if atk.info.attack_tag != tag::ELEMENTAL_ART || have <= ZERO_DUR {
        return;
    }
    match sim.chars[atk.info.actor].key.as_str() {
        "sucrose" => {}
        "faruzan" if atk.info.abil == super::faruzan::VORTEX_ABIL => {}
        _ => return,
    }
    atk.info.durability = 50.0;
    sim.set_aura_durability(me, AuraMod::Pyro, GUOBA_AURA, 0);
    sim.react(me, atk);
    // the hit does not put the fire out
    sim.set_aura_durability(me, AuraMod::Pyro, have, 0);
}

fn c2_cb(sim: &Sim, c: usize, n: usize) -> Option<CbFn> {
    if sim.chars[c].cons < 2 || n != 4 {
        return None;
    }
    cb((c, crate::sim::data::At(sim.f)), |sim, a, &(c, src)| {
        let TargetRef::Enemy(e) = a.target else { return };
        if sim.kit_state_ref::<State>(c).c2_src == src.0 {
            return;
        }
        sim.kit_state::<State>(c).c2_src = src.0;
        if sim.combat.enemies[e].status_active(C2_KEY, sim.f) {
            return;
        }
        let boom = crate::sim::task::task((c, e), |sim, &(c, e)| {
            let ai = hit(c, "Oil Meets Fire (C2)", tag::NONE, Element::Pyro, 0.75);
            let ap = sim.combat.circle_on_target(Pos::Target(TargetRef::Enemy(e)), None, 2.0);
            sim.queue_attack(ai, ap, 0, 0, vec![]);
        });
        sim.queue_enemy_task(e, boom, 120);
        sim.enemy_add_status(e, C2_KEY, 120, true);
    })
}

impl Kit for Xiangling {
    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let lvl = sim.chars[c].talent_attack() as usize;
        for (i, &hit) in ATTACK_HITMARKS[n].iter().enumerate() {
            let ai = melee_hit(c, n, StrikeType::Spear, t::ATTACK[n][i][lvl], ATTACK_HALT[n][i]);
            let (w, h) = ATTACK_BOX[n][i];
            let ap = sim.combat.box_on_target(PLAYER, None, w, h);
            let cbs = vec![c2_cb(sim, c, n)];
            queue_own_hit(sim, c, ai, ap, hit, cbs);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], *ATTACK_HITMARKS[n].last().unwrap());
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Charge", tag::EXTRA, Element::Physical, t::NC[sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_EXTRA_ATTACK;
        ai.icd_group = icd::GROUP_POLE_EXTRA_ATTACK;
        ai.strike_type = StrikeType::Spear;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        ai.is_deployable = true;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.8);
        sim.queue_attack(ai, ap, 24, 24, vec![]);
        use Action::*;
        Ok(abil_info(table(69, &[(Attack, 67), (Burst, 67), (Dash, 24), (Jump, 24), (Swap, 66)]), 24, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let ai = hit(c, "Guoba", tag::ELEMENTAL_ART, Element::Pyro, t::GUOBA_TICK[sim.chars[c].talent_skill() as usize]);
        let a4 = p.get("a4_delay").copied().unwrap_or(-1);
        sim.add_task((c, ai, a4), |sim, (c, ai, a4)| spawn_guoba(sim, *c, ai, *a4), 13);
        sim.set_cd_with_delay(c, Action::Skill, 720, 13);
        use Action::*;
        Ok(abil_info(table(39, &[(Dash, 14), (Jump, 14), (Swap, 38)]), 14, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_burst() as usize;
        for (i, (hitmark, r)) in [(18, 2.5), (33, 2.5), (57, 3.0)].into_iter().enumerate() {
            let mut ai = hit(c, format!("Pyronado Hit {}", i + 1), tag::ELEMENTAL_BURST, Element::Pyro, t::PYRONADO_INITIAL[i][lvl]);
            ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
            ai.hitlag_halt_frames = 1.8;
            ai.hitlag_factor = 0.01;
            ai.can_be_defense_halted = true;
            let ap = sim.combat.circle_on_target(PLAYER, None, r);
            queue_own_hit(sim, c, ai, ap, hitmark, vec![]);
        }
        sim.queue_char_task(
            c,
            (c, lvl),
            |sim, &(c, lvl)| {
                let dur = if sim.chars[c].cons >= 4 { 840 } else { 600 };
                sim.add_global_status("xianglingburst", dur);
                let mut ai = hit(c, "Pyronado", tag::ELEMENTAL_BURST, Element::Pyro, t::PYRONADO_SPIN[lvl]);
                let snap = sim.snapshot(c, &mut ai);
                for delay in (0..=dur).step_by(73) {
                    sim.add_task(
                        (ai.clone(), snap.clone()),
                        |sim, (ai, snap)| {
                            let ap = sim.combat.circle_on_target(PLAYER, None, 2.5);
                            sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap, 0, vec![]);
                        },
                        delay,
                    );
                }
                if sim.chars[c].cons >= 6 {
                    let m = one_stat(st::PYROP, num(0.15));
                    for i in 0..sim.chars.len() {
                        sim.add_stat_mod(i, Mod::stat_const("xiangling-c6", dur, Some(st::PYROP), m).hitlag());
                    }
                }
            },
            56,
        );
        sim.set_cd_with_delay(c, Action::Burst, 1200, 18);
        sim.consume_energy(c, 24);
        Ok(abil_info(table(80, &[(Action::Swap, 79)]), 79, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 7 } else { 0 }
    }
}
