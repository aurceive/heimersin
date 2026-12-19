//! Состояние боя как данные.
//!
//! Всё отложенное в бою — задачи, подписки на события, модификаторы, обратные вызовы атак,
//! кадры действий — хранится как пара «функция без захвата + её аргументы». Функцию задаёт
//! указатель, аргументы — обычные данные. Компилятор не даёт такой функции ничего захватить, поэтому
//! поведение целиком определяется парой: её можно копировать вместе с боем и сравнивать.
//!
//! Сравнение — через канонический вид ([`Canon`]): последовательность слов, одинаковая у равных
//! состояний. Указатель функции входит в неё адресом; он постоянен в пределах одного процесса,
//! а сравнивать состояния нужно только внутри него (слияние ветвей одного боя).

use std::collections::{BTreeMap, VecDeque};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// Канонический вид: слова, по которым состояния сравниваются и хешируются. Либо сами слова
/// ([`Words::default`]), либо только их 128-битный хеш ([`Words::hasher`]) — без памяти под
/// слова, для слияния ветвей.
#[derive(Clone, Debug)]
pub struct Words {
    v: Vec<u64>,
    h: [u64; 2],
    n: u64,
    keep: bool,
}

impl Default for Words {
    fn default() -> Words {
        Words { v: Vec::new(), h: [0x243F_6A88_85A3_08D3, 0x1319_8A2E_0370_7344], n: 0, keep: true }
    }
}

impl PartialEq for Words {
    fn eq(&self, o: &Words) -> bool {
        self.v == o.v && self.h == o.h && self.n == o.n
    }
}
impl Eq for Words {}
impl Hash for Words {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.v.hash(state);
        self.h.hash(state);
    }
}

/// Перемешивание splitmix64.
#[inline]
fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

impl Words {
    /// Только хеш, без слов.
    pub fn hasher() -> Words {
        Words { keep: false, ..Words::default() }
    }
    #[inline]
    pub fn word(&mut self, w: u64) {
        self.n += 1;
        if self.keep {
            self.v.push(w);
        } else {
            // две независимые полосы: у каждой своё перемешивание и своя зависимость от места
            self.h[0] = mix(self.h[0] ^ w).wrapping_add(self.n);
            self.h[1] = mix(self.h[1].rotate_left(23) ^ w.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ self.n);
        }
    }
    pub fn of<T: Canon + ?Sized>(v: &T) -> Words {
        let mut w = Words::default();
        v.canon(&mut w);
        w
    }
    /// Сами слова (пусто у хеша).
    pub fn words(&self) -> &[u64] {
        &self.v
    }
    /// Число записанных слов.
    pub fn len(&self) -> usize {
        self.n as usize
    }
    pub fn is_empty(&self) -> bool {
        self.n == 0
    }
    /// 128-битный хеш вида.
    pub fn digest(&self) -> u128 {
        if self.keep {
            let mut h = Words::hasher();
            for &w in &self.v {
                h.word(w);
            }
            return h.digest();
        }
        let a = mix(self.h[0] ^ self.n);
        let b = mix(self.h[1] ^ a.rotate_left(17) ^ self.n);
        ((a as u128) << 64) | b as u128
    }
    pub fn hash64(&self) -> u64 {
        self.digest() as u64
    }
}

/// Запись значения в канонический вид. Равные значения дают равные слова; разные — разные
/// (последовательности самоограничены: у переменной длины впереди длина).
pub trait Canon {
    fn canon(&self, w: &mut Words);
}

/// Аргументы отложенной функции.
pub trait Data: Canon + Clone + Send + Sync + 'static {}
impl<T: Canon + Clone + Send + Sync + 'static> Data for T {}

macro_rules! canon_as {
    ($($t:ty),*) => {$(
        impl Canon for $t {
            fn canon(&self, w: &mut Words) {
                w.word(*self as u64);
            }
        }
    )*};
}
canon_as!(u8, u16, u32, u64, usize, i8, i16, i32, i64, isize, bool, char);

