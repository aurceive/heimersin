//! Nahida (dendro, catalyst): her skill marks the enemies, and every reaction on a marked one is answered by
//! Tri-Karma; her burst strengthens it by the elements of the party and shares mastery with the active character.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, abil_info_offset, attack_info, hit, normal_cancel, one_stat, pt, set, table};
use crate::num::{Num, lit, num};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackPattern, CbFn, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev, REACTION_EVENTS};
use crate::sim::mods::{Kind, Mod, stat_fn};
use crate::sim::tables::{icd, nahida as t};
use crate::sim::types::{Action, AnimState, Element, Params, TargetKind, TargetRef, st, tag, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Nahida;

#[derive(Clone)]
struct State {
    /// Frames between two Tri-Karmas.
    interval: i32,
    burst_src: i32,
    /// Characters of pyro, electro and hydro, two at most.
    pyro: usize,
    electro: usize,
    hydro: usize,
    /// Mastery that A1 gives the active character.
    a1: Num,
    /// Damage bonus and crit rate of Tri-Karma from A4.
    a4: (Num, Num),
    marked: i32,
    c6_count: i32,
}

crate::canon_struct!(State { interval, pyro, electro, hydro, a1, a4, marked, c6_count } time { burst_src });

const MARK_KEY: &str = "nahida-e";
const ICD_KEY: &str = "nahida-e-icd";
const PARTICLE_ICD_KEY: &str = "nahida-e-particle-icd";
const WITHIN_KEY: &str = "nahida-q-within";
const BURST_KEY: &str = "nahida-q";
const C6_KEY: &str = "nahida-c6";
const C6_ICD_KEY: &str = "nahida-c6-icd";
const TRI_KARMA: &str = "Tri-Karma Purification";
const ATTACK_HITMARKS: [i32; 4] = [23, 15, 26, 40];
/// Offset back, width and length of the attacks.
const ATTACK_BOX: [(f64, f64, f64); 4] = [(0.0, 2.0, 8.0), (0.0, 2.5, 8.0), (0.0, 2.5, 8.0), (-1.5, 3.0, 10.0)];

fn attack_frames() -> [Frames; 4] {
    use Action::*;
    let f = |hit, all, v: &[(Action, i32)]| v.iter().fold(normal_cancel(hit, all), |t, &(a, n)| set(t, a, n));
    [
        f(23, 35, &[(Attack, 30), (Charge, 26), (Skill, 21), (Burst, 21), (Dash, 21), (Jump, 23), (Swap, 21)]),
        f(15, 31, &[(Attack, 22), (Charge, 23), (Skill, 13), (Burst, 13), (Dash, 13), (Jump, 13), (Swap, 13)]),
        f(26, 45, &[(Attack, 38), (Charge, 37), (Skill, 24), (Burst, 24), (Dash, 26), (Jump, 25), (Swap, 24)]),
        f(40, 71, &[(Attack, 71), (Charge, 69), (Skill, 40), (Burst, 40), (Dash, 39), (Jump, 39), (Walk, 68), (Swap, 39)]),
    ]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 50.0;
    ch.normal_hit_num = 4;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("nahida");
    ch.state = Box::new(State {
        interval: 150,
        burst_src: -1,
        pyro: 0,
        electro: 0,
        hydro: 0,
        a1: lit(0.0),
        a4: (lit(0.0), lit(0.0)),
        marked: 0,
        c6_count: 0,
    });
    Ok(())
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn is_marked(sim: &Sim, t: TargetRef) -> bool {
    matches!(t, TargetRef::Enemy(i) if sim.combat.enemies[i].status_active(MARK_KEY, sim.f))
}

fn marked_enemies(sim: &Sim) -> Vec<usize> {
    (0..sim.combat.enemies.len()).filter(|&i| is_marked(sim, TargetRef::Enemy(i))).collect()
}

/// Marks an enemy hit by the skill, eight a cast.
fn mark_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        let TargetRef::Enemy(i) = a.target else { return };
        let s = sim.kit_state::<State>(c);
        if s.marked < 8 {
            s.marked += 1;
            sim.enemy_add_status(i, MARK_KEY, 1500, true);
        }
    })
}

