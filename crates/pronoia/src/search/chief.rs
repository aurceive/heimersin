//! Распорядитель поиска с нуля: раздаёт задания работникам ([`super::worker`]) и хранит найденное (docs/search/solve.md).
//!
//! Сам он боёв не играет и часов не держит: время ему говорят при каждом вопросе. Поэтому он одинаково работает над
//! потоками программы и над потоками браузера.
//!
//! **Порядок.** Построить начала; от каждого — короткие подъёмы, от лучших несколько, с разным порядком правок; лучшее
//! поднимать отрезками; у дошедших до вершины — встряски. Чем ближе конец, тем меньше ротаций остаётся в работе. Потом — защита от редких срывов, чистка лишних действий и проверка.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::beam;
use super::measure::{Dps, mean, with_best_end};
use super::polish::Rot;
use super::worker::{Done, Fights, Job, RARE, ROLLS, Seed, Worker, without};

/// Задание с номером и сроком (секунды от начала поиска).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Order {
    pub id: u32,
    pub job: Job,
    pub until: f64,
}

/// Одна ротация в работе и её путь.
struct Line {
    tag: String,
    rot: Rot,
    /// На 200 раскладах поиска.
    dps: f64,
    /// Правки кончились.
    whole: bool,
    wide: bool,
    /// Сколько раз её поднимали.
    climbs: u32,
    /// Сколько заданий сейчас идёт от неё.
    busy: u32,
    seed: u64,
}

/// Начало: построенный круг или готовая ротация.
struct Start {
    tag: String,
    rot: Rot,
    /// DPS построенного, без случайности, и поле главного героя, кадры.
    dps: f64,
    field: i32,
    seed: Option<Seed>,
    /// Сколько подъёмов начато и лучшее из них.
    tries: u32,
    best: f64,
}

/// Конец поиска: шаги, каждый ждёт все свои задания.
enum Stage {
    Search,
    /// Бои лучшей ротации: поисковые и редкие.
    Rare,
    /// Где взрыв ждать не надо: варианты.
    Guard,
    /// Чего стоит каждое действие.
    Spare,
    Trim,
    Check,
    Over,
}

/// Чьё это задание.
enum Whose {
    Build(Seed),
    Ready,
    Start(usize),
    Line(usize),
    /// Конец поиска: номер варианта и место в ответе.
    Part(usize, usize),
}

/// Доля DPS, которую можно отдать за то, чтобы убрать лишние действия.
const SPARE: f64 = 0.001;
/// Время на последние шаги, доля времени поиска.
const TAIL: f64 = 0.12;

/// Сколько ротаций держать в работе, когда прошла доля `x` времени.
fn live(x: f64) -> usize {
    match x {
        x if x < 0.4 => 6,
        x if x < 0.55 => 4,
        x if x < 0.7 => 3,
        x if x < 0.85 => 2,
        _ => 1,
    }
}

pub struct Chief {
    secs: f64,
    seed: u64,
    threads: usize,
    /// Начала, которые ещё не строили, и построенные.
    seeds: Vec<Seed>,
    starts: Vec<Start>,
    short: bool,
    ready: Vec<usize>,
    lines: Vec<Line>,
    out: HashMap<u32, Whose>,
    next: u32,
    turn: u64,
    stage: Stage,
    todo: Vec<(Whose, Job)>,
    /// Ответы шага: по вариантам и местам.
    parts: Vec<Vec<Option<Vec<Vec<Dps>>>>>,
    options: Vec<Rot>,
    /// Взрыв и «взрыв, если готов» каждого героя номерами действий.
    bursts: Vec<(u8, u8)>,
    tags: HashMap<String, String>,
    pub best: Option<(Rot, f64)>,
    /// Сообщения, которых ещё не показывали.
    pub said: Vec<String>,
    /// Среднее и ошибка на проверочных раскладах.
    pub sure: Option<(f64, f64)>,
    /// Говорить о каждом ответе, а не только об удачах.
    pub loud: bool,
    base: (Vec<Dps>, Vec<Dps>),
}

fn value(x: &Dps) -> f64 {
    x.iter().copied().fold(f64::MIN, f64::max)
}

fn key(s: &Seed) -> String {
    format!("{s:?}")
}

