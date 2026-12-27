//! Health of the heroes: draining and healing. Everything is counted in shares of the hero's max HP: what
//! drains or heals by a share then never depends on the build, and the damage formula has less to check.
//! Until a hero loses HP, healing changes nothing but still tells who listens to it. Nobody attacks the
//! heroes, so HP is lost only to their own abilities and reactions.

use super::Sim;
use super::event::{Args, Ev};
use super::mods::Kind;
use super::types::st;
use crate::num::{Num, lit, num};

/// A smaller share of HP is only rounding.
pub const ROUNDING: f64 = 1e-13;

impl Sim {
    /// Current HP as a share of the max.
    pub fn hp_ratio(&self, c: usize) -> Num {
        self.chars[c].hp_ratio
    }

    /// Bonus to healing the hero receives.
    pub fn incoming_healing(&self, c: usize) -> Num {
        let mut out = lit(0.0);
        for m in self.chars[c].mods.iter().filter(|m| m.active(self.f)) {
            if let Kind::HealBonus(amount) = &m.kind {
                out += amount.call(self);
            }
        }
        out
    }

    /// Hero `by` restores `amount` HP to hero `to` with the healing bonus `by` has now.
    pub fn heal(&mut self, by: usize, to: usize, amount: Num) {
        let bonus = self.char_stat(by, st::HEAL);
        self.heal_with(by, to, amount, bonus);
    }

    /// The same with a given healing bonus.
    pub fn heal_with(&mut self, by: usize, to: usize, amount: Num, bonus: Num) {
        let share = amount / self.char_max_hp(to);
        self.restore(by, to, false, share, bonus);
    }

    /// Everyone restores a share of their own max HP.
    pub fn heal_all_by_share(&mut self, by: usize, share: f64) {
        for to in 0..self.chars.len() {
            let bonus = self.char_stat(by, st::HEAL);
            self.restore(by, to, true, num(share), bonus);
        }
    }

    fn restore(&mut self, by: usize, to: usize, all: bool, share: Num, bonus: Num) {
        let healed = share * (self.incoming_healing(to) + bonus + 1.0);
        let before = self.chars[to].hp_ratio;
        let gained = if self.chars[to].hurt {
            // `min` and not `if`: how much of the healing is lost does not change the fight by itself
            self.chars[to].hp_ratio = (before + healed).min(1.0);
            healed.min(lit(1.0) - before)
        } else {
            lit(0.0)
        };
        self.emit(Ev::Heal, &mut Args::Heal { by, to, all, healed, gained });
    }

    /// The hero loses a share of their max HP. Subscribers of `PlayerPreHpDrain` may change it.
    pub fn drain(&mut self, c: usize, share: impl Into<Num>) {
        let mut share: Num = share.into();
        self.emit(Ev::PlayerPreHpDrain, &mut Args::Drain { char: c, share: &mut share });
        let ch = &mut self.chars[c];
        ch.hp_ratio = (ch.hp_ratio - share).max(0.0);
        ch.hurt = true;
        self.emit(Ev::PlayerHpDrain, &mut Args::Drain { char: c, share: &mut share });
    }
}
