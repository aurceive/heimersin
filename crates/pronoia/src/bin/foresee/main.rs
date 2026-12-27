//! Data for the study of rotations without fights (docs/theory/no-fights.md): a descent that writes down every variant it
//! plays. `tools/study/foresee.py` learns from these files.
//!
//! `foresee rotation.txt -jump rounds [-from edits] [-seed z]` — several edits at once: how well their joint gain is guessed,
//! and whether a rotation put together by the guess alone beats random mixes of good edits, fight for fight.
//!
//! `foresee rotation.txt -o out.jsonl [-from edits] [-steps n] [-pack n] [-truth n] [-seed z]`
//!
//! - `-from` — walk this many random edits away from the rotation first, so there is something to improve;
//! - `-pack` — random edits (in every circle) played on each step, on four rolls and without randomness;
//! - `-truth` — how many of them, picked at random, are also played on 48 other rolls, together with the best ones.
//!
//! The first line lists the actions. Every other line is a variant: the step, the two different circles, DPS without
//! randomness, DPS on the four rolls, `[damage, frame]` at the end of each circle averaged over the rolls, and the DPS on
//! the other rolls or `null`. The first variant of a step is the rotation the step starts from.

mod clock;
mod groups;
mod guess;

use std::io::Write;
use std::sync::Arc;
use std::time::Instant;

use ananke::sim::data::mix;
use ananke::sim::eval::{Code, Fight};
use pronoia::search::acts::{self, code};
use pronoia::search::beam::{Team, lines, mean};
use pronoia::search::measure::Measure;
use pronoia::search::polish::{Polish, Rot, surer};
use rayon::prelude::*;

use clock::{Beat, Clock};
use groups::{Kinds, Prices};
use guess::Guess;

const ROUNDS: usize = 6;
const ALL: u32 = (1 << ROUNDS) - 1;
const FEW: usize = 4;
const TRUTH: usize = 48;
/// How many of the best variants of a step are played on the other rolls.
const TOPS: usize = 24;

struct Table<'a> {
    m: &'a Measure,
    codes: Vec<Arc<Code>>,
    empty: Arc<Code>,
    /// The start of the fight for each first character, on each roll.
    roots: Vec<Vec<Fight>>,
}

struct Played {
    dps: f64,
    /// Damage and frame at the end of each circle.
    ends: Vec<(f64, f64)>,
}

