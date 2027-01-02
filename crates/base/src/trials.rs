//! What a team would do with things outside the conditions of the Base: any weapon, and other main stats (docs/base.md, "Trials").
//! They stand apart from the calculations, so that the DPS of a team stays that of available gear. They are counted around the best
//! build of the team at the baseline, with usual energy, by the same measure.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use ananke::sim::equip;
use pronoia::build::{Art, TeamConfig};
use pronoia::gear;
use pronoia::kqms::{CIRCLET, GOBLET, SANDS};
use pronoia::search::fit::{Scorer, climb, climb_among};
use pronoia::search::measure::{Measure, SEARCH_SEED, Stats};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::catalog::CATALOG;
use crate::count::{ROLLS, measure};
use crate::data::{Base, Calc, Rotation};
use crate::model::{Character, Model};
use crate::rules::Energy;

/// Main stats of the sands, the goblet and the circlet, and the free rolls.
pub type Stand = (String, String, String, [u8; 10]);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Arm {
    /// The place of the character in the rotation.
    pub who: usize,
    pub key: String,
    pub refine: i64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<String, i64>,
    /// Zero: the rotation cannot be played with it.
    pub mean: f64,
    /// The stats of every character, fitted again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stats: Vec<Stand>,
    /// Only the stats of the character were fitted, the teammates kept theirs: a slow team, and not one of its best weapons.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub alone: bool,
    /// Another known rotation of the team that does more with this build, and its DPS.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other: Option<(String, f64)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Main {
    pub who: usize,
    pub mean: f64,
    /// Of this character; the others keep theirs.
    pub stats: Stand,
}

/// The trials of one team.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Trials {
    pub team: String,
    pub rotation: String,
    /// The build everything is compared with, and its DPS by the same version.
    pub characters: Vec<Character>,
    pub mean: f64,
    pub engine: String,
    pub version: u32,
    /// The other rotations of the team the weapons were played with.
    #[serde(default)]
    pub played: Vec<String>,
    pub weapons: Vec<Arm>,
    pub mains: Vec<Main>,
}

/// Special conditions a weapon is played with everywhere in the project.
pub fn usual_params(key: &str) -> BTreeMap<String, i64> {
    match key {
        "serpentspine" => [("stacks".to_string(), 5)].into(),
        // the leaf that carries the passive is picked up a second after it drops
        "forestregalia" | "moonpiercer" | "sapwoodblade" => [("pickup_delay".to_string(), 60)].into(),
        _ => Default::default(),
    }
}

/// Refinements worth showing: a five-star weapon at R1 and R5, a four-star one too, a simpler one at R5.
fn refines(key: &str) -> &'static [i64] {
    match CATALOG.weapons.get(key).map_or(0, |w| w.rarity) {
        4 | 5 => &[1, 5],
        3 => &[5],
        _ => &[],
    }
}

/// Every weapon of the class of `c` that the Base does not count itself.
pub fn arms(characters: &[Character], c: usize) -> Vec<(&'static str, i64)> {
    let class = |k: &str| equip::weapon_class(k);
    let single = |k: &str| gear::WEAPONS.iter().any(|w| w.0 == k && w.2);
    let taken = |k: &str| single(k) && characters.iter().enumerate().any(|(i, h)| i != c && h.weapon == k);
    let h = &characters[c];
    equip::WEAPONS
        .into_iter()
        .filter(|k| class(k) == class(&h.weapon) && !taken(k))
        .flat_map(|k| refines(k).iter().map(move |r| (k, *r)))
        .filter(|&(k, r)| gear::refine(k) != Some(r) && (k, r) != (h.weapon.as_str(), h.refine))
        .collect()
}

pub(crate) fn stand(h: &Character) -> Stand {
    (h.sands.clone(), h.goblet.clone(), h.circlet.clone(), h.free)
}

fn stand_of(a: &Art) -> Stand {
    (SANDS[a.sands as usize].into(), GOBLET[a.goblet as usize].into(), CIRCLET[a.circlet as usize].into(), a.free)
}

/// The check by the measure of the Base; zero: the rotation cannot be played.
pub(crate) fn check(k: &Measure, text: &str) -> Result<f64, String> {
    if k.crowded(text)? {
        return Ok(0.0);
    }
    let s: Stats = k.stats(&k.fight(text)?);
    Ok(if s.mean.is_finite() && 2 * s.whole as u32 >= ROLLS { s.mean } else { 0.0 })
}

/// How far below the best a main stat may be alone to be tried together with others.
const NEAR: f64 = 0.1;
/// How many builds with other main stats are kept for a character.
const KEEP: usize = 8;