/// Electro characters shorten the interval while Nahida is in her shrine; she notices it once a second.
fn update_interval(sim: &mut Sim, c: usize) {
    let lvl = sim.chars[c].talent_burst() as usize;
    let electro = state(sim, c).electro;
    let cut = if electro > 0 && sim.status_active(c, WITHIN_KEY) { (t::BURST_TRI_KARMA_C_D_REDUCTION[electro - 1][lvl] * 60.0) as i32 } else { 0 };
    sim.kit_state::<State>(c).interval = 150 - cut;
    sim.queue_char_task(c, c, |sim, &c| update_interval(sim, c), 60);
}

fn tri_karma(sim: &mut Sim, c: usize, on: TargetRef) {
    if sim.status_active(c, ICD_KEY) || !is_marked(sim, on) {
        return;
    }
    let interval = state(sim, c).interval;
    sim.add_status(c, ICD_KEY, interval, true);
    let lvl = sim.chars[c].talent_skill() as usize;
    for (n, i) in marked_enemies(sim).into_iter().enumerate() {
        let mut ai = hit(c, TRI_KARMA, tag::ELEMENTAL_ART, Element::Dendro, t::TRI_KARMA_ATK[lvl]);
        ai.icd_tag = icd::TAG_NAHIDA_SKILL;
        ai.icd_group = icd::GROUP_NAHIDA_SKILL;
        let snap = sim.snapshot(c, &mut ai);
        ai.flat_dmg = snap.stats[st::EM] * t::TRI_KARMA_E_M[lvl];
        let particle = cb(c, |sim, a, &c| {
            if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
                return;
            }
            sim.add_status(c, PARTICLE_ICD_KEY, 7 * 60, true);
            let d = sim.chars[c].particle_delay;
            sim.queue_particle("nahida", 3.0, Element::Dendro, d);
        });
        let ap = sim.combat.single_target(sim.combat.enemies[i].base.key);
        sim.queue_attack_with_snap(ai, snap, ap, 3, vec![particle.filter(|_| n == 0)]);
    }
}

fn a4(sim: &mut Sim, c: usize) {
    let over = (sim.char_stat(c, st::EM) - 200.0).max(0.0);
    sim.kit_state::<State>(c).a4 = ((over * 0.001).min(0.8), (over * 0.0003).min(0.24));
    sim.add_task(c, |sim, &c| a4(sim, c), 30);
}

/// Twice a second under the shrine: everything it gives lasts a second more.
fn shrine(sim: &mut Sim, c: usize, src: i32, area: &AttackPattern) {
    if state(sim, c).burst_src != src || !sim.combat.player.within(area) {
        return;
    }
    sim.add_status(c, WITHIN_KEY, 60, true);
    let pyro = state(sim, c).pyro;
    if pyro > 0 {
        let bonus = t::BURST_TRI_KARMA_DMG_BONUS[pyro - 1][sim.chars[c].talent_burst() as usize];
        let m = Mod::attack(BURST_KEY, 60, bonus, |_, atk, _, &bonus| (atk.info.abil == TRI_KARMA).then(|| one_stat(st::DMGP, bonus)));
        sim.add_mod(c, m.hitlag());
    }
    if sim.chars[c].ascension >= 1 {
        for i in 0..sim.chars.len() {
            let amount = stat_fn((c, i), |sim, &(c, i)| (sim.player.active == i).then(|| one_stat(st::EM, state(sim, c).a1)));
            sim.add_mod(i, Mod::new("nahida-a1", 60, Kind::Stat { stat: Some(st::EM), extra: true, amount }));
        }
    }
}

