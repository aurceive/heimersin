//! Мера ротации — общая для всех программ поиска: подготовка боя, счёт и оценка.
//!
//! - `rot = 0`: бой ровно `d` кадров, оценка — урон.
//! - `rot = n`: бой ровно в `n` ротаций (docs/theory/rotation.md), последняя длится как одна из прежних ([`Dps`]), оценка — DPS;
//!   `d` — только предел: бой, который до него не кончился, обрывается на нём.
//!
//! **Без раскладов** бой один и детерминированный, как в т1: энергия противника по конфигу,
//! энергия атак — ожидаемая. Это режим сверки и быстрого отсева, а не цель (docs/v1.md, "Measure"):
//! ротация, которой в нём хватает энергии впритык, со случайной энергией срывается.
//!
//! **Расклады энергии** ([`Measure::energy`]): случайны и энергия противника (момент внутри
//! интервала, стандарт KQM — 480–720 кадров), и энергия от обычных атак. Оценка — среднее по `k`
//! заранее разыгранным раскладам. Расклады одни для всех кандидатов, поэтому сравнение не шумит от
//! розыгрыша. Искать и проверять надо на разных раскладах: [`SEARCH_SEED`] и [`CHECK_SEED`].
//!
//! **Задержка.** Перед каждым действием игрок медлит: в раскладах случайно, [`LAG`] кадров, без них — ровно среднее.
//! Поэтому ротация, которой нужен точный кадр, в среднем проигрывает.
//!
//! **Срывы.** Если в раскладе не хватило энергии и `n` ротаций не набралось, бой входит в среднее
//! своим DPS: это часть матожидания. Оценки нет, только если `n` ротаций не набирается больше чем в
//! половине раскладов (тогда это не ротация на `n`) или бой кончился ошибкой.

// движок — тот, что назван в модуле выше: этот же файл собирается и с журнальным ананке ([`crate::search::taped`])
use super::engine;
use engine::sim::enemy::Hp;
use engine::sim::eval::Fight;
use engine::sim::pieces::{Cycle, Pieces, Plan};
use engine::sim::run::Step;
use engine::num::Real;
use engine::sim::rotation::{ENDS, Tail};
use engine::sim::{EnergyRolls, Flags, Lag, SimResult};
use rayon::prelude::*;
use std::sync::Arc;

/// Сколько кадров действие ждёт готовности, прежде чем его пропустят (правило т1); только без раскладов.
pub const WAIT_CAP: i32 = 600;

/// Задержка перед каждым действием, кадры, от и до включительно: условие проекта (docs/v1.md, "Measure"). Среднее — 5, как
/// у `frame_defaults=human` в gcsim; в логах из игры между атаками лишних 3–8 кадров.
pub const LAG: (i32, i32) = (0, 10);

/// Розыгрыш раскладов для поиска.
pub const SEARCH_SEED: u64 = 1;
/// Розыгрыш раскладов для проверки найденного: с [`SEARCH_SEED`] общих раскладов нет.
pub const CHECK_SEED: u64 = 0x6865_696D_6572;

/// Бой без оценки.
pub const FAILED: f64 = f64::NEG_INFINITY;

#[derive(Clone, Debug)]
pub struct Measure {
    pub d: i32,
    pub rot: u32,
    /// Правила gcsim даже там, где игра ведёт себя иначе (для сверки).
    pub gcsim: bool,
    /// Интервал энергии противника для раскладов, кадры.
    pub span: (i64, i64),
    /// Расклады: зерно бросков на энергию атак и сдвиги выпадений энергии противника от начала
    /// интервала. Пусто — бой детерминированный.
    pub rolls: Vec<(u64, Arc<Vec<u16>>)>,
    /// Запас: на какую долю меньше энергии дают частицы. Только для поиска без раскладов: найденное с запасом реже
    /// срывается, когда энергия случайна.
    pub cut: f64,
    /// Задержка перед действием: в раскладах случайная, без них — средняя.
    pub lag: (i32, i32),
    /// How a fight of `rot` rotations ends.
    pub tail: Tail,
    /// The HP of the enemy ([`super::hp`]).
    pub hp: Hp,
}

/// The value of a fight for every length its last round may have: that of round two, three, four or five. Which one, is
/// chosen once for a rotation, by the mean over all fights ([`best_end`]). Chosen in every fight apart it would reward the
/// luck of the delays: 0.1 to 0.2 % of DPS for nothing (docs/theory/rotation.md). A fight with a single end has the same
/// value everywhere.
pub type Dps = [f64; ENDS];

