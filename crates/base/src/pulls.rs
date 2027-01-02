//! What to pull for: the best use of one to six five-star copies in a team of the Base, constellations and weapons together
//! (docs/base.md, "Pulls"). They start from the same build as the trials and stand apart from the calculations, as the trials do.

use std::path::Path;

use pronoia::build::TeamConfig;
use pronoia::search::fit::{Scorer, climb};
use pronoia::search::measure::{Measure, SEARCH_SEED};
use pronoia::search::steady::{How, suit};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::catalog::CATALOG;
use crate::count::measure;
use crate::data::{Base, Rotation};
use crate::model::{Character, Model};
use crate::rules::Energy;
use crate::trials::{Stand, Trials, check, stand, usual_params};

/// Five-star copies to spend.
pub const COPIES: usize = 6;
/// Sets played together for each number of copies.
const ASK: usize = 3;
/// Sets kept for each number of copies while they are put together from separate gains.
const WIDE: usize = 12;

/// How much better another rotation has to be to be shown in place of the usual one.
const WORTH: f64 = 1.01;

/// One purchase: a constellation with all before it, or a weapon.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Buy {
    /// The place of the character in the rotation of the trials.
    pub who: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cons: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weapon: Option<(String, i64)>,
}

/// Purchases together.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Set {
    pub copies: usize,
    pub list: Vec<Buy>,
    pub mean: f64,
    /// The stats of every character, fitted again, by their places in the rotation of the trials.
    pub stats: Vec<Stand>,
    /// Another rotation is better with them: the order of its characters and its rounds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other: Option<(Vec<String>, Vec<String>)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pulls {
    pub team: String,
    pub rotation: String,
    pub characters: Vec<Character>,
    pub mean: f64,
    pub version: u32,
    /// Constellations the engine does not have yet: the place and the number.
    pub lacking: Vec<(usize, i64)>,
    /// Every constellation alone and the best sets of every number of copies, the best first.
    pub sets: Vec<Set>,
}

fn rare(key: &str) -> bool {
    CATALOG.weapons.get(key).is_some_and(|w| w.rarity == 5)
}

/// The build with the purchases.
pub fn with(characters: &[Character], list: &[Buy]) -> Vec<Character> {
    let mut v = characters.to_vec();
    for b in list {
        let h = &mut v[b.who];
        if let Some(c) = b.cons {
            h.cons = c;
        }
        if let Some((k, r)) = &b.weapon {
            (h.weapon, h.refine, h.params) = (k.clone(), *r, usual_params(k));
        }
    }
    v
}

/// How many copies a purchase takes; none if the team has as much already.
fn copies(characters: &[Character], b: &Buy) -> Option<usize> {
    let h = &characters[b.who];
    let n = match (b.cons, &b.weapon) {
        (Some(c), _) => c - h.cons,
        (_, Some((k, r))) => r - if h.weapon == *k { h.refine } else { 0 },
        _ => 0,
    };
    usize::try_from(n).ok().filter(|n| *n > 0)
}

/// The team in the order of another rotation.
fn placed(v: &[Character], order: &[String]) -> Option<Vec<Character>> {
    order.iter().map(|k| v.iter().find(|h| h.key == *k).cloned()).collect()
}

struct Desk<'a> {
    k: Measure,
    fit: Measure,
    own: &'a Rotation,
    /// All known rotations of the team, its own first.
    known: Vec<&'a Rotation>,
}

