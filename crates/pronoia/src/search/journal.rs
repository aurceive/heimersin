//! Урон ротации формулой от статов сборки: каждый расклад играется один раз, дальше сборки считаются без боёв.
//!
//! Меняться могут статы от артефактов: основные и сабстаты. Оружие, сеты, созвездия и таланты — те, с которыми бой
//! сыгран. Если у сборки другой ход боя (почти всегда из-за ВЭ), формула этого расклада не годится, и расклад
//! играется заново.

use ananke_journal as engine;
use engine::journal::{self, Build, Formula};
use engine::sim::SimResult;
use rayon::prelude::*;

use super::measure::Measure;
use super::taped::measure::Measure as Taped;

/// Урон ротации по всем раскладам меры.
pub struct Journal {
    /// Формула каждого расклада.
    pub parts: Vec<Formula>,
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
        let t = Taped { d: m.d, rot: m.rot, gcsim: m.gcsim, span: m.span, rolls: m.rolls.clone(), cut: m.cut, lag: m.lag };
        let n = t.rolls.len().max(1);
        // лента своя у каждого потока, поэтому поток берёт пачку раскладов и готовит бой сам
        let step = n.div_ceil(rayon::current_num_threads()).max(1);
        let packs: Vec<SimResult<Vec<Formula>>> = (0..n).into_par_iter().step_by(step).map(|from| {
            journal::start();
            let r = record(&t, src, from..(from + step).min(n));
            journal::stop();
            r
        }).collect();
        let mut parts = Vec::with_capacity(n);
        for p in packs {
            parts.extend(p?);
        }
        Ok(Journal { parts, base: build(src)? })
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

fn record(t: &Taped, src: &str, which: std::ops::Range<usize>) -> SimResult<Vec<Formula>> {
    let root = t.fight(src)?;
    let start = journal::mark();
    let mut out = Vec::with_capacity(which.len());
    for i in which {
        let one = if t.rolls.is_empty() { t.clone() } else { Taped { rolls: vec![t.rolls[i].clone()], ..t.clone() } };
        let mut f = one.roots(&root).swap_remove(0);
        one.play(&mut f)?;
        let (frames, damage) = f.sim.result_num();
        out.push(journal::formula(damage, frames));
        drop(f);
        journal::rollback(start);
    }
    Ok(out)
}
