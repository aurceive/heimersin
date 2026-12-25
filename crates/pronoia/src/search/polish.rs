//! Спуск по правкам круга, применённым сразу ко многим кругам (docs/search/solve.md).
//!
//! Правка одного круга часто не окупается: сэкономленное время уходит на ожидание отката в следующем. Та же
//! правка во всех кругах окупается. Поэтому здесь ротация — шесть записей кругов, а правка (вставить, убрать,
//! заменить, перенести отрезок) задана местом в круге и применяется ко всем кругам набора, где на этом месте то
//! же действие. Каждая правка — целый бой; начало боя до первой правки общее и не переигрывается.

use std::collections::HashSet;
use std::sync::Arc;

use rayon::prelude::*;

use super::acts::{self, Act, WAIT, code};
use super::beam::{self, Opts, Team};
use ananke::sim::eval::{Code, Fight};
use super::measure::Measure;

/// Ротация: действия каждого круга номерами из списка отряда.
pub type Rot = Vec<Vec<u8>>;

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
}

/// Исходная ротация на границах кругов, по раскладам: урон минус λ·время. λ — её DPS.
struct Pace {
    lam: f64,
    at: Vec<Vec<f64>>,
    room: f64,
    /// DPS исходной в каждом раскладе.
    dps: Vec<f64>,
}

