//! Артефакты под ротацию по журналу урона ([`super::journal`]).
//!
//! Подъём по тем же ходам, что у `artsearch`: ролл из сабстата в сабстат, смена основного стата. Но новый бой нужен
//! только ходам, которые меняют ход боя, — ВЭ и крит. шанс носителя «Фавония». Остальные считает формула, а её
//! производные подсказывают, какие из них пробовать первыми.
//!
//! Итог — местный оптимум: ни один ход его не улучшает на тех же раскладах. Это не доказательство лучшей сборки.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use ananke::gcsl::names::Stat;
use ananke::stats::FULL_STATS;
use rayon::prelude::*;

use super::journal::{Build, Journal, Look, SURE, build, dps};
use super::measure::{FAILED, Measure, Outcome, best_end};
use crate::build::{Art, TeamConfig};
use crate::kqms::{CIRCLET, SANDS, sub};

/// От чего зависит ход боя: у каждого героя роллы ВЭ и пески ВЭ, у носителя «Фавония» — ещё крит. шанс.
type Course = Vec<[u8; 4]>;

/// Оценка сборок отряда с одной ротацией, оружием и сетами.
pub struct Scorer<'a> {
    pub m: &'a Measure,
    pub team: &'a TeamConfig,
    favonius: Vec<bool>,
    /// Stats that are the same in all builds with one course of the fight.
    still: Vec<bool>,
    /// Whether the formulas of this rotation are worth collapsing, as far as is known.
    worth: AtomicBool,
    /// Статы героев без артефактов.
    bare: Build,
    known: Mutex<HashMap<Course, Arc<Journal>>>,
    /// Сколько раз записан журнал и сколько сборок посчитано.
    pub made: Mutex<(usize, usize)>,
}

/// Сколько памяти держать под записи одного подбора; сверх этого записи забываются.
const KEEP: usize = 64 << 20;

impl<'a> Scorer<'a> {
    pub fn new(m: &'a Measure, team: &'a TeamConfig, arts: &[Art]) -> Result<Scorer<'a>, String> {
        let text = team.text(arts);
        let f = m.fight(&text)?;
        let favonius: Vec<bool> = f.sim.chars.iter().map(|c| c.weapon.key.starts_with("favonius")).collect();
        let mut bare = build(&text)?;
        for (c, a) in arts.iter().enumerate() {
            for (s, v) in a.stats().iter().enumerate() {
                bare[c * FULL_STATS + s] -= v;
            }
        }
        let at = |k: &str| Stat::from_name(k).expect("stat").0 as usize;
        let still = (0..bare.len()).map(|i| i % FULL_STATS == at("er") || i % FULL_STATS == at("cr") && favonius[i / FULL_STATS]).collect();
        Ok(Scorer { m, team, favonius, still, worth: AtomicBool::new(true), bare, known: Mutex::default(), made: Mutex::default() })
    }

    fn course(&self, arts: &[Art]) -> Course {
        let (er, cr) = (sub("er").expect("er"), sub("cr").expect("cr"));
        arts.iter()
            .zip(&self.favonius)
            .map(|(a, &f)| [a.free[er], (SANDS[a.sands as usize] == "er") as u8, if f { a.free[cr] } else { 0 }, (f && CIRCLET[a.circlet as usize] == "cr") as u8])
            .collect()
    }

    fn stats(&self, arts: &[Art]) -> Build {
        let mut b = self.bare.clone();
        for (c, a) in arts.iter().enumerate() {
            for (s, v) in a.stats().iter().enumerate() {
                b[c * FULL_STATS + s] += v;
            }
        }
        b
    }

    /// Журнал для хода боя этой сборки; `None` — ротация с ней не играется.
    fn journal(&self, arts: &[Art]) -> Option<Arc<Journal>> {
        let k = self.course(arts);
        if let Some(j) = self.known.lock().unwrap().get(&k) {
            return Some(j.clone());
        }
        self.record(arts, k)
    }

    /// Records the fights of `arts` anew where the formulas no longer hold for them. A team whose fight depends on HP
    /// (Furina, Hu Tao) leaves the recorded course after a few steps, and without this every later build would be fought.
    fn renew(&self, arts: &[Art]) {
        let k = self.course(arts);
        let Some(j) = self.known.lock().unwrap().get(&k).cloned() else { return };
        if j.each(&self.stats(arts)).iter().any(Option::is_none) {
            self.record(arts, k);
        }
    }

    fn record(&self, arts: &[Art], k: Course) -> Option<Arc<Journal>> {
        let old: Vec<Arc<Journal>> = self.known.lock().unwrap().values().cloned().collect();
        let j = Arc::new(Journal::reusing(self.m, &self.team.text(arts), &old).ok()?);
        let mut all = self.known.lock().unwrap();
        if all.values().map(|j| j.bytes()).sum::<usize>() + j.bytes() > KEEP {
            all.clear();
        }
        all.insert(k, j.clone());
        self.made.lock().unwrap().0 += 1;
        Some(j)
    }

    /// Оценка сборки — та же мера, что у боя; `grad` — производные DPS по статам.
    pub fn score(&self, arts: &[Art], mut grad: Option<&mut [f64]>) -> f64 {
        let Some(j) = self.journal(arts) else { return FAILED };
        self.made.lock().unwrap().1 += 1;
        let b = self.stats(arts);
        let (mut buf, mut adj) = (Vec::new(), Vec::new());
        let (mut roots, slow) = (None, grad.is_some());
        let n = j.parts.len() as f64;
        let all: Vec<Option<Outcome>> = j.parts.iter().enumerate().map(|(i, f)| {
            match dps(f, &b, &mut buf) {
                Some(dps) => Some(Outcome { dps, whole: j.whole[i] }),
                // ход боя мог измениться: этот расклад играется заново
                None => {
                    let r = roots.get_or_insert_with(|| self.m.fight(&self.team.text(arts)).map(|f| self.m.roots(&f)).unwrap_or_default());
                    r.get(i).and_then(|f| self.m.outcome(f.clone()))
                }
            }
        }).collect();
        if let Some(g) = grad.as_deref_mut() {
            let e = best_end(&all.iter().flatten().map(|o| o.dps).collect::<Vec<_>>()).0;
            j.parts.iter().for_each(|f| _ = f.gradient(&b, e, 60.0 / f.frames(e).max(1) as f64 / n, g, &mut buf, &mut adj));
        }
        let v = Measure::mean(all);
        if roots.is_none() && !slow && self.worth.load(Ordering::Relaxed) && !j.count(&b, &self.still) {
            self.worth.store(false, Ordering::Relaxed);
        }
        v
    }

    /// The score to within [`SURE`], fast if the formulas are collapsed already; and whether it is exact.
    fn about(&self, arts: &[Art]) -> (f64, bool) {
        let known = self.known.lock().unwrap().get(&self.course(arts)).cloned();
        if let Some(Look::About(v)) = known.map(|j| j.look(&self.stats(arts), &mut Vec::new())) {
            self.made.lock().unwrap().1 += 1;
            return (v, false);
        }
        (self.score(arts, None), true)
    }

    /// The best of the moves `list` from `arts` if it is better than `cur`. What the table leaves undecided is counted by
    /// the formulas, so the answer is the same as without the table.
    fn best(&self, arts: &[Art], list: &[Move], cur: f64) -> Option<(f64, Move)> {
        let mut all: Vec<(f64, bool, Move)> = list
            .par_iter()
            .map(|&x| {
                let (v, exact) = self.about(&with(arts, x));
                (v, exact, x)
            })
            .collect();
        let top = all.iter().fold(cur * (1.0 + 1e-9), |a, x| a.max(x.0)) * (1.0 - SURE);
        let exact = |x: &mut (f64, bool, Move)| {
            let was = std::mem::replace(&mut x.0, self.score(&with(arts, x.2), None));
            x.1 = true;
            (x.0 / was - 1.0).abs() < SURE
        };
        let good = all.par_iter_mut().filter(|x| !x.1 && x.0 >= top).map(&exact).reduce(|| true, |a, b| a && b);
        if !good {
            // must not happen; the formulas are right in any case
            all.par_iter_mut().filter(|x| !x.1).for_each(|x| _ = exact(x));
        }
        let (v, _, x) = all.into_iter().max_by(|a, b| a.0.total_cmp(&b.0).then(b.2.cmp(&a.2)))?;
        better(v, cur).then_some((v, x))
    }
}

