//! Доказанная лучшая ротация пары Прюн + Сахароза при бесконечной энергии (docs/proof.md).
//!
//! `prove config.txt [-rot 6] -from a -horizon b [-known ротация.txt | -lambda x] [-prices файл] [-s секунд]
//!  [-flat k] [-beam n] [-limit секунд] [-find] [-o out.txt]` — бои от a до b кадров;
//! `prove config.txt -rot n -test k` — проверка модели, границы и правил на случайных ротациях.
//!
//! - `-known` — доказать, что лучше этой ротации нет; без него λ сначала ищется пучком от `-lambda`.
//! - `-s 0` — цены из файла `-prices` как есть; иначе они подбираются и записываются туда же.
//! - `-flat k` — дальше k кадров от конца цены постоянны: тогда ответ верен и для боёв длиннее b.
//!
//! Целиком — `tools/proof/prove.py`. `PROVE_OFF=bound` — перебор без границы, `SHOW=1` — ход подбора цен.

use std::collections::HashMap;
use std::time::Instant;

use ananke::sim::measure::Measure;
use rayon::prelude::*;

/// Урон хранится целыми: единица — 1/SCALE, округление вверх. λ — целая на кадр.
const SCALE: f64 = 1_048_576.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
enum A {
    Attack,
    Charge,
    Skill,
    Burst,
    Dash,
    Jump,
    Walk,
    Swap,
    /// Приготовиться к рывку или заряженной: дальше — ждать по кадру или делать.
    Hold,
    Wait,
}
use A::*;
use Ctx::*;
const ALL: [A; 8] = [Attack, Charge, Skill, Burst, Dash, Jump, Walk, Swap];

/// Что герой только что сделал: от этого зависят кадры до следующего действия.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
enum Ctx {
    /// Свободен: анимации нет, серия с начала.
    Free,
    Hit(u8),
    Charged(bool),
    Skilled,
    Bursted,
    Dashed,
    /// Ждёт перед заряженной (замах — как у неё будет) и перед рывком.
    HoldCharge(bool),
    HoldDash,
}

const PRUNE: usize = 0;
const SUCROSE: usize = 1;
const NAMES: [&str; 2] = ["prune", "sucrose"];

const STAM_MAX: i32 = 2880; // 1/12
const REGEN: i32 = 5;
const DASH: i32 = 216;
const CHARGE: i32 = 600;
const SWAP: i32 = 12;
const SWAP_CD: i32 = 60;

#[derive(Clone, Debug)]
struct Dmg {
    hit: [[i64; 4]; 2],
    charge: [i64; 2],
    skill: [i64; 2],
    burst: i64,
    bell: i64,
    tornado: i64,
}

/// Состояние в начале действия (или когда герой освободился — `Free`): всё — от этого кадра.
#[derive(Clone, Copy, Debug)]
struct S {
    h: usize,
    ctx: Ctx,
    /// Закрытые круги и кто уже кастовал в идущем.
    k: u8,
    seen: u8,
    /// Готовность навыка и взрыва обоих и смены, кадры отсюда (не меньше 0).
    r: [i32; 5],
    stam: i32,
    /// Когда начнёт расти выносливость.
    rest: i32,
    g: i64,
    /// Кадр боя и урон без λ — только для вывода и проверки.
    t: i32,
    d: i64,
}
const PE: usize = 0;
const PQ: usize = 1;
const SE: usize = 2;
const SQ: usize = 3;
const SW: usize = 4;
const CD_PE: i32 = 925;
const CD_PQ: i32 = 1080;
const CD_SE: i32 = 909;
const CD_SQ: i32 = 1218;

struct Model {
    d: Dmg,
    lam: i64,
    rot: u8,
    /// Самый короткий бой, о котором речь, кадров.
    from: usize,
}

/// Конец боя: выигрыш, кадр, урон и сколько ждать перед концом программы от последнего действия.
struct End {
    g: i64,
    t: i32,
    d: i64,
    none: i32,
}

impl S {
    fn key(&self) -> (usize, Ctx, u8, u8) {
        (self.h, self.ctx, self.k, self.seen)
    }
    fn stam_at(&self, t: i32) -> i32 {
        (self.stam + REGEN * (t - self.rest).max(0)).min(STAM_MAX)
    }
    /// Когда хватит `need`, если ничего не тратить.
    fn stam_ready(&self, need: i32) -> i32 {
        // рывок снимает своё в конце, поэтому до тех пор её больше
        if self.rest > 90 && self.stam + DASH >= need {
            return 0;
        }
        if self.stam >= need { 0 } else { self.rest + (need - self.stam + REGEN - 1) / REGEN }
    }
    fn pass(&mut self, t: i32, lam: i64) {
        self.stam = self.stam_at(t);
        self.rest = (self.rest - t).max(0);
        for r in &mut self.r {
            *r = (*r - t).max(0);
        }
        self.g -= lam * t as i64;
        self.t += t;
    }
}

/// Раньше какого кадра после `ctx` действие `b` невозможно; `None` — невозможно вообще.
fn offset(h: usize, ctx: Ctx, b: A) -> Option<i32> {
    let pick = |v: [i32; 8]| Some(v[ALL.iter().position(|x| *x == b).unwrap()]);
    // порядок: атака, заряженная, навык, взрыв, рывок, прыжок, шаг, смена
    match (h, ctx) {
        (_, HoldCharge(_) | HoldDash) => None,
        (PRUNE, Free) if b == Charge => None,
        (_, Free) => Some(0),
        // хитлаг: 6 кадров после обычной и заряженной, 2 после навыка
        (PRUNE, Hit(0)) => pick([29, 53, 25, 25, 25, 25, 49, 25]),
        (PRUNE, Hit(1)) => pick([55, 56, 30, 30, 30, 30, 60, 30]),
        (PRUNE, Hit(_)) if b == Charge => None,
        (PRUNE, Hit(_)) => pick([69, 0, 48, 48, 48, 48, 90, 48]),
        (PRUNE, Charged(_)) if b == Charge => None,
        (PRUNE, Charged(_)) => pick([92, 0, 93, 93, 42, 42, 112, 91]),
        (PRUNE, Skilled) if b == Charge => None,
        (PRUNE, Skilled) => pick([58, 0, 43, 30, 30, 31, 46, 29]),
        (PRUNE, Bursted) if b == Charge => None,
        (PRUNE, Bursted) => pick([73, 0, 72, 82, 74, 73, 73, 71]),
        (PRUNE, Dashed) if b == Charge => None,
        (PRUNE, Dashed) => pick([21, 0, 21, 21, 21, 4, 21, 21]),
        (_, Hit(0)) => pick([17, 20, 17, 17, 17, 17, 28, 17]),
        (_, Hit(1)) => pick([26, 18, 18, 18, 18, 18, 38, 18]),
        (_, Hit(2)) => pick([33, 28, 28, 28, 28, 28, 46, 28]),
        (_, Hit(_)) => pick([51, 54, 28, 28, 28, 28, 65, 28]),
        (_, Charged(w)) => pick([69, 66, 60, 61, 54, 54, 71, 54]).map(|x| x - if w { 15 } else { 0 }),
        (_, Skilled) => pick([57, 56, 56, 57, 11, 11, 68, 56]),
        (_, Bursted) => pick([49, 48, 48, 65, 47, 47, 65, 47]),
        (_, Dashed) => pick([24, 24, 1, 1, 24, 24, 24, 24]),
    }
}

/// Когда после `ctx` программа может кончиться.
fn can_end(h: usize, ctx: Ctx) -> i32 {
    match (h, ctx) {
        // ждать, чтобы кончить, незачем: это сделано раньше
        (_, HoldCharge(_) | HoldDash) => i32::MAX,
        (_, Free) => 0,
        (PRUNE, Hit(n)) => [19, 24, 42][n as usize],
        (_, Hit(n)) => [17, 18, 28, 28][n as usize],
        (PRUNE, Charged(w)) => 46 - if w { 10 } else { 0 },
        (_, Charged(w)) => 54 - if w { 15 } else { 0 },
        (PRUNE, Skilled) => 29,
        (_, Skilled) => 11,
        (PRUNE, Bursted) => 71,
        (_, Bursted) => 47,
        (PRUNE, Dashed) => 4,
        (_, Dashed) => 1,
    }
}

impl Model {
    /// Действие `b` как можно раньше.
    fn step(&self, s: &S, b: A) -> Option<(S, i32)> {
        self.step_late(s, b, 0)
    }

    /// Все ходы перебора. Ждать дольше нужного бывает полезно только перед рывком и заряженной: трата
    /// останавливает рост выносливости (docs/proof.md). Поэтому перед ними есть положение, где можно ждать.
    fn moves(&self, s: &S, mut f: impl FnMut(S, A)) {
        let late = |s: &S, b: A| {
            let (ctx, need) = match b {
                Dash => (HoldDash, DASH),
                _ => (HoldCharge(s.h == PRUNE || matches!(s.ctx, Hit(_) | Charged(_))), CHARGE),
            };
            let t = offset(s.h, s.ctx, b)?.max(s.stam_ready(need));
            let mut n = *s;
            n.pass(t, self.lam);
            n.ctx = ctx;
            Some(n)
        };
        match s.ctx {
            HoldCharge(_) | HoldDash => {
                let b = if s.ctx == HoldDash { Dash } else { Charge };
                f(self.spend(s, b), b);
                if s.stam < STAM_MAX {
                    let mut n = *s;
                    n.pass(1, self.lam);
                    f(n, Wait);
                }
            }
            _ => {
                for b in [Attack, Skill, Burst, Jump, Walk, Swap] {
                    if let Some((n, _)) = self.step(s, b) {
                        f(n, b);
                    }
                }
                for b in [Charge, Dash] {
                    if let Some(n) = late(s, b) {
                        f(n, Hold);
                    }
                }
            }
        }
    }

