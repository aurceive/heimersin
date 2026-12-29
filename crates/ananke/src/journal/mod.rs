//! Журнал урона: бой, записанный формулой от статов сборки.
//!
//! Бой играется один раз, как обычно, но его числа помнят, как получены ([`tape`]). После боя из ленты остаётся
//! [`Formula`]: действия, от которых зависит урон, и охраны — исходы сравнений, от которых зависит ход боя. Для другой
//! сборки формула повторяет те же действия с другими статами. Пока охраны верны, ответ равен бою до бита; если охрана
//! нарушена, ход боя мог стать другим, и формула об этом говорит.
//!
//! Есть только в крейте `ananke-journal` (возможность `journal`): обычная сборка ананке за журнал не платит.

mod table;
pub mod tape;

use crate::num::Real;
use tape::{Guard, Node, Num, Op};

/// Статы сборки: `герой · STATS + стат`, как их даёт [`crate::stats::base`].
pub type Build = Vec<f64>;

/// Статы отряда из конфига.
pub fn build(cfg: &crate::gcsl::config::Config) -> Result<Build, String> {
    let mut v = Vec::with_capacity(cfg.characters.len() * STATS);
    for c in &cfg.characters {
        v.extend(crate::stats::base(c)?.stats);
    }
    Ok(v)
}

/// Шаг формулы: действие и номера мест.
///
/// Действие — старшие 4 бита `a`. У [`Op::Pick`] вместо мест номер в [`Formula::picks`].
#[derive(Clone, Copy, Debug)]
struct Step {
    a: u32,
    b: u32,
}

const LOW: u32 = (1 << 28) - 1;

impl Step {
    fn new(op: Op, a: u32, b: u32) -> Step {
        assert!(a <= LOW, "journal: formula is too long");
        Step { a: (op as u32) << 28 | a, b }
    }
    #[inline(always)]
    fn op(self) -> u32 {
        self.a >> 28
    }
    #[inline(always)]
    fn at(self) -> (usize, usize) {
        ((self.a & LOW) as usize, self.b as usize)
    }
}

const ADD: u32 = Op::Add as u32;
const SUB: u32 = Op::Sub as u32;
const MUL: u32 = Op::Mul as u32;
const DIV: u32 = Op::Div as u32;
const MIN: u32 = Op::Min as u32;
const MAX: u32 = Op::Max as u32;

/// The result of an action on two numbers; a pick is not one.
#[inline(always)]
fn act(op: u32, x: f64, y: f64) -> f64 {
    match op {
        ADD => x + y,
        SUB => x - y,
        MUL => x * y,
        DIV => x / y,
        MIN => x.min(y),
        _ => x.max(y),
    }
}

/// Урон одного боя как формула от сборки.
#[derive(Clone, Debug)]
pub struct Formula {
    /// Места: сначала числа, затем статы, затем шаги по порядку.
    consts: Vec<f64>,
    inputs: Vec<u32>,
    steps: Vec<Step>,
    /// Выборы: если первое место меньше второго — третье, иначе четвёртое.
    picks: Vec<[u32; 4]>,
    guards: Vec<Guard>,
    /// The damage by every possible end of the fight and the length of the fight then, frames: they stay while the guards hold.
    outs: Vec<(u32, i32)>,
}

/// Место на ленте после подготовки боя: к нему возвращаются перед каждым следующим боем.
pub use tape::{Mark, STATS};

/// Начать ленту в этом потоке: до создания боя.
pub fn start() {
    tape::start();
}
pub fn stop() {
    tape::stop();
}
pub fn mark() -> Mark {
    tape::with(|t| t.mark())
}
pub fn rollback(m: Mark) {
    tape::with(|t| t.rollback(m));
}

/// The formula of a fight from the tape of this thread, by its possible ends: frames and damage
/// ([`crate::sim::Sim::results`]).
pub fn formula(ends: &[(i32, Num)]) -> Formula {
    tape::with(|t| {
        let outs: Vec<(u32, i32)> = ends.iter().map(|&(f, d)| (if d.id == 0 { t.constant(d.val()) } else { d.id }, f)).collect();
        compile(&t.nodes, &t.guards, &outs)
    })
}

