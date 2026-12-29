//! Доказанная лучшая ротация пары Прюн + Сахароза при бесконечной энергии (docs/proof/proof.md).
//!
//! `prove config.txt [-rot 6] -from a -horizon b [-known ротация.txt | -lambda x] [-prices файл] [-s секунд]
//!  [-flat k] [-beam n] [-limit секунд] [-find] [-o out.txt]` — бои от a до b кадров;
//! `prove config.txt -rot n -test k` — проверка модели, границы и правил на случайных ротациях;
//! `prove config.txt -small k` — перебор против самого себя без правила сравнения, с середины боя.
//!
//! Щедрые задачи — настоящий бой в них не хуже, а сравнивать состояния проще:
//! - `-loose` — баффы Сахарозы после первого каста не кончаются; `-near` — то же, но её собственным ударам на
//!   поле бафф даёт честный срок;
//! - `-easy` — пока герой вынужден ждать, выносливость растёт, а пауза после траты стоит.
//!
//! `-once` — остановиться, если нашлось лучше.
//! - `-known` — доказать, что лучше этой ротации нет; без него λ сначала ищется пучком от `-lambda`.
//! - `-s 0` — цены из файла `-prices` как есть; иначе они подбираются и записываются туда же.
//! - `-flat k` — дальше k кадров от конца цены постоянны: тогда ответ верен и для боёв длиннее b.
//!
//! Целиком — `tools/proof/prove.py`. `PROVE_OFF=bound` — перебор без границы, `SHOW=1` — ход подбора цен.

use std::collections::HashMap;
use std::time::Instant;

use ananke::sim::rotation::Tail;
use pronoia::search::measure::Measure;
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
    /// Ждёт перед навыком или взрывом, от которых зависят баффы.
    HoldCast(bool),
    /// Только в таблице границы: Прюн перед атакой с этим номером.
    HoldHit(u8),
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

/// Урон одного удара. По ступеням атаки от С2 Прюн (0 — нет, дальше 10 %, 15 % … 40 %): сам удар и прибавки
/// от навыка и от взрыва Сахарозы. Они складываются.
#[derive(Clone, Copy, Debug, Default)]
struct V {
    b: [i64; 8],
    e: [i64; 8],
    q: [i64; 8],
}

impl V {
    fn full(&self, i: usize) -> i64 {
        self.b[i] + self.e[i] + self.q[i]
    }
    /// Удар на ступени `i` под навыком и под взрывом или без них.
    fn at(&self, i: usize, e: bool, q: bool) -> i64 {
        self.b[i] + if e { self.e[i] } else { 0 } + if q { self.q[i] } else { 0 }
    }
}

#[derive(Clone, Debug)]
struct Dmg {
    hit: [[V; 4]; 2],
    charge: [V; 2],
    skill: [V; 2],
    burst: V,
    bell: V,
    tornado: V,
}

/// Что дают созвездия и ведьмин круг этой пары.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Kit {
    /// Удары колокола и вихря за взрыв.
    bells: i32,
    drops: i32,
    /// Заряды навыка Сахарозы.
    charges: i32,
    hex: bool,
    c2: bool,
    /// Щедрая задача: баффы Сахарозы на этом герое после первого каста не кончаются. Её лучший бой не хуже
    /// настоящего.
    loose: [bool; 2],
    /// То же, но только для вихрей и летящего навыка Сахарозы: её удары на поле — по честному сроку (с `easy`
    /// он стоит, пока герой вынужден ждать).
    air: bool,
    /// Щедрая задача: пока герой ждёт отката или выносливости, она растёт, а пауза после траты стоит на месте.
    /// Рост за любой отрезок тогда — его время без кадров паузы, которых не больше 90 на трату и которые идут
    /// только в действиях, поэтому ждать нарочно незачем: простой придётся на ближайший откат и даст не меньше.
    easy: bool,
}

impl Kit {
    /// Есть ли у границы цена баффа `i` ([`PAID`]).
    fn priced(&self, i: usize) -> bool {
        if i == 0 { self.c2 } else { self.hex && self.loose == [false; 2] }
    }
    fn buffs(&self) -> bool {
        self.hex || self.c2
    }
}

/// Баффы: на ком и от чего.
const EP: usize = 0;
const QP: usize = 1;
const ES: usize = 2;
const QS: usize = 3;
/// Срок баффа, который не кончается ([`Kit::loose`]).
const FOREVER: i32 = 1 << 20;
const HEX_E: i32 = 900;
const HEX_Q: i32 = 1200;
/// С2 Прюн: от взрыва с кадра 57 и ещё 996 кадров.
const C2_FROM: i32 = 57;
const C2_LEN: i32 = 996;
/// Хитлаг: на сколько удар Прюн продлевает баффы на ней.
const LAG_HIT: i32 = 6;
const LAG_SKILL: i32 = 2;
fn bell_at(k: i32) -> i32 {
    137 + 117 * k
}
fn drop_at(k: i32) -> i32 {
    137 + 113 * k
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
    /// Сколько ещё действуют баффы от навыка и взрыва Сахарозы на каждой и атака от С2 Прюн.
    e: [i32; 4],
    c2: i32,
    /// Через сколько долетят навыки Сахарозы: прошлый и последний (0 — в пути нет).
    fly: [i32; 2],
    /// Был ли уже навык и взрыв Сахарозы и на сколько больше `g` было бы, если бы их баффы не кончались.
    ever: [bool; 2],
    w: i64,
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

/// Откат как ресурс границы: в любом окне `len` кадров — не больше `cap` таких действий.
#[derive(Clone, Copy)]
struct Res {
    a: A,
    h: usize,
    len: usize,
    cap: i64,
}

struct Model {
    kit: Kit,
    res: Vec<Res>,
    /// Сколько самое большее урона от баффа приносят новые удары за окно: по баффам и С2 (`windows`).
    win: Vec<Vec<i64>>,
    /// Сколько самое большее ударов Прюн за окно.
    many: Vec<i32>,
    d: Dmg,
    lam: i64,
    rot: u8,
    /// Самый короткий бой, о котором речь, кадров.
    from: usize,
    /// Начать не с начала боя, а отсюда — для проверок (`small`).
    first: Option<S>,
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
        for e in &mut self.e {
            if *e < FOREVER {
                *e = (*e - t).max(0);
            }
        }
        self.c2 = (self.c2 - t).max(0);
        self.fly = self.fly.map(|x| (x - t).max(0));
        self.g -= lam * t as i64;
        self.t += t;
    }
}

