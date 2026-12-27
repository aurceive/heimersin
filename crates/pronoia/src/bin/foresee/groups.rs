//! A whole group of rotations scored at once (docs/theory/no-fights.md). A group is a frame, the casts of a circle in their
//! order, with every way to fill the gaps between them with attacks, dashes and the like.
//!
//! The price of a circle is a sum over neighbouring actions, over how many casts ago each cast was, and over how many
//! actions a gap holds. All of these are known while the circle is being written from left to right, so the best filling
//! of a frame is found exactly (for these prices) by dynamic programming, without listing the fillings.

use std::collections::HashMap;

use ananke::sim::data::mix;
use pronoia::search::acts::{WAIT, stays};
use pronoia::search::beam::Team;

const CELLS: usize = 1 << 17;
const RIDGE: f64 = 20.0;
const PASSES: usize = 12;
/// The most actions of one character in a gap.
pub const LONG: usize = 12;
/// How many casts back an action between casts and a cast itself look.
const BACK: (usize, usize) = (4, 6);
const NONE: u8 = 255;

#[derive(Clone)]
pub struct Prices {
    price: Vec<f64>,
    seen: Vec<u32>,
    rows: Vec<(Vec<(u32, f64)>, f64, f64)>,
    base: f64,
    /// Subtracted for a neighbourhood that was hardly ever played.
    pub doubt: f64,
}

/// What a team can put between casts.
pub struct Kinds {
    pub who: Vec<usize>,
    pub cast: Vec<bool>,
    /// May open an exit: whoever is not on the field cannot dash.
    pub opens: Vec<bool>,
    /// Fillers of each character.
    pub fill: Vec<Vec<u8>>,
}

impl Kinds {
    pub fn new(team: &Team) -> Kinds {
        let cast: Vec<bool> = team.list.iter().map(|a| a.what.starts_with("skill") || a.what.starts_with("burst")).collect();
        let fill = (0..team.names.len()).map(|w| (0..team.list.len()).filter(|&i| team.list[i].who == w && !cast[i]).map(|i| i as u8).collect()).collect();
        Kinds { who: team.list.iter().map(|a| if a.who == WAIT { usize::MAX } else { a.who }).collect(), cast, opens: team.list.iter().map(|a| !stays(a.what)).collect(), fill }
    }

    pub fn frame(&self, c: &[u8]) -> Vec<u8> {
        c.iter().copied().filter(|&a| self.cast[a as usize]).collect()
    }

    /// Whether the circle is one of the fillings of its frame: every gap holds actions of the character before it, then of
    /// the one after it, at most [`LONG`] each.
    pub fn fits(&self, c: &[u8]) -> bool {
        self.parts(c).is_some_and(|v| v.iter().all(|x| x.2 <= LONG))
    }

    /// Runs of fillers: the gap (0 is before the first cast), whether they belong to the character after it, the number.
    fn parts(&self, c: &[u8]) -> Option<Vec<(usize, usize, usize)>> {
        let f = self.frame(c);
        let m = f.len();
        let w = |i: usize| self.who[f[i] as usize];
        let mut n = vec![[0usize; 2]; m + 1];
        let mut g = 0;
        for &a in c {
            if self.cast[a as usize] {
                g += 1;
                continue;
            }
            let x = self.who[a as usize];
            let after = g == 0 || w(g - 1) != x;
            if after && (g == m || w(g) != x) || !after && n[g][1] > 0 {
                return None;
            }
            n[g][after as usize] += 1;
        }
        Some(n.iter().enumerate().flat_map(|(g, v)| [(g, 0, v[0]), (g, 1, v[1])]).collect())
    }
}

fn cell(kind: u64, a: u8, b: u8, d: u8) -> u32 {
    (mix(kind << 32 | (a as u64) << 16 | (b as u64) << 8 | d as u64) % CELLS as u64) as u32
}

