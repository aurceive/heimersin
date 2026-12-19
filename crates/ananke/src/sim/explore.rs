//! Точное матожидание боя по всем ветвям случайности.
//!
//! Бой идёт кадр за кадром сразу во всех ветвях. Кадр каждой ветви считается с [`Oracle`]:
//! броски по порядку получают заданные исходы. Первое сочетание исходов считается на месте,
//! остальные — с точки возврата (копии с последнего слияния) повтором записанных выборов, так
//! что копия нужна не на каждый кадр, а на слияние и на редкие кадры с бросками. Ветви в одинаковом состоянии сливаются, вероятности складываются
//! (слияние — по каноническому виду, [`Canon`]). Накопленный урон на будущее боя не влияет,
//! поэтому при слиянии он заменяется своим условным матожиданием и в сравнение не входит.
//!
//! Ответ — матожидание DPS (урон, делённый на длину боя в секундах, по каждому исходу),
//! урона и длины боя. Это не приближение: при среднем крите оно точно, пока от крита ничего
//! не зависит (у отряда user так).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use super::data::{Canon, Words};
use super::eval::Fight;
use super::run::Step;
use super::{Oracle, Sim, SimResult};

/// Настройки обхода.
#[derive(Clone, Debug)]
pub struct Opts {
    /// Кадров между слияниями.
    pub merge_every: i32,
    /// Сохранять конечные состояния (для разбора).
    pub keep_ends: bool,
    /// Отбор при слиянии: ветви с вероятностью меньше этой отбрасываются.
    pub min_prob: f64,
    /// Отбор при слиянии: остаются столько самых вероятных ветвей.
    pub max_branches: usize,
    /// Верхняя граница скорости урона, DPS: урон за любые `t` секунд — не больше `dps_cap · t`.
    /// На ней держится строгий остаток отброшенных ветвей; бесконечность — граница не известна.
    pub dps_cap: f64,
    /// Сохранить ветви на первом слиянии не раньше этого кадра (для разбора); 0 — нет.
    pub keep_frontier_at: i32,
}

impl Default for Opts {
    fn default() -> Opts {
        Opts {
            merge_every: 60,
            keep_ends: false,
            min_prob: 0.0,
            max_branches: usize::MAX,
            dps_cap: f64::INFINITY,
            keep_frontier_at: 0,
        }
    }
}

/// Куда ушло время и как росли ветви.
#[derive(Clone, Debug, Default)]
pub struct Profile {
    /// Секунды: первый исход кадра на месте, повтор с точки возврата, копии, канонический вид и
    /// слияние.
    pub t_step: f64,
    pub t_replay: f64,
    pub t_clone: f64,
    pub t_merge: f64,
    /// Шагов ветвей всего, из них с бросками; добавочных исходов; кадров повтора.
    pub steps: u64,
    pub steps_drawn: u64,
    pub extra_outcomes: u64,
    pub replay_frames: u64,
    /// Слияния: кадр, ветвей до слияния, после, после отбора.
    pub merges: Vec<(i32, usize, usize, usize)>,
}

/// Строгий интервал величины.
#[derive(Clone, Copy, Debug, Default)]
pub struct Bounds {
    pub lo: f64,
    pub hi: f64,
}

/// Итог обхода. Точная часть — по доигранным ветвям; отброшенные дают интервал.
#[derive(Clone, Default)]
pub struct Outcome {
    /// Вклад доигранных ветвей: сумма p · DPS (урон / (кадры / 60) по каждому исходу).
    pub dps: f64,
    pub damage: f64,
    /// Вклад доигранных ветвей в длину боя, кадры.
    pub frames: f64,
    /// Вероятность доигранных ветвей (без отбора — 1).
    pub prob: f64,
    /// Вероятность отброшенных ветвей.
    pub dropped: f64,
    /// Строгие интервалы матожидания с учётом отброшенных ветвей.
    pub dps_bounds: Bounds,
    pub damage_bounds: Bounds,
    pub frames_bounds: Bounds,
    /// Различных конечных состояний.
    pub ends: usize,
    /// Наибольшее число ветвей на одной границе кадра после слияния и отбора.
    pub peak: usize,
    /// Кадров, посчитанных по всем ветвям (с повторами сочетаний бросков).
    pub frames_run: u64,
    /// Конечные состояния и их вероятности, если просили (`keep_ends`).
    pub end_states: Vec<(Fight, f64)>,
    /// Ветви на слиянии `keep_frontier_at` и их вероятности.
    pub frontier_states: Vec<(Fight, f64)>,
    pub profile: Profile,
}

impl Outcome {
    /// Оценка DPS: доигранные ветви, нормированные на свою вероятность. Без отбора — точный
    /// ответ; с отбором — внутри `dps_bounds` не обязательно.
    pub fn dps_estimate(&self) -> f64 {
        self.dps / self.prob
    }
}