/// Раньше какого кадра после `ctx` действие `b` невозможно; `None` — невозможно вообще.
fn offset(h: usize, ctx: Ctx, b: A) -> Option<i32> {
    let pick = |v: [i32; 8]| Some(v[ALL.iter().position(|x| *x == b).unwrap()]);
    // порядок: атака, заряженная, навык, взрыв, рывок, прыжок, шаг, смена
    match (h, ctx) {
        (_, HoldCharge(_) | HoldDash | HoldCast(_) | HoldHit(_)) => None,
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
        (_, HoldCharge(_) | HoldDash | HoldCast(_) | HoldHit(_)) => i32::MAX,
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

/// Ступень атаки от С2 Прюн по числу колоколов.
fn stage(bells: i32) -> usize {
    1 + bells.min(6) as usize
}

impl Model {
    /// Герой ждёт `t` кадров, потому что иначе нельзя (или там, где перебор пробует ждать).
    fn idle(&self, s: &mut S, t: i32) {
        let (stam, rest, e) = ((s.stam + REGEN * t).min(STAM_MAX), s.rest, s.e);
        s.pass(t, self.lam);
        if self.kit.easy {
            (s.stam, s.rest) = (stam, rest);
            if self.kit.air {
                // срок на Сахарозе тоже стоит: позже кастовать ради него незачем
                (s.e[ES], s.e[QS]) = (e[ES], e[QS]);
            }
        }
    }

    /// Сколько ждать траты `need`, если герой уже свободен.
    fn until(&self, s: &S, need: i32) -> i32 {
        if !self.kit.easy {
            return s.stam_ready(need);
        }
        let have = s.stam + if s.rest > 90 { DASH } else { 0 };
        ((need - have + REGEN - 1) / REGEN).max(0)
    }

    fn new(d: &Dmg, kit: Kit, lam: i64, rot: u8, from: usize) -> Model {
        let one = |a, h, len: i32, cap| Res { a, h, len: len as usize, cap };
        let mut res = vec![one(Skill, PRUNE, CD_PE, 1), one(Burst, PRUNE, CD_PQ, 1), one(Skill, SUCROSE, CD_SE, kit.charges as i64), one(Burst, SUCROSE, CD_SQ, 1), one(Swap, 9, SWAP_CD + SWAP, 1)];
        if kit.charges > 1 {
            // заряды возвращаются по одному, раз в 900 кадров
            res.extend([one(Skill, SUCROSE, CD_SE + 900, 3), one(Skill, SUCROSE, CD_SE + 1800, 4)]);
        }
        let (win, many) = windows(d, &kit);
        Model { kit, res, win, many, d: d.clone(), lam, rot, from, first: None }
    }

    /// Ступень атаки Прюн через `at` кадров.
    fn c2(&self, s: &S, at: i32) -> usize {
        if s.c2 <= at {
            return 0;
        }
        if s.r[PQ] == 0 {
            return 7;
        }
        let age = CD_PQ - s.r[PQ] + at;
        // прежний бафф доживает до кадра 57 нового взрыва
        if age < C2_FROM { 7 } else { stage((0..self.kit.bells).filter(|&k| bell_at(k) <= age).count() as i32) }
    }

    /// Колокола, которые ещё впереди: через сколько кадров и ступень.
    fn bells(&self, s: &S) -> impl Iterator<Item = (i32, usize)> + use<> {
        let age = if s.r[PQ] > 0 { CD_PQ - s.r[PQ] } else { i32::MAX };
        let c2 = self.kit.c2;
        (0..self.kit.bells).filter(move |&k| bell_at(k) > age).map(move |k| (bell_at(k) - age, if c2 { stage(k) } else { 0 }))
    }
    fn drops(&self, s: &S) -> impl Iterator<Item = i32> + use<> {
        let age = if s.r[SQ] > 0 { CD_SQ - s.r[SQ] } else { i32::MAX };
        (0..self.kit.drops).filter(move |&k| drop_at(k) > age).map(move |k| drop_at(k) - age)
    }
    /// Навыки Сахарозы, которые ещё в пути.
    fn thrown(&self, s: &S) -> impl Iterator<Item = i32> + use<> {
        s.fly.into_iter().filter(|x| *x > 0)
    }

    /// Под баффом ли `i` удар без поля через `at` кадров.
    fn lit(&self, s: &S, i: usize, at: i32) -> bool {
        if self.kit.air && i >= ES { s.ever[i % 2] } else { s.e[i] > at }
    }

    /// Бафф `i` теперь действует `new` кадров: удары, которые уже в пути и попали под него, стоят больше.
    fn cover(&self, s: &mut S, i: usize, new: i32) -> i64 {
        let old = s.e[i];
        s.e[i] = new;
        let part = |v: &V, k: usize| if i == EP || i == ES { v.e[k] } else { v.q[k] };
        // под вечный бафф удары в пути попали бы все и сразу
        let first = !s.ever[i % 2];
        let air = self.kit.air && i >= ES;
        let (mut gain, mut whole) = (0, 0);
        let mut put = |at: i32, w: i64| {
            gain += if air { if first { w } else { 0 } } else if old <= at && at < new { w } else { 0 };
            whole += if first { w } else { 0 };
        };
        if i == EP || i == QP {
            self.bells(s).for_each(|x| put(x.0, part(&self.d.bell, x.1)));
        } else {
            self.drops(s).for_each(|x| put(x, part(&self.d.tornado, 0)));
            if i == QS {
                self.thrown(s).for_each(|x| put(x, self.d.skill[SUCROSE].q[0]));
            }
        }
        s.w += whole - gain;
        gain
    }

    /// Урон удара через `at` кадров под баффами героя `h`; сколько добавил бы вечный бафф — в `w`.
    fn worth(&self, s: &mut S, v: &V, k: usize, at: i32, h: usize) -> i64 {
        self.count(s, v, k, (s.e[2 * h] > at, s.e[2 * h + 1] > at))
    }

    fn count(&self, s: &mut S, v: &V, k: usize, (e, q): (bool, bool)) -> i64 {
        s.w += if s.ever[0] && !e { v.e[k] } else { 0 } + if s.ever[1] && !q { v.q[k] } else { 0 };
        v.at(k, e, q)
    }

    /// Удар Прюн через `at` кадров с хитлагом `lag`: урон и продление её баффов.
    fn prune_hit(&self, s: &mut S, v: &V, at: i32, lag: i32) -> i64 {
        let mut gain = self.worth(s, v, self.c2(s, at), at, PRUNE);
        for i in [EP, QP] {
            if lag > 0 && s.e[i] > at && s.e[i] < FOREVER {
                gain += self.cover(s, i, s.e[i] + lag);
            }
        }
        if s.c2 > at {
            s.c2 += lag;
        }
        gain
    }

    fn hit(&self, s: &mut S, v: &V, at: i32) -> i64 {
        if s.h == PRUNE { self.prune_hit(s, v, at, if self.kit.buffs() { LAG_HIT } else { 0 }) } else { self.worth(s, v, 0, at, SUCROSE) }
    }

    /// Каст сейчас: урон, откат, баффы.
    fn cast(&self, n: &mut S, b: A) -> i64 {
        let h = n.h;
        n.seen |= 1 << h;
        let buffs = |n: &mut S, i: usize, len: i32| if self.kit.loose[i / 2] {
            self.cover(n, i, FOREVER)
        } else if self.kit.hex { self.cover(n, i, len) } else { 0 };
        if b == Skill {
            n.ctx = Skilled;
            if h == PRUNE {
                n.r[PE] = CD_PE;
                return self.prune_hit(n, &self.d.skill[PRUNE], 26, if self.kit.buffs() { LAG_SKILL } else { 0 });
            }
            n.r[SE] = if self.kit.charges > 1 { n.r[SE].max(9) + 900 } else { CD_SE };
            let old = buffs(n, EP, HEX_E) + buffs(n, ES, HEX_E);
            n.ever[0] = self.kit.hex;
            n.fly = [n.fly[1], 42];
            return old + self.count(n, &self.d.skill[SUCROSE], 0, (self.lit(n, ES, 42), self.lit(n, QS, 42)));
        }
        n.ctx = Bursted;
        if h == PRUNE {
            let first = self.prune_hit(n, &self.d.burst, 34, 0);
            n.r[PQ] = CD_PQ;
            if self.kit.c2 {
                n.c2 = C2_FROM + C2_LEN;
            }
            let ring: i64 = self.bells(n).map(|(at, k)| self.worth(n, &self.d.bell, k, at, PRUNE)).sum();
            return first + ring;
        }
        let old = buffs(n, QP, HEX_Q) + buffs(n, QS, HEX_Q);
        n.r[SQ] = CD_SQ;
        n.ever[1] = self.kit.hex;
        old + self.drops(n).map(|at| self.count(n, &self.d.tornado, 0, (self.lit(n, ES, at), self.lit(n, QS, at)))).sum::<i64>()
    }

    /// Когда готов каст.
    fn ready(&self, s: &S, b: A) -> i32 {
        let r = s.r[2 * s.h + (b == Burst) as usize];
        if b == Skill && s.h == SUCROSE { (r - 900 * (self.kit.charges - 1)).max(0) } else { r }
    }

    /// Перед этим кастом бывает полезно подождать: его бафф кончится позже, а колокола попадут под чужие.
    fn held_cast(&self, h: usize, b: A) -> bool {
        matches!(b, Skill | Burst) && if h == SUCROSE { self.kit.hex } else { b == Burst && (self.kit.c2 || self.kit.hex) }
    }

    /// Пробует ли перебор ждать перед `b` нарочно: рывок и заряженная ждут выносливость, заряженная Прюн — ещё
    /// колокол, каст — своего часа; под вечными баффами ждать ему нечего.
    fn may_wait(&self, s: &S, b: A) -> bool {
        let endless = self.kit.loose[s.h] || s.h == SUCROSE && self.kit.air && self.kit.easy;
        let on = endless && !(self.kit.c2 && s.h == PRUNE) && s.ever == [true; 2];
        match b {
            Dash => s.stam < STAM_MAX && !self.kit.easy,
            Charge => s.stam < STAM_MAX && !self.kit.easy || self.kit.c2 && s.h == PRUNE,
            _ => self.held_cast(s.h, b) && !on,
        }
    }

    /// Действие `b` как можно раньше.
    fn step(&self, s: &S, b: A) -> Option<(S, i32)> {
        self.step_late(s, b, 0)
    }

    /// Все ходы перебора. Ждать дольше нужного бывает полезно (docs/proof/proof.md): перед рывком и заряженной —
    /// трата останавливает рост выносливости; перед кастом с баффом — он кончится позже; перед ударом Прюн
    /// — ровно до следующего колокола. Кроме последнего, для этого есть положение, где ждут по кадру.
    fn moves(&self, s: &S, mut f: impl FnMut(S, A)) {
        match s.ctx {
            HoldCharge(_) | HoldDash | HoldCast(_) => {
                let b = match s.ctx { HoldDash => Dash, HoldCharge(_) => Charge, HoldCast(b) => if b { Burst } else { Skill }, _ => unreachable!() };
                f(self.spend(s, b), b);
                if self.may_wait(s, b) {
                    let mut n = *s;
                    self.idle(&mut n, 1);
                    f(n, Wait);
                }
            }
            _ => {
                for b in [Attack, Skill, Burst, Jump, Walk, Swap] {
                    if self.held_cast(s.h, b) {
                        continue;
                    }
                    if let Some((n, t)) = self.step(s, b) {
                        f(n, b);
                        // удар Прюн — ровно с колоколом
                        if self.kit.c2 && s.h == PRUNE && matches!(b, Attack | Skill) {
                            let hit = t - s.t + if b == Skill { 26 } else { can_end(PRUNE, n.ctx) };
                            for (at, _) in self.bells(s).filter(|x| x.0 > hit) {
                                f(self.step_late(s, b, at - hit).unwrap().0, b);
                            }
                        }
                    }
                }
                for b in [Charge, Dash, Skill, Burst] {
                    if matches!(b, Skill | Burst) && !self.held_cast(s.h, b) {
                        continue;
                    }
                    let Some(o) = offset(s.h, s.ctx, b) else { continue };
                    let mut n = *s;
                    n.pass(o, self.lam);
                    let (ctx, t) = match b {
                        Dash => (HoldDash, self.until(&n, DASH)),
                        Charge => (HoldCharge(s.h == PRUNE || matches!(s.ctx, Hit(_) | Charged(_))), self.until(&n, CHARGE)),
                        _ => (HoldCast(b == Burst), self.ready(&n, b)),
                    };
                    self.idle(&mut n, t);
                    n.ctx = ctx;
                    f(n, Hold);
                }
            }
        }
    }

    /// Действие из положения ожидания — сейчас.
    fn spend(&self, s: &S, b: A) -> S {
        let mut n = *s;
        let gain = match b {
            Charge => {
                let HoldCharge(w) = s.ctx else { unreachable!() };
                n.ctx = Charged(w);
                n.stam = (n.stam - CHARGE).max(0);
                n.rest = 90;
                self.hit(&mut n, &self.d.charge[s.h], can_end(s.h, Charged(w)))
            }
            Dash => {
                let len = [20, 19][s.h];
                n.ctx = Dashed;
                n.stam = (n.stam_at(len) - DASH).max(0);
                n.rest = len + 90;
                0
            }
            _ => self.cast(&mut n, b),
        };
        n.g += gain;
        n.d += gain;
        n
    }

    /// То же на `late` кадров позже, чем можно.
    fn step_late(&self, s: &S, b: A, late: i32) -> Option<(S, i32)> {
        let mut t = offset(s.h, s.ctx, b)?;
        let h = s.h;
        let mut n = *s;
        n.pass(t, self.lam);
        let wait = match b {
            Skill | Burst => self.ready(&n, b),
            Swap => n.r[SW],
            Dash => self.until(&n, DASH),
            Charge => self.until(&n, CHARGE),
            _ => 0,
        };
        self.idle(&mut n, wait);
        if self.may_wait(&n, b) { self.idle(&mut n, late) } else { n.pass(late, self.lam) }
        t += wait + late;
        let mut gain = 0;
        match b {
            Attack => {
                let i = match s.ctx {
                    Hit(i) if (i as usize) + 1 < [3, 4][h] => i + 1,
                    _ => 0,
                };
                n.ctx = Hit(i);
                gain = self.hit(&mut n, &self.d.hit[h][i as usize], can_end(h, Hit(i)));
            }
            Charge => {
                // замах короче сразу после атаки; после паузы — нет, но модель это прощает
                n.ctx = HoldCharge(h == PRUNE || matches!(s.ctx, Hit(_) | Charged(_)));
                n = self.spend(&n, Charge);
            }
            Dash => n = self.spend(&n, Dash),
            Skill | Burst => gain = self.cast(&mut n, b),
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
        // удар стоит столько, сколько за него уже засчитано
        let prune = |v: &V, at: i32| v.at(self.c2(s, at), s.e[EP] > at, s.e[QP] > at);
        if s.r[PE] > 0 {
            let age = CD_PE - s.r[PE];
            put(age, 26, prune(&self.d.skill[PRUNE], 26 - age), true);
        }
        for at in self.thrown(s) {
            put(0, at, self.d.skill[SUCROSE].at(0, self.lit(s, ES, at), self.lit(s, QS, at)), true);
        }
        if s.r[PQ] > 0 {
            let age = CD_PQ - s.r[PQ];
            // первый удар мог прийтись на прежний бафф: он на ступени 7, пока новый не начался
            put(age, 34, self.d.burst.at(0, s.e[EP] > 34 - age, s.e[QP] > 34 - age), true);
        }
        let first = s.r[PQ] > 0 && CD_PQ - s.r[PQ] < bell_at(0);
        for (i, (at, k)) in self.bells(s).enumerate() {
            put(0, at, self.d.bell.at(k, s.e[EP] > at, s.e[QP] > at), i == 0 && first);
        }
        let first = s.r[SQ] > 0 && CD_SQ - s.r[SQ] < drop_at(0);
        for (i, at) in self.drops(s).enumerate() {
            put(0, at, self.d.tornado.at(0, self.lit(s, ES, at), self.lit(s, QS, at)), i == 0 && first);
        }
        match (s.h, s.ctx) {
            (h, Hit(n)) => {
                let at = can_end(h, s.ctx);
                put(0, at, if h == PRUNE { prune(&self.d.hit[h][n as usize], at) } else { self.d.hit[h][n as usize].at(0, s.e[ES] > at, s.e[QS] > at) }, true)
            }
            (h, Charged(_)) => {
                let at = can_end(h, s.ctx);
                put(0, at, if h == PRUNE { prune(&self.d.charge[h], at) } else { self.d.charge[h].at(0, s.e[ES] > at, s.e[QS] > at) }, true)
            }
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
    fn lag(&self, a: &S, b: &S) -> i32 {
        let mut d = 0;
        for i in 0..5 {
            d = d.max(a.r[i] - b.r[i]);
        }
        // навыки в пути: у `a` каждый долетит не позже, чем у `b`
        for j in 0..2 {
            d = d.max(a.fly[j] - b.fly[j]);
        }
        // недоснятый рывок (`stam_ready`) у `b` — ещё выносливость, на которую он может рассчитывать
        let need = if b.rest > 90 && !(self.kit.easy && a.rest > 90) { (b.stam + DASH).min(STAM_MAX) } else { b.stam };
        // `a` хватит, если запас покрывает и то, что рост у него начнётся позже: через `d` кадров у него
        // `have`, а пауза длиннее на `gap − d`
        let gap = a.rest - b.rest;
        let enough = |d: i32| {
            if self.kit.easy {
                // `a` действует раньше на `d` кадров и простаивает потом; пауза длиннее — столько и недорастёт
                return a.stam + REGEN * d >= need + REGEN * gap.max(0);
            }
            a.stam_at(d) >= need + REGEN * (gap - d).max(0)
        };
        if enough(d) {
            return d;
        }
        // хватит не позже, чем кончится пауза и нарастёт недостача
        let up = |x: i32, y: i32| (x + y - 1).div_euclid(y);
        let short = need - a.stam;
        let far = if self.kit.easy { up(short, REGEN) + gap.max(0) } else if short > 0 { a.rest + up(short, REGEN) } else { gap };
        let (mut no, mut yes) = (d, far.max(d + 1));
        while yes - no > 1 {
            let mid = (yes + no) / 2;
            if enough(mid) { yes = mid } else { no = mid }
        }
        yes
    }

    /// Сколько самое большее может потерять `a`, который ждёт `d` кадров и повторяет план `b`, из-за баффов.
    fn loss(&self, a: &S, b: &S, d: i32) -> i64 {
        if !self.kit.buffs() {
            return 0;
        }
        let mut x = 0;
        // бафф у `a` кончится раньше: новые удары этого окна идут без него, и продлевают его только у `b`
        let late = |i: usize| {
            let wait = if self.kit.air && self.kit.easy && i >= ES { 0 } else { d };
            let y = (b.e[i] - (a.e[i] - wait).max(0)).max(0);
            if i == EP || i == QP { self.stretch(y) } else { y }
        };
        for i in 0..4 {
            if b.e[i] >= FOREVER {
                if a.e[i] < FOREVER {
                    return i64::MAX / 4;
                }
                continue;
            }
            if self.kit.air && i >= ES && b.ever[i % 2] && !a.ever[i % 2] {
                return i64::MAX / 4;
            }
            x += self.win[i][(late(i) as usize).min(self.win[i].len() - 1)];
        }
        x += self.win[4][self.stretch((b.c2 - (a.c2 - d).max(0)).max(0)) as usize];
        // удары, которые уже в пути: по баффам врозь
        let same = d == 0 && a.r[PQ] == b.r[PQ] && a.r[SQ] == b.r[SQ];
        let (bell, drop) = (&self.d.bell, &self.d.tornado);
        for i in 0..4 {
            if a.e[i] >= FOREVER && b.e[i] >= FOREVER || self.kit.air && i >= ES && a.ever[i % 2] && b.ever[i % 2] {
                continue;
            }
            // (через сколько, сколько даёт бафф); у `a` и `b` — по порядку
            let list = |s: &S| -> ([(i32, i64); 8], usize) {
                let mut v = [(0, 0); 8];
                let mut n = 0;
                let mut put = |at: i32, w: i64| {
                    v[n] = (at, w);
                    n += 1;
                };
                match i {
                    EP => self.bells(s).for_each(|(at, k)| put(at, bell.e[k])),
                    QP => self.bells(s).for_each(|(at, k)| put(at, bell.q[k])),
                    ES => self.drops(s).for_each(|at| put(at, drop.e[0])),
                    _ => self.drops(s).for_each(|at| put(at, drop.q[0])),
                }
                (v, n)
            };
            let (va, na) = list(a);
            let (vb, nb) = list(b);
            let (va, vb) = (&va[..na], &vb[..nb]);
            // засчитано уже
            let have = |s: &S, v: &[(i32, i64)]| v.iter().filter(|y| self.lit(s, i, y.0)).map(|y| y.1).sum::<i64>();
            if same {
                // те же самые: под новый бафф попадут одинаково, но засчитанное сверх `b` может пропасть в конце боя
                x += va.iter().filter(|y| self.lit(a, i, y.0) && !self.lit(b, i, y.0)).map(|y| y.1).sum::<i64>();
                continue;
            }
            let all = vb.iter().map(|y| y.1).sum::<i64>();
            let mut most = all;
            let (q, every) = if i == EP || i == QP { (PQ, 117) } else { (SQ, 113) };
            if a.r[q] > 0 && b.r[q] > 0 {
                // удары того же номера у `a` на `early` кадров раньше. Бафф длиннее, чем все удары одного
                // взрыва, поэтому включается при них один раз — и мимо `a` проходят только удары, между
                // которыми он включился; старый бафф кончается раньше — ещё те, что между концами
                let early = b.r[q] - (a.r[q] - d);
                let count = |y: i32| (y.max(0) + every - 1) / every;
                let miss = count(early) + if late(i) > 0 && late(i) < FOREVER && !(self.kit.air && i >= ES) { count(late(i) - early).max(1) } else { 0 };
                most = most.min(miss as i64 * vb.iter().map(|y| y.1).max().unwrap_or(0));
            }
            x += (most - have(b, vb)).max(0) + have(a, va);
        }
        let on = |s: &S, i: usize, at: i32| self.lit(s, i, at);
        // навык Сахарозы в пути ещё может попасть под её взрыв
        for j in 0..2 {
            // тот же бросок, и у `a` прибавка тоже ещё не засчитана, — тогда получат её вместе
            let at = b.fly[j];
            let both = d == 0 && a.fly[j] == at && !on(a, QS, at);
            if at > 0 && !on(b, QS, at) && !both {
                x += self.d.skill[SUCROSE].q[0];
            }
        }
        x
    }

    /// То же состояние, если бы баффы Сахарозы не кончались.
    fn twin(s: &S) -> S {
        let on = |x: bool| if x { FOREVER } else { 0 };
        S { e: [on(s.ever[0]), on(s.ever[1]), on(s.ever[0]), on(s.ever[1])], g: s.g + s.w, ..*s }
    }

    /// Не хуже ли `a`: подождав, сколько нужно, и повторив любой план `b`, оно наберёт не меньше.
    ///
    /// `wait` — `b` получено ожиданием. «`a` подождёт и повторит» тогда не довод: `a` может оказаться родителем
    /// `b`, и ждать стало бы некому. Такое `b` отсекает только то, что не хуже без задержки или строго лучше.
    fn beats(&self, a: &S, b: &S, wait: bool) -> bool {
        // сколько отставания покрывает разница
        let room = a.g - b.g;
        if room < 0 {
            return false;
        }
        let most = (room / self.lam) as i32;
        if (0..5).any(|i| a.r[i] - b.r[i] > most) {
            return false;
        }
        let d = self.lag(a, b);
        d <= most && self.loss(a, b, d) <= room - self.lam * d as i64 - (wait && d > 0) as i64
    }

    /// Сколько самое большее продержится бафф атаки Прюн, которому осталось `x`: её удары его продлевают.
    fn stretch(&self, x: i32) -> i32 {
        let mut y = x;
        loop {
            let z = x + LAG_HIT * self.many[(y as usize).min(self.many.len() - 1)];
            if z <= y {
                return y;
            }
            y = z;
        }
    }
}

/// Сколько урона от баффа могут принести за окно в `x` кадров удары, которых ещё нет: по баффам
/// (навык и взрыв на Прюн, на Сахарозе, атака С2), и сколько ударов Прюн в него помещается. Выносливость не
/// считается, навык и взрыв Прюн — по разу на 900 кадров.
fn windows(d: &Dmg, kit: &Kit) -> (Vec<Vec<i64>>, Vec<i32>) {
    const MOST: usize = 1500;
    const PART: usize = 900;
    let dp = |h: usize, worth: &dyn Fn(Ctx) -> i64| -> Vec<i64> {
        let ctxs: Vec<Ctx> = if h == PRUNE { vec![Free, Hit(0), Hit(1), Hit(2), Charged(true), Skilled, Bursted, Dashed] } else { vec![Free, Hit(0), Hit(1), Hit(2), Hit(3), Charged(false), Charged(true), Dashed] };
        let at = |c: Ctx| match c { Hit(_) | Charged(_) => Some(can_end(h, c)), Skilled => Some(26), Bursted => Some(34), _ => None };
        let flag = |c: Ctx| match c { Skilled => 1, Bursted => 2, _ => 0usize };
        let shift = 60usize;
        // лучшее после действия, которое началось на кадре t
        let mut best = vec![vec![[i64::MIN; 4]; ctxs.len()]; PART + 2 * shift];
        let mut out = vec![0i64; PART + 1];
        for (i, &c) in ctxs.iter().enumerate() {
            if let Some(x) = at(c) {
                best[shift - x as usize][i][flag(c)] = worth(c);
            }
        }
        for t in 0..best.len() {
            for i in 0..ctxs.len() {
                for f in 0..4 {
                    let v = best[t][i][f];
                    if v == i64::MIN {
                        continue;
                    }
                    let land = t as i32 - shift as i32 + at(ctxs[i]).unwrap_or(0);
                    if at(ctxs[i]).is_some() && (land as usize) < PART {
                        out[land as usize + 1] = out[land as usize + 1].max(v);
                    }
                    for b in [Attack, Charge, Skill, Burst, Dash, Jump, Walk] {
                        if h == SUCROSE && matches!(b, Skill | Burst) {
                            continue;
                        }
                        let Some(o) = offset(h, ctxs[i], b) else { continue };
                        let (c, more) = match b {
                            Attack => (Hit(match ctxs[i] { Hit(k) if (k as usize) + 1 < [3, 4][h] => k + 1, _ => 0 }), 0),
                            Charge => (Charged(h == PRUNE || matches!(ctxs[i], Hit(_) | Charged(_))), 0),
                            Skill => (Skilled, 0),
                            Burst => (Bursted, 0),
                            Dash => (Dashed, 0),
                            Jump => (Free, if ctxs[i] == Dashed { [37, 34][h] } else { [29, 31][h] }),
                            _ => (Free, 1),
                        };
                        if flag(c) & f != 0 {
                            continue;
                        }
                        let j = ctxs.iter().position(|x| *x == c).unwrap();
                        let t1 = t + (o + more) as usize;
                        if t1 < best.len() {
                            let x = v + if at(c).is_some() { worth(c) } else { 0 };
                            let y = &mut best[t1][j][f | flag(c)];
                            *y = (*y).max(x);
                        }
                    }
                }
            }
            // нулевые ходы из свободного положения — на этом же кадре
            for f in 0..4 {
                let v = best[t][0][f];
                if v == i64::MIN {
                    continue;
                }
                for (j, &c) in ctxs.iter().enumerate() {
                    let ok = matches!(c, Hit(0) | Skilled | Bursted | Dashed) || c == Charged(false);
                    if ok && flag(c) & f == 0 {
                        let y = &mut best[t][j][f | flag(c)];
                        *y = (*y).max(v + if at(c).is_some() { worth(c) } else { 0 });
                    }
                }
            }
        }
        for x in 1..=PART {
            out[x] = out[x].max(out[x - 1]);
        }
        (0..=MOST).map(|x| (x / PART) as i64 * out[PART] + out[x % PART]).collect()
    };
    let of = |h: usize, c: Ctx| -> V {
        match c { Hit(n) => d.hit[h][n as usize], Charged(_) => d.charge[h], Skilled => d.skill[h], Bursted => d.burst, _ => V::default() }
    };
    let times = |x: usize, every: usize, most: i64| if x == 0 { 0 } else { (((x - 1) / every) as i64 + 1).min(most * ((x / 900) as i64 + 1)) };
    let prune = |part: &dyn Fn(&V) -> i64, bell: i64| -> Vec<i64> {
        let v = dp(PRUNE, &|c| part(&of(PRUNE, c)));
        v.iter().enumerate().map(|(x, y)| y + times(x, 117, kit.bells as i64) * bell).collect()
    };
    // бафф навыка на самом навыке есть всегда
    let sucrose = |part: &dyn Fn(&V) -> i64, skill: i64| -> Vec<i64> {
        let v = dp(SUCROSE, &|c| part(&of(SUCROSE, c)));
        let skills = |x: usize| if x == 0 { 0 } else if x <= 56 { 1 } else { kit.charges as i64 + (x / 900) as i64 };
        let air = if kit.air { 0 } else { 1 };
        v.iter().enumerate().map(|(x, y)| y + air * (times(x, 113, kit.drops as i64) * part(&d.tornado) + skills(x) * skill)).collect()
    };
    let win = vec![
        prune(&|v| v.e[7], d.bell.e[7]),
        prune(&|v| v.q[7], d.bell.q[7]),
        sucrose(&|v| v.e[0], 0),
        sucrose(&|v| v.q[0], d.skill[SUCROSE].q[0]),
        prune(&|v| v.full(7) - v.full(0), 0),
    ];
    let many = dp(PRUNE, &|c| if matches!(c, Hit(_) | Charged(_) | Skilled) { 1 } else { 0 }).into_iter().map(|x| x as i32).collect();
    (win, many)
}

/// Начало боя: первое действие — на первом кадре.
fn start(h: usize, lam: i64) -> S {
    S { h, ctx: Free, k: 0, seen: 0, r: [0; 5], stam: STAM_MAX, rest: 0, e: [0; 4], c2: 0, fly: [0; 2], ever: [false; 2], w: 0, g: -lam, t: 1, d: 0 }
}

// --- граница: цены откатов и выносливости ---

/// Сколько ещё стоит рост выносливости: уровни, на которые пауза округляется вверх. Последний —
/// выносливость ещё ни разу не тратили.
const PAUSE: [i32; 21] = [0, 5, 10, 15, 20, 25, 31, 36, 40, 45, 50, 55, 60, 65, 69, 77, 85, 89, 90, 100, 110];
const LEVELS: usize = PAUSE.len() + 1;
const FRESH: usize = PAUSE.len();
const NODES: usize = 26;
/// Узлы ожидания — с этого.
const HELD: usize = 18;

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
        (_, HoldHit(n)) => 23 + n as usize,
        (_, HoldCast(_)) => unreachable!("a held cast has its own row"),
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
        22 => (1, HoldDash),
        _ => (0, HoldHit(n as u8 - 23)),
    }
}
fn level(p: i32) -> usize {
    PAUSE.iter().position(|&x| x >= p).expect("pause")
}

/// Цены: время считается от конца боя, `u` — сколько кадров осталось.
struct Prices {
    /// Цена кадра каждого отката; последняя — цена восьмой доли атаки от С2, если она есть.
    mu: Vec<Vec<i64>>,
    /// Цена единицы выносливости, не убывает по `u`.
    n: Vec<i64>,
}

/// Таблица границы: сколько можно выиграть из узла, когда осталось `u` кадров, если откаты и выносливость
/// не запрещены, а оплачены.
struct Bound {
    horizon: usize,
    /// Накопленные цены.
    m: Vec<Vec<i64>>,
    /// Цены баффов для удара на кадре ([`PAID`]) и их суммы до кадра, сложенные по сроку действия: С2; навык и
    /// взрыв Сахарозы на Прюн и на поле (продлеваются); они же на ударах самой Сахарозы без поля.
    kp: [Vec<i64>; PAID],
    ks: [Vec<i64>; 5],
    /// Сколько стоит действие, если до конца `u` кадров ([`kind`]).
    worth: Vec<Vec<i64>>,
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
    fn new(kit: &Kit) -> Net {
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
                    if a == Attack && h == PRUNE && kit.c2 {
                        // удар Прюн может ждать колокола
                        let i = match ctx { Hit(i) if i < 2 => i + 1, _ => 0 };
                        return Some(Arc { a: Hold, o: o as usize, to: node(h, HoldHit(i)), wait: 9 });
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
                HoldHit(i) => stack.push((node(h, Hit(i)), p)),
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
                HoldHit(i) => stack.push((l, node(h, Hit(i)))),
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
    /// Плата за откаты, если такое действие за `u` кадров до конца.
    fn pay(&self, m: &Model, a: A, h: usize, u: usize) -> i64 {
        m.res.iter().zip(&self.m).filter(|(r, _)| r.a == a && r.h == h).map(|(r, s)| s[u] - s[u.saturating_sub(r.len)]).sum()
    }

    /// Цена баффа `i` за кадры от `a` до `b` (не считая его) после каста, который был за `u` кадров до конца.
    fn span(&self, i: usize, u: usize, a: i32, b: i32) -> i64 {
        // возраст a..b — это кадры u − a вниз до u − b + 1
        let ks = &self.ks[i];
        let top = (u as i64 - a as i64 + 1).clamp(0, ks.len() as i64 - 1) as usize;
        let low = (u as i64 - b as i64 + 1).clamp(0, ks.len() as i64 - 1) as usize;
        if a < b { ks[top] - ks[low] } else { 0 }
    }

    /// Сколько восьмых долей С2, по их ценам, даёт взрыв Прюн с возраста `from` до `to`, если он был за `u`
    /// кадров до конца (столько могло быть и больше длины боя).
    fn supply(&self, u: usize, from: i32, to: i32) -> i64 {
        // ступень меняется с колоколом
        let edge = |s: i32| if s == 1 { C2_FROM } else { bell_at(s - 2) };
        let sum = |a: i32, b: i32| self.span(0, u, a, b);
        (1..=7).map(|s| (s as i64 + 1) * sum(edge(s).max(from), if s == 7 { to } else { edge(s + 1).min(to) })).sum()
    }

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
            return Some((-self.pay(m, Swap, 9, u), (kk * 4 + seen, u - SWAP as usize, net.fade[SWAP as usize][l], node(1 - h, Free))));
        }
        let ctx = if a == Skill { Skilled } else { Bursted };
        Some((self.worth[kind(h, ctx)][u] - self.pay(m, a, h, u), (blk | 1 << h, u, l, node(h, ctx))))
    }

    /// Атака, заряженная или рывок ровно на кадре `u`.
    fn exec(&self, a: A, to: usize, u: usize, l: usize) -> i64 {
        let (h, ctx) = ctx_of(to);
        let g = if a == Dash { 0 } else { self.worth[kind(h, ctx)][u] };
        if a == Attack {
            return g;
        }
        // когда снимается: у рывка — в его конце
        let (cost, at) = if a == Charge { (CHARGE, u) } else { (DASH, u.saturating_sub([20, 19][h])) };
        // трата внутри прошлого рывка: его 216 ещё не сняты, а меньше нуля запас не бывает — щедро, бесплатно
        let cost = if l != FRESH && PAUSE[l] > 90 { 0 } else { cost };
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
                    if n >= HELD {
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
                            _ => self.exec(x.a, x.to, v, l1) + me.w[w(v, l1, x.to)],
                        });
                    }
                    me.w[w(u, l, n)] = best;
                }
            }
            // ждущий тратит выносливость сейчас или позже. В щедрой задаче за кадр ожидания пауза сдвигается на
            // кадр: этот оплаченный кадр возвращается, а в конце паузы платится ещё один (самый дешёвый из
            // тех, что округление `l` считает одним)
            let shift = |l: usize| -> i64 {
                if !m.kit.easy || l == FRESH || PAUSE[l] == 0 {
                    return 0;
                }
                let end = (PAUSE[l - 1] + 1..=PAUSE[l]).map(|p| if p as usize >= u { 0 } else { self.n[u - p as usize] }).min().unwrap();
                REGEN as i64 * (self.n[u] - end)
            };
            for l in 0..LEVELS {
                for &n in net.used[l].iter().filter(|&&n| n >= HELD) {
                    let (a, to) = held(n);
                    let now = self.exec(a, to, u, l) + me.w[w(u, after(a, ctx_of(n).0, l), to)];
                    let later = if u > 0 { shift(l) + me.w[w(u - 1, l, n)] } else { NO };
                    me.w[w(u, l, n)] = now.max(later);
                }
            }
            for k in 0..6 {
                for l in 0..LEVELS {
                    let x = self.cast(m, net, k, blk, l, u).map_or(NO, |(g, (b2, u2, l2, n2))| {
                        let i = w(u2, l2, n2);
                        g + if b2 == blk { me.w[i] } else { self.blocks[b2].w[i] }
                    });
                    let prev = if u > 0 { shift(l) + me.ready[r(u - 1, k, l)] } else { NO };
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
                            _ => self.exec(x.a, x.to, u, l) + me.w[w(u, l, x.to)],
                        });
                    }
                    me.w[w(u, l, n)] = best;
                }
            }
        }
    }

    /// Кадр (от конца), начиная с которого граница любого положения через `step` кадров не выше; `None` — не
    /// доказано. Дальше `flat` цены постоянны, а через самый долгий откат после него каждая строка таблицы
    /// получается из прошлых одним и тем же действием. Оно монотонно, поэтому если целое окно строк через
    /// `step` кадров не выше себя же, так будет всегда.
    fn fades(&self, m: &Model, net: &Net, flat: usize) -> Option<(usize, usize)> {
        STEPS.iter().find_map(|&step| self.fades_by(m, net, flat, step).map(|u| (u, step)))
    }

    fn fades_by(&self, m: &Model, net: &Net, flat: usize, step: usize) -> Option<usize> {
        let far = m.res.iter().map(|r| r.len).max().unwrap().max((C2_FROM + m.stretch(C2_LEN)) as usize).max(m.stretch(HEX_Q) as usize);
        let first = flat + far + WINDOW;
        let holds = |u: usize| {
            let v = u + step;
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
        let rows: Vec<bool> = (first..=self.horizon.saturating_sub(step)).into_par_iter().map(holds).collect();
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
        // до какого кадра ждут от `u` на уровне `l`: `value` — строка ожидания, `now` — действие сразу
        let wait = |u: usize, value: &dyn Fn(usize) -> i64, now: &dyn Fn(usize) -> i64| (0..=u).rev().find(|&y| now(y) == value(y));
        loop {
            let v = w(blk, u, l, n);
            let (h, ctx) = ctx_of(n);
            if v == 0 && blk + 1 == self.blocks.len() && can_end(h, ctx) <= u as i32 {
                return out;
            }
            if n >= HELD {
                let (a, to) = held(n);
                let l2 = after(a, h, l);
                let at = wait(u, &|y| w(blk, y, l, n), &|y| self.exec(a, to, y, l) + w(blk, y, l2, to)).expect("held");
                out.push((Wait, u - at, u));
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
                        let now = |y: usize| self.cast(m, net, x.wait, blk, l1, y).map_or(NO, |(g, (b2, u2, l2, n2))| g + w(b2, u2, l2, n2));
                        let at = wait(u1, &|y| ready(blk, y, x.wait, l1), &now)?;
                        let (_, (b2, u2, l2, n2)) = self.cast(m, net, x.wait, blk, l1, at)?;
                        out.push((Wait, u1 - at, u1));
                        Some((x.a, at, b2, u2, l2, n2))
                    }
                    Jump | Walk | Hold => (w(blk, u1, l1, x.to) == v).then_some((x.a, u1, blk, u1, l1, x.to)),
                    _ => (self.exec(x.a, x.to, u1, l1) + w(blk, u1, l1, x.to) == v).then_some((x.a, u1, blk, u1, l1, x.to)),
                }
            });
            let Some((a, at, b2, u2, l2, n2)) = next else { panic!("no path: u {u}, block {blk}, level {l}, node {n}, value {v}") };
            out.push((a, h, at));
            (blk, u, l, n) = (b2, u2, l2, n2);
        }
    }
}

