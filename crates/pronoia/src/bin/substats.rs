//! The best substats of one character under any roll standard, and the DPS with them.
//!
//! `substats jobs.json [-search 32] [-check 300] [-delay 300] [-who NAME]` — `jobs.json` is a list made by tools/ranking/varka.py:
//! - `id` — given back as is;
//! - `config` — a whole config; the lines `NAME add stats` in it are replaced;
//! - `mains` — main stats of the sands, the goblet and the circlet, such as `["atk%", "pyro%", "cd"]`;
//! - `fixed`, `total`, `cap` — rolls fixed in every substat, free rolls, and how many of them may go into one substat;
//! - `free` — the free rolls themselves, in the order of [`SUBS`]: then nothing is searched. `cap` does not apply to them.
//!
//! Prints one line of JSON for every job: `free`, `config`, and for both measures — `plain` without the delay before actions
//! and `delay` with it, over `-check` and `-delay` rolls; no rolls, no measure — `dps` of the team, its error `se`, `own` DPS of the character, and the share of fights with `whole` rotations.
//!
//! Fights follow gcsim: its rules, the end with the last action, KQM energy. The substats are searched for the measure
//! without the delay. The teammates keep what the config gives them.

use std::collections::HashMap;
use std::io::Write;
use std::sync::Arc;

use ananke::gcsl::names::Stat;
use ananke::sim::eval::Fight;
use ananke::sim::rotation::Tail;
use ananke::stats::FULL_STATS;
use pronoia::gear;
use pronoia::kqms::{FLOWER, PLUME, SUBS, main_value, sub};
use pronoia::search::journal::{Build, Journal, build};
use pronoia::search::measure::{CHECK_SEED, FAILED, LAG, Measure, SEARCH_SEED};
use rayon::prelude::*;
use serde_json::{Value, json};

type Rolls = [u8; 10];

struct Job<'a> {
    who: &'a str,
    /// The config without the stats of the character.
    lines: Vec<&'a str>,
    mains: Vec<&'a str>,
    fixed: u8,
    total: u8,
    caps: Rolls,
}

