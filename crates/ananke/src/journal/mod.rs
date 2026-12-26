//! Журнал урона: бой, записанный формулой от статов сборки.
//!
//! Бой играется один раз, как обычно, но его числа помнят, как получены ([`tape`]). После боя из ленты остаётся
//! [`Formula`]: действия, от которых зависит урон, и охраны — исходы сравнений, от которых зависит ход боя. Для другой
//! сборки формула повторяет те же действия с другими статами. Пока охраны верны, ответ равен бою до бита; если охрана
//! нарушена, ход боя мог стать другим, и формула об этом говорит.
//!
//! Есть только в крейте `ananke-journal` (возможность `journal`): обычная сборка ананке за журнал не платит.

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
#[derive(Clone, Copy, Debug)]
struct Step {
    op: Op,
    a: u32,
    b: u32,
    /// Только у [`Op::Pick`]: что выбирать.
    x: u32,
    y: u32,
}

/// Урон одного боя как формула от сборки.
#[derive(Clone, Debug)]
pub struct Formula {
    /// Места: сначала числа, затем статы, затем шаги по порядку.
    consts: Vec<f64>,
    inputs: Vec<u32>,
    steps: Vec<Step>,
    guards: Vec<Guard>,
    out: u32,
    /// Длина боя, кадры: одна, пока верны охраны.
    pub frames: i32,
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

/// Формула урона `damage` из ленты этого потока.
pub fn formula(damage: Num, frames: i32) -> Formula {
    tape::with(|t| {
        let out = if damage.id == 0 { t.constant(damage.val()) } else { damage.id };
        compile(&t.nodes, &t.guards, out, frames)
    })
}

fn compile(nodes: &[Node], guards: &[Guard], out: u32, frames: i32) -> Formula {
    // операнды стоят на ленте раньше результата, поэтому нужное отмечается одним проходом с конца
    let mut used = vec![false; nodes.len()];
    used[out as usize] = true;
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
    let (mut consts, mut inputs, mut steps) = (vec![], vec![], vec![]);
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
            Step { op: n.op, a: s(cmp.a), b: s(cmp.b), x: s(pair.a), y: s(pair.b) }
        } else {
            Step { op: n.op, a: s(n.a), b: s(n.b), x: 0, y: 0 }
        });
    }
    let guards = guards.iter().map(|g| Guard { rel: g.rel, a: at[g.a as usize], b: at[g.b as usize] }).collect();
    Formula { consts, inputs, steps, guards, out: at[out as usize], frames }
}

impl Formula {
    /// Урон боя для сборки. `None` — охрана нарушена: ход боя мог измениться, нужен новый бой.
    /// `buf` — место под промежуточные числа, чтобы не выделять его каждый раз.
    pub fn damage(&self, b: &Build, buf: &mut Vec<f64>) -> Option<f64> {
        self.run(b, buf);
        self.guards.iter().all(|g| g.rel.holds(buf[g.a as usize], buf[g.b as usize])).then(|| buf[self.out as usize])
    }

    fn run(&self, b: &Build, v: &mut Vec<f64>) {
        v.clear();
        v.reserve(self.consts.len() + self.inputs.len() + self.steps.len());
        v.extend_from_slice(&self.consts);
        v.extend(self.inputs.iter().map(|&i| b[i as usize]));
        for s in &self.steps {
            let (x, y) = (v[s.a as usize], v[s.b as usize]);
            v.push(match s.op {
                Op::Add => x + y,
                Op::Sub => x - y,
                Op::Mul => x * y,
                Op::Div => x / y,
                Op::Min => x.min(y),
                Op::Max => x.max(y),
                Op::Pick => v[if x < y { s.x } else { s.y } as usize],
                Op::Const | Op::Input | Op::Pair => unreachable!(),
            });
        }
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
                used[s.a as usize] = true;
                used[s.b as usize] = true;
                if s.op == Op::Pick {
                    used[s.x as usize] = true;
                    used[s.y as usize] = true;
                }
            }
        }
        (0..self.inputs.len()).filter(|i| used[c + i]).map(|i| self.inputs[i]).filter(|&i| b[i as usize] != 0.0).collect()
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
