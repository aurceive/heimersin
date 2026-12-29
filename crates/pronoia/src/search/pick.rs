//! The best five artifacts of one character out of a real inventory, for a given rotation ([`super::journal`]).
//!
//! The formula of the rotation tells how much damage each stat is worth. By these prices the best sets of five are listed
//! exactly, and the listed ones are then counted by the formula itself. The best becomes the new starting point with new
//! prices, until nothing improves. Energy Recharge has no price of its own, because it only decides whether bursts are
//! ready. So the most damage is found for every amount of it ([`front`]), and builds from end to end of that curve are
//! played: no amount is asked for in advance. The same goes for CRIT Rate with a Favonius weapon, which makes energy.
//!
//! The answer is a local optimum: no listed five and no swap of one or two artifacts tried is better. It is not a proof.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use ananke::gcsl::names::Stat;
use ananke::stats::FULL_STATS;

use super::journal::{Build, Journal, Look, SURE, build};
use super::measure::{FAILED, Measure};
use crate::kqms::SUBS;

pub const SLOTS: usize = 5;

/// An artifact: where it is worn, its set and its stats by gcsl names.
#[derive(Clone, Debug, serde::Deserialize)]
pub struct Item {
    pub slot: usize,
    pub set: String,
    pub stats: BTreeMap<String, f64>,
}

/// Numbers of the chosen artifacts by slot; `None` where the inventory has nothing.
pub type Five = [Option<usize>; SLOTS];

/// The answer of [`pick`].
#[derive(Debug, serde::Serialize)]
pub struct Found {
    pub dps: f64,
    pub five: Five,
    /// What the build it started from gives in the same fights.
    pub was: Option<f64>,
    /// The best other fives for clearly less or more energy. Alone they are worse, but a teammate with other artifacts may
    /// change that.
    pub other: Vec<Five>,
}

/// How many fives to list for one price of Energy Recharge.
const LIST: usize = 64;
/// Prices of Energy Recharge, as shares of the price of the best substat roll.
const PRICES: [f64; 6] = [0.0, 0.3, 0.7, 1.2, 2.0, 4.0];
/// The same for CRIT Rate beyond what its damage is worth, for whoever holds a Favonius weapon.
const LUCK: [f64; 3] = [0.0, 1.0, 3.0];
/// How many records to keep: every amount of energy has its own course of the fight.
const KNOWN: usize = 10;
/// How many builds of one curve to keep at every step.
const POINTS: usize = 300;
/// What another amount of energy is: this much Energy Recharge away, and the share of the damage it may cost alone.
const STEP: f64 = 0.06;
const LOSS: f64 = 0.1;
/// How many of them to answer with.
const OTHER: usize = 4;

struct Desk<'a> {
    m: &'a Measure,
    /// The config around the stats of the character.
    text: [String; 2],
    who: &'a str,
    /// Stats of the team while the character wears nothing, and where the character's own begin.
    bare: Build,
    at: usize,
    items: Vec<[f64; FULL_STATS]>,
    /// Where Energy Recharge is among the stats.
    er: usize,
    known: Vec<Arc<Journal>>,
    /// Stats that stay as they are: those of the other characters.
    still: Vec<bool>,
    /// Whether the formulas of this rotation are worth collapsing, as far as is known.
    worth: bool,
    buf: Vec<f64>,
}

type Own = [f64; FULL_STATS];

fn text(parts: &[String; 2], who: &str, own: &Own) -> String {
    let all: String = own.iter().enumerate().filter(|x| *x.1 != 0.0).map(|(i, v)| format!(" {}={v}", Stat(i as u8).name())).collect();
    format!("{}{who} add stats{};\n{}", parts[0], if all.is_empty() { " hp=0" } else { &all }, parts[1])
}

