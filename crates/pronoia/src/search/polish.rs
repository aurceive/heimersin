//! Спуск по правкам круга, применённым сразу ко многим кругам (docs/search/solve.md).
//!
//! Круги ротации одинаковы, отличаться может только первый (docs/theory/rotation.md). Ротация здесь — шесть записей
//! кругов, а правка (вставить, убрать, заменить, перенести отрезок) задана местом в круге и применяется ко всем кругам,
//! ко всем кроме первого или только к первому. Каждая правка — целый бой; начало боя до первой правки общее и не
//! переигрывается.

use std::collections::HashSet;
use std::sync::Arc;

use rayon::prelude::*;

use super::acts::{self, Act, WAIT, code};
use super::beam::{self, Opts, Team};
use ananke::sim::eval::{Code, Fight};
use super::guess::Guess;
use super::measure::Measure;

/// A rotation: the actions of each circle as indices into the team's list. All circles from the second on are the same.
pub type Rot = Vec<Vec<u8>>;

/// All circles from the second on are the same.
pub fn even<T: PartialEq>(circles: &[T]) -> bool {
    circles.iter().skip(2).all(|c| *c == circles[1])
}

/// Правка на месте круга.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Edit {
    Insert(u8, u8),
    Delete(u8, u8),
    Replace(u8, u8),
    /// Отрезок: откуда, длина, куда (место в круге без отрезка).
    Move(u8, u8, u8),
}

/// Вид встряски: сколько правок (от, до) и сколько каждая теряет (от, до), доля DPS.
#[derive(Clone, Copy, Debug)]
pub struct Kick {
    pub edits: (usize, usize),
    pub loss: (f64, f64),
}

/// Правка и где она: набор кругов, круг-образец.
type Mark = (u32, usize, Edit);

pub struct Polish<'a> {
    m: &'a Measure,
    pub team: &'a Team,
    acts: Vec<Arc<Code>>,
    empty: Arc<Code>,
    /// Начало боя для каждого первого героя, в каждом раскладе.
    roots: Vec<Vec<Fight>>,
    weights: Vec<f64>,
    /// На сколько (доля урона боя) можно отстать от исходной ротации на границе круга, прежде чем бой обрывается.
    pub drop: f64,
    /// Полный спуск после встряски — если до лучшей осталось меньше этого (доля её DPS).
    pub deep: f64,
    /// Сколько правок проверяется, прежде чем взять удачные. Большая пачка занимает все потоки, маленькая быстрее идёт
    /// вперёд на одном.
    pub pack: usize,
    /// Другие расклады, на которых удача должна подтвердиться ([`Polish::judge`]).
    judge: Option<Box<Polish<'a>>>,
}

/// Что известно о ротации, от которой идут встряски: повторно не считается, пока она та же.
#[derive(Default)]
pub struct Around {
    /// Правки и сколько каждая теряет.
    near: Vec<(f64, Mark)>,
    /// DPS вершин, где полный спуск уже кончился.
    peaks: Vec<f64>,
    round: usize,
}

/// Исходная ротация на границах кругов, по раскладам: урон минус λ·время. λ — её DPS.
struct Pace {
    lam: f64,
    at: Vec<Vec<f64>>,
    room: f64,
    /// DPS исходной в каждом раскладе.
    dps: Vec<f64>,
}

/// Среднее `new` больше среднего `old` на тех же раскладах, и разница больше своей ошибки.
pub fn surer(new: &[f64], old: &[f64]) -> bool {
    let d: Vec<f64> = new.iter().zip(old).map(|(a, b)| a - b).collect();
    let (n, a) = (d.len() as f64, beam::mean(&d));
    a > 1e-6 && a > (d.iter().map(|x| (x - a).powi(2)).sum::<f64>() / (n * n)).sqrt()
}

/// Where the last circle starts.
fn start(r: &Rot) -> usize {
    r[..r.len() - 1].iter().map(Vec::len).sum()
}

/// Во сколько раз больше отставания прощается на одном раскладе из нескольких: он шумит, решает среднее.
const NOISE: f64 = 3.0;

