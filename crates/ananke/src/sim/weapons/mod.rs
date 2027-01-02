//! Weapon passives ported from gcsim (`internal/weapons`), by weapon class. The older ones are in [`super::equip`].
//! A character holds one weapon, so all of them keep what they remember in one [`W`].
//!
//! Enemies of these fights never die, so what a passive does on a kill never happens. What it does by the enemy's health
//! asks [`Sim::enemy_hp_below`].

mod bow;
mod catalyst;
mod claymore;
mod spear;
mod sword;

use crate::num::{Num, lit, num};

use super::combat::{AttackCb, AttackInfo, CbFn, Pos};
use super::data::Data;
use super::event::{Args, Ev, REACTION_EVENTS};
use super::kits::hit;
use super::mods::{Kind, Mod, stat_fn};
use super::types::{Element, Stats, TargetRef, WeaponClass, st, tag, zero_stats};
use super::{Sim, SimResult};

/// Attack tags as bits, for the bonuses that only some attacks get.
pub(super) const NA: u64 = 1 << tag::NORMAL;
pub(super) const CA: u64 = 1 << tag::EXTRA;
pub(super) const PLUNGE: u64 = 1 << tag::PLUNGE;
pub(super) const SKILL: u64 = 1 << tag::ELEMENTAL_ART | 1 << tag::ELEMENTAL_ART_HOLD;
pub(super) const BURST: u64 = 1 << tag::ELEMENTAL_BURST;
pub(super) const ALL: u64 = !0;
pub(super) const LUNAR_CHARGED: u64 = 1 << tag::REACTION_LUNAR_CHARGE | 1 << tag::DIRECT_LUNAR_CHARGED;
pub(super) const LUNAR_CRYSTALLIZE: u64 = 1 << tag::REACTION_LUNAR_CRYSTALLIZE | 1 << tag::DIRECT_LUNAR_CRYSTALLIZE;
pub(super) const STELLAR: u64 = 1 << tag::REACTION_STELLAR_SWIRL | 1 << tag::DIRECT_STELLAR_CONDUCT | 1 << tag::DIRECT_STELLAR_SWIRL;

pub(super) fn has(mask: u64, attack_tag: u8) -> bool {
    mask >> attack_tag & 1 == 1
}

pub(super) const SWIRLS: [Ev; 4] = [Ev::SwirlHydro, Ev::SwirlCryo, Ev::SwirlElectro, Ev::SwirlPyro];
pub(super) const ELEMENTS: [usize; 7] = [st::PYROP, st::HYDROP, st::CRYOP, st::ELECTROP, st::ANEMOP, st::GEOP, st::DENDROP];

/// What a passive remembers: counters, a flag, amounts and frames.
#[derive(Clone, Default)]
pub(super) struct W {
    pub n: i32,
    pub m: i32,
    pub k: i32,
    pub on: bool,
    pub x: f64,
    pub v: Num,
    pub src: i32,
    pub src2: i32,
    pub src3: i32,
}
crate::canon_struct!(W { n, m, k, on, x, v } time { src, src2, src3 });

pub(super) fn w(sim: &mut Sim, c: usize) -> &mut W {
    sim.ext::<W>(c)
}

/// The first counter, for the closures of bonuses.
pub(super) fn count(sim: &Sim, c: usize) -> f64 {
    sim.ext_ref::<W>(c).map_or(0, |s| s.n) as f64
}

pub(super) fn stats(of: &[(usize, f64)]) -> Stats {
    let mut m = zero_stats();
    for &(k, v) in of {
        m[k] = num(v);
    }
    m
}

/// The same bonus to every element.
pub(super) fn elemental(v: impl Into<Num>) -> Stats {
    let v = v.into();
    let mut m = zero_stats();
    for k in ELEMENTS {
        m[k] = v;
    }
    m
}

/// A bonus for the whole fight.
pub(super) fn always(sim: &mut Sim, c: usize, key: &str, m: Stats) {
    sim.add_mod(c, Mod::stat_const(key, -1, None, m));
}

/// A bonus for `dur` frames that hitlag stretches.
pub(super) fn timed(sim: &mut Sim, c: usize, key: &str, dur: i32, m: Stats) {
    sim.add_mod(c, Mod::stat_const(key, dur, None, m).hitlag());
}

