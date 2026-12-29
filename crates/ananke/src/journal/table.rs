//! One formula for the mean of many: the same rotation recorded with different rolls differs mostly in the constants, so
//! its hits collapse into a table. A row is a constant times the factors a hit depends on, and hits with the same factors,
//! whatever the roll, share a row.
//!
//! What may be merged is decided by the way a number was calculated, never by its value for some build:
//! * guards, and the comparisons inside picks, keep the very same actions in the same order, so their outcome is the same
//!   to the bit as in the formulas themselves;
//! * the damage is rearranged by the rules of algebra (order of terms and factors, constants taken out), so it differs
//!   from the formulas only by rounding. Constants are taken for the same if they agree to about twelve digits.

use super::tape::{Guard, Map, Node, Op, Tape};
use super::{ADD, DIV, Formula, MAX, MIN, MUL, SUB, act, compile};

/// `k` times the product number `m`; product 0 is empty.
#[derive(Clone, Copy, Debug)]
struct Val {
    k: f64,
    m: u32,
}

const ONE: Val = Val { k: 1.0, m: 0 };

/// Longer sums stay as they are recorded: opening running totals again and again would take quadratic time.
const LONG: usize = 64;

/// How many formulas to merge before the first look at how much shorter it gets.
const EARLY: usize = 4;

/// A constant without its last digits.
fn rough(k: f64) -> u64 {
    // adding 0.0 makes one zero of the two
    ((k + 0.0).to_bits() + (1 << 11)) >> 12
}

struct Collapse {
    tape: Tape,
    /// A factor that is a sum: products and their constants.
    sums: Map<u32, Vec<(u32, f64)>>,
    /// Nodes of factors by what they are made of.
    factors: Map<Vec<u64>, u32>,
    /// Products: nodes of their factors, sorted.
    products: Vec<Vec<u32>>,
    numbers: Map<Vec<u32>, u32>,
    /// Nodes of the products already needed.
    nodes: Vec<u32>,
}

impl Collapse {
    fn new() -> Collapse {
        let mut c = Collapse { tape: Tape::new(), sums: Map::default(), factors: Map::default(), products: vec![], numbers: Map::default(), nodes: vec![] };
        c.product(vec![]);
        c
    }

    fn put(&mut self, op: Op, a: u32, b: u32) -> u32 {
        // the order of the operands does not change a sum or a product even in the last bit
        let (a, b) = if matches!(op, Op::Add | Op::Mul) && b < a { (b, a) } else { (a, b) };
        self.tape.put(Node { op, a, b })
    }

    /// The number in a node that does not depend on the build.
    fn known(&self, i: u32) -> Option<f64> {
        let n = self.tape.nodes[i as usize];
        (n.op == Op::Const).then(|| f64::from_bits(n.a as u64 | (n.b as u64) << 32))
    }

    /// Adds a formula as it is, but for the actions whose result is known, and returns the node of every place of it.
    fn copy(&mut self, f: &Formula, still: &[Option<f64>]) -> Vec<u32> {
        let mut at = Vec::with_capacity(f.consts.len() + f.inputs.len() + f.steps.len());
        at.extend(f.consts.iter().map(|&c| self.tape.constant(c)));
        at.extend(f.inputs.iter().map(|&i| match still[i as usize] {
            Some(v) => self.tape.constant(v),
            None => self.tape.put(Node { op: Op::Input, a: i, b: 0 }),
        }));
        for s in &f.steps {
            let (p, q) = s.at();
            let op = match s.op() {
                ADD => Op::Add,
                SUB => Op::Sub,
                MUL => Op::Mul,
                DIV => Op::Div,
                MIN => Op::Min,
                MAX => Op::Max,
                _ => {
                    let [a, b, x, y] = f.picks[p].map(|k| at[k as usize]);
                    at.push(match (self.known(a), self.known(b)) {
                        (Some(a), Some(b)) => if a < b { x } else { y },
                        _ => {
                            let (cmp, pair) = (self.put(Op::Pair, a, b), self.put(Op::Pair, x, y));
                            self.put(Op::Pick, cmp, pair)
                        }
                    });
                    continue;
                }
            };
            at.push(match (self.known(at[p]), self.known(at[q])) {
                (Some(x), Some(y)) => self.tape.constant(act(s.op(), x, y)),
                _ => self.put(op, at[p], at[q]),
            });
        }
        at
    }

    fn product(&mut self, mut factors: Vec<u32>) -> u32 {
        factors.sort_unstable();
        if let Some(&m) = self.numbers.get(&factors) {
            return m;
        }
        let m = self.products.len() as u32;
        self.numbers.insert(factors.clone(), m);
        self.products.push(factors);
        self.nodes.push(0);
        m
    }

    fn times(&mut self, a: Val, b: Val) -> Val {
        let m = match (a.m, b.m) {
            (0, m) | (m, 0) => m,
            (x, y) => {
                let all = [&self.products[x as usize][..], &self.products[y as usize]].concat();
                self.product(all)
            }
        };
        Val { k: a.k * b.k, m }
    }