/// Ветвь: состояние, вероятность и точка возврата — копия с последнего слияния и выборы в
/// бросках после неё (по номеру шага), чтобы получить состояние до любого шага повтором.
struct Node {
    fight: Fight,
    p: f64,
    ckpt: Arc<Fight>,
    log: Vec<(u32, Vec<u32>)>,
    steps: u32,
}

impl Node {
    fn new(fight: Fight, p: f64) -> Node {
        Node { ckpt: Arc::new(fight.clone()), fight, p, log: Vec::new(), steps: 0 }
    }
}

fn step(f: &mut Fight) -> SimResult<Step> {
    f.frame()?;
    f.to_boundary()
}

/// Шаг с данными исходами бросков; вероятность этих исходов и сами выборы.
fn step_with(f: &mut Fight, forced: Vec<u32>) -> SimResult<(Step, Oracle)> {
    f.sim.oracle = Some(Oracle::new(forced));
    let s = step(f)?;
    Ok((s, f.sim.oracle.take().unwrap()))
}

/// Следующее сочетание исходов после сделанного: последний бросок, у которого есть ещё исход.
fn next_prefix(mut made: Vec<(u32, u32)>) -> Option<Vec<u32>> {
    while let Some((c, n)) = made.pop() {
        if c + 1 < n {
            let mut p: Vec<u32> = made.iter().map(|m| m.0).collect();
            p.push(c + 1);
            return Some(p);
        }
    }
    None
}

/// Шаг ветви во всех исходах. Первый исход считается на месте; остальные — с точки возврата
/// повтором записанных выборов.
fn advance(mut n: Node, out: &mut Vec<(Node, Step)>, frames_run: &mut u64, pr: &mut Profile) -> SimResult<()> {
    let t = Instant::now();
    let (s, o) = step_with(&mut n.fight, Vec::new())?;
    pr.t_step += t.elapsed().as_secs_f64();
    pr.steps += 1;
    *frames_run += 1;
    let at = n.steps;
    n.steps += 1;
    if o.made.is_empty() {
        out.push((n, s));
        return Ok(());
    }
    pr.steps_drawn += 1;
    let p0 = n.p;
    let mut prefix = next_prefix(o.made.clone());
    n.p *= o.prob;
    n.log.push((at, o.made.iter().map(|m| m.0).collect()));
    let (ckpt, log) = (n.ckpt.clone(), n.log[..n.log.len() - 1].to_vec());
    out.push((n, s));
    while let Some(forced) = prefix {
        let t = Instant::now();
        let mut g = (*ckpt).clone();
        pr.t_clone += t.elapsed().as_secs_f64();
        let t = Instant::now();
        pr.extra_outcomes += 1;
        pr.replay_frames += at as u64;
        let mut li = 0;
        for k in 0..at {
            let f = if li < log.len() && log[li].0 == k {
                li += 1;
                log[li - 1].1.clone()
            } else {
                Vec::new()
            };
            step_with(&mut g, f)?;
            *frames_run += 1;
        }
        let (s, o) = step_with(&mut g, forced)?;
        *frames_run += 1;
        pr.t_replay += t.elapsed().as_secs_f64();
        prefix = next_prefix(o.made.clone());
        let mut l = log.clone();
        l.push((at, o.made.iter().map(|m| m.0).collect()));
        out.push((Node { fight: g, p: p0 * o.prob, ckpt: ckpt.clone(), log: l, steps: at + 1 }, s));
    }
    Ok(())
}

/// Урон влияет на ход боя (частицы по порогу урона или HP цели): тогда он входит в состояние.
fn damage_matters(sim: &Sim) -> bool {
    sim.combat.enemies.iter().any(|e| e.particle_drops.is_some() || e.particle_threshold > 0.0)
}

/// Канонический вид для слияния: без накопленного урона, если он на бой не влияет.
fn key(f: &mut Fight, free: bool) -> Words {
    f.sim.forget_dead();
    let mut w = Words::default();
    if !free {
        f.canon(&mut w);
        return w;
    }
    let total = std::mem::take(&mut f.sim.combat.total_damage);
    let saved: Vec<(f64, f64)> =
        f.sim.combat.enemies.iter_mut().map(|e| (std::mem::take(&mut e.hp), std::mem::take(&mut e.damage_taken))).collect();
    f.canon(&mut w);
    f.sim.combat.total_damage = total;
    for (e, (hp, taken)) in f.sim.combat.enemies.iter_mut().zip(saved) {
        e.hp = hp;
        e.damage_taken = taken;
    }
    w
}

