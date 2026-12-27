//! Data for the study of rotations without fights (docs/theory/no-fights.md): a descent that writes down every variant it
//! plays. `tools/study/foresee.py` learns from these files.
//!
//! `foresee rotation.txt -jump rounds [-from edits] [-seed z]` — several edits at once: how well their joint gain is guessed,
//! and whether a rotation put together by the guess alone beats random mixes of good edits, fight for fight.
//!
//! `foresee rotation.txt -groups n [-rounds n] [-s seconds]` — a group is every circle with the same casts in the same order.
//! `n` groups around the rotation are scored whole by learned prices ([`groups`]) and compared with the best filling a climb
//! finds in `-s` seconds. With `-spoil k` they are swept by the real rules instead ([`Table::sweep`]), after `k` changes to the
//! inherited filling at most, and compared with a climb of the same length.
//!
//! `foresee rotation.txt -screen carry [-s seconds] [-seed z]` — a search that plays one fight for each of many orders of casts
//! and climbs only from the best, against the shakes of `solve` ([`screens`]).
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
use pronoia::search::polish::{Kick, Polish, Rot, surer};
use pronoia::search::worker::{Done, Job, Seed, Task, Worker};
use rayon::prelude::*;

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
    let known: std::collections::HashSet<Vec<u8>> = train.iter().filter_map(|v| v.first()).map(|x| k.frame(&x.0)).collect();
    let data: Vec<(Vec<u8>, f64)> = train.into_iter().flatten().collect();
    let played = t.elapsed().as_secs_f64();
    let t = Instant::now();
    let mut p = Prices::new(0.0);
    p.learn(&k, &data);
    println!("learned from {} fights of {} frames: fights {played:.1} s, learning {:.2} s", data.len(), known.len(), t.elapsed().as_secs_f64());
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
        println!("round {round}: suggested fillings give {:.1} % of the start, {:.1} s", first * 100.0, t.elapsed().as_secs_f64());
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
            let few = (0..8).map(|_| value(&refill(&mut s, c, 6))).fold(0.0, f64::max);
            Look { real: climb(c, s, secs).0.max(after), one: value(c), few, own: p.circle(&k, c), dp, first, after, size }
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
    let won = looks.iter().filter(|x| x.first > x.one).count();
    println!("the suggested filling against the inherited one: {:+.1} %, better in {won}; to the real best {:.1} %, inherited {:.1} %", mean(&of(&|x| (x.first / x.one - 1.0) * 100.0)), mean(&of(&|x| x.first / x.real * 100.0)), mean(&of(&|x| x.one / x.real * 100.0)));
    println!("a climb from the suggested filling gets to {:.1} % of the best known", mean(&of(&|x| x.after / x.real * 100.0)));
    let t = Instant::now();
    v.iter().for_each(|c| assert!(p.best(&k, &k.frame(c)).2 > 0.0));
    println!("one group takes {:.2} ms", t.elapsed().as_secs_f64() / v.len() as f64 * 1e3);
}

/// How the ways through a frame are merged ([`Table::sweep`]).
#[derive(Clone, Copy)]
struct Sweep {
    /// Ways kept after every action.
    width: usize,
    /// Ways to the same action closer than this many frames are one.
    bin: i32,
    /// A gap stops growing when it falls behind by this share of a circle's damage.
    room: f64,
}