impl<'a> Table<'a> {
    fn new(m: &'a Measure, team: &Team) -> Table<'a> {
        let root = |n: &String| m.roots(&m.fight(&format!("{}active {n};\n", team.head)).expect("fight"));
        let mut roots: Vec<Vec<Fight>> = team.names.iter().map(root).collect();
        let empty = code("");
        for f in roots.iter_mut().flatten() {
            f.extend(empty.clone(), i32::MAX).expect("start");
        }
        Table { m, codes: acts::codes(&team.list, &team.names), empty, roots }
    }

    /// One fight; `None` if an action is impossible. A fight that got stuck counts with its own DPS.
    fn one(&self, team: &Team, r: &Rot, roll: usize) -> Option<Played> {
        let mut g = self.roots[team.list[*r[0].first()? as usize].who].get(roll)?.clone();
        let mut ends = vec![];
        let mut whole = 0;
        for &a in r.iter().flatten() {
            let more = g.extend(self.codes[a as usize].clone(), self.m.d).ok()?;
            if g.sim.dropped > 0 {
                return None;
            }
            if g.sim.rotations.closed.len() > whole {
                whole = g.sim.rotations.closed.len();
                ends.push((g.sim.combat.total_damage, g.sim.f as f64));
            }
            if !more {
                break;
            }
        }
        g.extend(self.empty.clone(), self.m.d).ok()?;
        self.m.play(&mut g).ok()?;
        let v = self.m.value(&g);
        (g.sim.dropped == 0 && (v.whole || !g.sim.run.ended)).then_some(Played { dps: v.value, ends })
    }

    fn all(&self, team: &Team, r: &Rot, n: usize) -> Option<Vec<Played>> {
        (0..n).map(|i| self.one(team, r, i)).collect()
    }

    fn dps(&self, team: &Team, r: &Rot) -> Option<Vec<f64>> {
        (0..TRUTH).into_par_iter().map(|i| self.one(team, r, i).map(|p| p.dps)).collect()
    }
}

/// Whoever is not on the field cannot dash, jump, walk or charge.
fn legal(team: &Team, r: &Rot) -> bool {
    let mut active = usize::MAX;
    r.iter().flatten().all(|&a| {
        let a = team.list[a as usize];
        let ok = a.who == active || !acts::stays(a.what);
        active = a.who;
        ok
    })
}

/// Rank correlation; ties do not matter here.
fn spearman(a: &[f64], b: &[f64]) -> f64 {
    let rank = |v: &[f64]| {
        let mut o: Vec<usize> = (0..v.len()).collect();
        o.sort_by(|&i, &j| v[i].total_cmp(&v[j]));
        let mut r = vec![0.0; v.len()];
        o.iter().enumerate().for_each(|(k, &i)| r[i] = k as f64);
        r
    };
    let (a, b, m) = (rank(a), rank(b), (a.len() as f64 - 1.0) / 2.0);
    let cov: f64 = a.iter().zip(&b).map(|(x, y)| (x - m) * (y - m)).sum();
    cov / a.iter().map(|x| (x - m).powi(2)).sum::<f64>()
}

/// Fights played on each round by each way.
const BATCH: usize = 1000;

fn jumps(team: &Team, p: &Polish, calm: &Table, judge: &Table, start: &Rot, rounds: usize, seed: u64) {
    let value = |v: &[Rot]| -> Vec<Option<f64>> { v.par_iter().map(|r| calm.one(team, r, 0).filter(|_| legal(team, r)).map(|x| x.dps)).collect() };
    let base = value(std::slice::from_ref(start))[0].expect("playable");
    let whole = Instant::now();
    // the time spent on checks and on the random mixes
    let mut aside = 0.0;
    let edits: Vec<_> = p.edits(&start[1]).into_iter().filter_map(|e| Some((e, Polish::with(start, ALL, 1, e)?))).collect();
    let singles: Vec<Rot> = edits.iter().map(|x| x.1.clone()).collect();
    let t = Instant::now();
    let played = value(&singles);
    let each = t.elapsed().as_secs_f64() / singles.len() as f64;
    let mut g = Guess::default();
    let gains = |v: &[Option<f64>]| -> Vec<Option<f64>> { v.iter().map(|x| x.map(|d| d / base - 1.0)).collect() };
    let gain = gains(&played);
    let t = Instant::now();
    g.learn(start, singles.iter().zip(&gain).map(|(r, y)| (r.as_slice(), *y)));
    let learnt = t.elapsed().as_secs_f64();
    let t = Instant::now();
    let sum: f64 = singles.iter().map(|r| g.gain(r, start)).sum();
    println!("start {base:.0}, edits {}, better {}; a fight {:.2} ms on all threads, learning {:.0} ms, a guess {:.1} us ({sum:.0})", singles.len(), gain.iter().flatten().filter(|x| **x > 0.0).count(), each * 1e3, learnt * 1e3, t.elapsed().as_secs_f64() / singles.len() as f64 * 1e6);
    // edits that do not spoil much, the way shakes pick them
    let good: Vec<(usize, f64)> = gain.iter().enumerate().filter_map(|(i, x)| x.filter(|x| *x > -0.03).map(|x| (i, x))).collect();
    let mut n = seed;
    let mut roll = |k: usize| {
        n += 1;
        (mix(n) % k as u64) as usize
    };
    let check = Instant::now();
    for k in [2, 3, 5, 8] {
        let (mut v, mut add) = (vec![], vec![]);
        while v.len() < BATCH {
            let (mut r, mut s) = (start.clone(), 0.0);
            for _ in 0..k {
                let (i, x) = good[roll(good.len())];
                if let Some(y) = Polish::with(&r, ALL, 1, edits[i].0) {
                    (r, s) = (y, s + x);
                }
            }
            v.push(r);
            add.push(s);
        }
        let real = gains(&value(&v));
        let ok: Vec<usize> = (0..v.len()).filter(|&i| real[i].is_some()).collect();
        let of = |f: &dyn Fn(usize) -> f64| ok.iter().map(|&i| f(i)).collect::<Vec<f64>>();
        let truth = of(&|i| real[i].unwrap());
        println!("{k} edits: playable {} of {BATCH}, better than the start {}; order by the sum of their gains {:.2}, by the guess {:.2}", ok.len(), truth.iter().filter(|x| **x > 0.0).count(), spearman(&of(&|i| add[i]), &truth), spearman(&of(&|i| g.gain(&v[i], start)), &truth));
    }
    aside += check.elapsed().as_secs_f64();
    // two ways to spend the same fights: random mixes of good edits, or whatever the guess likes most
    let mut best = [(base, start.clone()), (base, start.clone())];
    for round in 0..rounds {
        let other = Instant::now();
        let mut mixes = vec![];
        while mixes.len() < BATCH {
            let mut r = best[0].1.clone();
            for _ in 0..1 + roll(4) {
                r = Polish::with(&r, ALL, 1, edits[good[roll(good.len())].0].0).unwrap_or(r);
            }
            mixes.push(r);
        }
        aside += other.elapsed().as_secs_f64();
        let from = best[1].1.clone();
        let seeds: Vec<u64> = (0..BATCH as u64).map(|i| mix(seed ^ (round as u64) << 32 ^ i)).collect();
        // a climb over the guess, up to eight edits away
        let climb = |s: &u64| -> Rot {
            let (mut r, mut at) = (from.clone(), 0.0);
            let steps = 1 + s % 8;
            for k in 0..steps {
                let e = p.edits(&r[1]);
                let near = (0..60u64).filter_map(|i| Polish::with(&r, ALL, 1, e[(mix(s ^ k << 40 ^ i << 50) % e.len() as u64) as usize])).filter(|x| legal(team, x)).map(|x| (g.gain(&x, &from), x)).max_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((d, x)) = near.filter(|x| x.0 > at || k == 0) {
                    (at, r) = (d, x);
                }
            }
            r
        };
        let t = Instant::now();
        let guessed: Vec<Rot> = seeds.par_iter().map(climb).collect();
        let took = t.elapsed().as_secs_f64();
        for (which, v) in [(0, &mixes), (1, &guessed)] {
            let fights = Instant::now();
            let real = value(v);
            aside += if which == 0 { fights.elapsed().as_secs_f64() } else { 0.0 };
            let was = best[which].0;
            let better = real.iter().flatten().filter(|x| **x > was).count();
            for (r, d) in v.iter().zip(&real) {
                if d.is_some_and(|d| d > best[which].0) {
                    best[which] = (d.unwrap(), r.clone());
                }
            }
            print!("round {round} {}: better {better:3}, best {:.0}   ", ["mixes  ", "guessed"][which], best[which].0);
            if which == 1 {
                // gains are counted from the rotation the variants were made of
                g.learn(&from, v.iter().zip(&real).map(|(r, y)| (r.as_slice(), y.map(|d| d / was - 1.0))));
            }
        }
        println!("putting together took {took:.2} s");
    }
    let of = |r: &Rot| judge.dps(team, r).map_or(0.0, |v| mean(&v));
    // the usual descent from the same start, in the time the guess has taken
    let secs = whole.elapsed().as_secs_f64() - aside;
    let t = Instant::now();
    let usual = p.resume(start, &mut false, seed, false, 0, &|| t.elapsed().as_secs_f64() > secs, &|_, _| ()).expect("playable");
    println!("descent in the same {secs:.1} s: {:.0}, guessed {:.0}, mixes {:.0}", usual.0, best[1].0, best[0].0);
    println!("on other rolls: start {:.0}, mixes {:.0}, guessed {:.0}, descent {:.0}", of(start), of(&best[0].1), of(&best[1].1), of(&usual.1));
}

/// The first circle as it was, the other five the same.
fn five(first: &[u8], c: &[u8]) -> Rot {
    std::iter::once(first).chain(std::iter::repeat_n(c, ROUNDS - 1)).map(<[u8]>::to_vec).collect()
}

impl Table<'_> {
    /// One fight without randomness with a note at the start of every action.
    fn beats(&self, team: &Team, r: &Rot) -> Option<(f64, Vec<Beat>)> {
        let mut g = self.roots[team.list[*r[0].first()? as usize].who].first()?.clone();
        let mut v = vec![];
        for &a in r.iter().flatten() {
            let more = g.extend(self.codes[a as usize].clone(), self.m.d).ok()?;
            if g.sim.dropped > 0 {
                return None;
            }
            v.push((a, g.sim.f, g.sim.combat.total_damage));
            if !more {
                break;
            }
        }
        g.extend(self.empty.clone(), self.m.d).ok()?;
        self.m.play(&mut g).ok()?;
        let x = self.m.value(&g);
        (g.sim.dropped == 0 && (x.whole || !g.sim.run.ended)).then_some((x.value, v))
    }
}