/// Начало боя до первой границы кадра во всех исходах (копия на каждое сочетание).
fn start_all(start: Fight, frames_run: &mut u64) -> SimResult<Vec<(Node, Step)>> {
    let mut out = Vec::new();
    let mut prefix = Some(Vec::new());
    while let Some(forced) = prefix {
        let mut f = start.clone();
        f.sim.oracle = Some(Oracle::new(forced));
        let s = f.to_boundary()?;
        *frames_run += 1;
        let o = f.sim.oracle.take().unwrap();
        prefix = next_prefix(o.made.clone());
        out.push((Node::new(f, o.prob), s));
    }
    Ok(out)
}

/// Слияние ветвей в одинаковом состоянии: вероятности складываются, урон — условное среднее.
fn merge(nodes: Vec<Node>, free: bool) -> Vec<Node> {
    if nodes.len() < 2 {
        return nodes;
    }
    let mut index: HashMap<Words, usize> = HashMap::new();
    let mut out: Vec<Node> = Vec::new();
    for mut n in nodes {
        let k = key(&mut n.fight, free);
        match index.get(&k) {
            None => {
                index.insert(k, out.len());
                out.push(n);
            }
            Some(&i) => {
                let m = &mut out[i];
                let p = m.p + n.p;
                let (a, b) = (&mut m.fight.sim.combat, &n.fight.sim.combat);
                a.total_damage = (a.total_damage * m.p + b.total_damage * n.p) / p;
                for (x, y) in a.enemies.iter_mut().zip(b.enemies.iter()) {
                    // HP нужно только для проверки, что цель не погибла: берём худший случай
                    x.hp = x.hp.min(y.hp);
                    x.damage_taken = x.damage_taken.max(y.damage_taken);
                }
                m.p = p;
            }
        }
    }
    out
}

/// Матожидание боя `start` (ещё не начатого) по всем ветвям; слияние — каждые `merge_every`
/// кадров.
pub fn explore(start: Fight, merge_every: i32) -> SimResult<Outcome> {
    explore_with(start, &Opts { merge_every, ..Opts::default() })
}

/// Границы вклада отброшенной ветви: на кадре `f` с накопленным (условно средним) уроном `d`.
/// Дальше урон растёт не быстрее `rate` за кадр, бой длится до `t_max` кадров (в режиме урона —
/// сколько угодно). DPS = 60 · D / T, где D ≤ d + rate · (T − f): при T ≥ f он не больше
/// 60 · max(d / f, rate), а при T = t_max — не больше 60 · (d + rate · (t_max − f)) / t_max.
fn dropped_bounds(d: f64, f: f64, rate: f64, t_max: f64) -> (Bounds, Bounds, Bounds) {
    let f = f.max(1.0);
    let dps = if t_max.is_finite() {
        Bounds { lo: 60.0 * d / t_max, hi: 60.0 * (d + rate * (t_max - f)) / t_max }
    } else {
        Bounds { lo: 0.0, hi: 60.0 * (d / f).max(rate) }
    };
    let damage = Bounds { lo: d, hi: d + rate * (t_max - f) };
    let frames = Bounds { lo: if t_max.is_finite() { t_max } else { f }, hi: t_max };
    (dps, damage, frames)
}