    /// Рывок или заряженная из положения ожидания — сейчас.
    fn spend(&self, s: &S, b: A) -> S {
        let mut n = *s;
        if b == Charge {
            let HoldCharge(w) = s.ctx else { unreachable!() };
            n.ctx = Charged(w);
            n.g += self.d.charge[s.h];
            n.d += self.d.charge[s.h];
            n.stam = (n.stam - CHARGE).max(0);
            n.rest = 90;
        } else {
            let len = [20, 19][s.h];
            n.ctx = Dashed;
            n.stam = (n.stam_at(len) - DASH).max(0);
            n.rest = len + 90;
        }
        n
    }

    /// То же на `late` кадров позже, чем можно.
    fn step_late(&self, s: &S, b: A, late: i32) -> Option<(S, i32)> {
        let mut t = offset(s.h, s.ctx, b)?;
        let h = s.h;
        let mut n = *s;
        match b {
            Skill => t = t.max(s.r[2 * h]),
            Burst => t = t.max(s.r[2 * h + 1]),
            Swap => t = t.max(s.r[SW]),
            Dash => t = t.max(s.stam_ready(DASH)),
            Charge => t = t.max(s.stam_ready(CHARGE)),
            _ => {}
        }
        t += late;
        n.pass(t, self.lam);
        let d = &self.d;
        let mut gain = 0;
        match b {
            Attack => {
                let i = match s.ctx {
                    Hit(i) if (i as usize) + 1 < [3, 4][h] => i + 1,
                    _ => 0,
                };
                n.ctx = Hit(i);
                gain = d.hit[h][i as usize];
            }
            Charge => {
                // замах короче сразу после атаки; после паузы — нет, но модель это прощает
                n.ctx = Charged(h == PRUNE || matches!(s.ctx, Hit(_) | Charged(_)));
                gain = d.charge[h];
                n.stam = (n.stam - CHARGE).max(0);
                n.rest = 90;
            }
            Skill => {
                n.ctx = Skilled;
                gain = d.skill[h];
                n.r[2 * h] = [CD_PE, CD_SE][h];
                n.seen |= 1 << h;
            }
            Burst => {
                n.ctx = Bursted;
                gain = if h == PRUNE { d.burst + 6 * d.bell } else { 3 * d.tornado };
                n.r[2 * h + 1] = [CD_PQ, CD_SQ][h];
                n.seen |= 1 << h;
            }
            Dash => {
                n.ctx = Dashed;
                // снимается в конце рывка, а до него ещё растёт
                let len = [20, 19][h];
                n.stam = (n.stam_at(len) - DASH).max(0);
                n.rest = len + 90;
            }
            Jump => {
                n.ctx = Free;
                n.pass(if s.ctx == Dashed { [37, 34][h] } else { [29, 31][h] }, self.lam);
            }
            Walk => {
                n.ctx = Free;
                n.pass(1, self.lam);
            }
            Swap => {
                n.ctx = Free;
                n.pass(SWAP, self.lam);
                n.h = 1 - h;
                n.r[SW] = SWAP_CD;
                if n.seen == 3 {
                    n.k += 1;
                    n.seen = 0;
                    if n.k >= self.rot {
                        return None;
                    }
                }
            }
            Hold | Wait => return None,
        }
        n.g += gain;
        n.d += gain;
        Some((n, s.t + t))
    }

    /// Лучший конец боя отсюда: выигрыш (не больше 0) и длина хвоста.
    fn finish(&self, s: &S) -> Option<End> {
        if s.k + 1 != self.rot || s.seen != 3 {
            return None;
        }
        // удары, которые ещё впереди: кадр, урон, первый ли своего вида
        let mut v: Vec<(i32, i64, bool)> = vec![];
        let mut put = |age: i32, at: i32, d: i64, first: bool| {
            if at > age {
                v.push((at - age, d, first));
            }
        };
        if s.r[PE] > 0 {
            put(CD_PE - s.r[PE], 26, self.d.skill[PRUNE], true);
        }
        if s.r[SE] > 0 {
            put(CD_SE - s.r[SE], 42, self.d.skill[SUCROSE], true);
        }
        if s.r[PQ] > 0 {
            let age = CD_PQ - s.r[PQ];
            put(age, 34, self.d.burst, true);
            (0..6).for_each(|i| put(age, 137 + 117 * i, self.d.bell, i == 0));
        }
        if s.r[SQ] > 0 {
            let age = CD_SQ - s.r[SQ];
            (0..3).for_each(|i| put(age, 137 + 113 * i, self.d.tornado, i == 0));
        }
        match (s.h, s.ctx) {
            (h, Hit(n)) => put(0, can_end(h, s.ctx), self.d.hit[h][n as usize], true),
            (h, Charged(_)) => put(0, can_end(h, s.ctx), self.d.charge[h], true),
            _ => {}
        }
        let from = can_end(s.h, s.ctx);
        let one = |none: i32| {
            let t = v.iter().filter(|x| x.2 && x.0 <= none + 120).map(|x| x.0).fold(none, i32::max);
            let lost: i64 = v.iter().filter(|x| x.0 > t).map(|x| x.1).sum();
            End { g: s.g - lost - self.lam * t as i64, t: s.t + t, d: s.d - lost, none }
        };
        // конец раньше удара, но не по нему: хуже, чем сразу, если удара не ждать
        let ends = std::iter::once(from).chain(v.iter().map(|x| x.0).filter(|&x| x > from));
        ends.map(one).max_by_key(|x| x.g)
    }

    /// На сколько кадров `a` надо отстать от `b`, чтобы суметь всё, что умеет `b`.
    fn lag(a: &S, b: &S) -> i32 {
        let mut d = 0;
        for i in 0..5 {
            d = d.max(a.r[i] - b.r[i]);
        }
        if a.stam < STAM_MAX {
            d = d.max(a.rest - b.rest);
        }
        if d == 0 && a.rest == b.rest && a.stam >= b.stam {
            return 0;
        }
        // недоснятый рывок (`stam_ready`) у `b` — ещё выносливость, на которую он может рассчитывать
        let need = if b.rest > 90 { (b.stam + DASH).min(STAM_MAX) } else { b.stam };
        if a.stam_at(d) < need {
            d = d.max(a.rest + (need - a.stam + REGEN - 1) / REGEN);
        }
        d
    }

    fn beats(&self, a: &S, b: &S) -> bool {
        // сколько отставания покрывает разница
        let room = a.g - b.g;
        if room < 0 {
            return false;
        }
        let room = (room / self.lam) as i32;
        (0..5).all(|i| a.r[i] - b.r[i] <= room) && Self::lag(a, b) <= room
    }
}

/// Начало боя: первое действие — на первом кадре.
fn start(h: usize, lam: i64) -> S {
    S { h, ctx: Free, k: 0, seen: 0, r: [0; 5], stam: STAM_MAX, rest: 0, g: -lam, t: 1, d: 0 }
}

// --- граница: цены откатов и выносливости ---

const CD: [i32; 5] = [CD_PE, CD_PQ, CD_SE, CD_SQ, SWAP_CD + SWAP];
/// Сколько ещё стоит рост выносливости: уровни, на которые пауза округляется вверх. Последний —
/// выносливость ещё ни разу не тратили.
const PAUSE: [i32; 21] = [0, 5, 10, 15, 20, 25, 31, 36, 40, 45, 50, 55, 60, 65, 69, 77, 85, 89, 90, 100, 110];
const LEVELS: usize = PAUSE.len() + 1;
const FRESH: usize = PAUSE.len();
const NODES: usize = 23;

fn node(h: usize, c: Ctx) -> usize {
    match (h, c) {
        (PRUNE, Free) => 0,
        (PRUNE, Hit(n)) => 1 + n as usize,
        (PRUNE, Charged(_)) => 4,
        (PRUNE, Skilled) => 5,
        (PRUNE, Bursted) => 6,
        (PRUNE, Dashed) => 7,
        (_, Free) => 8,
        (_, Hit(n)) => 9 + n as usize,
        (_, Charged(w)) => 13 + w as usize,
        (_, Skilled) => 15,
        (_, Bursted) => 16,
        (_, Dashed) => 17,
        (PRUNE, HoldCharge(_)) => 18,
        (PRUNE, HoldDash) => 19,
        (_, HoldCharge(w)) => 20 + w as usize,
        (_, HoldDash) => 22,
    }
}
fn ctx_of(n: usize) -> (usize, Ctx) {
    match n {
        0 => (0, Free),
        1..=3 => (0, Hit(n as u8 - 1)),
        4 => (0, Charged(true)),
        5 => (0, Skilled),
        6 => (0, Bursted),
        7 => (0, Dashed),
        8 => (1, Free),
        9..=12 => (1, Hit(n as u8 - 9)),
        13 => (1, Charged(false)),
        14 => (1, Charged(true)),
        15 => (1, Skilled),
        16 => (1, Bursted),
        17 => (1, Dashed),
        18 => (0, HoldCharge(true)),
        19 => (0, HoldDash),
        20 => (1, HoldCharge(false)),
        21 => (1, HoldCharge(true)),
        _ => (1, HoldDash),
    }
}
fn level(p: i32) -> usize {
    PAUSE.iter().position(|&x| x >= p).expect("pause")
}

/// Цены: время считается от конца боя, `u` — сколько кадров осталось.
struct Prices {
    /// Цена кадра каждого отката.
    mu: [Vec<i64>; 5],
    /// Цена единицы выносливости, не убывает по `u`.
    n: Vec<i64>,
}

/// Таблица границы: сколько можно выиграть из узла, когда осталось `u` кадров, если откаты и выносливость
/// не запрещены, а оплачены.
struct Bound {
    horizon: usize,
    /// Накопленные цены.
    m: [Vec<i64>; 5],
    nn: Vec<i64>,
    n: Vec<i64>,
    c: Vec<i64>,
    /// По кругам и кастам в круге.
    blocks: Vec<Block>,
    has: [[bool; NODES]; LEVELS],
}

/// `w` — узлы `[u][уровень][узел]`; `ready` — каст или смена на кадре `u` или позже: `[u][вид][уровень]`.
#[derive(Default)]
struct Block {
    w: Vec<i64>,
    ready: Vec<i64>,
}