impl Table<'_> {
    /// The best filling of the frame of `like`, by the real rules: the circle is played action by action after two circles
    /// of `like`, every way of filling the gaps at once. Ways that come to the same action at about the same time are
    /// merged into the best of them, damage minus the price of time. Returns the best few circles and the fights spent, in
    /// actions played.
    fn sweep(&self, team: &Team, k: &Kinds, first: &[u8], like: &[u8], dps: f64, o: Sweep) -> Option<(Vec<Vec<u8>>, usize)> {
        struct Way {
            fight: Fight,
            path: Vec<u8>,
            worth: f64,
            combo: usize,
        }
        let mut spent = 0;
        let mut root = self.roots[team.list[first[0] as usize].who].first()?.clone();
        for &a in first.iter().chain(like) {
            root.extend(self.codes[a as usize].clone(), self.m.d).ok()?;
            spent += 1;
        }
        if root.sim.dropped > 0 {
            return None;
        }
        let lam = dps / 60.0;
        let (d0, f0) = (root.sim.combat.total_damage, root.sim.f);
        let circle = d0 / 2.0;
        let mut go = |w: &Way, a: u8| -> Option<Way> {
            let mut g = w.fight.clone();
            spent += 1;
            let more = g.extend(self.codes[a as usize].clone(), self.m.d).ok()?;
            if !more || g.sim.dropped > 0 {
                return None;
            }
            let worth = g.sim.combat.total_damage - d0 - lam * (g.sim.f - f0) as f64;
            let mut path = w.path.clone();
            path.push(a);
            let combo = if w.path.last() == Some(&a) { w.combo + 1 } else { 1 };
            Some(Way { fight: g, path, worth, combo })
        };
        let thin = |mut v: Vec<Way>, width: usize| -> Vec<Way> {
            v.sort_by(|a, b| b.worth.total_cmp(&a.worth));
            let mut seen = std::collections::HashSet::new();
            v.retain(|w| seen.insert((w.path.last().copied(), w.combo, w.fight.sim.f / o.bin)));
            v.truncate(width);
            v
        };
        let f = k.frame(like);
        let who = |i: usize| k.who[f[i] as usize];
        let mut at = vec![Way { fight: root, path: vec![], worth: 0.0, combo: 0 }];
        for g in 0..=f.len() {
            for after in 0..2 {
                let w = match after {
                    0 if g > 0 => who(g - 1),
                    1 if g < f.len() && (g == 0 || who(g) != who(g - 1)) => who(g),
                    _ => continue,
                };
                let mut now: Vec<Way> = vec![];
                let mut out: Vec<Way> = vec![];
                std::mem::swap(&mut now, &mut at);
                let mut top = now.iter().map(|w| w.worth).fold(f64::NEG_INFINITY, f64::max);
                for n in 0..groups::LONG {
                    let mut next = vec![];
                    for x in &now {
                        next.extend(k.fill[w].iter().filter(|&&a| n > 0 || after == 0 || k.opens[a as usize]).filter_map(|&a| go(x, a)));
                    }
                    out.extend(std::mem::replace(&mut now, thin(next, o.width)));
                    let best = now.iter().map(|w| w.worth).fold(f64::NEG_INFINITY, f64::max);
                    top = top.max(best);
                    now.retain(|w| w.worth > top - o.room * circle);
                    if now.is_empty() {
                        break;
                    }
                }
                out.extend(now);
                // the last action has not paid yet, so more ways are kept until the next cast
                at = thin(out, o.width * 3);
            }
            if g < f.len() {
                at = thin(at.iter().filter_map(|x| go(x, f[g])).collect(), o.width);
            }
        }
        at = {
            // the first cast of the next circle settles what the last actions were worth
            let mut v: Vec<Way> = at.iter().filter_map(|x| go(x, f[0]).map(|mut y| { y.path.pop(); y })).collect();
            v.sort_by(|a, b| b.worth.total_cmp(&a.worth));
            v
        };
        at.truncate(4);
        Some((at.into_iter().map(|w| w.path).collect(), spent))
    }
}

