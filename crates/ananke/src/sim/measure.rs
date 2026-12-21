//! Мера ротации — общая для всех программ поиска: подготовка боя, счёт и оценка.
//!
//! - `rot = 0`: бой ровно `d` кадров, оценка — урон.
//! - `rot = n`: бой ровно в `n` ротаций (docs/rotation.md) с хвостом по правилу т1, оценка — DPS;
//!   `d` — только предел. Бой, где `n` ротаций не набралось, оценки не имеет.
//!
//! **Расклады энергии** ([`Measure::energy`]): энергия противника выпадает в случайный момент
//! интервала (стандарт KQM — 480–720 кадров), и оценка — среднее по `k` заранее разыгранным
//! раскладам. Расклады одни для всех кандидатов, поэтому сравнение не шумит от розыгрыша.
//! Бой, в котором хоть в одном раскладе не набралось `n` ротаций, оценки не имеет.

use super::eval::Fight;
use super::pieces::{Cycle, Pieces, Plan};
use super::run::Step;
use super::{EnergyRolls, Flags, SimResult};
use std::sync::Arc;

/// Сколько кадров действие ждёт готовности, прежде чем его пропустят (правило т1).
pub const WAIT_CAP: i32 = 600;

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
    /// Расклады: сдвиги выпадений от начала интервала. Пусто — энергия как в конфиге.
    pub rolls: Vec<Arc<Vec<u16>>>,
}

impl Measure {
    pub fn new(d: i32, rot: u32) -> Measure {
        Measure { d, rot, gcsim: false, span: (0, 0), rolls: vec![] }
    }

    /// Правила gcsim (сверка).
    pub fn gcsim(mut self, on: bool) -> Measure {
        self.gcsim = on;
        self
    }

    /// `k` раскладов энергии в интервале `from..to` кадров, розыгрыш от `seed`.
    pub fn energy(mut self, from: i64, to: i64, k: u32, seed: u64) -> Measure {
        self.span = (from, to);
        let span = (to - from).max(1) as u64;
        self.rolls = (0..k as u64)
            .map(|s| {
                let base = super::data::mix(seed.wrapping_add(s.wrapping_mul(0x9E37_79B9_7F4A_7C15)));
                Arc::new((0..64u64).map(|i| (super::data::mix(base ^ i) % span) as u16).collect())
            })
            .collect();
        self
    }

    /// Бои по раскладам: копии `f` с заданной энергией; без раскладов — сам `f`.
    pub fn roots(&self, f: &Fight) -> Vec<Fight> {
        if self.rolls.is_empty() || f.sim.energy_rolls.is_some() {
            return vec![f.clone()];
        }
        self.rolls
            .iter()
            .map(|r| {
                let mut g = f.clone();
                g.sim.energy_rolls = Some(EnergyRolls { offs: r.clone(), used: 0 });
                g
            })
            .collect()
    }

    /// Средняя оценка; если хоть одна — [`FAILED`], то и итог.
    pub fn mean(v: impl IntoIterator<Item = f64>) -> f64 {
        let (mut s, mut n) = (0.0, 0);
        for x in v {
            if x == FAILED {
                return FAILED;
            }
            s += x;
            n += 1;
        }
        if n == 0 { FAILED } else { s / n as f64 }
    }

    /// Бой конфига под эту меру: правила игры, средний крит, ожидаемая энергия атак, невозможное пропускается.
    pub fn fight(&self, src: &str) -> SimResult<Fight> {
        let flags = Flags { mean_crit: true, expected_hit_energy: true, honor_ends_on_swap: !self.gcsim, ..Default::default() };
        let mut f = super::trace::new_fight_with(src, false, flags)?;
        f.sim.duration = self.d as f64 / 60.0;
        f.sim.flags.skip_invalid = true;
        // бой в n ротаций кончается вместе с программой
        f.sim.flags.damage_mode = self.rot > 0;
        f.sim.rotations.limit = self.rot;
        if self.rot > 0 {
            f.sim.flags.skip_waiting_after = WAIT_CAP;
            f.sim.end.tail = true;
        }
        if !self.rolls.is_empty() && f.sim.energy.active && !f.sim.energy.once {
            f.sim.energy.start = self.span.0;
            f.sim.energy.end = self.span.1;
        }
        Ok(f)
    }

    /// Доигрывает бой; бой в n ротаций дальше предела — ошибка.
    pub fn play(&self, f: &mut Fight) -> SimResult<()> {
        while f.to_boundary()? == Step::Frame {
            if self.rot > 0 && f.sim.f >= self.d {
                return Err("the fight is too long".into());
            }
            f.frame()?;
        }
        Ok(())
    }

    /// Оценка доигранного боя.
    pub fn value(&self, f: &Fight) -> f64 {
        let (len, dmg) = f.sim.result();
        match self.rot {
            0 => dmg,
            n if f.sim.rotation_count() == n => dmg * 60.0 / len as f64,
            _ => FAILED,
        }
    }

    /// Доиграть и оценить; ошибка боя — [`FAILED`]. Бой без расклада — среднее по раскладам: он
    /// должен быть до первого выпадения энергии (иначе розыгрыш уже случился бы).
    pub fn score(&self, f: Fight) -> f64 {
        if !self.rolls.is_empty() && f.sim.energy_rolls.is_none() {
            return Measure::mean(self.roots(&f).into_iter().map(|g| self.score(g)));
        }
        let mut f = f;
        if self.play(&mut f).is_ok() { self.value(&f) } else { FAILED }
    }

    /// Последовательность кусочков. На `d` кадрах она дополняется заполнителем, а в n ротациях
    /// бой кончается, когда она вся сыграна.
    pub fn sequence(&self, lib: &Arc<Pieces>, seq: Vec<u16>, filler: u16) -> Plan {
        let order = if self.rot > 0 { vec![] } else { vec![filler] };
        Plan::cycle(lib.clone(), Cycle { opener: seq, order, filler })
    }

    fn with(&self, base: &Fight, lib: &Arc<Pieces>, seq: &[u16], filler: u16) -> Fight {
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
        if self.rot > 0 { format!("бой в {} ротаций, DPS", self.rot) } else { format!("бой {} кадров, урон", self.d) }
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