/// The build every trial starts from.
pub fn start<'a>(b: &'a Base, team: &str) -> Option<&'a Calc> {
    let of = |c: &&Calc| c.energy == Energy::Usual && c.level.is_empty() && c.plays() && c.current() && b.rotations.iter().any(|r| r.id == c.rotation && r.team == team);
    b.calcs.iter().filter(of).max_by(|x, y| x.mean.total_cmp(&y.mean))
}

/// In a short count: for how many weapons of a character the whole team is fitted, and how far below the middle one a weapon has to be
/// for its fight to look broken.
const BEST: usize = 10;
const BROKEN: f64 = 0.12;

/// All trials of a team. `short` is for teams whose fights depend on their stats all the time, such as those on HP: a fit of the whole
/// team takes ten seconds there instead of one.
pub fn run(b: &Base, team: &str, short: bool) -> Result<Trials, String> {
    let best = start(b, team).ok_or(format!("{team}: no calculation to start from"))?;
    let r = b.rotations.iter().find(|r| r.id == best.rotation).ok_or("no rotation")?;
    let (k, fit) = (measure(), Measure::new(measure().d, 6).energy(480, 720, 32, SEARCH_SEED));
    let with = |characters: &[Character]| -> Result<String, String> { r.with(characters, Energy::Usual).text() };
    let text = with(&best.characters)?;
    let (mean, ours) = (check(&k, &text)?, &best.characters);
    // one weapon at different refinements: the stats of the first are where the next begins
    let mut list: Vec<(usize, &str, Vec<i64>)> = vec![];
    for (c, key, refine) in (0..ours.len()).flat_map(|c| arms(ours, c).into_iter().map(move |(k, r)| (c, k, r))) {
        match list.last_mut() {
            Some(x) if (x.0, x.1) == (c, key) => x.2.push(refine),
            _ => list.push((c, key, vec![refine])),
        }
    }
    let one = |who: usize, key: &str, refines: &[i64], from: &[Character], alone: bool| -> Result<Vec<Arm>, String> {
        let mut v = from.to_vec();
        refines.iter().map(|&refine| {
            (v[who].weapon, v[who].refine, v[who].params) = (key.into(), refine, usual_params(key));
            let text = with(&v)?;
            let was = check(&k, &text)?;
            let (mut team, mut arts) = TeamConfig::parse(&text)?;
            if alone {
                (0..v.len()).filter(|i| *i != who).for_each(|i| team.fixed[i] = Some("kept".into()));
            }
            let found = climb(&Scorer::new(&fit, &team, &arts)?, &mut arts, &vec![None; v.len()], &mut |_, _, _| {});
            let mut mean = was;
            if found.is_finite() {
                let now = team.text(&arts);
                // a fit to the rolls of the search may harm on the others
                let m = check(&k, &now)?;
                if m > was {
                    (mean, v) = (m, Model::parse(&now)?.characters);
                }
            }
            Ok(Arm { who, key: key.into(), refine, params: usual_params(key), mean, stats: if mean > 0.0 { v.iter().map(stand).collect() } else { vec![] }, alone, other: None })
        }).collect()
    };
    let t = std::time::Instant::now();
    let mut weapons = list.into_par_iter().map(|(who, key, refines)| one(who, key, &refines, ours, short)).collect::<Result<Vec<_>, String>>()?.concat();
    if short {
        // the whole team is fitted where it matters: for the best, and where the rotation seems to have lost its energy
        let again: Vec<usize> = (0..ours.len()).flat_map(|c| {
            let mut v: Vec<usize> = (0..weapons.len()).filter(|&i| weapons[i].who == c).collect();
            v.sort_by(|&a, &b| weapons[b].mean.total_cmp(&weapons[a].mean));
            let middle = v.get(v.len() / 2).map_or(0.0, |&i| weapons[i].mean);
            v.iter().enumerate().filter(|&(n, &i)| n < BEST || weapons[i].mean < middle * (1.0 - BROKEN)).map(|x| *x.1).collect::<Vec<_>>()
        }).collect();
        eprintln!("  {team}: {} of {} for the whole team, {:.0} s", again.len(), weapons.len(), t.elapsed().as_secs_f64());
        let found = again.par_iter().map(|&i| {
            let w = &weapons[i];
            let mut from = ours.clone();
            from.iter_mut().zip(&w.stats).for_each(|(h, s)| (h.sands, h.goblet, h.circlet, h.free) = s.clone());
            Ok(one(w.who, &w.key, &[w.refine], &from, false)?.remove(0))
        }).collect::<Result<Vec<_>, String>>()?;
        again.into_iter().zip(found).for_each(|(i, w)| weapons[i] = w);
    }
    let mains = (0..ours.len()).into_par_iter().map(|c| mains(&k, &fit, &text, c, mean)).collect::<Result<Vec<_>, String>>()?.concat();
    Ok(Trials { team: team.into(), rotation: r.id.clone(), characters: ours.clone(), mean, engine: best.engine.clone(), version: ananke::VERSION, played: vec![], weapons, mains })
}

