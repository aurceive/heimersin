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

use super::data::{Canon, Words};
use super::eval::Fight;
use super::run::Step;
use super::{Oracle, Sim, SimResult};

/// Итог обхода.
#[derive(Clone, Default)]
pub struct Outcome {
    /// Матожидание DPS: урон / (кадры / 60) по каждому исходу.
    pub dps: f64,
    pub damage: f64,
    /// Матожидание длины боя в кадрах.
    pub frames: f64,
    /// Суммарная вероятность исходов (должна быть 1).
    pub prob: f64,
    /// Различных конечных состояний.
    pub ends: usize,
    /// Наибольшее число ветвей на одной границе кадра после слияния.
    pub peak: usize,
    /// Кадров, посчитанных по всем ветвям (с повторами сочетаний бросков).
    pub frames_run: u64,
    /// Конечные состояния и их вероятности, если просили (`keep_ends`).
    pub end_states: Vec<(Fight, f64)>,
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
fn advance(mut n: Node, out: &mut Vec<(Node, Step)>, frames_run: &mut u64) -> SimResult<()> {
    let (s, o) = step_with(&mut n.fight, Vec::new())?;
    *frames_run += 1;
    let at = n.steps;
    n.steps += 1;
    if o.made.is_empty() {
        out.push((n, s));
        return Ok(());
    }
    let p0 = n.p;
    let mut prefix = next_prefix(o.made.clone());
    n.p *= o.prob;
    n.log.push((at, o.made.iter().map(|m| m.0).collect()));
    let (ckpt, log) = (n.ckpt.clone(), n.log[..n.log.len() - 1].to_vec());
    out.push((n, s));
    while let Some(forced) = prefix {
        let mut g = (*ckpt).clone();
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
    explore_with(start, merge_every, false)
}

/// То же, с сохранением конечных состояний (`keep_ends`) — для разбора.
pub fn explore_with(start: Fight, merge_every: i32, keep_ends: bool) -> SimResult<Outcome> {
    let free = !damage_matters(&start.sim);
    let mut res = Outcome::default();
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
                    res.dps += n.p * d / (f / 60.0);
                    res.damage += n.p * d;
                    res.frames += n.p * f;
                    res.prob += n.p;
                    res.ends += 1;
                    if keep_ends {
                        res.end_states.push((n.fight, n.p));
                    }
                }
                Step::Await => unreachable!("to_boundary feeds the program"),
            }
        }
        if frontier.is_empty() {
            return Ok(res);
        }
        let f = frontier[0].fight.sim.f;
        if merge_every <= 1 || f % merge_every == 0 {
            // после слияния урон усреднён: точки возврата — заново, с текущего состояния
            frontier = merge(frontier, free).into_iter().map(|n| Node::new(n.fight, n.p)).collect();
        }
        res.peak = res.peak.max(frontier.len());
        pending = Vec::new();
        for n in frontier {
            advance(n, &mut pending, &mut res.frames_run)?;
        }
    }
}

/// Части состояния, которыми различаются два боя (для разбора, почему ветви не сливаются).
pub fn diff(a: &Fight, b: &Fight) -> Vec<String> {
    fn w<T: Canon + ?Sized>(x: &T) -> Words {
        let mut w = Words::default();
        x.canon(&mut w);
        w
    }
    let (x, y) = (&a.sim, &b.sim);
    let mut out = Vec::new();
    let mut check = |name: String, p: Words, q: Words| {
        if p != q {
            out.push(name);
        }
    };
    check("f".into(), w(&x.f), w(&y.f));
    check("custom".into(), w(&x.custom), w(&y.custom));
    check("tasks".into(), w(&x.tasks), w(&y.tasks));
    check("events".into(), w(&x.events), w(&y.events));
    check("status".into(), w(&x.status), w(&y.status));
    check("player".into(), w(&x.player), w(&y.player));
    for (i, (c, d)) in x.chars.iter().zip(y.chars.iter()).enumerate() {
        check(format!("chars[{i}].energy"), w(&c.energy), w(&d.energy));
        check(format!("chars[{i}].mods"), w(&c.mods), w(&d.mods));
        check(format!("chars[{i}].queue"), w(&c.queue), w(&d.queue));
        check(format!("chars[{i}].state"), w(&c.state), w(&d.state));
        check(format!("chars[{i}]"), w(c), w(d));
    }
    check("combat.enemies".into(), w(&x.combat.enemies), w(&y.combat.enemies));
    check("combat.gadgets".into(), w(&x.combat.gadgets), w(&y.combat.gadgets));
    check("combat.total_damage".into(), w(&x.combat.total_damage), w(&y.combat.total_damage));
    check("shields".into(), w(&x.shields), w(&y.shields));
    check("run".into(), w(&x.run), w(&y.run));
    check("hit_energy".into(), w(&x.hit_energy), w(&y.hit_energy));
    check("vars".into(), w(&x.vars), w(&y.vars));
    check("vm".into(), w(&a.vm), w(&b.vm));
    out
}
