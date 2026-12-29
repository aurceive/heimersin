//! Энергия как распределение: отложенное ветвление по энергии при обходе ветвей.
//!
//! Энергия персонажей, шанс энергии от ударов и время прихода частиц противника выпадают
//! случайно, но сами ход боя не меняют. Поэтому ветвь хранит не одно значение, а распределение:
//! точки с вероятностями. Остов боя — действия, задачи, кто на поле, статы — у всех точек ветви
//! общий и считается один раз.
//! - Бросок энергии от удара не ветвит бой: точка делится на «выпала» и «не выпала».
//! - Частица, взрыв, прибавка энергии сдвигают все точки сразу.
//! - Частица энергии противника (`energy every interval=a,b`) приходит в случайный кадр окна. Пока
//!   она в пути, точка одна и помнит окно; в каждом кадре окна от неё отделяется доля «пришла
//!   сейчас». Энергию точка получает по тому, кто на поле и какой ER в кадр прихода, — это
//!   остов. Место прихода в очереди задач кадра — как у задачи gcsim: после задач остова,
//!   добавленных раньше розыгрыша.
//! - Бой ветвится, только когда энергию читают: готовность взрыва спрашивает «полна ли
//!   энергия» (две ветви), поле `.energy` в gcsl — точное значение (ветвь на значение). Ветвь
//!   выбирает оракул бросков ([`super::Oracle`]) с вероятностью своей доли точек, и
//!   распределение остаётся условным.
//!
//! Урон от энергии не зависит, поэтому он общий для всех точек ветви, а у точки есть только
//! поправка `off` — она нужна после слияния ветвей с разным накопленным уроном.
//!
//! Равные точки сливаются раз в кадр ([`Sim::dist_normalize`]) и при слиянии ветвей.
//!
//! Включается только обходом ([`super::explore`]): там поля `Char::energy`, `hit_energy` и
//! `last_energy_drop` не меняются.

use crate::num::Real;
use std::collections::HashMap;
use std::sync::Arc;

use super::Sim;
use super::data::Words;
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
    /// Кадр прихода последней частицы противника (gcsim `lastEnergyDrop`); пока частица в
    /// пути — 0.
    pub last_drop: i32,
    /// Частица противника в пути.
    pub wait: Option<Window>,
}

/// Окно прихода частицы противника: кадры `from .. from + pos.len()`, равновероятно (gcsim
/// `Rand.Intn`). `next` — первый кадр, где частица ещё может прийти: раньше точка уже отделила
/// пришедшую долю. `pos[k]` — сколько задач остова с кадром `from + k` выполняются раньше
/// частицы: они добавлены до розыгрыша. Номер задачи в канонический вид не входит, а это число
/// до прихода не меняется.
#[derive(Clone, Debug)]
pub struct Window {
    pub from: i32,
    pub next: i32,
    pub pos: Arc<[u32]>,
    /// Хеш `pos` — для слияния точек.
    pub pos_hash: u64,
    pub num: f64,
}

impl Point {
    fn hash(&self) -> u128 {
        let mut w = Words::hasher();
        for x in self.e.iter().chain(self.ch.iter()) {
            w.word(x.to_bits());
        }
        w.word(self.icd as u32 as u64);
        w.word(self.last_drop as u32 as u64);
        match &self.wait {
            None => w.word(0),
            Some(x) => {
                for v in [1, x.from as u32 as u64, x.next as u32 as u64, x.pos_hash, x.num.to_bits()] {
                    w.word(v);
                }
            }
        }
        w.digest()
    }
}

/// Распределение энергии ветви.
#[derive(Clone, Debug, Default)]
pub struct EnergyDist {
    pub pts: Vec<Point>,
    /// Частицы противника разыгрываются в точках (интервал шире кадра и их никто не слушает).
    pub drops: bool,
    /// Точки менялись с последнего слияния.
    pub dirty: bool,
}

/// События, на которые при распределении никто, кроме следа, не должен быть подписан: значение
/// энергии в них у каждой точки своё.
const QUIET: [Ev; 2] = [Ev::EnergyChange, Ev::EnergyBurst];