impl Desk<'_> {
    fn own(&self, five: &Five) -> Own {
        let mut v = [0.0; FULL_STATS];
        for i in five.iter().flatten() {
            v.iter_mut().zip(&self.items[*i]).for_each(|(a, b)| *a += b);
        }
        v
    }
    fn build(&self, own: &Own) -> Build {
        let mut b = self.bare.clone();
        b[self.at..].iter_mut().zip(own).for_each(|(a, b)| *a += b);
        b
    }
    /// By the formula alone; `None` if the fight may go another way.
    fn quick(&mut self, own: &Own) -> Option<f64> {
        let b = self.build(own);
        self.known.iter().rev().find_map(|j| j.mean(&b, &mut self.buf))
    }
    /// The same, but to within [`SURE`] where the formulas are collapsed already; and whether it is exact.
    fn about(&mut self, own: &Own) -> Option<(f64, bool)> {
        let b = self.build(own);
        self.known.iter().rev().find_map(|j| match j.look(&b, &mut self.buf) {
            Look::About(v) => Some((v, false)),
            Look::Broken => None,
            Look::Unknown => {
                self.worth = self.worth && j.count(&b, &self.still);
                j.mean(&b, &mut self.buf).map(|v| (v, true))
            }
        })
    }
    /// Play the fights whose course is not known yet.
    fn play(&mut self, own: &Own) -> f64 {
        if let Some(v) = self.quick(own) {
            return v;
        }
        let Ok(j) = Journal::reusing(self.m, &text(&self.text, self.who, own), &self.known) else { return FAILED };
        // the last few are enough: they are the closest to what is being tried
        if self.known.len() >= KNOWN {
            self.known.remove(1);
        }
        self.known.push(Arc::new(j));
        self.quick(own).unwrap_or(FAILED)
    }
    /// What a unit of every stat of the character is worth.
    fn prices(&mut self, own: &Own) -> Option<Own> {
        self.play(own);
        let b = self.build(own);
        for j in self.known.iter().rev() {
            let mut g = vec![0.0; b.len()];
            if j.gradient(&b, &mut g, &mut self.buf) {
                return Some(std::array::from_fn(|i| g[self.at + i]));
            }
        }
        None
    }
}

/// Count a five and keep it if it is the best; `false` if that takes playing and `played` does not allow it.
fn take(d: &mut Desk, best: &mut Option<(f64, Five)>, f: Five, played: bool) -> bool {
    let own = d.own(&f);
    let least = best.map_or(FAILED, |b| b.0 * (1.0 + 1e-9));
    let v = match d.about(&own) {
        // clearly no better, the exact value does not matter
        Some((v, false)) if v < least * (1.0 - SURE) => return true,
        Some((v, true)) => v,
        // the formulas hold wherever the table does, so nothing is played here
        Some(_) => d.play(&own),
        None if played => d.play(&own),
        None => return false,
    };
    if v > least {
        *best = Some((v, f));
    }
    true
}

/// The `k` best fives by the sum of `value` among those with enough pieces of the sets in `need`.
fn list(items: &[Item], value: &[f64], need: &[(String, usize)], k: usize) -> Vec<Five> {
    let kind = |x: &Item| need.iter().position(|n| n.0 == x.set).unwrap_or(need.len());
    // partial fives by how many pieces of each needed set they have
    let mut now: BTreeMap<Vec<usize>, Vec<(f64, Five)>> = BTreeMap::from([(vec![0; need.len()], vec![(0.0, [None; SLOTS])])]);
    for slot in 0..SLOTS {
        let mut sorts: Vec<Vec<usize>> = vec![vec![]; need.len() + 1];
        for (i, x) in items.iter().enumerate().filter(|(_, x)| x.slot == slot) {
            sorts[kind(x)].push(i);
        }
        if sorts.iter().all(|s| s.is_empty()) {
            continue;
        }
        sorts.iter_mut().for_each(|s| {
            s.sort_by(|a, b| value[*b].total_cmp(&value[*a]));
            s.truncate(k);
        });
        let mut next: BTreeMap<Vec<usize>, Vec<(f64, Five)>> = BTreeMap::new();
        for (have, some) in &now {
            for (t, sort) in sorts.iter().enumerate() {
                let mut have = have.clone();
                if t < need.len() {
                    have[t] = (have[t] + 1).min(need[t].1);
                }
                let left = need.iter().zip(&have).map(|(n, h)| n.1 - h).sum::<usize>();
                if left > SLOTS - 1 - slot {
                    continue;
                }
                let out = next.entry(have).or_default();
                // both lists are sorted, so the pair (i, j) has at least (i + 1)(j + 1) - 1 better ones
                for (i, (v, five)) in some.iter().enumerate() {
                    for &x in sort.iter().take(k / (i + 1)) {
                        let mut f = *five;
                        f[slot] = Some(x);
                        out.push((v + value[x], f));
                    }
                }
            }
        }
        for v in next.values_mut() {
            v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
            v.truncate(k);
        }
        now = next;
    }
    let full: Vec<usize> = need.iter().map(|n| n.1).collect();
    now.remove(&full).unwrap_or_default().into_iter().map(|x| x.1).collect()
}

