//! Энергия как распределение: отложенное ветвление по энергии при обходе ветвей.
//!
//! Энергия персонажей и шанс энергии от ударов — единственное, что в бою выпадает случайно и
//! почти ни на что не влияет сразу. Поэтому ветвь хранит не одно значение, а распределение:
//! точки «энергия каждого персонажа, шанс энергии каждого, конец ICD» с вероятностями.
//! - Бросок энергии от удара не ветвит бой: точка делится на «выпала» и «не выпала».
//! - Частица, взрыв, прибавка энергии сдвигают все точки сразу.
//! - Бой ветвится, только когда энергию читают: готовность взрыва спрашивает «полна ли
//!   энергия» (две ветви), поле `.energy` в gcsl — точное значение (ветвь на значение). Ветвь
//!   выбирает оракул бросков ([`super::Oracle`]) с вероятностью своей доли точек, и
//!   распределение остаётся условным.
//!
//! Урон от энергии не зависит, поэтому он общий для всех точек ветви, а у точки есть только
//! поправка `off` — она нужна после слияния ветвей с разным накопленным уроном.
//!
//! Включается только обходом ([`super::explore`]): там же поля `Char::energy` и `hit_energy`
//! не меняются и в канонический вид ветви не входят по существу.

use super::Sim;
use super::event::Ev;
use super::react::MAX_CHARS;
use super::types::WeaponClass;

/// Точка распределения.
#[derive(Clone, Debug)]
pub struct Point {
    /// Энергия персонажей.
    pub e: [f64; MAX_CHARS],
    /// Шанс энергии от удара — для класса оружия самого персонажа (другие классы не меняются).
    pub ch: [f64; MAX_CHARS],
    /// Конец ICD энергии от ударов, кадр; 0 — прошёл.
    pub icd: i32,
    /// Вероятность внутри ветви (сумма по точкам — 1).
    pub p: f64,
    /// Поправка к накопленному урону ветви.
    pub off: f64,
}

impl Point {
    fn same(&self, o: &Point) -> bool {
        self.icd == o.icd
            && self.e.iter().zip(o.e.iter()).all(|(a, b)| a.to_bits() == b.to_bits())
            && self.ch.iter().zip(o.ch.iter()).all(|(a, b)| a.to_bits() == b.to_bits())
    }
    fn key(&self) -> ([u64; MAX_CHARS], [u64; MAX_CHARS], i32) {
        (self.e.map(f64::to_bits), self.ch.map(f64::to_bits), self.icd)
    }
}

/// Распределение энергии ветви.
#[derive(Clone, Debug, Default)]
pub struct EnergyDist {
    pub pts: Vec<Point>,
}

/// События, на которые при распределении никто, кроме следа, не должен быть подписан: значение
/// энергии в них у каждой точки своё.
const QUIET: [Ev; 2] = [Ev::EnergyChange, Ev::EnergyBurst];

impl EnergyDist {
    /// Слить равные точки (вероятности складываются, поправка урона — среднее) и забыть
    /// прошедшее ICD.
    pub fn normalize(&mut self, f: i32) {
        for p in self.pts.iter_mut() {
            if p.icd <= f {
                p.icd = 0;
            }
        }
        if self.pts.len() < 2 {
            return;
        }
        self.pts.sort_by_key(Point::key);
        let mut out: Vec<Point> = Vec::with_capacity(self.pts.len());
        for p in self.pts.drain(..) {
            match out.last_mut() {
                Some(q) if q.same(&p) => {
                    let s = q.p + p.p;
                    q.off = (q.off * q.p + p.off * p.p) / s;
                    q.p = s;
                }
                _ => out.push(p),
            }
        }
        self.pts = out;
    }

    /// Влить распределение другой ветви: вероятности ветвей `pa`, `pb`; урон другой ветви
    /// больше на `shift`.
    pub fn absorb(&mut self, pa: f64, other: &EnergyDist, pb: f64, shift: f64, f: i32) {
        let s = pa + pb;
        for p in self.pts.iter_mut() {
            p.p *= pa / s;
        }
        for q in other.pts.iter() {
            let mut q = q.clone();
            q.p *= pb / s;
            q.off += shift;
            self.pts.push(q);
        }
        self.normalize(f);
    }

    /// Поправка урона: наименьшая и наибольшая по точкам.
    pub fn off_range(&self) -> (f64, f64) {
        self.pts.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| (a.min(p.off), b.max(p.off)))
    }
}

/// Шанс после сброса при смене персонажа: у мечей 10 %, у остальных 0.
fn reset_chance(class: WeaponClass) -> f64 {
    if class == WeaponClass::Sword { 0.10 } else { 0.0 }
}