/// The features an action adds, given the two before it and the frame around it.
fn step(f: &[u8], gap: usize, cast: bool, p2: u8, p1: u8, a: u8, mut add: impl FnMut(u32)) {
    add(cell(1, a, 0, 0));
    add(cell(2, p1, a, 0));
    add(cell(3, p2, p1, a));
    let m = f.len();
    for k in 1..=if cast { BACK.1 } else { BACK.0 } {
        // the circle repeats, so the casts before the first one are the last ones
        add(cell(if cast { 5 } else { 4 } + 8 * k as u64, a, f[(gap + BACK.1 * m - k) % m], 0));
    }
}

fn run(f: &[u8], gap: usize, after: usize, n: usize) -> u32 {
    cell(6 + after as u64, f[(gap + f.len() - 1) % f.len()], f[gap % f.len()], n as u8)
}

impl Prices {
    pub fn new(doubt: f64) -> Prices {
        Prices { price: vec![0.0; CELLS], seen: vec![0; CELLS], rows: vec![], base: 0.0, doubt }
    }

    /// Features of a circle, each with the number of times it occurs.
    fn row(k: &Kinds, c: &[u8]) -> Vec<(u32, f64)> {
        let f = k.frame(c);
        let (mut v, mut g, mut p2, mut p1) = (vec![], 0, NONE, NONE);
        for &a in c {
            let cast = k.cast[a as usize];
            step(&f, g, cast, p2, p1, a, |x| v.push(x));
            g += cast as usize;
            (p2, p1) = (p1, a);
        }
        v.extend(k.parts(c).expect("a filling").into_iter().map(|(g, s, n)| run(&f, g, s, n)));
        v.sort();
        v.chunk_by(|a, b| a == b).map(|x| (x[0], x.len() as f64)).collect()
    }

    /// Learns from circles and their DPS as a share of some constant.
    pub fn learn(&mut self, k: &Kinds, data: &[(Vec<u8>, f64)]) {
        for (c, y) in data {
            let r = Self::row(k, c);
            r.iter().for_each(|x| self.seen[x.0 as usize] += 1);
            self.rows.push((r, *y, 0.0));
        }
        let mean = self.rows.iter().map(|r| r.1).sum::<f64>() / self.rows.len() as f64;
        self.base = mean;
        for _ in 0..PASSES {
            for (x, y, a) in &mut self.rows {
                let p: f64 = x.iter().map(|&(k, v)| self.price[k as usize] * v).sum();
                let q: f64 = x.iter().map(|x| x.1 * x.1).sum();
                let d = (*y - mean - p - RIDGE * *a) / (q + RIDGE);
                *a += d;
                x.iter().for_each(|&(k, v)| self.price[k as usize] += d * v);
            }
        }
    }

    fn of(&self, x: u32) -> f64 {
        let n = self.seen[x as usize];
        self.price[x as usize] - self.doubt / (1.0 + n as f64)
    }

    pub fn circle(&self, k: &Kinds, c: &[u8]) -> f64 {
        self.base + Self::row(k, c).into_iter().map(|(x, v)| self.of(x) * v).sum::<f64>()
    }