impl Desk<'_> {
    /// The stats fitted to the build and the rotation of `m`.
    fn fitted(&self, m: Model) -> Result<(f64, Model), String> {
        let text = m.text()?;
        let was = check(&self.k, &text)?;
        let (team, mut arts) = TeamConfig::parse(&text)?;
        if climb(&Scorer::new(&self.fit, &team, &arts)?, &mut arts, &vec![None; m.characters.len()], &mut |_, _, _| {}).is_finite() {
            let now = team.text(&arts);
            // a fit to the rolls of the search may harm on the others
            let mean = check(&self.k, &now)?;
            if mean > was {
                return Ok((mean, Model { characters: Model::parse(&now)?.characters, ..m }));
            }
        }
        Ok((was, m))
    }

    /// The best of the known rotations for a build, with the stats fitted to it.
    fn best(&self, v: &[Character]) -> Result<(f64, Model), String> {
        let first = self.fitted(self.own.with(v, Energy::Usual))?;
        let mut top: Option<(f64, Model)> = None;
        for r in &self.known[1..] {
            let Some(v) = placed(&first.1.characters, &r.order) else { continue };
            let m = r.with(&v, Energy::Usual);
            let mean = check(&self.k, &m.text()?)?;
            if mean > top.as_ref().map_or(first.0 * WORTH, |t| t.0) {
                top = Some((mean, m));
            }
        }
        match top {
            Some((_, m)) => self.fitted(m),
            None => Ok(first),
        }
    }

    /// Look for a rotation that suits the build better than the known ones.
    fn search(&self, old: &[Character], now: (f64, Model), secs: f64) -> Result<(f64, Model), String> {
        let m = &now.1;
        let order: Vec<String> = m.characters.iter().map(|h| h.key.clone()).collect();
        let mut was = placed(old, &order).ok_or("another team")?;
        // the stats are the same in both, so that only the purchases tell them apart
        was.iter_mut().zip(&m.characters).for_each(|(h, n)| (h.sands, h.goblet, h.circlet, h.free) = stand(n));
        let old = Model { characters: was, ..m.clone() }.text()?;
        let known: Vec<String> = self.known.iter().filter(|r| r.order == order).map(|r| r.with(&m.characters, Energy::Usual).text()).collect::<Result<_, _>>()?;
        let (text, how) = suit(&old, &m.text()?, &known, secs, rayon::current_num_threads())?;
        if how == How::Kept {
            return Ok(now);
        }
        let found = self.fitted(Model::parse(&text)?)?;
        Ok(if found.0 > now.0 * WORTH { found } else { now })
    }

    fn set(&self, list: Vec<Buy>, copies: usize, (mean, m): (f64, Model)) -> Result<Set, String> {
        let other = m.rounds != self.own.rounds || m.characters.iter().zip(&self.own.order).any(|(h, k)| h.key != *k);
        let stats = placed(&m.characters, &self.own.order).ok_or("another team")?.iter().map(stand).collect();
        Ok(Set { copies, list, mean, stats, other: other.then(|| (m.characters.iter().map(|h| h.key.clone()).collect(), m.rounds)) })
    }
}

/// What ananke lacks it refuses at once or panics about in the middle of a fight; both become an error.
fn refused<T>(f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|e| match e.downcast_ref::<String>().map(String::as_str).or(e.downcast_ref::<&str>().copied()) {
        Some(s) if s.contains("not implemented") => Err(s.into()),
        _ => std::panic::resume_unwind(e),
    })
}

/// The pulls of the team of `t`; `secs` is how long to look for a rotation for the best set of each number of copies.
pub fn run(b: &Base, t: &Trials, secs: f64) -> Result<Pulls, String> {
    let own = b.rotations.iter().find(|r| r.id == t.rotation).ok_or("no rotation")?;
    let known = [own].into_iter().chain(b.rotations.iter().filter(|r| r.team == t.team && r.id != own.id)).collect();
    let d = Desk { k: measure(), fit: Measure::new(measure().d, 6).energy(480, 720, 32, SEARCH_SEED), own, known };
    let ours = &t.characters;
    let five = |h: &Character| CATALOG.characters.get(&h.key).is_some_and(|x| x.rarity == 5);
    let asked: Vec<(usize, i64)> = (0..ours.len()).filter(|&i| five(&ours[i])).flat_map(|i| (ours[i].cons + 1..=6).map(move |c| (i, c))).collect();
    let played: Vec<Option<Set>> = asked.par_iter().map(|&(who, c)| {
        let list = vec![Buy { who, cons: Some(c), weapon: None }];
        match refused(|| d.best(&with(ours, &list))).and_then(|f| d.set(list, (c - ours[who].cons) as usize, f)) {
            Err(e) if e.contains("not implemented") => Ok(None),
            x => x.map(Some),
        }
    }).collect::<Result<_, String>>()?;
    let lacking = asked.iter().zip(&played).filter(|x| x.1.is_none()).map(|x| *x.0).collect();
    let alone: Vec<Set> = played.into_iter().flatten().filter(|s| s.mean > 0.0).collect();
    let weapons = t.weapons.iter().filter(|w| w.mean > 0.0 && rare(&w.key)).filter_map(|w| {
        let b = Buy { who: w.who, cons: None, weapon: Some((w.key.clone(), w.refine)) };
        Some((w.who, copies(ours, &b)?, b, w.other.as_ref().map_or(w.mean, |o| o.1)))
    });
    // at most one step up of each kind for a character; the product of the separate gains tells which sets are worth playing
    let all: Vec<(bool, usize, Buy, f64)> = weapons.map(|(_, n, b, m)| (true, n, b, m)).chain(alone.iter().map(|s| (false, s.copies, s.list[0].clone(), s.mean))).filter(|x| x.3 > t.mean).collect();
    let mut sets: Vec<(usize, Vec<Buy>, f64)> = vec![(0, vec![], 0.0)];
    for (who, arm) in (0..ours.len()).flat_map(|i| [(i, false), (i, true)]) {
        let mut next = sets.clone();
        for s in &sets {
            for (_, n, b, mean) in all.iter().filter(|x| x.0 == arm && x.2.who == who && s.0 + x.1 <= COPIES) {
                next.push((s.0 + n, s.1.iter().cloned().chain([b.clone()]).collect(), s.2 + (mean / t.mean).ln()));
            }
        }
        sets = (0..=COPIES).flat_map(|n| {
            let mut v: Vec<_> = next.iter().filter(|s| s.0 == n).cloned().collect();
            v.sort_by(|a, b| b.2.total_cmp(&a.2));
            v.truncate(WIDE);
            v
        }).collect();
    }
    let chosen: Vec<_> = (1..=COPIES).flat_map(|n| sets.iter().filter(move |s| s.0 == n).take(ASK)).collect();
    let found = chosen.par_iter().map(|s| d.best(&with(ours, &s.1))).collect::<Result<Vec<_>, String>>()?;
    let mut out = alone;
    for n in 1..=COPIES {
        let mut v: Vec<_> = chosen.iter().zip(&found).filter(|x| x.0.0 == n).collect();
        v.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
        for (i, (s, f)) in v.into_iter().enumerate() {
            let f = if i == 0 && secs > 0.0 { d.search(ours, f.clone(), secs)? } else { f.clone() };
            if f.0 > 0.0 {
                let set = d.set(s.1.clone(), n, f)?;
                out.retain(|x| x.list != set.list);
                out.push(set);
            }
        }
    }
    out.sort_by(|a, b| a.copies.cmp(&b.copies).then(b.mean.total_cmp(&a.mean)));
    Ok(Pulls { team: t.team.clone(), rotation: t.rotation.clone(), characters: ours.clone(), mean: t.mean, version: ananke::VERSION, lacking, sets: out })
}