/// The length of the last round that is the best on average: its number from zero, and the mean.
pub fn best_end(v: &[Dps]) -> (usize, f64) {
    let mean = |e: usize| v.iter().map(|x| x[e]).sum::<f64>() / v.len() as f64;
    (0..ENDS).map(|e| (e, mean(e))).reduce(|a, b| if b.1 > a.1 { b } else { a }).expect("ends")
}

/// The DPS of a rotation: the mean with the best length of the last round.
pub fn mean(v: &[Dps]) -> f64 {
    best_end(v).1
}

/// Every fight with the length of the last round that is the best on average.
pub fn with_best_end(v: &[Dps]) -> Vec<f64> {
    let e = best_end(v).0;
    v.iter().map(|x| x[e]).collect()
}

/// Оценка одного доигранного боя.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outcome {
    pub dps: Dps,
    /// Бой кончился сам и в нём ровно столько ротаций, сколько надо.
    pub whole: bool,
}

impl Outcome {
    /// The value of this fight alone, with the best end for it: for screening and for a fight without chance.
    pub fn value(&self) -> f64 {
        self.dps.iter().copied().fold(f64::MIN, f64::max)
    }
}

/// Оценка по раскладам с погрешностью.
#[derive(Clone, Debug)]
pub struct Stats {
    pub mean: f64,
    /// Стандартная ошибка среднего.
    pub se: f64,
    pub min: f64,
    /// Оценка в каждом раскладе; [`FAILED`] — бой с ошибкой.
    pub each: Vec<f64>,
    /// Which round the last one is as long as: 0 for the second.
    pub end: usize,
    /// В скольких раскладах набрались все ротации.
    pub whole: usize,
}

impl Stats {
    /// Разница со `base` на тех же раскладах, в процентах от него, и её стандартная ошибка.
    pub fn versus(&self, base: &Stats) -> (f64, f64) {
        let d: Vec<f64> = self.each.iter().zip(&base.each).map(|(a, b)| a - b).collect();
        let (m, se) = mean_se(&d);
        (m / base.mean * 100.0, se / base.mean * 100.0)
    }
}

fn mean_se(v: &[f64]) -> (f64, f64) {
    let n = v.len() as f64;
    let m = v.iter().sum::<f64>() / n;
    let var = v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n - 1.0).max(1.0);
    (m, (var / n).sqrt())
}

impl Measure {
    pub fn new(d: i32, rot: u32) -> Measure {
        Measure { d, rot, gcsim: false, span: (0, 0), rolls: vec![], cut: 0.0, lag: LAG, tail: Tail::Best, hp: Hp::Full }
    }

    /// Правила gcsim (сверка): и без задержки перед действиями.
    pub fn gcsim(mut self, on: bool) -> Measure {
        self.gcsim = on;
        if on { self.lag(0, 0) } else { self }
    }

    /// Другой конец боя.
    pub fn ending(mut self, tail: Tail) -> Measure {
        self.tail = tail;
        self
    }

    /// Другая задержка перед действиями.
    pub fn lag(mut self, from: i32, to: i32) -> Measure {
        assert!(0 <= from && from <= to, "задержка от {from} до {to}");
        self.lag = (from, to);
        self
    }

    /// То же из ключа `-lag от,до`.
    pub fn with_lag_arg(self, arg: Option<&str>) -> Measure {
        let Some(a) = arg else { return self };
        let (x, y) = a.split_once(',').and_then(|(x, y)| Some((x.trim().parse().ok()?, y.trim().parse().ok()?))).expect("-lag от,до");
        self.lag(x, y)
    }

    /// `k` раскладов случайной энергии: противника — в интервале `from..to` кадров, атак — по
    /// шансам игры; розыгрыш от `seed`.
    pub fn energy(mut self, from: i64, to: i64, k: u32, seed: u64) -> Measure {
        self.span = (from, to);
        let span = (to - from).max(1) as u64;
        self.rolls = (0..k as u64)
            .map(|s| {
                let base = engine::sim::data::mix(seed.wrapping_add(s.wrapping_mul(0x9E37_79B9_7F4A_7C15)));
                (engine::sim::data::mix(!base), Arc::new((0..64u64).map(|i| (engine::sim::data::mix(base ^ i) % span) as u16).collect()))
            })
            .collect();
        self
    }

