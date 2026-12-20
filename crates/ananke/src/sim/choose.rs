//! Свободный выбор действий: узел решения в обходе ветвей.
//!
//! Бой без программы ротации: когда бою нужно действие, выбирает оракул бросков
//! ([`super::Oracle`]) среди допустимых действий. Обход ([`super::explore`]) перебирает все
//! выборы, как исходы бросков, — получается граф состояний сразу по всем ротациям. Вероятность
//! ветви выбор не меняет (вес исхода 1): это узел максимума, а не среднего.
//!
//! Игрок видит, готов ли взрыв: в распределении энергии готовность читается до выбора, и
//! выбор делается уже в своей ветви.
//!
//! Допустимо действие активного персонажа или смена на другого, которое выполняется сразу или
//! после ожидания анимации и отката смены, но не после ожидания перезарядки или энергии.

use super::eval::Fight;
use super::player::NotReady;
use super::run::{ActionEval, Step};
use super::types::{Action, Params};
use super::{Oracle, Sim, SimResult};

/// Свободный выбор: решения до кадра `horizon`, потом действий больше нет.
#[derive(Clone, Copy, Debug)]
pub struct Free {
    pub horizon: i32,
    /// Только обычная атака, навык (и с удержанием), взрыв и смена — без заряженной, прицела,
    /// рывка и прыжка.
    pub core: bool,
    /// Разрешённые действия: бит `16 · персонаж + действие` (навык с удержанием — бит 15, смена
    /// — на этого персонажа); 0 — все.
    pub allow: u64,
}

crate::canon_struct!(Free { horizon, core, allow });

impl Free {
    /// Бит действия в `allow`.
    pub fn bit(c: usize, a: Action, hold: bool) -> u64 {
        1 << (16 * c + if hold { 15 } else { a as usize })
    }
}

/// Сколько кадров действие может ждать анимации или отката смены.
const WAIT_LIMIT: i32 = 120;

/// Действия на выбор: все виды действий активного персонажа и смена на каждого другого.
fn candidates(sim: &Sim, core: bool, allow: u64) -> Vec<ActionEval> {
    let mut v = candidates_all(sim, core);
    if allow != 0 {
        // у смены — персонаж, на которого меняют
        v.retain(|x| allow & Free::bit(x.char, x.action, !x.param.is_empty()) != 0);
    }
    v
}

fn candidates_all(sim: &Sim, core: bool) -> Vec<ActionEval> {
    let a = sim.player.active;
    let mut v = Vec::new();
    let all = [Action::Attack, Action::Charge, Action::Skill, Action::Burst, Action::Aim, Action::Dash, Action::Jump];
    for act in all.into_iter().filter(|x| !core || matches!(x, Action::Attack | Action::Skill | Action::Burst)) {
        v.push(ActionEval { char: a, action: act, param: Params::new() });
    }
    v.push(ActionEval { char: a, action: Action::Skill, param: Params::from([("hold".to_string(), 1)]) });
    for c in 0..sim.chars.len() {
        if c != a {
            v.push(ActionEval { char: c, action: Action::Swap, param: Params::new() });
        }
    }
    v
}

/// Действие выполнится: готово сейчас (или ждёт только анимацию и откат смены), выполняется
/// без ошибки и не пустое.
pub(super) fn possible(sim: &Sim, x: &ActionEval) -> bool {
    let mut g = sim.clone();
    g.oracle = Some(Oracle::new(Vec::new()));
    g.flags.skip_invalid = false;
    g.flags.skip_waiting_after = 0;
    match g.ready_check(x.action, x.char, &x.param) {
        Ok(()) | Err(NotReady::Player) => {}
        Err(NotReady::Action) if x.action == Action::Swap => {}
        _ => return false,
    }
    let f0 = g.f;
    if g.input(Some(x.clone())).is_err() {
        return false;
    }
    loop {
        match g.run_phases() {
            Err(_) => return false,
            // снова нужно действие в том же кадре: действие пустое
            Ok(Step::Await) => return g.f > f0,
            Ok(Step::End) => return true,
            Ok(Step::Frame) => {
                if !g.waiting_ready() {
                    return true;
                }
                if g.f - f0 >= WAIT_LIMIT || g.frame().is_err() {
                    return false;
                }
            }
        }
    }
}