fn compile(nodes: &[Node], guards: &[Guard], outs: &[(u32, i32)]) -> Formula {
    // операнды стоят на ленте раньше результата, поэтому нужное отмечается одним проходом с конца
    let mut used = vec![false; nodes.len()];
    outs.iter().for_each(|o| used[o.0 as usize] = true);
    for g in guards {
        used[g.a as usize] = true;
        used[g.b as usize] = true;
    }
    for i in (1..nodes.len()).rev() {
        let n = nodes[i];
        if used[i] && !matches!(n.op, Op::Const | Op::Input) {
            used[n.a as usize] = true;
            used[n.b as usize] = true;
        }
    }
    let mut at = vec![0u32; nodes.len()];
    let (mut consts, mut inputs, mut steps, mut picks) = (vec![], vec![], vec![], vec![]);
    for (i, n) in nodes.iter().enumerate().filter(|(i, n)| used[*i] && n.op == Op::Const) {
        at[i] = consts.len() as u32;
        consts.push(f64::from_bits(n.a as u64 | (n.b as u64) << 32));
    }
    for (i, n) in nodes.iter().enumerate().filter(|(i, n)| used[*i] && n.op == Op::Input) {
        at[i] = (consts.len() + inputs.len()) as u32;
        inputs.push(n.a);
    }
    let first = (consts.len() + inputs.len()) as u32;
    for (i, n) in nodes.iter().enumerate().skip(1) {
        if !used[i] || matches!(n.op, Op::Const | Op::Input | Op::Pair) {
            continue;
        }
        at[i] = first + steps.len() as u32;
        let s = |k: u32| at[k as usize];
        steps.push(if n.op == Op::Pick {
            let (cmp, pair) = (nodes[n.a as usize], nodes[n.b as usize]);
            picks.push([s(cmp.a), s(cmp.b), s(pair.a), s(pair.b)]);
            Step::new(n.op, picks.len() as u32 - 1, 0)
        } else {
            Step::new(n.op, s(n.a), s(n.b))
        });
    }
    let guards = guards.iter().map(|g| Guard { rel: g.rel, a: at[g.a as usize], b: at[g.b as usize] }).collect();
    steps.shrink_to_fit();
    Formula { consts, inputs, steps, picks, guards, outs: outs.iter().map(|o| (at[o.0 as usize], o.1)).collect() }
}

impl Formula {
    /// The sum of `k · damage` over `parts` as one short formula ([`table`]): equal to theirs but for rounding, and holds
    /// for a build exactly when all of them do. Every part has a `k` for each end, and the table has as many ends.
    /// It is good only for builds whose stats are the numbers in `still` where there
    /// is one. `None` if it would not be `gain` times shorter than all of them together.
    pub fn collapse(parts: &[(&Formula, Vec<f64>)], still: &[Option<f64>], gain: usize) -> Option<Formula> {
        table::collapse(parts, still, gain)
    }

    /// Урон боя для сборки, by its first end. `None` — охрана нарушена: ход боя мог измениться, нужен новый бой.
    /// `buf` — место под промежуточные числа, чтобы не выделять его каждый раз; [`Formula::by`] reads the other ends from it.
    pub fn damage(&self, b: &Build, buf: &mut Vec<f64>) -> Option<f64> {
        self.run(b, buf);
        self.guards.iter().all(|g| g.rel.holds(buf[g.a as usize], buf[g.b as usize])).then(|| self.by(0, buf))
    }

    /// The damage by end `e`, from the numbers [`Formula::damage`] left in `buf`. A fight with fewer ends has the last one
    /// for the rest.
    pub fn by(&self, e: usize, buf: &[f64]) -> f64 {
        buf[self.outs[e.min(self.outs.len() - 1)].0 as usize]
    }

    /// The length of the fight with end `e`, frames.
    pub fn frames(&self, e: usize) -> i32 {
        self.outs[e.min(self.outs.len() - 1)].1
    }

    /// How many ends the fight may have.
    pub fn ends(&self) -> usize {
        self.outs.len()
    }

