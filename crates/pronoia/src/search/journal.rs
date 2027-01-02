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
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use super::measure::{Dps, FAILED, Measure, Outcome, best_end};
use super::taped::measure::Measure as Taped;

/// Урон ротации по всем раскладам меры.
pub struct Journal {
    /// Формула каждого расклада.
    pub parts: Vec<Arc<Formula>>,
    /// Набрались ли в раскладе все ротации.
    pub whole: Vec<bool>,
    /// Сборка, с которой сыграны бои.
    pub base: Build,
    /// All the formulas collapsed into one, once enough builds are counted, if that pays.
    table: OnceLock<Table>,
    counted: AtomicUsize,
}

struct Table {
    mean: Formula,
    /// Stats the table was made for.
    still: Vec<Option<f64>>,
}

/// How many builds to count by the formulas themselves before collapsing them: collapsing takes about as long.
const WORTH: usize = 24;
/// How many times shorter the table has to be.
const GAIN: usize = 6;
/// The table differs from the formulas only by rounding, less than this share by a wide margin. Whatever is decided by a
/// smaller difference has to be counted by the formulas.
pub const SURE: f64 = 1e-10;

/// What the table says about a build.
pub enum Look {
    /// The mean, to within [`SURE`].
    About(f64),
    /// Some fight may go another way.
    Broken,
    /// There is no table for this build.
    Unknown,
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
        let t = Taped { d: m.d, rot: m.rot, gcsim: m.gcsim, span: m.span, rolls: m.rolls.clone(), cut: m.cut, lag: m.lag, tail: tail(m.tail), hp: hp(m.hp) };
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
        Ok(Journal { parts, whole, base, table: OnceLock::new(), counted: AtomicUsize::new(0) })
    }

    /// The mean over the fights, equal to that of the fights to the bit; `None` if some fight may go another way.
    pub fn mean(&self, b: &Build, buf: &mut Vec<f64>) -> Option<f64> {
        let mut v = Vec::with_capacity(self.parts.len());
        for (f, &whole) in self.parts.iter().zip(&self.whole) {
            v.push(Some(Outcome { dps: dps(f, b, buf)?, whole }));
        }
        Some(Measure::mean(v))
    }

    /// The same by the table, if there is one yet: much faster, but only to within [`SURE`].
    pub fn look(&self, b: &Build, buf: &mut Vec<f64>) -> Look {
        let Some(t) = self.table.get() else { return Look::Unknown };
        if t.still.iter().zip(b).any(|(s, x)| s.is_some_and(|s| s.to_bits() != x.to_bits())) {
            return Look::Unknown;
        }
        t.mean.damage(b, buf).map_or(Look::Broken, |_| Look::About((0..t.mean.ends()).map(|e| t.mean.by(e, buf)).fold(f64::MIN, f64::max)))
    }

    /// One more build is counted by the formulas. After enough of them the table is made, for builds that have the same
    /// stats as `b` wherever `still` says so. `false` if it is not worth it: then it is not for the other records of the
    /// same rotation either.
    pub fn count(&self, b: &Build, still: &[bool]) -> bool {
        if self.counted.fetch_add(1, Ordering::Relaxed) + 1 != WORTH {
            return true;
        }
        let still: Vec<Option<f64>> = b.iter().zip(still).map(|(x, s)| s.then_some(*x)).collect();
        let n = self.parts.len() as f64;
        let ends = self.parts.iter().map(|f| f.ends()).max().unwrap_or(1);
        let parts: Vec<(&Formula, Vec<f64>)> = self.parts.iter().map(|f| (&**f, (0..ends).map(|e| 60.0 / f.frames(e).max(1) as f64 / n).collect())).collect();
        // a build that fails too often has no mean to look up, and says nothing about the others
        if Measure::mean(self.whole.iter().map(|&whole| Some(Outcome { dps: Dps::default(), whole }))) == FAILED {
            return true;
        }
        let Some(mean) = Formula::collapse(&parts, &still, GAIN) else { return false };
        let _ = self.table.set(Table { mean, still });
        true
    }

    /// Memory for the formulas, bytes.
    pub fn bytes(&self) -> usize {
        let table = self.table.get().map_or(0, |t| t.mean.bytes());
        self.parts.iter().map(|f| f.bytes()).sum::<usize>() + table
    }

    /// The possible ends of the fight in every roll, frames and damage; `None` — ход боя мог измениться.
    pub fn each(&self, b: &Build) -> Vec<Option<Vec<(i32, f64)>>> {
        let mut buf = Vec::new();
        self.parts.iter().map(|f| f.damage(b, &mut buf).map(|_| (0..f.ends()).map(|e| (f.frames(e), f.by(e, &buf))).collect())).collect()
    }

    /// The derivatives of the mean DPS by the stats, added to `grad`; `false` if some fight may go another way.
    pub fn gradient(&self, b: &Build, grad: &mut [f64], buf: &mut Vec<f64>) -> bool {
        let Some(all) = self.parts.iter().map(|f| dps(f, b, buf)).collect::<Option<Vec<Dps>>>() else { return false };
        let (e, n, mut adj) = (best_end(&all).0, all.len() as f64, vec![]);
        self.parts.iter().for_each(|f| _ = f.gradient(b, e, 60.0 / f.frames(e).max(1) as f64 / n, grad, buf, &mut adj));
        true
    }
}

/// The DPS of one fight by its formula; `None` if it may go another way.
pub fn dps(f: &Formula, b: &Build, buf: &mut Vec<f64>) -> Option<Dps> {
    f.damage(b, buf)?;
    Some(std::array::from_fn(|e| f.by(e, buf) * 60.0 / f.frames(e).max(1) as f64))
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
        A::Best => engine::sim::rotation::Tail::Best,
    }
}

fn hp(h: ananke::sim::enemy::Hp) -> engine::sim::enemy::Hp {
    use ananke::sim::enemy::Hp as A;
    match h {
        A::Full => engine::sim::enemy::Hp::Full,
        A::Pool(x) => engine::sim::enemy::Hp::Pool(x),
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
        out.push((journal::formula(&f.sim.results()), one.value(&f).whole));
        drop(f);
        journal::rollback(start);
    }
    Ok(out)
}