    /// Энергия из ключей программ поиска: `-energy от,до,k`; без него бой в n ротаций — по стандарту
    /// KQM на `k` раскладах, а бой на `d` кадрах — детерминированный. `fixed` — детерминированный всегда.
    pub fn with_energy_arg(self, arg: Option<&str>, fixed: bool, k: u32) -> Measure {
        if fixed || (arg.is_none() && self.rot == 0) {
            return self;
        }
        let v: Vec<i64> = arg.map_or(vec![], |a| a.split(',').map(|x| x.trim().parse().expect("-energy от,до,k")).collect());
        match v[..] {
            [] => self.energy(480, 720, k, SEARCH_SEED),
            [a, b, k] => self.energy(a, b, k as u32, SEARCH_SEED),
            _ => panic!("-energy от,до,k"),
        }
    }

    /// Та же мера на `k` раскладах, которых поиск не видел (без раскладов — стандарт KQM).
    pub fn check(&self, k: u32) -> Measure {
        let (a, b) = if self.rolls.is_empty() { (480, 720) } else { self.span };
        self.clone().energy(a, b, k, CHECK_SEED)
    }

    /// Бои по раскладам: копии `f` с заданной энергией; без раскладов — сам `f`.
    pub fn roots(&self, f: &Fight) -> Vec<Fight> {
        if self.rolls.is_empty() || f.sim.energy_rolls.is_some() {
            return vec![f.clone()];
        }
        self.rolls
            .iter()
            .map(|(seed, offs)| {
                let mut g = f.clone();
                g.sim.energy_rolls = Some(EnergyRolls { offs: offs.clone(), used: 0, seed: *seed, hits: 0 });
                g.sim.lag = Lag::new(self.lag, Some(engine::sim::data::mix(seed ^ 0x006C_6167)));
                g
            })
            .collect()
    }

    /// Средняя оценка боёв (`None` — бой с ошибкой). Сорванные бои входят в неё; [`FAILED`] — если
    /// есть ошибка или все ротации набрались меньше чем в половине боёв.
    pub fn mean(v: impl IntoIterator<Item = Option<Outcome>>) -> f64 {
        let (mut all, mut whole) = (vec![], 0usize);
        for x in v {
            let Some(x) = x else { return FAILED };
            all.push(x.dps);
            whole += x.whole as usize;
        }
        if 2 * whole < all.len() || all.is_empty() { FAILED } else { mean(&all) }
    }

    /// Бой конфига под эту меру: правила игры, средний крит, невозможное пропускается; энергия атак
    /// с раскладами случайная, без них ожидаемая.
    pub fn fight(&self, src: &str) -> SimResult<Fight> {
        let flags = Flags { mean_crit: true, expected_hit_energy: self.rolls.is_empty(), honor_ends_on_swap: !self.gcsim, anastasya_live: !self.gcsim, enemy_hp: self.hp, ..Default::default() };
        let mut f = engine::sim::trace::new_fight_with(src, false, flags)?;
        for c in &f.sim.chars {
            if engine::sim::equip::weapon_class(&c.weapon.key) != Some(c.weapon.class) {
                return Err(format!("{}: weapon {} is of another class", c.key, c.weapon.key).into());
            }
        }
        f.sim.duration = self.d as f64 / 60.0;
        f.sim.flags.skip_invalid = true;
        f.sim.flags.energy_cut = self.cut;
        f.sim.lag = Lag::new(self.lag, None);
        // бой в n ротаций кончается вместе с программой
        f.sim.flags.damage_mode = self.rot > 0;
        f.sim.rotations.limit = self.rot;
        if self.rot > 0 {
            // со случайной энергией ждут до конца, как в gcsim: иначе поиск находит ротации, которым пропуск взрыва
            // по этому правилу выгоден, а сыграть их так нельзя. Пропуск записывают явно: `burst?`
            f.sim.flags.skip_waiting_after = if self.rolls.is_empty() { WAIT_CAP } else { 0 };
            f.sim.end.tail = self.tail;
        }
        if !self.rolls.is_empty() && f.sim.energy.active && !f.sim.energy.once {
            f.sim.energy.start = self.span.0;
            f.sim.energy.end = self.span.1;
        }
        Ok(f)
    }

