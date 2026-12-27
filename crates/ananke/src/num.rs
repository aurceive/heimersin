//! Число, зависящее от сборки. В обычной сборке крейта это просто `f64`, в журнальной (возможность `journal`, крейт
//! `ananke-journal` из тех же исходников) — число, которое помнит, как получено из статов. По этой памяти урон
//! боя пересчитывается для другой сборки без нового боя ([`crate::journal`]).
//!
//! Правила для умений героев, оружия и сетов:
//! - всё, что выведено из статов, — [`Num`]; обычное число становится им через [`num`];
//! - сравнивать `Num` можно как обычно: журнал запомнит исход и будет знать, для каких сборок он тот же;
//! - [`Real::pin`] — обычное число там, где от значения зависит ход боя: журнал верен, только пока оно не изменилось;
//! - [`Real::val`] — обычное число для вывода и для того, что на урон не влияет. Журнал о нём не узнает.

/// `Num` и обычные числа одинаково.
pub trait Real: Copy {
    /// Значение без следа в журнале: только для вывода и того, что на урон не влияет.
    fn val(self) -> f64;
    /// Значение, от которого зависит ход боя.
    fn pin(self) -> f64;
}

impl Real for f64 {
    #[inline(always)]
    fn val(self) -> f64 {
        self
    }
    #[inline(always)]
    fn pin(self) -> f64 {
        self
    }
}

#[cfg(not(feature = "journal"))]
mod plain {
    pub type Num = f64;
    /// Стат `s` героя `c` из сборки.
    #[inline(always)]
    pub fn input(_c: usize, _s: usize, v: f64) -> Num {
        v
    }
    /// `x`, если `a < b`, иначе `y` — без охраны.
    #[inline(always)]
    pub fn pick_lt(a: Num, b: Num, x: Num, y: Num) -> Num {
        if a < b { x } else { y }
    }
    pub const fn lit(v: f64) -> Num {
        v
    }
}
#[cfg(not(feature = "journal"))]
pub use plain::*;

#[cfg(feature = "journal")]
pub use crate::journal::tape::{Num, input, lit, pick_lt};

/// Обычное число или `Num` — в `Num`.
#[inline(always)]
pub fn num(x: impl Into<Num>) -> Num {
    x.into()
}

/// `x` rounded to a whole number. Unlike [`Real::pin`], the journal stays valid while the whole number is the same.
pub fn round(x: Num) -> f64 {
    let k = x.val().round();
    // the journal keeps the outcome of the comparisons
    let _ = x >= k - 0.5 && x < k + 0.5;
    k
}

/// `x` rounded down, in the same way.
pub fn floor(x: Num) -> f64 {
    let k = x.val().floor();
    let _ = x >= k && x < k + 1.0;
    k
}