/// The most `value` for every amount of `energy`: fives with enough pieces of the sets in `need` such that no other has
/// at least as much of both. In order of growing energy.
fn front(items: &[Item], value: &[f64], energy: &[f64], need: &[(String, usize)]) -> Vec<Five> {
    type Point = (f64, f64, Five);
    fn thin(v: &mut Vec<Point>) {
        v.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.total_cmp(&a.1)).then(a.2.cmp(&b.2)));
        let mut top = f64::NEG_INFINITY;
        v.retain(|p| p.1 > top + 1e-9 && {
            top = p.1;
            true
        });
        // both ends stay
        if v.len() > POINTS {
            *v = (0..POINTS).map(|i| v[i * (v.len() - 1) / (POINTS - 1)]).collect();
        }
    }
    let mut now: BTreeMap<Vec<usize>, Vec<Point>> = BTreeMap::from([(vec![0; need.len()], vec![(0.0, 0.0, [None; SLOTS])])]);
    for slot in 0..SLOTS {
        let mut sorts: Vec<Vec<Point>> = vec![vec![]; need.len() + 1];
        for (i, x) in items.iter().enumerate().filter(|(_, x)| x.slot == slot) {
            let mut f = [None; SLOTS];
            f[slot] = Some(i);
            sorts[need.iter().position(|n| n.0 == x.set).unwrap_or(need.len())].push((energy[i], value[i], f));
        }
        if sorts.iter().all(|s| s.is_empty()) {
            continue;
        }
        sorts.iter_mut().for_each(thin);
        let mut next: BTreeMap<Vec<usize>, Vec<Point>> = BTreeMap::new();
        for (have, some) in &now {
            for (t, sort) in sorts.iter().enumerate() {
                let mut have = have.clone();
                if t < need.len() {
                    have[t] = (have[t] + 1).min(need[t].1);
                }
                if need.iter().zip(&have).map(|(n, h)| n.1 - h).sum::<usize>() > SLOTS - 1 - slot {
                    continue;
                }
                let out = next.entry(have).or_default();
                for p in some {
                    out.extend(sort.iter().map(|x| {
                        let mut f = p.2;
                        f[slot] = x.2[slot];
                        (p.0 + x.0, p.1 + x.1, f)
                    }));
                }
            }
        }
        next.values_mut().for_each(thin);
        now = next;
    }
    let full: Vec<usize> = need.iter().map(|n| n.1).collect();
    now.remove(&full).unwrap_or_default().into_iter().rev().map(|x| x.2).collect()
}

