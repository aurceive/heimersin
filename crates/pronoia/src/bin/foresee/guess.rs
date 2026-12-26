//! Which edits are worth a fight (docs/theory/no-fights.md): a guess learned from the fights the search has already played.
//!
//! A circle is described by which actions stand next to each other: single actions, pairs and triples in a row, the last
//! action being followed by the first. An edit changes a dozen of those, and its gain is guessed as the sum of their
//! prices. The prices are a ridge regression over the latest variants; learning them takes less time than one fight.

use ananke::sim::data::mix;
use std::collections::HashMap;

/// Prices are kept in a table of this size; two features may share a cell.
const CELLS: usize = 1 << 15;
/// How many of the latest variants are remembered.
const KEEP: usize = 6000;
/// Gains and losses beyond this share of DPS do not matter, only their sign does.
const CLIP: f64 = 0.05;
/// Pull of the prices towards zero.
const RIDGE: f64 = 10.0;
const PASSES: usize = 8;

type Row = Vec<(u32, f32)>;

#[derive(Default)]
pub struct Guess {
    /// Difference from the rotation the variant was made of, its gain and its weight in the dual solution.
    seen: std::collections::VecDeque<(Row, f64, f64)>,
    price: Vec<f64>,
}

/// Features of a circle; `salt` keeps the first circle apart from the others.
fn count(c: &[u8], salt: u64, sign: f32, out: &mut HashMap<u32, f32>) {
    let n = c.len();
    let mut add = |kind: u64, a: u8, b: u8, d: u8, v: f32| {
        let h = mix(salt << 40 | kind << 32 | (a as u64) << 16 | (b as u64) << 8 | d as u64);
        *out.entry((h % CELLS as u64) as u32).or_default() += v * sign;
    };
    for i in 0..n {
        let (a, b, d) = (c[i], c[(i + 1) % n], c[(i + 2) % n]);
        add(1, a, 0, 0, 1.0);
        add(2, a, b, 0, 1.0);
        add(3, a, b, d, 0.5);
    }
}

fn difference(new: &[Vec<u8>], old: &[Vec<u8>]) -> Row {
    let mut m = HashMap::new();
    for (k, salt) in [(0, 1), (1, 2)] {
        if new[k] != old[k] {
            count(&new[k], salt, 1.0, &mut m);
            count(&old[k], salt, -1.0, &mut m);
        }
    }
    let mut v: Row = m.into_iter().filter(|x| x.1 != 0.0).collect();
    v.sort_by_key(|x| x.0);
    v
}

impl Guess {
    /// Remembers what the fights said about variants of `old`: the gain as a share of DPS, or `None` for a variant that
    /// was dropped halfway or cannot be played.
    pub fn learn<'a>(&mut self, old: &[Vec<u8>], new: impl Iterator<Item = (&'a [Vec<u8>], Option<f64>)>) {
        self.price.resize(CELLS, 0.0);
        for (r, gain) in new {
            let y = gain.unwrap_or(-CLIP).clamp(-CLIP, CLIP);
            self.seen.push_back((difference(r, old), y, 0.0));
        }
        while self.seen.len() > KEEP {
            let (x, _, a) = self.seen.pop_front().unwrap();
            x.iter().for_each(|&(k, v)| self.price[k as usize] -= a * v as f64);
        }
        // dual coordinate ascent: the prices are the sum of the rows with weights `a`
        for _ in 0..PASSES {
            for (x, y, a) in &mut self.seen {
                let (mut p, mut q) = (0.0, 0.0);
                for &(k, v) in x.iter() {
                    p += self.price[k as usize] * v as f64;
                    q += (v * v) as f64;
                }
                let d = (*y - p - RIDGE * *a) / (q + RIDGE);
                *a += d;
                x.iter().for_each(|&(k, v)| self.price[k as usize] += d * v as f64);
            }
        }
    }

    /// The guessed gain of `new` over `old`, a share of DPS.
    pub fn gain(&self, new: &[Vec<u8>], old: &[Vec<u8>]) -> f64 {
        difference(new, old).iter().map(|&(k, v)| self.price[k as usize] * v as f64).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Learns the price of an action and of a neighbourhood, and adds them up for a variant it has not seen.
    #[test]
    fn adds_up_what_it_has_seen() {
        let old = vec![vec![1, 2, 3, 4, 5, 6]; 2];
        let truth = |c: &[u8]| 0.004 * c.iter().filter(|a| **a == 7).count() as f64 - 0.006 * c.windows(2).filter(|w| *w == [8, 3]).count() as f64;
        let with = |p: usize, a: u8| {
            let mut c = old[0].clone();
            c.insert(p, a);
            vec![c; 2]
        };
        let mut g = Guess::default();
        let v: Vec<Vec<Vec<u8>>> = (0..700).map(|i| with(i % 7, 7 + (i / 7 % 3) as u8)).collect();
        g.learn(&old, v.iter().map(|r| (r.as_slice(), Some(truth(&r[0])))));
        let mut both = with(5, 7);
        both.iter_mut().for_each(|c| c.insert(2, 8));
        assert!(g.gain(&with(4, 7), &old) > 0.002);
        assert!(g.gain(&with(2, 8), &old) < -0.003);
        assert!(g.gain(&both, &old) < g.gain(&with(5, 7), &old));
        assert_eq!(g.gain(&old, &old), 0.0);
    }
}
