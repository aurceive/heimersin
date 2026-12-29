//! What geo does: crystallize and its shards, Lunar-Crystallize and its moondrifts, the resonance and the constructs.

use super::Sim;
use super::combat::{AttackEvent, AttackInfo};
use super::data::At;
use super::equip::one_stat;
use super::event::{Args, Ev};
use super::geom::Point;
use super::mods::Mod;
use super::shield::{Shield, ShieldType};
use super::react::{LUNAR_EXTRA_KEY, MAX_CHARS};
use super::tables::{icd, reaction::CRYSTALLIZE_HP};
use super::types::{AuraMod, Element, StrikeType, TargetRef, ZERO_DUR, st, tag};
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

/// With this key set crystallize with hydro is Lunar-Crystallize.
pub const LUNAR_CRYSTALLIZE_ENABLE_KEY: &str = "lunarcrystallize-enabled";
/// Moondrifts of one reaction, by the place of the target; the party has three.
const MOONDRIFTS: [Point; 3] = [Point { x: 0.0, y: 1.0 }, Point { x: 0.866, y: -0.5 }, Point { x: -0.866, y: -0.5 }];
const MOONDRIFT_LIFE: i32 = 540;
const MOONDRIFT_REACH: f64 = 20.0;
/// The harmony: three strikes of the moondrifts for every three reactions, six are kept.
const HARMONY_KEY: &str = "moondrift-harmony-icd";
const HARMONY_COST: i32 = 3;
const HARMONY_STRIKES: [i32; 3] = [13, 25, 37];
const HARMONY_TRAVEL: i32 = 10;
/// How near a moondrift must be for the geo resonance to work without a shield.
const RES_REACH: f64 = 16.0;

/// Lunar-Crystallize between two harmonies.
#[derive(Debug, Clone, Default)]
pub struct Harmony {
    reactions: i32,
    /// Characters the next harmony counts.
    who: [bool; MAX_CHARS],
    /// Whether the resonance has noticed a moondrift, and since when it looks.
    res_near: bool,
    res_src: i32,
}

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