impl EnergyDist {
    /// Слить равные точки (вероятности складываются, поправка урона — среднее) и забыть
    /// прошедшее ICD. Порядок — по первому появлению, так что ответ не зависит от хеша.
    pub fn normalize(&mut self, f: i32) {
        for p in self.pts.iter_mut() {
            if p.icd <= f {
                p.icd = 0;
            }
        }
        if self.pts.len() < 2 {
            return;
        }
        let mut index: HashMap<u128, usize> = HashMap::with_capacity(self.pts.len());
        let mut out: Vec<Point> = Vec::with_capacity(self.pts.len());
        for p in self.pts.drain(..) {
            match index.entry(p.hash()) {
                std::collections::hash_map::Entry::Occupied(i) => {
                    let q = &mut out[*i.get()];
                    let s = q.p + p.p;
                    q.off = (q.off * q.p + p.off * p.p) / s;
                    q.p = s;
                }
                std::collections::hash_map::Entry::Vacant(v) => {
                    v.insert(out.len());
                    out.push(p);
                }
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

    /// Распределение целиком, без поправок урона и порядка точек: равные знания о бое у
    /// разных ветвей дают один вид.
    pub fn belief(&self, w: &mut Words) {
        let mut hs: Vec<(u128, u64)> = self.pts.iter().map(|p| (p.hash(), p.p.to_bits())).collect();
        hs.sort_unstable();
        w.word(hs.len() as u64);
        for (h, p) in hs {
            w.word(h as u64);
            w.word((h >> 64) as u64);
            w.word(p);
        }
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
        let mut pt = Point {
            e: [0.0; MAX_CHARS],
            ch: [0.0; MAX_CHARS],
            icd: 0,
            p: 1.0,
            off: 0.0,
            last_drop: self.last_energy_drop,
            wait: None,
        };
        for (i, c) in self.chars.iter().enumerate() {
            pt.e[i] = c.energy.val();
            pt.ch[i] = self.hit_energy.current[i][c.weapon.class as usize];
        }
        pt.icd = self.hit_energy.icd;
        // частицы противника — в точках, если их время случайно и о приходе никто не узнаёт
        let e = &self.energy;
        let drops = e.active
            && !e.once
            && e.end - e.start > 1
            && self.events.listeners(Ev::ParticleReceived).iter().all(|k| *k == "gcsimref");
        self.edist = Some(Box::new(EnergyDist { pts: vec![pt], drops, dirty: false }));
        true
    }

    /// Частицы противника разыгрываются в точках.
    pub fn dist_drops(&self) -> bool {
        self.edist.as_ref().is_some_and(|d| d.drops)
    }

    /// Слить равные точки (раз в кадр).
    pub fn dist_normalize(&mut self) {
        let f = self.f;
        if let Some(d) = self.edist.as_mut().filter(|d| d.dirty) {
            d.normalize(f);
            d.dirty = false;
        }
    }

    /// Конец кадра: в точках, где пришло время, — частица противника в пути, с окном прихода
    /// (gcsim: `Rand.Intn(span)` кадров, задача добавляется последней в этом кадре).
    pub(super) fn dist_energy_drop(&mut self) {
        let (f, start, span, amount) =
            (self.f, self.energy.start, self.energy.end - self.energy.start, self.energy.amount as f64);
        let fire = |p: &Point| p.wait.is_none() && (f - p.last_drop) as i64 >= start;
        if !self.edist.as_ref().unwrap().pts.iter().any(fire) {
            return;
        }
        let pos: Arc<[u32]> = (0..span).map(|k| self.tasks.count_at(f + k as i32) as u32).collect();
        let mut h = Words::hasher();
        for &x in pos.iter() {
            h.word(x as u64);
        }
        let pos_hash = h.digest() as u64;
        let d = self.edist.as_mut().unwrap();
        d.dirty = true;
        for p in d.pts.iter_mut() {
            if fire(p) {
                p.last_drop = 0;
                p.wait = Some(Window { from: f, next: f, pos: pos.clone(), pos_hash, num: amount });
            }
        }
    }

    /// Приход частиц противника, чья очередь в кадре подошла: перед задачей остова кадра `next`
    /// (`None` — после всех), когда задач этого кадра выполнено `done`.
    pub(super) fn dist_deliver(&mut self, next: Option<i32>, done: usize) {
        let now = self.f;
        let due = |w: &Window| {
            let at = w.next;
            at <= now
                && at < w.from + w.pos.len() as i32
                && match next {
                    None => true,
                    Some(t) => at < t || (at == t && w.pos[(at - w.from) as usize] as usize <= done),
                }
        };
        let Some(d) = self.edist.as_ref() else { return };
        if !d.pts.iter().any(|p| p.wait.as_ref().is_some_and(due)) {
            return;
        }
        // энергия частицы у каждого персонажа — общая для точек: поле и ER — остов
        let n = self.chars.len();
        let active = self.player.active;
        let unit = super::combat::Particle { source: "drop".into(), num: 1.0, ele: super::types::Element::None };
        let per: Vec<f64> = (0..n).map(|c| self.particle_energy(c, &unit, c == active, n).val()).collect();
        let max: Vec<f64> = self.chars.iter().map(|c| c.energy_max).collect();
        let arrive = |p: &mut Point, at: i32, num: f64| {
            for c in 0..n {
                // как в receive_particle: amt = база · поле · ER · число частиц
                let mut e = p.e[c] + per[c] * num;
                if e > max[c] {
                    e = max[c];
                }
                p.e[c] = e;
            }
            p.last_drop = at;
            p.wait = None;
        };
        let d = self.edist.as_mut().unwrap();
        let mut add = Vec::new();
        for p in d.pts.iter_mut() {
            while let Some(w) = p.wait.as_ref().filter(|w| due(w)) {
                let (at, num) = (w.next, w.num);
                let left = w.from + w.pos.len() as i32 - at;
                if left == 1 {
                    // последний кадр окна: приходит вся оставшаяся доля
                    arrive(p, at, num);
                    break;
                }
                let mut a = p.clone();
                a.p *= 1.0 / left as f64;
                arrive(&mut a, at, num);
                add.push(a);
                p.p *= 1.0 - 1.0 / left as f64;
                p.wait.as_mut().unwrap().next += 1;
            }
        }
        d.pts.extend(add);
        d.dirty = true;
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
        d.dirty = true;
    }

    /// Взрыв: энергия минус стоимость, не меньше нуля.
    pub(super) fn dist_consume(&mut self, c: usize, amount: f64) {
        let d = self.edist.as_mut().unwrap();
        for p in d.pts.iter_mut() {
            p.e[c] = (p.e[c] - amount).max(0.0);
        }
        d.dirty = true;
    }

    /// Смена персонажа: шансы энергии от ударов сбрасываются у всех.
    pub(super) fn dist_reset_chances(&mut self) {
        let classes: Vec<WeaponClass> = self.chars.iter().map(|c| c.weapon.class).collect();
        let d = self.edist.as_mut().unwrap();
        for p in d.pts.iter_mut() {
            for (i, cl) in classes.iter().enumerate() {
                p.ch[i] = reset_chance(*cl);
            }
        }
        d.dirty = true;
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
        d.dirty = true;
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

    /// Whether the character has less energy than this.
    pub fn energy_below(&mut self, c: usize, v: f64) -> bool {
        if self.edist.is_none() {
            return self.chars[c].energy < v;
        }
        self.dist_split(|p| p.e[c] < v)
    }

    /// How probable it is that the character has less energy than this: 0 or 1 when the energy is known. Does not branch.
    pub fn energy_below_share(&self, c: usize, v: f64) -> f64 {
        match &self.edist {
            None => f64::from(self.chars[c].energy < v),
            Some(d) => {
                let total: f64 = d.pts.iter().map(|p| p.p).sum();
                d.pts.iter().filter(|p| p.e[c] < v).map(|p| p.p).sum::<f64>() / total
            }
        }
    }

    /// The energy of the character, but no more than `cap`: what is above it makes no difference.
    pub fn energy_up_to(&mut self, c: usize, cap: f64) -> f64 {
        if self.edist.is_none() {
            return self.chars[c].energy.pin().min(cap);
        }
        f64::from_bits(self.dist_split(|p| p.e[c].min(cap).to_bits()))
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
            return self.chars[c].energy.pin();
        }
        f64::from_bits(self.dist_split(|p| p.e[c].to_bits()))
    }
}