const NO: i64 = i64::MIN / 4;
/// Действия, которых ждут: каст и смена каждого героя.
const WAITED: [(A, usize); 6] = [(Skill, 0), (Burst, 0), (Swap, 0), (Skill, 1), (Burst, 1), (Swap, 1)];

fn waited(a: A, h: usize) -> Option<usize> {
    WAITED.iter().position(|&x| x == (a, h))
}

/// Ход из узла: действие, через сколько кадров оно начнётся и куда приведёт.
#[derive(Clone, Copy)]
struct Arc {
    a: A,
    o: usize,
    to: usize,
    wait: usize,
}

/// Устройство узлов: ходы и уровни паузы через `o` кадров.
struct Net {
    arcs: Vec<Vec<Arc>>,
    fade: Vec<[usize; LEVELS]>,
    /// Какие узлы бывают с какой паузой.
    used: Vec<Vec<usize>>,
    has: [[bool; NODES]; LEVELS],
}

impl Net {
    fn new() -> Net {
        let one = |n: usize| {
            let (h, ctx) = ctx_of(n);
            // рывок и заряженная — через положение ожидания
            ALL.iter()
                .filter_map(|&a| {
                    let o = offset(h, ctx, a)?;
                    if matches!(a, Charge | Dash) {
                        let to = if a == Dash { HoldDash } else { HoldCharge(h == PRUNE || matches!(ctx, Hit(_) | Charged(_))) };
                        return Some(Arc { a: Hold, o: o as usize, to: node(h, to), wait: 9 });
                    }
                    let to = match a {
                        Attack => Hit(match ctx {
                            Hit(i) if (i as usize) + 1 < [3, 4][h] => i + 1,
                            _ => 0,
                        }),
                        Skill => Skilled,
                        Burst => Bursted,
                        _ => Free,
                    };
                    // прыжок и шаг кончаются свободой через свои кадры
                    let o = o + match a {
                        Jump if ctx == Dashed => [37, 34][h],
                        Jump => [29, 31][h],
                        Walk => 1,
                        _ => 0,
                    };
                    Some(Arc { a, o: o as usize, to: node(h, to), wait: waited(a, h).unwrap_or(9) })
                })
                .collect()
        };
        let arcs: Vec<Vec<Arc>> = (0..NODES).map(one).collect();
        let fade: Vec<[usize; LEVELS]> = (0..=130).map(|o| std::array::from_fn(|l| if l == FRESH { FRESH } else { level((PAUSE[l] - o).max(0)) })).collect();
        // какие паузы бывают на самом деле: каст, смена, рывок и заряженная могут ждать сколько угодно
        let mut real = vec![[false; 111]; NODES];
        let mut stack = vec![(0usize, 0i32), (8, 0)];
        while let Some((n, p)) = stack.pop() {
            if std::mem::replace(&mut real[n][p as usize], true) {
                continue;
            }
            let (h, ctx) = ctx_of(n);
            match ctx {
                HoldCharge(w) => stack.push((node(h, Charged(w)), 90)),
                HoldDash => stack.push((node(h, Dashed), [110, 109][h])),
                _ => {}
            }
            for x in &arcs[n] {
                let p1 = (p - x.o as i32).max(0);
                let waits = !matches!(x.a, Attack | Jump | Walk);
                for q in if waits { 0 } else { p1 }..=p1 {
                    stack.push(match x.a {
                        Swap => (node(1 - h, Free), (q - SWAP).max(0)),
                        _ => (x.to, q),
                    });
                }
            }
        }
        // и какие получаются из них округлением вверх
        let mut seen = vec![[false; NODES]; LEVELS];
        let mut stack = vec![(FRESH, 0), (FRESH, 8)];
        stack.extend((0..NODES).flat_map(|n| (0..111).map(move |p| (n, p))).filter(|&(n, p)| real[n][p]).map(|(n, p)| (level(p as i32), n)));
        while let Some((l, n)) = stack.pop() {
            if std::mem::replace(&mut seen[l][n], true) {
                continue;
            }
            let (h, ctx) = ctx_of(n);
            match ctx {
                HoldCharge(w) => stack.push((after(Charge, h, l), node(h, Charged(w)))),
                HoldDash => stack.push((after(Dash, h, l), node(h, Dashed))),
                _ => {}
            }
            // ожидание не меняет паузу: это щедро, но верно
            for x in &arcs[n] {
                let l1 = fade[x.o][l];
                stack.push(if x.a == Swap { (fade[12][l1], node(1 - h, Free)) } else { (l1, x.to) });
            }
        }
        let used: Vec<Vec<usize>> = seen.iter().map(|v| (0..NODES).filter(|&n| v[n]).collect()).collect();
        let has = std::array::from_fn(|l| std::array::from_fn(|n| seen[l][n]));
        Net { arcs, fade, used, has }
    }
}

impl Bound {
    /// Рост выносливости в последние `p` кадров до `u`.
    fn growth(&self, u: usize, p: usize) -> i64 {
        REGEN as i64 * (self.nn[u] - self.nn[u.saturating_sub(p)])
    }

    /// Значение каста или смены вида `k` ровно на кадре `u` и куда они ведут: круг, кадр, уровень, узел.
    /// `None` — невозможно. Значение цели прибавляет вызывающий.
    fn cast(&self, m: &Model, net: &Net, k: usize, blk: usize, l: usize, u: usize) -> Option<(i64, (usize, usize, usize, usize))> {
        let (a, h) = WAITED[k];
        if a == Swap {
            let (mut kk, mut seen) = (blk / 4, blk % 4);
            if seen == 3 {
                (kk, seen) = (kk + 1, 0);
            }
            if kk >= m.rot as usize || u < SWAP as usize {
                return None;
            }
            return Some((-pay(&self.m[4], 4, u), (kk * 4 + seen, u - SWAP as usize, net.fade[SWAP as usize][l], node(1 - h, Free))));
        }
        let (ctx, i) = if a == Skill { (Skilled, 2 * h) } else { (Bursted, 2 * h + 1) };
        Some((m.gain(h, a, ctx, u) - pay(&self.m[i], i, u), (blk | 1 << h, u, l, node(h, ctx))))
    }

    /// Атака, заряженная или рывок ровно на кадре `u`.
    fn exec(&self, m: &Model, a: A, to: usize, u: usize, l: usize) -> i64 {
        let (h, ctx) = ctx_of(to);
        let g = m.gain(h, a, ctx, u);
        if a == Attack {
            return g;
        }
        // когда снимается: у рывка — в его конце
        let (cost, at) = if a == Charge { (CHARGE, u) } else { (DASH, u.saturating_sub([20, 19][h])) };
        // раньше оплаченная пауза возвращается, новая оплачивается
        let back = if l == FRESH { self.growth(at, at) } else { self.growth(at, (PAUSE[l] - (u - at) as i32).max(0) as usize) };
        g - cost as i64 * self.n[at] + back - self.growth(at, 90)
    }

    /// Кадры `from..to` одного круга.
    fn fill(&self, m: &Model, net: &Net, blk: usize, me: &mut Block, from: usize, to: usize) {
        let last = blk / 4 + 1 == m.rot as usize && blk % 4 == 3;
        let w = |u: usize, l: usize, n: usize| (u * LEVELS + l) * NODES + n;
        let r = |u: usize, k: usize, l: usize| (u * 6 + k) * LEVELS + l;
        for u in from..to {
            for l in 0..LEVELS {
                for &n in &net.used[l] {
                    let ctx = ctx_of(n).1;
                    if matches!(ctx, HoldCharge(_) | HoldDash) {
                        continue;
                    }
                    let mut best = if last && can_end(ctx_of(n).0, ctx) <= u as i32 { 0 } else { NO };
                    for x in &net.arcs[n] {
                        if x.o > u || x.o == 0 {
                            continue;
                        }
                        let v = u - x.o;
                        let l1 = net.fade[x.o][l];
                        best = best.max(match x.a {
                            Skill | Burst | Swap => me.ready[r(v, x.wait, l1)],
                            Jump | Walk | Hold => me.w[w(v, l1, x.to)],
                            _ => self.exec(m, x.a, x.to, v, l1) + me.w[w(v, l1, x.to)],
                        });
                    }
                    me.w[w(u, l, n)] = best;
                }
            }
            // ждущий тратит выносливость сейчас или позже
            for l in 0..LEVELS {
                for &n in net.used[l].iter().filter(|&&n| n >= 18) {
                    let (a, to) = held(n);
                    let now = self.exec(m, a, to, u, l) + me.w[w(u, after(a, ctx_of(n).0, l), to)];
                    me.w[w(u, l, n)] = now.max(if u > 0 { me.w[w(u - 1, l, n)] } else { NO });
                }
            }
            for k in 0..6 {
                for l in 0..LEVELS {
                    let x = self.cast(m, net, k, blk, l, u).map_or(NO, |(g, (b2, u2, l2, n2))| {
                        let i = w(u2, l2, n2);
                        g + if b2 == blk { me.w[i] } else { self.blocks[b2].w[i] }
                    });
                    let prev = if u > 0 { me.ready[r(u - 1, k, l)] } else { NO };
                    me.ready[r(u, k, l)] = x.max(prev);
                }
            }
            // свободный герой действует на этом же кадре
            for h in 0..2 {
                let n = node(h, Free);
                for l in 0..LEVELS {
                    let mut best = me.w[w(u, l, n)];
                    for x in net.arcs[n].iter().filter(|x| x.o == 0) {
                        best = best.max(match x.a {
                            Skill | Burst | Swap => me.ready[r(u, x.wait, l)],
                            Hold => me.w[w(u, l, x.to)],
                            _ => self.exec(m, x.a, x.to, u, l) + me.w[w(u, l, x.to)],
                        });
                    }
                    me.w[w(u, l, n)] = best;
                }
            }
        }
    }