impl<'a> Job<'a> {
    fn new(v: &'a Value, who: &'a str) -> Job<'a> {
        let n = |k: &str| v[k].as_u64().unwrap_or_else(|| panic!("{k}")) as u8;
        let mark = format!("{who} add stats");
        let mains: Vec<&str> = v["mains"].as_array().expect("mains").iter().map(|m| m.as_str().expect("main stat")).collect();
        let (fixed, cap) = (n("fixed"), n("cap"));
        // a piece cannot have its main stat as a substat, so the fixed rolls of that piece are lost
        let caps = SUBS.map(|(k, _)| cap - fixed * [FLOWER.0, PLUME.0].iter().chain(&mains).filter(|&&m| m == k).count() as u8);
        let lines = v["config"].as_str().expect("config").lines().filter(|l| !l.trim_start().starts_with(&mark)).collect();
        Job { who, lines, mains, fixed, total: n("total"), caps }
    }

    fn text(&self, free: &Rolls) -> String {
        let who = self.who;
        let mains: Vec<String> = self.mains.iter().map(|m| format!("{m}={}", main_value(m))).collect();
        let subs: Vec<String> = SUBS.iter().zip(free).map(|((k, r), n)| format!("{k}={r}*{}", self.fixed + n)).collect();
        let stats = format!("{who} add stats {}={} {}={} {};\n{who} add stats {};", FLOWER.0, FLOWER.1, PLUME.0, PLUME.1, mains.join(" "), subs.join(" "));
        // after the line of the character itself: a character takes their place in the team where the config first names them
        let at = self.lines.iter().position(|l| l.trim_start().starts_with(&format!("{who} char "))).expect("the character") + 1;
        [&self.lines[..at], &[&stats], &self.lines[at..]].concat().join("\n") + "\n"
    }

    /// The rolls that no other single move improves, nor several rolls moved into energy recharge at once, for the measure `m`.
    fn climb(&self, m: &Measure) -> Result<Rolls, String> {
        let er = sub("er").expect("er");
        let order = ["cr", "cd", "atk%", "atk", "em", "hp%", "hp", "def%", "def", "er"].map(|k| sub(k).expect("substat"));
        let bursts = self.lines.iter().any(|l| l.trim_start().starts_with(&format!("{} ", self.who)) && l.contains("burst"));
        // Rolls in everything, and crit first: crit rate and crit DMG need each other, so from a few rolls of both the search goes to ATK.
        // The second start has the burst ready from the beginning: in a slower fight other stats are better.
        let (mut even, mut crit) = (Rolls::default(), Rolls::default());
        for &k in order.iter().cycle() {
            if even.iter().sum::<u8>() == self.total {
                break;
            }
            even[k] += (even[k] < self.caps[k]) as u8;
        }
        if bursts {
            crit[er] = self.caps[er].min(self.total);
        }
        for &k in order[..2].iter().cycle().take(2 * self.total as usize).chain(&order[2..9]) {
            if crit.iter().sum::<u8>() < self.total {
                crit[k] += (crit[k] < self.caps[k]) as u8;
            }
        }
        let text = self.text(&even);
        let names = gear::characters(&text);
        let c = names.iter().position(|n| n == self.who).ok_or("no such character")?;
        let by_cr = gear::worn(&text, self.who, "weapon").is_some_and(|w| w.starts_with("favonius") || w.starts_with("royal"));
        let at = SUBS.map(|(k, _)| c * FULL_STATS + Stat::from_name(k).expect("stat").0 as usize);
        let stats = |(base, from): &(Build, Rolls), free: &Rolls| -> Build {
            let mut b = base.clone();
            (0..10).for_each(|i| b[at[i]] += SUBS[i].1 * (free[i] as f64 - from[i] as f64));
            b
        };
        // the course of the fight depends on the energy recharge, and on the critical rate with Favonius and Royal weapons
        // Every record keeps its own build: a recharge counted from another build may differ in the last bit, and the record refuses it.
        let mut known: HashMap<(u8, u8), (Arc<Journal>, (Build, Rolls))> = HashMap::new();
        let mut score = |free: &Rolls| -> Result<f64, String> {
            let key = (free[er], if by_cr { free[sub("cr").expect("cr")] } else { 0 });
            let mut buf = Vec::new();
            if let Some(v) = known.get(&key).and_then(|(j, own)| j.mean(&stats(own, free), &mut buf)) {
                return Ok(v);
            }
            let old: Vec<Arc<Journal>> = known.values().map(|x| x.0.clone()).collect();
            let text = self.text(free);
            let (j, b) = (Arc::new(Journal::reusing(m, &text, &old)?), build(&text)?);
            let v = j.mean(&b, &mut buf).unwrap_or(FAILED);
            known.insert(key, (j, (b, *free)));
            Ok(v)
        };
        let mut top: Option<(f64, Rolls)> = None;
        for mut free in [even, crit] {
            let mut cur = score(&free)?;
            loop {
                let mut best = (cur * (1.0 + 1e-9), free);
                // energy recharge plays new fights, so it is tried only when nothing else helps
                for with_er in [false, true] {
                    for (i, j) in (0..100).map(|x| (x / 10, x % 10)).filter(|&(i, j)| i != j && (i == er || j == er) == with_er) {
                        if free[i] == 0 || free[j] >= self.caps[j] {
                            continue;
                        }
                        let mut x = free;
                        x[i] -= 1;
                        x[j] += 1;
                        let v = score(&x)?;
                        if v > best.0 || cur == FAILED && v > cur {
                            best = (v, x);
                        }
                    }
                    if best.1 != free {
                        break;
                    }
                }
                // the burst comes a rotation earlier only after several rolls of energy recharge at once: one more roll gives nothing, and the
                // search would stop below the threshold
                if best.1 == free && bursts {
                    let mut x = free;
                    for e in free[er] + 1..=self.caps[er] {
                        // the roll that costs the least in the same fight
                        let mut less: Option<(f64, Rolls)> = None;
                        for i in (0..10).filter(|&i| i != er && x[i] > 0) {
                            let mut y = x;
                            y[i] -= 1;
                            let v = score(&y)?;
                            if less.is_none_or(|l| v > l.0) {
                                less = Some((v, y));
                            }
                        }
                        let Some((_, y)) = less else { break };
                        x = y;
                        let mut full = x;
                        full[er] = e;
                        let v = score(&full)?;
                        if v > best.0 || cur == FAILED && v > cur {
                            best = (v, full);
                        }
                    }
                }
                if best.1 == free {
                    break;
                }
                (cur, free) = best;
            }
            if top.is_none_or(|t| cur > t.0) {
                top = Some((cur, free));
            }
        }
        Ok(top.expect("two starts").1)
    }
}