    /// The node of a product; 0 for the empty one.
    fn node(&mut self, m: u32) -> u32 {
        if m == 0 || self.nodes[m as usize] != 0 {
            return self.nodes[m as usize];
        }
        let list = std::mem::take(&mut self.products[m as usize]);
        let n = list.iter().copied().reduce(|a, b| self.put(Op::Mul, a, b)).expect("not empty");
        self.products[m as usize] = list;
        self.nodes[m as usize] = n;
        n
    }

    fn write(&mut self, v: Val) -> u32 {
        let n = self.node(v.m);
        if n != 0 && v.k == 1.0 {
            return n;
        }
        let k = self.tape.constant(v.k);
        if n == 0 { k } else { self.put(Op::Mul, k, n) }
    }

    /// A factor made of `key`, written by `write` unless there is one already.
    fn factor(&mut self, key: Vec<u64>, write: impl FnOnce(&mut Collapse) -> u32) -> Val {
        let n = match self.factors.get(&key) {
            Some(&n) => n,
            None => {
                let n = write(self);
                self.factors.insert(key, n);
                n
            }
        };
        Val { k: 1.0, m: self.product(vec![n]) }
    }

    fn total(&mut self, terms: &[(u32, f64)]) -> u32 {
        let mut all = None;
        for &(m, k) in terms {
            let x = self.write(Val { k, m });
            all = Some(all.map_or(x, |a| self.put(Op::Add, a, x)));
        }
        all.unwrap_or_else(|| self.tape.constant(0.0))
    }

    /// Terms of a value; `None` if it is not a sum.
    fn terms(&self, v: Val) -> Option<&Vec<(u32, f64)>> {
        match self.products[v.m as usize][..] {
            [f] => self.sums.get(&f),
            _ => None,
        }
    }

    fn sum(&mut self, a: Val, b: Val) -> Val {
        let mut all: Vec<(u32, f64)> = vec![];
        for v in [a, b] {
            match self.terms(v) {
                Some(t) if t.len() <= LONG => all.extend(t.iter().map(|&(m, k)| (m, k * v.k))),
                _ => all.push((v.m, v.k)),
            }
        }
        all.sort_by_key(|x| x.0);
        all.dedup_by(|x, into| {
            let same = x.0 == into.0;
            if same {
                into.1 += x.1;
            }
            same
        });
        all.retain(|x| x.1 != 0.0);
        let Some(&(m, k)) = all.first() else { return Val { k: 0.0, m: 0 } };
        if all.len() == 1 {
            return Val { k, m };
        }
        all.iter_mut().for_each(|x| x.1 /= k);
        let key = std::iter::once(Op::Add as u64).chain(all.iter().flat_map(|x| [x.0 as u64, rough(x.1)])).collect();
        let v = self.factor(key, |c| c.total(&all));
        let f = self.products[v.m as usize][0];
        self.sums.entry(f).or_insert(all);
        Val { k, m: v.m }
    }

    fn choice(&mut self, op: Op, mut key: Vec<u64>, x: Val, y: Val, write: impl FnOnce(&mut Collapse, u32, u32) -> u32) -> Val {
        // a positive constant comes out of a smallest, a largest and a pick alike
        let s = if x.k != 0.0 { x.k.abs() } else { 1.0 };
        let (x, y) = (Val { k: x.k / s, m: x.m }, Val { k: y.k / s, m: y.m });
        key.extend([op as u64, x.m as u64, rough(x.k), y.m as u64, rough(y.k)]);
        let v = self.factor(key, |c| {
            let (p, q) = (c.write(x), c.write(y));
            write(c, p, q)
        });
        Val { k: s, m: v.m }
    }

    /// Node `i` by its operands, whose values are known.
    fn value(&mut self, i: u32, of: &[Option<Val>]) -> Val {
        let of = |i: usize| of[i].expect("operands come first");
        let n = self.tape.nodes[i as usize];
        let (a, b) = (n.a as usize, n.b as usize);
        match n.op {
            Op::Const => Val { k: f64::from_bits(n.a as u64 | (n.b as u64) << 32), m: 0 },
            Op::Input => Val { k: 1.0, m: self.product(vec![i]) },
            Op::Mul => self.times(of(a), of(b)),
            Op::Add => self.sum(of(a), of(b)),
            Op::Sub => self.sum(of(a), Val { k: -of(b).k, m: of(b).m }),
            Op::Div => {
                let (x, y) = (of(a), of(b));
                let mut v = Val { k: x.k / y.k, m: x.m };
                for f in self.products[y.m as usize].clone() {
                    let inverse = self.factor(vec![Op::Div as u64, f as u64], |c| {
                        let one = c.tape.constant(1.0);
                        c.put(Op::Div, one, f)
                    });
                    v = self.times(v, inverse);
                }
                v
            }
            Op::Min | Op::Max => self.choice(n.op, vec![], of(a), of(b), |c, p, q| c.put(n.op, p, q)),
            Op::Pick => {
                let pair = self.tape.nodes[b];
                self.choice(n.op, vec![a as u64], of(pair.a as usize), of(pair.b as usize), |c, p, q| {
                    let pair = c.put(Op::Pair, p, q);
                    c.put(Op::Pick, n.a, pair)
                })
            }
            Op::Pair => ONE,
        }
    }