/// Сколько действий возможно сейчас (как при свободном выборе): все виды действий активного
/// героя (с `core` — только атака, навык, удержание, взрыв) и смена на каждого другого.
pub fn options(sim: &Sim, core: bool) -> usize {
    candidates(sim, core, 0).into_iter().filter(|x| possible(sim, x)).count()
}

impl Fight {
    /// Следующее действие при свободном выборе.
    pub(super) fn choose(&mut self) -> SimResult<Option<ActionEval>> {
        let fr = self.free.expect("free choice");
        if self.sim.f >= fr.horizon {
            return Ok(None);
        }
        let a = self.sim.player.active;
        if self.sim.edist.is_some() {
            // игрок видит готовность взрыва
            let _ = self.sim.energy_full(a);
        }
        let ok: Vec<ActionEval> = candidates(&self.sim, fr.core, fr.allow).into_iter().filter(|x| possible(&self.sim, x)).collect();
        if ok.is_empty() {
            return Err(format!("frame {}: no action is possible", self.sim.f));
        }
        let k = self.sim.draw(&vec![1.0; ok.len()]);
        Ok(Some(ok[k].clone()))
    }
}

/// Точный оптимум по всем ротациям на коротком бою — для замера, сколько состояний пришлось бы
/// держать ветвям и границам. Бой без случайности (кроме выбора действий): решения до кадра
/// `Free::horizon`, бой — до своей длительности.
pub struct Dp {
    /// Слои по кадрам: кадр и число состояний.
    pub layers: Vec<(i32, usize)>,
    /// Оптимум: урон за бой.
    pub opt: f64,
    /// Состояний, отсечённых сдвигом: та же ситуация была раньше с не меньшим уроном.
    pub shifted: usize,
    /// По слоям: лучший урон пути через состояние (лучший префикс + лучший остаток) и ценность
    /// остатка — по каждому состоянию.
    pub through: Vec<Vec<(f64, f64, f64)>>,
    /// Выборы оптимального пути по порядку: с ними оракул повторяет оптимальную ротацию.
    pub path: Vec<u32>,
    /// По слоям: log10 числа различных ротаций (последовательностей выборов) до этого слоя —
    /// путей в графе до его состояний; и log10 числа ротаций, закончившихся на этом слое.
    pub paths: Vec<(f64, f64)>,
}

/// log10(10^a + 10^b).
fn log_add(a: f64, b: f64) -> f64 {
    if a == f64::NEG_INFINITY {
        return b;
    }
    if b == f64::NEG_INFINITY {
        return a;
    }
    let (hi, lo) = if a > b { (a, b) } else { (b, a) };
    hi + (1.0 + 10f64.powf(lo - hi)).log10()
}

/// Итог прогона пары состояний по одной последовательности действий.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Coupling {
    /// Сошлись в одно состояние через столько кадров; разница урона (первое минус второе) к тому моменту.
    Met { frames: i32, diff: f64 },
    /// Очередное действие возможно только в одном из состояний (через столько кадров).
    Split { frames: i32 },
    /// Не сошлись за отведённое время.
    Apart,
}

/// Прогон пары состояний одного кадра по одной случайной последовательности действий (каждое —
/// как можно раньше, как при свободном выборе): сходятся ли они в одно состояние.
pub fn couple(a: &Fight, b: &Fight, seed: u64, max: i32) -> SimResult<Coupling> {
    let core = a.free.map(|f| (f.core, f.allow)).unwrap_or((true, 0));
    let mut rng = seed.wrapping_mul(0x9E3779B97F4A7C15) | 1;
    let mut next = move || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };
    let mut side = [a.clone(), b.clone()];
    for x in side.iter_mut() {
        x.sim.oracle = Some(Oracle::new(Vec::new()));
    }
    let d0 = [side[0].sim.combat.total_damage, side[1].sim.combat.total_damage];
    let f0 = side[0].sim.f;
    let mut list: Vec<ActionEval> = Vec::new();
    let mut k = [0usize; 2];
    loop {
        // каждое — до границы кадра, действия берутся из общей последовательности
        for i in 0..2 {
            loop {
                match side[i].sim.run_phases()? {
                    Step::Await => {
                        let ok: Vec<ActionEval> =
                            candidates(&side[i].sim, core.0, core.1).into_iter().filter(|x| possible(&side[i].sim, x)).collect();
                        let act = if k[i] < list.len() {
                            let want = list[k[i]].clone();
                            if !ok.contains(&want) {
                                return Ok(Coupling::Split { frames: side[i].sim.f - f0 });
                            }
                            want
                        } else {
                            if ok.is_empty() {
                                return Ok(Coupling::Split { frames: side[i].sim.f - f0 });
                            }
                            let x = ok[(next() % ok.len() as u64) as usize].clone();
                            list.push(x.clone());
                            x
                        };
                        k[i] += 1;
                        side[i].sim.input(Some(act))?;
                    }
                    Step::Frame => break,
                    Step::End => return Ok(Coupling::Apart),
                }
            }
        }
        if k[0] == k[1] {
            let ka = super::explore::key(&mut side[0], true, false, false);
            let kb = super::explore::key(&mut side[1], true, false, false);
            if ka == kb {
                let diff = (side[0].sim.combat.total_damage - d0[0]) - (side[1].sim.combat.total_damage - d0[1]);
                return Ok(Coupling::Met { frames: side[0].sim.f - f0, diff });
            }
        }
        if side[0].sim.f - f0 >= max {
            return Ok(Coupling::Apart);
        }
        side[0].frame()?;
        side[1].frame()?;
    }
}

