//! Урон ротации формулой от статов сборки: каждый расклад играется один раз, дальше сборки считаются без боёв.
//!
//! Меняться могут статы от артефактов: основные и сабстаты. Оружие, сеты, созвездия и таланты — те, с которыми бой
//! сыгран. Если у сборки другой ход боя (почти всегда из-за ВЭ), формула этого расклада не годится, и расклад
//! играется заново.

use ananke_journal as engine;
use engine::journal::{self, Formula};
pub use engine::journal::Build;
use engine::sim::SimResult;
use rayon::prelude::*;
use std::sync::Arc;

use super::measure::Measure;
use super::taped::measure::Measure as Taped;

/// Урон ротации по всем раскладам меры.
pub struct Journal {
    /// Формула каждого расклада.
    pub parts: Vec<Arc<Formula>>,
    /// Набрались ли в раскладе все ротации.
    pub whole: Vec<bool>,
    /// Сборка, с которой сыграны бои.
    pub base: Build,
}

/// Статы сборки из конфига.
pub fn build(src: &str) -> SimResult<Build> {
    journal::build(&engine::gcsl::parse(src).map_err(|e| format!("parse: {e}"))?.0)
}

impl Journal {
    /// Сыграть расклады меры `m` с конфигом `src`; расклады — параллельно.
    pub fn new(m: &Measure, src: &str) -> SimResult<Journal> {
        Journal::reusing(m, src, &[])
    }

    /// То же, но расклад, для которого годится формула из `known` (её охраны со статами `src` верны), заново не
    /// играется: ход боя в нём тот же. Записи `known` — тех же меры, ротации и снаряжения.
    pub fn reusing(m: &Measure, src: &str, known: &[Arc<Journal>]) -> SimResult<Journal> {
        let base = build(src)?;
        let t = Taped { d: m.d, rot: m.rot, gcsim: m.gcsim, span: m.span, rolls: m.rolls.clone(), cut: m.cut, lag: m.lag, tail: tail(m.tail) };
        let n = t.rolls.len().max(1);
        // лента своя у каждого потока, поэтому поток берёт пачку раскладов и готовит бой сам
        let mut buf = Vec::new();
        let mut all: Vec<Option<(Arc<Formula>, bool)>> = (0..n)
            .map(|i| known.iter().rev().find(|j| j.parts[i].damage(&base, &mut buf).is_some()).map(|j| (j.parts[i].clone(), j.whole[i])))
            .collect();
        let need: Vec<usize> = (0..n).filter(|&i| all[i].is_none()).collect();
        let step = need.len().div_ceil(rayon::current_num_threads()).max(1);
        let packs: Vec<SimResult<Vec<(Formula, bool)>>> = need.par_chunks(step).map(|which| {
            journal::start();
            let r = record(&t, src, which);
            journal::stop();
            r
        }).collect();
        let mut at = need.iter();
        for p in packs {
            for (f, w) in p? {
                all[*at.next().expect("record")] = Some((Arc::new(f), w));
            }
        }
        let (parts, whole) = all.into_iter().map(|x| x.expect("every roll")).unzip();
        Ok(Journal { parts, whole, base })
    }

    /// Урон и длина боя в каждом раскладе; `None` — ход боя мог измениться.
    pub fn each(&self, b: &Build) -> Vec<Option<(f64, i32)>> {
        let mut buf = Vec::new();
        self.parts.iter().map(|f| f.damage(b, &mut buf).map(|d| (d, f.frames))).collect()
    }
}

/// Имя стата по его номеру в сборке: герой и стат.
pub fn stat_name(src: &str, i: u32) -> String {
    let (c, s) = (i as usize / journal::STATS, i as usize % journal::STATS);
    let who = engine::gcsl::parse(src).ok().and_then(|(cfg, _)| cfg.characters.get(c).map(|c| c.key.clone()));
    format!("{} {}", who.unwrap_or_default(), engine::stats::FullStat(s as u8).name())
}

/// Правило конца боя для второй сборки того же движка.
fn tail(t: ananke::sim::rotation::Tail) -> engine::sim::rotation::Tail {
    use ananke::sim::rotation::Tail as A;
    match t {
        A::None => engine::sim::rotation::Tail::None,
        A::Hits => engine::sim::rotation::Tail::Hits,
        A::Even => engine::sim::rotation::Tail::Even,
    }
}

fn record(t: &Taped, src: &str, which: &[usize]) -> SimResult<Vec<(Formula, bool)>> {
    let root = t.fight(src)?;
    let start = journal::mark();
    let mut out = Vec::with_capacity(which.len());
    for &i in which {
        let one = if t.rolls.is_empty() { t.clone() } else { Taped { rolls: vec![t.rolls[i].clone()], ..t.clone() } };
        let mut f = one.roots(&root).swap_remove(0);
        one.play(&mut f)?;
        let (frames, damage) = f.sim.result_num();
        out.push((journal::formula(damage, frames), one.value(&f).whole));
        drop(f);
        journal::rollback(start);
    }
    Ok(out)
}