/// Groups swept by the real rules against a climb of the same length, fight for fight.
fn sweeps(team: &Team, calm: &Table, start: &Rot, frames: usize, secs: f64, spoil: usize, seed: u64) {
    let k = Kinds::new(team);
    let (first, start) = (&start[0], &start[1][..]);
    let six = |c: &[u8]| five(first, c);
    let value = |c: &[u8]| -> f64 { if k.fits(c) && legal(team, &six(c)) { calm.one(team, &six(c), 0).map_or(0.0, |x| x.dps) } else { 0.0 } };
    let base = value(start);
    println!("start {base:.0}");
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
    let mut s = mix(!seed);
    let mut v: Vec<Vec<u8>> = vec![];
    while v.len() < frames {
        let c = other(&mut s, start);
        if !v.iter().any(|x| k.frame(x) == k.frame(&c)) {
            v.push(refill(&mut s, &c, spoil).into_iter().collect());
            if value(v.last().unwrap()) == 0.0 {
                v.pop();
            }
        }
    }
    let ways = [Sweep { width: 2, bin: 30, room: 0.02 }, Sweep { width: 4, bin: 20, room: 0.03 }, Sweep { width: 10, bin: 15, room: 0.04 }];
    let len = start.len() * ROUNDS;
    // per way: DPS of the sweep, DPS of a climb in the same time, seconds, cost in whole fights
    let looks: Vec<(f64, f64, Vec<[f64; 4]>, f64)> = v
        .par_iter()
        .with_max_len(1)
        .map(|c| {
            let sd = mix(seed ^ mix(c.iter().fold(7, |h, &a| mix(h ^ a as u64))));
            let one = value(c);
            let mut best = climb(c, sd, secs).0;
            let r: Vec<[f64; 4]> = ways
                .iter()
                .map(|&o| {
                    let t = Instant::now();
                    let (got, spent) = calm.sweep(team, &k, first, c, one, o).unwrap_or_default();
                    let d = got.iter().map(|x| value(x)).fold(one, f64::max);
                    let took = t.elapsed().as_secs_f64();
                    let same = climb(c, !sd, took).0;
                    best = best.max(d).max(same);
                    [d, same, took, spent as f64 / len as f64 + got.len() as f64]
                })
                .collect();
            // the same frame with nothing between the casts: a climb that does not know the inherited filling
            let bare = climb(&k.frame(c), !sd, secs).0;
            (one, best, r, bare)
        })
        .collect();
    let real: Vec<f64> = looks.iter().map(|x| x.1).collect();
    let one: Vec<f64> = looks.iter().map(|x| x.0).collect();
    let share = |v: &[f64]| mean(&v.iter().zip(&real).map(|(a, b)| a / b * 100.0).collect::<Vec<_>>());
    println!("one fight: order {:.2}, {:.1} % of the best known", spearman(&one, &real), share(&one));
    let (a, b): (Vec<f64>, Vec<f64>) = looks.iter().filter(|x| x.3 > 0.0).map(|x| (x.0, x.3)).unzip();
    println!("climbs from bare frames, {} of {}: order against one fight {:.2}, against the best known {:.2}; they reach {:.1} %", a.len(), looks.len(), spearman(&a, &b), spearman(&b, &looks.iter().filter(|x| x.3 > 0.0).map(|x| x.1).collect::<Vec<_>>()), mean(&looks.iter().filter(|x| x.3 > 0.0).map(|x| x.3 / x.1 * 100.0).collect::<Vec<_>>()));
    for (i, o) in ways.iter().enumerate() {
        let col = |j: usize| looks.iter().map(|x| x.2[i][j]).collect::<Vec<f64>>();
        let (a, b) = (col(0), col(1));
        let diff: Vec<f64> = a.iter().zip(&b).map(|(x, y)| (x / y - 1.0) * 100.0).collect();
        let se = (diff.iter().map(|x| (x - mean(&diff)).powi(2)).sum::<f64>() / (diff.len() * (diff.len() - 1)) as f64).sqrt();
        println!("width {:2}: {:.0} ms, as {:.0} fights; sweep: order {:.2}, {:.1} %; climb in the same time: order {:.2}, {:.1} %; sweep to climb {:+.1} ± {se:.1} %, better in {} of {}", o.width, mean(&col(2)) * 1e3, mean(&col(3)), spearman(&a, &real), share(&a), spearman(&b, &real), share(&b), mean(&diff), diff.iter().filter(|x| **x > 0.0).count(), diff.len());
    }
}

/// How the time of a search is spent on screening the orders of casts.
struct Screen {
    /// Frames played on each round, one fight each, and how many of them are climbed from.
    frames: usize,
    tops: usize,
    /// Seconds of a climb from each of the best frames.
    short: f64,
}
const SCREEN: Screen = Screen { frames: 600, tops: 6, short: 0.5 };