/// Play builds along the curve `all`, at most `most` of them: first at even steps from one end to the other, then between
/// the best one and its neighbours. Builds with a known course cost nothing.
fn walk(d: &mut Desk, best: &mut Option<(f64, Five)>, all: &[Five], most: usize, played: &mut Vec<(f64, Five)>) {
    if all.is_empty() {
        return;
    }
    let mut seen: BTreeMap<usize, f64> = BTreeMap::new();
    let mut left = most;
    let mut look = |d: &mut Desk, seen: &mut BTreeMap<usize, f64>, i: usize| {
        if !seen.contains_key(&i) && left > 0 {
            let own = d.own(&all[i]);
            let v = d.quick(&own).unwrap_or_else(|| {
                left -= 1;
                d.play(&own)
            });
            if v > best.map_or(FAILED, |b| b.0 * (1.0 + 1e-9)) {
                *best = Some((v, all[i]));
            }
            seen.insert(i, v);
            played.push((v, all[i]));
            return true;
        }
        false
    };
    let (last, steps) = (all.len() - 1, (most / 2).max(2) - 1);
    let energy: Vec<f64> = all.iter().map(|f| d.own(f)[d.er]).collect();
    for k in 0..=steps {
        let e = energy[0] + (energy[last] - energy[0]) * k as f64 / steps as f64;
        look(d, &mut seen, energy.partition_point(|x| *x < e - 1e-9).min(last));
    }
    loop {
        let Some((&top, _)) = seen.iter().max_by(|a, b| a.1.total_cmp(b.1).then(b.0.cmp(a.0))) else { return };
        let below = seen.range(..top).next_back().map_or(0, |x| *x.0);
        let above = seen.range(top + 1..).next().map_or(last, |x| *x.0);
        let a = look(d, &mut seen, (below + top) / 2);
        let b = look(d, &mut seen, (top + above).div_ceil(2));
        if !a && !b {
            return;
        }
    }
}