/// The rotations of the team besides the one its trials are for.
pub fn others(b: &Base, t: &Trials) -> Vec<String> {
    b.rotations.iter().filter(|r| r.team == t.team && r.id != t.rotation).map(|r| r.id.clone()).collect()
}

/// How far behind on a few rolls a rotation is left out.
const BEHIND: f64 = 0.04;

/// Play every weapon with the other rotations of the team: a weapon can make another one the better. The stats stay as they were
/// fitted, so these numbers are a lower bound.
pub fn replay(b: &Base, t: &mut Trials) -> Result<(), String> {
    let (k, quick) = (measure(), Measure::new(measure().d, 6).energy(480, 720, 32, SEARCH_SEED));
    t.played = others(b, t);
    let list: Vec<&Rotation> = b.rotations.iter().filter(|r| t.played.contains(&r.id)).collect();
    let ours = &t.characters;
    t.weapons.par_iter_mut().try_for_each(|w| -> Result<(), String> {
        w.other = None;
        let mut v = ours.clone();
        (v[w.who].weapon, v[w.who].refine, v[w.who].params) = (w.key.clone(), w.refine, w.params.clone());
        v.iter_mut().zip(&w.stats).for_each(|(h, s)| (h.sands, h.goblet, h.circlet, h.free) = s.clone());
        for r in &list {
            // the places differ from rotation to rotation; another twin of the Traveler is another character
            let Some(v) = r.order.iter().map(|k| v.iter().find(|h| h.key == *k).cloned()).collect::<Option<Vec<_>>>() else { continue };
            let text = r.with(&v, Energy::Usual).text()?;
            // most are far behind, and a few rolls are enough to see it
            if quick.stats(&quick.fight(&text)?).mean < w.mean * (1.0 - BEHIND) {
                continue;
            }
            let mean = check(&k, &text)?;
            if mean > w.other.as_ref().map_or(w.mean, |o| o.1) {
                w.other = Some((r.id.clone(), mean));
            }
        }
        Ok(())
    })
}

/// The best builds of character `c` with other main stats, the teammates as they are.
fn mains(k: &Measure, fit: &Measure, text: &str, c: usize, mean: f64) -> Result<Vec<Main>, String> {
    let (mut team, arts) = TeamConfig::parse(text)?;
    // the order of the characters in the lines of stats is that of the config
    (0..arts.len()).filter(|i| *i != c).for_each(|i| team.fixed[i] = Some("kept".into()));
    let s = Scorer::new(fit, &team, &arts)?;
    let own = arts[c];
    let now = (own.sands, own.goblet, own.circlet);
    let fitted = |(sands, goblet, circlet): (u8, u8, u8)| -> (f64, Art) {
        let same = |a: &Art| (a.sands, a.goblet, a.circlet) == (sands, goblet, circlet);
        let mut from = own;
        // main stats change one at a time, and the extra rolls go where there is room
        for f in [|a: &mut Art, x: (u8, u8, u8)| a.sands = x.0, |a: &mut Art, x: (u8, u8, u8)| a.goblet = x.1, |a: &mut Art, x: (u8, u8, u8)| a.circlet = x.2] {
            f(&mut from, (sands, goblet, circlet));
            from = roomy(from);
        }
        let mut v = arts.clone();
        v[c] = from;
        (climb_among(&s, &mut v, &|who, a| who == c && same(a)), v[c])
    };
    let singles: Vec<(u8, u8, u8)> = (0..SANDS.len() as u8).map(|x| (x, now.1, now.2)).chain((0..GOBLET.len() as u8).map(|x| (now.0, x, now.2))).chain((0..CIRCLET.len() as u8).map(|x| (now.0, now.1, x))).collect();
    let one: Vec<_> = singles.iter().map(|&x| (x, fitted(x).0)).collect();
    let top = one.iter().map(|x| x.1).fold(f64::NEG_INFINITY, f64::max);
    let near = |f: fn((u8, u8, u8)) -> (u8, (u8, u8))| -> Vec<u8> {
        let mut v: Vec<(f64, u8)> = one.iter().filter(|(x, m)| f(*x).1 == f(now).1 && *m >= top * (1.0 - NEAR)).map(|(x, m)| (*m, f(*x).0)).collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        v.dedup_by_key(|x| x.1);
        v.into_iter().take(3).map(|x| x.1).collect()
    };
    let (a, b, d) = (near(|x| (x.0, (x.1, x.2))), near(|x| (x.1, (x.0, x.2))), near(|x| (x.2, (x.0, x.1))));
    let mut seen = HashSet::from([now]);
    let mut list: Vec<(f64, Art)> = a.iter().flat_map(|&x| b.iter().map(move |&y| (x, y))).flat_map(|(x, y)| d.iter().map(move |&z| (x, y, z))).chain(singles).filter(|x| seen.insert(*x)).collect::<Vec<_>>().into_iter().map(fitted).filter(|x| x.0.is_finite()).collect();
    list.sort_by(|a, b| b.0.total_cmp(&a.0));
    list.truncate(KEEP);
    let mut out = list.into_iter().map(|(_, a)| {
        let mut v = arts.clone();
        v[c] = a;
        Ok(Main { who: c, mean: check(k, &team.text(&v))?, stats: stand_of(&a) })
    }).collect::<Result<Vec<_>, String>>()?;
    out.push(Main { who: c, mean, stats: stand_of(&own) });
    out.retain(|x| x.mean > 0.0);
    out.sort_by(|a, b| b.mean.total_cmp(&a.mean));
    Ok(out)
}