/// Слой точного обхода всех ротаций на кадре `frame` (слои через `every` кадров, равные
/// состояния слиты): состояния и лучший урон пути до каждого (для разбора доминирования).
pub fn layer_at(mut start: Fight, every: i32, frame: i32) -> SimResult<Vec<(Fight, f64)>> {
    use rayon::prelude::*;
    use std::collections::HashMap;
    start.sim.oracle = Some(Oracle::new(Vec::new()));
    if start.to_boundary()? != Step::Frame {
        return Err("the fight ended at once".into());
    }
    start.sim.oracle = None;
    let mut frontier = vec![(start, 0.0)];
    while frontier[0].0.sim.f < frame {
        let f = frontier[0].0.sim.f;
        let until = ((f / every + 1) * every).min(frame);
        let kids: Vec<Vec<(Fight, Step)>> = frontier.par_iter().map(|(n, _)| expand(n, until)).collect::<SimResult<_>>()?;
        let mut kids: Vec<(usize, Fight)> = kids
            .into_iter()
            .enumerate()
            .flat_map(|(i, v)| v.into_iter().filter(|x| x.1 != Step::End).map(move |(g, _)| (i, g)))
            .collect();
        if kids.is_empty() {
            break;
        }
        let keys: Vec<super::explore::Key> = kids.par_iter_mut().map(|k| super::explore::key(&mut k.1, true, false, false)).collect();
        let mut index: HashMap<super::explore::Key, usize> = HashMap::new();
        let mut next: Vec<(Fight, f64)> = Vec::new();
        for ((p, g), k) in kids.into_iter().zip(keys) {
            let r = g.sim.combat.total_damage - frontier[p].0.sim.combat.total_damage;
            let gp = frontier[p].1 + r;
            match index.get(&k) {
                Some(&i) => next[i].1 = next[i].1.max(gp),
                None => {
                    index.insert(k, next.len());
                    next.push((g, gp));
                }
            }
        }
        frontier = next;
    }
    Ok(frontier)
}

/// Проверка слияния: пары состояний с равным ключом, которые расходятся при одних и тех же
/// выборах (первый исход каждого броска) за `ahead` кадров. Возвращает кадр слияния, кадр
/// расхождения и разницу урона — по первым `limit` найденным.
/// Расхождение пары: кадр слияния, кадр расхождения, разница урона, оба состояния.
pub type Divergence = (i32, i32, f64, Fight, Fight);