/// Two searches from the same built starts, one thread and the same time each. Both begin with a climb without randomness
/// and a climb on four rolls. Then one shakes the rotation the way `solve` does, and the other plays one fight for each of
/// many orders of casts around it, with the inherited filling, and climbs only from the best of them.
fn screens(src: &str, carry: &str, plain: &Measure, secs: f64, seed: u64) {
    let mut task = Task::new(src);
    task.carry = Some(carry.into());
    let w = Worker::new(&task).expect("a worker");
    let build = |s: &Seed| match Worker::new(&task).expect("a worker").run(&Job::Build(s.clone()), &|| false) {
        Done::Found { rot, .. } => Some(rot),
        _ => None,
    };
    let starts: Vec<Rot> = w.seeds().par_iter().with_max_len(1).filter_map(build).collect();
    let team = w.team.clone();
    let k = Kinds::new(&team);
    let search = plain.clone().energy(480, 720, 200, pronoia::search::measure::SEARCH_SEED);
    let sure = Measure { rolls: search.rolls[100..100 + TRUTH].to_vec(), ..search.clone() };
    let other = plain.check(200);
    let casts: Vec<u8> = (0..team.list.len() as u8).filter(|&a| k.cast[a as usize]).collect();
    let run = |i: usize, screen: bool| -> (f64, usize, usize) {
        let t = Instant::now();
        let left = |x: f64| move || t.elapsed().as_secs_f64() > x;
        let late = left(secs);
        let mut s = mix(seed ^ (i as u64) << 8);
        let mut roll = move |n: usize| {
            s = mix(s ^ 0x5eed);
            (s % n.max(1) as u64) as usize
        };
        let quiet = |_: &str, _: f64| ();
        let mut calm = Polish::new(plain, &team, &[(0, 1.0)]);
        calm.drop = 0.005;
        let mix_of = |from: usize, n: usize| (from..from + n).map(|x| ((x + i * 7) % 100, 1.0 / n as f64)).collect::<Vec<_>>();
        let mut few = Polish::new(&search, &team, &mix_of(0, FEW)).judge(&mix_of(FEW, 48));
        few.drop = 0.005;
        let judge = Table::new(&sure, &team);
        let end = |r: &Rot| judge_mean(&Table::new(&other, &team), &team, r);
        let Some((_, mut cur, _)) = calm.resume(&starts[i], &mut false, seed, false, 0, &left(secs * 0.15), &quiet) else { return (0.0, 0, 0) };
        if let Some(x) = few.resume(&cur, &mut false, seed, false, 0, &left(secs * 0.4), &quiet) {
            cur = x.1;
        }
        if !screen {
            // as the worker does
            let kinds = [Kick { edits: (2, 4), loss: (0.0, 0.03) }, Kick { edits: (1, 1), loss: (0.02, 0.1) }];
            let mut turn = 0;
            while !late() {
                // stops early when the rotation does not play on its rolls or has no edits near: other rolls then
                turn += 1;
                if let Some(x) = few.shake(&cur, &[], &kinds, false, seed + turn, &late, &quiet) {
                    cur = x.1;
                }
                few = Polish::new(&search, &team, &mix_of(FEW * turn as usize, FEW)).judge(&mix_of(FEW * turn as usize + FEW, 48));
                few.drop = 0.005;
            }
            return (end(&cur), 0, 0);
        }
        let (mut rounds, mut wins) = (0, 0);
        let mut known: std::collections::HashSet<Vec<u8>> = std::collections::HashSet::from([k.frame(&cur[1])]);
        let mut was = judge.dps(&team, &cur);
        while !late() {
            rounds += 1;
            let Some(base) = calm.value(&cur) else { break };
            let mut v: Vec<(Rot, ())> = vec![];
            for _ in 0..SCREEN.frames * 20 {
                if v.len() == SCREEN.frames {
                    break;
                }
                let mut c = cur[1].clone();
                for _ in 0..1 + roll(3) {
                    shift(&mut c, &k, &casts, &mut roll);
                }
                let r = five(&cur[0], &c);
                if !c.is_empty() && legal(&team, &r) && known.insert(k.frame(&c)) {
                    v.push((r, ()));
                }
            }
            // a representative may be far worse than what its group is worth
            calm.drop = 0.1;
            let mut got = calm.play(&cur, base, v);
            calm.drop = 0.005;
            got.sort_by(|a, b| b.0.total_cmp(&a.0));
            let mut best: Vec<(f64, Rot)> = vec![];
            for (_, r, _) in got.into_iter().take(SCREEN.tops) {
                if late() {
                    break;
                }
                let stop = t.elapsed().as_secs_f64() + SCREEN.short;
                if let Some((_, r, _)) = calm.resume(&r, &mut false, seed + rounds as u64, false, 0, &left(stop.min(secs)), &quiet) {
                    if let Some(d) = few.value(&r) {
                        best.push((d, r));
                    }
                }
            }
            best.sort_by(|a, b| b.0.total_cmp(&a.0));
            let Some((_, r)) = best.into_iter().next() else { continue };
            let stop = t.elapsed().as_secs_f64() + SCREEN.short * 4.0;
            let r = few.resume(&r, &mut false, seed + rounds as u64, false, 0, &left(stop.min(secs)), &quiet).map_or(r, |x| x.1);
            let now = judge.dps(&team, &r);
            if let (Some(a), Some(b)) = (&now, &was) && surer(a, b) {
                (cur, was) = (r, now);
                wins += 1;
            }
        }
        (end(&cur), rounds, wins)
    };
    let next = std::sync::atomic::AtomicUsize::new(0);
    let spent = [std::sync::atomic::AtomicUsize::new(0), std::sync::atomic::AtomicUsize::new(0)];
    let done = std::sync::Mutex::new(vec![[(0.0, 0, 0); 2]; starts.len()]);
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(1, |n| n.get()) {
            s.spawn(|| {
                let pool = rayon::ThreadPoolBuilder::new().num_threads(1).build().expect("a pool");
                loop {
                    let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if n >= 2 * starts.len() {
                        break;
                    }
                    let t = Instant::now();
                    let x = pool.install(|| run(n / 2, n % 2 == 1));
                    spent[n % 2].fetch_add(t.elapsed().as_millis() as usize, std::sync::atomic::Ordering::Relaxed);
                    done.lock().unwrap()[n / 2][n % 2] = x;
                }
            });
        }
    });
    let v: Vec<_> = done.into_inner().unwrap().into_iter().filter(|x| x[0].0 > 0.0 && x[1].0 > 0.0).collect();
    let d: Vec<f64> = v.iter().map(|x| (x[1].0 / x[0].0 - 1.0) * 100.0).collect();
    let se = (d.iter().map(|x| (x - mean(&d)).powi(2)).sum::<f64>() / (d.len() * (d.len() - 1)) as f64).sqrt();
    let col = |j: usize| v.iter().map(|x| x[j].0).collect::<Vec<f64>>();
    let top = |v: Vec<f64>| v.into_iter().fold(0.0, f64::max);
    let time = spent.map(|x| x.into_inner() as f64 / 1e3 / starts.len() as f64);
    v.iter().for_each(|x| print!("{:.0}/{:.0} ", x[0].0, x[1].0));
    println!("\nseconds on average, with the check: shakes {:.1}, screening {:.1}", time[0], time[1]);
    println!("{carry}: starts {} of {}; shakes {:.0}, best {:.0}; screening {:.0}, best {:.0}; {:+.2} ± {se:.2} %, better in {}; rounds {:.1}, successful {:.1}", v.len(), starts.len(), mean(&col(0)), top(col(0)), mean(&col(1)), top(col(1)), mean(&d), d.iter().filter(|x| **x > 0.0).count(), mean(&v.iter().map(|x| x[1].1 as f64).collect::<Vec<_>>()), mean(&v.iter().map(|x| x[1].2 as f64).collect::<Vec<_>>()));
}