    /// Круги программы конфига строками: что она сыграла в первом раскладе. Циклы и условия при этом
    /// разворачиваются, а `wait` и `set_player_pos` теряются. Навык, который герой делает сам при выходе на поле
    /// (Даника), — не действие программы: в следе он стоит раньше смены.
    pub fn rounds(&self, src: &str) -> SimResult<Vec<String>> {
        let mut f = self.roots(&self.fight(src)?).swap_remove(0);
        f.sim.attach_trace();
        let first = f.sim.chars[f.sim.player.active].key.clone();
        self.play(&mut f)?;
        let closed = f.sim.rotations.closed.clone();
        let mut on_field = first;
        let mut out: Vec<Vec<(String, Vec<String>)>> = vec![vec![]];
        for l in &f.sim.trace.take().expect("trace").lines {
            let v: serde_json::Value = serde_json::from_str(l).map_err(|e| e.to_string())?;
            if v["ev"] == "swap" {
                on_field = v["to"].as_str().unwrap_or_default().to_string();
            }
            if v["ev"] != "action" || v["action"] == "swap" || v["char"] != on_field.as_str() {
                continue;
            }
            let frame = v["f"].as_i64().unwrap_or(0) as i32;
            let round = closed.iter().filter(|&&c| c <= frame).count();
            out.resize(out.len().max(round + 1), vec![]);
            let who = v["char"].as_str().unwrap_or_default().to_string();
            let mut what = v["action"].as_str().unwrap_or_default().to_string();
            if let Some(p) = v["params"].as_object() {
                what += &format!("[{}]", p.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(","));
            }
            let last = out.last_mut().unwrap();
            match last.last_mut() {
                Some(x) if x.0 == who => x.1.push(what),
                _ => last.push((who, vec![what])),
            }
        }
        let line = |r: Vec<(String, Vec<String>)>| r.iter().map(|(w, a)| format!("{w} {}", a.join(", "))).collect::<Vec<_>>().join("; ");
        Ok(out.into_iter().map(line).collect())
    }

    /// Доигрывает бой; бой в n ротаций обрывается на пределе `d`.
    pub fn play(&self, f: &mut Fight) -> SimResult<()> {
        while f.to_boundary()? == Step::Frame {
            if self.rot > 0 && f.sim.f >= self.d {
                break;
            }
            f.frame()?;
        }
        Ok(())
    }

    /// Оценка доигранного боя.
    pub fn value(&self, f: &Fight) -> Outcome {
        let ends = f.sim.results();
        let end = |e: usize| ends[e.min(ends.len() - 1)];
        match self.rot {
            0 => Outcome { dps: [end(0).1.val(); ENDS], whole: true },
            n => Outcome { dps: std::array::from_fn(|e| end(e).1.val() * 60.0 / end(e).0.max(1) as f64), whole: f.sim.run.ended && f.sim.rotation_count() == n },
        }
    }

    /// Доиграть и оценить один бой; `None` — бой с ошибкой.
    pub fn outcome(&self, mut f: Fight) -> Option<Outcome> {
        self.play(&mut f).ok().map(|_| self.value(&f))
    }

    /// Доиграть и оценить: бой без расклада — среднее по раскладам. Он должен быть до первой
    /// случайной энергии (иначе розыгрыш уже случился бы).
    pub fn score(&self, f: Fight) -> f64 {
        Measure::mean(self.roots(&f).into_iter().map(|g| self.outcome(g)))
    }

    /// Оценка по раскладам с погрешностью, расклады — параллельно.
    pub fn stats(&self, f: &Fight) -> Stats {
        self.stats_of(self.roots(f).into_par_iter().map(|g| self.outcome(g)).collect())
    }

    /// То же по оценкам доигранных боёв.
    pub fn stats_of(&self, v: Vec<Option<Outcome>>) -> Stats {
        let all: Vec<Dps> = v.iter().map(|x| x.map_or([FAILED; ENDS], |o| o.dps)).collect();
        let end = best_end(&all).0;
        let each: Vec<f64> = all.iter().map(|x| x[end]).collect();
        let whole = v.iter().flatten().filter(|o| o.whole).count();
        let (mean, se) = mean_se(&each);
        let min = each.iter().copied().fold(f64::INFINITY, f64::min);
        Stats { mean, se, min, each, end, whole }
    }

