//! Traveler (dendro, sword): the lamp of the burst strikes the enemies around it. Hydro, electro and pyro change it once,
//! after that it works in another way: wider, faster or with one explosion.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, hit, one_stat, pt, table, traveler};
use crate::num::num;
use crate::sim::action::ActionInfo;
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackEvent, AttackInfo, Gadget, GadgetTyp, Pos, Snapshot, cb, gadget_fn, gadget_hit_fn};
use crate::sim::event::{Args, Ev};
use crate::sim::geom::{self, Point};
use crate::sim::mods::Mod;
use crate::sim::react::Reactable;
use crate::sim::tables::{icd, luminedendro as t};
use crate::sim::types::{Action, AnimState, AuraMod, Element, Params, TargetKind, TargetRef, ZERO_DUR, st, tag};
use crate::sim::{Sim, SimResult};

pub struct LumineDendro;

#[derive(Clone, Default)]
struct State {
    /// How long the lamp has been waiting for its next hit; −1 until the first one.
    waits: i32,
    lamp: Point,
    radius: f64,
    lotuslight: i32,
    /// What has changed the lamp.
    turned: Option<Element>,
    /// C1: the skill has yet to give energy.
    c1: bool,
}

crate::canon_struct!(State { waits, lamp, radius, lotuslight, turned, c1 });

const BURST_KEY: &str = "travelerdendro-q";
const PARTICLE_ICD_KEY: &str = "travelerdendro-particle-icd";
const A1_KEY: &str = "dmc-a1";
const C6_KEY: &str = "dmc-c6";

pub fn new(sim: &mut Sim, c: usize, p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 80.0;
    ch.normal_hit_num = 5;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.body = super::body("luminedendro");
    ch.state = Box::new(State::default());
    traveler::story(sim, c, p);
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

// --- the lamp ---

fn lamp(sim: &mut Sim, &c: &usize) {
    let mut ai = hit(c, "Lea Lotus Lamp", tag::ELEMENTAL_BURST, Element::Dendro, t::BURST_TICK[sim.chars[c].talent_burst() as usize]);
    ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
    let snap = sim.snapshot(c, &mut ai);
    let p = &sim.combat.player;
    let at = geom::offset_point(p.pos(), pt(0.0, 1.0), p.direction);
    let dur = if sim.chars[c].cons >= 2 { 900 } else { 720 };
    *st_of(sim, c) = State { waits: -1, lamp: at, radius: 8.0, lotuslight: 0, turned: None, c1: st_of(sim, c).c1 };
    sim.add_global_status(BURST_KEY, dur);

    let mut g = Gadget::new(sim, at, 1.0, GadgetTyp::LeaLotus);
    g.duration = dur;
    g.aura = Some(Box::new(Reactable::new()));
    g.think_interval = 1;
    g.on_think = Some(gadget_fn((c, ai.clone(), snap.clone()), |sim, key, (c, ai, snap)| {
        sim.react_tick(TargetRef::Gadget(key));
        let s = st_of(sim, *c);
        if s.waits >= 0 {
            s.waits += 1;
        }
        if s.waits == 90 {
            s.waits = 0;
            strike(sim, *c, ai, snap, 0);
        }
    }));
    g.on_hit = Some(gadget_hit_fn((c, ai.clone(), snap.clone()), |sim, key, atk, (c, ai, snap)| touched(sim, key, atk, *c, ai, snap)));
    let key = sim.add_gadget(g);
    sim.set_aura_durability(TargetRef::Gadget(key), AuraMod::Dendro, 10.0, 0);

    let first = |sim: &mut Sim, (c, key, ai, snap): &(usize, i32, AttackInfo, Snapshot)| {
        if sim.combat.base(TargetRef::Gadget(*key)).is_some() {
            strike(sim, *c, ai, snap, 0);
            st_of(sim, *c).waits = 0;
        }
    };
    sim.add_task((c, key, ai, snap), first, 37);

    if sim.chars[c].ascension >= 1 {
        for at in (0..=dur).step_by(60) {
            let grow = |sim: &mut Sim, &c: &usize| {
                if sim.status_duration(BURST_KEY) > 0 {
                    let s = st_of(sim, c);
                    s.lotuslight = (s.lotuslight + 1).min(10);
                }
            };
            sim.add_task(c, grow, at);
        }
        for at in (0..=dur).step_by(18) {
            sim.add_task(c, a1, at);
        }
    }
    if sim.chars[c].cons >= 6 {
        for at in (0..=dur).step_by(18) {
            sim.add_task(c, c6, at);
        }
    }
}

/// A hit at one of the enemies around the lamp; after hydro it is wider.
fn strike(sim: &mut Sim, c: usize, ai: &AttackInfo, snap: &Snapshot, delay: i32) {
    let s = sim.kit_state_ref::<State>(c);
    let (area, r) = (sim.combat.circle_on_target(Pos::Point(s.lamp), None, s.radius), if s.radius > 8.0 { 4.0 } else { 2.0 });
    if let Some(e) = sim.random_enemy_within(&area) {
        let ap = sim.combat.circle_on_target(Pos::Target(TargetRef::Enemy(e)), None, r);
        sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap, delay, vec![]);
    }
}

