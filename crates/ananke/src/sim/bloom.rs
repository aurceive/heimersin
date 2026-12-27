//! Bloom and its dendro cores: a core appears half a second after the reaction, bursts by itself in five seconds
//! or when a sixth one appears, and electro or pyro turns it into hyperbloom or burgeon.
//!
//! gcsim drops a core at a random point half a metre outside the enemy. Here it always lies behind the enemy: a
//! core two metres wide is in reach of everything that hits the enemy, and the player is as far from it as can be.

use super::Sim;
use super::combat::{AttackEvent, AttackInfo, Gadget, GadgetTyp, Pos, gadget_fn, gadget_hit_fn};
use super::event::{Args, Ev};
use super::geom::Point;
use super::types::{AuraMod, Element, TargetRef, ZERO_DUR, st, tag};
use crate::sim::tables::icd;

/// Frames from the reaction to the core.
const CORE_DELAY: i32 = 30;
const CORE_LIFE: i32 = 300;
/// The share of the damage the active hero takes from the burst next to them.
const SELF_DAMAGE: f64 = 0.02;

impl Sim {
    pub(super) fn try_bloom(&mut self, t: TargetRef, a: &mut AttackEvent) {
        let dur = a.info.durability;
        if dur < ZERO_DUR {
            return;
        }
        let used = if a.info.element == Element::Hydro {
            if ![AuraMod::Dendro, AuraMod::Quicken, AuraMod::BurningFuel].into_iter().any(|m| self.aura_dur(t, m) > ZERO_DUR) {
                return;
            }
            let dendro = self.reduce(t, Element::Dendro, dur, 0.5);
            self.reduce(t, Element::Quicken, dur, 0.5).max(dendro)
        } else {
            if self.aura_dur(t, AuraMod::Hydro) < ZERO_DUR {
                return;
            }
            self.reduce(t, Element::Hydro, dur, 2.0)
        };
        Self::spend(a, used);
        self.bloomed(t, a);
    }

    /// Quicken that has just appeared on a wet target blooms by itself at the end of the frame.
    pub(super) fn quicken_bloom(&mut self, t: TargetRef, a: &mut AttackEvent) {
        let quicken = self.aura_dur(t, AuraMod::Quicken);
        if quicken < ZERO_DUR || self.aura_dur(t, AuraMod::Hydro) < ZERO_DUR {
            return;
        }
        let used = self.reduce(t, Element::Hydro, quicken, 2.0);
        self.reduce_mod(t, AuraMod::Quicken, used);
        self.bloomed(t, a);
    }

    fn bloomed(&mut self, t: TargetRef, a: &mut AttackEvent) {
        self.add_task((t, a.clone()), |sim, (t, a)| sim.add_dendro_core(*t, &mut a.clone()), CORE_DELAY);
        self.emit(Ev::Bloom, &mut Args::Hit { target: t, atk: a });
    }

    fn add_dendro_core(&mut self, t: TargetRef, a: &mut AttackEvent) {
        let Some(around) = self.combat.base(t).map(|b| b.hitbox.clone()) else { return };
        let pos = around.center;
        let pos = Point { x: pos.x, y: pos.y + around.r + 0.5 };
        let mut g = Gadget::new(self, pos, 2.0, GadgetTyp::DendroCore);
        g.duration = CORE_LIFE;
        g.on_kill = Some(gadget_fn((a.info.actor, pos), |sim, key, &(c, pos)| {
            sim.add_task((c, key, pos), |sim, &(c, key, pos)| sim.burst_core("bloom", c, key, pos, 5.0), 1);
        }));
        g.on_expiry = g.on_kill.clone();
        g.on_hit = Some(gadget_hit_fn(pos, |sim, key, atk, &pos| sim.hit_core(key, atk, pos)));
        let key = self.add_gadget(g);
        self.emit(Ev::DendroCore, &mut Args::Hit { target: TargetRef::Gadget(key), atk: a });
    }

    fn hit_core(&mut self, key: i32, atk: &mut AttackEvent, pos: Point) {
        self.emit(Ev::GadgetHit, &mut Args::Hit { target: TargetRef::Gadget(key), atk });
        if atk.info.durability < ZERO_DUR {
            return;
        }
        let ev = match atk.info.element {
            Element::Electro => {
                self.add_task(
                    (atk.info.actor, key, pos),
                    |sim, &(c, key, pos)| {
                        let near = sim.combat.circle_on_target(Pos::Point(pos), None, 15.0);
                        if let Some(e) = sim.combat.closest_enemy_within(&near) {
                            let at = sim.combat.enemies[e].base.pos();
                            sim.burst_core("hyperbloom", c, key, at, 1.0);
                        }
                    },
                    60,
                );
                Ev::Hyperbloom
            }
            Element::Pyro => {
                self.add_task((atk.info.actor, key, pos), |sim, &(c, key, pos)| sim.burst_core("burgeon", c, key, pos, 5.0), 1);
                Ev::Burgeon
            }
            _ => return,
        };
        if let Some(g) = self.combat.gadget_mut(key) {
            g.on_kill = None;
        }
        self.kill_gadget(key);
        self.emit(ev, &mut Args::Hit { target: TargetRef::Gadget(key), atk });
    }

    /// Damage of a core: hero `c` and their mastery at this moment, a circle at `at`.
    fn burst_core(&mut self, name: &str, c: usize, key: i32, at: Point, r: f64) {
        let (attack_tag, icd_tag, mult) = match name {
            "bloom" => (tag::BLOOM, icd::TAG_BLOOM_DAMAGE, 2.0),
            "hyperbloom" => (tag::HYPERBLOOM, icd::TAG_HYPERBLOOM_DAMAGE, 3.0),
            _ => (tag::BURGEON, icd::TAG_BURGEON_DAMAGE, 3.0),
        };
        let mut ai = AttackInfo {
            actor: c,
            damage_src: key,
            abil: name.into(),
            attack_tag,
            icd_tag,
            icd_group: icd::GROUP_REACTION_A,
            element: Element::Dendro,
            ignore_def_percent: 1.0,
            ..Default::default()
        };
        let em = self.char_stat(c, st::EM);
        let (flat, snap) = self.calc_reaction_dmg(c, &ai, em);
        ai.flat_dmg = mult * flat;
        let p = self.combat.circle_on_target(Pos::Point(at), None, r);
        self.queue_reaction_with_self_hit(ai, snap, p, SELF_DAMAGE);
    }
}