    /// The program has `rot` lines but more rounds: everyone casts twice within one line. The `rot` limit would cut such a
    /// program halfway.
    pub fn crowded(&self, src: &str) -> SimResult<bool> {
        let m = Measure { rolls: vec![], ..self.clone() };
        let mut f = m.fight(src)?;
        f.sim.rotations.limit = 0;
        m.play(&mut f)?;
        Ok(f.sim.rotation_count() > self.rot)
    }

    /// Последовательность кусочков. На `d` кадрах она дополняется заполнителем, а в n ротациях
    /// бой кончается, когда она вся сыграна.
    pub fn sequence(&self, lib: &Arc<Pieces>, seq: Vec<u16>, filler: u16) -> Plan {
        let order = if self.rot > 0 { vec![] } else { vec![filler] };
        Plan::cycle(lib.clone(), Cycle { opener: seq, order, filler })
    }

    /// Бой `base`, который играет последовательность кусочков.
    pub fn with(&self, base: &Fight, lib: &Arc<Pieces>, seq: &[u16], filler: u16) -> Fight {
        let mut g = base.clone();
        g.plan = Some(self.sequence(lib, seq.to_vec(), filler));
        g
    }

    /// Последовательность без того, что не играется: пропущенных кусочков и, в бою на n ротаций,
    /// всего после конца боя. Если оценка от этого падает, остаётся прежняя.
    pub fn clean(&self, base: &Fight, lib: &Arc<Pieces>, seq: &[u16], filler: u16) -> Vec<u16> {
        let score = |s: &[u16]| self.score(self.with(base, lib, s, filler));
        let was = score(seq);
        let (_, done) = places(&self.roots(&self.with(base, lib, seq, filler)).swap_remove(0));
        let mut out: Vec<u16> = done.iter().map(|&k| seq[k]).collect();
        if score(&out) < was {
            return seq.to_vec();
        }
        // последним начат кусочек, чья смена закончила бой
        while self.rot > 0 && !out.is_empty() && score(&out[..out.len() - 1]) >= was {
            out.pop();
        }
        out
    }

    /// Запас: кусочки последней ротации ещё дважды. Бой кончается по числу ротаций, запас не
    /// играется, но с ним замена или удаление кусочка не лишает бой ротации. На `d` кадрах не нужен.
    pub fn pad(&self, base: &Fight, lib: &Arc<Pieces>, seq: &mut Vec<u16>, filler: u16) {
        let mut g = self.roots(&self.with(base, lib, seq, filler)).swap_remove(0);
        if self.rot == 0 || self.play(&mut g).is_err() {
            return;
        }
        let from = g.sim.rotations.closed.last().copied().unwrap_or(0);
        let (frames, done) = places(&self.roots(&self.with(base, lib, seq, filler)).swap_remove(0));
        let last: Vec<u16> = done.iter().filter(|&&k| frames[k] >= from - 60).map(|&k| seq[k]).collect();
        seq.extend(last.iter().chain(&last));
    }

    /// Какой бой, для вывода.
    pub fn name(&self) -> String {
        let what = if self.rot > 0 { format!("бой в {} ротаций, DPS", self.rot) } else { format!("бой {} кадров, урон", self.d) };
        let energy = match self.rolls.len() {
            0 => format!("{what}, без случайности"),
            k => format!("{what}, среднее по {k} раскладам энергии {}–{}", self.span.0, self.span.1),
        };
        match self.lag {
            (_, 0) => energy,
            (a, b) => format!("{energy}, задержка перед действием {a}–{b}"),
        }
    }
}

/// Кадр, на котором ротация доходит до каждого места, и что из неё выполнено (невозможные
/// кусочки пропускаются, до поздних бой может не дойти).
pub fn places(root: &Fight) -> (Vec<i32>, Vec<usize>) {
    let mut g = root.clone();
    let n = g.plan.as_ref().unwrap().cycle.as_ref().unwrap().opener.len();
    let (mut frames, mut done) = (Vec::new(), Vec::new());
    loop {
        let fr = g.sim.f;
        let Ok(s) = g.to_boundary() else { break };
        let p = g.plan.as_ref().unwrap();
        let at = (p.at as usize).min(n);
        if at > frames.len() {
            frames.resize(at, fr);
            // начат последний пройденный; пройденные до него в том же кадре — пропущены
            let seq = &p.cycle.as_ref().unwrap().opener;
            if p.cur.is_some_and(|c| c.0 == seq[at - 1]) {
                done.push(at - 1);
            }
        }
        if s == Step::End || g.frame().is_err() {
            break;
        }
    }
    (frames, done)
}