    /// Terms of the damage `out` taken `k` times: nodes and how many times each is taken. `None` if there are more than
    /// `most`.
    fn hits(&self, out: u32, k: f64, most: usize) -> Option<Vec<(u32, f64)>> {
        let (mut hits, mut open) = (vec![], vec![(out, k)]);
        while let Some((i, k)) = open.pop() {
            let n = self.tape.nodes[i as usize];
            match n.op {
                Op::Add => open.extend([(n.b, k), (n.a, k)]),
                Op::Sub => open.extend([(n.b, -k), (n.a, k)]),
                _ => hits.push((i, k)),
            }
            if hits.len() > most {
                return None;
            }
        }
        Some(hits)
    }

    /// Finds the values of `hits` and of everything they are made of.
    fn values(&mut self, hits: &[(u32, f64)], of: &mut Vec<Option<Val>>) {
        let size = self.tape.nodes.len();
        of.resize(size, None);
        let mut need = vec![false; size];
        hits.iter().for_each(|h| need[h.0 as usize] = true);
        for i in (1..size).rev() {
            let n = self.tape.nodes[i];
            need[i] &= of[i].is_none();
            if need[i] && !matches!(n.op, Op::Const | Op::Input) {
                // the comparison of a pick is not rearranged
                need[n.a as usize] |= n.op != Op::Pick;
                need[n.b as usize] = true;
            }
        }
        for i in (1..size).filter(|&i| need[i]) {
            of[i] = Some(self.value(i as u32, of));
        }
    }

    /// `rows`: products and how many times each is taken for every end.
    fn finish(&mut self, guards: &[Guard], rows: &[(u32, Vec<f64>)], ends: usize) -> Formula {
        let outs: Vec<(u32, i32)> = (0..ends)
            .map(|e| {
                let own: Vec<(u32, f64)> = rows.iter().filter(|r| r.1[e] != 0.0).map(|r| (r.0, r.1[e])).collect();
                (self.total(&own), 0)
            })
            .collect();
        compile(&self.tape.nodes, guards, &outs)
    }
}

/// The sum of `k · damage` over the formulas as one formula, for every end apart: it holds for a build only if all of them do. Stats with a
/// value in `still` are taken as numbers. `None` if it would not be at least `gain` times shorter than all of them
/// together, or if a guard is broken by `still` alone.
pub(super) fn collapse(parts: &[(&Formula, Vec<f64>)], still: &[Option<f64>], gain: usize) -> Option<Formula> {
    let mut c = Collapse::new();
    let (mut guards, mut met) = (vec![], Map::<Guard, ()>::default());
    // values of the nodes a hit has met, by node
    let mut of: Vec<Option<Val>> = vec![];
    let ends = parts.first()?.1.len();
    let mut rows: Vec<(u32, Vec<f64>)> = vec![];
    let mut row: Map<u32, usize> = Map::default();
    let was: usize = parts.iter().map(|p| p.0.steps.len() + p.0.guards.len()).sum();
    let size = |f: &Formula| f.steps.len() + f.guards.len();
    let mut early = 0;
    for (done, (f, ks)) in parts.iter().enumerate() {
        // some rotations have little in common between the rolls, and it shows early
        if done == EARLY || done == 2 * EARLY {
            let now = size(&c.finish(&guards, &rows, ends));
            if done == 2 * EARLY && gain * (now + now.saturating_sub(early) * (parts.len() - done) / EARLY) > was {
                return None;
            }
            early = now;
        }
        let at = c.copy(f, still);
        for g in &f.guards {
            let g = Guard { rel: g.rel, a: at[g.a as usize], b: at[g.b as usize] };
            if let (Some(a), Some(b)) = (c.known(g.a), c.known(g.b)) {
                if !g.rel.holds(a, b) {
                    return None;
                }
            } else if met.insert(g, ()).is_none() {
                guards.push(g);
            }
        }
        for (e, &k) in ks.iter().enumerate() {
            let out = f.outs[e.min(f.outs.len() - 1)].0;
            let hits = c.hits(at[out as usize], k, 2 * f.steps.len() + 1)?;
            c.values(&hits, &mut of);
            for (i, k) in hits {
                let v = of[i as usize].expect("known");
                let at = *row.entry(v.m).or_insert(rows.len());
                if at == rows.len() {
                    rows.push((v.m, vec![0.0; ends]));
                }
                rows[at].1[e] += k * v.k;
            }
        }
    }
    let all = c.finish(&guards, &rows, ends);
    (gain * size(&all) <= was).then_some(all)
}