pub fn check_merges(mut start: Fight, every: i32, frame: i32, ahead: i32, limit: usize) -> SimResult<Vec<Divergence>> {
    use std::collections::HashMap;
    start.sim.oracle = Some(Oracle::new(Vec::new()));
    start.to_boundary()?;
    start.sim.oracle = None;
    let mut frontier = vec![start];
    let mut bad = Vec::new();
    while frontier[0].sim.f < frame && bad.len() < limit {
        let f = frontier[0].sim.f;
        let until = ((f / every + 1) * every).min(frame);
        let mut kids: Vec<Fight> = Vec::new();
        for n in frontier.iter() {
            kids.extend(expand(n, until)?.into_iter().filter(|x| x.1 != Step::End).map(|x| x.0));
        }
        if kids.is_empty() {
            break;
        }
        let mut index: HashMap<super::explore::Key, usize> = HashMap::new();
        let mut next: Vec<Fight> = Vec::new();
        for mut g in kids {
            let k = super::explore::key(&mut g, true, false, false);
            match index.get(&k) {
                Some(&i) => {
                    if bad.len() < limit {
                        let (mut a, mut b) = (next[i].clone(), g.clone());
                        let (da0, db0) = (a.sim.combat.total_damage, b.sim.combat.total_damage);
                        a.sim.oracle = Some(Oracle::new(Vec::new()));
                        b.sim.oracle = Some(Oracle::new(Vec::new()));
                        let f0 = a.sim.f;
                        while a.sim.f < f0 + ahead {
                            let (ra, rb) = (a.frame().and_then(|_| a.to_boundary()), b.frame().and_then(|_| b.to_boundary()));
                            let (ka, kb) = (super::explore::key(&mut a, true, false, false), super::explore::key(&mut b, true, false, false));
                            let dd = (a.sim.combat.total_damage - da0) - (b.sim.combat.total_damage - db0);
                            if ka != kb || dd.abs() > 1e-6 * (1.0 + a.sim.combat.total_damage.abs()) || ra.is_err() != rb.is_err() {
                                bad.push((f0, a.sim.f, dd, a, b));
                                break;
                            }
                            if ra.is_err() || ra == Ok(Step::End) {
                                break;
                            }
                        }
                    }
                }
                None => {
                    index.insert(k, next.len());
                    next.push(g);
                }
            }
        }
        frontier = next;
    }
    Ok(bad)
}

/// Проверка слияния вдоль пути: путь (выборы оракула) повторяется, и на каждом слое его
/// состояние сравнивается с представителем того же ключа в слоях обхода. Обоим даются
/// оставшиеся выборы пути; первое расхождение — (кадр, урон остатка у пути, у представителя,
/// состояние пути, представитель).
/// Расхождение на пути: кадр, остаток у пути и у представителя, оба состояния.
pub type PathDivergence = (i32, f64, f64, Fight, Fight);

pub fn check_path(start: Fight, every: i32, path: &[u32]) -> SimResult<Option<PathDivergence>> {
    use std::collections::HashMap;
    let mut s0 = start.clone();
    s0.sim.oracle = Some(Oracle::new(Vec::new()));
    s0.to_boundary()?;
    let used0 = s0.sim.oracle.take().unwrap().made.len();
    let mut frontier = vec![s0];
    // путь: состояние на каждом кадре слоя и сколько выборов уже сделано
    let mut p = start.clone();
    p.sim.oracle = Some(Oracle::new(path.to_vec()));
    p.to_boundary()?;
    assert_eq!(p.sim.oracle.as_ref().unwrap().made.len(), used0);
    let rest = |x: &Fight, from: usize| -> SimResult<f64> {
        let mut y = x.clone();
        let d0 = y.sim.combat.total_damage;
        y.sim.oracle = Some(Oracle::new(path[from..].to_vec()));
        y.run()?;
        Ok(y.sim.combat.total_damage - d0)
    };
    loop {
        let f = frontier[0].sim.f;
        let until = (f / every + 1) * every;
        // путь до следующего слоя
        let mut s = Step::Frame;
        while p.sim.f < until {
            p.frame()?;
            s = p.to_boundary()?;
            if s == Step::End {
                break;
            }
        }
        if s == Step::End {
            return Ok(None);
        }
        let used = p.sim.oracle.as_ref().unwrap().made.len();
        let mut index: HashMap<super::explore::Key, usize> = HashMap::new();
        let mut next: Vec<Fight> = Vec::new();
        for n in frontier.iter() {
            for (mut g, st) in expand(n, until)? {
                if st == Step::End {
                    continue;
                }
                let k = super::explore::key(&mut g, true, false, false);
                index.entry(k).or_insert_with(|| {
                    next.push(g);
                    next.len() - 1
                });
            }
        }
        let mut pk = p.clone();
        pk.sim.oracle = None;
        let k = super::explore::key(&mut pk, true, false, false);
        let Some(&i) = index.get(&k) else {
            return Err(format!("frame {}: the path's state is not in the layer", p.sim.f));
        };
        let mut rep = next[i].clone();
        rep.sim.oracle = None;
        let (a, b) = (rest(&pk, used)?, rest(&rep, used)?);
        if (a - b).abs() > 1e-6 * (1.0 + a.abs()) {
            return Ok(Some((p.sim.f, a, b, pk, rep)));
        }
        frontier = next;
    }
}