    /// Место, которое выбирает выбор `k`.
    fn picked(&self, k: usize, v: &[f64]) -> usize {
        let [a, b, x, y] = self.picks[k];
        if v[a as usize] < v[b as usize] { x as usize } else { y as usize }
    }

    fn run(&self, b: &Build, v: &mut Vec<f64>) {
        v.clear();
        v.reserve(self.consts.len() + self.inputs.len() + self.steps.len());
        v.extend_from_slice(&self.consts);
        v.extend(self.inputs.iter().map(|&i| b[i as usize]));
        for s in &self.steps {
            let (p, q) = s.at();
            let (x, y) = (v[p], v[q]);
            v.push(if s.op() == Op::Pick as u32 { v[self.picked(p, v)] } else { act(s.op(), x, y) });
        }
    }

    /// Урон by end `e` и его производные по статам, умноженные на `k`: прибавляются к `grad` (номера — как в сборке).
    pub fn gradient(&self, b: &Build, e: usize, k: f64, grad: &mut [f64], buf: &mut Vec<f64>, adj: &mut Vec<f64>) -> Option<f64> {
        self.damage(b, buf)?;
        let d = self.by(e, buf);
        adj.clear();
        adj.resize(buf.len(), 0.0);
        adj[self.outs[e.min(self.outs.len() - 1)].0 as usize] = k;
        let first = self.consts.len() + self.inputs.len();
        for (i, s) in self.steps.iter().enumerate().rev() {
            let w = adj[first + i];
            if w == 0.0 {
                continue;
            }
            let (p, q) = s.at();
            let (x, y) = (buf[p], buf[q]);
            match s.op() {
                ADD => {
                    adj[p] += w;
                    adj[q] += w;
                }
                SUB => {
                    adj[p] += w;
                    adj[q] -= w;
                }
                MUL => {
                    adj[p] += w * y;
                    adj[q] += w * x;
                }
                DIV => {
                    adj[p] += w / y;
                    adj[q] -= w * x / (y * y);
                }
                MIN => adj[if x <= y { p } else { q }] += w,
                MAX => adj[if x >= y { p } else { q }] += w,
                _ => adj[self.picked(p, buf)] += w,
            }
        }
        for (i, &s) in self.inputs.iter().enumerate() {
            grad[s as usize] += adj[self.consts.len() + i];
        }
        Some(d)
    }

    /// От каких статов зависит первая нарушенная охрана: из-за чего для этой сборки нужен новый бой. Пусто — охраны верны.
    pub fn why(&self, b: &Build) -> Vec<u32> {
        let mut v = Vec::new();
        self.run(b, &mut v);
        let Some(g) = self.guards.iter().find(|g| !g.rel.holds(v[g.a as usize], v[g.b as usize])) else { return vec![] };
        let (c, first) = (self.consts.len(), self.consts.len() + self.inputs.len());
        let mut used = vec![false; v.len()];
        used[g.a as usize] = true;
        used[g.b as usize] = true;
        for i in (0..self.steps.len()).rev().filter(|i| i + first < v.len()) {
            if used[first + i] {
                let s = self.steps[i];
                let (p, q) = s.at();
                if s.op() == Op::Pick as u32 {
                    self.picks[p].iter().for_each(|&k| used[k as usize] = true);
                } else {
                    used[p] = true;
                    used[q] = true;
                }
            }
        }
        (0..self.inputs.len()).filter(|i| used[c + i]).map(|i| self.inputs[i]).filter(|&i| b[i as usize] != 0.0).collect()
    }

    /// Память под формулу, байты.
    pub fn bytes(&self) -> usize {
        self.consts.len() * 8 + self.inputs.len() * 4 + self.steps.len() * 8 + self.picks.len() * 16 + self.guards.len() * 12
    }

    /// Действий и охран.
    pub fn size(&self) -> (usize, usize) {
        (self.steps.len(), self.guards.len())
    }

    /// Какие статы входят в урон или в охраны.
    pub fn inputs(&self) -> &[u32] {
        &self.inputs
    }
}