    /// Кадр (от конца), начиная с которого граница любого положения через `STEP` кадров не выше; `None` — не
    /// доказано. Дальше `flat` цены постоянны, а через самый долгий откат после него каждая строка таблицы
    /// получается из прошлых одним и тем же действием. Оно монотонно, поэтому если целое окно строк через
    /// `STEP` кадров не выше себя же, так будет всегда.
    fn fades(&self, net: &Net, flat: usize) -> Option<usize> {
        let first = flat + *CD.iter().max().unwrap() as usize + WINDOW;
        let holds = |u: usize| {
            let v = u + STEP;
            self.blocks.iter().all(|b| {
                (0..LEVELS).all(|l| {
                    let base = |u: usize| self.c[u] - if l == FRESH { self.growth(u, u) } else { 0 };
                    let gain = base(v) - base(u);
                    let ok = |x: i64, y: i64| y < NO / 2 || x > NO / 2 && y + gain <= x;
                    net.used[l].iter().all(|&n| ok(b.w[(u * LEVELS + l) * NODES + n], b.w[(v * LEVELS + l) * NODES + n]))
                        && (0..6).all(|k| ok(b.ready[(u * 6 + k) * LEVELS + l], b.ready[(v * 6 + k) * LEVELS + l]))
                })
            })
        };
        let rows: Vec<bool> = (first..=self.horizon.saturating_sub(STEP)).into_par_iter().map(holds).collect();
        // самое раннее окно подряд
        let mut run = 0;
        for (i, &ok) in rows.iter().enumerate() {
            run = if ok { run + 1 } else { 0 };
            if run > WINDOW {
                return Some(first + i - WINDOW);
            }
        }
        None
    }

    /// Лучший путь по таблице от начала боя: действия и сколько кадров оставалось в начале каждого.
    fn path(&self, m: &Model, net: &Net, (level, first): (usize, usize), from: usize) -> Vec<(A, usize, usize)> {
        let w = |b: usize, u: usize, l: usize, n: usize| self.blocks[b].w[(u * LEVELS + l) * NODES + n];
        let ready = |b: usize, u: usize, k: usize, l: usize| self.blocks[b].ready[(u * 6 + k) * LEVELS + l];
        let (mut blk, mut u, mut l, mut n) = (0, from, level, first);
        let mut out = vec![];
        loop {
            let v = w(blk, u, l, n);
            let (h, ctx) = ctx_of(n);
            if v == 0 && blk + 1 == self.blocks.len() && can_end(h, ctx) <= u as i32 {
                return out;
            }
            if n >= 18 {
                let (a, to) = held(n);
                let l2 = after(a, h, l);
                let at = (0..=u).rev().find(|&y| y == 0 || w(blk, y - 1, l, n) < v).unwrap();
                out.push((a, h, at));
                (u, l, n) = (at, l2, to);
                continue;
            }
            let next = net.arcs[n].iter().filter(|x| x.o <= u).find_map(|x| {
                let u1 = u - x.o;
                let l1 = net.fade[x.o][l];
                match x.a {
                    Skill | Burst | Swap => {
                        if ready(blk, u1, x.wait, l1) != v {
                            return None;
                        }
                        let at = (0..=u1).rev().find(|&y| y == 0 || ready(blk, y - 1, x.wait, l1) < v)?;
                        let (_, (b2, u2, l2, n2)) = self.cast(m, net, x.wait, blk, l1, at)?;
                        Some((x.a, at, b2, u2, l2, n2))
                    }
                    Jump | Walk | Hold => (w(blk, u1, l1, x.to) == v).then_some((x.a, u1, blk, u1, l1, x.to)),
                    _ => (self.exec(m, x.a, x.to, u1, l1) + w(blk, u1, l1, x.to) == v).then_some((x.a, u1, blk, u1, l1, x.to)),
                }
            });
            let Some((a, at, b2, u2, l2, n2)) = next else { panic!("no path: u {u}, block {blk}, level {l}, node {n}, value {v}") };
            out.push((a, h, at));
            (blk, u, l, n) = (b2, u2, l2, n2);
        }
    }
}

impl Model {
    /// Урон действия, если до конца боя `u` кадров.
    fn gain(&self, h: usize, b: A, ctx: Ctx, u: usize) -> i64 {
        let d = &self.d;
        let u = u as i32;
        let hit = |at: i32, x: i64| if at <= u { x } else { 0 };
        match b {
            Attack => {
                let Hit(i) = ctx else { unreachable!() };
                hit(can_end(h, ctx), d.hit[h][i as usize])
            }
            Charge => hit(can_end(h, ctx), d.charge[h]),
            Skill => hit([26, 42][h], d.skill[h]),
            Burst if h == PRUNE => hit(34, d.burst) + (0..6).map(|i| hit(137 + 117 * i, d.bell)).sum::<i64>(),
            Burst => (0..3).map(|i| hit(137 + 113 * i, d.tornado)).sum(),
            _ => 0,
        }
    }

    /// Граница по ценам `p` для боёв до `horizon` кадров.
    fn bound(&self, net: &Net, p: &Prices, horizon: usize) -> Bound {
        let sum = |v: &[i64]| {
            // sum[u] — цена кадров 1..=u
            let mut s = vec![0i64; horizon + 1];
            (1..=horizon).for_each(|u| s[u] = s[u - 1] + v[u]);
            s
        };
        let m: [Vec<i64>; 5] = std::array::from_fn(|i| sum(&p.mu[i]));
        let nn = sum(&p.n);
        let c: Vec<i64> = (0..=horizon).map(|u| -self.lam * u as i64 + (0..5).map(|i| m[i][u]).sum::<i64>() + REGEN as i64 * nn[u]).collect();
        let count = self.rot as usize * 4;
        let blocks = (0..count).map(|_| Block { w: vec![NO; (horizon + 1) * LEVELS * NODES], ready: vec![NO; (horizon + 1) * 6 * LEVELS] }).collect();
        let mut b = Bound { horizon, m, nn, n: p.n.clone(), c, blocks, has: net.has };
        // смена ведёт на 12 кадров вперёд, каст — в тот же кадр, но в круг, где кастов больше: кадры идут
        // дюжинами, круги — от полных к пустым, и внутри шага они независимы
        for from in (0..=horizon).step_by(SWAP as usize) {
            let to = (from + SWAP as usize).min(horizon + 1);
            for seen in [&[3usize][..], &[1, 2], &[0]] {
                let ids: Vec<usize> = (0..self.rot as usize).flat_map(|k| seen.iter().map(move |s| k * 4 + s)).filter(|&i| i < count).collect();
                let mut mine: Vec<Block> = ids.iter().map(|&i| std::mem::take(&mut b.blocks[i])).collect();
                mine.par_iter_mut().zip(&ids).for_each(|(me, &blk)| b.fill(self, net, blk, me, from, to));
                for (me, &i) in mine.into_iter().zip(&ids) {
                    b.blocks[i] = me;
                }
            }
        }
        b
    }

    /// Больше этого из состояния `s`, когда бою осталось ровно `u` кадров, не выиграть.
    fn upper(&self, b: &Bound, s: &S, u: usize) -> i64 {
        self.upper_from(b, s, u).0
    }

    /// То же и строка таблицы, откуда она взята.
    fn upper_from(&self, b: &Bound, s: &S, u: usize) -> (i64, usize) {
        let n = node(s.h, s.ctx);
        let w = |l: usize| {
            assert!(b.has[l][n], "no bound for {s:?}");
            b.blocks[s.k as usize * 4 + s.seen as usize].w[(u * LEVELS + l) * NODES + n]
        };
        let mut v = b.c[u];
        for i in 0..5 {
            v -= b.m[i][u] - b.m[i][u.saturating_sub(s.r[i] as usize)];
        }
        let stam = b.n[u] * s.stam as i64;
        let used = w(level(s.rest)) + stam - b.growth(u, s.rest as usize);
        let full = if s.stam == STAM_MAX && s.rest == 0 && b.has[FRESH][n] { w(FRESH) + stam - b.growth(u, u) } else { i64::MAX };
        if full < used { (v + full, FRESH) } else { (v + used, level(s.rest)) }
    }

    /// Раньше этого кадра (отсюда) бой не кончить: каждому герою нужны касты в разных кругах.
    fn least(&self, s: &S) -> i32 {
        let left = (self.rot - s.k) as i32;
        let mut out = 0;
        for h in 0..2 {
            let need = left - (s.seen >> h & 1) as i32;
            if need <= 0 {
                continue;
            }
            // сроки `need` самых ранних кастов: оба отката по очереди, что раньше
            let (mut a, mut b) = (s.r[2 * h], s.r[2 * h + 1]);
            let mut at = 0;
            for _ in 0..need {
                at = a.min(b);
                if a <= b { a += CD[2 * h] } else { b += CD[2 * h + 1] }
            }
            out = out.max(at + [27, 11][h]);
        }
        out
    }

    /// Начала боя: состояние, с которого он идёт, и сколько прибавить к границе.
    fn starts(&self) -> Vec<(S, i64)> {
        (0..2).map(|h| (start(h, self.lam), -self.lam)).collect()
    }
}

/// Что делает ждущий и куда попадает.
fn held(n: usize) -> (A, usize) {
    match ctx_of(n) {
        (h, HoldDash) => (Dash, node(h, Dashed)),
        (h, HoldCharge(w)) => (Charge, node(h, Charged(w))),
        _ => unreachable!(),
    }
}

/// Уровень паузы после действия.
fn after(a: A, h: usize, l: usize) -> usize {
    match a {
        Charge => level(90),
        Dash => level([110, 109][h]),
        _ => l,
    }
}
fn pay(m: &[i64], i: usize, u: usize) -> i64 {
    m[u] - m[u.saturating_sub(CD[i] as usize)]
}

/// Найденный бой: длина, урон, действия и их кадры, ожидание перед концом программы.
#[derive(Clone)]
struct Found {
    t: i32,
    d: i64,
    plan: Vec<(usize, A)>,
    at: Vec<i32>,
    /// Ожидания перед действиями.
    extra: Vec<i32>,
    end: i32,
}