/// C2: reactions of dendro crit on the marked, Lunar-Bloom crits harder, and quicken lowers their defense.
fn c2(sim: &mut Sim, c: usize) {
    sim.subscribe(Ev::EnemyHit, "nahida-c2-reaction-dmg-buff", (), |sim, a, _| {
        let Args::Hit { target, atk } = a else { return };
        if is_marked(sim, *target) && matches!(atk.info.attack_tag, tag::BURNING | tag::BLOOM | tag::HYPERBLOOM | tag::BURGEON | tag::BOUNTIFUL_CORE) {
            atk.snapshot.stats[st::CR] += 0.2;
            atk.snapshot.stats[st::CD] = num(1.0);
        }
    });
    for i in 0..sim.chars.len() {
        let m = Mod::attack("nahida-c2-lunarbloom", -1, (), |sim, atk, t, _| {
            (atk.info.attack_tag == tag::DIRECT_LUNAR_BLOOM && is_marked(sim, t)).then(|| {
                let mut m = zero_stats();
                (m[st::CR], m[st::CD]) = (num(0.1), num(0.2));
                m
            })
        });
        sim.add_mod(i, m);
    }
    for ev in [Ev::Quicken, Ev::Aggravate, Ev::Spread] {
        sim.subscribe(ev, "nahida-c2-def-shred", c, |sim, a, _| {
            let Args::Hit { target, .. } = a else { return };
            if let (TargetRef::Enemy(i), true) = (*target, is_marked(sim, *target)) {
                sim.enemy_add_def_mod(i, "nahida-c2", 480, true, -0.3);
            }
        });
    }
}

/// C6: under the burst her attacks on the marked call up to six more Tri-Karmas.
fn c6_cb(sim: &Sim, c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if !is_marked(sim, a.target) || state(sim, c).c6_count >= 6 || !sim.status_active(c, C6_KEY) || sim.status_active(c, C6_ICD_KEY) {
            return;
        }
        sim.add_status(c, C6_ICD_KEY, 12, true);
        let mut ai = hit(c, "Tri-Karma Purification: Karmic Oblivion", tag::ELEMENTAL_ART, Element::Dendro, 2.0);
        ai.icd_tag = icd::TAG_NAHIDA_C6;
        let snap = sim.snapshot(c, &mut ai);
        ai.flat_dmg = snap.stats[st::EM] * 4.0;
        for i in marked_enemies(sim) {
            let ap = sim.combat.single_target(sim.combat.enemies[i].base.key);
            sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap, 1, vec![]);
        }
        sim.kit_state::<State>(c).c6_count += 1;
    })
    .filter(|_| sim.chars[c].cons >= 6)
}

