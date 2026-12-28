//! Лента: как каждое число боя получено из статов сборки.
//!
//! [`Num`] — значение и номер узла ленты (0 — обычное число, от сборки не зависит). Действие с зависящим числом
//! добавляет узел; одинаковые узлы не повторяются. Сравнение добавляет охрану: какой был исход. Лента своя у каждого
//! потока, и бой с её числами из потока не уходит.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Neg, Sub, SubAssign};

use crate::num::Real;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Op {
    Const,
    /// Стат: `a` — его номер в сборке.
    Input,
    Add,
    Sub,
    Mul,
    Div,
    Min,
    Max,
    /// `x`, если `p < q`, иначе `y`: `a` — пара `p, q`, `b` — пара `x, y`.
    Pick,
    Pair,
}

/// Узел: действие и номера операндов (у [`Op::Const`] — биты числа).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Node {
    pub op: Op,
    pub a: u32,
    pub b: u32,
}

/// Исход сравнения `a` и `b`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Rel {
    Lt,
    NotLt,
    Le,
    NotLe,
    /// Те же биты: значение вышло из журнала обычным числом.
    Same,
}

impl Rel {
    pub fn holds(self, a: f64, b: f64) -> bool {
        match self {
            Rel::Lt => a < b,
            Rel::NotLt => !(a < b),
            Rel::Le => a <= b,
            Rel::NotLe => !(a <= b),
            Rel::Same => a.to_bits() == b.to_bits(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Guard {
    pub rel: Rel,
    pub a: u32,
    pub b: u32,
}

#[derive(Default)]
pub struct Mix(u64);
impl Hasher for Mix {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, b: &[u8]) {
        for &x in b {
            self.write_u64(x as u64);
        }
    }
    fn write_u8(&mut self, x: u8) {
        self.write_u64(x as u64);
    }
    fn write_u32(&mut self, x: u32) {
        self.write_u64(x as u64);
    }
    fn write_isize(&mut self, x: isize) {
        self.write_u64(x as u64);
    }
    fn write_u64(&mut self, x: u64) {
        self.0 = (self.0.rotate_left(5) ^ x).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        self.0 ^= self.0 >> 29;
    }
}
pub type Map<K, V> = HashMap<K, V, BuildHasherDefault<Mix>>;

/// Номера узлов по их содержимому: таблица с открытой адресацией. Последние добавленные убираются в обратном
/// порядке, и таблица возвращается к прежнему виду.
struct Index {
    at: Vec<u32>,
}

impl Index {
    fn slot(&self, n: Node, nodes: &[Node]) -> usize {
        let mask = self.at.len() - 1;
        let h = ((n.a as u64 | (n.b as u64) << 32) ^ (n.op as u64) << 59).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut i = (h ^ h >> 32) as usize & mask;
        while self.at[i] != 0 && nodes[self.at[i] as usize] != n {
            i = (i + 1) & mask;
        }
        i
    }
    fn grow(&mut self, nodes: &[Node]) {
        self.at = vec![0; self.at.len() * 2];
        for (k, &n) in nodes.iter().enumerate().skip(1) {
            let i = self.slot(n, nodes);
            self.at[i] = k as u32;
        }
    }
}

pub struct Tape {
    /// Узел 0 не используется: номер 0 у обычных чисел.
    pub nodes: Vec<Node>,
    pub guards: Vec<Guard>,
    index: Index,
    seen: Map<Guard, ()>,
}

/// Место на ленте, к которому можно вернуться.
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    nodes: usize,
    guards: usize,
}

impl Tape {
    pub(super) fn new() -> Tape {
        Tape { nodes: vec![Node { op: Op::Const, a: 0, b: 0 }], guards: vec![], index: Index { at: vec![0; 1 << 14] }, seen: Map::default() }
    }
    pub(super) fn put(&mut self, n: Node) -> u32 {
        let i = self.index.slot(n, &self.nodes);
        if self.index.at[i] != 0 {
            return self.index.at[i];
        }
        let k = self.nodes.len() as u32;
        self.index.at[i] = k;
        self.nodes.push(n);
        if 2 * self.nodes.len() > self.index.at.len() {
            self.index.grow(&self.nodes);
        }
        k
    }
    fn of(&mut self, x: Num) -> u32 {
        if x.id != 0 {
            return x.id;
        }
        self.constant(x.v)
    }
    pub fn constant(&mut self, v: f64) -> u32 {
        let b = v.to_bits();
        self.put(Node { op: Op::Const, a: b as u32, b: (b >> 32) as u32 })
    }
    fn guard(&mut self, rel: Rel, a: Num, b: Num) {
        let g = Guard { rel, a: self.of(a), b: self.of(b) };
        if self.seen.insert(g, ()).is_none() {
            self.guards.push(g);
        }
    }
    pub fn mark(&self) -> Mark {
        Mark { nodes: self.nodes.len(), guards: self.guards.len() }
    }
    /// Забыть всё после метки: числа, полученные позже, больше не годятся.
    pub fn rollback(&mut self, m: Mark) {
        while self.nodes.len() > m.nodes {
            let i = self.index.slot(*self.nodes.last().unwrap(), &self.nodes);
            self.index.at[i] = 0;
            self.nodes.pop();
        }
        for g in self.guards.drain(m.guards..) {
            self.seen.remove(&g);
        }
    }
}

thread_local! {
    static TAPE: RefCell<Option<Tape>> = const { RefCell::new(None) };
}

/// Начать новую ленту в этом потоке. Без ленты `Num` — обычное число.
pub fn start() {
    TAPE.with_borrow_mut(|t| *t = Some(Tape::new()));
}
pub fn stop() {
    TAPE.with_borrow_mut(|t| *t = None);
}
/// Лента этого потока; без [`start`] — ошибка.
pub fn with<R>(f: impl FnOnce(&mut Tape) -> R) -> R {
    TAPE.with_borrow_mut(|t| f(t.as_mut().expect("journal: no tape")))
}

/// Сколько статов у героя в сборке (номер входа — `герой · STATS + стат`).
pub const STATS: usize = crate::stats::FULL_STATS;

/// Стат `s` героя `c` из сборки: вход формулы, если лента идёт.
pub fn input(c: usize, s: usize, v: f64) -> Num {
    TAPE.with_borrow_mut(|t| match t {
        Some(t) => Num { v, id: t.put(Node { op: Op::Input, a: (c * STATS + s) as u32, b: 0 }) },
        None => lit(v),
    })
}

/// Число боя: значение и откуда оно.
#[derive(Clone, Copy, Debug, Default)]
pub struct Num {
    pub(crate) v: f64,
    pub(crate) id: u32,
}

pub const fn lit(v: f64) -> Num {
    Num { v, id: 0 }
}

impl From<f64> for Num {
    #[inline]
    fn from(v: f64) -> Num {
        lit(v)
    }
}

impl serde::Serialize for Num {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_f64(self.v)
    }
}

impl Real for Num {
    fn val(self) -> f64 {
        self.v
    }
    fn pin(self) -> f64 {
        if self.id != 0 {
            with(|t| t.guard(Rel::Same, self, lit(self.v)));
        }
        self.v
    }
}

fn node(op: Op, v: f64, a: Num, b: Num) -> Num {
    with(|t| {
        let (mut x, mut y) = (t.of(a), t.of(b));
        // от порядка слагаемых и множителей результат не зависит до бита
        if matches!(op, Op::Add | Op::Mul) && x > y {
            (x, y) = (y, x);
        }
        Num { v, id: t.put(Node { op, a: x, b: y }) }
    })
}

/// `x`, если `a < b`, иначе `y` — без охраны: в формуле остаются обе стороны.
pub fn pick_lt(a: Num, b: Num, x: Num, y: Num) -> Num {
    let v = if a.v < b.v { x } else { y };
    if a.id == 0 && b.id == 0 {
        return v;
    }
    with(|t| {
        // у узла только два места, поэтому сравниваемое и выбираемое — узлы-пары
        let (a, b, x, y) = (t.of(a), t.of(b), t.of(x), t.of(y));
        let cmp = t.put(Node { op: Op::Pair, a, b });
        let pair = t.put(Node { op: Op::Pair, a: x, b: y });
        Num { v: v.v, id: t.put(Node { op: Op::Pick, a: cmp, b: pair }) }
    })
}

impl Num {
    pub fn min(self, o: impl Into<Num>) -> Num {
        let o = o.into();
        let v = self.v.min(o.v);
        if self.id | o.id == 0 { lit(v) } else { node(Op::Min, v, self, o) }
    }
    pub fn max(self, o: impl Into<Num>) -> Num {
        let o = o.into();
        let v = self.v.max(o.v);
        if self.id | o.id == 0 { lit(v) } else { node(Op::Max, v, self, o) }
    }
    pub fn clamp(self, a: f64, b: f64) -> Num {
        self.max(a).min(b)
    }
}

impl<T: Into<Num>> Add<T> for Num {
    type Output = Num;
    fn add(self, o: T) -> Num {
        let o = o.into();
        let v = self.v + o.v;
        match (self.id, o.id) {
            (0, 0) => lit(v),
            (_, 0) if o.v == 0.0 => self,
            (0, _) if self.v == 0.0 => o,
            _ => node(Op::Add, v, self, o),
        }
    }
}
impl<T: Into<Num>> Sub<T> for Num {
    type Output = Num;
    fn sub(self, o: T) -> Num {
        let o = o.into();
        let v = self.v - o.v;
        match (self.id, o.id) {
            (0, 0) => lit(v),
            (_, 0) if o.v == 0.0 => self,
            _ => node(Op::Sub, v, self, o),
        }
    }
}
impl<T: Into<Num>> Mul<T> for Num {
    type Output = Num;
    fn mul(self, o: T) -> Num {
        let o = o.into();
        let v = self.v * o.v;
        match (self.id, o.id) {
            (0, 0) => lit(v),
            (_, 0) if o.v == 0.0 => lit(0.0),
            (0, _) if self.v == 0.0 => lit(0.0),
            (_, 0) if o.v == 1.0 => self,
            (0, _) if self.v == 1.0 => o,
            _ => node(Op::Mul, v, self, o),
        }
    }
}
impl<T: Into<Num>> Div<T> for Num {
    type Output = Num;
    fn div(self, o: T) -> Num {
        let o = o.into();
        let v = self.v / o.v;
        match (self.id, o.id) {
            (0, 0) => lit(v),
            (_, 0) if o.v == 1.0 => self,
            _ => node(Op::Div, v, self, o),
        }
    }
}
impl Neg for Num {
    type Output = Num;
    fn neg(self) -> Num {
        self * -1.0
    }
}
macro_rules! from_f64 {
    ($($t:ident $f:ident),*) => {$(
        impl $t<Num> for f64 {
            type Output = Num;
            fn $f(self, o: Num) -> Num { lit(self).$f(o) }
        }
    )*};
}
from_f64!(Add add, Sub sub, Mul mul, Div div);
macro_rules! assign {
    ($($t:ident $f:ident $g:ident),*) => {$(
        impl<T: Into<Num>> $t<T> for Num {
            fn $f(&mut self, o: T) { *self = self.$g(o); }
        }
    )*};
}
assign!(AddAssign add_assign add, SubAssign sub_assign sub, MulAssign mul_assign mul, DivAssign div_assign div);

impl std::iter::Sum for Num {
    fn sum<I: Iterator<Item = Num>>(it: I) -> Num {
        it.fold(lit(0.0), |a, b| a + b)
    }
}
impl std::iter::Product for Num {
    fn product<I: Iterator<Item = Num>>(it: I) -> Num {
        it.fold(lit(1.0), |a, b| a * b)
    }
}

fn compare(a: Num, b: Num, yes: Rel, no: Rel) -> bool {
    let r = yes.holds(a.v, b.v);
    if a.id | b.id != 0 {
        with(|t| t.guard(if r { yes } else { no }, a, b));
    }
    r
}

impl PartialEq for Num {
    fn eq(&self, o: &Num) -> bool {
        *self <= *o && *o <= *self
    }
}
impl PartialEq<f64> for Num {
    fn eq(&self, o: &f64) -> bool {
        *self == lit(*o)
    }
}
impl PartialOrd for Num {
    fn partial_cmp(&self, o: &Num) -> Option<Ordering> {
        Some(if *self < *o { Ordering::Less } else if *o < *self { Ordering::Greater } else { Ordering::Equal })
    }
    fn lt(&self, o: &Num) -> bool {
        compare(*self, *o, Rel::Lt, Rel::NotLt)
    }
    fn le(&self, o: &Num) -> bool {
        compare(*self, *o, Rel::Le, Rel::NotLe)
    }
    fn gt(&self, o: &Num) -> bool {
        *o < *self
    }
    fn ge(&self, o: &Num) -> bool {
        *o <= *self
    }
}
impl PartialOrd<f64> for Num {
    fn partial_cmp(&self, o: &f64) -> Option<Ordering> {
        self.partial_cmp(&lit(*o))
    }
    fn lt(&self, o: &f64) -> bool {
        *self < lit(*o)
    }
    fn le(&self, o: &f64) -> bool {
        *self <= lit(*o)
    }
    fn gt(&self, o: &f64) -> bool {
        *self > lit(*o)
    }
    fn ge(&self, o: &f64) -> bool {
        *self >= lit(*o)
    }
}
impl PartialEq<Num> for f64 {
    fn eq(&self, o: &Num) -> bool {
        lit(*self) == *o
    }
}
impl PartialOrd<Num> for f64 {
    fn partial_cmp(&self, o: &Num) -> Option<Ordering> {
        lit(*self).partial_cmp(o)
    }
    fn lt(&self, o: &Num) -> bool {
        lit(*self) < *o
    }
    fn le(&self, o: &Num) -> bool {
        lit(*self) <= *o
    }
    fn gt(&self, o: &Num) -> bool {
        lit(*self) > *o
    }
    fn ge(&self, o: &Num) -> bool {
        lit(*self) >= *o
    }
}
