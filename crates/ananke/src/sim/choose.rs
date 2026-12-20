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
}

crate::canon_struct!(Free { horizon, core });

/// Сколько кадров действие может ждать анимации или отката смены.
const WAIT_LIMIT: i32 = 120;

/// Действия на выбор: все виды действий активного персонажа и смена на каждого другого.
fn candidates(sim: &Sim, core: bool) -> Vec<ActionEval> {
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
fn possible(sim: &Sim, x: &ActionEval) -> bool {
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
        let ok: Vec<ActionEval> = candidates(&self.sim, fr.core).into_iter().filter(|x| possible(&self.sim, x)).collect();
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

/// Ветвь от состояния до кадра `until` (или конца) во всех выборах.
fn expand(n: &Fight, until: i32) -> SimResult<Vec<(Fight, Step)>> {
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
        prefix = super::explore::next_prefix(o.made);
        out.push((g, s));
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
    start.sim.oracle = None;
    let mut layers = vec![(start.sim.f, 1)];
    // по слоям после первого: состояние идёт дальше (не отсечено)
    let mut dead: Vec<Vec<bool>> = vec![vec![true]];
    // рёбра между слоями: (родитель, потомок, урон на ребре)
    let mut edges: Vec<Vec<(u32, u32, f64)>> = Vec::new();
    let mut frontier = vec![start];
    // лучший урон префикса у состояний слоя (прямой проход)
    let mut gl: Vec<f64> = vec![0.0];
    let mut seen: HashMap<u128, f64> = HashMap::new();
    let mut shifted = 0;
    loop {
        let f = frontier[0].sim.f;
        let until = (f / every + 1) * every;
        let live = dead.last().unwrap().clone();
        let kids: Vec<Vec<(Fight, Step)>> = frontier
            .par_iter()
            .zip(live.par_iter())
            .map(|(n, &l)| if l { expand(n, until) } else { Ok(Vec::new()) })
            .collect::<SimResult<_>>()?;
        let mut kids: Vec<(u32, Fight, Step)> =
            kids.into_iter().enumerate().flat_map(|(i, v)| v.into_iter().map(move |(g, s)| (i as u32, g, s))).collect();
        let keys: Vec<super::explore::Key> = kids.par_iter_mut().map(|k| super::explore::key(&mut k.1, true, false, false)).collect();
        let mut index: HashMap<super::explore::Key, u32> = HashMap::new();
        let mut next: Vec<Fight> = Vec::new();
        let mut ended = false;
        let mut layer = Vec::new();
        let mut gn: Vec<f64> = Vec::new();
        for ((p, g, s), k) in kids.into_iter().zip(keys) {
            let r = g.sim.combat.total_damage - frontier[p as usize].sim.combat.total_damage;
            ended |= s == Step::End;
            let id = *index.entry(k).or_insert_with(|| {
                next.push(g);
                gn.push(f64::NEG_INFINITY);
                next.len() as u32 - 1
            });
            gn[id as usize] = gn[id as usize].max(gl[p as usize] + r);
            layer.push((p, id, r));
        }
        edges.push(layer);
        layers.push((next[0].sim.f, next.len()));
        if ended {
            break;
        }
        // отсечение сдвигом: та же ситуация раньше с не меньшим уроном; отсечённое состояние
        // остаётся в слое, но дальше не идёт (ценность остатка — минус бесконечность)
        let mut live = vec![true; next.len()];
        if shift {
            let sk: Vec<u128> = next.par_iter_mut().map(super::explore::shift_key).collect();
            for (i, k) in sk.iter().enumerate() {
                if let Some(&g0) = seen.get(k)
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
    }
    // обратный проход: ценность остатка; прямой: лучший префикс
    let n = layers.len();
    let mut v: Vec<Vec<f64>> = layers.iter().map(|l| vec![f64::NEG_INFINITY; l.1]).collect();
    v[n - 1].iter_mut().for_each(|x| *x = 0.0);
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
    let through = (0..n).map(|l| (0..layers[l].1).map(|i| (g[l][i] + v[l][i], g[l][i], v[l][i])).collect()).collect();
    Ok(Dp { layers, opt, through, shifted })
}
