//! The second way to score a group of rotations (docs/theory/no-fights.md): time is counted, damage is guessed.
//!
//! From fights already played it learns how many frames pass between two actions, how soon a cast can be repeated, and
//! how much damage falls between two actions depending on how long ago every cast was. With that a circle is walked
//! through without a fight, and the best filling of a frame is looked for over all fillings at once: of the ways that
//! come to the same action at about the same time only the best one is kept.

use std::collections::HashMap;

use ananke::sim::data::mix;
use pronoia::search::beam::Team;

use super::groups::{Kinds, LONG};

const CELLS: usize = 1 << 16;
const NONE: u8 = 255;
/// Kinds of casts told apart, and how many times of each are remembered.
const SORTS: usize = 16;
const PAST: usize = 3;
/// Ways to the same place are compared if they differ by less than this many frames.
const BIN: i32 = 20;
/// How many ways are kept in each step.
const WIDTH: usize = 80;
/// A circle is walked through several times, so that it starts the way it ended.
const LAPS: usize = 3;
const RIDGE: f64 = 5.0;

/// One action of a played fight: what, the frame it started on and the damage dealt before it.
pub type Beat = (u8, i32, f64);

#[derive(Clone)]
pub struct Clock {
    /// Kind of cast of every action, [`SORTS`] for fillers.
    sort: Vec<usize>,
    /// Cast only when ready.
    soft: Vec<bool>,
    attack: Vec<bool>,
    who: Vec<usize>,
    frames: HashMap<(u8, u8, u8), f32>,
    /// The least frames between a cast and the k-th one before it.
    again: [[i32; PAST]; SORTS],
    price: Vec<f64>,
}

#[derive(Clone, Copy)]
struct Walk {
    f: i32,
    dmg: f64,
    combo: u8,
    p1: u8,
    past: [[i32; PAST]; SORTS],
    id: usize,
}

fn cell(kind: u64, a: u64, b: u64, d: u64) -> usize {
    (mix(kind << 48 | a << 32 | b << 16 | d) % CELLS as u64) as usize
}

/// How long ago, roughly.
fn ago(f: i32) -> u64 {
    match f {
        ..60 => 0,
        60..150 => 1,
        150..300 => 2,
        300..480 => 3,
        480..600 => 4,
        600..720 => 5,
        720..900 => 6,
        900..1200 => 7,
        _ => 8,
    }
}

impl Clock {
    pub fn new(team: &Team, k: &Kinds) -> Clock {
        let mut names: Vec<(usize, &str)> = vec![];
        let sort = team
            .list
            .iter()
            .enumerate()
            .map(|(i, a)| {
                if !k.cast[i] {
                    return SORTS;
                }
                let n = (a.who, a.what.trim_end_matches('?'));
                names.iter().position(|x| *x == n).unwrap_or_else(|| {
                    names.push(n);
                    names.len() - 1
                })
            })
            .collect();
        assert!(names.len() <= SORTS);
        Clock { sort, soft: team.list.iter().map(|a| a.what.ends_with('?')).collect(), attack: team.list.iter().map(|a| a.what == "attack:1").collect(), who: k.who.clone(), frames: HashMap::new(), again: [[0; PAST]; SORTS], price: vec![0.0; CELLS] }
    }

    fn start(&self) -> Walk {
        Walk { f: 0, dmg: 0.0, combo: 0, p1: NONE, past: [[-1200, -2400, -3600]; SORTS], id: 0 }
    }

    /// Features of the damage between action `a` and the next one, `len` frames later; `w` is the state after `a` started.
    fn hits(&self, w: &Walk, len: i32, mut add: impl FnMut(usize, f64)) {
        let a = w.p1 as u64;
        let t = len as f64 / 60.0;
        add(cell(1, a, w.combo as u64, 0), 1.0);
        add(cell(2, a, 0, 0), 1.0);
        // an action cut short loses its hits
        add(cell(3, a, w.combo as u64, (len as u64 / 8).min(12)), 1.0);
        for (s, past) in w.past.iter().enumerate() {
            let g = ago(w.f - past[0]);
            add(cell(4, a, s as u64, g), 1.0);
            add(cell(5, self.who[a as usize] as u64, s as u64, g), t);
            add(cell(6, 0, s as u64, g), t);
        }
    }