impl Kit for Nahida {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::EnemyDamage, "nahida-tri-karma", c, |sim, a, &c| {
            let Args::Damage { target, atk, .. } = a else { return };
            if matches!(atk.info.attack_tag, tag::BLOOM | tag::HYPERBLOOM | tag::BURGEON) {
                tri_karma(sim, c, *target);
            }
        });
        for (ev, _) in REACTION_EVENTS {
            sim.subscribe(ev, "nahida-tri-karma", c, |sim, a, &c| {
                let Args::Hit { target, .. } = a else { return };
                tri_karma(sim, c, *target);
            });
        }
        update_interval(sim, c);
        let cons = sim.chars[c].cons;
        let count = |e| (sim.chars.iter().filter(|x| x.element == e).count() + (cons >= 1) as usize).min(2);
        let (pyro, electro, hydro) = (count(Element::Pyro), count(Element::Electro), count(Element::Hydro));
        let s = sim.kit_state::<State>(c);
        (s.pyro, s.electro, s.hydro) = (pyro, electro, hydro);
        if sim.chars[c].ascension >= 4 {
            sim.add_mod(
                c,
                Mod::attack("nahida-a4", -1, c, |sim, atk, _, &c| {
                    (atk.info.attack_tag == tag::ELEMENTAL_ART && atk.info.abil.starts_with("Tri-Karma")).then(|| {
                        let mut m = zero_stats();
                        (m[st::DMGP], m[st::CR]) = state(sim, c).a4;
                        m
                    })
                }),
            );
            a4(sim, c);
        }
        if cons >= 4 {
            sim.add_mod(
                c,
                Mod::stat("nahida-c4", -1, Some(st::EM), (), |sim, _| {
                    let near = sim.combat.circle_on_target(PLAYER, None, 30.0);
                    let n = sim.combat.enemies_within(&near).into_iter().filter(|&i| is_marked(sim, TargetRef::Enemy(i))).count();
                    (n > 0).then(|| one_stat(st::EM, 80.0 + 20.0 * n.min(4) as f64))
                }),
            );
        }
        if cons >= 2 {
            c2(sim, c);
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Dendro, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        let (y, w, h) = ATTACK_BOX[n];
        let ap = sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, y)), w, h);
        let cbs = vec![c6_cb(sim, c)];
        sim.queue_attack(ai, ap, ATTACK_HITMARKS[n], ATTACK_HITMARKS[n], cbs);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], f[n][Action::Swap as usize]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let ai = hit(c, "Charge Attack", tag::EXTRA, Element::Dendro, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        // the start is shorter right after a normal attack
        let windup = if sim.current_state() == AnimState::NormalAttack { 10 } else { 0 };
        let ap = sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -3.0)), 6.0, 6.0);
        let cbs = vec![c6_cb(sim, c)];
        sim.queue_attack(ai, ap, 65 - windup, 65 - windup, cbs);
        use Action::*;
        let f = table(69, &[(Attack, 65), (Charge, 65), (Skill, 65), (Burst, 64), (Dash, 21), (Jump, 21), (Swap, 21)]);
        Ok(abil_info_offset(f, 21, -windup, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        sim.kit_state::<State>(c).marked = 0;
        let lvl = sim.chars[c].talent_skill() as usize;
        use Action::*;
        let hold = p.get("hold").copied().unwrap_or(0);
        if hold == 0 {
            let ai = hit(c, "All Schemes to Know (Press)", tag::ELEMENTAL_ART, Element::Dendro, t::SKILL_PRESS[lvl]);
            let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.2)), 4.6);
            sim.queue_attack(ai, ap, 0, 13, vec![mark_cb(c)]);
            sim.set_cd_with_delay(c, Skill, 300, 11);
            let f = table(32, &[(Attack, 28), (Charge, 28), (Dash, 27), (Jump, 26), (Swap, 25)]);
            return Ok(abil_info(f, 25, AnimState::Skill));
        }
        let hold = hold.clamp(1, 300) as i32 - 1;
        let ai = hit(c, "All Schemes to Know (Hold)", tag::ELEMENTAL_ART, Element::Dendro, t::SKILL_HOLD[lvl]);
        let ap = sim.combat.circle_on_target(PLAYER, None, 25.0);
        sim.queue_attack(ai, ap, 0, hold + 33, vec![mark_cb(c)]);
        sim.set_cd_with_delay(c, Skill, 360, hold + 30);
        let f = table(63, &[(Attack, 57), (Charge, 58), (Skill, 62), (Burst, 62), (Dash, 59), (Jump, 62), (Swap, 57)]);
        Ok(abil_info_offset(f, 57, hold, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let hydro = state(sim, c).hydro;
        let more = if hydro > 0 { t::BURST_TRI_KARMA_DURATION_EXTEND[hydro - 1][sim.chars[c].talent_burst() as usize] } else { 0.0 };
        let dur = ((15.0 + more) * 60.0) as i32;
        let area = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 1.0)), 20.0);
        sim.add_task(
            (c, dur, area),
            |sim, (c, dur, area)| {
                let (c, src) = (*c, sim.f);
                sim.add_global_status(BURST_KEY, *dur);
                let best = (0..sim.chars.len()).fold(lit(0.0), |best, i| sim.non_extra_stat(i, st::EM).max(best));
                let s = sim.kit_state::<State>(c);
                s.burst_src = src;
                s.a1 = (0.25 * best).min(250.0);
                for i in (30..=*dur).step_by(30) {
                    sim.add_task((c, At(src), area.clone()), |sim, (c, src, area)| shrine(sim, *c, src.0, area), i);
                }
                if sim.chars[c].cons >= 6 {
                    sim.add_status(c, C6_KEY, 600, true);
                    sim.kit_state::<State>(c).c6_count = 0;
                    sim.delete_mod(c, C6_ICD_KEY);
                }
            },
            66,
        );
        sim.consume_energy(c, 5);
        sim.set_cd(c, Action::Burst, 810);
        Ok(abil_info(table(112, &[(Action::Swap, 111)]), 111, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" || k == "yelan-n0" { 11 } else { 0 }
    }
}
