//! Data for the study of rotations without fights (docs/theory/no-fights.md): a descent that writes down every variant it
//! plays. `tools/study/foresee.py` learns from these files.
//!
//! `foresee rotation.txt -race starts [-from edits] [-s seconds] [-seed z] [-few]` — from the same random starts the ascent
//! goes twice, one of them after leaps by the guess ([`Polish::leap`]), one thread each. `-few` — on four rolls with a
//! judge, as `solve` does after the first ascent.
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

use std::io::Write;
use std::time::Instant;

use ananke::sim::data::mix;
use ananke::sim::eval::{Code, Fight};
use pronoia::search::acts::{self, code};
use pronoia::search::beam::{Team, lines, mean};
use pronoia::search::guess::Guess;
use pronoia::search::measure::Measure;
use pronoia::search::polish::{Polish, Rot, surer};
use rayon::prelude::*;
use std::sync::Arc;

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

fn main() {
    ananke::init_threads();
    let (mut file, mut out, mut from, mut steps, mut pack, mut truth, mut seed) = (String::new(), String::new(), 0usize, 12usize, 1500usize, 200usize, 1u64);
    let mut jump = 0usize;
    let (mut race, mut secs, mut rolls) = (0u64, 10.0f64, false);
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
            "-jump" => jump = val().parse().expect("-jump"),
            "-race" => race = val().parse().expect("-race"),
            "-s" => secs = val().parse().expect("-s"),
            "-few" => rolls = true,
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
    if race > 0 {
        let away = |seed: u64| {
            let mut r = cur.clone();
            for k in 0..from {
                let mut v: Vec<(u64, Rot)> = p.edits(&r[1]).into_iter().enumerate().filter_map(|(i, e)| Some((mix(mix(seed ^ (k as u64) << 40) ^ i as u64), Polish::with(&r, ALL, 1, e)?))).filter(|x| legal(&team, &x.1)).collect();
                v.sort_by_key(|x| x.0);
                r = v.into_iter().map(|x| x.1).find(|r| p.value(r).is_some() && judge.dps(&team, r).is_some()).expect("a playable edit");
            }
            r
        };
        let search = plain.clone().energy(480, 720, 200, pronoia::search::measure::SEARCH_SEED);
        let runs: Vec<(u64, bool, Rot)> = (0..race).flat_map(|i| {
            let r = away(mix(seed ^ i << 8));
            [(i, false, r.clone()), (i, true, r)]
        }).collect();
        let next = std::sync::atomic::AtomicUsize::new(0);
        let done = std::sync::Mutex::new(vec![[(0.0, 0.0, 0.0); 2]; race as usize]);
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        std::thread::scope(|s| {
            for _ in 0..threads {
                s.spawn(|| {
                    let pool = rayon::ThreadPoolBuilder::new().num_threads(1).build().expect("a pool");
                    while let Some((i, guided, r)) = runs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                        pool.install(|| {
                            let mix_of = |from: usize, n: usize| (from..from + n).map(|k| (((mix(seed ^ i) as usize) + k) % 200, 1.0 / n as f64)).collect::<Vec<_>>();
                            let mut p = if rolls { Polish::new(&search, &team, &mix_of(0, FEW)).judge(&mix_of(FEW, 48)) } else { Polish::new(&plain, &team, &[(0, 1.0)]) };
                            p.drop = 0.005;
                            let t = Instant::now();
                            let at = |x: f64| x * secs;
                            let marks = std::cell::RefCell::new([f64::NAN; 2]);
                            let log = |_: &str, d: f64| {
                                let mut m = marks.borrow_mut();
                                for (m, x) in m.iter_mut().zip([0.2, 0.5]) {
                                    if t.elapsed().as_secs_f64() <= at(x) || m.is_nan() {
                                        *m = d;
                                    }
                                }
                            };
                            let late = || t.elapsed().as_secs_f64() > secs;
                            let begin = if *guided { p.leap(r, *i + 1, &late).map(|x| x.1) } else { None };
                            let Some((_, r, _)) = p.resume(begin.as_ref().unwrap_or(r), &mut false, *i + 1, false, 0, &late, &log) else { return };
                            let end = mean(&judge.dps(&team, &r).unwrap_or(vec![0.0]));
                            let m = *marks.borrow();
                            done.lock().unwrap()[*i as usize][*guided as usize] = (m[0], m[1], end);
                        });
                    }
                });
            }
        });
        let v = done.into_inner().unwrap();
        let mut d = [vec![], vec![], vec![]];
        for (i, [a, b]) in v.iter().enumerate().filter(|x| x.1[0].2 > 0.0 && x.1[1].2 > 0.0) {
            println!("{i:3}  without {:.0} {:.0} -> {:.0}   with {:.0} {:.0} -> {:.0}", a.0, a.1, a.2, b.0, b.1, b.2);
            for (d, (x, y)) in d.iter_mut().zip([(a.0, b.0), (a.1, b.1), (a.2, b.2)]) {
                d.push((y / x - 1.0) * 100.0);
            }
        }
        for (d, what) in d.iter().zip(["at 20 % of the time", "at half", "in the end, other rolls"]) {
            let (n, a) = (d.len() as f64, mean(d));
            let se = (d.iter().map(|x| (x - a).powi(2)).sum::<f64>() / (n * (n - 1.0)).max(1.0)).sqrt();
            println!("{what}: with leaps {a:+.2} ± {se:.2} %, better in {} of {}", d.iter().filter(|x| **x > 0.0).count(), d.len());
        }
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