struct Tally {
    kept: usize,
    cut: usize,
    beaten: usize,
    widest: usize,
    /// Последний кадр, где было живое состояние.
    last: usize,
    /// Пучок что-то отбросил: ответ не доказан.
    lossy: bool,
}

/// Перебор боёв от `m.from` до `b.horizon` кадров: состояние живёт, пока граница хотя бы для одной длины боя
/// обещает больше `floor` и нет другого не хуже. `beam` — сколько состояний оставить на кадр (0 — все).
fn search(m: &Model, b: &Bound, floor: i64, beam: usize, secs: f64) -> (Option<Found>, Tally) {
    // для проверки самих правил: `compare` — сливать только одинаковые состояния, `bound` — без границы
    let off = |x: &str| std::env::var("PROVE_OFF").is_ok_and(|v| v == x);
    let (compare, bounded) = (!off("compare"), !off("bound"));
    let beats = |a: &S, b: &S| if compare { m.beats(a, b) } else { a.g >= b.g && (a.r, a.stam, a.rest) == (b.r, b.stam, b.rest) };
    let clock = Instant::now();
    let mut arena: Vec<(S, u32, A, (u16, u16))> = vec![];
    let (from, len) = (m.from, b.horizon);
    let mut due: Vec<Vec<u32>> = vec![vec![]; len + 1];
    let mut tally = Tally { kept: 0, cut: 0, beaten: 0, widest: 0, last: 0, lossy: false };
    let mut best: Option<(i64, u32, End)> = None;
    let mut floor = floor;
    for h in 0..2 {
        arena.push((start(h, m.lam), u32::MAX, Walk, (from as u16, len as u16)));
        due[0].push(arena.len() as u32 - 1);
    }
    // кадр 1 боя — это ноль: осталось `длина − (t − 1)`
    // длины, которые ещё живы, и лучшее обещание
    let bound = |s: &S, r: (u16, u16), floor: i64| -> Option<(i64, (u16, u16))> {
        let t = s.t as usize - 1;
        let lo = (r.0 as usize).max(t + m.least(s) as usize);
        if !bounded {
            return (lo <= r.1 as usize).then_some((s.g, r));
        }
        let mut out: Option<(i64, (u16, u16))> = None;
        for x in lo..=r.1 as usize {
            let v = m.upper(b, s, x - t) + s.g;
            if v > floor {
                let o = out.get_or_insert((v, (x as u16, x as u16)));
                o.0 = o.0.max(v);
                o.1.1 = x as u16;
            }
        }
        out
    };
    let mut fronts: HashMap<(usize, Ctx, u8, u8), Vec<S>> = HashMap::new();
    let mut t = 0;
    let mut frame = usize::MAX;
    let mut shown = 5.0;
    while t <= len {
        // из свободного узла действие начинается на этом же кадре, поэтому кадр проходится, пока не опустеет
        let mut ids = std::mem::take(&mut due[t]);
        if ids.is_empty() {
            t += 1;
            continue;
        }
        if beam > 0 && frame != t {
            // пучку хватает сравнения внутри кадра
            fronts.clear();
        }
        frame = t;
        if clock.elapsed().as_secs_f64() > shown {
            shown += 10.0;
            println!("    кадр {t}: состояний {}, на кадр до {}, отсечено {} и {}, {:.0} с", tally.kept, tally.widest, tally.cut, tally.beaten, clock.elapsed().as_secs_f64());
            if clock.elapsed().as_secs_f64() > secs {
                tally.lossy = true;
                break;
            }
        }
        // граница, потом сравнение с тем, что уже есть, — параллельно; между собой — по порядку
        let mut v: Vec<(i64, u32, (u16, u16), bool)> = ids
            .par_iter()
            .with_min_len(64)
            .filter_map(|&i| {
                let (s, _, _, r) = &arena[i as usize];
                let (x, r) = bound(s, *r, floor)?;
                Some((x, i, r, fronts.get(&s.key()).is_some_and(|f| f.iter().any(|a| beats(a, s)))))
            })
            .collect();
        tally.cut += ids.len() - v.len();
        let all = v.len();
        v.retain(|x| !x.3);
        tally.beaten += all - v.len();
        // сначала обещающие: они и отсекают остальных
        v.par_sort_unstable_by_key(|x| (-x.0, x.1));
        ids.clear();
        let mut fresh: HashMap<(usize, Ctx, u8, u8), Vec<S>> = HashMap::new();
        for (_, i, r, _) in v {
            arena[i as usize].3 = r;
            let s = arena[i as usize].0;
            let f = fresh.entry(s.key()).or_default();
            if f.iter().any(|a| beats(a, &s)) {
                tally.beaten += 1;
                continue;
            }
            f.push(s);
            ids.push(i);
            if beam > 0 && ids.len() >= beam {
                tally.lossy = true;
                break;
            }
        }
        for (k, new) in fresh {
            if !compare {
                // одинаковые бывают и в разных кадрах, но хранить все незачем
                continue;
            }
            let f = fronts.entry(k).or_default();
            if f.len() * new.len() > 4096 {
                let keep: Vec<bool> = f.par_iter().with_min_len(256).map(|a| !new.iter().any(|s| m.beats(s, a))).collect();
                let mut k = keep.iter();
                f.retain(|_| *k.next().unwrap());
            } else {
                f.retain(|a| !new.iter().any(|s| m.beats(s, a)));
            }
            f.extend(new);
        }
        tally.kept += ids.len();
        if !ids.is_empty() {
            tally.last = t;
        }
        tally.widest = tally.widest.max(ids.len());
        for i in ids {
            let (s, _, _, r) = arena[i as usize];
            if let Some(e) = m.finish(&s) {
                if e.g > floor {
                    floor = e.g;
                    best = Some((e.g, i, e));
                }
            }
            m.moves(&s, |n, a| {
                let at = n.t as usize - 1;
                if at <= len {
                    arena.push((n, i, a, r));
                    due[at].push(arena.len() as u32 - 1);
                }
            });
        }
    }
    let found = best.map(|(_, id, e)| {
        let mut line = vec![id];
        while arena[*line.last().unwrap() as usize].1 != u32::MAX {
            line.push(arena[*line.last().unwrap() as usize].1);
        }
        line.reverse();
        let (mut plan, mut at, mut extra) = (vec![], vec![], vec![]);
        // последнее положение перед ожиданием: от него считается, на сколько опоздали
        let mut from = arena[line[0] as usize].0;
        for x in line.windows(2) {
            let (s, n, a) = (arena[x[0] as usize].0, arena[x[1] as usize].0, arena[x[1] as usize].2);
            if matches!(a, Hold | Wait) {
                continue;
            }
            let (_, t) = m.step(&from, a).expect("replay");
            let late = if matches!(a, Charge | Dash) { s.t - t } else { 0 };
            plan.push((s.h, a));
            at.push(t + late);
            // программа ждёт с того кадра, когда может поставить следующее действие
            extra.push(if late > 0 { t + late - from.t - can_end(from.h, from.ctx) } else { 0 });
            from = n;
        }
        let s = from;
        Found { t: e.t, d: e.d, plan, at, extra, end: e.none - can_end(s.h, s.ctx) }
    });
    (found, tally)
}

/// Программа плана: каждая строка — выход. Ждать готовности умеет сам бой, но не дольше 10 с, поэтому перед
/// долгим ожиданием стоит `wait`. `at` — кадры начала действий по модели.
fn program(head: &str, plan: &[(usize, A)], at: &[i32], extra: &[i32], wait: i32) -> String {
    let mut out = String::new();
    // кто сейчас в незаконченной команде
    let mut open: Option<usize> = None;
    let mut prev = 1;
    for (i, (&(h, a), &t)) in plan.iter().zip(at).enumerate() {
        if let Some(&w) = extra.get(i).filter(|&&w| w > 0) {
            out += if open.take().is_some() { "; " } else { "" };
            out += &format!("wait({w}); ");
        } else if t - prev > 400 {
            out += if open.take().is_some() { "; " } else { "" };
            out += &format!("wait({}); ", t - prev - 200);
        }
        prev = t;
        if a == Swap {
            out += if open.take().is_some() { ";\n" } else { "\n" };
            out += &format!("{} swap; ", NAMES[1 - h]);
            continue;
        }
        let what = format!("{a:?}").to_lowercase();
        out += &if open == Some(h) { format!(", {what}") } else { format!("{} {what}", NAMES[h]) };
        open = Some(h);
    }
    out += if open.is_some() { ";\n" } else { "\n" };
    if wait > 0 {
        out += &format!("wait({wait});\n");
    }
    format!("{head}active {};\n{out}", NAMES[plan[0].0])
}

fn play(m: &Measure, src: &str) -> (i32, f64, usize) {
    let mut f = m.fight(src).expect("fight");
    m.play(&mut f).expect("play");
    let (t, d) = f.sim.result();
    (t, d, f.sim.dropped as usize)
}

/// Урон каждого вида — из боя, где каждое действие сыграно.
fn damage(m: &Measure, head: &str) -> Dmg {
    let src = format!(
        "{head}active prune;\nprune attack:3, walk, attack, charge, skill, burst; sucrose attack:4, charge, skill, burst; wait(1200);\n"
    );
    let mut f = m.fight(&src).expect("fight");
    f.sim.attach_trace();
    m.play(&mut f).expect("play");
    let mut v: HashMap<(String, String), f64> = HashMap::new();
    for l in &f.sim.trace.take().expect("trace").lines {
        let x: serde_json::Value = serde_json::from_str(l).expect("json");
        if x["ev"] != "damage" {
            continue;
        }
        let d = f64::from_bits(u64::from_str_radix(x["dmg"].as_str().unwrap(), 16).unwrap());
        let k = (x["char"].as_str().unwrap().to_string(), x["abil"].as_str().unwrap().to_string());
        let old = v.insert(k.clone(), d);
        assert!(old.is_none_or(|o| o == d), "{k:?}: damage is not constant");
    }
    let mut get = |h: usize, a: &str| {
        let i = v.keys().find(|k| k.0 == NAMES[h] && k.1.contains(a)).unwrap_or_else(|| panic!("no {a}: {v:?}")).clone();
        (v.remove(&i).unwrap() * SCALE).ceil() as i64
    };
    let hit = [[get(0, "Normal 0"), get(0, "Normal 1"), get(0, "Normal 2"), 0], [get(1, "Normal 0"), get(1, "Normal 1"), get(1, "Normal 2"), get(1, "Normal 3")]];
    let d = Dmg { hit, charge: [get(0, "Charge"), get(1, "Charge")], skill: [get(0, "Ring-A"), get(1, "Astable")], burst: get(0, "The Bell"), bell: get(0, "Witchlure"), tornado: get(1, "Forbidden") };
    assert!(v.is_empty(), "unknown damage: {v:?}");
    d
}