    /// The state after `a` starts at frame `f`.
    fn enter(&self, w: &mut Walk, a: u8, f: i32) {
        w.combo = if !self.attack[a as usize] { 0 } else if w.p1 == a { (w.combo + 1).min(9) } else { 1 };
        (w.p1, w.f) = (a, f);
        let s = self.sort[a as usize];
        if s < SORTS {
            w.past[s] = [f, w.past[s][0], w.past[s][1]];
        }
    }

    /// Learns from fights; `unit` is damage per second that counts as one.
    pub fn learn(&mut self, fights: &[Vec<Beat>], unit: f64) {
        // an action that did not wait for the frame before it did not happen: it was not ready
        let clean: Vec<Vec<Beat>> = fights.iter().map(|v| v.iter().enumerate().filter(|(i, b)| *i == 0 || !self.soft[b.0 as usize] || b.1 > v[i - 1].1).map(|x| *x.1).collect()).collect();
        let mut gaps: HashMap<(u8, u8, u8), Vec<i32>> = HashMap::new();
        let mut again = vec![vec![vec![]; PAST]; SORTS];
        let mut rows: Vec<(Vec<(usize, f64)>, f64, f64)> = vec![];
        for v in &clean {
            let mut w = self.start();
            for (i, b) in v.iter().enumerate() {
                if i > 0 {
                    let d = b.1 - v[i - 1].1;
                    for key in [(w.combo, w.p1, b.0), (NONE, w.p1, b.0), (NONE, NONE, b.0)] {
                        gaps.entry(key).or_default().push(d);
                    }
                }
                let s = self.sort[b.0 as usize];
                if s < SORTS {
                    (0..PAST).filter(|&k| w.past[s][k] >= 0).for_each(|k| again[s][k].push(b.1 - w.past[s][k]));
                }
                self.enter(&mut w, b.0, b.1);
                // the first circle has other buffs and the energy of the start
                if let Some(n) = v.get(i + 1).filter(|_| i > v.len() / 4) {
                    let mut x = vec![];
                    self.hits(&w, n.1 - b.1, |k, v| x.push((k, v)));
                    rows.push((x, (n.2 - b.2) / unit, 0.0));
                }
            }
        }
        let low = |v: &mut Vec<i32>, share: f64| {
            v.sort_unstable();
            v[(v.len() as f64 * share) as usize]
        };
        self.frames = gaps.into_iter().map(|(k, mut v)| (k, low(&mut v, 0.25) as f32)).collect();
        for (a, v) in self.again.iter_mut().zip(&mut again) {
            for (a, v) in a.iter_mut().zip(v) {
                *a = if v.len() > 20 { low(v, 0.01) } else { 0 };
            }
        }
        self.price = vec![0.0; CELLS];
        for _ in 0..6 {
            for (x, y, a) in &mut rows {
                let (mut p, mut q) = (0.0, 0.0);
                x.iter().for_each(|&(k, v)| (p, q) = (p + self.price[k] * v, q + v * v));
                let d = (*y - p - RIDGE * *a) / (q + RIDGE);
                *a += d;
                x.iter().for_each(|&(k, v)| self.price[k] += d * v);
            }
        }
    }

    /// The next action; its start pays for what fell since the one before it.
    fn go(&self, w: &Walk, a: u8) -> Walk {
        let mut n = *w;
        let need = [(w.combo, w.p1, a), (NONE, w.p1, a), (NONE, NONE, a)].iter().find_map(|k| self.frames.get(k)).map_or(30, |x| *x as i32);
        let mut f = w.f + if w.p1 == NONE { 0 } else { need };
        let s = self.sort[a as usize];
        if s < SORTS {
            let ready = (0..PAST).map(|k| w.past[s][k] + self.again[s][k]).max().unwrap();
            if ready > f && self.soft[a as usize] {
                return n;
            }
            f = f.max(ready);
        }
        if w.p1 != NONE {
            self.hits(w, f - w.f, |k, v| n.dmg += self.price[k] * v);
        }
        self.enter(&mut n, a, f);
        n
    }

    /// The same casts, one circle earlier.
    fn wrap(&self, end: &Walk) -> Walk {
        let mut w = *end;
        w.past.iter_mut().flatten().for_each(|x| *x -= end.f);
        (w.f, w.dmg, w.id) = (0, 0.0, 0);
        w
    }

