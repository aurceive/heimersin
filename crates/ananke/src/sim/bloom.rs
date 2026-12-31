//! Bloom and its dendro cores: a core appears half a second after the reaction, bursts by itself in five seconds
//! or when a sixth one appears, and electro or pyro turns it into hyperbloom or burgeon.
//!
//! gcsim drops a core at a random point half a metre outside the enemy. Here it always lies behind the enemy: a
//! core two metres wide is in reach of everything that hits the enemy, and the player is as far from it as can be.

use super::Sim;
use super::combat::{AttackEvent, AttackInfo, Gadget, GadgetTyp, Pos, gadget_fn, gadget_hit_fn};
use super::data::At;
use super::event::{Args, Ev};
use super::geom::{Point, pt};
use super::types::{AuraMod, Element, TargetRef, ZERO_DUR, st, tag};
use crate::sim::tables::icd;

/// With this key set every bloom of the party is a Lunar-Bloom: the core stays the same, and dew comes on top.
pub const LUNAR_BLOOM_ENABLE_KEY: &str = "lunarbloom-enabled";
/// How much of each dew the party holds.
const MAX_DEW: i64 = 3;
/// Frames of gathering that make one verdant dew, and how long one reaction keeps it going.
const DEW_FRAMES: i32 = 146;
const DEW_LASTS: i32 = 149;

/// Dew of the party, spent on direct Lunar-Bloom damage.
#[derive(Clone, Default)]
pub struct Dew {
    pub verdant: i64,
    /// Comes from Columbina's A4.
    pub moonridge: i64,
    /// In thousandths of a frame.
    gathered: i32,
    /// Nefer's C4 gathers it a quarter faster.
    pub(super) faster: bool,
    /// What Nefer's A4 gathers by itself while she slithers, in thousandths: also when the usual gathering is over.
    pub slither: i32,
    /// Last frame of gathering.
    until: i32,
}

crate::canon_struct!(Dew { verdant, moonridge, gathered, faster, slither } time {} until { until });

impl Dew {
    pub fn total(&self) -> i64 {
        self.verdant + self.moonridge
    }

    /// Verdant dew goes first; returns how much was there to spend.
    pub fn spend(&mut self, n: i64) -> i64 {
        let verdant = n.min(self.verdant);
        let moonridge = (n - verdant).min(self.moonridge);
        self.verdant -= verdant;
        self.moonridge -= moonridge;
        verdant + moonridge
    }

    pub fn add_moonridge(&mut self) {
        self.moonridge = (self.moonridge + 1).min(MAX_DEW);
    }

    pub(super) fn tick(&mut self, f: i32) {
        if self.verdant >= MAX_DEW {
            return;
        }
        let usual = if self.until < f { 0 } else if self.faster { 1250 } else { 1000 };
        self.gathered += usual + self.slither;
        if self.gathered >= 1000 * DEW_FRAMES {
            self.gathered = 0;
            self.verdant += 1;
        }
    }
}

/// Frames from the reaction to the core.
const CORE_DELAY: i32 = 30;
const CORE_LIFE: i32 = 300;
const BOUNTIFUL_LIFE: i32 = 24;
/// The share of the damage the active character takes from the burst next to them.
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
        let lunar = self.custom.contains_key(LUNAR_BLOOM_ENABLE_KEY);
        if lunar {
            self.add_task(At(self.f + DEW_LASTS), |sim, &At(until)| sim.player.dew.until = until, 1);
        }
        // the place is known now: a lamp that has bloomed is no longer there when the core appears
        if let Some(around) = self.combat.base(t).map(|b| b.hitbox.clone()) {
            let at = pt(around.center.x, around.center.y + around.r + 0.5);
            self.add_task((at, a.clone()), |sim, (at, a)| sim.add_dendro_core(*at, &mut a.clone()), CORE_DELAY);
        }
        self.emit(if lunar { Ev::LunarBloom } else { Ev::Bloom }, &mut Args::Hit { target: t, atk: a });
    }

    fn add_dendro_core(&mut self, pos: Point, a: &mut AttackEvent) {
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

    /// Keys of the cores that lie on the ground.
    pub(super) fn dendro_cores(&self) -> Vec<i32> {
        self.combat.gadgets.iter().flatten().filter(|g| g.typ == GadgetTyp::DendroCore).map(|g| g.base.key).collect()
    }

    /// Nilou's core instead of this one that has just appeared: it bursts by itself in 24 frames, wider, and nothing sets it off.
    pub(super) fn make_core_bountiful(&mut self, key: i32, c: usize) {
        let Some(g) = self.combat.gadget_mut(key) else { return };
        let pos = g.base.pos();
        g.duration = BOUNTIFUL_LIFE;
        g.on_kill = Some(gadget_fn((c, pos), |sim, key, &(c, pos)| {
            sim.add_task((c, key, pos), |sim, &(c, key, pos)| sim.burst_core("bountiful", c, key, pos, 6.5), 1);
        }));
        g.on_expiry = g.on_kill.clone();
        g.on_hit = Some(gadget_hit_fn((), |sim, key, atk, _| sim.emit(Ev::GadgetHit, &mut Args::Hit { target: TargetRef::Gadget(key), atk })));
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

    /// Damage of a core: character `c` and their mastery at this moment, a circle at `at`.
    fn burst_core(&mut self, name: &str, c: usize, key: i32, at: Point, r: f64) {
        let (attack_tag, icd_tag, mult) = match name {
            "bloom" => (tag::BLOOM, icd::TAG_BLOOM_DAMAGE, 2.0),
            "bountiful" => (tag::BLOOM, icd::TAG_BOUNTIFUL_CORE_DAMAGE, 2.0),
            "hyperbloom" => (tag::HYPERBLOOM, icd::TAG_HYPERBLOOM_DAMAGE, 3.0),
            _ => (tag::BURGEON, icd::TAG_BURGEON_DAMAGE, 3.0),
        };
        let mut ai = AttackInfo {
            actor: c,
            damage_src: key,
            abil: if name == "bountiful" { "bloom" } else { name }.into(),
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