impl Model {
    /// Урон действия, если до конца боя `u` кадров. Каждый удар покупает баффы по ценам `kp` своего кадра.
    fn gain(&self, h: usize, ctx: Ctx, u: usize, kp: &[Vec<i64>; PAID]) -> i64 {
        let d = &self.d;
        // удар вида с ценами `e` и `q` на ступени `i`
        let buy = |at: i32, v: &V, i: usize, e: usize, q: usize| -> i64 {
            if at as usize > u {
                return 0;
            }
            let f = u - at as usize;
            v.b[i] + (v.e[i] - if e == 0 { 0 } else { kp[e][f] }).max(0) + (v.q[i] - kp[q][f]).max(0)
        };
        let hit = |at: i32, v: &V| -> i64 {
            let c2 = if self.kit.c2 && h == PRUNE && at as usize <= u { v.full(7) - v.full(0) + 8 - 8 * kp[0][u - at as usize] } else { 0 };
            buy(at, v, 0, 1, 2) + c2.max(0)
        };
        match ctx {
            Hit(i) => hit(can_end(h, ctx), &d.hit[h][i as usize]),
            Charged(_) => hit(can_end(h, ctx), &d.charge[h]),
            Skilled if h == PRUNE => hit(26, &d.skill[h]),
            Skilled => buy(42, &d.skill[h], 0, 0, 7),
            Bursted if h == PRUNE => {
                let ring = |k: i32| buy(bell_at(k), &d.bell, if self.kit.c2 { stage(k) } else { 0 }, 3, 4);
                hit(34, &d.burst) + (0..self.kit.bells).map(ring).sum::<i64>()
            }
            Bursted => (0..self.kit.drops).map(|k| buy(drop_at(k), &d.tornado, 0, 5, 6)).sum(),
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
        let m: Vec<Vec<i64>> = (0..self.res.len()).map(|i| sum(&p.mu[i])).collect();
        let mut paid = p.mu[self.res.len()..].iter().cloned();
        let kp: [Vec<i64>; PAID] = std::array::from_fn(|i| if self.kit.priced(i) { paid.next().expect("buff prices") } else { vec![0; horizon + 1] });
        // сумма цен кадров до `i`, не считая его
        let ks = std::array::from_fn(|k| {
            let mut s = vec![0i64; horizon + 2];
            (0..=horizon).for_each(|i| s[i + 1] = s[i] + (0..PAID).filter(|&x| SUM_OF[x] == k).map(|x| kp[x][i]).sum::<i64>());
            s
        });
        let nn = sum(&p.n);
        let c: Vec<i64> = (0..=horizon).map(|u| -self.lam * u as i64 + self.res.iter().zip(&m).map(|(r, s)| r.cap * s[u]).sum::<i64>() + REGEN as i64 * nn[u]).collect();
        let count = self.rot as usize * 4;
        let blocks = (0..count).map(|_| Block { w: vec![NO; (horizon + 1) * LEVELS * NODES], ready: vec![NO; (horizon + 1) * 6 * LEVELS] }).collect();
        let mut b = Bound { horizon, m, kp, ks, worth: vec![], nn, n: p.n.clone(), c, blocks, has: net.has };
        b.worth = (0..KINDS).map(|k| {
            let (h, ctx) = of_kind(k);
            let (long_e, long_q) = (self.stretch(HEX_E), self.stretch(HEX_Q));
            let give = |u: usize| match (h, ctx) {
                (PRUNE, Bursted) if self.kit.c2 => b.supply(u, C2_FROM, C2_FROM + self.stretch(C2_LEN)),
                (SUCROSE, Skilled) if self.kit.hex => b.span(1, u, 0, long_e) + b.span(3, u, 0, HEX_E),
                (SUCROSE, Bursted) if self.kit.hex => b.span(2, u, 0, long_q) + b.span(4, u, 0, HEX_Q),
                _ => 0,
            };
            (0..=horizon).map(|u| self.gain(h, ctx, u, &b.kp) + give(u)).collect()
        }).collect();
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
        self.reach(b, s).at(b, u)
    }

    /// Граница из состояния: всё, что не зависит от того, сколько осталось до конца.
    fn reach(&self, b: &Bound, s: &S) -> Reach {
        let n = if let HoldCast(_) = s.ctx { NODES } else { node(s.h, s.ctx) };
        let has = |l: usize| n == NODES || b.has[l][n];
        let l = level(s.rest);
        assert!(has(l), "no bound for {s:?}");
        let row = |l: usize| match s.ctx {
            HoldCast(q) => waited(if q { Burst } else { Skill }, s.h).unwrap() * LEVELS + l,
            _ => l * NODES + n,
        };
        let mut r = Reach {
            block: s.k as usize * 4 + s.seen as usize,
            cast: n == NODES,
            level: l,
            row: row(l),
            fresh: (s.stam == STAM_MAX && s.rest == 0 && has(FRESH)).then(|| row(FRESH)),
            stam: s.stam as i64,
            rest: s.rest as usize,
            left: [0; 8],
            fly: Vec::new(),
            spans: Vec::new(),
        };
        for (i, x) in self.res.iter().enumerate() {
            // пока откат идёт, на одно действие в окне меньше
            r.left[i] = match x.a {
                Swap => s.r[SW],
                Skill if x.h == SUCROSE && self.kit.charges > 1 => (s.r[SE] - CD_SE).max(0),
                _ => s.r[2 * x.h + (x.a == Burst) as usize],
            } as usize;
        }
        if self.kit.buffs() {
            // удары в пути: под бафф ещё могут попасть, а за концом боя — пропадут
            for (at, k) in self.bells(s) {
                r.fly.push((at as usize, 3, self.d.bell.e[k], s.e[EP] > at));
                r.fly.push((at as usize, 4, self.d.bell.q[k], s.e[QP] > at));
            }
            for at in self.drops(s) {
                r.fly.push((at as usize, 5, self.d.tornado.e[0], self.lit(s, ES, at)));
                r.fly.push((at as usize, 6, self.d.tornado.q[0], self.lit(s, QS, at)));
            }
            for at in self.thrown(s) {
                r.fly.push((at as usize, 7, self.d.skill[SUCROSE].q[0], self.lit(s, QS, at)));
            }
            // баффы, которые уже действуют
            if self.kit.priced(1) {
                for (i, x) in [(1, self.stretch(s.e[EP].max(s.e[ES]))), (2, self.stretch(s.e[QP].max(s.e[QS]))), (3, s.e[ES]), (4, s.e[QS])] {
                    if x > 0 {
                        r.spans.push((i, 1, 0, 0, x));
                    }
                }
            }
            if s.c2 > 0 {
                let long = self.stretch(s.c2);
                if s.r[PQ] == 0 {
                    r.spans.push((0, 8, 0, 1, long + 1));
                } else {
                    let age = CD_PQ - s.r[PQ];
                    let edge = |x: i32| if x == 1 { C2_FROM } else { bell_at(x - 2) };
                    for x in 1..=7 {
                        let (a, z) = (edge(x).max(age + 1), if x == 7 { age + long + 1 } else { edge(x + 1).min(age + long + 1) });
                        if a < z {
                            r.spans.push((0, x as i64 + 1, age as usize, a, z));
                        }
                    }
                }
            }
        }
        r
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
            // сроки `need` самых ранних кастов: навык и взрыв по очереди, что раньше
            let (mut skill, mut burst) = (s.r[2 * h], s.r[2 * h + 1]);
            let many = if h == SUCROSE { self.kit.charges } else { 1 };
            let mut at = 0;
            for _ in 0..need {
                // `skill` — кадр, когда вернутся все заряды
                let a = (skill - 900 * (many - 1)).max(at);
                if a <= burst.max(at) {
                    at = a;
                    skill = if many > 1 { skill.max(at + 9) + 900 } else { at + [CD_PE, CD_SE][h] };
                } else {
                    at = burst.max(at);
                    burst = at + [CD_PQ, CD_SQ][h];
                }
            }
            out = out.max(at + [27, 11][h]);
        }
        out
    }