fn judge_mean(t: &Table, team: &Team, r: &Rot) -> f64 {
    let v: Vec<f64> = (0..t.roots[0].len()).map(|i| t.one(team, r, i).map_or(0.0, |p| p.dps)).collect();
    mean(&v)
}

/// Moves, removes or adds a cast, or moves a whole exit; the fillers stay where they were.
fn shift(c: &mut Vec<u8>, k: &Kinds, casts: &[u8], roll: &mut impl FnMut(usize) -> usize) {
    let at: Vec<usize> = (0..c.len()).filter(|&i| k.cast[c[i] as usize]).collect();
    if at.is_empty() {
        return;
    }
    let i = at[roll(at.len())];
    match roll(4) {
        0 => {
            let a = c.remove(i);
            c.insert(roll(c.len() + 1), a);
        }
        1 => drop(c.remove(i)),
        2 => c.insert(roll(c.len() + 1), casts[roll(casts.len())]),
        _ => {
            let w = |x: usize| k.who[c[x] as usize];
            let (mut from, mut to) = (i, i + 1);
            while from > 0 && w(from - 1) == w(i) {
                from -= 1;
            }
            while to < c.len() && w(to) == w(i) {
                to += 1;
            }
            let part: Vec<u8> = c.drain(from..to).collect();
            let p = roll(c.len() + 1);
            c.splice(p..p, part);
        }
    }
}

fn main() {
    ananke::init_threads();
    let (mut file, mut out, mut from, mut steps, mut pack, mut truth, mut seed) = (String::new(), String::new(), 0usize, 12usize, 1500usize, 200usize, 1u64);
    let mut jump = 0usize;
    let mut spoil = 0usize;
    let mut screen = None::<String>;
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
            "-screen" => screen = Some(val()),
            "-spoil" => spoil = val().parse().expect("-spoil"),
            "-rounds" => rounds = val().parse().expect("-rounds"),
            "-s" => secs = val().parse().expect("-s"),
            "-jump" => jump = val().parse().expect("-jump"),
            _ => file = a,
        }
    }
    let src = std::fs::read_to_string(&file).expect("read the rotation");
    let plain = Measure::new(2400 * ROUNDS as i32, ROUNDS as u32);
    if let Some(c) = screen {
        screens(&src, &c, &plain, secs, seed);
        return;
    }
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

    if spoil > 0 {
        sweeps(&team, &calm, &cur, frames, secs, spoil, seed);
        return;
    }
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