/// How [`Polish::leap`] spends its fights.
struct Leap {
    /// Single edits played first, to learn from.
    singles: usize,
    rounds: u64,
    /// Variants put together by the guess on each round after the first, and edits in each, at most.
    pack: u64,
    edits: u64,
    /// Random edits the guess chooses from at each step.
    choice: u64,
}
const LEAP: Leap = Leap { singles: 1000, rounds: 5, pack: 400, edits: 8, choice: 60 };

impl<'a> Polish<'a> {
    /// `chosen` — расклады меры с весами; у меры без случайности один.
    pub fn new(m: &'a Measure, team: &'a Team, chosen: &[(usize, f64)]) -> Polish<'a> {
        let empty = code("");
        let start = |n: &String| -> Vec<Fight> {
            let all = m.roots(&m.fight(&format!("{}active {n};\n", team.head)).expect("fight"));
            let one = |&(i, _): &(usize, f64)| {
                let mut f = all[i].clone();
                f.extend(empty.clone(), i32::MAX).expect("start");
                f
            };
            chosen.iter().map(one).collect()
        };
        Polish { m, team, acts: acts::codes(&team.list, &team.names), roots: team.names.iter().map(start).collect(), empty: empty.clone(), weights: chosen.iter().map(|x| x.1).collect(), drop: 0.02, deep: 0.997, pack: 1500, judge: None }
    }

    /// Принимать удачу, только если она подтвердилась на раскладах `chosen`: поиск берёт лучшее из тысяч правок по
    /// нескольким боям, и без проверки проходит то, чему просто повезло (docs/architecture-options.md).
    pub fn judge(mut self, chosen: &[(usize, f64)]) -> Polish<'a> {
        self.judge = Some(Box::new(Polish::new(self.m, self.team, chosen)));
        self
    }

    /// DPS в раскладах `from..to`; невозможное действие обнуляет расклад.
    fn each(&self, r: &Rot, from: usize, to: usize) -> Option<Vec<f64>> {
        let first = self.who(*r[0].first()?);
        let one = |f: &Fight| -> Option<f64> {
            let mut g = f.clone();
            for a in r.iter().flatten() {
                if !g.extend(self.acts[*a as usize].clone(), self.m.d).ok()? {
                    break;
                }
            }
            g.extend(self.empty.clone(), self.m.d).ok()?;
            self.m.play(&mut g).ok()?;
            (g.sim.dropped == 0).then(|| self.m.value(&g).value)
        };
        Some(self.roots[first][from..to].par_iter().map(|f| one(f).unwrap_or(0.0)).collect())
    }

    /// Первый из лучших вариантов `v` (они по убыванию), который лучше `cur` и на раскладах судьи: выигрыш больше своей
    /// ошибки. `old` — оценки `cur` у судьи, они запоминаются.
    fn confirm<T>(&self, cur: &Rot, old: &mut Option<Vec<f64>>, v: &[(f64, Rot, T)], best: f64) -> Option<usize> {
        const TRIES: usize = 6;
        let good = v.iter().take_while(|x| x.0 > best * (1.0 + 1e-9)).count();
        let Some(j) = &self.judge else { return (good > 0).then_some(0) };
        let n = j.weights.len();
        'next: for (i, x) in v.iter().enumerate().take(good.min(TRIES)) {
            if old.is_none() {
                *old = j.each(cur, 0, n);
            }
            let was = old.as_ref()?;
            let mut new = vec![];
            // большинство мнимых удач видно по первым боям
            for to in [n / 4, n / 2, n] {
                new.extend(j.each(&x.1, new.len(), to)?);
                if beam::mean(&new) <= beam::mean(&was[..to]) {
                    continue 'next;
                }
            }
            if surer(&new, was) {
                *old = Some(new);
                return Some(i);
            }
        }
        None
    }

    pub fn read(&self, circles: &[String]) -> Option<Rot> {
        circles.iter().map(|c| acts::actions(&self.team.list, &self.team.names, c)).collect()
    }
    pub fn write(&self, r: &Rot) -> Vec<String> {
        r.iter().map(|c| acts::text(&self.team.list, &self.team.names, c)).collect()
    }

    fn who(&self, a: u8) -> usize {
        self.team.list[a as usize].who
    }

    /// Можно ли так записать: рывок, прыжок, шаг и заряженная — только у того, кто уже на поле.
    fn legal(&self, r: &Rot) -> bool {
        let mut active = usize::MAX;
        r.iter().flatten().all(|&a| {
            let Act { who, what, .. } = self.team.list[a as usize];
            if who == WAIT {
                return active != usize::MAX;
            }
            let ok = who == active || !acts::stays(what);
            active = who;
            ok
        })
    }

    /// Доиграть бой действиями `rest`; DPS или `None`, если что-то невозможно, кругов меньше или бой кончился раньше, чем
    /// началось действие `last` — первое в последнем круге: значит, в одной записи кругов больше одного.
    fn finish<'b>(&self, v: &[Fight], rest: impl Iterator<Item = &'b u8> + Clone, last: usize, pace: Option<&Pace>) -> Option<f64> {
        let mut sum = 0.0;
        // отставание от исходной на уже сыгранных раскладах, с весами
        let (mut behind, mut played) = (0.0, 0.0);
        for (i, (f, w)) in v.iter().zip(&self.weights).enumerate() {
            let mut g = f.clone();
            let mut closed = f.sim.rotations.closed.len();
            for (k, &a) in rest.clone().enumerate() {
                let ended = !g.extend(self.acts[a as usize].clone(), self.m.d).ok()?;
                if g.sim.dropped > 0 {
                    return None;
                }
                if ended {
                    if k < last {
                        return None;
                    }
                    break;
                }
                if g.sim.rotations.closed.len() > closed {
                    closed = g.sim.rotations.closed.len();
                    if let Some(p) = pace {
                        let s = g.sim.combat.total_damage - p.lam * g.sim.f as f64;
                        if p.at[i].get(closed - 1).is_some_and(|x| s < x - p.room) {
                            return None;
                        }
                    }
                }
            }
            let _ = g.extend(self.empty.clone(), self.m.d).ok()?;
            self.m.play(&mut g).ok()?;
            let x = self.m.value(&g);
            if !x.whole || g.sim.dropped > 0 {
                return None;
            }
            sum += x.value * w;
            if let Some(p) = pace.filter(|_| v.len() > 1) {
                played += w;
                behind += (p.dps[i] - x.value) * w;
                // чем больше раскладов позади, тем строже; на последнем решает уже само среднее
                if i + 1 < v.len() && behind > played * p.dps[i] * self.drop * (1.0 + (NOISE - 1.0) / (i + 1) as f64) {
                    return None;
                }
            }
        }
        Some(sum)
    }

    pub fn value(&self, r: &Rot) -> Option<f64> {
        let first = self.who(*r[0].first()?);
        self.legal(r).then(|| self.finish(&self.roots[first], r.iter().flatten(), start(r), None))?
    }

    /// Makes the circles of any rotation the same: repeats the one that gives the most DPS, after the original first circle
    /// or after itself. If none is playable, tries again with bursts only when ready. With DPS; `None` if nothing works.
    pub fn level(&self, r: &Rot) -> Option<(f64, Rot)> {
        let soft = |c: &Vec<u8>| -> Vec<u8> {
            let burst = |a: u8| (0..self.team.list.len() as u8).find(|&b| self.who(b) == self.who(a) && self.team.list[a as usize].what == "burst" && self.team.list[b as usize].what == "burst?");
            c.iter().map(|&a| burst(a).unwrap_or(a)).collect()
        };
        let best = |r: &Rot| {
            let mut v: Vec<Rot> = vec![];
            for c in r {
                for first in [&r[0], c] {
                    let x: Rot = std::iter::once(first).chain(std::iter::repeat_n(c, r.len() - 1)).cloned().collect();
                    if !v.contains(&x) {
                        v.push(x);
                    }
                }
            }
            v.into_par_iter().filter_map(|x| Some((self.value(&x)?, x))).max_by(|a, b| a.0.total_cmp(&b.0))
        };
        best(r).or_else(|| best(&r.iter().map(soft).collect()))
    }

    /// Бои перед каждым действием ротации и её ход по кругам.
    fn marks(&self, r: &Rot, dps: f64) -> (Vec<Vec<Fight>>, Pace) {
        let mut v = self.roots[self.who(r[0][0])].clone();
        let mut out = vec![];
        let lam = dps / 60.0;
        let mut at = vec![vec![]; v.len()];
        for &a in r.iter().flatten() {
            out.push(v.clone());
            for (f, at) in v.iter_mut().zip(&mut at) {
                let _ = f.extend(self.acts[a as usize].clone(), self.m.d);
                if f.sim.rotations.closed.len() > at.len() {
                    at.push(f.sim.combat.total_damage - lam * f.sim.f as f64);
                }
            }
        }
        let many = v.len() > 1;
        let room = self.drop * v[0].sim.combat.total_damage * if many { NOISE } else { 1.0 };
        let each = |mut f: Fight| {
            let _ = f.extend(self.empty.clone(), self.m.d);
            let _ = self.m.play(&mut f);
            self.m.value(&f).value
        };
        let dps = if many { v.into_iter().map(each).collect() } else { vec![dps] };
        (out, Pace { lam, at, room, dps })
    }

    /// Все правки круга `c`.
    pub fn edits(&self, c: &[u8]) -> Vec<Edit> {
        let n = c.len() as u8;
        let mut v = vec![];
        for p in 0..=n {
            for a in 0..self.team.list.len() as u8 {
                v.push(Edit::Insert(p, a));
                if p < n && c[p as usize] != a {
                    v.push(Edit::Replace(p, a));
                }
            }
            for k in 1..=3 {
                if p + k <= n {
                    v.push(Edit::Delete(p, k));
                }
            }
        }
        for from in 0..n {
            // отрезок до трёх действий или весь выход
            let who = self.who(c[from as usize]);
            let exit = c[from as usize..].iter().take_while(|&&a| self.who(a) == who).count() as u8;
            let start = from == 0 || self.who(c[from as usize - 1]) != who;
            let mut lens: Vec<u8> = (1..=3).filter(|k| from + k <= n).collect();
            if start && exit > 3 {
                lens.push(exit);
            }
            for k in lens {
                v.extend((0..=n - k).filter(|&to| to != from).map(|to| Edit::Move(from, k, to)));
            }
        }
        v
    }

    /// Правка круга; `like` — круг, по которому она задана: действия вокруг места должны быть те же.
    fn apply(c: &[u8], like: &[u8], e: Edit) -> Option<Vec<u8>> {
        let same = |a: usize, b: usize| a <= b && b <= c.len() && b <= like.len() && c[a..b] == like[a..b];
        let mut v = c.to_vec();
        match e {
            Edit::Insert(p, a) => {
                let p = p as usize;
                if p > c.len() || !same(p.saturating_sub(1), p) {
                    return None;
                }
                v.insert(p, a);
            }
            Edit::Delete(p, k) => {
                let (p, k) = (p as usize, k as usize);
                if !same(p, p + k) {
                    return None;
                }
                v.drain(p..p + k);
            }
            Edit::Replace(p, a) => {
                if !same(p as usize, p as usize + 1) {
                    return None;
                }
                v[p as usize] = a;
            }
            Edit::Move(from, k, to) => {
                let (from, k, to) = (from as usize, k as usize, to as usize);
                if !same(from, from + k) || to + k > c.len() {
                    return None;
                }
                let part: Vec<u8> = v.drain(from..from + k).collect();
                v.splice(to..to, part);
            }
        }
        (!v.is_empty()).then_some(v)
    }

    /// Ротация с правкой `e` круга `like` во всех кругах набора `set`, где на этом месте то же; `None` — нигде.
    pub fn with(r: &Rot, set: u32, like: usize, e: Edit) -> Option<Rot> {
        let mut out = r.clone();
        let mut any = false;
        for (i, c) in r.iter().enumerate() {
            if set >> i & 1 == 1 {
                if let Some(x) = Self::apply(c, &r[like], e) {
                    out[i] = x;
                    any = true;
                }
            }
        }
        any.then_some(out)
    }

    /// Оценки вариантов: каждый играется с первого отличия от `r`.
    pub fn play<T: Send + Sync>(&self, r: &Rot, dps: f64, v: Vec<(Rot, T)>) -> Vec<(f64, Rot, T)> {
        self.play_and(r, dps, v, None)
    }

    /// The same, and tells the guess what came out.
    fn play_and<T: Send + Sync>(&self, r: &Rot, dps: f64, v: Vec<(Rot, T)>, learn: Option<&mut Guess>) -> Vec<(f64, Rot, T)> {
        let (marks, pace) = self.marks(r, dps);
        let old: Vec<u8> = r.iter().flatten().copied().collect();
        let one = |x: &Rot| -> Option<f64> {
            if !self.legal(x) {
                return None;
            }
            let new: Vec<u8> = x.iter().flatten().copied().collect();
            let same = old.iter().zip(&new).take_while(|(a, b)| a == b).count().min(old.len() - 1);
            let from = if same == 0 { &self.roots[self.who(new[0])] } else { &marks[same] };
            self.finish(from, new[same..].iter(), start(x).saturating_sub(same), Some(&pace))
        };
        let v: Vec<(Option<f64>, Rot, T)> = v.into_par_iter().with_max_len(4).map(|(x, t)| (one(&x), x, t)).collect();
        if let Some(g) = learn {
            g.learn(r, v.iter().map(|x| (x.1.as_slice(), x.0.map(|d| d / dps - 1.0))));
        }
        v.into_iter().filter_map(|(d, x, t)| Some((d?, x, t))).collect()
    }

    /// Leaps before the climb: plays some single edits, learns from them which neighbourhoods pay ([`Guess`]), puts variants
    /// several edits away together by the guess alone and plays only those. Far from a peak it goes up faster than single
    /// edits, near a peak it finds nothing (docs/theory/no-fights.md).
    pub fn leap(&self, start: &Rot, seed: u64, late: &dyn Fn() -> bool) -> Option<(f64, Rot)> {
        let mut cur = start.clone();
        let mut best = self.value(&cur)?;
        let mut g = Guess::default();
        let all = (1u32 << self.team.rounds) - 1;
        let mut v: Vec<(Rot, ())> = self.jobs(&cur, false, seed).into_iter().take(LEAP.singles).map(|x| (x.0, ())).collect();
        for round in 1..=LEAP.rounds {
            let old = cur.clone();
            let played = self.play_and(&old, best, v, Some(&mut g));
            if let Some((d, x, ())) = played.into_iter().max_by(|a, b| a.0.total_cmp(&b.0)).filter(|x| x.0 > best) {
                (best, cur) = (d, x);
            }
            if round == LEAP.rounds || late() {
                break;
            }
            // each variant is a climb over the guess: at every step the best of a few random edits
            let climb = |i: u64| -> Rot {
                let s = ananke::sim::data::mix(seed ^ round << 32 ^ i << 40);
                let mut r = cur.clone();
                let mut at = 0.0;
                for k in 0..1 + s % LEAP.edits {
                    let e = self.edits(&r[1]);
                    let pick = |j: u64| Self::with(&r, all, 1, e[(ananke::sim::data::mix(s ^ k << 8 ^ j) % e.len() as u64) as usize]);
                    let near = (0..LEAP.choice).filter_map(pick).filter(|x| self.legal(x)).map(|x| (g.gain(&x, &cur), x)).max_by(|a, b| a.0.total_cmp(&b.0));
                    if let Some((d, x)) = near.filter(|x| x.0 > at || k == 0) {
                        (at, r) = (d, x);
                    }
                }
                r
            };
            let mut next: Vec<Rot> = (0..LEAP.pack).into_par_iter().map(climb).collect();
            next.sort();
            next.dedup();
            v = next.into_iter().filter(|x| *x != cur).map(|x| (x, ())).collect();
        }
        Some((best, cur))
    }

    /// Наборы кругов для правки: все, все кроме первого и, если `wide`, только первый.
    fn sets(&self, wide: bool) -> Vec<(u32, usize)> {
        let n = self.team.rounds;
        let all = (1u32 << n) - 1;
        let mut v = vec![(all, n / 2), (all & !1, n / 2)];
        if wide {
            v.push((1, 0));
        }
        v
    }

    /// Правки набора `sets` к ротации `cur`, в случайном порядке, без повторов. Порядок именно случайный: если
    /// вперёд идут самые удачливые правки, спуск быстрее, а вершины хуже (docs/search/solve.md).
    fn jobs(&self, cur: &Rot, wide: bool, seed: u64) -> Vec<(Rot, Mark)> {
        let mut seen: HashSet<Rot> = HashSet::new();
        let mut v: Vec<(u64, (Rot, Mark))> = vec![];
        for (set, like) in self.sets(wide) {
            for e in self.edits(&cur[like]) {
                if let Some(x) = Self::with(cur, set, like, e) {
                    if seen.insert(x.clone()) {
                        v.push((ananke::sim::data::mix(seed ^ (v.len() as u64) << 20), (x, (set, like, e))));
                    }
                }
            }
        }
        v.sort_by_key(|x| x.0);
        v.into_iter().map(|x| x.1).collect()
    }

    /// Спуск, пока есть лучшая правка и не вышло время. Правки берутся пачками в случайном порядке: из пачки
    /// применяются все, что помогают, одна за другой. Сначала правки всех кругов сразу, когда их больше нет — и
    /// первого круга, потом пары: к каждой из `pairs` лучших правок ещё одна.
    /// `deep` — и правки первого круга, иначе только общие.
    pub fn descend(&self, start: &Rot, deep: bool, pairs: usize, late: &dyn Fn() -> bool, log: &dyn Fn(&str, f64)) -> Option<(f64, Rot)> {
        self.resume(start, &mut false, 0, deep, pairs, late, log).map(|x| (x.0, x.1))
    }

    /// То же с остановками: `wide` — дошёл ли спуск до правок первого круга, `seed` — порядок правок. Третье в
    /// ответе — кончились ли правки (иначе вышло время).
    #[allow(clippy::too_many_arguments)]
    pub fn resume(&self, start: &Rot, wide: &mut bool, seed: u64, deep: bool, pairs: usize, late: &dyn Fn() -> bool, log: &dyn Fn(&str, f64)) -> Option<(f64, Rot, bool)> {
        let mut cur = start.clone();
        let mut best = self.value(&cur)?;
        let (mut old, mut turn, mut done) = (None, seed << 20, false);
        'all: while !late() {
            turn += 1;
            let mut near: Vec<(f64, Rot)> = vec![];
            let mut jobs = self.jobs(&cur, *wide, turn);
            while !jobs.is_empty() {
                if late() {
                    break 'all;
                }
                let rest = jobs.split_off(self.pack.min(jobs.len()));
                let mut v = self.play(&cur, best, std::mem::replace(&mut jobs, rest));
                v.sort_by(|a, b| b.0.total_cmp(&a.0));
                let Some(k) = self.confirm(&cur, &mut old, &v, best) else {
                    near.extend(v.into_iter().take(pairs).map(|x| (x.0, x.1)));
                    continue;
                };
                let mut left: Vec<Mark> = v.iter().take_while(|x| x.0 > best * (1.0 + 1e-9)).map(|x| x.2).collect();
                (best, cur) = (v[k].0, v.swap_remove(k).1);
                loop {
                    let again: Vec<(Rot, Mark)> = left.iter().filter_map(|&(set, like, e)| Some((Self::with(&cur, set, like, e)?, (set, like, e)))).collect();
                    let mut v = self.play(&cur, best, again);
                    v.sort_by(|a, b| b.0.total_cmp(&a.0));
                    let Some(k) = self.confirm(&cur, &mut old, &v, best) else { break };
                    (best, cur) = (v[k].0, v[k].1.clone());
                    left = v.iter().enumerate().filter(|x| x.0 != k).map(|x| x.1).filter(|x| x.0 > best * 0.98).map(|x| x.2).collect();
                }
                log(if *wide { "правки" } else { "правки всех" }, best);
                continue 'all;
            }
            if !*wide && deep {
                *wide = true;
                continue;
            }
            if !deep || pairs == 0 {
                done = true;
                break;
            }
            near.sort_by(|a, b| b.0.total_cmp(&a.0));
            let mut found: Option<(f64, Rot)> = None;
            for (_, x) in near.into_iter().take(pairs) {
                if late() {
                    break;
                }
                let v = self.play(&x, best, self.jobs(&x, false, turn));
                if let Some(t) = v.into_iter().max_by(|a, b| a.0.total_cmp(&b.0)).filter(|t| t.0 > best * (1.0 + 1e-9)) {
                    found = Some((t.0, t.1));
                    break;
                }
            }
            let Some(t) = found else {
                done = !late();
                break;
            };
            (best, cur, old) = (t.0, t.1, None);
            *wide = false;
            log("пара", best);
        }
        Some((best, cur, done))
    }

    /// Выходы круга: герой и его действия подряд; ожидания — часть выхода, за которым стоят.
    fn exits(&self, c: &[u8]) -> Vec<(usize, Vec<u8>)> {
        let mut v: Vec<(usize, Vec<u8>)> = vec![];
        for &a in c {
            let who = self.who(a);
            match v.last_mut() {
                Some((w, l)) if *w == who || who == WAIT => l.push(a),
                _ => v.push((who, vec![a])),
            }
        }
        v
    }

    /// Перенос готовых кусков: круг целиком или выходы одного героя — из любого круга любой из ротаций
    /// `from` в первый круг, во все или во все, кроме первого.
    pub fn copies(&self, cur: &Rot, from: &[Rot]) -> Vec<Rot> {
        let n = cur.len();
        let mut sources: Vec<&Vec<u8>> = from.iter().chain([cur]).flatten().collect();
        sources.sort();
        sources.dedup();
        let sets: [Vec<usize>; 3] = [vec![0], (0..n).collect(), (1..n).collect()];
        let mut seen: HashSet<Rot> = HashSet::from([cur.clone()]);
        let mut out = vec![];
        for s in sources {
            let own = self.exits(s);
            for who in (0..=self.team.names.len()).map(|w| (w < self.team.names.len()).then_some(w)) {
                for set in &sets {
                    let mut x = cur.clone();
                    for &i in set {
                        let Some(who) = who else {
                            x[i] = s.clone();
                            continue;
                        };
                        // выходы по порядку; лишний старый убирается, лишний новый не переносится
                        let mut new = own.iter().filter(|e| e.0 == who);
                        let parts = self.exits(&x[i]).into_iter().map(|(w, l)| if w == who { new.next().map_or(vec![], |e| e.1.clone()) } else { l });
                        let c: Vec<u8> = parts.flatten().collect();
                        if !c.is_empty() {
                            x[i] = c;
                        }
                    }
                    if seen.insert(x.clone()) {
                        out.push(x);
                    }
                }
            }
        }
        out
    }

    /// Переносы, пока помогают.
    fn mix(&self, cur: &mut Rot, best: &mut f64, from: &[Rot], late: &dyn Fn() -> bool) -> bool {
        let (mut any, mut old) = (false, None);
        while !late() {
            let jobs = self.copies(cur, from).into_iter().map(|x| (x, ())).collect();
            let mut v = self.play(cur, *best, jobs);
            v.sort_by(|a, b| b.0.total_cmp(&a.0));
            let Some(k) = self.confirm(cur, &mut old, &v, *best) else { break };
            let (d, x, _) = v.swap_remove(k);
            (*best, *cur, any) = (d, x, true);
        }
        any
    }

    /// Встряски до конца времени. Виды встрясок `kinds` — по очереди. `once` — до первой удачи.
    #[allow(clippy::too_many_arguments)]
    pub fn shake(&mut self, start: &Rot, from: &[Rot], kinds: &[Kick], once: bool, seed: u64, late: &dyn Fn() -> bool, log: &dyn Fn(&str, f64)) -> Option<(f64, Rot)> {
        let mut cur = start.clone();
        let mut best = self.value(&cur)?;
        let mut turn = seed << 32;
        let mut a = Around::default();
        while !late() {
            match self.kick(&cur, best, &mut a, from, kinds, &mut turn, late) {
                None if a.near.is_empty() => break,
                None => {}
                Some((d, x)) => {
                    (best, cur) = (d, x);
                    a.near.clear();
                    log("встряска", best);
                    if once {
                        break;
                    }
                }
            }
        }
        Some((best, cur))
    }

    /// Одна встряска: несколько случайных правок сразу, короткий спуск общими правками и переносами, а если вышло близко
    /// к лучшей — полный. `kinds` — сколько правок и насколько каждая может портить ротацию (доля DPS, от и до).
    /// Ответ — ротация лучше `cur`.
    #[allow(clippy::too_many_arguments)]
    pub fn kick(&mut self, cur: &Rot, best: f64, a: &mut Around, from: &[Rot], kinds: &[Kick], turn: &mut u64, late: &dyn Fn() -> bool) -> Option<(f64, Rot)> {
        let mut roll = |n: usize| {
            *turn += 1;
            (ananke::sim::data::mix(*turn) % n.max(1) as u64) as usize
        };
        let drop = self.drop;
        if a.peaks.is_empty() {
            a.peaks.push(best);
        }
        if a.near.is_empty() {
            let most = kinds.iter().fold(0.0f64, |a, b| a.max(b.loss.1));
            self.drop = drop.max(most);
            let v = self.play(cur, best, self.jobs(cur, false, 1));
            self.drop = drop;
            a.near = v.into_iter().map(|x| (1.0 - x.0 / best, x.2)).filter(|x| x.0 <= most).collect();
            a.near.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        let kind = &kinds[a.round % kinds.len()];
        a.round += 1;
        let (lo, hi) = (a.near.partition_point(|x| x.0 < kind.loss.0), a.near.partition_point(|x| x.0 <= kind.loss.1));
        if lo == hi {
            return None;
        }
        // пачка встрясок сразу: дальше идёт одна из лучших
        let many = if kind.edits.1 == 1 { 20 } else { 200 * self.pack.min(1500) / 1500 }.max(20);
        let mut kicks: Vec<(Rot, ())> = vec![];
        for _ in 0..many {
            let mut x = cur.clone();
            for _ in 0..kind.edits.0 + roll(kind.edits.1 - kind.edits.0 + 1) {
                let (set, like, e) = a.near[lo + roll(hi - lo)].1;
                x = Self::with(&x, set, like, e).unwrap_or(x);
            }
            kicks.push((x, ()));
        }
        self.drop = drop.max(kind.loss.1);
        let mut v = self.play(cur, best, kicks);
        self.drop = drop;
        v.retain(|x| x.1 != *cur);
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        if kind.edits.1 > 1 {
            v.truncate((many / 5).max(1));
        }
        if v.is_empty() {
            return None;
        }
        let x = v.swap_remove(roll(v.len())).1;
        let (mut d, mut x) = self.descend(&x, false, 0, late, &|_, _| ())?;
        let mut pool = from.to_vec();
        pool.push(cur.clone());
        self.mix(&mut x, &mut d, &pool, late);
        // у вершины, где полный спуск уже кончился, тот же DPS: второй раз туда не ходим
        if d > best * self.deep && !a.peaks.iter().any(|p| (p - d).abs() < best * 1e-9) {
            (d, x) = self.descend(&x, true, 0, late, &|_, _| ())?;
            a.peaks.push(d);
        }
        self.confirm(cur, &mut None, &[(d, x.clone(), ())], best).map(|_| (d, x))
    }

    /// Полный спуск, а когда правки кончились — проход пучка вокруг ротации, и снова правки. Пучки по очереди
    /// трёх видов; кончается, когда не помог ни один или вышло время.
    pub fn climb(&self, start: &Rot, late: &dyn Fn() -> bool, log: &dyn Fn(&str, f64)) -> Option<(f64, Rot)> {
        let far = Opts { width: 4, part: 4, bin: 60, ahead: 9, ..Opts::default() };
        let near = Opts { width: 10, part: 5, bin: 30, ahead: 1, ..Opts::default() };
        let beams = [far, near.clone(), Opts { slack: 0.5, ..near }];
        let (mut d, mut x) = self.descend(start, true, 0, late, log)?;
        let (mut idle, mut k) = (0, 0);
        while !late() && idle < beams.len() {
            let o = &beams[k % beams.len()];
            k += 1;
            idle += 1;
            let found = beam::pass(self.m, self.m, self.team, &self.write(&x), d, o, 1).0.into_iter().next();
            if let Some((b, r)) = found.and_then(|b| self.level(&self.read(&b.circles)?)).filter(|b| b.0 > d) {
                log("пучок", b);
                idle = 0;
                (d, x) = self.descend(&r, true, 0, late, log)?;
            }
        }
        Some((d, x))
    }
}