    /// Начала боя: состояние, с которого он идёт, и сколько прибавить к границе.
    fn starts(&self) -> Vec<(S, i64)> {
        match self.first {
            Some(s) => vec![(s, s.g)],
            None => (0..2).map(|h| (start(h, self.lam), -self.lam)).collect(),
        }
    }
}

/// Цены баффов у границы. Виды ударов врозь: внутри вида в кадре не больше одного удара, поэтому и бафф на кадре
/// продаётся один раз (проверяет `check`). 0 — восьмая доля С2 на ударах Прюн; дальше бафф навыка и бафф взрыва
/// Сахарозы: 1, 2 — удары героя на поле, 3, 4 — колокола, 5, 6 — вихри, 7 — взрыв на навыке Сахарозы (бафф
/// навыка на нём есть всегда).
const PAID: usize = 8;
/// В какой сумме ([`Bound::ks`]) лежит цена.
const SUM_OF: [usize; PAID] = [0, 1, 2, 1, 2, 3, 4, 4];

/// См. [`Model::reach`].
struct Reach {
    block: usize,
    cast: bool,
    level: usize,
    row: usize,
    fresh: Option<usize>,
    stam: i64,
    rest: usize,
    left: [usize; 8],
    /// Баффы ударов в пути: через сколько удар, какая цена, сколько даёт бафф и засчитан ли он уже.
    fly: Vec<(usize, usize, i64, bool)>,
    /// Баффы: какой, сколько долей, на сколько кадров раньше был каст и возраст от и до.
    spans: Vec<(usize, i64, usize, i32, i32)>,
}

