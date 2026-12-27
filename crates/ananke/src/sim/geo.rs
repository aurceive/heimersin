//! What geo does: crystallize and its shards, the resonance and the constructs.
//!
//! Lunar-Crystallize is not supported: the kit of Columbina refuses a party that would trigger it.

use super::Sim;
use super::combat::AttackEvent;
use super::equip::one_stat;
use super::event::{Args, Ev};
use super::geom::Point;
use super::mods::Mod;
use super::shield::{Shield, ShieldType};
use super::tables::reaction::CRYSTALLIZE_HP;
use super::types::{AuraMod, Element, TargetRef, ZERO_DUR, st};
use crate::num::{Num, lit};

/// Frames from the reaction to the shard, from the shard to its first pick up and to its end.
const SHARD_DELAY: i32 = 23;
const SHARD_READY: i32 = 31;
const SHARD_LIFE: i32 = 900;
const SHARDS_MAX: usize = 3;
const SHIELD_LIFE: i32 = 906;
/// Between two crystallize reactions on one target.
const CRYSTALLIZE_GCD: i32 = 60;
const CONSTRUCTS_MAX: usize = 3;
const RES_KEY: &str = "geo-res";

/// In the order of the reactions of one hit.
const CRYSTALLIZES: [(AuraMod, Element, Ev); 5] = [
    (AuraMod::Electro, Element::Electro, Ev::CrystallizeElectro),
    (AuraMod::Hydro, Element::Hydro, Ev::CrystallizeHydro),
    (AuraMod::Cryo, Element::Cryo, Ev::CrystallizeCryo),
    (AuraMod::Pyro, Element::Pyro, Ev::CrystallizePyro),
    (AuraMod::Frozen, Element::Frozen, Ev::CrystallizeCryo),
];

/// A shard of crystallize on the ground.
#[derive(Debug, Clone)]
pub struct Shard {
    pub owner: usize,
    pub ele: Element,
    /// Frame of the reaction, it goes to the shield.
    pub src: i32,
    pub hp: Num,
    pub em_bonus: Num,
    pub ready: i32,
    pub expires: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConstructTyp {
    Zhongli,
    Albedo,
}

/// A geo construct: the party holds three, a fourth breaks the oldest.
#[derive(Debug, Clone)]
pub struct Construct {
    pub typ: ConstructTyp,
    /// Frame it was put on, also its name.
    pub src: i32,
    pub expires: i32,
    pub pos: Point,
    pub dir: Point,
}

impl Sim {
    pub(super) fn try_crystallize(&mut self, t: TargetRef, a: &mut AttackEvent) {
        for (m, ele, ev) in CRYSTALLIZES {
            let there = self.aura_dur(t, m) > ZERO_DUR || m == AuraMod::Pyro && self.aura_dur(t, AuraMod::Burning) > ZERO_DUR;
            if there {
                self.crystallize(t, a, ele, ev);
            }
            if there && m == AuraMod::Pyro {
                self.check_burning(t);
            }
        }
    }

    fn crystallize(&mut self, t: TargetRef, a: &mut AttackEvent, ele: Element, ev: Ev) {
        if a.info.durability < ZERO_DUR || self.f < self.rx(t).crystallize_gcd {
            return;
        }
        self.rx(t).crystallize_gcd = self.f + CRYSTALLIZE_GCD;
        let shield_ele = if ele == Element::Frozen { Element::Cryo } else { ele };
        let shard = Shard { owner: a.info.actor, ele: shield_ele, src: self.f, hp: lit(0.0), em_bonus: lit(0.0), ready: 0, expires: 0 };
        self.add_task(shard, |sim, s| sim.add_shard(s.clone()), SHARD_DELAY);
        let used = self.reduce(t, ele, a.info.durability, 0.5);
        Self::spend(a, used);
        self.emit(ev, &mut Args::Hit { target: t, atk: a });
        match ele {
            Element::Electro if self.aura_dur(t, AuraMod::Hydro) > ZERO_DUR => self.check_ec(t),
            Element::Frozen => self.check_freeze(t),
            _ => {}
        }
    }

    fn add_shard(&mut self, s: Shard) {
        let f = self.f;
        let em = self.char_stat(s.owner, st::EM);
        let hp = lit(CRYSTALLIZE_HP[(self.chars[s.owner].level as usize).clamp(1, 100) - 1]);
        let em_bonus = 40.0 / 9.0 * em / (1400.0 + em);
        let l = &mut self.shards;
        if l.len() == SHARDS_MAX {
            l.remove(0);
        }
        l.push(Shard { ready: f + SHARD_READY, expires: f + SHARD_LIFE, hp, em_bonus, ..s });
    }

    /// The active hero picks up the oldest shard of the element, or of any; `false` when none is ready.
    pub fn pick_up_shard(&mut self, ele: Option<Element>) -> bool {
        let f = self.f;
        let fits = |s: &Shard| ele.is_none_or(|e| s.ele == e) && s.ready <= f;
        let Some(i) = self.shards.iter().position(fits) else { return false };
        let s = self.shards.remove(i);
        self.add_shield(Shield {
            owner: s.owner,
            target: -1,
            typ: ShieldType::Crystallize,
            name: "Crystallize",
            src: s.src,
            ele: s.ele,
            hp: s.hp,
            em_bonus: s.em_bonus,
            expires: f + SHIELD_LIFE,
        });
        true
    }

    /// Geo resonance: a hero under a shield deals more damage and lowers geo resistance.
    pub(super) fn setup_geo_resonance(&mut self) {
        self.add_shield_bonus(RES_KEY, -1, 0.15);
        self.subscribe(Ev::EnemyDamage, RES_KEY, (), |sim, a, _| {
            let Args::Damage { target: TargetRef::Enemy(i), atk, .. } = a else { return };
            let c = atk.info.actor;
            if c == sim.player.active && sim.char_is_shielded(c) {
                sim.enemy_add_resist_mod(*i, RES_KEY, 15 * 60, true, Element::Geo, -0.2);
            }
        });
        for c in 0..self.chars.len() {
            let m = Mod::attack(RES_KEY, -1, c, |sim, _, _, &c| {
                (c == sim.player.active && sim.char_is_shielded(c)).then(|| one_stat(st::DMGP, 0.15))
            });
            self.add_mod(c, m);
        }
    }

    /// Puts a construct; with `replace` the last one of the same type goes away.
    pub fn add_construct(&mut self, c: Construct, replace: bool) {
        let l = &mut self.constructs;
        if let Some(i) = l.iter().rposition(|x| replace && x.typ == c.typ) {
            l.remove(i);
        }
        l.push(c);
        if l.len() > CONSTRUCTS_MAX {
            l.remove(0);
        }
        self.emit0(Ev::ConstructSpawned);
    }
    pub fn has_construct(&self, src: i32) -> bool {
        self.constructs.iter().any(|x| x.src == src)
    }
    pub fn count_constructs(&self, typ: ConstructTyp) -> usize {
        self.constructs.iter().filter(|x| x.typ == typ).count()
    }
    pub(super) fn constructs_tick(&mut self) {
        let f = self.f;
        self.constructs.retain(|x| x.expires != f);
        self.shards.retain(|x| x.expires != f);
    }
}

crate::canon_enum!(ConstructTyp);
crate::canon_struct!(Shard { owner, ele, hp, em_bonus } time { src } until { ready, expires });
crate::canon_struct!(Construct { typ, pos, dir } time { src } until { expires });