impl Chief {
    /// `w` — любой работник этого отряда: от него список начал и действий. `secs` — время поиска без последних шагов,
    /// `threads` — сколько работников.
    pub fn new(w: &Worker, ready: usize, threads: usize, secs: f64, seed: u64) -> Chief {
        let seeds = if ready > 0 { vec![] } else { w.seeds() };
        let act = |who: usize, what: &str| w.team.list.iter().position(|a| a.who == who && a.what == what).map(|x| x as u8);
        let bursts = (0..w.team.names.len()).filter_map(|c| Some((act(c, "burst")?, act(c, "burst?")?))).collect();
        let tags = seeds.iter().map(|s| (key(s), w.tag(s))).collect();
        Chief {
            secs,
            seed,
            threads: threads.max(1),
            seeds,
            starts: vec![],
            short: false,
            ready: (0..ready).rev().collect(),
            lines: vec![],
            out: HashMap::new(),
            next: 0,
            turn: 0,
            stage: Stage::Search,
            todo: vec![],
            parts: vec![],
            options: vec![],
            bursts,
            tags,
            best: None,
            said: vec![],
            sure: None,
            loud: false,
            base: (vec![], vec![]),
        }
    }

    pub fn over(&self) -> bool {
        matches!(self.stage, Stage::Over)
    }

    /// Кончать поиск сейчас: что найдено, то и останется.
    pub fn stop(&mut self) {
        self.stage = Stage::Over;
    }

    fn order(&mut self, whose: Whose, job: Job, until: f64) -> Option<Order> {
        self.next += 1;
        self.out.insert(self.next, whose);
        Some(Order { id: self.next, job, until })
    }

    fn fresh(&mut self) -> u64 {
        self.turn += 1;
        self.seed * 1_000_003 + self.turn
    }

    /// Следующее задание; `None` — свободному потоку пока делать нечего.
    pub fn next(&mut self, now: f64) -> Option<Order> {
        if matches!(self.stage, Stage::Search) {
            if now < self.secs {
                return self.search(now);
            }
            if !self.out.is_empty() {
                return None;
            }
            self.rare();
        }
        let (whose, job) = self.todo.pop()?;
        self.order(whose, job, self.secs * (1.0 + TAIL))
    }

    fn search(&mut self, now: f64) -> Option<Order> {
        if let Some(i) = self.ready.pop() {
            return self.order(Whose::Ready, Job::Ready(i), self.secs);
        }
        let x = now / self.secs;
        if x < 0.35 || self.lines.is_empty() {
            // with few threads building alone could take all the time, and nothing would be climbed
            if let Some(s) = if x < 0.2 || self.starts.is_empty() { self.seed() } else { None } {
                return self.order(Whose::Build(s.clone()), Job::Build(s), self.secs);
            }
            if let Some(i) = self.start() {
                self.starts[i].tries += 1;
                let (rot, seed) = (self.starts[i].rot.clone(), self.fresh());
                return self.order(Whose::Start(i), Job::First { rot, seed }, self.secs);
            }
        }
        // кому сколько: недошедшая до вершины ещё вырастет
        let hope = |l: &Line| l.dps * if l.whole { 1.0 } else if l.climbs == 0 { 1.05 } else { 1.01 };
        let mut rank: Vec<usize> = (0..self.lines.len()).collect();
        rank.retain(|&i| self.lines[i].dps > 0.0);
        rank.sort_by(|&a, &b| hope(&self.lines[b]).total_cmp(&hope(&self.lines[a])));
        let k = live(x).min(rank.len());
        let slice = (0.12 * self.secs).max(3.0);
        // одну и ту же могут поднимать несколько потоков: правки и расклады у них разные, остаётся лучшее
        let crowd = (self.threads / live(x)).max(1) as u32;
        let climb = rank[..k].iter().copied().filter(|&i| !self.lines[i].whole && self.lines[i].busy < crowd).min_by_key(|&i| self.lines[i].busy);
        // встряски — чаще у лучших
        let kick = rank[..k].iter().enumerate().filter(|x| self.lines[*x.1].whole).min_by(|a, b| {
            let load = |x: &(usize, &usize)| (self.lines[*x.1].busy + 1) as f64 * (1 << x.0) as f64;
            load(a).total_cmp(&load(b))
        });
        let (i, up) = match (climb, kick) {
            (Some(i), _) => (i, true),
            (None, Some((_, &i))) => (i, false),
            // все лучшие заняты: поднять кого-нибудь ещё
            (None, None) => (rank.iter().copied().find(|&i| !self.lines[i].whole && self.lines[i].busy == 0)?, true),
        };
        let seed = if up && self.lines[i].busy == 0 { self.lines[i].seed } else { self.fresh() };
        let from: Vec<Rot> = if up { vec![] } else { rank.iter().filter(|&&j| j != i).take(5).map(|&j| self.lines[j].rot.clone()).collect() };
        let l = &mut self.lines[i];
        l.busy += 1;
        let rot = l.rot.clone();
        let job = if up { Job::Climb { rot, wide: l.wide, seed } } else { Job::Kick { rot, from, seed } };
        self.order(Whose::Line(i), job, (now + slice).min(self.secs))
    }