fn main() {
    ananke::init_threads();
    let (mut files, mut out, mut rot, mut lam, mut test) = (vec![], None::<String>, 6u8, 4000.0f64, 0u64);
    let mut horizon = 3600usize;
    let mut secs = 60.0f64;
    let mut from = 1usize;
    let mut beam = 300usize;
    let mut limit = 60.0f64;
    let mut find = false;
    let mut flat = usize::MAX;
    let mut keep: Option<String> = None;
    let mut known: Option<String> = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut val = || args.next().unwrap_or_else(|| panic!("{a} needs a value"));
        match a.as_str() {
            "-o" => out = Some(val()),
            "-rot" => rot = val().parse().expect("-rot"),
            "-lambda" => lam = val().parse().expect("-lambda"),
            "-test" => test = val().parse().expect("-test"),
            "-prices" => keep = Some(val()),
            "-known" => known = Some(val()),
            "-flat" => flat = val().parse().expect("-flat"),
            "-find" => find = true,
            "-limit" => limit = val().parse().expect("-limit"),
            "-beam" => beam = val().parse().expect("-beam"),
            "-from" => from = val().parse().expect("-from"),
            "-s" => secs = val().parse().expect("-s"),
            "-horizon" => horizon = val().parse().expect("-horizon"),
            _ => files.push(a),
        }
    }
    let src = std::fs::read_to_string(&files[0]).expect("read config");
    let head: String = src.lines().take_while(|l| !l.starts_with("active")).map(|l| format!("{l}\n")).collect();
    let d = damage(&Measure::new(30000, 0), &head);
    println!("урон: {:?}", d);
    if test > 0 {
        check(&head, &d, rot, test);
        return;
    }
    let net = Net::new();
    let measure = Measure::new(30000, rot as u32);
    let mut best: Option<Found> = None;
    let mut lam = (lam / 60.0 * SCALE).ceil() as i64;
    let ready = keep.as_ref().and_then(|p| Steps::load(p, horizon));
    let mut prices = ready.unwrap_or_else(|| Steps::new([5.0, 14.0, 3.8, 6.0, 0.0], 2.2, horizon, horizon, horizon));
    prices.flat = flat;
    let whole = Instant::now();
    // сначала λ: пучком, пока растёт
    while known.is_none() {
        let model = Model { d: d.clone(), lam, rot, from };
        let (p, v, next) = tune(&model, &net, prices.clone(), horizon, secs / 4.0);
        let b = model.bound(&net, &p, horizon);
        let (f, _) = search(&model, &b, i64::MIN / 8, beam, 30.0);
        prices = next;
        if let Some(p) = keep.as_ref().filter(|_| secs > 0.0) {
            prices.save(p);
        }
        let Some(f) = f else { println!("λ {:.2}: граница {v:.0}, пучок ничего не нашёл", lam as f64 * 60.0 / SCALE); break };
        println!("λ {:.2}: граница {v:.0}; найдено {:.3} DPS, {} кадров; {:.0} с", lam as f64 * 60.0 / SCALE, f.d as f64 / SCALE * 60.0 / f.t as f64, f.t, whole.elapsed().as_secs_f64());
        if best.as_ref().is_some_and(|x| f.d as i128 * x.t as i128 <= x.d as i128 * f.t as i128) {
            break;
        }
        lam = (f.d + f.t as i64 - 1) / f.t as i64;
        best = Some(f);
    }
    if let Some(k) = &known {
        // λ — DPS готовой ротации: её урон и длина в симуляторе, урон вверх
        let (t, x, _) = play(&measure, &std::fs::read_to_string(k).expect("read -known"));
        best = Some(Found { t, d: (x * SCALE).ceil() as i64, plan: vec![], at: vec![], extra: vec![], end: 0 });
    }
    let Some(mut f) = best else { return };
    if find {
        let text = program(&head, &f.plan, &f.at, &f.extra, f.end);
        let (t, dmg, _) = play(&measure, &text);
        println!("найдено в бою: {t} кадров, {:.4} DPS", dmg * 60.0 / t as f64);
        std::fs::write(out.expect("-o"), text).expect("write");
        return;
    }
    // потом доказательство: выше нуля при этой λ нет ничего
    loop {
        lam = (f.d + f.t as i64 - 1) / f.t as i64;
        let model = Model { d: d.clone(), lam, rot, from };
        // без подбора — проверка готовых цен
        let (p, v, next) = if secs > 0.0 {
            tune(&model, &net, prices.clone(), horizon, secs)
        } else {
            let p = prices.whole(horizon);
            let b = model.bound(&net, &p, horizon);
            let tops = model.starts().into_iter().flat_map(|(s, x)| (from..=horizon).map(move |u| (s, x, u)));
            let v = tops.map(|(s, x, u)| model.upper(&b, &s, u) + x).max().unwrap() as f64 / SCALE;
            (p, v, prices.clone())
        };
        prices = next;
        if let Some(p) = keep.as_ref().filter(|_| secs > 0.0) {
            prices.save(p);
        }
        let b = model.bound(&net, &p, horizon);
        println!("доказательство при λ {:.4}: граница {v:.1}, это {:.2} % урона", lam as f64 * 60.0 / SCALE, v / (f.d as f64 / SCALE) * 100.0);
        let fade = if flat < horizon { b.fades(&net, flat) } else { None };
        let clock = Instant::now();
        let (g, c) = search(&model, &b, 0, 0, limit);
        println!("перебор{}: состояний {}, на кадр до {}, отсечено границей {}, другими {}, {:.1} с", if c.lossy { " НЕ ПОЛНЫЙ" } else { "" }, c.kept, c.widest, c.cut, c.beaten, clock.elapsed().as_secs_f64());
        if flat < horizon {
            // живое в бое длиннее `horizon` живо и в бое на STEP короче, пока осталось не меньше `u` кадров
            let safe = fade.is_some_and(|u| c.last + u + STEP <= horizon);
            println!("  длиннее {horizon}: граница не растёт с кадра {fade:?} от конца, перебор кончился на кадре {}: {}", c.last, if safe && !c.lossy && g.is_none() { "ДОКАЗАНО для любой длины" } else { "не доказано" });
        }
        match g {
            Some(g) => {
                println!("  нашлось лучше: {:.4} DPS", g.d as f64 / SCALE * 60.0 / g.t as f64);
                f = g;
                if let Some(o) = &out {
                    std::fs::write(o, program(&head, &f.plan, &f.at, &f.extra, f.end)).expect("write");
                }
            }
            None => {
                println!("{}: {:.4} DPS, {} кадров", if c.lossy { "не доказано" } else { "ДОКАЗАНО для боёв этой длины" }, f.d as f64 / SCALE * 60.0 / f.t as f64, f.t);
                break;
            }
        }
    }
    if f.plan.is_empty() {
        return;
    }
    let text = program(&head, &f.plan, &f.at, &f.extra, f.end);
    let (t, dmg, dropped) = play(&measure, &text);
    println!("в бою {t} кадров, {dmg:.1}, {:.4} DPS, пропущено {dropped}; всего {:.0} с", dmg * 60.0 / t as f64, whole.elapsed().as_secs_f64());
    if let Some(o) = &out {
        std::fs::write(o, text).expect("write");
    }
}

/// Цены отрезками: откатов — по `bin` кадров, выносливости — её прирост по `wide`.
#[derive(Clone)]
struct Steps {
    bin: usize,
    wide: usize,
    /// Дальше этого кадра от конца цены одни и те же.
    flat: usize,
    mu: Vec<Vec<f64>>,
    nu: Vec<f64>,
}

impl Steps {
    /// Строка на откат и строка на выносливость; первая — длины отрезков.
    fn save(&self, path: &str) {
        let line = |v: &Vec<f64>| v.iter().map(|x| format!("{x:.6}")).collect::<Vec<_>>().join(" ") + "\n";
        let body: String = self.mu.iter().chain([&self.nu]).map(line).collect();
        std::fs::write(path, format!("{} {}\n{body}", self.bin, self.wide)).expect("write prices");
    }
    /// Цены другого боя: дальше его длины — как на последних отрезках.
    fn load(path: &str, horizon: usize) -> Option<Steps> {
        let text = std::fs::read_to_string(path).ok()?;
        let v: Vec<Vec<f64>> = text.lines().map(|l| l.split(' ').map(|x| x.parse().expect("price")).collect()).collect();
        let (bin, wide) = (v[0][0] as usize, v[0][1] as usize);
        let fit = |v: &Vec<f64>, n: usize, last: f64| -> Vec<f64> { (0..n).map(|k| v.get(k).copied().unwrap_or(last)).collect() };
        let mean = |v: &Vec<f64>| { let k = v.len() / 2; v[k..].iter().sum::<f64>() / (v.len() - k) as f64 };
        let mu = v[1..6].iter().map(|x| fit(x, horizon / bin + 1, mean(x))).collect();
        Some(Steps { bin, wide, flat: usize::MAX, mu, nu: fit(&v[6], horizon / wide + 1, 0.0) })
    }
    fn new(mu: [f64; 5], n: f64, bin: usize, wide: usize, horizon: usize) -> Steps {
        let nu = (0..horizon / wide + 1).map(|k| if k == 0 { n } else { 0.0 }).collect();
        Steps { bin, wide, flat: usize::MAX, mu: mu.map(|x| vec![x; horizon / bin + 1]).to_vec(), nu }
    }
    /// Те же цены мельче.
    fn split(&self, bin: usize, wide: usize, horizon: usize) -> Steps {
        let mu = self.mu.iter().map(|v| (0..horizon / bin + 1).map(|k| v[k * bin / self.bin]).collect()).collect();
        let nu = (0..horizon / wide + 1).map(|k| if (k * wide).is_multiple_of(self.wide) { self.nu[k * wide / self.wide] } else { 0.0 }).collect();
        Steps { bin, wide, flat: self.flat, mu, nu }
    }
    fn whole(&self, horizon: usize) -> Prices {
        let mut s = 0.0;
        let steps: Vec<f64> = self.nu.iter().map(|x| { s += x; s }).collect();
        Prices {
            mu: std::array::from_fn(|i| (0..=horizon).map(|u| (self.mu[i][u.min(self.flat) / self.bin] * SCALE) as i64).collect()),
            n: (0..=horizon).map(|u| (steps[u.min(self.flat) / self.wide] * SCALE) as i64).collect(),
        }
    }
}