impl Sim {
    /// Включить распределение энергии; `false` — нельзя (кто-то слушает события энергии).
    pub fn enable_energy_dist(&mut self) -> bool {
        for e in QUIET {
            if self.events.listeners(e).iter().any(|k| *k != "gcsimref") {
                return false;
            }
        }
        let mut pt = Point { e: [0.0; MAX_CHARS], ch: [0.0; MAX_CHARS], icd: 0, p: 1.0, off: 0.0 };
        for (i, c) in self.chars.iter().enumerate() {
            pt.e[i] = c.energy;
            pt.ch[i] = self.hit_energy.current[i][c.weapon.class as usize];
        }
        pt.icd = self.hit_energy.icd;
        self.edist = Some(Box::new(EnergyDist { pts: vec![pt] }));
        true
    }

    /// Прибавить энергию во всех точках: не больше наибольшей, не меньше нуля (`floor`).
    pub(super) fn dist_add(&mut self, c: usize, amt: f64, floor: bool) {
        let max = self.chars[c].energy_max;
        let d = self.edist.as_mut().unwrap();
        for p in d.pts.iter_mut() {
            let mut e = p.e[c] + amt;
            if e > max {
                e = max;
            }
            if floor && e < 0.0 {
                e = 0.0;
            }
            p.e[c] = e;
        }
        let f = self.f;
        d.normalize(f);
    }

    /// Взрыв: энергия минус стоимость, не меньше нуля.
    pub(super) fn dist_consume(&mut self, c: usize, amount: f64) {
        let f = self.f;
        let d = self.edist.as_mut().unwrap();
        for p in d.pts.iter_mut() {
            p.e[c] = (p.e[c] - amount).max(0.0);
        }
        d.normalize(f);
    }

    /// Смена персонажа: шансы энергии от ударов сбрасываются у всех.
    pub(super) fn dist_reset_chances(&mut self) {
        let classes: Vec<WeaponClass> = self.chars.iter().map(|c| c.weapon.class).collect();
        let f = self.f;
        let d = self.edist.as_mut().unwrap();
        for p in d.pts.iter_mut() {
            for (i, cl) in classes.iter().enumerate() {
                p.ch[i] = reset_chance(*cl);
            }
        }
        d.normalize(f);
    }

    /// Удар обычной или заряженной атакой персонажа `c`: в каждой точке, где ICD прошло, энергия
    /// выпадает с её шансом (gcsim: промах — `Rand.Float64() > chance`).
    pub(super) fn dist_hit(&mut self, c: usize, inc: f64) {
        let (f, max, class) = (self.f, self.chars[c].energy_max, self.chars[c].weapon.class);
        let d = self.edist.as_mut().unwrap();
        let mut add = Vec::new();
        for p in d.pts.iter_mut() {
            if p.icd > f {
                continue;
            }
            let hit = p.ch[c].clamp(0.0, 1.0);
            if hit > 0.0 {
                let mut h = p.clone();
                h.p *= hit;
                h.e[c] = (h.e[c] + 1.0).clamp(0.0, max);
                h.icd = f + 12;
                h.ch[c] = reset_chance(class);
                add.push(h);
            }
            p.p *= 1.0 - hit;
            p.ch[c] += inc;
        }
        d.pts.retain(|p| p.p > 0.0);
        d.pts.extend(add);
        d.normalize(f);
    }

    /// Ветвление по признаку точек: оракул выбирает значение с вероятностью его доли, в ветви
    /// остаются только его точки.
    fn dist_split<K: PartialEq + Copy>(&mut self, key: impl Fn(&Point) -> K) -> K {
        let d = self.edist.as_ref().unwrap();
        let mut groups: Vec<(K, f64)> = Vec::new();
        for p in d.pts.iter() {
            let k = key(p);
            match groups.iter_mut().find(|g| g.0 == k) {
                Some(g) => g.1 += p.p,
                None => groups.push((k, p.p)),
            }
        }
        if groups.len() == 1 {
            return groups[0].0;
        }
        let total: f64 = groups.iter().map(|g| g.1).sum();
        let probs: Vec<f64> = groups.iter().map(|g| g.1 / total).collect();
        let (k, mass) = groups[self.draw(&probs)];
        let d = self.edist.as_mut().unwrap();
        d.pts.retain(|p| key(p) == k);
        for p in d.pts.iter_mut() {
            p.p /= mass;
        }
        k
    }

    /// Полна ли энергия персонажа (готовность взрыва).
    pub fn energy_full(&mut self, c: usize) -> bool {
        if self.edist.is_none() {
            return self.chars[c].energy == self.chars[c].energy_max;
        }
        let max = self.chars[c].energy_max;
        self.dist_split(|p| p.e[c] == max)
    }

    /// Полна ли энергия хотя бы в одной точке (без ветвления).
    pub fn energy_maybe_full(&self, c: usize) -> bool {
        let max = self.chars[c].energy_max;
        match &self.edist {
            None => self.chars[c].energy == max,
            Some(d) => d.pts.iter().any(|p| p.e[c] == max),
        }
    }

    /// Энергия персонажа как число (поле `.energy` в gcsl).
    pub fn energy_value(&mut self, c: usize) -> f64 {
        if self.edist.is_none() {
            return self.chars[c].energy;
        }
        f64::from_bits(self.dist_split(|p| p.e[c].to_bits()))
    }
}