    /// Следующее начало. Сначала — по одному на каждого возможного главного героя, потом — тем, у кого вышло лучше. Когда
    /// все построены — двум лучшим ещё и круги, где главный герой на поле вдвое и вчетверо меньше: из длинного круга в
    /// короткий правками не перейти.
    fn seed(&mut self) -> Option<Seed> {
        let asked = |c: Option<usize>| self.out.values().any(|w| matches!(w, Whose::Build(o) if c.is_none_or(|c| o.carry == c)));
        if !self.seeds.is_empty() {
            let worth = |s: &Seed| {
                let mine = self.starts.iter().filter(|b| b.seed.as_ref().is_some_and(|x| x.carry == s.carry)).map(|b| b.dps).fold(-1.0, f64::max);
                if mine < 0.0 && !asked(Some(s.carry)) { f64::INFINITY } else { mine }
            };
            let i = (0..self.seeds.len()).rev().max_by(|&a, &b| worth(&self.seeds[a]).total_cmp(&worth(&self.seeds[b])))?;
            return Some(self.seeds.remove(i));
        }
        if !self.short && !asked(None) {
            let mut v: Vec<&Start> = self.starts.iter().filter(|s| s.seed.is_some()).collect();
            if v.is_empty() {
                return None;
            }
            self.short = true;
            v.sort_by(|a, b| b.dps.total_cmp(&a.dps));
            for (field, s) in v.into_iter().take(2).filter_map(|x| Some((x.field, x.seed.as_ref()?))) {
                for k in [2, 4] {
                    let t = Seed { longest: Some((field / k).max(40)), ..s.clone() };
                    self.tags.insert(key(&t), format!("{}*", self.tags[&key(s)]));
                    self.seeds.push(t);
                }
            }
            return self.seed();
        }
        None
    }

    /// От какого начала подниматься: сначала от каждого по разу, потом чаще от тех, где вышло лучше.
    fn start(&self) -> Option<usize> {
        const MOST: u32 = 6;
        let worth = |s: &Start| if s.tries == 0 { f64::INFINITY } else { s.best * 0.98f64.powi(s.tries as i32) };
        (0..self.starts.len()).filter(|&i| self.starts[i].tries < MOST).max_by(|&a, &b| {
            let (a, b) = (&self.starts[a], &self.starts[b]);
            worth(a).total_cmp(&worth(b)).then(a.dps.total_cmp(&b.dps))
        })
    }

    fn better(&mut self, rot: &Rot, dps: f64, now: f64, tag: &str) {
        if self.best.as_ref().is_none_or(|b| dps > b.1 * (1.0 + 1e-6)) {
            self.best = Some((rot.clone(), dps));
            self.said.push(format!("[{now:5.1} с] {tag}: {dps:.0}"));
        }
    }