/// Ветвь от состояния до кадра `until` (или конца) во всех выборах.
fn expand(n: &Fight, until: i32) -> SimResult<Vec<(Fight, Step)>> {
    Ok(expand_with_choices(n, until)?.into_iter().map(|x| (x.0, x.1)).collect())
}

/// То же, с выборами каждой ветви (исходы бросков по порядку).
fn expand_with_choices(n: &Fight, until: i32) -> SimResult<Vec<(Fight, Step, Vec<u32>)>> {
    let mut out = Vec::new();
    let mut prefix = Some(Vec::new());
    while let Some(forced) = prefix {
        let mut g = n.clone();
        g.sim.oracle = Some(Oracle::new(forced));
        let mut s = Step::Frame;
        while g.sim.f < until {
            g.frame()?;
            s = g.to_boundary()?;
            if s == Step::End {
                break;
            }
        }
        let o = g.sim.oracle.take().unwrap();
        if o.prob != 1.0 {
            return Err("the exact optimum needs a fight without randomness".into());
        }
        let choices = o.made.iter().map(|x| x.0).collect();
        prefix = super::explore::next_prefix(o.made);
        out.push((g, s, choices));
    }
    Ok(out)
}

/// Точная динамика: слои через `every` кадров, равные состояния сливаются (урон — вне ключа),
/// ценность остатка — обратным проходом.
///
/// С `shift` состояние отсекается, если та же ситуация с точностью до сдвига во времени уже была
/// на более раннем кадре с не меньшим уроном: всё, что можно сделать из позднего, раннее делает
/// раньше и успевает больше.
pub fn exact_optimum(mut start: Fight, every: i32, shift: bool) -> SimResult<Dp> {
    use rayon::prelude::*;
    use std::collections::HashMap;
    start.sim.oracle = Some(Oracle::new(Vec::new()));
    if start.to_boundary()? != Step::Frame {
        return Err("the fight ended at once".into());
    }
    // выборы, сделанные до первого кадра (первый исход), — начало пути
    let first: Vec<u32> = start.sim.oracle.take().unwrap().made.iter().map(|x| x.0).collect();
    let mut layers = vec![(start.sim.f, 1)];
    // по слоям после первого: состояние идёт дальше (не отсечено)
    let mut dead: Vec<Vec<bool>> = vec![vec![true]];
    // рёбра между слоями: (родитель, потомок, урон на ребре)
    let mut edges: Vec<Vec<(u32, u32, f64)>> = Vec::new();
    let mut edge_choices: Vec<Vec<Vec<u32>>> = Vec::new();
    let mut frontier = vec![start];
    // лучший урон префикса у состояний слоя (прямой проход)
    let mut gl: Vec<f64> = vec![0.0];
    let mut seen: HashMap<u128, f64> = HashMap::new();
    let mut shifted = 0;
    let mut end_marks: Vec<Vec<bool>> = Vec::new();
    loop {
        let f = frontier[0].sim.f;
        let until = (f / every + 1) * every;
        let live = dead.last().unwrap().clone();
        let kids: Vec<Vec<(Fight, Step, Vec<u32>)>> = frontier
            .par_iter()
            .zip(live.par_iter())
            .map(|(n, &l)| if l { expand_with_choices(n, until) } else { Ok(Vec::new()) })
            .collect::<SimResult<_>>()?;
        let mut kids: Vec<(u32, Fight, Step, Vec<u32>)> =
            kids.into_iter().enumerate().flat_map(|(i, v)| v.into_iter().map(move |(g, s, c)| (i as u32, g, s, c))).collect();
        let keys: Vec<super::explore::Key> = kids.par_iter_mut().map(|k| super::explore::key(&mut k.1, true, false, false)).collect();
        let mut index: HashMap<super::explore::Key, u32> = HashMap::new();
        let mut next: Vec<Fight> = Vec::new();
        // закончившиеся ветви — концы: дальше не идут
        let mut ends: Vec<bool> = Vec::new();
        let mut layer = Vec::new();
        let mut layer_choices = Vec::new();
        let mut gn: Vec<f64> = Vec::new();
        for ((p, g, s, ch), k) in kids.into_iter().zip(keys) {
            let r = g.sim.combat.total_damage - frontier[p as usize].sim.combat.total_damage;
            let id = *index.entry(k).or_insert_with(|| {
                next.push(g);
                gn.push(f64::NEG_INFINITY);
                ends.push(s == Step::End);
                next.len() as u32 - 1
            });
            gn[id as usize] = gn[id as usize].max(gl[p as usize] + r);
            layer.push((p, id, r));
            layer_choices.push(ch);
        }
        edges.push(layer);
        edge_choices.push(layer_choices);
        layers.push((next[0].sim.f, next.len()));
        if ends.iter().all(|&e| e) {
            break;
        }
        // отсечение сдвигом: та же ситуация раньше с не меньшим уроном; отсечённое состояние
        // остаётся в слое, но дальше не идёт (ценность остатка — минус бесконечность)
        let mut live: Vec<bool> = ends.iter().map(|&e| !e).collect();
        if shift {
            let sk: Vec<u128> = next.par_iter_mut().map(super::explore::shift_key).collect();
            for (i, k) in sk.iter().enumerate() {
                if live[i]
                    && let Some(&g0) = seen.get(k)
                    && g0 >= gn[i]
                {
                    live[i] = false;
                    shifted += 1;
                }
            }
            for (i, k) in sk.into_iter().enumerate() {
                if live[i] {
                    let e = seen.entry(k).or_insert(f64::NEG_INFINITY);
                    *e = e.max(gn[i]);
                }
            }
        }
        frontier = next;
        gl = gn;
        dead.push(live);
        end_marks.push(ends);
    }
    // обратный проход: ценность остатка; прямой: лучший префикс
    let n = layers.len();
    let mut v: Vec<Vec<f64>> = layers.iter().map(|l| vec![f64::NEG_INFINITY; l.1]).collect();
    v[n - 1].iter_mut().for_each(|x| *x = 0.0);
    for (l, e) in end_marks.iter().enumerate() {
        for (i, &e) in e.iter().enumerate() {
            if e {
                v[l + 1][i] = 0.0;
            }
        }
    }
    for l in (0..n - 1).rev() {
        for &(p, c, r) in edges[l].iter() {
            let x = r + v[l + 1][c as usize];
            if x > v[l][p as usize] {
                v[l][p as usize] = x;
            }
        }
    }
    let mut g: Vec<Vec<f64>> = layers.iter().map(|l| vec![f64::NEG_INFINITY; l.1]).collect();
    g[0][0] = 0.0;
    for l in 0..n - 1 {
        for &(p, c, r) in edges[l].iter() {
            let x = g[l][p as usize] + r;
            if x > g[l + 1][c as usize] {
                g[l + 1][c as usize] = x;
            }
        }
    }
    let opt = v[0][0];
    // оптимальный путь: на каждом слое ребро, на котором урон ребра плюс остаток равен остатку
    let mut path = first;
    let mut at = 0u32;
    for l in 0..n - 1 {
        let want = v[l][at as usize];
        // конец пути — состояние без рёбер (ветвь закончилась)
        let Some((j, &(_, c, _))) = edges[l].iter().enumerate().filter(|(_, e)| e.0 == at).min_by(|a, b| {
            let da = (a.1.2 + v[l + 1][a.1.1 as usize] - want).abs();
            let db = (b.1.2 + v[l + 1][b.1.1 as usize] - want).abs();
            da.partial_cmp(&db).unwrap()
        }) else {
            break;
        };
        path.extend_from_slice(&edge_choices[l][j]);
        at = c;
    }
    let through = (0..n).map(|l| (0..layers[l].1).map(|i| (g[l][i] + v[l][i], g[l][i], v[l][i])).collect()).collect();
    // число путей: по рёбрам слоя вперёд, в log10
    let mut lc: Vec<f64> = vec![0.0];
    let mut paths = vec![(0.0, f64::NEG_INFINITY)];
    for l in 0..n - 1 {
        let mut nx = vec![f64::NEG_INFINITY; layers[l + 1].1];
        for &(p, c, _) in edges[l].iter() {
            nx[c as usize] = log_add(nx[c as usize], lc[p as usize]);
        }
        let all = nx.iter().fold(f64::NEG_INFINITY, |a, &b| log_add(a, b));
        let ended = nx.iter().zip(end_marks.get(l).map(|v| v.as_slice()).unwrap_or(&[])).filter(|x| *x.1).fold(f64::NEG_INFINITY, |a, x| log_add(a, *x.0));
        paths.push((all, ended));
        lc = nx;
    }
    Ok(Dp { layers, opt, through, shifted, path, paths })
}
