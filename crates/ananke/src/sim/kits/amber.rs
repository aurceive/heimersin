//! Amber (pyro, bow): Baron Bunny blows up when its time is over, or at once by a shot at C2; Fiery Rain falls around the
//! enemy. No plunging attacks: gcsim has them only with Xianyun.

use std::collections::BTreeMap;

use super::{abil_info, abil_info_offset, arrow, attack_info, hit, normal_cancel, one_stat, pt, ring_share, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackEvent, Gadget, GadgetTyp, Pos, cb, gadget_fn, gadget_hit_fn};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::geom;
use crate::sim::mods::Mod;
use crate::sim::react::Reactable;
use crate::sim::tables::{amber as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, ZERO_DUR, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Amber;

#[derive(Clone, Default)]
struct State {
    /// The bunnies on the field, the oldest first, and what each of them blows up with.
    bunnies: Vec<(i32, AttackEvent)>,
    /// The bunny whose particles have already come.
    paid: i32,
}

crate::canon_struct!(State { bunnies } time { paid });

const MANUAL: &str = "Baron Bunny (Manual Explosion)";

const ATTACK_HITMARKS: [i32; 5] = [14, 10, 27, 26, 26];

fn attack_frames() -> [Frames; 5] {
    [normal_cancel(14, 26), normal_cancel(10, 22), normal_cancel(27, 37), normal_cancel(26, 34), normal_cancel(26, 60)]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 40.0;
    ch.normal_hit_num = 5;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("amber");
    ch.state = Box::new(State { paid: -1, ..State::default() });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

// --- Baron Bunny ---

fn land(sim: &mut Sim, &c: &usize) {
    let p = &sim.combat.player;
    let mut g = Gadget::new(sim, geom::offset_point(p.pos(), pt(0.0, 1.4), p.direction), 1.0, GadgetTyp::BaronBunny);
    g.duration = 484;
    g.aura = Some(Box::new(Reactable::new()));
    g.think_interval = 1;
    g.on_think = Some(gadget_fn((), |sim, key, _| sim.react_tick(TargetRef::Gadget(key))));
    g.on_hit = Some(gadget_hit_fn((), |sim, key, atk, _| touched(sim, key, atk)));
    g.on_kill = Some(gadget_fn(c, |sim, key, &c| {
        let s = st_of(sim, c);
        if let Some(i) = s.bunnies.iter().position(|b| b.0 == key) {
            let (_, ae) = s.bunnies.remove(i);
            sim.queue_attack_event(ae, 1);
        }
    }));
    g.on_expiry = g.on_kill.clone();
    let mut ai = hit(c, "Baron Bunny", tag::ELEMENTAL_ART, Element::Pyro, t::BUNNY_EXPLODE[sim.chars[c].talent_skill() as usize]);
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = 260.0;
    ai.durability = 50.0;
    let snapshot = sim.snapshot(c, &mut ai);
    let particles = cb((c, At(sim.f)), |sim, a, &(c, At(landed))| {
        if a.target.kind() == TargetKind::Enemy && std::mem::replace(&mut st_of(sim, c).paid, landed) != landed {
            let d = sim.chars[c].particle_delay;
            sim.queue_particle("amber", 4.0, Element::Pyro, d);
        }
    });
    let pattern = sim.circle_on_player(None, 3.0);
    let ae = AttackEvent { info: ai, pattern, snapshot, source_frame: sim.f, callbacks: particles.into_iter().collect(), reacted: false };
    let key = sim.add_gadget(g);
    st_of(sim, c).bunnies.push((key, ae));
}

/// Hits of the party: the bunny holds nothing but cryo, and reactions with it work as on an enemy.
fn touched(sim: &mut Sim, key: i32, atk: &mut AttackEvent) {
    let me = TargetRef::Gadget(key);
    sim.emit(Ev::GadgetHit, &mut Args::Hit { target: me, atk });
    sim.try_shatter(me, atk);
    if atk.info.durability <= 0.0 {
        return;
    }
    atk.info.durability *= sim.will_apply_ele(me, atk.info.icd_tag, atk.info.icd_group, atk.info.actor);
    if atk.info.durability > 0.0 && atk.info.element != Element::Physical {
        sim.react_quietly(me, atk);
    }
    if atk.info.element == Element::Cryo && atk.info.durability >= ZERO_DUR && !atk.reacted {
        let hold = |sim: &mut Sim, (me, atk): &(TargetRef, AttackEvent)| {
            if sim.combat.base(*me).is_some() {
                sim.attach_or_refill(*me, atk);
            }
        };
        sim.add_task((me, atk.clone()), hold, 0);
    }
}

fn blow_up(sim: &mut Sim, c: usize, key: i32) {
    if let Some(b) = st_of(sim, c).bunnies.iter_mut().find(|b| b.0 == key) {
        b.1.info.abil = MANUAL.into();
        sim.kill_gadget(key);
    }
}

impl Kit for Amber {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].cons >= 4 {
            sim.set_num_charges(c, Action::Skill, 2);
        }
        if sim.chars[c].ascension >= 1 {
            let m = Mod::attack("amber-a1", -1, (), |_, a, _, _| (a.info.attack_tag == tag::ELEMENTAL_BURST).then(|| one_stat(st::CR, 0.1)));
            sim.add_mod(c, m);
        }
        if sim.chars[c].cons >= 2 {
            let m = Mod::attack("amber-c2", -1, (), |_, a, _, _| {
                (a.info.attack_tag == tag::ELEMENTAL_ART && a.info.abil == MANUAL).then(|| one_stat(st::DMGP, 2.0))
            });
            sim.add_mod(c, m);
            // overload from her shot reaches the bunnies as well
            sim.subscribe(Ev::Overload, "amber-bunny-explode-overload", c, |sim, a, &c| {
                let Args::Hit { target, atk } = a else { return };
                if atk.info.actor != c || atk.info.attack_tag != tag::EXTRA {
                    return;
                }
                let area = sim.combat.circle_on_target(Pos::Point(sim.combat.pos_of(Pos::Target(*target))), None, 3.0);
                let near = |sim: &Sim, key: i32| sim.combat.base(TargetRef::Gadget(key)).is_some_and(|b| b.within(&area));
                let keys: Vec<i32> = sim.kit_state_ref::<State>(c).bunnies.iter().map(|b| b.0).filter(|&k| near(sim, k)).collect();
                for key in keys {
                    blow_up(sim, c, key);
                }
            });
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Physical, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
        ai.icd_group = icd::GROUP_AMBER;
        ai.strike_type = StrikeType::Pierce;
        let ap = arrow(sim);
        let h = ATTACK_HITMARKS[n];
        sim.queue_attack(ai, ap, h, h + p.get("travel").copied().unwrap_or(10) as i32, vec![]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn aimed(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let get = |k, d| p.get(k).copied().unwrap_or(d);
        let l = sim.chars[c].talent_attack() as usize;
        let (mut ai, h, len) = match get("hold", 1) {
            0 => (hit(c, "Aimed Shot", tag::EXTRA, Element::Physical, t::AIM[l]), 15, 25),
            1 => (hit(c, "Fully-Charged Aimed Shot", tag::EXTRA, Element::Pyro, t::FULLAIM[l]), 86, 96),
            h => return Err(format!("invalid hold param supplied, got {h}")),
        };
        let travel = get("travel", 10) as i32;
        let info = abil_info(table(len, &[(Action::Dash, h), (Action::Jump, h)]), h, AnimState::Aim);
        if sim.chars[c].cons >= 2 && get("bunny", 0) != 0 && get("hold", 1) == 1 {
            // the arrow goes to the bunny, not to the enemy
            let shoot = |sim: &mut Sim, &c: &usize| {
                if let Some(key) = st_of(sim, c).bunnies.first().map(|b| b.0) {
                    blow_up(sim, c, key);
                }
            };
            sim.add_task(c, shoot, h + travel);
            return Ok(info);
        }
        ai.icd_tag = icd::TAG_EXTRA_ATTACK;
        ai.icd_group = icd::GROUP_AMBER;
        ai.strike_type = StrikeType::Pierce;
        ai.durability = 50.0;
        ai.hit_weak_point = get("weakspot", 0) == 1;
        let a4 = if sim.chars[c].ascension >= 4 && ai.hit_weak_point {
            cb(c, |sim, a, &c| {
                if a.target.kind() == TargetKind::Enemy {
                    sim.add_mod(c, Mod::stat_const("amber-a4", 600, Some(st::ATKP), one_stat(st::ATKP, 0.15)).hitlag());
                }
            })
        } else {
            None
        };
        let ap = arrow(sim);
        sim.queue_attack(ai.clone(), ap.clone(), h, h + travel, vec![a4]);
        if sim.chars[c].cons >= 1 {
            ai.mult *= 0.2;
            ai.abil = "Aimed Shot (C1)".into();
            sim.queue_attack(ai, ap, h + 9, h + 9 + travel, vec![]);
        }
        Ok(info)
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let hold = p.get("hold").copied().unwrap_or(0) as i32;
        sim.add_task(c, land, 45 + hold);
        sim.set_cd_with_delay(c, Action::Skill, if sim.chars[c].cons >= 4 { 720 } else { 900 }, 5 + hold);
        use Action::*;
        let f = table(33, &[(Attack, 32), (Burst, 32), (Dash, 8), (Jump, 8), (Swap, 23)]);
        Ok(abil_info_offset(f, 5, hold, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Fiery Rain", tag::ELEMENTAL_BURST, Element::Pyro, t::BURST_TICK[sim.chars[c].talent_burst() as usize]);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        ai.icd_group = icd::GROUP_AMBER;
        ai.strike_type = StrikeType::Pierce;
        let snap = sim.snapshot(c, &mut ai);
        let r = if sim.chars[c].ascension >= 1 { 2.0 * 1.3 } else { 2.0 };
        let center = sim.combat.pos_of(sim.primary());
        // whatever lies near the enemy, a bunny or a dendro core, is hit by every arrow
        let mut around = sim.combat.circle_on_target(Pos::Point(center), None, r);
        around.ignored = sim.combat.enemies.iter().map(|e| e.base.key).collect();
        // two rows of arrows fall on the edge of the circle, the third one anywhere in it
        for (every, from) in [(24, r), (36, r), (12, 0.1)] {
            let reach: Vec<(i32, f64)> = (sim.combat.enemies.iter())
                .map(|e| (e.base.key, ring_share(center, (from, r), e.base.pos(), r + e.base.hitbox.r)))
                .filter(|x| x.1 > 0.0)
                .collect();
            for i in 1..=120 / every {
                for &(key, p) in &reach {
                    if sim.roll("amber-rain", p) {
                        sim.queue_attack_with_snap(ai.clone(), snap.clone(), sim.combat.single_target(key), 72 + i * every, vec![]);
                    }
                }
                sim.queue_attack_with_snap(ai.clone(), snap.clone(), around.clone(), 72 + i * every, vec![]);
            }
        }
        if sim.chars[c].cons >= 6 {
            for i in 0..sim.chars.len() {
                sim.add_mod(i, Mod::stat_const("amber-c6", 900, Some(st::ATKP), one_stat(st::ATKP, 0.15)).hitlag());
            }
        }
        sim.set_cd_with_delay(c, Action::Burst, 720, 56);
        sim.consume_energy(c, 59);
        use Action::*;
        Ok(abil_info(table(111, &[(Dash, 57), (Jump, 58), (Walk, 62), (Swap, 60)]), 57, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 8 } else { 0 }
    }
}