    /// Ответ на задание `id`. Лучшая ротация — в [`Chief::best`].
    pub fn done(&mut self, id: u32, got: Done, now: f64) {
        let Some(whose) = self.out.remove(&id) else { return };
        if self.loud {
            let what = match &whose {
                Whose::Build(s) => format!("начало {}", self.tags[&key(s)]),
                Whose::Ready => "готовая".into(),
                Whose::Start(i) => format!("подъём {}", self.starts[*i].tag),
                Whose::Line(i) => format!("{} {} ({:.0})", if self.lines[*i].whole { "встряска" } else { "спуск" }, self.lines[*i].tag, self.lines[*i].dps),
                Whose::Part(..) => String::new(),
            };
            let how = match &got {
                Done::Found { dps, whole, wide, .. } => format!("{dps:.0}{}{}", if *wide { ", первый круг" } else { "" }, if *whole { ", вершина" } else { "" }),
                _ => "ничего".into(),
            };
            if !what.is_empty() {
                self.said.push(format!("  {now:5.1} {what}: {how}"));
            }
        }
        match (whose, got) {
            (Whose::Build(s), Done::Found { rot, dps, field, .. }) => {
                let tag = self.tags[&key(&s)].clone();
                // от разных условий ожидания бывает один и тот же круг
                if !self.starts.iter().any(|x| x.rot == rot) {
                    self.starts.push(Start { tag, rot, dps, field, seed: Some(s), tries: 0, best: 0.0 });
                }
            }
            (Whose::Ready, Done::Found { rot, dps, .. }) => {
                self.add("готовая".into(), rot, dps, now);
            }
            (Whose::Start(i), Done::Found { rot, dps, .. }) => {
                self.starts[i].best = self.starts[i].best.max(dps);
                self.add(self.starts[i].tag.clone(), rot, dps, now);
            }
            (Whose::Line(i), got) => {
                let turn = self.fresh();
                let l = &mut self.lines[i];
                l.busy -= 1;
                let Done::Found { rot, dps, whole, wide, .. } = got else {
                    // встаёт почти в каждом раскладе: поднимать нечего
                    if !l.whole {
                        l.dps = 0.0;
                    }
                    return;
                };
                let up = dps > l.dps * (1.0 + 1e-6);
                if !l.whole {
                    l.climbs += 1;
                    // на всех раскладах хуже — эти четыре обманули: дальше на других
                    (l.whole, l.wide) = (whole, wide);
                    if !up {
                        l.seed = turn;
                    }
                }
                if up {
                    (l.rot, l.dps) = (rot.clone(), dps);
                    let tag = l.tag.clone();
                    self.better(&rot, dps, now, &tag);
                }
            }
            (Whose::Part(i, k), Done::Values(v)) => {
                self.parts[i][k] = Some(v);
                self.turn_page(now);
            }
            (Whose::Part(..), Done::Found { rot, dps, .. }) => {
                // чистка
                let was = self.best.as_ref().map_or(0.0, |b| b.1);
                if dps >= was * (1.0 - 1.5 * SPARE) {
                    let count = |r: &Rot| r.iter().map(Vec::len).sum::<usize>();
                    let gone = self.best.as_ref().map_or(0, |b| count(&b.0)) - count(&rot);
                    if gone > 0 {
                        self.said.push(format!("[{now:5.1} с] без {gone} лишних действий: {dps:.0}"));
                    }
                    self.best = Some((rot, dps));
                }
                self.check();
            }
            // чистка не удалась или расклад не сыгрался
            (Whose::Part(..), Done::Nothing) => self.check(),
            _ => {}
        }
    }

    fn add(&mut self, tag: String, rot: Rot, dps: f64, now: f64) {
        if dps <= 0.0 || self.lines.iter().any(|l| l.rot == rot) {
            return;
        }
        self.better(&rot, dps, now, &tag);
        let seed = self.fresh();
        self.lines.push(Line { tag, rot, dps, whole: false, wide: false, climbs: 0, busy: 0, seed });
    }

    // --- конец поиска ---

    /// Задания шага: каждому варианту — его части.
    fn page(&mut self, stage: Stage, jobs: Vec<Vec<Job>>) {
        self.stage = stage;
        self.parts = jobs.iter().map(|v| vec![None; v.len()]).collect();
        self.todo = jobs.into_iter().enumerate().flat_map(|(i, v)| v.into_iter().enumerate().map(move |(k, j)| (Whose::Part(i, k), j))).collect();
        self.todo.reverse();
    }

    /// Оценка `rot` частями по `step` раскладов.
    fn split(rot: &Rot, fights: Fights, n: usize, step: usize) -> Vec<Job> {
        (0..n).step_by(step).map(|k| Job::Score { rots: vec![rot.clone()], fights, from: k, to: (k + step).min(n) }).collect()
    }

    fn rare(&mut self) {
        let Some((rot, _)) = self.best.clone() else {
            self.stage = Stage::Over;
            return;
        };
        self.page(Stage::Rare, vec![Self::split(&rot, Fights::Search, ROLLS, 50), Self::split(&rot, Fights::Rare, RARE, 50)]);
    }

    fn all(&self, i: usize) -> Vec<Dps> {
        self.parts[i].iter().flatten().flat_map(|v| v[0].iter().copied()).collect()
    }