/// A change of one character's artifacts.
type Move = (usize, Art);

fn with(arts: &[Art], (c, a): Move) -> Vec<Art> {
    let mut x = arts.to_vec();
    x[c] = a;
    x
}

fn better(v: f64, cur: f64) -> bool {
    v > cur * (1.0 + 1e-9) || (cur == FAILED && v > cur)
}

/// Сколько ходов, обещанных производными, считать точно, прежде чем проверять все.
const PROMISING: usize = 16;

/// Подъём от `arts`. `er` — у кого роллы ВЭ заданы (песков ВЭ тогда нет); `say` — что делать с каждым шагом: новая
/// оценка, герой и его сборка.
pub fn climb(s: &Scorer, arts: &mut Vec<Art>, er: &[Option<u8>], say: &mut dyn FnMut(f64, usize, &Art)) -> f64 {
    let e = sub("er").expect("er");
    climb_by(s, arts, &|c, b| er[c].is_none_or(|k| b.free[e] == k && SANDS[b.sands as usize] != "er"), say)
}

/// The climb that makes only the moves `ok` allows: a character and their new build.
pub fn climb_among(s: &Scorer, arts: &mut Vec<Art>, ok: &dyn Fn(usize, &Art) -> bool) -> f64 {
    climb_by(s, arts, ok, &mut |_, _, _| {})
}

fn climb_by(s: &Scorer, arts: &mut Vec<Art>, ok: &dyn Fn(usize, &Art) -> bool, say: &mut dyn FnMut(f64, usize, &Art)) -> f64 {
    let mut cur = s.score(arts, None);
    loop {
        let here = s.course(arts);
        let all: Vec<Move> = arts
            .iter()
            .enumerate()
            .flat_map(|(c, a)| {
                let free = s.team.fixed[c].is_none();
                a.moves().into_iter().filter(move |_| free).filter(move |b| ok(c, b)).map(move |b| (c, b))
            })
            .collect();
        let (same, other): (Vec<_>, Vec<_>) = all.into_iter().partition(|&m| s.course(&with(arts, m)) == here);
        // что обещают производные
        s.renew(arts);
        let mut g = vec![0.0; s.bare.len()];
        s.score(arts, Some(&mut g));
        let mut rated: Vec<(f64, Move)> = same
            .into_iter()
            .map(|(c, a)| {
                let (x, y) = (a.stats(), arts[c].stats());
                ((0..x.len()).map(|k| g[c * x.len() + k] * (x[k] - y[k])).sum(), (c, a))
            })
            .collect();
        rated.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let same: Vec<Move> = rated.into_iter().map(|x| x.1).collect();
        let (first, rest) = same.split_at(PROMISING.min(same.len()));
        let mut step = |list: &[Move]| {
            let Some((v, (c, a))) = s.best(arts, list, cur) else { return false };
            cur = v;
            arts[c] = a;
            say(v, c, &a);
            true
        };
        // сначала дешёвые ходы, другой ход боя — когда они кончились
        if !step(first) && !step(rest) && !step(&other) {
            return cur;
        }
    }
}
