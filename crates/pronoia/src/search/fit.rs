//! Артефакты под ротацию по журналу урона ([`super::journal`]).
//!
//! Подъём по тем же ходам, что у `artsearch`: ролл из сабстата в сабстат, смена основного стата. Но новый бой нужен
//! только ходам, которые меняют ход боя, — ВЭ и крит. шанс носителя «Фавония». Остальные считает формула, а её
//! производные подсказывают, какие из них пробовать первыми.
//!
//! Итог — местный оптимум: ни один ход его не улучшает на тех же раскладах. Это не доказательство лучшей сборки.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use rayon::prelude::*;

use super::journal::{Build, Journal, build};
use super::measure::{FAILED, Measure, Outcome};
use crate::build::{Art, Squad};
use crate::kqms::{CIRCLET, SANDS, sub};

/// От чего зависит ход боя: у каждого героя роллы ВЭ и пески ВЭ, у носителя «Фавония» — ещё крит. шанс.
type Course = Vec<[u8; 4]>;

/// Оценка сборок отряда с одной ротацией, оружием и сетами.
pub struct Scorer<'a> {
    pub m: &'a Measure,
    pub squad: &'a Squad,
    favonius: Vec<bool>,
    /// Статы героев без артефактов.
    bare: Build,
    known: Mutex<HashMap<Course, Arc<Journal>>>,
    /// Сколько раз записан журнал и сколько сборок посчитано.
    pub made: Mutex<(usize, usize)>,
}

/// Сколько памяти держать под записи одного подбора; сверх этого записи забываются.
const KEEP: usize = 64 << 20;

impl<'a> Scorer<'a> {
    pub fn new(m: &'a Measure, squad: &'a Squad, arts: &[Art]) -> Result<Scorer<'a>, String> {
        let text = squad.text(arts);
        let f = m.fight(&text)?;
        let favonius = f.sim.chars.iter().map(|c| c.weapon.key.starts_with("favonius")).collect();
        let mut bare = build(&text)?;
        for (c, a) in arts.iter().enumerate() {
            for (s, v) in a.stats().iter().enumerate() {
                bare[c * ananke::stats::FULL_STATS + s] -= v;
            }
        }
        Ok(Scorer { m, squad, favonius, bare, known: Mutex::default(), made: Mutex::default() })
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
                b[c * ananke::stats::FULL_STATS + s] += v;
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

    /// Records the fights of `arts` anew where the formulas no longer hold for them. A squad whose fight depends on HP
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
        let j = Arc::new(Journal::reusing(self.m, &self.squad.text(arts), &old).ok()?);
        let mut all = self.known.lock().unwrap();
        let size = |j: &Journal| j.parts.iter().map(|f| f.bytes()).sum::<usize>();
        if all.values().map(|j| size(j)).sum::<usize>() + size(&j) > KEEP {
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
        let mut roots = None;
        let n = j.parts.len() as f64;
        Measure::mean(j.parts.iter().enumerate().map(|(i, f)| {
            let k = 60.0 / f.frames.max(1) as f64;
            let d = match grad.as_deref_mut() {
                Some(g) => f.gradient(&b, k / n, g, &mut buf, &mut adj),
                None => f.damage(&b, &mut buf),
            };
            match d {
                Some(d) => Some(Outcome { value: d * k, whole: j.whole[i] }),
                // ход боя мог измениться: этот расклад играется заново
                None => {
                    let r = roots.get_or_insert_with(|| self.m.fight(&self.squad.text(arts)).map(|f| self.m.roots(&f)).unwrap_or_default());
                    r.get(i).and_then(|f| self.m.outcome(f.clone()))
                }
            }
        }))
    }
}

/// Сколько ходов, обещанных производными, считать точно, прежде чем проверять все.
const PROMISING: usize = 16;

/// Подъём от `arts`. `er` — у кого роллы ВЭ заданы (песков ВЭ тогда нет); `say` — что делать с каждым шагом: новая
/// оценка, герой и его сборка.
pub fn climb(s: &Scorer, arts: &mut Vec<Art>, er: &[Option<u8>], say: &mut dyn FnMut(f64, usize, &Art)) -> f64 {
    let e = sub("er").expect("er");
    let mut cur = s.score(arts, None);
    let with = |arts: &[Art], (c, a): (usize, Art)| {
        let mut x = arts.to_vec();
        x[c] = a;
        x
    };
    let better = |v: f64, cur: f64| v > cur * (1.0 + 1e-9) || (cur == FAILED && v > cur);
    let try_all = |arts: &[Art], list: &[(usize, Art)]| -> Option<(f64, (usize, Art))> {
        list.par_iter().map(|&m| (s.score(&with(arts, m), None), m)).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)))
    };
    loop {
        let here = s.course(arts);
        let all: Vec<(usize, Art)> = arts
            .iter()
            .enumerate()
            .flat_map(|(c, a)| {
                let ok = move |b: &Art| er[c].is_none_or(|k| b.free[e] == k && SANDS[b.sands as usize] != "er");
                let free = s.squad.fixed[c].is_none();
                a.moves().into_iter().filter(move |_| free).filter(ok).map(move |b| (c, b))
            })
            .collect();
        let (same, other): (Vec<_>, Vec<_>) = all.into_iter().partition(|&m| s.course(&with(arts, m)) == here);
        // что обещают производные
        s.renew(arts);
        let mut g = vec![0.0; s.bare.len()];
        s.score(arts, Some(&mut g));
        let mut rated: Vec<(f64, (usize, Art))> = same
            .into_iter()
            .map(|(c, a)| {
                let (x, y) = (a.stats(), arts[c].stats());
                ((0..x.len()).map(|k| g[c * x.len() + k] * (x[k] - y[k])).sum(), (c, a))
            })
            .collect();
        rated.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let same: Vec<(usize, Art)> = rated.into_iter().map(|x| x.1).collect();
        let (first, rest) = same.split_at(PROMISING.min(same.len()));
        let mut step = |list: &[(usize, Art)]| match try_all(arts, list) {
            Some((v, (c, a))) if better(v, cur) => {
                cur = v;
                arts[c] = a;
                say(v, c, &a);
                true
            }
            _ => false,
        };
        // сначала дешёвые ходы, другой ход боя — когда они кончились
        if !step(first) && !step(rest) && !step(&other) {
            return cur;
        }
    }
}