/// The rolls above the limit go to the stats with the most rolls that have room.
fn roomy(mut a: Art) -> Art {
    let mut extra = 0;
    for i in 0..10 {
        let over = a.free[i].saturating_sub(a.cap(i));
        a.free[i] -= over;
        extra += over;
    }
    while extra > 0 {
        let j = (0..10).filter(|&j| a.free[j] < a.cap(j)).max_by_key(|&j| a.free[j]).expect("room");
        a.free[j] += 1;
        extra -= 1;
    }
    a
}

/// The file of all trials, a line for each of them.
pub fn read(p: &Path) -> Result<Vec<Trials>, String> {
    let t = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
    serde_json::from_str(&t).map_err(|e| format!("{}: {e}", p.display()))
}

pub fn write(v: &[Trials], p: &Path) -> Result<(), String> {
    let one = |t: &Trials| -> Result<String, serde_json::Error> {
        let rows = |v: Vec<String>| v.join(",\n");
        let w = t.weapons.iter().map(serde_json::to_string).collect::<Result<_, _>>()?;
        let m = t.mains.iter().map(serde_json::to_string).collect::<Result<_, _>>()?;
        let head = serde_json::to_string(&Trials { weapons: vec![], mains: vec![], ..t.clone() })?;
        let head = head.strip_suffix("\"weapons\":[],\"mains\":[]}").expect("the last fields").to_string();
        Ok(format!("{head}\"weapons\":[\n{}\n],\"mains\":[\n{}\n]}}", rows(w), rows(m)))
    };
    let all = v.iter().map(one).collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
    std::fs::write(p, format!("[\n{}\n]\n", all.join(",\n"))).map_err(|e| format!("{}: {e}", p.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(f: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base").join(f)
    }

    /// The trials of a team are around its present best build; the file is counted again with `base trials -new`.
    #[test]
    fn the_trials_belong_to_the_base() {
        let (b, all) = (Base::read(&root("base.json")).unwrap(), read(&root("trials.json")).unwrap());
        for t in &all {
            let team = t.team.as_str();
            let from = start(&b, team).unwrap();
            assert_eq!((&t.rotation, &t.characters), (&from.rotation, &from.characters), "{team}");
            assert_eq!(t.played, others(&b, t), "{team}: a rotation the weapons were not played with");
            // versions of the engine since then have moved the number by chance only (docs/base.md)
            assert!((t.mean / from.mean - 1.0).abs() < 0.01, "{team}: {} and {}", t.mean, from.mean);
            for (i, h) in t.characters.iter().enumerate() {
                assert!(t.weapons.iter().any(|w| w.who == i) && t.mains.iter().any(|m| m.who == i && m.stats == stand(h)), "{team}, {}", h.key);
            }
            assert!(t.weapons.iter().all(|w| gear::refine(&w.key) != Some(w.refine)), "{team}: a weapon the Base ranks itself");
        }
    }

    /// A stored trial can be played again.
    #[test]
    fn a_trial_repeats() {
        let (b, all) = (Base::read(&root("base.json")).unwrap(), read(&root("trials.json")).unwrap());
        let t = all.iter().find(|t| t.team == "durin-nicole-prune-varka").unwrap();
        let r: &Rotation = b.rotations.iter().find(|r| r.id == t.rotation).unwrap();
        let w = t.weapons.iter().find(|w| w.key == "gestofthemightywolf" && w.refine == 1).unwrap();
        let mut v = t.characters.clone();
        (v[w.who].weapon, v[w.who].refine, v[w.who].params) = (w.key.clone(), w.refine, w.params.clone());
        v.iter_mut().zip(&w.stats).for_each(|(h, s)| (h.sands, h.goblet, h.circlet, h.free) = s.clone());
        let text = r.with(&v, Energy::Usual).text().unwrap();
        let now = check(&measure(), &text).unwrap();
        assert!((now / w.mean - 1.0).abs() < 0.01 && now > t.mean, "{now} {}", w.mean);
    }
}