/// How well groups are ordered without playing them: `frames` random frames around the rotation, their real best fillings
/// found by a climb, against the price of the best filling. Prices are learned from other frames only.
fn groups(team: &Team, calm: &Table, start: &Rot, frames: usize, rounds: usize, secs: f64, seed: u64) {
    let k = Kinds::new(team);
    let (first, start) = (&start[0], &start[1][..]);
    let six = |c: &[u8]| five(first, c);
    let value = |c: &[u8]| -> f64 { if k.fits(c) && legal(team, &six(c)) { calm.one(team, &six(c), 0).map_or(0.0, |x| x.dps) } else { 0.0 } };
    let base = value(start);
    println!("start {base:.0}: {}", acts::text(&team.list, &team.names, start));
    let roll = |s: &mut u64, n: usize| {
        *s = mix(*s ^ 0x5eed);
        (*s % n.max(1) as u64) as usize
    };
    let casts: Vec<u8> = (0..team.list.len() as u8).filter(|&a| k.cast[a as usize]).collect();
    // one to three casts moved, removed, added or replaced; their fillers stay where they were
    let other = |s: &mut u64, c: &[u8]| -> Vec<u8> {
        loop {
            let mut c = c.to_vec();
            for _ in 0..1 + roll(s, 3) {
                let at: Vec<usize> = (0..c.len()).filter(|&i| k.cast[c[i] as usize]).collect();
                if at.is_empty() {
                    break;
                }
                let i = at[roll(s, at.len())];
                match roll(s, 4) {
                    0 => {
                        let a = c.remove(i);
                        c.insert(roll(s, c.len() + 1), a);
                    }
                    1 => drop(c.remove(i)),
                    2 => c.insert(roll(s, c.len() + 1), casts[roll(s, casts.len())]),
                    _ => {
                        // a whole exit goes elsewhere
                        let w = |x: usize| k.who[c[x] as usize];
                        let (mut from, mut to) = (i, i + 1);
                        while from > 0 && w(from - 1) == w(i) {
                            from -= 1;
                        }
                        while to < c.len() && w(to) == w(i) {
                            to += 1;
                        }
                        let part: Vec<u8> = c.drain(from..to).collect();
                        let p = roll(s, c.len() + 1);
                        c.splice(p..p, part);
                    }
                }
            }
            if k.fits(&c) && legal(team, &six(&c)) && value(&c) > 0.0 {
                return c;
            }
        }
    };
    // one to three fillers changed
    let refill = |s: &mut u64, c: &[u8], most: usize| -> Vec<u8> {
        let mut c = c.to_vec();
        for _ in 0..1 + roll(s, most) {
            let i = roll(s, c.len());
            let filler = !k.cast[c[i] as usize];
            let mine = &k.fill[k.who[c[i] as usize]];
            let a = mine[roll(s, mine.len())];
            match roll(s, 4) {
                0 if filler => drop(c.remove(i)),
                1 if filler => c[i] = a,
                2 if filler => {
                    let a = c.remove(i);
                    c.insert(roll(s, c.len() + 1), a);
                }
                _ => c.insert(i + roll(s, 2), a),
            }
        }
        c
    };
    let climb = |c: &[u8], s: u64, secs: f64| -> (f64, Vec<u8>) {
        let (mut s, mut c, t) = (s, c.to_vec(), Instant::now());
        let mut best = value(&c);
        while t.elapsed().as_secs_f64() < secs {
            let x = refill(&mut s, &c, 2);
            let d = value(&x);
            if d > best {
                (best, c) = (d, x);
            }
        }
        (best, c)
    };
    let t = Instant::now();
    // to learn from: other frames, each with fillings around the inherited one
    let train: Vec<Vec<(Vec<u8>, f64)>> = (0..250u64)
        .into_par_iter()
        .map(|i| {
            let mut s = mix(seed ^ 0x7EAC ^ i << 20);
            let c = other(&mut s, start);
            let mut v = vec![c.clone()];
            v.extend((0..24).map(|_| refill(&mut s, &c, 6)));
            v.into_iter().map(|c| (value(&c) / base, c)).filter(|x| x.0 > 0.0).map(|(d, c)| (c, d)).collect()
        })
        .collect();
    let note = |c: &[u8]| calm.beats(team, &six(c)).map(|x| x.1);
    let known: std::collections::HashSet<Vec<u8>> = train.iter().filter_map(|v| v.first()).map(|x| k.frame(&x.0)).collect();
    let data: Vec<(Vec<u8>, f64)> = train.into_iter().flatten().collect();
    let played = t.elapsed().as_secs_f64();
    let t = Instant::now();
    let mut p = Prices::new(0.0);
    p.learn(&k, &data);
    println!("learned from {} fights of {} frames: fights {played:.1} s, learning {:.2} s", data.len(), known.len(), t.elapsed().as_secs_f64());
    let t = Instant::now();
    let mut notes: Vec<Vec<Beat>> = data.par_iter().filter_map(|x| note(&x.0)).collect();
    let mut clock = Clock::new(team, &k);
    clock.learn(&notes, base);
    let guessed: Vec<f64> = data.par_iter().map(|x| clock.circle(&x.0)).collect();
    println!("the clock: {:.1} s; order of the circles it learned from {:.2}", t.elapsed().as_secs_f64(), spearman(&guessed, &data.iter().map(|x| x.1).collect::<Vec<_>>()));
    let half: Vec<(f64, f64, f64, f64, f64)> = data.par_iter().filter_map(|x| {
        let v = note(&x.0)?;
        let n = x.0.len();
        let m = first.len();
        let (a, b) = (v.get(m + n)?, v.get(m + 4 * n)?);
        let (f, d) = clock.both(&x.0);
        Some((f, (b.1 - a.1) as f64 / 3.0, d, (b.2 - a.2) / 3.0 / base, x.1))
    }).collect();
    let c = |f: &dyn Fn(&(f64, f64, f64, f64, f64)) -> f64| half.iter().map(f).collect::<Vec<f64>>();
    println!("CHECK n {} frames order {:.2} ratio {:.3}; damage order {:.2} ratio {:.3}; true D/T vs dps {:.2}; guessed D over true T {:.2}; true D over guessed T {:.2}", half.len(), spearman(&c(&|x| x.0), &c(&|x| x.1)), mean(&c(&|x| x.0 / x.1)), spearman(&c(&|x| x.2), &c(&|x| x.3)), mean(&c(&|x| x.2 / x.3)), spearman(&c(&|x| x.3 / x.1), &c(&|x| x.4)), spearman(&c(&|x| x.2 / x.1), &c(&|x| x.4)), spearman(&c(&|x| x.3 / x.0), &c(&|x| x.4)));
    {
        let v = note(start).unwrap();
        let (m, n) = (first.len(), start.len());
        let g = clock.frames(start);
        for i in 0..n { let r = v[m + 2 * n + i].1 - v[m + 2 * n - 1].1; print!("{}:{}/{} ", team.list[start[i] as usize].what, g[i], r); }
        println!();
    }
    let mut miss: std::collections::HashMap<String, (f64, usize)> = Default::default();
    for x in &data {
        let Some(v) = note(&x.0) else { continue };
        let (m, n) = (first.len(), x.0.len());
        if v.len() < m + 3 * n { continue; }
        let g = clock.frames(&x.0);
        for i in 0..n {
            let r = v[m + 2 * n + i].1 - v[m + 2 * n + i - 1].1;
            let q = if i == 0 { g[0] } else { g[i] - g[i - 1] };
            let e = miss.entry(format!("{} {}", team.names[team.list[x.0[i] as usize].who], team.list[x.0[i] as usize].what)).or_default();
            e.0 += (r - q) as f64; e.1 += 1;
        }
    }
    let mut miss: Vec<_> = miss.into_iter().collect();
    miss.sort_by(|a, b| b.1.0.abs().total_cmp(&a.1.0.abs()));
    for (k, (e, n)) in miss.iter().take(9) { println!("  miss {k}: total {e:.0} frames, {:.0} each of {n}", e / *n as f64); }
    if rounds == 0 { return; }
    // then from its own mistakes: what it takes for the best filling is played, on frames of the training half
    let frames_seen: Vec<Vec<u8>> = data.iter().map(|x| k.frame(&x.0)).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    for round in 0..rounds {
        let t = Instant::now();
        let mut q = p.clone();
        q.doubt = 0.02;
        let got: Vec<Vec<(Vec<u8>, f64)>> = frames_seen
            .par_iter()
            .enumerate()
            .map(|(i, f)| {
                let mut s = mix(seed ^ (round as u64) << 40 ^ (i as u64) << 8 ^ 0xA1);
                let c = q.best(&k, f).1;
                let mut v = vec![c.clone()];
                v.extend((0..4).map(|_| refill(&mut s, &c, 6)));
                v.into_iter().filter(|c| k.fits(c)).map(|c| (value(&c) / base, c)).map(|(d, c)| (c, d)).collect()
            })
            .collect();
        let first = mean(&got.iter().map(|v| v[0].1).collect::<Vec<_>>());
        p.learn(&k, &got.concat());
        let took = t.elapsed().as_secs_f64();
        let t = Instant::now();
        let mine: Vec<(f64, f64, Vec<Vec<Beat>>)> = frames_seen
            .par_iter()
            .enumerate()
            .map(|(i, f)| {
                let mut s = mix(seed ^ (round as u64) << 40 ^ (i as u64) << 8 ^ 0xC1);
                let (d, c) = clock.best(&k, f);
                let v = (0..2).map(|_| refill(&mut s, &c, 4)).filter(|c| k.fits(c)).chain([c.clone()]).filter_map(|c| note(&c)).collect();
                (d, value(&c) / base, v)
            })
            .collect();
        let of = |f: &dyn Fn(&(f64, f64, Vec<Vec<Beat>>)) -> f64| mean(&mine.iter().map(f).collect::<Vec<_>>()) * 100.0;
        println!("round {round}: suggested by prices {:.1} % of the start, {took:.1} s; by the clock {:.1} % (promised {:.1} %)", first * 100.0, of(&|x| x.1), of(&|x| x.0));
        notes.extend(mine.into_iter().flat_map(|x| x.2));
        clock.learn(&notes, base);
        if round + 1 == rounds {
            println!("the last round of the clock {:.1} s", t.elapsed().as_secs_f64());
        }
    }
    let mut s = mix(!seed);
    let mut v: Vec<Vec<u8>> = vec![];
    while v.len() < frames {
        let c = other(&mut s, start);
        if !known.contains(&k.frame(&c)) && !v.iter().any(|x| k.frame(x) == k.frame(&c)) {
            v.push(c);
        }
    }
    let ways = [0.0, 0.02, 0.1];
    struct Look {
        real: f64,
        one: f64,
        few: f64,
        own: f64,
        dp: Vec<f64>,
        first: f64,
        after: f64,
        size: f64,
        /// The clock: the inherited filling, the group, a fight with its suggestion, a climb from it.
        clock: [f64; 4],
    }
    let t = Instant::now();
    let looks: Vec<Look> = v
        .par_iter()
        .with_max_len(1)
        .map(|c| {
            let mut s = mix(seed ^ mix(c.iter().fold(7, |h, &a| mix(h ^ a as u64))));
            let f = k.frame(c);
            let mut dp = vec![];
            let (mut first, mut after, mut size) = (0.0, 0.0, 0.0);
            for d in ways {
                let mut q = p.clone();
                q.doubt = d;
                let (x, y, n) = q.best(&k, &f);
                dp.push(x);
                if d == 0.02 {
                    first = value(&y);
                    after = climb(&y, s, secs).0;
                    size = n;
                }
            }
            let (d, y) = clock.best(&k, &f);
            let up = climb(&y, s, secs).0;
            let clock = [clock.circle(c), d, value(&y), up];
            let few = (0..8).map(|_| value(&refill(&mut s, c, 6))).fold(0.0, f64::max);
            Look { real: climb(c, s, secs).0.max(after).max(up), one: value(c), few, own: p.circle(&k, c), dp, first, after, size, clock }
        })
        .collect();
    let of = |f: &dyn Fn(&Look) -> f64| looks.iter().map(f).collect::<Vec<f64>>();
    let real = of(&|x| x.real);
    let top = |v: &[f64]| -> usize {
        let best = |v: &[f64]| {
            let mut o: Vec<usize> = (0..v.len()).collect();
            o.sort_by(|&a, &b| v[b].total_cmp(&v[a]));
            o.truncate(v.len() / 5);
            o
        };
        let r = best(&real);
        best(v).iter().filter(|x| r.contains(x)).count()
    };
    let show = |name: &str, v: Vec<f64>| println!("{name:44} order {:.2}, of the best fifth {} of {}", spearman(&v, &real), top(&v), looks.len() / 5);
    println!("{} groups of 10^{:.0} rotations on average, {:.0} s; real best {:.0}..{:.0}", looks.len(), mean(&of(&|x| x.size.log10())), t.elapsed().as_secs_f64(), real.iter().copied().fold(f64::MAX, f64::min), real.iter().copied().fold(0.0, f64::max));
    show("a fight with the inherited filling", of(&|x| x.one));
    show("the best of eight fights in the group", of(&|x| x.few));
    show("the price of the inherited filling", of(&|x| x.own));
    for (i, d) in ways.iter().enumerate() {
        show(&format!("the whole group, doubt {d}"), of(&|x| x.dp[i]));
    }
    show("a fight with the filling the group suggests", of(&|x| x.first));
    show("the clock: the inherited filling", of(&|x| x.clock[0]));
    show("the clock: the whole group", of(&|x| x.clock[1]));
    show("the clock: a fight with its filling", of(&|x| x.clock[2]));
    println!("the clock's filling: to the real best {:.1} %, better than inherited in {}, after a climb {:.1} %", mean(&of(&|x| x.clock[2] / x.real * 100.0)), looks.iter().filter(|x| x.clock[2] > x.one).count(), mean(&of(&|x| x.clock[3] / x.real * 100.0)));
    let won = looks.iter().filter(|x| x.first > x.one).count();
    println!("the suggested filling against the inherited one: {:+.1} %, better in {won}; to the real best {:.1} %, inherited {:.1} %", mean(&of(&|x| (x.first / x.one - 1.0) * 100.0)), mean(&of(&|x| x.first / x.real * 100.0)), mean(&of(&|x| x.one / x.real * 100.0)));
    println!("a climb from the suggested filling gets to {:.1} % of the best known", mean(&of(&|x| x.after / x.real * 100.0)));
    let t = Instant::now();
    v.iter().for_each(|c| assert!(p.best(&k, &k.frame(c)).2 > 0.0));
    print!("one group takes {:.2} ms", t.elapsed().as_secs_f64() / v.len() as f64 * 1e3);
    let t = Instant::now();
    v.iter().for_each(|c| assert!(!clock.best(&k, &k.frame(c)).1.is_empty()));
    println!(", by the clock {:.2} ms", t.elapsed().as_secs_f64() / v.len() as f64 * 1e3);
}