impl Shard {
    /// Can be picked up at this frame.
    pub fn is_ready(&self, f: i32) -> bool {
        self.ready <= f
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConstructTyp {
    Zhongli,
    Albedo,
    Ningguang,
    Kachina,
    Itto,
    TravelerStone,
    /// Walls of a burst: any number of them, like the moondrifts.
    TravelerWall,
    /// Does not count towards the three.
    Moondrift,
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
            if there && ele == Element::Hydro && self.custom.contains_key(LUNAR_CRYSTALLIZE_ENABLE_KEY) {
                self.lunar_crystallize(t, a);
            } else if there {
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

    fn lunar_crystallize(&mut self, t: TargetRef, a: &mut AttackEvent) {
        if a.info.durability < ZERO_DUR {
            return;
        }
        let hydro = self.rx(t).durability[AuraMod::Hydro as usize];
        let h = &mut self.harmony;
        h.reactions = (h.reactions + 1).min(2 * HARMONY_COST);
        for (c, on) in h.who.iter_mut().enumerate() {
            *on |= c == a.info.actor || hydro[c] > ZERO_DUR;
        }
        self.emit(Ev::LunarCrystallize, &mut Args::Hit { target: t, atk: a });
        let near = self.moondrifts_within(MOONDRIFT_REACH);
        let f = self.f;
        if near < MOONDRIFTS.len() {
            let Some(b) = self.combat.base(t) else { return };
            let (pos, dir) = (b.pos(), b.hitbox.dir);
            for d in MOONDRIFTS.into_iter().take(MOONDRIFTS.len() - near) {
                let pos = Point { x: pos.x + d.x, y: pos.y + d.y };
                self.add_construct(Construct { typ: ConstructTyp::Moondrift, src: f, expires: f + MOONDRIFT_LIFE, pos, dir }, false);
            }
        } else if self.harmony.reactions >= HARMONY_COST && self.status_duration(HARMONY_KEY) == 0 {
            self.harmony.reactions -= HARMONY_COST;
            let who = std::mem::take(&mut self.harmony.who);
            self.emit(Ev::MoondriftHarmony, &mut Args::Hit { target: t, atk: a });
            self.add_global_status(HARMONY_KEY, HARMONY_STRIKES[2]);
            self.strike_harmony(t, a.info.actor, who);
            let me = self.combat.player.pos();
            for x in self.constructs.iter_mut().filter(|x| x.typ == ConstructTyp::Moondrift && x.pos.sub(me).mag2() <= MOONDRIFT_REACH.powi(2)) {
                x.expires = f + MOONDRIFT_LIFE;
            }
        }
        let used = self.reduce(t, Element::Hydro, a.info.durability, 0.5);
        Self::spend(a, used);
    }

    /// Three strikes of the moondrifts, shared by the characters of `who`.
    pub(super) fn strike_harmony(&mut self, t: TargetRef, owner: usize, who: [bool; MAX_CHARS]) {
        for d in HARMONY_STRIKES {
            self.strike_once(t, owner, who, d);
            if let Some(&p) = self.custom.get(LUNAR_EXTRA_KEY)
                && self.roll("lunar-crystallize-extra", p)
            {
                self.strike_once(t, owner, who, d);
            }
        }
    }

    fn strike_once(&mut self, t: TargetRef, owner: usize, who: [bool; MAX_CHARS], delay: i32) {
        let ai = AttackInfo {
            actor: owner,
            damage_src: self.combat.key_of(t),
            abil: "lunarcrystallize".into(),
            attack_tag: tag::REACTION_LUNAR_CRYSTALLIZE,
            icd_tag: icd::TAG_NONE,
            icd_group: icd::GROUP_DEFAULT,
            strike_type: StrikeType::Default,
            element: Element::Geo,
            ignore_def_percent: 1.0,
            ..Default::default()
        };
        self.add_task(
            (t, ai, who),
            |sim, (t, ai, who)| {
                let parts = sim.shared_snaps(ai, *who);
                sim.add_task(
                    (*t, ai.clone(), parts),
                    |sim, (t, ai, parts)| {
                        let one = sim.combat.single_target(ai.damage_src);
                        let Some((flat_dmg, snap)) = sim.shared_dmg(*t, ai, &one, parts.clone(), 1.6, 1.0) else { return };
                        sim.queue_attack_with_snap(AttackInfo { flat_dmg, ..ai.clone() }, snap, one, 0, vec![]);
                    },
                    HARMONY_TRAVEL,
                );
            },
            delay,
        );
    }

    pub(super) fn moondrifts_within(&self, r: f64) -> usize {
        let me = self.combat.player.pos();
        self.constructs.iter().filter(|x| x.typ == ConstructTyp::Moondrift && x.pos.sub(me).mag2() < r * r).count()
    }

    /// The resonance looks for moondrifts once a second, and at once after a swap and after changes of shields.
    fn look_for_moondrifts(&mut self, src: i32) {
        if self.harmony.res_src != src {
            return;
        }
        self.harmony.res_near = self.moondrifts_within(RES_REACH) > 0;
        let c = self.player.active;
        self.queue_char_task(c, At(src), |sim, &At(src)| sim.look_for_moondrifts(src), 60);
    }

    fn geo_res_on(&self, c: usize) -> bool {
        c == self.player.active && (self.harmony.res_near || self.char_is_shielded(c))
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

    /// The active character picks up the oldest shard of the element, or of any; `false` when none is ready.
    pub fn pick_up_shard(&mut self, ele: Option<Element>) -> bool {
        let f = self.f;
        let fits = |s: &Shard| ele.is_none_or(|e| s.ele == e) && s.is_ready(f);
        let Some(i) = self.shards.iter().position(fits) else { return false };
        let s = self.shards.remove(i);
        self.shield_of_shard(&s);
        true
    }

    /// The shard has reached the active character.
    pub fn shield_of_shard(&mut self, s: &Shard) {
        self.add_shield(Shield {
            owner: s.owner,
            target: -1,
            typ: ShieldType::Crystallize,
            name: "Crystallize",
            src: s.src,
            ele: s.ele,
            hp: s.hp,
            em_bonus: s.em_bonus,
            expires: self.f + SHIELD_LIFE,
        });
    }

    /// Geo resonance: a character under a shield deals more damage and lowers geo resistance.
    pub(super) fn setup_geo_resonance(&mut self) {
        self.add_shield_bonus(RES_KEY, -1, 0.15);
        self.subscribe(Ev::EnemyDamage, RES_KEY, (), |sim, a, _| {
            let Args::Damage { target: TargetRef::Enemy(i), atk, .. } = a else { return };
            let c = atk.info.actor;
            if sim.geo_res_on(c) {
                sim.enemy_add_resist_mod(*i, RES_KEY, 15 * 60, true, Element::Geo, -0.2);
            }
        });
        for c in 0..self.chars.len() {
            let m = Mod::attack(RES_KEY, -1, c, |sim, _, _, &c| {
                sim.geo_res_on(c).then(|| one_stat(st::DMGP, 0.15))
            });
            self.add_mod(c, m);
        }
        for ev in [Ev::CharacterSwap, Ev::Shielded, Ev::ShieldBreak] {
            self.subscribe(ev, "geo-res-moondrifts", (), |sim, _, _| {
                if sim.custom.contains_key(LUNAR_CRYSTALLIZE_ENABLE_KEY) {
                    let src = sim.f;
                    sim.harmony.res_src = src;
                    sim.look_for_moondrifts(src);
                }
            });
        }
    }

    /// Puts a construct; with `replace` the last one of the same type goes away.
    pub fn add_construct(&mut self, c: Construct, replace: bool) {
        let l = &mut self.constructs;
        if let Some(i) = l.iter().rposition(|x| replace && x.typ == c.typ) {
            let old = l.remove(i);
            self.construct_broke(&old);
        }
        let l = &mut self.constructs;
        l.push(c);
        let limited = |x: &Construct| !matches!(x.typ, ConstructTyp::Moondrift | ConstructTyp::TravelerWall);
        if l.iter().filter(|x| limited(x)).count() > CONSTRUCTS_MAX
            && let Some(i) = l.iter().position(limited)
        {
            let old = l.remove(i);
            self.construct_broke(&old);
        }
        self.emit0(Ev::ConstructSpawned);
    }
    pub fn has_construct(&self, src: i32) -> bool {
        self.constructs.iter().any(|x| x.src == src)
    }
    /// Breaks the construct put on at frame `src`, if it still stands.
    pub fn destroy_construct(&mut self, src: i32) -> bool {
        let Some(i) = self.constructs.iter().position(|x| x.src == src) else { return false };
        let old = self.constructs.remove(i);
        self.construct_broke(&old);
        true
    }
    fn construct_broke(&mut self, c: &Construct) {
        match c.typ {
            ConstructTyp::Ningguang => super::kits::ningguang::screen_broke(self),
            ConstructTyp::Itto => super::kits::itto::ushi_left(self),
            ConstructTyp::TravelerStone => super::kits::luminegeo::stone_broke(self, c.pos),
            _ => {}
        }
    }
    pub fn count_constructs(&self, typ: ConstructTyp) -> usize {
        self.constructs.iter().filter(|x| x.typ == typ).count()
    }
    pub(super) fn constructs_tick(&mut self) {
        let f = self.f;
        while let Some(i) = self.constructs.iter().position(|x| x.expires == f) {
            let old = self.constructs.remove(i);
            self.construct_broke(&old);
        }
        self.shards.retain(|x| x.expires != f);
    }
}

crate::canon_enum!(ConstructTyp);
crate::canon_struct!(Harmony { reactions, who, res_near } time { res_src });
crate::canon_struct!(Shard { owner, ele, hp, em_bonus } time { src } until { ready, expires });
crate::canon_struct!(Construct { typ, pos, dir } time { src } until { expires });
