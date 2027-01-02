//! What talents, levels and artifacts are worth in a team of the Base (docs/base.md, "Levels and artifacts"). The build of the
//! trials with one thing changed, played by the same measure; the stats are not fitted again.

use std::collections::BTreeMap;
use std::path::Path;

use pronoia::kqms::{FIXED, FLOWER, PLUME, SUBS, main_value};
use pronoia::search::measure::{Measure, SEARCH_SEED};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::count::measure;
use crate::data::Base;
use crate::model::{Character, Model};
use crate::rules::Energy;
use crate::trials::{Trials, check};

/// Talent levels compared with ten.
const TALENTS: [i64; 4] = [1, 6, 8, 9];
/// Levels compared with ninety, and their caps.
const LEVELS: [[i64; 2]; 4] = [[70, 80], [80, 90], [95, 95], [100, 100]];
/// Free rolls of casual, good and great artifacts: as on the page, and the middle one is what the Base wears.
const GEAR: [u8; 3] = [10, 20, 30];
/// Rolls placed at a time.
const STEP: u8 = 5;

/// One change for one character.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum What {
    /// One more average roll of a substat.
    Roll(String),
    /// Normal attack, skill or burst at a level.
    Talent(usize, i64),
    Level(i64),
    /// The level of the weapon.
    Arm(i64),
    /// So many free rolls, placed where they give the most.
    Gear(u8, [u8; 10]),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Raise {
    pub who: usize,
    pub what: What,
    /// Zero: the rotation cannot be played.
    pub mean: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Raises {
    pub team: String,
    pub rotation: String,
    pub characters: Vec<Character>,
    pub mean: f64,
    pub version: u32,
    pub rows: Vec<Raise>,
}

/// The artifacts as the sums they stand for, with these free rolls.
fn sums(h: &Character, free: &[u8; 10]) -> BTreeMap<String, f64> {
    let mut v: BTreeMap<String, f64> = BTreeMap::new();
    let mains = [&h.sands, &h.goblet, &h.circlet].map(|k| (k.as_str(), main_value(k)));
    let subs = SUBS.iter().zip(free).map(|((k, r), n)| (*k, r * (FIXED + n) as f64));
    for (k, n) in [FLOWER, PLUME].into_iter().chain(mains).chain(subs) {
        *v.entry(k.into()).or_default() += n;
    }
    v
}

/// The most rolls one substat can hold: two for every artifact without it at twenty in all, as in the Base, and more for more.
fn room(h: &Character, i: usize, all: u8) -> u8 {
    let k = SUBS[i].0;
    let places = ["hp", "atk", &h.sands, &h.goblet, &h.circlet].iter().filter(|m| **m != k).count() as f64;
    (2.0 * places * (all as f64 / 20.0).max(1.0)).round() as u8
}

/// Everything about the team of `t`.
pub fn run(b: &Base, t: &Trials) -> Result<Raises, String> {
    let r = b.rotations.iter().find(|r| r.id == t.rotation).ok_or("no rotation")?;
    let (k, quick, ours) = (measure(), Measure::new(measure().d, 6).energy(480, 720, 32, SEARCH_SEED), &t.characters);
    let play = |who: usize, f: &dyn Fn(&mut Character)| -> Result<String, String> {
        let mut m: Model = r.with(ours, Energy::Usual);
        f(&mut m.characters[who]);
        m.text()
    };
    let full = |text: &str| check(&k, text);
    let worn = |who: usize, free: &[u8; 10]| play(who, &|h| h.own = Some(sums(h, free)));
    let list: Vec<(usize, What)> = (0..ours.len()).flat_map(|i| {
        let rolls = SUBS.iter().filter(|s| !["hp", "atk", "def"].contains(&s.0)).map(|s| What::Roll(s.0.into()));
        let talents = (0..3).flat_map(|n| TALENTS.map(|l| What::Talent(n, l)));
        let levels = LEVELS.into_iter().map(|l| What::Level(l[0])).chain(LEVELS[..2].iter().map(|l| What::Arm(l[0])));
        rolls.chain(talents).chain(levels).map(move |w| (i, w)).collect::<Vec<_>>()
    }).collect();
    let cap = |l: i64| *LEVELS.iter().find(|x| x[0] == l).expect("a level");
    let mut rows = list.into_par_iter().map(|(who, what)| {
        let text = match &what {
            What::Roll(s) => {
                let mut free = ours[who].free;
                free[SUBS.iter().position(|x| x.0 == s).expect("a substat")] += 1;
                worn(who, &free)?
            }
            What::Talent(n, l) => play(who, &|h| h.talents[*n] = *l)?,
            What::Level(l) => play(who, &|h| h.level = cap(*l))?,
            What::Arm(l) => play(who, &|h| h.arm = cap(*l))?,
            What::Gear(..) => unreachable!("counted below"),
        };
        Ok(Raise { who, what, mean: full(&text)? })
    }).collect::<Result<Vec<_>, String>>()?;
    // five rolls at a time go where they add the most; recharge comes in jumps, so every amount is also tried with more of it first
    let er = SUBS.iter().position(|x| x.0 == "er").expect("recharge");
    let gear = (0..ours.len()).into_par_iter().map(|who| {
        let h = &ours[who];
        let mut found: Vec<[u8; 10]> = vec![];
        for first in [0, STEP, 2 * STEP] {
            let mut free = [0u8; 10];
            free[er] = first.min(room(h, er, 20));
            while free.iter().sum::<u8>() < *GEAR.last().expect("levels") {
                let all = (free.iter().sum::<u8>() / STEP + 1) * STEP;
                let tries: Vec<[u8; 10]> = (0..10).filter(|&i| free[i] < room(h, i, all)).map(|i| {
                    let mut x = free;
                    x[i] += (all - free.iter().sum::<u8>()).min(room(h, i, all) - free[i]);
                    x
                }).collect();
                let got = tries.into_par_iter().map(|x| Ok((quick.stats(&quick.fight(&worn(who, &x)?)?).mean, x))).collect::<Result<Vec<_>, String>>()?;
                let top = got.into_iter().max_by(|a, b| a.0.total_cmp(&b.0)).ok_or("no room")?;
                free = top.1;
                if GEAR.contains(&all) && !found.contains(&free) {
                    found.push(free);
                }
            }
        }
        let played = found.into_par_iter().map(|x| Ok((full(&worn(who, &x)?)?, x))).collect::<Result<Vec<_>, String>>()?;
        Ok(GEAR.iter().filter_map(|&n| {
            let (mean, free) = played.iter().filter(|x| x.1.iter().sum::<u8>() == n).max_by(|a, b| a.0.total_cmp(&b.0))?;
            Some(Raise { who, what: What::Gear(n, *free), mean: *mean })
        }).collect::<Vec<_>>())
    }).collect::<Result<Vec<_>, String>>()?;
    rows.extend(gear.concat());
    Ok(Raises { team: t.team.clone(), rotation: t.rotation.clone(), characters: ours.clone(), mean: t.mean, version: ananke::VERSION, rows })
}

pub fn read(p: &Path) -> Result<Vec<Raises>, String> {
    let t = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
    serde_json::from_str(&t).map_err(|e| format!("{}: {e}", p.display()))
}

/// A line for every change.
pub fn write(v: &[Raises], p: &Path) -> Result<(), String> {
    let one = |t: &Raises| -> Result<String, serde_json::Error> {
        let rows = t.rows.iter().map(serde_json::to_string).collect::<Result<Vec<_>, _>>()?;
        let head = serde_json::to_string(&Raises { rows: vec![], ..t.clone() })?;
        Ok(format!("{}[\n{}\n]}}", head.strip_suffix("[]}").expect("the last field"), rows.join(",\n")))
    };
    let all = v.iter().map(one).collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
    std::fs::write(p, format!("[\n{}\n]\n", all.join(",\n"))).map_err(|e| format!("{}: {e}", p.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Good artifacts are what the Base wears, so nothing found there may be much better; more rolls and levels give more.
    #[test]
    fn the_raises_are_whole() {
        let root = |f: &str| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base").join(f);
        let (all, b) = (read(&root("raises.json")).unwrap(), Base::read(&root("base.json")).unwrap());
        for p in &all {
            assert!(b.rotations.iter().any(|r| r.id == p.rotation && r.team == p.team), "{}: a rotation the Base does not have", p.team);
            for who in 0..p.characters.len() {
                let gear: Vec<f64> = GEAR.iter().filter_map(|n| p.rows.iter().find(|x| x.who == who && matches!(x.what, What::Gear(m, _) if m == *n))).map(|x| x.mean).collect();
                assert!(gear.len() == GEAR.len() && gear[0] < gear[2] && (gear[1] / p.mean - 1.0).abs() < 0.05, "{}, {}: {gear:?}", p.team, p.characters[who].key);
            }
        }
    }

    /// The sums stand for the same artifacts as the usual lines.
    #[test]
    fn sums_change_nothing() {
        let root = |f: &str| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base").join(f);
        let (p, b) = (read(&root("raises.json")).unwrap().into_iter().find(|p| p.team == "durin-nicole-prune-varka").unwrap(), Base::read(&root("base.json")).unwrap());
        let mut m = b.rotations.iter().find(|r| r.id == p.rotation).unwrap().with(&p.characters, Energy::Usual);
        m.characters.iter_mut().for_each(|h| h.own = Some(sums(h, &h.free)));
        let now = check(&measure(), &m.text().unwrap()).unwrap();
        assert!((now / p.mean - 1.0).abs() < 0.01, "{now} {}", p.mean);
    }
}