/// The best five for `who` in the config `src`, whose set lines say which sets it must keep (`need`). `most` limits how many
/// fives are played at every step when the formula cannot tell. `None` if the inventory lacks the pieces or the rotation
/// does not play with any of them.
pub fn pick(m: &Measure, src: &str, who: &str, need: &[(String, usize)], items: &[Item], start: Option<Five>, most: usize) -> Result<Option<Found>, String> {
    let mark = format!("{who} add stats");
    let mut parts = [String::new(), String::new()];
    let mut met = false;
    for l in src.lines() {
        if l.trim_start().starts_with(&mark) {
            met = true;
        } else {
            parts[met as usize] += &format!("{l}\n");
        }
    }
    let at = crate::gear::characters(src).iter().position(|h| h == who).filter(|_| met).ok_or(format!("{who}: no such character"))? * FULL_STATS;
    let bare = build(&text(&parts, who, &[0.0; FULL_STATS]))?;
    let worn: Own = std::array::from_fn(|i| build(src).map_or(0.0, |b| b[at + i] - bare[at + i]));
    let mut stats = Vec::with_capacity(items.len());
    for x in items {
        if x.slot >= SLOTS {
            return Err(format!("no such slot: {}", x.slot));
        }
        let mut v = [0.0; FULL_STATS];
        for (k, n) in &x.stats {
            v[Stat::from_name(k).filter(|_| n.is_finite()).ok_or(format!("bad stat {k}={n}"))?.0 as usize] += n;
        }
        stats.push(v);
    }
    let still = (0..bare.len()).map(|i| i / FULL_STATS != at / FULL_STATS).collect();
    let at_stat = |k: &str| Stat::from_name(k).expect("stat").0 as usize;
    let (er, cr) = (at_stat("er"), at_stat("cr"));
    let luck: &[f64] = if crate::gear::worn(src, who, "weapon").is_some_and(|w| w.starts_with("favonius")) { &LUCK } else { &LUCK[..1] };
    let mut d = Desk { m, text: parts, who, bare, at, items: stats, er, known: vec![], still, worth: true, buf: vec![] };
    let fits = |f: &Five| need.iter().all(|(k, n)| f.iter().flatten().filter(|i| items[**i].set == *k).count() >= *n);
    let mut best: Option<(f64, Five)> = None;
    if let Some(f) = start.filter(|f| fits(f) && f.iter().enumerate().all(|(s, i)| i.is_none_or(|i| items.get(i).is_some_and(|x| x.slot == s)))) {
        let v = d.play(&d.own(&f));
        best = (v > FAILED).then_some((v, f));
    }
    let was = best.map(|b| b.0);
    let mut tried: HashSet<Five> = HashSet::new();
    let mut from = best.map_or(worn, |b| d.own(&b.1));
    let mut played = vec![];
    for _ in 0..12 {
        // a rotation that does not play has no prices: usual ones are better than nothing
        let g = d.prices(&from).filter(|g| g.iter().any(|x| *x > 0.0)).unwrap_or_else(|| std::array::from_fn(|i| SUBS.iter().find(|s| s.0 == Stat(i as u8).name()).map_or(0.0, |s| 1.0 / s.1)));
        let roll = SUBS.iter().map(|(k, v)| g[Stat::from_name(k).expect("substat").0 as usize] * v).fold(0.0, f64::max);
        let price = |x: &Own, k: f64, l: f64| x.iter().zip(&g).map(|(a, b)| a * b).sum::<f64>() + x[er] * k * roll / 0.0551 + x[cr] * l * roll / 0.0331;
        let before = best.map(|b| b.1);
        for &l in luck {
            for k in PRICES {
                let value: Vec<f64> = d.items.iter().map(|x| price(x, k, l)).collect();
                for f in list(items, &value, need, LIST) {
                    if !tried.contains(&f) && take(&mut d, &mut best, f, false) {
                        tried.insert(f);
                    }
                }
            }
        }
        // fights are expensive: only the curve of damage against energy is played
        for &l in luck {
            let value: Vec<f64> = d.items.iter().map(|x| price(x, 0.0, l)).collect();
            let energy: Vec<f64> = d.items.iter().map(|x| x[er]).collect();
            walk(&mut d, &mut best, &front(items, &value, &energy, need), most / luck.len(), &mut played);
        }
        let now = best.map(|b| b.1);
        if now != before {
            from = d.own(&now.expect("better"));
            continue;
        }
        let Some(now) = now else { break };
        // swaps of one or two artifacts, the most promising of every slot
        let value: Vec<f64> = d.items.iter().map(|x| price(x, 0.0, 0.0)).collect();
        let near: Vec<Vec<usize>> = (0..SLOTS)
            .map(|s| {
                let mut v: Vec<usize> = (0..items.len()).filter(|&i| items[i].slot == s && now[s] != Some(i)).collect();
                v.sort_by(|a, b| value[*b].total_cmp(&value[*a]));
                v
            })
            .collect();
        let mut swaps = vec![];
        for s in 0..SLOTS {
            for &i in near[s].iter().take(40) {
                let mut f = now;
                f[s] = Some(i);
                swaps.push(f);
            }
            for t in 0..s {
                for (&i, &j) in near[s].iter().take(8).flat_map(|i| near[t].iter().take(8).map(move |j| (i, j))) {
                    let mut f = now;
                    (f[s], f[t]) = (Some(i), Some(j));
                    swaps.push(f);
                }
            }
        }
        for f in swaps.into_iter().filter(|f| fits(f)) {
            if tried.insert(f) {
                take(&mut d, &mut best, f, false);
            }
        }
        if best.map(|b| b.1) == Some(now) {
            break;
        }
        from = d.own(&best.expect("better").1);
    }
    let Some((dps, five)) = best else { return Ok(None) };
    played.retain(|p| p.0 > dps * (1.0 - LOSS));
    played.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut other = vec![five];
    for (_, f) in played {
        if other.len() <= OTHER && other.iter().all(|x| (d.own(x)[er] - d.own(&f)[er]).abs() > STEP) {
            other.push(f);
        }
    }
    other.remove(0);
    Ok(Some(Found { dps, five, was, other }))
}