pub fn read(p: &Path) -> Result<Vec<Pulls>, String> {
    let t = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
    serde_json::from_str(&t).map_err(|e| format!("{}: {e}", p.display()))
}

/// A line for every set.
pub fn write(v: &[Pulls], p: &Path) -> Result<(), String> {
    let one = |t: &Pulls| -> Result<String, serde_json::Error> {
        let rows = t.sets.iter().map(serde_json::to_string).collect::<Result<Vec<_>, _>>()?;
        let head = serde_json::to_string(&Pulls { sets: vec![], ..t.clone() })?;
        Ok(format!("{}[\n{}\n]}}", head.strip_suffix("[]}").expect("the last field"), rows.join(",\n")))
    };
    let all = v.iter().map(one).collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
    std::fs::write(p, format!("[\n{}\n]\n", all.join(",\n"))).map_err(|e| format!("{}: {e}", p.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trials;

    fn root(f: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base").join(f)
    }

    /// The pulls of a team are around the build of its trials; the file is counted again with `base pulls -new`.
    #[test]
    fn the_pulls_belong_to_the_trials() {
        let (all, trials) = (read(&root("pulls.json")).unwrap(), trials::read(&root("trials.json")).unwrap());
        for p in &all {
            let t = trials.iter().find(|t| t.team == p.team).unwrap_or_else(|| panic!("{}: no trials", p.team));
            assert_eq!((&p.rotation, &p.characters), (&t.rotation, &t.characters), "{}", p.team);
            assert!(p.sets.iter().all(|s| s.mean > 0.0 && s.stats.len() == p.characters.len() && (1..=COPIES).contains(&s.copies)), "{}", p.team);
            assert!(p.sets.iter().all(|s| s.list.iter().map(|b| copies(&p.characters, b)).sum::<Option<usize>>() == Some(s.copies)), "{}: wrong number of copies", p.team);
        }
    }

    /// Stored sets can be played again, in the usual rotation and in another one.
    #[test]
    fn a_set_repeats() {
        let (b, all) = (Base::read(&root("base.json")).unwrap(), read(&root("pulls.json")).unwrap());
        let p = all.iter().find(|p| p.team == "durin-nicole-prune-varka").unwrap();
        let r = b.rotations.iter().find(|r| r.id == p.rotation).unwrap();
        for other in [false, true] {
            let s = p.sets.iter().rfind(|s| s.other.is_some() == other).unwrap();
            let mut v = with(&p.characters, &s.list);
            v.iter_mut().zip(&s.stats).for_each(|(h, s)| (h.sands, h.goblet, h.circlet, h.free) = s.clone());
            let mut m = r.with(&v, Energy::Usual);
            if let Some((order, rounds)) = &s.other {
                (m.characters, m.rounds) = (placed(&v, order).unwrap(), rounds.clone());
            }
            let now = check(&measure(), &m.text().unwrap()).unwrap();
            assert!((now / s.mean - 1.0).abs() < 0.01, "{now} {}", s.mean);
        }
    }
}