    /// Damage per second of a circle, in units.
    pub fn circle(&self, c: &[u8]) -> f64 {
        let mut w = self.start();
        let mut dps = 0.0;
        for _ in 0..LAPS {
            let b = if w.p1 == NONE { w } else { self.wrap(&w) };
            w = c.iter().fold(b, |w, &a| self.go(&w, a));
            dps = w.dmg * 60.0 / w.f.max(1) as f64;
        }
        dps
    }

    /// Frames and damage of a circle.
    pub fn both(&self, c: &[u8]) -> (f64, f64) {
        let mut w = self.start();
        for _ in 0..LAPS {
            let b = if w.p1 == NONE { w } else { self.wrap(&w) };
            w = c.iter().fold(b, |w, &a| self.go(&w, a));
        }
        (w.f as f64, w.dmg)
    }

    /// The frames alone, action by action, as the clock sees a circle it has been given twice.
    pub fn frames(&self, c: &[u8]) -> Vec<i32> {
        let mut w = c.iter().fold(self.start(), |w, &a| self.go(&w, a));
        w = self.wrap(&w);
        c.iter().map(|&a| { w = self.go(&w, a); w.f }).collect()
    }

    /// The best filling of the frame and its damage per second.
    pub fn best(&self, k: &Kinds, f: &[u8]) -> (f64, Vec<u8>) {
        let mut begin = f.iter().fold(self.start(), |w, &a| self.go(&w, a));
        let mut price = 1.0f64;
        let mut found = (f64::NEG_INFINITY, f.to_vec());
        for _ in 0..LAPS {
            let (w, c) = self.pass(k, f, self.wrap(&begin), price);
            begin = w;
            let d = self.circle(&c);
            price = 0.5 * (price + d.clamp(0.3, 1.5));
            if d > found.0 {
                found = (d, c);
            }
        }
        found
    }

    fn pass(&self, k: &Kinds, f: &[u8], begin: Walk, price: f64) -> (Walk, Vec<u8>) {
        let worth = |w: &Walk| w.dmg - price * w.f as f64 / 60.0;
        let mut log: Vec<(u8, usize)> = vec![(NONE, usize::MAX)];
        let thin = |v: Vec<Walk>| -> Vec<Walk> {
            let mut m: HashMap<(u8, u8, i32), Walk> = HashMap::with_capacity(v.len());
            for w in v {
                let e = m.entry((w.p1, w.combo, w.f / BIN)).or_insert(w);
                if worth(&w) > worth(e) {
                    *e = w;
                }
            }
            let mut v: Vec<Walk> = m.into_values().collect();
            v.sort_by(|a, b| worth(b).total_cmp(&worth(a)).then(a.f.cmp(&b.f)).then(a.p1.cmp(&b.p1)));
            v.truncate(WIDTH);
            v
        };
        let mut at = vec![begin];
        let who = |i: usize| k.who[f[i] as usize];
        for g in 0..=f.len() {
            for after in 0..2 {
                let w = match after {
                    0 if g > 0 => who(g - 1),
                    1 if g < f.len() && (g == 0 || who(g) != who(g - 1)) => who(g),
                    _ => continue,
                };
                let mut out = at.clone();
                for n in 0..LONG {
                    let mut next = vec![];
                    for w0 in &at {
                        for &a in k.fill[w].iter().filter(|&&a| n > 0 || after == 0 || k.opens[a as usize]) {
                            let mut x = self.go(w0, a);
                            log.push((a, w0.id));
                            x.id = log.len() - 1;
                            next.push(x);
                        }
                    }
                    at = thin(next);
                    out.extend(&at);
                }
                at = thin(out);
            }
            if g < f.len() {
                at = thin(
                    at.iter()
                        .map(|w0| {
                            let mut x = self.go(w0, f[g]);
                            log.push((f[g], w0.id));
                            x.id = log.len() - 1;
                            x
                        })
                        .collect(),
                );
            }
        }
        let w = at[0];
        let (mut c, mut id) = (vec![], w.id);
        while log[id].1 != usize::MAX {
            c.push(log[id].0);
            id = log[id].1;
        }
        c.reverse();
        (w, c)
    }
}
