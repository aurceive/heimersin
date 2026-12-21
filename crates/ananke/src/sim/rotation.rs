//! Счёт ротаций боя по выполненным действиям (определение — docs/rotation.md).
//!
//! **Каст** — выполненный навык или взрыв, нажатый или сработавший сам (вход Даники). **Выход** —
//! время героя на поле от смены до смены. **Одна ротация** — кратчайший ряд целых выходов подряд,
//! за который каждый герой отряда сделал хотя бы один каст; следующая начинается со следующего
//! выхода.

use super::Sim;
use super::data::{Canon, Words};

#[derive(Clone, Default)]
pub struct Rotations {
    /// Бой кончается вместе с ротацией под этим номером; 0 — без предела.
    pub limit: u32,
    /// Кадры, на которых ротации закрылись (смена после закрывающего выхода).
    pub closed: Vec<i32>,
    /// Герои, у которых в текущей ротации уже был каст.
    seen: u32,
}

/// В вид счёт входит, только когда от него зависит конец боя.
impl Canon for Rotations {
    fn canon(&self, w: &mut Words) {
        if self.limit > 0 {
            w.word(self.limit as u64);
            w.word(self.closed.len() as u64);
            w.word(self.seen as u64);
        }
    }
}

impl Sim {
    fn all_cast(&self) -> bool {
        self.rotations.seen == (1u32 << self.chars.len()) - 1
    }
    /// Герой сделал каст.
    pub(super) fn count_cast(&mut self, c: usize) {
        self.rotations.seen |= 1 << c;
    }
    /// Выход кончился сменой.
    pub(super) fn count_exit(&mut self) {
        if self.all_cast() {
            self.rotations.closed.push(self.f);
            self.rotations.seen = 0;
        }
    }
    /// Сколько ротаций в бою к этому моменту; идущая считается, если в ней уже все сделали каст.
    pub fn rotation_count(&self) -> u32 {
        self.rotations.closed.len() as u32 + self.all_cast() as u32
    }
    /// Смена закончила бы последнюю ротацию боя: дальше действий нет.
    pub(super) fn last_rotation_done(&self) -> bool {
        self.rotations.limit > 0 && self.rotation_count() >= self.rotations.limit
    }
}