impl Canon for f64 {
    fn canon(&self, w: &mut Words) {
        w.word(self.to_bits());
    }
}
impl Canon for () {
    fn canon(&self, _: &mut Words) {}
}
impl Canon for str {
    fn canon(&self, w: &mut Words) {
        let b = self.as_bytes();
        w.word(b.len() as u64);
        for c in b.chunks(8) {
            let mut x = [0u8; 8];
            x[..c.len()].copy_from_slice(c);
            w.word(u64::from_le_bytes(x));
        }
    }
}
impl Canon for String {
    fn canon(&self, w: &mut Words) {
        self.as_str().canon(w);
    }
}
impl<T: Canon + ?Sized> Canon for &T {
    fn canon(&self, w: &mut Words) {
        (**self).canon(w);
    }
}
impl<T: Canon + ?Sized> Canon for Box<T> {
    fn canon(&self, w: &mut Words) {
        (**self).canon(w);
    }
}
impl<T: Canon + ?Sized> Canon for Arc<T> {
    fn canon(&self, w: &mut Words) {
        (**self).canon(w);
    }
}
impl<T: Canon> Canon for Option<T> {
    fn canon(&self, w: &mut Words) {
        match self {
            None => w.word(0),
            Some(v) => {
                w.word(1);
                v.canon(w);
            }
        }
    }
}
impl<T: Canon> Canon for [T] {
    fn canon(&self, w: &mut Words) {
        w.word(self.len() as u64);
        for v in self {
            v.canon(w);
        }
    }
}
impl<T: Canon, const N: usize> Canon for [T; N] {
    fn canon(&self, w: &mut Words) {
        for v in self {
            v.canon(w);
        }
    }
}
impl<T: Canon> Canon for Vec<T> {
    fn canon(&self, w: &mut Words) {
        self.as_slice().canon(w);
    }
}
impl<T: Canon> Canon for VecDeque<T> {
    fn canon(&self, w: &mut Words) {
        w.word(self.len() as u64);
        for v in self {
            v.canon(w);
        }
    }
}
impl<K: Canon, V: Canon> Canon for BTreeMap<K, V> {
    fn canon(&self, w: &mut Words) {
        w.word(self.len() as u64);
        for (k, v) in self {
            k.canon(w);
            v.canon(w);
        }
    }
}

macro_rules! canon_tuple {
    ($($n:ident),+) => {
        impl<$($n: Canon),+> Canon for ($($n,)+) {
            #[allow(non_snake_case)]
            fn canon(&self, w: &mut Words) {
                let ($($n,)+) = self;
                $($n.canon(w);)+
            }
        }
    };
}
canon_tuple!(A);
canon_tuple!(A, B);
canon_tuple!(A, B, C);
canon_tuple!(A, B, C, D);
canon_tuple!(A, B, C, D, E);
canon_tuple!(A, B, C, D, E, F);
canon_tuple!(A, B, C, D, E, F, G);

/// Канонический вид структуры по всем её полям. Разбор без `..`: забытое поле — ошибка компиляции.
#[macro_export]
macro_rules! canon_struct {
    ($t:ty { $($f:ident),* $(,)? }) => {
        impl $crate::sim::data::Canon for $t {
            fn canon(&self, w: &mut $crate::sim::data::Words) {
                let Self { $($f),* } = self;
                $($crate::sim::data::Canon::canon($f, w);)*
            }
        }
    };
}

/// Канонический вид перечисления без данных — по номеру варианта.
#[macro_export]
macro_rules! canon_enum {
    ($($t:ty),* $(,)?) => {$(
        impl $crate::sim::data::Canon for $t {
            fn canon(&self, w: &mut $crate::sim::data::Words) {
                w.word(*self as u64);
            }
        }
    )*};
}

/// Функция без захвата и её аргументы.
pub struct Fx<F, D> {
    pub f: F,
    pub d: D,
}

/// Вид отложенной функции с данной подписью: типаж объекта, указатель на него и конструктор.
/// Последний аргумент функции — ссылка на её данные.
#[macro_export]
macro_rules! fn_kind {
    ($(#[$m:meta])* $obj:ident, $ptr:ident, $make:ident, fn($($a:ident: $t:ty),*) $(-> $r:ty)?) => {
        $(#[$m])*
        pub trait $obj: Send + Sync {
            fn call(&self, $($a: $t),*) $(-> $r)?;
            fn canon_fx(&self, w: &mut $crate::sim::data::Words);
        }
        impl<D: $crate::sim::data::Data> $obj for $crate::sim::data::Fx<fn($($t,)* &D) $(-> $r)?, D> {
            #[inline]
            fn call(&self, $($a: $t),*) $(-> $r)? {
                (self.f)($($a,)* &self.d)
            }
            fn canon_fx(&self, w: &mut $crate::sim::data::Words) {
                w.word(self.f as usize as u64);
                self.d.canon(w);
            }
        }
        impl $crate::sim::data::Canon for dyn $obj {
            fn canon(&self, w: &mut $crate::sim::data::Words) {
                self.canon_fx(w);
            }
        }
        pub type $ptr = std::sync::Arc<dyn $obj>;
        pub fn $make<D: $crate::sim::data::Data>(d: D, f: fn($($t,)* &D) $(-> $r)?) -> $ptr {
            std::sync::Arc::new($crate::sim::data::Fx { f, d })
        }
    };
}