    /// Шаг кончился — следующий.
    fn turn_page(&mut self, now: f64) {
        if self.parts.iter().flatten().any(|p| p.is_none()) {
            return;
        }
        match self.stage {
            Stage::Rare => {
                self.base = (self.all(0), self.all(1));
                self.guard();
            }
            Stage::Guard => {
                let (each, long) = &self.base;
                let bad = self.bad();
                let was = self.worth(each, &bad.iter().map(|&i| long[i]).collect::<Vec<_>>());
                let v: Vec<f64> = (0..self.options.len()).map(|i| self.worth(&self.parts[i][0].as_ref().unwrap()[0], &self.parts[i][1].as_ref().unwrap()[0])).collect();
                let Some(i) = (0..v.len()).max_by(|&a, &b| v[a].total_cmp(&v[b])).filter(|&i| v[i] > was + 1e-6) else { return self.spare() };
                self.said.push(format!("[{now:5.1} с] плохих раскладов {:.1} %, взрывы по готовности: {was:.0} → {:.0}", bad.len() as f64 * 100.0 / RARE as f64, v[i]));
                let rot = self.options[i].clone();
                self.best = Some((rot, mean(&self.parts[i][0].as_ref().unwrap()[0])));
                self.rare();
            }
            Stage::Spare => {
                let base = mean(&self.parts[0][0].as_ref().unwrap()[0]);
                let mut v: Vec<(f64, (usize, usize))> = self.parts[1].iter().flatten().flatten().map(|v| mean(v)).zip(self.places()).filter(|x| x.0 > base * 0.997).collect();
                v.sort_by(|a, b| b.0.total_cmp(&a.0));
                if v.is_empty() {
                    return self.check();
                }
                let places = v.into_iter().take(40).map(|x| x.1).collect();
                let rot = self.best.as_ref().unwrap().0.clone();
                self.page(Stage::Trim, vec![vec![Job::Trim { rot, places, spare: SPARE }]]);
            }
            Stage::Check => {
                let v = with_best_end(&self.all(0));
                let (n, m) = (v.len() as f64, beam::mean(&v));
                self.sure = Some((m, (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n * (n - 1.0))).sqrt()));
                self.stage = Stage::Over;
            }
            _ => {}
        }
    }

    /// Редкие расклады, где лучшая ротация срывается.
    fn bad(&self) -> Vec<usize> {
        let floor = mean(&self.base.1) * 0.9;
        (0..self.base.1.len()).filter(|&i| value(&self.base.1[i]) < floor).collect()
    }

    /// Среднее, куда плохие расклады входят со своим весом, а обычные — без плохих среди них.
    fn worth(&self, each: &[Dps], bad: &[Dps]) -> f64 {
        let w = bad.len() as f64 / RARE as f64;
        let floor = mean(&self.base.1) * 0.9;
        let good: Vec<Dps> = each.iter().zip(&self.base.0).filter(|x| value(x.1) >= floor).map(|x| *x.0).collect();
        mean(&good) * (1.0 - w) + if bad.is_empty() { 0.0 } else { mean(bad) * w }
    }

    /// Взрыв, на который в редком раскладе не хватает энергии, останавливает бой на минуту. На нескольких раскладах этого
    /// не видно, поэтому условие готовности пробуется отдельно.
    fn guard(&mut self) {
        let bad = self.bad();
        let rot = self.best.as_ref().unwrap().0.clone();
        let mut v: Vec<Rot> = vec![];
        for &(hard, soft) in self.bursts.iter().filter(|_| !bad.is_empty()) {
            for set in [1u32, 63, 62] {
                let mut x = rot.clone();
                for (_, l) in x.iter_mut().enumerate().filter(|x| set >> x.0 & 1 == 1) {
                    l.iter_mut().filter(|a| **a == hard).for_each(|a| *a = soft);
                }
                if x != rot && !v.contains(&x) {
                    v.push(x);
                }
            }
        }
        if v.is_empty() {
            return self.spare();
        }
        let job = |x: &Rot| vec![Job::Score { rots: vec![x.clone()], fights: Fights::Search, from: 0, to: ROLLS }, Job::Pick { rot: x.clone(), fights: Fights::Rare, rolls: bad.clone() }];
        let jobs = v.iter().map(job).collect();
        self.options = v;
        self.page(Stage::Guard, jobs);
    }

    /// Места действий, которые можно убрать: в первом круге и во втором, то есть во всех остальных.
    fn places(&self) -> Vec<(usize, usize)> {
        let r = &self.best.as_ref().unwrap().0;
        r.iter().enumerate().take(2).filter(|c| c.1.len() > 1).flat_map(|(c, l)| (0..l.len()).map(move |k| (c, k))).collect()
    }

    fn spare(&mut self) {
        const ON: usize = 8;
        let rot = self.best.as_ref().unwrap().0.clone();
        let less: Vec<Rot> = self
            .places()
            .into_iter()
            .map(|(c, k)| without(&rot, c, k))
            .collect();
        let score = |v: &[Rot]| Job::Score { rots: v.to_vec(), fights: Fights::Search, from: 0, to: ON };
        self.page(Stage::Spare, vec![vec![score(&[rot])], less.chunks(12).map(score).collect()]);
    }

    fn check(&mut self) {
        let rot = self.best.as_ref().unwrap().0.clone();
        self.page(Stage::Check, vec![Self::split(&rot, Fights::Check, 300, 30)]);
    }
}