/// The DPS of the team and of the character, over the rolls of `m`.
fn measure(m: &Measure, text: &str, who: &str) -> Result<Value, String> {
    let root = m.fight(text)?;
    let c = root.sim.chars.iter().position(|c| c.key == who).ok_or("no such character")?;
    let own = |f: &Fight| f.sim.char_damage.get(c).copied().unwrap_or(0.0) * 60.0 / f.sim.f.max(1) as f64;
    let play = |mut f: Fight| m.play(&mut f).ok().map(|_| (m.value(&f), own(&f)));
    let each: Vec<_> = m.roots(&root).into_par_iter().map(play).collect();
    let own = each.iter().flatten().map(|x| x.1).sum::<f64>() / each.len() as f64;
    let s = m.stats_of(each.iter().map(|x| x.map(|x| x.0)).collect());
    Ok(json!({ "dps": s.mean, "se": s.se, "own": own, "whole": s.whole as f64 / s.each.len() as f64 }))
}

fn main() {
    ananke::init_threads();
    let (mut file, mut who, mut search, mut check, mut delay) = (None, "varka".to_string(), 32u32, 300u32, 300u32);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-search" => search = args.next().and_then(|x| x.parse().ok()).expect("-search"),
            "-check" => check = args.next().and_then(|x| x.parse().ok()).expect("-check"),
            "-delay" => delay = args.next().and_then(|x| x.parse().ok()).expect("-delay"),
            "-who" => who = args.next().expect("-who"),
            _ => file = Some(a),
        }
    }
    let jobs: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(file.expect("usage: substats jobs.json")).expect("read jobs")).expect("jobs");
    let like_gcsim = Measure::new(36000, 6).gcsim(true).ending(Tail::None);
    let m = like_gcsim.clone().energy(480, 720, search, SEARCH_SEED);
    let over = |k: u32| (k > 0).then(|| like_gcsim.clone().energy(480, 720, k, CHECK_SEED));
    let (plain, slow) = (over(check), over(delay).map(|m| m.lag(LAG.0, LAG.1)));
    jobs.par_iter().for_each(|v| {
        let job = Job::new(v, &who);
        let done = || -> Result<Value, String> {
            let free = match v["free"].as_array() {
                Some(a) => std::array::from_fn(|i| a[i].as_u64().expect("free") as u8),
                None => job.climb(&m)?,
            };
            let text = job.text(&free);
            let by = |m: &Option<Measure>| m.as_ref().map(|m| measure(m, &text, &who)).transpose();
            Ok(json!({ "id": v["id"], "free": free, "config": text, "plain": by(&plain)?, "delay": by(&slow)? }))
        };
        let out = done().unwrap_or_else(|e| json!({ "id": v["id"], "error": e }));
        let mut w = std::io::stdout().lock();
        writeln!(w, "{out}").expect("write");
        w.flush().expect("write");
    });
}