impl Reach {
    fn at(&self, b: &Bound, u: usize) -> (i64, usize) {
        let blk = &b.blocks[self.block];
        let w = |row: usize| if self.cast { blk.ready[u * 6 * LEVELS + row] } else { blk.w[u * LEVELS * NODES + row] };
        let mut v = b.c[u];
        for (m, &x) in b.m.iter().zip(&self.left) {
            v -= m[u] - m[u.saturating_sub(x)];
        }
        for &(at, i, worth, have) in &self.fly {
            // засчитанный бафф больше не покупают: его цена в сумме лишняя
            v += match (at <= u, have) {
                (true, true) => -b.kp[i][u - at],
                (true, false) => (worth - b.kp[i][u - at]).max(0),
                (false, true) => -worth,
                (false, false) => 0,
            };
        }
        for &(i, k, ago, from, to) in &self.spans {
            v += k * b.span(i, u + ago, from, to);
        }
        let stam = b.n[u] * self.stam;
        let used = w(self.row) + stam - b.growth(u, self.rest);
        let full = self.fresh.map_or(i64::MAX, |f| w(f) + stam - b.growth(u, u));
        if full < used { (v + full, FRESH) } else { (v + used, self.level) }
    }
}

/// Что делает ждущий и куда попадает.
fn held(n: usize) -> (A, usize) {
    match ctx_of(n) {
        (h, HoldDash) => (Dash, node(h, Dashed)),
        (h, HoldCharge(w)) => (Charge, node(h, Charged(w))),
        (h, HoldHit(i)) => (Attack, node(h, Hit(i))),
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
/// Действия с уроном — строки `worth`.
const KINDS: usize = 14;
fn kind(h: usize, c: Ctx) -> usize {
    match (h, c) {
        (PRUNE, Hit(n)) => n as usize,
        (PRUNE, Charged(_)) => 3,
        (PRUNE, Skilled) => 4,
        (PRUNE, _) => 5,
        (_, Hit(n)) => 6 + n as usize,
        (_, Charged(w)) => 10 + w as usize,
        (_, Skilled) => 12,
        _ => 13,
    }
}
fn of_kind(k: usize) -> (usize, Ctx) {
    match k {
        0..=2 => (0, Hit(k as u8)),
        3 => (0, Charged(true)),
        4 => (0, Skilled),
        5 => (0, Bursted),
        6..=9 => (1, Hit(k as u8 - 6)),
        10 | 11 => (1, Charged(k == 11)),
        12 => (1, Skilled),
        _ => (1, Bursted),
    }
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

/// Сколько кадров хранить состояния для сравнения: давнее редко отсекает новое.
const RECENT: i32 = 150;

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
    search_as(m, b, floor, beam, secs, &std::env::var("PROVE_OFF").unwrap_or_default())
}

fn search_as(m: &Model, b: &Bound, floor: i64, beam: usize, secs: f64, off: &str) -> (Option<Found>, Tally) {
    // для проверки самих правил: `compare` — сливать только одинаковые состояния, `bound` — без границы
    let off = |x: &str| off == x;
    // намеренно прежняя ошибка: ожидание отсекает и собственный родитель
    let old = off("wait");
    let (compare, bounded) = (!off("compare"), !off("bound"));
    let beats = |a: &S, b: &S, wait: bool| if compare { m.beats(a, b, wait && !old) } else { a.g >= b.g && (a.r, a.stam, a.rest, a.e, a.c2) == (b.r, b.stam, b.rest, b.e, b.c2) };
    let clock = Instant::now();
    let mut arena: Vec<(S, u32, A, (u16, u16))> = vec![];
    let (from, len) = (m.from, b.horizon);
    let mut due: Vec<Vec<u32>> = vec![vec![]; len + 1];
    let mut tally = Tally { kept: 0, cut: 0, beaten: 0, widest: 0, last: 0, lossy: false };
    let mut best: Option<(i64, u32, End)> = None;
    let mut floor = floor;
    for (s, _) in m.starts() {
        arena.push((s, u32::MAX, Walk, (from as u16, len as u16)));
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
        let reach = m.reach(b, s);
        for x in lo..=r.1 as usize {
            let v = reach.at(b, x - t).0 + s.g;
            if v > floor {
                let o = out.get_or_insert((v, (x as u16, x as u16)));
                o.0 = o.0.max(v);
                o.1.1 = x as u16;
            }
        }
        out
    };
    let mut fronts: HashMap<(usize, Ctx, u8, u8), Vec<S>> = HashMap::new();
    // места отброшенных состояний: их большинство, хранить незачем
    let mut free: Vec<u32> = vec![];
    let mut t = 0;
    let mut frame = usize::MAX;
    let mut shown = secs.min(5.0);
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
                let (s, _, act, r) = &arena[i as usize];
                let (x, r) = bound(s, *r, floor)?;
                Some((x, i, r, fronts.get(&s.key()).is_some_and(|f| f.iter().any(|a| beats(a, s, *act == Wait)))))
            })
            .collect();
        tally.cut += ids.len() - v.len();
        let mut next = v.iter().map(|x| x.1).peekable();
        free.extend(ids.iter().filter(|&&i| next.next_if_eq(&i).is_none()));
        let all = v.len();
        v.retain(|x| {
            if x.3 {
                free.push(x.1);
            }
            !x.3
        });
        tally.beaten += all - v.len();
        // сначала обещающие: они и отсекают остальных
        v.par_sort_unstable_by_key(|x| (-x.0, x.1));
        ids.clear();
        let mut fresh: HashMap<(usize, Ctx, u8, u8), Vec<S>> = HashMap::new();
        for (_, i, r, _) in v {
            arena[i as usize].3 = r;
            let (s, wait) = (arena[i as usize].0, arena[i as usize].2 == Wait);
            let f = fresh.entry(s.key()).or_default();
            if f.iter().any(|a| beats(a, &s, wait)) {
                tally.beaten += 1;
                free.push(i);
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
            // давнее состояние редко отсекает новое, а сравнивать с ним долго
            f.retain(|a| a.t + RECENT >= t as i32);
            if f.len() * new.len() > 4096 {
                let keep: Vec<bool> = f.par_iter().with_min_len(256).map(|a| !new.iter().any(|s| m.beats(s, a, false))).collect();
                let mut k = keep.iter();
                f.retain(|_| *k.next().unwrap());
            } else {
                f.retain(|a| !new.iter().any(|s| m.beats(s, a, false)));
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
                    let new = (n, i, a, r);
                    due[at].push(match free.pop() {
                        Some(k) => {
                            arena[k as usize] = new;
                            k
                        }
                        None => {
                            arena.push(new);
                            arena.len() as u32 - 1
                        }
                    });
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
            // начало действия: у прыжка, шага и смены положение — уже после них
            let _ = s;
            let late = if matches!(a, Jump | Walk | Swap) { 0 } else { n.t - t };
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

/// Урон каждого вида и что дают созвездия — из боя, где каждое действие сыграно. Ступени С2 и прибавки
/// ведьминого круга считаются по множителям этих ударов.
fn damage(m: &Measure, head: &str) -> (Dmg, Kit) {
    let src = format!(
        "{head}active prune;\nprune attack:3, walk, attack, charge, skill, burst; sucrose attack:4, charge, skill, burst; wait(1200);\n"
    );
    let mut f = m.fight(&src).expect("fight");
    f.sim.attach_ledger();
    let (cons, hexed): (Vec<i64>, Vec<bool>) = f.sim.chars.iter().map(|c| (c.cons, c.is_hexerei)).unzip();
    assert_eq!(f.sim.chars.iter().map(|c| c.key.as_str()).collect::<Vec<_>>(), NAMES);
    assert!(cons[SUCROSE] < 4, "sucrose c4 is random");
    let kit = Kit { bells: if cons[PRUNE] >= 6 { 8 } else { 6 }, drops: if cons[SUCROSE] >= 2 { 4 } else { 3 }, charges: if cons[SUCROSE] >= 1 { 2 } else { 1 }, hex: hexed[0] && hexed[1], c2: cons[PRUNE] >= 2, loose: [false; 2], air: false, easy: false };
    m.play(&mut f).expect("play");
    let mut v: HashMap<(usize, String), V> = HashMap::new();
    for l in &f.sim.trace.take().expect("trace").lines {
        let x: serde_json::Value = serde_json::from_str(l).expect("json");
        if x["ev"] != "hit" {
            continue;
        }
        let n = |k: &str| x[k].as_f64().unwrap_or(0.0);
        let part = |k: &str, s: &str| x["parts"][k][s].as_f64().unwrap_or(0.0);
        let h = NAMES.iter().position(|c| x["char"] == *c).expect("character");
        // без баффов: атака без С2, урон без прибавок круга
        let bonus = 1.0 + n("dmgp") + n("elep");
        let bare = bonus - part("sucrose-hexerei-skill", "dmgp") - part("sucrose-hexerei-burst", "dmgp");
        let atkp = n("atkp") - part("prune-c2", "atkp");
        let atk = |p: f64| n("batk") * (1.0 + p) + n("atkf");
        let mut out = V::default();
        for i in 0..8 {
            let c2 = if i == 0 || h == SUCROSE { 0.0 } else { 0.05 + 0.05 * i as f64 };
            let d = n("dmg") / bonus * bare * atk(atkp + c2) / atk(n("atkp"));
            let up = |x: f64| (x * SCALE - 1e-3).ceil() as i64;
            out.b[i] = up(d);
            if kit.hex {
                (out.e[i], out.q[i]) = (up(d / bare * 0.0571428), up(d / bare * 0.0714285));
            }
        }
        let k = (h, x["abil"].as_str().unwrap().to_string());
        let old = v.insert(k.clone(), out);
        let close = |a: &V, b: &V| a.b.iter().chain(&a.e).chain(&a.q).zip(b.b.iter().chain(&b.e).chain(&b.q)).all(|(x, y)| (x - y).abs() <= 2);
        assert!(old.is_none_or(|o| close(&o, &out)), "{k:?}: damage does not follow the buffs");
    }
    let mut get = |h: usize, a: &str| {
        let i = v.keys().find(|k| k.0 == h && k.1.contains(a)).unwrap_or_else(|| panic!("no {a}: {v:?}")).clone();
        v.remove(&i).unwrap()
    };
    let hit = [[get(0, "Normal 0"), get(0, "Normal 1"), get(0, "Normal 2"), V::default()], [get(1, "Normal 0"), get(1, "Normal 1"), get(1, "Normal 2"), get(1, "Normal 3")]];
    let d = Dmg { hit, charge: [get(0, "Charge"), get(1, "Charge")], skill: [get(0, "Ring-A"), get(1, "Astable")], burst: get(0, "The Bell"), bell: get(0, "Witchlure"), tornado: get(1, "Forbidden") };
    assert!(v.is_empty(), "unknown damage: {v:?}");
    (d, kit)
}

/// Перебор против самого себя без правила сравнения (сливаются только одинаковые состояния) — с середины боя,
/// при малой выносливости и коротком остатке: здесь важно, когда ждать.
fn few(d: &Dmg, kit: Kit, n: u64) {
    let mut seed = 1u64;
    let mut rnd = |k: i32| {
        seed = ananke::sim::data::mix(seed.wrapping_add(0x9E37_79B9_7F4A_7C15));
        (seed % k as u64) as i32
    };
    let lam = (10.0 * SCALE) as i64;
    let net = Net::new(&kit);
    let jobs: Vec<(S, usize)> = (0..n)
        .map(|_| {
            let r = std::array::from_fn(|i| if i == SW { rnd(40) } else if rnd(2) == 0 { 60 + rnd(100) } else { 700 });
            let on: [i32; 4] = std::array::from_fn(|i| if !kit.hex || kit.loose[i / 2] { 0 } else { rnd(200) });
            let on: [i32; 4] = std::array::from_fn(|i| if kit.hex && kit.loose[i / 2] { FOREVER } else { on[i] });
            let s = S { stam: 300 + rnd(700), rest: rnd(40), r, e: on, ever: [kit.hex; 2], seen: 3, g: 0, ..start(rnd(2) as usize, 0) };
            (s, 100 + rnd(60) as usize)
        })
        .collect();
    let out: Vec<(i64, i64, bool, bool)> = jobs
        .par_iter()
        .map(|&(s, len)| {
            let mut m = Model::new(d, kit, lam, 1, len);
            m.first = Some(s);
            let b = m.bound(&net, &Steps::new(&first_prices(&kit), 0.3, 48, 120, len).whole(len), len);
            let run = |off: &str| {
                let (f, t) = search_as(&m, &b, i64::MIN / 8, 0, 3.0, off);
                (f.as_ref().map_or(i64::MIN, |f| f.d - lam * f.t as i64), t.lossy, f.is_some_and(|f| f.extra.iter().any(|x| *x > 0)))
            };
            let (x, y, z) = (run(""), run("compare"), run("wait"));
            (x.0, y.0, x.1 || y.1, z.0 != y.0)
        })
        .collect();
    let whole: Vec<_> = out.iter().filter(|x| !x.2).collect();
    println!(
        "с середины боя: сравнено {}, разошлось {}; с прежней ошибкой в ожиданиях разошлось бы {}",
        whole.len(),
        whole.iter().filter(|x| x.0 != x.1).count(),
        whole.iter().filter(|x| x.3).count()
    );
    for (i, x) in out.iter().enumerate().filter(|(_, x)| !x.2 && x.0 != x.1).take(3) {
        println!("  {} против {}: {:?}", x.0, x.1, jobs[i]);
    }
}

fn main() {
    ananke::init_threads();
    let (mut files, mut out, mut rot, mut lam, mut test) = (vec![], None::<String>, 6u8, 4000.0f64, 0u64);
    let mut horizon = 3600usize;
    let mut secs = 60.0f64;
    let mut from = 1usize;
    let mut beam = 300usize;
    let mut limit = 60.0f64;
    let (mut easy, mut air) = (false, false);
    let mut small = 0;
    let (mut find, mut loose, mut once) = (false, [false; 2], false);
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
            "-loose" => loose = [true; 2],
            // а на Сахарозе — только для вихрей и летящего навыка
            "-near" => (loose, air) = ([true, false], true),
            "-once" => once = true,
            "-easy" => easy = true,
            "-small" => small = val().parse().expect("-small"),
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
    let (d, mut kit) = damage(&Measure::new(30000, 0).lag(0, 0).ending(Tail::Hits), &head);
    kit.loose = loose.map(|x| x && kit.hex);
    kit.easy = easy;
    kit.air = air && kit.hex;
    println!("урон: {:?}; {kit:?}", d.hit[0].iter().chain(&d.hit[1]).chain(&d.charge).chain(&d.skill).chain([&d.burst, &d.bell, &d.tornado]).map(|v| (v.full(0) as f64 / SCALE).round()).collect::<Vec<_>>());
    if small > 0 {
        few(&d, kit, small);
        return;
    }
    if test > 0 {
        check(&head, &d, kit, rot, test);
        return;
    }
    let net = Net::new(&kit);
    let measure = Measure::new(30000, rot as u32).lag(0, 0).ending(Tail::Hits);
    let mut best: Option<Found> = None;
    let mut lam = (lam / 60.0 * SCALE).ceil() as i64;
    let ready = keep.as_ref().and_then(|p| Steps::load(p, horizon));
    let mut prices = ready.unwrap_or_else(|| Steps::new(&first_prices(&kit), 2.2, horizon, horizon, horizon));
    prices.flat = flat;
    let whole = Instant::now();
    // сначала λ: пучком, пока растёт
    while known.is_none() {
        let model = Model::new(&d, kit, lam, rot, from);
        let (p, v, next) = tune(&model, &net, prices.clone(), horizon, secs / 4.0);
        let b = model.bound(&net, &p, horizon);
        let (f, _) = search(&model, &b, i64::MIN / 8, beam, limit);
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
        let model = Model::new(&d, kit, lam, rot, from);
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
        let fade = if flat < horizon { b.fades(&model, &net, flat) } else { None };
        let clock = Instant::now();
        let (g, c) = search(&model, &b, 0, 0, limit);
        println!("перебор{}: состояний {}, на кадр до {}, отсечено границей {}, другими {}, {:.1} с", if c.lossy { " НЕ ПОЛНЫЙ" } else { "" }, c.kept, c.widest, c.cut, c.beaten, clock.elapsed().as_secs_f64());
        if flat < horizon {
            // живое в бое длиннее `horizon` живо и в бое на `step` короче, пока осталось не меньше `u` кадров
            let safe = fade.is_some_and(|(u, step)| c.last + u + step <= horizon);
            println!("  длиннее {horizon}: граница не растёт (кадр от конца, сдвиг) {fade:?}, перебор кончился на кадре {}: {}", c.last, if safe && !c.lossy && g.is_none() { "ДОКАЗАНО для любой длины" } else { "не доказано" });
        }
        match g {
            Some(g) => {
                println!("  нашлось лучше: {:.4} DPS, выигрыш {:.3}", g.d as f64 / SCALE * 60.0 / g.t as f64, (g.d - lam * g.t as i64) as f64 / SCALE);
                if kit.loose != [false; 2] && std::env::var("SHOW").is_ok() {
                    // где честный счёт отстаёт от щедрого
                    let real = Model::new(&d, Kit { loose: [false; 2], ..kit }, lam, rot, from);
                    let mut s = start(g.plan[0].0, lam);
                    for (&(h, a), &t) in g.plan.iter().zip(&g.at) {
                        let Some((_, u)) = real.step(&s, a) else { break };
                        let n = real.step_late(&s, a, t - u).unwrap().0;
                        println!("    {t:5} {} {a:?} {}{}", NAMES[h], if n.w != s.w { format!("не хватает {:.1}", (n.w - s.w) as f64 / SCALE) } else { String::new() }, format!("  {:?}", n.e));
                        s = n;
                    }
                }
                if once {
                    break;
                }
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

/// Цены, с которых начинается подбор: сколько стоит кадр каждого отката и восьмая доля С2.
fn first_prices(kit: &Kit) -> Vec<f64> {
    let mut v = vec![5.0, 14.0, 3.8, 6.0, 0.0];
    if kit.charges > 1 {
        v[2] = 1.0;
        v.extend([1.0, 1.0]);
    }
    if kit.c2 {
        v.push(20.0);
    }
    if kit.priced(1) {
        v.extend([10.0, 10.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
    }
    v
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
        let n = v.len() - 2;
        let mu = v[1..=n].iter().map(|x| fit(x, horizon / bin + 1, mean(x))).collect();
        Some(Steps { bin, wide, flat: usize::MAX, mu, nu: fit(&v[n + 1], horizon / wide + 1, 0.0) })
    }
    fn new(mu: &[f64], n: f64, bin: usize, wide: usize, horizon: usize) -> Steps {
        let nu = (0..horizon / wide + 1).map(|k| if k == 0 { n } else { 0.0 }).collect();
        Steps { bin, wide, flat: usize::MAX, mu: mu.iter().map(|&x| vec![x; horizon / bin + 1]).collect(), nu }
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
            mu: self.mu.iter().map(|v| (0..=horizon).map(|u| (v[u.min(self.flat) / self.bin] * SCALE) as i64).collect()).collect(),
            n: (0..=horizon).map(|u| (steps[u.min(self.flat) / self.wide] * SCALE) as i64).collect(),
        }
    }
}

/// Запас откатов, С2 и выносливости на пути: по кадрам от конца; минус — нарушение.
fn slack(m: &Model, b: &Bound, path: &[(A, usize, usize)], len: usize) -> (Vec<Vec<f64>>, Vec<f64>) {
    let mut g: Vec<Vec<f64>> = m.res.iter().map(|r| vec![r.cap as f64; len + 1]).collect();
    g.iter_mut().for_each(|v| v[0] = 0.0);
    let mut buffs = vec![vec![0.0f64; len + 1]; PAID];
    let long = [m.stretch(C2_LEN), m.stretch(HEX_E), m.stretch(HEX_Q)];
    // номер атаки в серии нужен, чтобы знать урон
    let mut series: (usize, u8) = (9, 0);
    let mut used = vec![0.0f64; len + 1];
    let mut last: Option<usize> = None;
    let grow = |used: &mut Vec<f64>, from: usize, to: usize| (from..=to).for_each(|u| used[u] -= REGEN as f64);
    for &(a, h, at) in path {
        if a == Hold {
            continue;
        }
        if a == Wait {
            // ожидание `h` кадров: в паузе растёт, а она сдвигается
            if let Some(l) = last.filter(|l| m.kit.easy && at > l.saturating_sub(90)) {
                grow(&mut used, at + 1 - h, at);
                last = Some(l.saturating_sub(h));
            }
            continue;
        }
        let ctx = match a {
            Attack => {
                let i = if series.0 == h && series.1 < [3, 4][h] { series.1 } else { 0 };
                series = (h, i + 1);
                Hit(i)
            }
            Charge => Charged(true),
            Skill => Skilled,
            Burst => Bursted,
            _ => Free,
        };
        if a != Attack {
            series = (9, 0);
        }
        // удар покупает баффы, каст поставляет
        let hit = match (h, ctx) {
            (_, Hit(i)) => Some((&m.d.hit[h][i as usize], can_end(h, ctx))),
            // замах у таблицы и здесь может отличаться на 15 кадров: это лишь подсказка для цен
            (_, Charged(_)) => Some((&m.d.charge[h], can_end(h, ctx))),
            (PRUNE, Skilled) => Some((&m.d.skill[0], 26)),
            (PRUNE, Bursted) => Some((&m.d.burst, 34)),
            _ => None,
        };
        if let Some((v, after)) = hit.filter(|x| x.1 as usize <= at) {
            let f = at - after as usize;
            if m.kit.c2 && h == PRUNE && v.full(7) - v.full(0) + 8 > 8 * b.kp[0][f] {
                buffs[0][f] -= 8.0;
            }
            buffs[1][f] -= if m.kit.hex && v.e[0] > b.kp[1][f] { 1.0 } else { 0.0 };
            buffs[2][f] -= if m.kit.hex && v.q[0] > b.kp[2][f] { 1.0 } else { 0.0 };
        }
        if m.kit.hex {
            let mut buy = |i: usize, after: i32, worth: i64| if after as usize <= at && worth > b.kp[i][at - after as usize] {
                buffs[i][at - after as usize] -= 1.0;
            };
            match (h, a) {
                (PRUNE, Burst) => (0..m.kit.bells).for_each(|k| {
                    let i = if m.kit.c2 { stage(k) } else { 0 };
                    buy(3, bell_at(k), m.d.bell.e[i]);
                    buy(4, bell_at(k), m.d.bell.q[i]);
                }),
                (SUCROSE, Burst) => (0..m.kit.drops).for_each(|k| {
                    buy(5, drop_at(k), m.d.tornado.e[0]);
                    buy(6, drop_at(k), m.d.tornado.q[0]);
                }),
                (SUCROSE, Skill) => buy(7, 42, m.d.skill[SUCROSE].q[0]),
                _ => {}
            }
        }
        let mut give = |i: usize, from: i32, to: i32, much: &dyn Fn(i32) -> f64| (from..to.min(at as i32 + 1)).for_each(|age| buffs[i][at - age as usize] += much(age));
        match (h, a) {
            (PRUNE, Burst) if m.kit.c2 => give(0, C2_FROM, C2_FROM + long[0], &|age| 1.0 + stage((0..m.kit.bells).filter(|&k| bell_at(k) <= age).count() as i32) as f64),
            (SUCROSE, Skill) if m.kit.hex => [(1, long[1]), (3, long[1]), (5, HEX_E)].iter().for_each(|x| give(x.0, 0, x.1, &|_| 1.0)),
            (SUCROSE, Burst) if m.kit.hex => [(2, long[2]), (4, long[2]), (6, HEX_Q), (7, HEX_Q)].iter().for_each(|x| give(x.0, 0, x.1, &|_| 1.0)),
            _ => {}
        }
        if matches!(a, Charge | Dash) {
            let start = at;
            let (cost, at) = if a == Charge { (CHARGE, at) } else { (DASH, at.saturating_sub([20, 19][h])) };
            // внутри прошлого рывка — бесплатно, как в `exec`
            used[at] += if last.is_some_and(|l| start > l) { 0.0 } else { cost as f64 };
            // рост между тратами: без первых 90 кадров
            if let Some(l) = last {
                grow(&mut used, at + 1, l.saturating_sub(90));
            }
            last = Some(at);
        }
        for (r, v) in m.res.iter().zip(&mut g) {
            if r.a == a && (r.h == h || a == Swap) {
                (at.saturating_sub(r.len) + 1..=at).for_each(|u| v[u] -= 1.0);
            }
        }
    }
    g.extend(buffs.into_iter().enumerate().filter(|x| m.kit.priced(x.0)).map(|x| x.1));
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
/// Сдвиг годится любой; таблица колеблется с откатами, и длинный это сглаживает.
const STEPS: [usize; 4] = [240, 480, 900, 1200];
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
        let n = self.mu.len();
        self.nu.iter_mut().zip(&x[n * bins..]).for_each(|(a, b)| *a = b / STAM_UNIT);
    }
    /// Запасы пути по отрезкам — наклон плоскости.
    fn slope(&self, g: &[Vec<f64>], stam: &[f64]) -> Vec<f64> {
        let (n, bins) = (self.mu.len(), self.mu[0].len());
        let mut s = vec![0.0; n * bins + self.nu.len()];
        for i in 0..n {
            (0..g[i].len()).for_each(|u| s[i * bins + u.min(self.flat) / self.bin] += g[i][u]);
        }
        for k in (0..self.nu.len()).filter(|k| k * self.wide <= self.flat) {
            s[n * bins + k] = stam.get(k * self.wide).copied().unwrap_or(0.0) / STAM_UNIT;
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
    let grids = [(horizon, horizon), (480, 480), (120, 240), (60, 120), (30, 60), (15, 60)];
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
                let (g1, stam) = slack(m, &b, &b.path(m, net, first, u), u);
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
                let lag = m.lag(&a, b);
                let loss = m.loss(&a, b, lag);
                if loss > i64::MAX / 8 {
                    // бафф есть только у `b`: такие не сравниваются
                    continue;
                }
                a.g = b.g + m.lam * lag as i64 + loss;
                assert!(m.beats(&a, b, false));
                near += 1;
                // `a` ждёт сразу и повторяет план `b` в те же сроки
                let (mut x, mut y) = (a, *b);
                let (x0, y0) = (x.t + lag, y.t);
                let mut steps = 0;
                while end(&y).is_none() || rnd(4) > 0 {
                    let what = act(rnd);
                    let late = if rnd(4) == 0 { rnd(30) as i32 } else { 0 };
                    let Some((y1, ty)) = m.step_late(&y, what, late) else { continue };
                    let (_, tx) = m.step(&x, what).expect("the same actions are possible");
                    slow += (tx - x0 > ty - y0) as usize;
                    // щедрой задаче ждать нарочно невыгодно: `a` действует как можно раньше
                    let late = if m.kit.easy && !m.may_wait(&x, what) { 0 } else { (ty - y0 - (tx - x0)).max(0) };
                    (x, y) = (m.step_late(&x, what, late).unwrap().0, y1);
                    steps += 1;
                    if steps > 300 {
                        break;
                    }
                }
                if let (Some(p), Some(q)) = (end(&x), end(&y)) {
                    pairs += 1;
                    if p < q {
                        bad += 1;
                        if bad <= 2 {
                            println!("правило сравнения неверно на {:.3}: {a:?} и {b:?}", (q - p) as f64 / SCALE);
                        }
                    }
                }
            }
        }
        if same.len() < 40 {
            same.push(s);
        }
        // план с ожиданиями где угодно — и он же, где ждут только там, где ждёт перебор (`moves`)
        let (mut x, mut y) = (s, s);
        let mut steps = 0;
        while end(&y).is_none() || rnd(4) > 0 {
            let what = act(rnd);
            let late = if rnd(3) == 0 { rnd(60) as i32 } else { 0 };
            let h = y.h;
            let Some((y1, ty)) = m.step_late(&y, what, late) else { continue };
            let (x1, tx) = m.step(&x, what).expect("possible");
            let late = if m.may_wait(&x, what) || matches!(what, Charge | Dash) && !m.kit.easy {
                (ty - tx).max(0)
            } else if m.kit.c2 && h == PRUNE && matches!(what, Attack | Skill) {
                // не позже прежнего и ровно с колоколом, если он успел
                let hit = tx - x.t + if what == Skill { 26 } else { can_end(PRUNE, x1.ctx) };
                m.bells(&x).map(|b| b.0 - hit).filter(|w| *w > 0 && tx + w <= ty).max().unwrap_or(0)
            } else {
                0
            };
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
    println!("правило сравнения: пар {near}, доиграно {pairs}, неверно — {bad}, действий позже срока — {slow}; ожидание там, где перебор не ждёт, помогло в {worse} из {waited}");
}

/// Допущения о продаже баффов ([`PAID`]) на одном бое: сколько раз два удара одного вида пришлись на один кадр и
/// сколько раз бафф держался дольше, чем за него заплачено.
fn sold(m: &Model, plan: &[(usize, A)], at: &[i32], states: &[S]) -> (usize, usize) {
    // удары по видам: поле, колокола, вихри, навык Сахарозы
    let mut land: [Vec<i32>; 4] = Default::default();
    // касты: С2, навык и взрыв Сахарозы
    let mut cast: [Vec<i32>; 3] = Default::default();
    for (i, (&(h, a), &t)) in plan.iter().zip(at).enumerate() {
        match (h, a) {
            (_, Attack | Charge) => land[0].push(t + can_end(h, states[i + 1].ctx)),
            (PRUNE, Skill) => land[0].push(t + 26),
            (PRUNE, Burst) => {
                land[0].push(t + 34);
                land[1].extend((0..m.kit.bells).map(|k| t + bell_at(k)));
                cast[0].push(t + C2_FROM + m.stretch(C2_LEN));
            }
            (SUCROSE, Skill) => {
                land[3].push(t + 42);
                cast[1].push(t);
            }
            (SUCROSE, Burst) => {
                land[2].extend((0..m.kit.drops).map(|k| t + drop_at(k)));
                cast[2].push(t);
            }
            _ => {}
        }
    }
    let mut twice = 0;
    for v in &mut land {
        v.sort();
        twice += v.windows(2).filter(|w| w[0] == w[1]).count();
    }
    let mut over = 0;
    for x in states {
        // до какого кадра держится бафф и до какого за него заплачено
        let held = |cast: &[i32], left: i32, long: i32| left > 0 && !cast.iter().any(|c| *c <= x.t && x.t + left <= c + long);
        over += (x.c2 > 0 && !cast[0].iter().any(|z| x.t + x.c2 <= *z)) as usize;
        if m.kit.priced(1) {
            over += held(&cast[1], x.e[EP], m.stretch(HEX_E)) as usize + held(&cast[1], x.e[ES], HEX_E) as usize;
            over += held(&cast[2], x.e[QP], m.stretch(HEX_Q)) as usize + held(&cast[2], x.e[QS], HEX_Q) as usize;
        }
    }
    (twice, over)
}

/// Случайные ротации с ожиданиями. Три проверки:
/// 1. модель против симулятора — кадр каждого действия, конец и урон; модель может быть щедрее (рывок,
///    заряженная после паузы), но не строже;
/// 2. граница при случайных ценах — с любого места боя не меньше того, что бой после него дал;
/// 3. допущения о продаже баффов ([`sold`]).
fn check(head: &str, d: &Dmg, kit: Kit, rot: u8, n: u64) {
    const HORIZON: usize = 3000;
    let m = &Measure::new(200000, rot as u32).lag(0, 0).ending(Tail::Hits);
    let model = Model::new(d, kit, (65.0 * SCALE) as i64, rot, 1);
    let net = Net::new(&kit);
    let mut seed = 0u64;
    let mut rnd = |k: usize| {
        seed = ananke::sim::data::mix(seed.wrapping_add(0x9E37_79B9_7F4A_7C15));
        (seed % k as u64) as usize
    };
    let mut bounds = vec![];
    for i in 0..4 {
        let mut p = Steps::new(&first_prices(&kit), 0.3, 48, 120, HORIZON);
        if i > 0 {
            p.mu.iter_mut().flatten().for_each(|x| *x *= rnd(300) as f64 / 100.0);
            p.nu.iter_mut().for_each(|x| *x = rnd(100) as f64 / 300.0);
            // баффы: редкие, но большие цены
            p.mu[model.res.len()..].iter_mut().flatten().for_each(|x| *x = if rnd(i + 1) == 0 { rnd(250) as f64 } else { 0.0 });
        }
        bounds.push(model.bound(&net, &p.whole(HORIZON), HORIZON));
    }
    let (mut bad, mut generous, mut compared, mut same, mut low, mut points) = (0, 0, 0, 0, 0, 0);
    let mut tight = f64::INFINITY;
    let (mut doubled, mut over, mut apart) = (0, 0, 0);
    let (mut broken, mut debt) = (0, 0.0f64);
    let free = Model::new(d, Kit { loose: [kit.hex; 2], ..kit }, model.lam, rot, 1);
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
            // щедрый счёт, который несёт честное состояние, — тот же, что у щедрой модели
            let x = free.step_late(&Model::twin(&s), b, w).expect("the generous model can do the same").0;
            let y = Model::twin(&n);
            apart += ((x.g, x.d - s.d, x.e, x.t) != (y.g, y.d - s.d + n.w - s.w, y.e, y.t)) as usize;
            plan.push((s.h, b));
            at.push(t);
            waits.push(w);
            s = n;
            states.push(s);
        }
        let Some(e) = model.finish(&s) else { continue };
        let (twice, longer) = sold(&model, &plan, &at, &states);
        (doubled, over) = (doubled + twice, over + longer);
        // сами ограничения, на которых стоит граница: откаты и запас выносливости
        if e.t as usize - 1 <= HORIZON && !kit.easy {
            let len = e.t as usize - 1;
            let path: Vec<(A, usize, usize)> = plan.iter().zip(&at).filter(|x| x.1 - 1 <= len as i32).map(|(p, &t)| (p.1, p.0, len + 1 - t as usize)).collect();
            let (g, stam) = slack(&model, &bounds[0], &path, len);
            let low = stam.iter().cloned().fold(f64::INFINITY, f64::min);
            broken += (g[..model.res.len()].iter().flatten().any(|x| *x < 0.0) || low < 0.0) as usize;
            if low < 0.0 {
                debt = debt.max(-low);
            }
        }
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
    println!("щедрый счёт разошёлся в {apart} действиях");
    println!("ограничения границы нарушены в {broken} боях, долг выносливости до {debt}");
    println!("цены баффов: два удара одного вида в кадре — {doubled}, бафф дольше оплаченного — {over}");
    println!("граница: мест {points}, ниже боя — {low}, ближе всего {tight:.3}");
}