/// Hits of the party on the lamp: it holds dendro and reacts as an enemy does. The first reaction of dendro changes it.
fn touched(sim: &mut Sim, key: i32, atk: &mut AttackEvent, c: usize, ai: &AttackInfo, snap: &Snapshot) {
    let me = TargetRef::Gadget(key);
    let ele = atk.info.element;
    let dendro = sim.aura_dur(me, AuraMod::Dendro);
    sim.hit_reacting_gadget(key, atk);
    let left = sim.combat.gadget_mut(key).map_or(0, |g| g.duration);
    let every = match ele {
        Element::Electro if sim.aura_dur(me, AuraMod::Quicken) >= ZERO_DUR => 54,
        Element::Hydro if sim.aura_dur(me, AuraMod::Dendro) < dendro => {
            st_of(sim, c).radius = 12.0;
            90
        }
        Element::Pyro if sim.aura_dur(me, AuraMod::BurningFuel) >= ZERO_DUR => {
            let mut ai = ai.clone();
            ai.abil = "Lea Lotus Lamp (Explosion)".into();
            ai.durability = 50.0;
            ai.icd_tag = icd::TAG_NONE;
            ai.mult = num(t::BURST_EXPLODE[sim.chars[c].talent_burst() as usize]);
            let explode = |sim: &mut Sim, (ai, snap, at): &(AttackInfo, Snapshot, Point)| {
                let ap = sim.combat.circle_on_target(Pos::Point(*at), None, 6.5);
                sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap, 0, vec![]);
                sim.status.remove(BURST_KEY);
            };
            let at = sim.kit_state_ref::<State>(c).lamp;
            sim.add_task((ai, snap.clone(), at), explode, 60);
            0
        }
        _ => return,
    };
    if every > 0 {
        for at in (15..=left).step_by(every) {
            strike(sim, c, ai, snap, at);
        }
    }
    let c4 = if sim.chars[c].cons >= 4 { 5 } else { 0 };
    let s = st_of(sim, c);
    s.turned = Some(ele);
    s.lotuslight = (s.lotuslight + c4).min(10);
    sim.kill_gadget(key);
}

/// Whether the player stands in the light of the lamp.
fn lit(sim: &Sim, c: usize) -> bool {
    let s = sim.kit_state_ref::<State>(c);
    sim.status_duration(BURST_KEY) > 0 && sim.combat.player.within(&sim.combat.circle_on_target(Pos::Point(s.lamp), None, s.radius))
}

fn a1(sim: &mut Sim, &c: &usize) {
    if lit(sim, c) {
        let em = 6.0 * sim.kit_state_ref::<State>(c).lotuslight as f64;
        let who = sim.player.active;
        sim.add_mod(who, Mod::stat_const(A1_KEY, 60, Some(st::EM), one_stat(st::EM, em)).hitlag());
    }
}

fn c6(sim: &mut Sim, &c: &usize) {
    if lit(sim, c) {
        let mut m = one_stat(st::DENDROP, 0.12);
        if let Some(s) = sim.kit_state_ref::<State>(c).turned.and_then(Element::dmg_stat) {
            m[s] = num(0.12);
        }
        let who = sim.player.active;
        sim.add_mod(who, Mod::stat_const(C6_KEY, 60, None, m).hitlag());
    }
}

// --- the skill ---

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 18, true);
        let n = if sim.roll("luminedendro-particles", 0.5) { 3.0 } else { 2.0 };
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("luminedendro", n, Element::Dendro, d);
    }
}

impl Kit for LumineDendro {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        // the light stays with nobody who leaves the field
        sim.subscribe(Ev::CharacterSwap, "dmc-a1-remove", (), |sim, a, _| {
            if let Args::Swap { prev, .. } = *a {
                sim.delete_mod(prev, A1_KEY);
                sim.delete_mod(prev, C6_KEY);
            }
        });
        if sim.chars[c].ascension >= 4 {
            let m = Mod::attack("dmc-a4", -1, c, |sim, a, _, &c| {
                let per = match a.info.attack_tag {
                    tag::ELEMENTAL_ART => 0.0015,
                    tag::ELEMENTAL_BURST => 0.001,
                    _ => return None,
                };
                Some(one_stat(st::DMGP, sim.char_stat(c, st::EM) * per))
            });
            sim.add_mod(c, m);
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        Ok(traveler::attack(sim, c, t::ATTACK, |_| ()))
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        Ok(traveler::charge(sim, c, t::CHARGE[1], |_| ()))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let ai = hit(c, "Razorgrass Blade", tag::ELEMENTAL_ART, Element::Dendro, t::SKILL[sim.chars[c].talent_skill() as usize]);
        let ap = sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, -0.3)), 6.5, 130.0);
        st_of(sim, c).c1 = sim.chars[c].cons >= 1;
        let c1 = cb(c, |sim, a, &c| {
            if a.target.kind() == TargetKind::Enemy && std::mem::take(&mut st_of(sim, c).c1) {
                sim.add_energy(c, "dmc-c1", 3.5);
            }
        });
        sim.queue_attack(ai, ap, 28, 28, vec![c1, cb(c, particles)]);
        sim.set_cd_with_delay(c, Action::Skill, 480, 25);
        use Action::*;
        Ok(abil_info(table(37, &[(Dash, 28), (Jump, 28), (Swap, 35)]), 28, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.set_cd(c, Action::Burst, 1200);
        sim.consume_energy(c, 2);
        sim.add_task(c, lamp, 54);
        Ok(abil_info(table(58, &[(Action::Swap, 57)]), 57, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 7 } else { 0 }
    }
}
