//! Which rotation to play after a swap of gear or constellations (docs/journal.md, "Another rotation after a swap").
//!
//! Most swaps leave the best rotation as it was, and looking for a new one takes the longest. So what cannot change it
//! is marked here. Whatever has no mark is checked: a forgotten mark costs time, a wrong one costs a wrong number.

use std::hash::{DefaultHasher, Hash, Hasher};

use super::beam;
use super::engine::sim::run::Step;
use super::engine::sim::types::Action;
use super::measure::{Measure, SEARCH_SEED};
use super::hp;
use super::solve::solve;
use ananke::sim::enemy::Hp;
use super::worker::Task;

/// Weapons that only add to the damage all the time: no energy, no energy recharge, no cooldowns, no speed, nothing that
/// begins or ends, nothing for the others in the party. A swap between two of them does not change the course of a fight.
pub const WEAPONS: [&str; 40] = [
    // no passive
    "dullblade", "apprenticesnotes", "silversword", "wastergreatsword", "oldmercspal", "beginnersprotector", "ironpoint", "huntersbow",
    "seasonedhuntersbow", "pocketgrimoire",
    // the passive needs a kill, a weak point, a slime or an element on the character, which these fights do not have
    "blackcliffslasher", "blackcliffpole", "blackcliffagate", "blackcliffwarbow", "blackclifflongsword", "twinnephrite", "blacktassel",
    "recurvebow", "whiteirongreatsword", "talkingstick",
    // a bonus for the whole fight; Wolf's Gravestone only while the enemy stays at full HP ([`suit`])
    "wolfsgravestone", "primordialjadecutter", "whitetassel", "balladofthefjords", "thestringless", "prospectorsshovel", "jadevista", "rust",
    "deathmatch", "blackmarrowlantern", "moonweaversdawn", "chainbreaker", "thefirstgreatmagic", "makhairaaquamarine", "akuoumaru",
    "lithicblade", "lithicspear", "wavebreakersfin", "mouunsmoon", "wanderingevenstar",
];

/// C3 and C5 only raise the level of a talent. Here the level decides more than damage and healing: energy (Dori, Durin, the
/// Traveler, Raiden), cooldowns (Nahida), how long an effect lasts (Chongyun, Diona, Mona), attack speed (Mika, Razor).
const LEVELS: [(&str, i64); 11] = [
    ("dori", 3), ("durin", 5), ("lumineelectro", 3), ("lumineelectro", 5), ("raidenshogun", 3), ("nahida", 5), ("chongyun", 5), ("diona", 5),
    ("mona", 3), ("mika", 5), ("razor", 3),
];

/// The constellations differ by the level of a talent alone.
pub fn level_only(key: &str, a: i64, b: i64) -> bool {
    let (low, high) = (a.min(b), a.max(b));
    low == high || (low + 1 == high && matches!(high, 3 | 5) && !LEVELS.contains(&(key, high)))
}

/// Every difference between two builds of one team is marked. Stats are not looked at.
fn marked(m: &Measure, old: &str, new: &str) -> Result<bool, String> {
    let (a, b) = (m.fight(old).map_err(|e| e.to_string())?, m.fight(new).map_err(|e| e.to_string())?);
    let steady = |k: &str| WEAPONS.contains(&k);
    Ok(a.sim.chars.len() == b.sim.chars.len()
        && a.sim.chars.iter().zip(&b.sim.chars).all(|(x, y)| {
            let weapon = (&x.weapon.key, x.weapon.refine) == (&y.weapon.key, y.weapon.refine) || steady(&x.weapon.key) && steady(&y.weapon.key);
            x.key == y.key && x.sets == y.sets && weapon && level_only(&x.key, x.cons, y.cons)
        }))
}

/// A few fights with chance, frame by frame: who is on the field, energy, cooldowns, charges, stamina, rounds. Equal
/// numbers mean the same course; the damage is not in them.
pub fn course(src: &str) -> Result<u64, String> {
    let m = Measure::new(30000, 6).energy(480, 720, 4, SEARCH_SEED);
    let mut h = DefaultHasher::new();
    for mut f in m.roots(&m.fight(src).map_err(|e| e.to_string())?) {
        while f.to_boundary().map_err(|e| e.to_string())? == Step::Frame && f.sim.f < m.d {
            f.frame().map_err(|e| e.to_string())?;
            (f.sim.player.active, f.sim.player.stam.to_bits(), f.sim.rotations.closed.len()).hash(&mut h);
            for c in 0..f.sim.chars.len() {
                f.sim.chars[c].energy.to_bits().hash(&mut h);
                for a in [Action::Skill, Action::Burst] {
                    (f.sim.char_cooldown(c, a), f.sim.char_charges(c, a)).hash(&mut h);
                }
            }
        }
        f.sim.f.hash(&mut h);
    }
    Ok(h.finish())
}