/// Обход с настройками.
pub fn explore_with(start: Fight, o: &Opts) -> SimResult<Outcome> {
    let free = !damage_matters(&start.sim);
    let rate = o.dps_cap / 60.0;
    // без режима урона бой кончается ровно на длительности (по умолчанию 90 с, как в `begin`)
    let t_max = match (start.sim.flags.damage_mode, start.sim.duration) {
        (true, _) => f64::INFINITY,
        (false, 0.0) => 90.0 * 60.0,
        (false, d) => (d * 60.0).trunc(),
    };
    let mut res = Outcome::default();
    // вклад отброшенных ветвей: (низ, верх) по DPS, урону, кадрам
    let mut drop = [Bounds::default(); 3];
    let mut pending = start_all(start, &mut res.frames_run)?;
    loop {
        let mut frontier = Vec::new();
        for (n, step) in pending {
            match step {
                Step::Frame => frontier.push(n),
                Step::End => {
                    let sim = &n.fight.sim;
                    if sim.flags.damage_mode && sim.combat.enemies.iter().any(|e| !e.base.alive) {
                        return Err("a target died: target HP under branching is not exact yet".into());
                    }
                    let (d, f) = (sim.combat.total_damage, sim.f as f64);
                    let dps = d / (f / 60.0);
                    if dps > o.dps_cap * (1.0 + 1e-12) {
                        return Err(format!("a branch made {dps} DPS, over the bound {}", o.dps_cap));
                    }
                    res.dps += n.p * dps;
                    res.damage += n.p * d;
                    res.frames += n.p * f;
                    res.prob += n.p;
                    res.ends += 1;
                    if o.keep_ends {
                        res.end_states.push((n.fight, n.p));
                    }
                }
                Step::Await => unreachable!("to_boundary feeds the program"),
            }
        }
        if frontier.is_empty() {
            break;
        }
        let f = frontier[0].fight.sim.f;
        if o.merge_every <= 1 || f % o.merge_every == 0 {
            let before = frontier.len();
            let t = Instant::now();
            frontier = merge(frontier, free);
            res.profile.t_merge += t.elapsed().as_secs_f64();
            let after = frontier.len();
            // после слияния урон усреднён: точки возврата — заново, с текущего состояния
            let t = Instant::now();
            frontier = frontier.into_iter().map(|n| Node::new(n.fight, n.p)).collect();
            res.profile.t_clone += t.elapsed().as_secs_f64();
            if o.min_prob > 0.0 || frontier.len() > o.max_branches {
                frontier.sort_by(|a, b| b.p.total_cmp(&a.p));
                let keep = frontier.iter().take(o.max_branches).take_while(|n| n.p >= o.min_prob).count();
                for n in frontier.drain(keep..) {
                    let (a, b, c) = dropped_bounds(n.fight.sim.combat.total_damage, f as f64, rate, t_max);
                    for (acc, x) in drop.iter_mut().zip([a, b, c]) {
                        acc.lo += n.p * x.lo;
                        acc.hi += n.p * x.hi;
                    }
                    res.dropped += n.p;
                }
            }
            res.profile.merges.push((f, before, after, frontier.len()));
            if o.keep_frontier_at > 0 && f >= o.keep_frontier_at && res.frontier_states.is_empty() {
                res.frontier_states = frontier.iter().map(|n| (n.fight.clone(), n.p)).collect();
            }
        }
        res.peak = res.peak.max(frontier.len());
        pending = Vec::new();
        for n in frontier {
            advance(n, &mut pending, &mut res.frames_run, &mut res.profile)?;
        }
    }
    res.dps_bounds = Bounds { lo: res.dps + drop[0].lo, hi: res.dps + drop[0].hi };
    res.damage_bounds = Bounds { lo: res.damage + drop[1].lo, hi: res.damage + drop[1].hi };
    res.frames_bounds = Bounds { lo: res.frames + drop[2].lo, hi: res.frames + drop[2].hi };
    Ok(res)
}

/// Части состояния боя по отдельности (для разбора, почему ветви не сливаются). Накопленный
/// урон и HP целей сюда не входят.
pub fn parts(a: &Fight) -> Vec<(String, Words)> {
    fn w<T: Canon + ?Sized>(x: &T) -> Words {
        let mut w = Words::default();
        x.canon(&mut w);
        w
    }
    let x = &a.sim;
    let mut out = vec![
        ("f".to_string(), w(&x.f)),
        ("custom".into(), w(&x.custom)),
        ("tasks".into(), w(&x.tasks)),
        ("events".into(), w(&x.events)),
        ("status".into(), w(&x.status)),
        ("player".into(), w(&x.player)),
    ];
    for (i, c) in x.chars.iter().enumerate() {
        out.push((format!("chars[{i}].energy"), w(&c.energy)));
        out.push((format!("chars[{i}].mods"), w(&c.mods)));
        out.push((format!("chars[{i}].queue"), w(&c.queue)));
        out.push((format!("chars[{i}].state"), w(&c.state)));
        let mut rest = c.clone();
        rest.energy = 0.0;
        rest.mods.clear();
        rest.queue = Default::default();
        out.push((format!("chars[{i}].rest"), w(&rest)));
    }
    let mut en = x.combat.enemies.clone();
    for e in en.iter_mut() {
        e.hp = 0.0;
        e.damage_taken = 0.0;
    }
    out.push(("enemies".into(), w(&en)));
    out.push(("gadgets".into(), w(&x.combat.gadgets)));
    out.push(("shields".into(), w(&x.shields)));
    out.push(("run".into(), w(&x.run)));
    out.push(("last_energy_drop".into(), w(&x.last_energy_drop)));
    out.push(("hit_energy.current".into(), w(&x.hit_energy.current)));
    out.push(("hit_energy.summed".into(), w(&x.hit_energy.summed)));
    out.push(("hit_energy.icd".into(), w(&x.hit_energy.icd)));
    out.push(("hit_energy.icd_live".into(), w(&(x.hit_energy.icd - x.f).max(0))));
    out.push(("vars".into(), w(&x.vars)));
    out.push(("vm".into(), w(&a.vm)));
    out
}

/// Части состояния, которыми различаются два боя.
pub fn diff(a: &Fight, b: &Fight) -> Vec<String> {
    parts(a).into_iter().zip(parts(b)).filter(|(p, q)| p.1 != q.1).map(|(p, _)| p.0).collect()
}