/// Во сколько раз больше отставания прощается на одном раскладе из нескольких: он шумит, решает среднее.
const NOISE: f64 = 3.0;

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
        Polish { m, team, acts: acts::codes(&team.list, &team.names), roots: team.names.iter().map(start).collect(), empty: empty.clone(), weights: chosen.iter().map(|x| x.1).collect(), drop: 0.02, deep: 0.997 }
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

    /// Доиграть бой действиями `rest`; DPS или `None`, если что-то невозможно или кругов меньше.
    fn finish<'b>(&self, v: &[Fight], rest: impl Iterator<Item = &'b u8> + Clone, pace: Option<&Pace>) -> Option<f64> {
        let mut sum = 0.0;
        // отставание от исходной на уже сыгранных раскладах, с весами
        let (mut behind, mut played) = (0.0, 0.0);
        for (i, (f, w)) in v.iter().zip(&self.weights).enumerate() {
            let mut g = f.clone();
            let mut closed = f.sim.rotations.closed.len();
            for &a in rest.clone() {
                let ended = !g.extend(self.acts[a as usize].clone(), self.m.d).ok()?;
                if g.sim.dropped > 0 {
                    return None;
                }
                if ended {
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
        self.legal(r).then(|| self.finish(&self.roots[first], r.iter().flatten(), None))?
    }

    /// Та же ротация без действий, до которых бой не дошёл. Последнее действие бой только завершает: смена закрывает
    /// круг, само оно не играется, поэтому поиск мог взять и невозможное, и то, чего ждать долго. Вместо него —
    /// обычная атака другого героя.
    pub fn trim(&self, r: &Rot) -> Rot {
        let old = self.value(r).unwrap_or(0.0);
        let cut = self.cut(r);
        let flat: Vec<u8> = cut.iter().flatten().copied().collect();
        // у Даники атака во время навыка невозможна
        let hits = (0..self.team.list.len() as u8).filter(|&a| self.team.list[a as usize].what == "attack:1" && self.team.names[self.who(a)] != "danica");
        for a in hits.filter(|&a| flat.len() < 2 || self.who(a) != self.who(flat[flat.len() - 2])) {
            let mut x = cut.clone();
            *x.last_mut().and_then(|c| c.last_mut()).expect("an action") = a;
            if self.value(&x).is_some_and(|d| d >= old - 1e-6) {
                return x;
            }
        }
        cut
    }

    fn cut(&self, r: &Rot) -> Rot {
        let mut v = self.roots[self.who(r[0][0])].clone();
        let mut out = r.clone();
        for (i, c) in r.iter().enumerate() {
            for (k, &a) in c.iter().enumerate() {
                let ended = v.iter_mut().map(|f| !f.extend(self.acts[a as usize].clone(), self.m.d).unwrap_or(false)).fold(true, |s, e| s & e);
                if ended {
                    out[i].truncate(k + 1);
                    out.truncate(i + 1);
                    return out;
                }
            }
        }
        out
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
        let (marks, pace) = self.marks(r, dps);
        let old: Vec<u8> = r.iter().flatten().copied().collect();
        let one = |(x, t): (Rot, T)| -> Option<(f64, Rot, T)> {
            if !self.legal(&x) {
                return None;
            }
            let new: Vec<u8> = x.iter().flatten().copied().collect();
            let same = old.iter().zip(&new).take_while(|(a, b)| a == b).count().min(old.len() - 1);
            let d = if same == 0 { self.finish(&self.roots[self.who(new[0])], new.iter(), Some(&pace)) } else { self.finish(&marks[same], new[same..].iter(), Some(&pace)) };
            Some((d?, x, t))
        };
        v.into_par_iter().with_max_len(4).filter_map(one).collect()
    }

    /// Наборы кругов для правки: все, все кроме первого, через один, хвосты и каждый отдельно.
    fn sets(&self, wide: bool) -> Vec<(u32, usize)> {
        let n = self.team.rounds;
        let all = (1u32 << n) - 1;
        let mut v = vec![(all, n / 2), (all & !1, n / 2)];
        if wide {
            v.extend([(all & 0b101010, 1), (all & 0b010100, 2)]);
            v.extend((2..n - 1).map(|k| (all & !((1 << k) - 1), k)));
            v.extend((0..n).map(|k| (1 << k, k)));
        }
        v
    }

    /// Правка, которая почти никогда не помогает (меньше 0,1 удачи на тысячу проб — подсчёт на шести отрядах,
    /// docs/search/solve.md): чужое действие в одном или нескольких кругах. `n` — во скольких кругах правка.
    fn hopeless(&self, c: &[u8], e: Edit, n: u32) -> bool {
        let who = |p: usize| c.get(p).map(|&a| self.who(a));
        n as usize + 1 < self.team.rounds
            && match e {
                Edit::Insert(p, a) => who(p as usize) != Some(self.who(a)) && (p == 0 || who(p as usize - 1) != Some(self.who(a))),
                Edit::Replace(p, a) => who(p as usize) != Some(self.who(a)),
                _ => false,
            }
    }

    /// Правки набора `sets` к ротации `cur`, в случайном порядке, без повторов. Порядок именно случайный: если
    /// вперёд идут самые удачливые правки, спуск быстрее, а вершины хуже (docs/search/solve.md).
    fn jobs(&self, cur: &Rot, wide: bool, seed: u64) -> Vec<(Rot, Mark)> {
        let mut seen: HashSet<Rot> = HashSet::new();
        let mut v: Vec<(u64, (Rot, Mark))> = vec![];
        for (set, like) in self.sets(wide) {
            for e in self.edits(&cur[like]) {
                if self.hopeless(&cur[like], e, set.count_ones()) {
                    continue;
                }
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
    /// отдельных кругов, потом пары: к каждой из `pairs` лучших правок ещё одна.
    /// `deep` — и правки отдельных кругов, иначе только общие.
    pub fn descend(&self, start: &Rot, deep: bool, pairs: usize, late: &dyn Fn() -> bool, log: &dyn Fn(&str, f64)) -> Option<(f64, Rot)> {
        const PACK: usize = 1500;
        let mut cur = start.clone();
        let mut best = self.value(&cur)?;
        let (mut wide, mut turn) = (false, 0u64);
        'all: while !late() {
            turn += 1;
            let mut near: Vec<(f64, Rot)> = vec![];
            let mut jobs = self.jobs(&cur, wide, turn);
            while !jobs.is_empty() {
                if late() {
                    break 'all;
                }
                let rest = jobs.split_off(PACK.min(jobs.len()));
                let mut v = self.play(&cur, best, std::mem::replace(&mut jobs, rest));
                v.sort_by(|a, b| b.0.total_cmp(&a.0));
                let good: Vec<Mark> = v.iter().take_while(|x| x.0 > best * (1.0 + 1e-9)).map(|x| x.2).collect();
                if good.is_empty() {
                    near.extend(v.into_iter().take(pairs).map(|x| (x.0, x.1)));
                    continue;
                }
                (best, cur) = (v[0].0, v.swap_remove(0).1);
                let mut left = good;
                loop {
                    let again: Vec<(Rot, Mark)> = left.iter().filter_map(|&(set, like, e)| Some((Self::with(&cur, set, like, e)?, (set, like, e)))).collect();
                    let mut v = self.play(&cur, best, again);
                    v.sort_by(|a, b| b.0.total_cmp(&a.0));
                    let Some((d, x, _)) = v.first().filter(|x| x.0 > best * (1.0 + 1e-9)) else { break };
                    (best, cur) = (*d, x.clone());
                    left = v.iter().skip(1).filter(|x| x.0 > best * 0.98).map(|x| x.2).collect();
                }
                log(if wide { "правки" } else { "правки всех" }, best);
                continue 'all;
            }
            if !wide && deep {
                wide = true;
                continue;
            }
            if !deep || pairs == 0 {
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
            let Some(t) = found else { break };
            (best, cur) = t;
            wide = false;
            log("пара", best);
        }
        Some((best, cur))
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
    /// `from` в один круг, во все или во все, кроме первого.
    pub fn copies(&self, cur: &Rot, from: &[Rot]) -> Vec<Rot> {
        let n = cur.len();
        let mut sources: Vec<&Vec<u8>> = from.iter().chain([cur]).flatten().collect();
        sources.sort();
        sources.dedup();
        let sets: Vec<Vec<usize>> = (0..n).map(|i| vec![i]).chain([(0..n).collect(), (1..n).collect()]).collect();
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
        let mut any = false;
        while !late() {
            let jobs = self.copies(cur, from).into_iter().map(|x| (x, ())).collect();
            let Some((d, x, _)) = self.play(cur, *best, jobs).into_iter().max_by(|a, b| a.0.total_cmp(&b.0)).filter(|x| x.0 > *best * (1.0 + 1e-9)) else { break };
            (*best, *cur, any) = (d, x, true);
        }
        any
    }

    /// Встряски до конца времени: несколько случайных правок сразу, короткий спуск общими правками и переносами, а
    /// если вышло близко к лучшей — полный. Виды встрясок `kinds` — по очереди: сколько правок и насколько каждая
    /// может портить ротацию (доля DPS, от и до).
    /// `once` — до первой удачи.
    #[allow(clippy::too_many_arguments)]
    pub fn shake(&mut self, start: &Rot, from: &[Rot], kinds: &[Kick], once: bool, seed: u64, late: &dyn Fn() -> bool, log: &dyn Fn(&str, f64)) -> Option<(f64, Rot)> {
        let mut cur = start.clone();
        let mut best = self.value(&cur)?;
        let mut turn = seed << 32;
        let mut roll = |n: usize| {
            turn += 1;
            (ananke::sim::data::mix(turn) % n.max(1) as u64) as usize
        };
        let drop = self.drop;
        let most = kinds.iter().fold(0.0f64, |a, b| a.max(b.loss.1));
        // правки и сколько каждая теряет
        let mut near: Vec<(f64, Mark)> = vec![];
        let mut stats = vec![(0u32, 0u32, 0u32); kinds.len()];
        let mut peaks = vec![best];
        let mut round = 0;
        while !late() {
            let k = round % kinds.len();
            let kind = &kinds[k];
            round += 1;
            if near.is_empty() {
                self.drop = drop.max(most);
                let v = self.play(&cur, best, self.jobs(&cur, false, 1));
                near = v.into_iter().map(|x| (1.0 - x.0 / best, x.2)).filter(|x| x.0 <= most).collect();
                near.sort_by(|a, b| a.0.total_cmp(&b.0));
                if near.is_empty() {
                    break;
                }
            }
            let (a, b) = (near.partition_point(|x| x.0 < kind.loss.0), near.partition_point(|x| x.0 <= kind.loss.1));
            if a == b {
                continue;
            }
            // пачка встрясок сразу: дальше идёт одна из лучших
            self.drop = drop.max(kind.loss.1);
            let mut kicks: Vec<(Rot, ())> = vec![];
            for _ in 0..if kind.edits.1 == 1 { 20 } else { 200 } {
                let mut x = cur.clone();
                for _ in 0..kind.edits.0 + roll(kind.edits.1 - kind.edits.0 + 1) {
                    let (set, like, e) = near[a + roll(b - a)].1;
                    x = Self::with(&x, set, like, e).unwrap_or(x);
                }
                kicks.push((x, ()));
            }
            let mut v = self.play(&cur, best, kicks);
            v.retain(|x| x.1 != cur);
            v.sort_by(|a, b| b.0.total_cmp(&a.0));
            v.truncate(40);
            if v.is_empty() {
                continue;
            }
            stats[k].0 += 1;
            let x = v.swap_remove(roll(v.len())).1;
            self.drop = drop;
            let (mut d, mut x) = self.descend(&x, false, 0, late, &|_, _| ())?;
            let mut pool = from.to_vec();
            pool.push(cur.clone());
            self.mix(&mut x, &mut d, &pool, late);
            // у вершины, где полный спуск уже кончился, тот же DPS: второй раз туда не ходим
            let seen = |d: f64, peaks: &[f64]| peaks.iter().any(|p| (p - d).abs() < best * 1e-9);
            if d > best * self.deep && !seen(d, &peaks) {
                stats[k].1 += 1;
                (d, x) = self.descend(&x, true, 0, late, &|_, _| ())?;
                peaks.push(d);
            }
            if d > best * (1.0 + 1e-9) {
                stats[k].2 += 1;
                (best, cur) = (d, x);
                near.clear();
                log(&format!("встряска {k}"), best);
                if once {
                    break;
                }
            }
        }
        self.drop = drop;
        // встрясок, из них дошло до полного спуска, удач
        log(&format!("встрясок по видам {stats:?}"), best);
        Some((best, cur))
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
            if let Some((b, r)) = found.and_then(|b| Some((b.dps, self.read(&b.circles)?))) {
                log("пучок", b);
                idle = 0;
                (d, x) = self.descend(&r, true, 0, late, log)?;
            }
        }
        Some((d, x))
    }
}