/// The swap from `old` to `new` leaves the best rotation as it was. Both are configs with the same rotation.
///
/// The mark says that the item has nothing a new rotation could use, the course that this team does not turn its numbers
/// into something more: Bennett C2 has more energy recharge at low HP, so there even the healing of another counts.
pub fn steady(old: &str, new: &str) -> Result<bool, String> {
    Ok(marked(&Measure::new(30000, 6), old, new)? && course(old)? == course(new)?)
}

/// The build of one config with the rotation of another.
pub fn with_rotation(build: &str, rotation: &str) -> Option<String> {
    let at = |s: &str| s.lines().scan(0, |p, l| Some((std::mem::replace(p, *p + l.len() + 1), l))).find(|(_, l)| l.starts_with("active ")).map(|x| x.0);
    Some(format!("{}{}", &build[..at(build)?], &rotation[at(rotation)?..]))
}

/// If a short search gains more than this, %, the swap broke the known rotations.
const BROKEN: f64 = 5.0;

/// How the rotation after a swap was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// The swap cannot change it.
    Kept,
    /// The best of the known ones, the old one included.
    Known,
    /// A short search from them found a better one.
    Found,
}

/// The rotation for the build `new`, which was `old` before the swap: a config and how it was found.
///
/// `known`: configs with other rotations of the team. `secs`: how long to search, 0 is not at all. When the swap broke
/// the known rotations, a second search of the same length starts from nothing.
pub fn suit(old: &str, new: &str, known: &[String], secs: f64, threads: usize) -> Result<(String, How), String> {
    another(old, new, known, secs, threads, false)
}

/// [`suit`] where the enemy has as much HP as the team deals ([`hp`]): no swap is steady while something in the team looks at that HP.
/// The search itself meets an enemy at full HP, and only the choice counts the HP: a search with it found nothing better
/// (docs/search/enemy-hp.md).
pub fn suit_own_hp(old: &str, new: &str, known: &[String], secs: f64, threads: usize) -> Result<(String, How), String> {
    another(old, new, known, secs, threads, true)
}

fn another(old: &str, new: &str, known: &[String], secs: f64, threads: usize, own_hp: bool) -> Result<(String, How), String> {
    let own = with_rotation(new, old).ok_or("no rotation in the config")?;
    let full = Measure::new(30000, 6).energy(480, 720, 100, SEARCH_SEED);
    let moves = own_hp && (hp::matters(&full, old)? || hp::matters(&full, &own)?);
    if !moves && steady(old, &own)? {
        return Ok((own, How::Kept));
    }
    let m = Measure { hp: if moves { Hp::Pool(f64::INFINITY) } else { Hp::Full }, ..full };
    let score = |t: &str| hp::stats(&m, t).map_err(|e| e.to_string());
    let mut best = (score(&own)?, own.clone());
    let others: Vec<String> = known.iter().filter_map(|k| with_rotation(new, k)).collect();
    for t in &others {
        let s = score(t)?;
        if s.mean > best.0.mean {
            best = (s, t.clone());
        }
    }
    if secs <= 0.0 {
        return Ok((best.1, How::Known));
    }
    let mut task = Task::new(new);
    task.ready = vec![best.1.clone()];
    task.ready.extend([own].into_iter().chain(others).filter(|t| *t != best.1 && !beam::lines(t).is_empty()));
    // on other rolls than the search and the choice above have seen
    let judge = m.check(300);
    let see = |t: &str| hp::stats(&judge, t).map_err(|e| e.to_string());
    let (mut text, mut how, mut now) = (best.1.clone(), How::Known, see(&best.1)?);
    for _ in 0..2 {
        let found = solve(&task, secs, 1, threads, false, &|_| {}, &|_| {})?.file;
        let s = see(&found)?;
        let (d, e) = s.versus(&now);
        if d > 2.0 * e {
            (text, how, now) = (found, How::Found, s);
        }
        // so much better: the swap broke the known ones, and what grows out of them is poor; look from nothing too
        if d < BROKEN || task.ready.is_empty() {
            break;
        }
        task.ready.clear();
    }
    Ok((text, how))
}