/// A bonus counted from other stats: it is not itself counted by those that convert stats.
pub(super) fn converted<D: Data>(sim: &mut Sim, c: usize, key: &str, dur: i32, stat: usize, d: D, f: fn(&Sim, &D) -> Option<Stats>) {
    let m = Mod::new(key, dur, Kind::Stat { stat: Some(stat), extra: true, amount: stat_fn(d, f) });
    sim.add_mod(c, if dur < 0 { m } else { m.hitlag() });
}

/// A bonus to the attacks with these tags.
pub(super) fn attacks(sim: &mut Sim, c: usize, key: &str, dur: i32, mask: u64, m: Stats) {
    let m = Mod::attack(key, dur, (mask, m), |_, atk, _, &(mask, m)| has(mask, atk.info.attack_tag).then_some(m));
    sim.add_mod(c, if dur < 0 { m } else { m.hitlag() });
}

/// A damage bonus to the attacks with these tags.
pub(super) fn dmg(sim: &mut Sim, c: usize, key: &str, dur: i32, mask: u64, v: f64) {
    attacks(sim, c, key, dur, mask, stats(&[(st::DMGP, v)]));
}

/// A damage bonus of `each` for every stack of [`W::n`].
pub(super) fn dmg_stacks(sim: &mut Sim, c: usize, key: &str, dur: i32, mask: u64, each: f64) {
    let m = Mod::attack(key, dur, (c, mask, each), |sim, atk, _, &(c, mask, each)| {
        has(mask, atk.info.attack_tag).then(|| stats(&[(st::DMGP, each * count(sim, c))]))
    });
    sim.add_mod(c, if dur < 0 { m } else { m.hitlag() });
}

/// A reaction bonus to the hits with these tags.
pub(super) fn react(sim: &mut Sim, c: usize, key: &str, dur: i32, mask: u64, v: f64) {
    let m = Mod::react(key, dur, (mask, v), |_, ai, &(mask, v)| num(if has(mask, ai.attack_tag) { v } else { 0.0 }));
    sim.add_mod(c, if dur < 0 { m } else { m.hitlag() });
}

/// More damage against an enemy under one of two elements.
pub(super) fn against(sim: &mut Sim, c: usize, key: &str, a: Element, b: Element, v: f64) {
    sim.add_mod(
        c,
        Mod::attack(key, -1, (a, b, v), |sim, _, t, &(a, b, v)| {
            let under = matches!(t, TargetRef::Enemy(_)) && (sim.aura_contains(t, a) || sim.aura_contains(t, b));
            under.then(|| stats(&[(st::DMGP, v)]))
        }),
    );
}

pub(super) fn status(sim: &mut Sim, c: usize, key: &str, dur: i32) {
    sim.add_status(c, key, dur, true);
}

/// Whether the status `icd` is over; if it is, it starts again for `dur` frames.
pub(super) fn ready(sim: &mut Sim, c: usize, icd: &str, dur: i32) -> bool {
    if sim.status_active(c, icd) {
        return false;
    }
    status(sim, c, icd, dur);
    true
}

/// One more stack of `key`, up to `max`; they start anew once the bonus named `key` has run out.
pub(super) fn stack(sim: &mut Sim, c: usize, key: &str, max: i32) -> i32 {
    let on = sim.status_active(c, key);
    let s = w(sim, c);
    s.n = if on { (s.n + 1).min(max) } else { 1 };
    s.n
}

/// gcsim's `if rand > p { return }`: unlike [`Sim::roll`] it lets a roll equal to `p` through, which matters when
/// every roll is one half.
pub(super) fn roll_at_most(sim: &mut Sim, key: &'static str, p: f64) -> bool {
    match sim.flags.fixed_rand {
        Some(x) => x <= p,
        None => sim.roll(key, p),
    }
}

pub(super) fn on_field(sim: &Sim, c: usize) -> bool {
    sim.player.active == c
}