fn main() {
    ananke::init_threads();
    let (mut file, mut out, mut from, mut steps, mut pack, mut truth, mut seed) = (String::new(), String::new(), 0usize, 12usize, 1500usize, 200usize, 1u64);
    let mut jump = 0usize;
    let (mut frames, mut rounds, mut secs) = (0usize, 10usize, 2.0f64);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut val = || args.next().unwrap_or_else(|| panic!("{a} needs a value"));
        match a.as_str() {
            "-o" => out = val(),
            "-from" => from = val().parse().expect("-from"),
            "-steps" => steps = val().parse().expect("-steps"),
            "-pack" => pack = val().parse().expect("-pack"),
            "-truth" => truth = val().parse().expect("-truth"),
            "-seed" => seed = val().parse().expect("-seed"),
            "-groups" => frames = val().parse().expect("-groups"),
            "-rounds" => rounds = val().parse().expect("-rounds"),
            "-s" => secs = val().parse().expect("-s"),
            "-jump" => jump = val().parse().expect("-jump"),
            _ => file = a,
        }
    }
    let src = std::fs::read_to_string(&file).expect("read the rotation");
    let plain = Measure::new(2400 * ROUNDS as i32, ROUNDS as u32);
    let few = plain.clone().energy(480, 720, FEW as u32, pronoia::search::measure::SEARCH_SEED);
    let other = plain.check(TRUTH as u32);
    let (team, _) = Team::new(&plain, &src, ROUNDS, false, true);
    let calm = Table::new(&plain, &team);
    let search = Table::new(&few, &team);
    let judge = Table::new(&other, &team);
    let mut p = Polish::new(&plain, &team, &[(0, 1.0)]);
    // as in `solve`: a fight that falls this far behind is cut
    p.drop = 0.005;
    let mut cur = p.read(&lines(&src)).expect("an unknown action");

    if frames > 0 {
        groups(&team, &calm, &cur, frames, rounds, secs, seed);
        return;
    }

    let jobs = |cur: &Rot, seed: u64| -> Vec<Rot> {
        let mut seen = std::collections::HashSet::from([cur.clone()]);
        let mut v: Vec<(u64, Rot)> = p
            .edits(&cur[1])
            .into_iter()
            .enumerate()
            .filter_map(|(i, e)| Some((mix(seed ^ (i as u64) << 20), Polish::with(cur, ALL, 1, e)?)))
            .filter(|x| legal(&team, &x.1) && seen.insert(x.1.clone()))
            .collect();
        v.sort_by_key(|x| x.0);
        v.into_iter().map(|x| x.1).collect()
    };

    if jump > 0 {
        for k in 0..from {
            cur = jobs(&cur, mix(seed ^ (k as u64) << 40)).into_iter().find(|r| p.value(r).is_some() && judge.dps(&team, r).is_some()).expect("a playable edit");
        }
        jumps(&team, &p, &calm, &judge, &cur, jump, seed);
        return;
    }
    let mut w = std::io::BufWriter::new(std::fs::File::create(&out).expect("create"));
    let names: Vec<String> = team.list.iter().map(|a| format!("{} {}", team.names[a.who], a.what)).collect();
    writeln!(w, "{}", serde_json::json!({ "acts": names, "file": file, "seed": seed })).unwrap();

    // away from the peak: one playable random edit after another
    for k in 0..from {
        let v = jobs(&cur, mix(seed ^ (k as u64) << 40));
        cur = v.into_iter().find(|r| search.all(&team, r, FEW).is_some() && judge.dps(&team, r).is_some()).expect("a playable edit");
    }
    let t = Instant::now();
    let mut fights = 0usize;
    for step in 0..steps {
        let base = judge.dps(&team, &cur).expect("the rotation is not playable");
        let mut v = vec![cur.clone()];
        v.extend(jobs(&cur, mix(!seed ^ (step as u64) << 40)).into_iter().take(pack));
        let played: Vec<(Rot, f64, Vec<Played>)> = v
            .into_par_iter()
            .filter_map(|r| {
                let few = search.all(&team, &r, FEW)?;
                let c = calm.one(&team, &r, 0).map_or(f64::NAN, |x| x.dps);
                Some((r, c, few))
            })
            .collect();
        fights += played.len() * (FEW + 1);
        let score: Vec<f64> = played.iter().map(|x| mean(&x.2.iter().map(|p| p.dps).collect::<Vec<_>>())).collect();
        let mut order: Vec<usize> = (0..played.len()).collect();
        order.sort_by(|&a, &b| score[b].total_cmp(&score[a]));
        let checked: Vec<Option<Vec<f64>>> = {
            let tops = &order[..TOPS.min(order.len())];
            (0..played.len()).map(|i| (i <= truth || tops.contains(&i)).then(|| judge.dps(&team, &played[i].0)).flatten()).collect()
        };
        for (i, (r, c, few)) in played.iter().enumerate() {
            let k = few.iter().map(|p| p.ends.len()).min().unwrap_or(0);
            let ends: Vec<[f64; 2]> = (0..k).map(|j| [mean(&few.iter().map(|p| p.ends[j].0).collect::<Vec<_>>()).round(), mean(&few.iter().map(|p| p.ends[j].1).collect::<Vec<_>>())]).collect();
            let dps: Vec<f64> = few.iter().map(|p| p.dps.round()).collect();
            let row = serde_json::json!({ "step": step, "first": r[0], "circle": r[1], "calm": if c.is_nan() { None } else { Some(c.round()) }, "few": dps, "ends": ends,
                "truth": checked[i].as_ref().map(|v| mean(v).round()) });
            writeln!(w, "{row}").unwrap();
        }
        // the best confirmed variant is where the next step starts
        let next = order.iter().take(TOPS).filter_map(|&i| Some((mean(checked[i].as_ref()?), i))).filter(|x| surer(checked[x.1].as_ref().unwrap(), &base)).max_by(|a, b| a.0.total_cmp(&b.0));
        println!("[{:5.1} s] step {step}: {:.0}, variants {}, fights {fights}", t.elapsed().as_secs_f64(), mean(&base), played.len());
        let Some((_, i)) = next else { break };
        cur = played[i].0.clone();
    }
}