/// Запас откатов и выносливости на пути: по кадрам от конца; минус — нарушение.
fn slack(path: &[(A, usize, usize)], len: usize) -> ([Vec<f64>; 5], Vec<f64>) {
    let mut g: [Vec<f64>; 5] = std::array::from_fn(|_| vec![1.0; len + 1]);
    let mut used = vec![0.0f64; len + 1];
    let mut last: Option<usize> = None;
    let grow = |used: &mut Vec<f64>, from: usize, to: usize| (from..=to).for_each(|u| used[u] -= REGEN as f64);
    for &(a, h, at) in path {
        let i = match a {
            Skill => 2 * h,
            Burst => 2 * h + 1,
            Swap => 4,
            Charge | Dash => {
                let (cost, at) = if a == Charge { (CHARGE, at) } else { (DASH, at.saturating_sub([20, 19][h])) };
                used[at] += cost as f64;
                // рост между тратами: без первых 90 кадров
                if let Some(l) = last {
                    grow(&mut used, at + 1, l.saturating_sub(90));
                }
                last = Some(at);
                continue;
            }
            _ => continue,
        };
        (at.saturating_sub(CD[i] as usize) + 1..=at).for_each(|u| g[i][u] -= 1.0);
    }
    if let Some(l) = last {
        grow(&mut used, 1, l.saturating_sub(90));
    }
    let mut left = STAM_MAX as f64;
    let mut stam = vec![0.0; len + 1];
    for u in (0..=len).rev() {
        left -= used[u];
        stam[u] = left;
    }
    (g, stam)
}

/// Проверка длинных боёв (`fades`): шаг и окно. Самый дальний ход — 112 кадров, рост выносливости — за 110.
const STEP: usize = 240;
const WINDOW: usize = 260;

/// Плоскость под границей: путь стоит `c + s·x` при ценах `x`.
struct Cut {
    c: f64,
    s: Vec<f64>,
    idle: u32,
}

/// Единица приростов цены выносливости относительно цен откатов.
const STAM_UNIT: f64 = 12.0;

impl Steps {
    fn flat(&self) -> Vec<f64> {
        self.mu.iter().flatten().copied().chain(self.nu.iter().map(|x| x * STAM_UNIT)).collect()
    }
    fn set(&mut self, x: &[f64]) {
        let bins = self.mu[0].len();
        for (i, v) in self.mu.iter_mut().enumerate() {
            v.copy_from_slice(&x[i * bins..(i + 1) * bins]);
        }
        self.nu.iter_mut().zip(&x[5 * bins..]).for_each(|(a, b)| *a = b / STAM_UNIT);
    }
    /// Запасы пути по отрезкам — наклон плоскости.
    fn slope(&self, g: &[Vec<f64>; 5], stam: &[f64]) -> Vec<f64> {
        let bins = self.mu[0].len();
        let mut s = vec![0.0; 5 * bins + self.nu.len()];
        for i in 0..5 {
            (1..g[i].len()).for_each(|u| s[i * bins + u.min(self.flat) / self.bin] += g[i][u]);
        }
        for k in (0..self.nu.len()).filter(|k| k * self.wide <= self.flat) {
            s[5 * bins + k] = stam.get(k * self.wide).copied().unwrap_or(0.0) / STAM_UNIT;
        }
        s
    }
}

/// Минимум `max(c + s·x) + |x − x0|²/2t` при `x ≥ 0`: веса плоскостей — шагами Франка — Вульфа попарно.
fn master(cuts: &[Cut], x0: &[f64], t: f64, w: &mut Vec<f64>) -> (Vec<f64>, f64) {
    let n = cuts.len();
    w.resize(n, 0.0);
    let sum: f64 = w.iter().sum();
    if sum <= 0.0 {
        w[n - 1] = 1.0;
    } else {
        w.iter_mut().for_each(|x| *x /= sum);
    }
    let mut dir = vec![0.0; x0.len()];
    for (c, &a) in cuts.iter().zip(w.iter()) {
        if a > 0.0 {
            dir.iter_mut().zip(&c.s).for_each(|(d, s)| *d += a * s);
        }
    }
    let point = |dir: &[f64]| -> Vec<f64> { x0.iter().zip(dir).map(|(x, d)| (x - t * d).max(0.0)).collect() };
    let mut x = point(&dir);
    for _ in 0..4000 {
        let v: Vec<f64> = cuts.iter().map(|c| c.c + c.s.iter().zip(&x).map(|(a, b)| a * b).sum::<f64>()).collect();
        let hi = (0..n).max_by(|&a, &b| v[a].total_cmp(&v[b])).unwrap();
        let lo = (0..n).filter(|&i| w[i] > 0.0).min_by(|&a, &b| v[a].total_cmp(&v[b])).unwrap();
        if v[hi] - v[lo] < 0.5 {
            break;
        }
        // вес с худшей плоскости — на лучшую
        let d: Vec<f64> = cuts[hi].s.iter().zip(&cuts[lo].s).map(|(a, b)| a - b).collect();
        let norm: f64 = d.iter().zip(&x).filter(|p| *p.1 > 0.0).map(|p| p.0 * p.0).sum();
        let a = ((v[hi] - v[lo]) / (t * norm).max(1e-12)).min(w[lo]);
        w[hi] += a;
        w[lo] = if a >= w[lo] { 0.0 } else { w[lo] - a };
        dir.iter_mut().zip(&d).for_each(|(x, d)| *x += a * d);
        x = point(&dir);
    }
    let top = cuts.iter().map(|c| c.c + c.s.iter().zip(&x).map(|(a, b)| a * b).sum::<f64>()).fold(f64::MIN, f64::max);
    (x, top)
}

/// Подбор цен методом пучка: у границы копятся плоскости (пути), новые цены — минимум по ним недалеко от
/// лучших. Сначала цены общие на большие куски боя, потом мельче.
fn tune(m: &Model, net: &Net, start: Steps, horizon: usize, secs: f64) -> (Prices, f64, Steps) {
    let clock = Instant::now();
    let mut best = (f64::INFINITY, start);
    let grids = [(horizon, horizon), (480, 480), (120, 240), (60, 120), (30, 60), (12, 60)];
    let mut turn = 0;
    for (stage, &(bin, wide)) in grids.iter().enumerate() {
        let until = secs * [0.06, 0.15, 0.35, 0.6, 0.8, 1.0][stage];
        best.1 = best.1.split(bin.min(best.1.bin), wide.min(best.1.wide), horizon);
        let mut now = best.1.clone();
        let mut cuts: Vec<Cut> = vec![];
        let mut w = vec![];
        let mut hope = f64::MIN;
        let was = best.0;
        // шаг: наклоны порядка длины отрезка, цены — порядка 10
        let small = 0.02 / bin as f64;
        let mut t = 1.0 / bin as f64;
        let wide_step = 8.0 / bin as f64;
        let mut fails = 0;
        while clock.elapsed().as_secs_f64() < until {
            turn += 1;
            let b = m.bound(net, &now.whole(horizon), horizon);
            // лучшие пути разной длины — по плоскости с каждого
            let mut tops: Vec<(i64, usize, (usize, usize))> = vec![];
            for (s, extra) in m.starts() {
                tops.extend((m.from..=horizon).map(|u| {
                    let (v, l) = m.upper_from(&b, &s, u);
                    (v + extra, u, (l, node(s.h, s.ctx)))
                }));
            }
            tops.sort_by_key(|x| -x.0);
            let v = tops[0].0 as f64 / SCALE;
            let mut lens: Vec<usize> = vec![];
            let x = now.flat();
            for &(g, u, first) in &tops {
                if lens.len() >= 6 || g < NO / 2 || (g as f64 / SCALE) < v - v.abs() * 0.5 - 2000.0 {
                    break;
                }
                if lens.iter().any(|&l| l.abs_diff(u) < (horizon - m.from) / 12) {
                    continue;
                }
                lens.push(u);
                let (g1, stam) = slack(&b.path(m, net, first, u), u);
                let s = now.slope(&g1, &stam);
                let c = g as f64 / SCALE - s.iter().zip(&x).map(|(a, b)| a * b).sum::<f64>();
                cuts.push(Cut { c, s, idle: 0 });
            }
            // удачный шаг — центр сдвигается
            if v < best.0 {
                let good = best.0.is_infinite() || best.0 - v > 0.3 * (best.0 - hope);
                best = (v, now.clone());
                t *= if good { 1.5 } else { 1.0 };
                fails = 0;
            } else {
                fails += 1;
                if fails % 3 == 0 {
                    t = (t * 0.6).max(small);
                }
            }
            let (x, top) = master(&cuts, &best.1.flat(), t, &mut w);
            hope = top;
            now.set(&x);
            for (c, &a) in cuts.iter_mut().zip(&w) {
                c.idle = if a > 0.0 { 0 } else { c.idle + 1 };
            }
            let keep: Vec<bool> = cuts.iter().map(|c| c.idle < 25).collect();
            let mut k = keep.iter();
            w.retain(|_| *k.next().unwrap());
            let mut k = keep.iter();
            cuts.retain(|_| *k.next().unwrap());
            if best.0 - top < 1.0 && (t >= wide_step || fails > 40) {
                break;
            }
            if best.0 - top < 1.0 {
                t *= 2.0;
            }
            if false {
                break;
            }
        }
        if std::env::var("SHOW").is_ok() {
            println!("  отрезки {bin}: граница {:.1} (было {was:.1}), по плоскостям {hope:.1}, шагов {turn}, плоскостей {}, {:.0} с", best.0, cuts.len(), clock.elapsed().as_secs_f64());
        }
    }
    (best.1.whole(horizon), best.0, best.1)
}