/// The target and the tag of a hit or damage of character `c`.
pub(super) fn own(a: &Args<'_>, c: usize) -> Option<(TargetRef, u8)> {
    match a {
        Args::Damage { target, atk, .. } if atk.info.actor == c => Some((*target, atk.info.attack_tag)),
        Args::Hit { target, atk } if atk.info.actor == c => Some((*target, atk.info.attack_tag)),
        _ => None,
    }
}

pub(super) fn enemy_hit(a: &Args<'_>) -> bool {
    matches!(a, Args::Hit { target: TargetRef::Enemy(_), .. } | Args::Damage { target: TargetRef::Enemy(_), .. })
}

pub(super) fn on<D: Data>(sim: &mut Sim, events: &[Ev], key: &str, d: D, f: fn(&mut Sim, &mut Args<'_>, &D)) {
    for &e in events {
        sim.subscribe(e, key, d.clone(), f);
    }
}

pub(super) fn on_reactions<D: Data>(sim: &mut Sim, key: &str, d: D, f: fn(&mut Sim, &mut Args<'_>, &D)) {
    for (e, _) in REACTION_EVENTS {
        sim.subscribe(e, key, d.clone(), f);
    }
}

/// A physical hit of a weapon's own.
pub(super) fn proc_info(c: usize, name: &str, mult: f64) -> AttackInfo {
    let mut ai = hit(c, name, tag::WEAPON_SKILL, Element::Physical, mult);
    ai.durability = 100.0;
    ai
}

/// The hit around the target that was struck.
pub(super) fn around(sim: &mut Sim, ai: AttackInfo, target: TargetRef, r: f64, delay: i32, cbs: Vec<Option<CbFn>>) {
    let ap = sim.combat.circle_on_target(Pos::Target(target), None, r);
    sim.queue_attack(ai, ap, 0, delay, cbs);
}

/// The hit of that target alone.
pub(super) fn single(sim: &mut Sim, ai: AttackInfo, target: TargetRef) {
    let ap = sim.combat.single_target(sim.combat.key_of(target));
    sim.queue_attack(ai, ap, 0, 1, vec![]);
}

/// The closest enemy within `r` of the player.
pub(super) fn closest(sim: &Sim, r: f64) -> Option<usize> {
    let area = sim.combat.circle_on_target(Pos::Target(TargetRef::Player), None, r);
    sim.combat.closest_enemy_within(&area)
}

/// Healing by a share of max HP without a healer or a target: gcsim heals the first character.
pub(super) fn heal_first(sim: &mut Sim, share: f64) {
    let amount = sim.char_max_hp(0) * share;
    sim.heal_with(0, 0, amount, lit(0.0));
}

/// Whoever reads the energy in a bonus cannot fight with a spread of energies.
pub(super) fn reads_energy(sim: &mut Sim, key: &str) {
    sim.subscribe(Ev::EnergyChange, key, (), |_, _, _| {});
}

// --- passives that several weapons share ---

pub(super) const MILLENNIAL: &str = "millennial-atk%";

/// Critical hits reset the stacks, other hits add them.
pub(super) fn royal(sim: &mut Sim, c: usize, r: f64) {
    let ck = sim.chars[c].key.clone();
    sim.subscribe(Ev::EnemyDamage, &format!("royal-{ck}"), c, |sim, a, &c| {
        let Args::Damage { atk, amount, .. } = a else { return };
        if *amount == 0.0 || atk.info.actor != c {
            return;
        }
        if sim.crit_proc("royal", 1.0) {
            w(sim, c).n = 0;
        } else if ready(sim, c, "royal-icd", 18) {
            let s = w(sim, c);
            s.n = (s.n + 1).min(5);
        }
    });
    sim.add_mod(c, Mod::stat("royal", -1, None, (c, 0.06 + 0.02 * r), |sim, &(c, rate)| Some(stats(&[(st::CR, count(sim, c) * rate)]))));
}

pub(super) fn golden_majesty(sim: &mut Sim, c: usize, r: f64) {
    let ck = sim.chars[c].key.clone();
    let key = format!("golden-majesty-{ck}");
    sim.add_shield_bonus(&key, -1, 0.15 + 0.05 * r);
    sim.subscribe(Ev::EnemyDamage, &key, (c, 0.03 + 0.01 * r), |sim, a, &(c, atk)| {
        const BUFF: &str = "golden-majesty";
        if own(a, c).is_none() || !on_field(sim, c) || !ready(sim, c, "golden-majesty-icd", 18) {
            return;
        }
        stack(sim, c, BUFF, 5);
        let m = Mod::stat(BUFF, 480, None, (c, atk), |sim, &(c, atk)| {
            let shield = if sim.char_is_shielded(c) && on_field(sim, c) { 2.0 } else { 1.0 };
            Some(stats(&[(st::ATKP, atk * count(sim, c) * shield)]))
        });
        sim.add_mod(c, m.hitlag());
    });
}

/// Damage of the burst grows with the energy the party needs for its bursts.
pub(super) fn wavebreaker(sim: &mut Sim, c: usize, r: f64) {
    let energy: f64 = sim.chars.iter().map(|x| x.energy_max).sum();
    let v = (energy * (0.09 + 0.03 * r) / 100.0).min(0.3 + 0.1 * r);
    dmg(sim, c, "wavebreaker", -1, BURST, v);
}

/// More for every character from Liyue.
pub(super) fn lithic(sim: &mut Sim, c: usize, r: f64) {
    let n = sim.chars.iter().filter(|x| from_liyue(&x.key)).count() as f64;
    always(sim, c, "lithic", stats(&[(st::CR, (0.02 + 0.01 * r) * n), (st::ATKP, (0.06 + 0.01 * r) * n)]));
}

fn from_liyue(key: &str) -> bool {
    matches!(
        key,
        "baizhu" | "beidou" | "chongyun" | "gaming" | "ganyu" | "hutao" | "keqing" | "lanyan" | "ningguang" | "qiqi" | "shenhe"
            | "xiangling" | "xianyun" | "xiao" | "xingqiu" | "xinyan" | "yanfei" | "yaoyao" | "yelan" | "yunjin" | "zhongli" | "zibai"
    )
}

/// A blade of the Traveler or one that is stronger in their hands.
pub(super) fn is_traveler(key: &str) -> bool {
    key.starts_with("aether") || key.starts_with("lumine")
}

pub(super) fn has_arkhe(key: &str) -> bool {
    matches!(
        key,
        "charlotte" | "chevreuse" | "chiori" | "clorinde" | "emilie" | "freminet" | "furina" | "lynette" | "lyney" | "navia" | "neuvillette"
            | "sigewinne" | "wriothesley"
    ) || key.ends_with("hydro") && is_traveler(key)
}

/// What weapon `key` does before the fight; `false` — it is not one of these.
pub(super) fn new(sim: &mut Sim, c: usize, key: &str) -> bool {
    let r = sim.chars[c].weapon.refine as f64;
    let ck = sim.chars[c].key.clone();
    bow::new(sim, c, key, r, &ck)
        || catalyst::new(sim, c, key, r, &ck)
        || claymore::new(sim, c, key, r, &ck)
        || spear::new(sim, c, key, r, &ck)
        || sword::new(sim, c, key, r, &ck)
}

/// What weapon `key` does once the whole party is there.
pub(super) fn init(sim: &mut Sim, c: usize) -> SimResult<()> {
    let key = sim.chars[c].weapon.key.clone();
    let r = sim.chars[c].weapon.refine as f64;
    let ck = sim.chars[c].key.clone();
    bow::init(sim, c, &key, r, &ck);
    catalyst::init(sim, c, &key, r, &ck);
    claymore::init(sim, c, &key, r, &ck);
    spear::init(sim, c, &key, r, &ck);
    sword::init(sim, c, &key, r, &ck);
    Ok(())
}

/// The class of a weapon of these files.
pub(super) fn class(key: &str) -> Option<WeaponClass> {
    Some(match key {
        k if bow::KEYS.contains(&k) => WeaponClass::Bow,
        k if catalyst::KEYS.contains(&k) => WeaponClass::Catalyst,
        k if claymore::KEYS.contains(&k) => WeaponClass::Claymore,
        k if spear::KEYS.contains(&k) => WeaponClass::Spear,
        k if sword::KEYS.contains(&k) => WeaponClass::Sword,
        _ => return None,
    })
}