    /// The best filling of the frame, its price, and how many fillings there are.
    pub fn best(&self, k: &Kinds, f: &[u8]) -> (f64, Vec<u8>, f64) {
        type Layer = HashMap<(u8, u8), (f64, usize)>;
        let who = |i: usize| k.who[f[i] as usize];
        // every state reached: the action and the state it came from
        let mut log: Vec<(u8, usize)> = vec![(NONE, usize::MAX)];
        let mut at: Layer = HashMap::from([((NONE, NONE), (self.base, 0))]);
        let mut size = 1.0f64;
        for g in 0..=f.len() {
            for after in 0..2 {
                let w = match after {
                    0 if g > 0 => Some(who(g - 1)),
                    1 if g < f.len() && (g == 0 || who(g) != who(g - 1)) => Some(who(g)),
                    _ => None,
                };
                let mut out: Layer = HashMap::new();
                let put = |out: &mut Layer, key, s: f64, id| {
                    let e = out.entry(key).or_insert((f64::NEG_INFINITY, 0));
                    if s > e.0 {
                        *e = (s, id);
                    }
                };
                let (mut now, mut ways, mut total) = (at, 1.0f64, 1.0f64);
                for n in 0..=LONG {
                    let end = self.of(run(f, g, after, n));
                    now.iter().for_each(|(key, x)| put(&mut out, *key, x.0 + end, x.1));
                    let Some(w) = w.filter(|_| n < LONG) else { break };
                    let allowed: Vec<u8> = k.fill[w].iter().copied().filter(|&a| n > 0 || after == 0 || k.opens[a as usize]).collect();
                    ways *= allowed.len() as f64;
                    total += ways;
                    let mut next: Layer = HashMap::new();
                    for (&(p2, p1), &(s, id)) in &now {
                        for &a in &allowed {
                            let mut t = s;
                            step(f, g, false, p2, p1, a, |x| t += self.of(x));
                            let e = next.entry((p1, a)).or_insert((f64::NEG_INFINITY, usize::MAX));
                            if t > e.0 {
                                log.push((a, id));
                                *e = (t, log.len() - 1);
                            }
                        }
                    }
                    now = next;
                }
                size *= total;
                at = out;
            }
            if g < f.len() {
                let mut out: Layer = HashMap::new();
                for ((p2, p1), (s, id)) in at {
                    let mut t = s;
                    step(f, g, true, p2, p1, f[g], |x| t += self.of(x));
                    let e = out.entry((p1, f[g])).or_insert((f64::NEG_INFINITY, 0));
                    if t > e.0 {
                        log.push((f[g], id));
                        *e = (t, log.len() - 1);
                    }
                }
                at = out;
            }
        }
        let (s, mut id) = at.into_values().max_by(|a, b| a.0.total_cmp(&b.0)).expect("a filling");
        let mut c = vec![];
        while log[id].1 != usize::MAX {
            c.push(log[id].0);
            id = log[id].1;
        }
        c.reverse();
        (s, c, size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two characters, one filler each: the answer agrees with the price of the circle it returns, and no other filling
    /// is dearer.
    #[test]
    fn the_best_filling_is_the_best() {
        let k = Kinds { who: vec![0, 0, 0, 1, 1], cast: vec![false, false, true, false, true], opens: vec![true, false, true, true, true], fill: vec![vec![0, 1], vec![3]] };
        let f = vec![2, 4, 2];
        let mut n = 0u64;
        let mut roll = |k: usize| {
            n += 1;
            (mix(n) % k as u64) as usize
        };
        let mut random = || {
            let mut c = vec![];
            for g in 0..=3 {
                let own = |w: usize| if w == 0 { vec![0, 1] } else { vec![3] };
                if g > 0 {
                    let v = own([0, 1, 0][g - 1]);
                    (0..roll(4)).for_each(|_| c.push(v[roll(v.len())]));
                }
                if g < 3 {
                    let v = own([0, 1, 0][g]);
                    (0..roll(4)).for_each(|j| c.push(v[if j == 0 { 0 } else { roll(v.len()) }]));
                    c.push(f[g]);
                }
            }
            c
        };
        let data: Vec<(Vec<u8>, f64)> = (0..300).map(|i| (random(), (mix(i) % 100) as f64 / 100.0)).collect();
        let mut p = Prices::new(0.01);
        p.learn(&k, &data);
        let (s, c, size) = p.best(&k, &f);
        assert_eq!(k.frame(&c), f);
        assert!(k.fits(&c) && size > 1e9);
        assert!((s - p.circle(&k, &c)).abs() < 1e-9);
        assert!((0..3000).all(|_| p.circle(&k, &random()) <= s + 1e-9));
    }
}