/// Правила отсечения на случайных планах: что «не хуже» по [`Model::beats`], повторив чужой план, даёт не
/// меньше; и тот же план без ожиданий не хуже, чем с ними.
fn rules(m: &Model, n: u64, rnd: &mut dyn FnMut(usize) -> usize) {
    let act = |rnd: &mut dyn FnMut(usize) -> usize| [Attack, Attack, Attack, Charge, Charge, Skill, Skill, Burst, Burst, Dash, Jump, Walk, Swap, Swap][rnd(14)];
    let end = |s: &S| m.finish(s).map(|e| e.g);
    let mut pool: HashMap<(usize, Ctx, u8, u8), Vec<S>> = HashMap::new();
    let (mut pairs, mut near, mut bad, mut slow, mut waited, mut worse) = (0, 0, 0, 0, 0, 0);
    for _ in 0..n * 4 {
        // случайное состояние: немного действий от начала
        let mut s = start(rnd(2), m.lam);
        for _ in 0..rnd(30) {
            if let Some((x, _)) = m.step(&s, act(rnd)) {
                s = x;
            }
        }
        let same = pool.entry(s.key()).or_default();
        for a in same.iter() {
            for (a, b) in [(a, &s), (&s, a)] {
                // разница только в счёте: сделать её как раз такой, чтобы правило едва сработало
                let mut a = *a;
                let lag = Model::lag(&a, b);
                a.g = b.g + m.lam * lag as i64;
                assert!(m.beats(&a, b));
                near += 1;
                // `a` ждёт сразу и повторяет план `b`; рывок и заряженная — не раньше, чем у него
                let (mut x, mut y) = (a, *b);
                let (x0, y0) = (x.t + lag, y.t);
                let mut steps = 0;
                while end(&y).is_none() || rnd(4) > 0 {
                    let what = act(rnd);
                    let late = if matches!(what, Charge | Dash) { rnd(30) as i32 } else { 0 };
                    let Some((y1, ty)) = m.step_late(&y, what, late) else { continue };
                    let (_, tx) = m.step(&x, what).expect("the same actions are possible");
                    let late = if matches!(what, Charge | Dash) { (ty - y0 - (tx - x0)).max(0) } else { 0 };
                    let (x1, tx) = m.step_late(&x, what, late).unwrap();
                    slow += (tx - x0 > ty - y0) as usize;
                    (x, y) = (x1, y1);
                    steps += 1;
                    if steps > 300 {
                        break;
                    }
                }
                if let (Some(p), Some(q)) = (end(&x), end(&y)) {
                    pairs += 1;
                    if p < q {
                        bad += 1;
                        if bad <= 3 {
                            println!("правило сравнения неверно на {:.3}: {a:?} и {b:?}", (q - p) as f64 / SCALE);
                        }
                    }
                }
            }
        }
        if same.len() < 40 {
            same.push(s);
        }
        // план с ожиданиями где угодно — и он же, где ждут только рывок и заряженная, до своих прежних кадров
        let (mut x, mut y) = (s, s);
        let mut steps = 0;
        while end(&y).is_none() || rnd(4) > 0 {
            let what = act(rnd);
            let late = if rnd(3) == 0 { rnd(60) as i32 } else { 0 };
            let Some((y1, ty)) = m.step_late(&y, what, late) else { continue };
            let (_, tx) = m.step(&x, what).expect("possible");
            let late = if matches!(what, Charge | Dash) { (ty - tx).max(0) } else { 0 };
            (x, y) = (m.step_late(&x, what, late).unwrap().0, y1);
            steps += 1;
            if steps > 300 {
                break;
            }
        }
        if let (Some(p), Some(q)) = (end(&x), end(&y)) {
            waited += 1;
            worse += (p < q) as usize;
        }
    }
    println!("правило сравнения: пар {near}, доиграно {pairs}, неверно — {bad}, действий позже срока — {slow}; ожидание не перед тратой выносливости помогло в {worse} из {waited}");
}

/// Случайные ротации с ожиданиями. Две проверки:
/// 1. модель против симулятора — кадр каждого действия, конец и урон; модель может быть щедрее (рывок,
///    заряженная после паузы), но не строже;
/// 2. граница при случайных ценах — с любого места боя не меньше того, что бой после него дал.
fn check(head: &str, d: &Dmg, rot: u8, n: u64) {
    const HORIZON: usize = 3000;
    let m = &Measure::new(200000, rot as u32);
    let model = Model { d: d.clone(), lam: (65.0 * SCALE) as i64, rot, from: 1 };
    let net = Net::new();
    let mut seed = 0u64;
    let mut rnd = |k: usize| {
        seed = ananke::sim::data::mix(seed.wrapping_add(0x9E37_79B9_7F4A_7C15));
        (seed % k as u64) as usize
    };
    let mut bounds = vec![];
    for i in 0..4 {
        let mut p = Steps::new([5.0, 14.0, 3.8, 6.0, 1.0], 0.3, 48, 120, HORIZON);
        if i > 0 {
            p.mu.iter_mut().flatten().for_each(|x| *x *= rnd(300) as f64 / 100.0);
            p.nu.iter_mut().for_each(|x| *x = rnd(100) as f64 / 300.0);
        }
        bounds.push(model.bound(&net, &p.whole(HORIZON), HORIZON));
    }
    let (mut bad, mut generous, mut compared, mut same, mut low, mut points) = (0, 0, 0, 0, 0, 0);
    let mut tight = f64::INFINITY;
    for id in 0..n {
        let mut s = start(rnd(2), model.lam);
        let mut plan = vec![];
        let (mut at, mut waits) = (vec![], vec![]);
        let mut states = vec![s];
        // иногда действует, как только можно, иногда ждёт
        let lazy = rnd(3) == 0;
        while model.finish(&s).is_none() || rnd(6) > 0 {
            let b = [Attack, Attack, Attack, Charge, Charge, Skill, Skill, Burst, Burst, Dash, Jump, Walk, Swap, Swap][rnd(14)];
            let w = if lazy && rnd(5) == 0 { rnd(40) as i32 } else { 0 };
            let Some((n, t)) = model.step_late(&s, b, w) else { continue };
            plan.push((s.h, b));
            at.push(t);
            waits.push(w);
            s = n;
            states.push(s);
        }
        let Some(e) = model.finish(&s) else { continue };
        // граница
        if e.t as usize - 1 <= HORIZON {
            for b in &bounds {
                for x in &states {
                    let left = (e.t - x.t) as usize;
                    let v = model.upper(b, x, left);
                    points += 1;
                    let gap = (x.g + v - e.g) as f64 / SCALE;
                    tight = tight.min(gap);
                    if gap < -1e-6 {
                        low += 1;
                        if low <= 5 {
                            println!("{id}: граница ниже боя на {:.3}: {x:?}, осталось {left}", -gap);
                        }
                    }
                }
            }
        }
        if waits.iter().any(|&w| w > 0) {
            continue;
        }
        let first = can_end(s.h, s.ctx);
        let src = program(head, &plan, &at, &[], (e.none - first).max(0));
        let mut f = m.fight(&src).expect("fight");
        f.sim.attach_trace();
        m.play(&mut f).expect("play");
        let (ft, fd) = f.sim.result();
        let lines = f.sim.trace.take().expect("trace").lines;
        let acts = lines.iter().filter_map(|l| {
            let x: serde_json::Value = serde_json::from_str(l).ok()?;
            (x["ev"] == "action").then(|| (x["f"].as_i64().unwrap() as i32, x["action"].as_str().unwrap().to_string()))
        });
        let real: Vec<(i32, String)> = acts.collect();
        let want: Vec<(i32, String)> = at.iter().zip(&plan).map(|(&t, p)| (t, format!("{:?}", p.1).to_lowercase())).collect();
        let diff = (0..want.len().max(real.len())).find(|&i| want.get(i) != real.get(i));
        compared += diff.unwrap_or(want.len());
        if let Some(i) = diff {
            let ok = matches!((want.get(i), real.get(i)), (Some(a), Some(b)) if a.1 == b.1 && a.0 < b.0);
            // щедрость модели: рывок, выносливость с точностью до кадра, замах заряженной после паузы
            let known = matches!(plan[i].1, Dash | Charge) || i > 0 && plan[i - 1].1 == Charge;
            if ok && known {
                generous += 1;
                continue;
            }
        } else if ft >= e.t && fd <= e.d as f64 / SCALE + 0.01 || matches!(plan.last(), Some((_, Jump))) {
            same += (ft == e.t && (fd - e.d as f64 / SCALE).abs() < 0.01) as usize;
            continue;
        }
        bad += 1;
        if bad <= 5 {
            println!("{id}: конец {} и {ft}, урон {:.2} и {fd:.2}; расхождение {diff:?}: {:?} и {:?}", e.t, e.d as f64 / SCALE, diff.and_then(|i| want.get(i)), diff.and_then(|i| real.get(i)));
        }
    }
    rules(&model, n, &mut rnd);
    println!("ротаций {n}: сверено действий {compared}, боёв кадр в кадр {same}, модель щедрее в {generous}, строже — {bad}");
    println!("граница: мест {points}, ниже боя — {low}, ближе всего {tight:.3}");
}
