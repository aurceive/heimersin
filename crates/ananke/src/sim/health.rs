//! Health of the characters: draining and healing. Everything is counted in shares of the character's max HP: what
//! drains or heals by a share then never depends on the build, and the damage formula has less to check.
//! Until a character loses HP, healing changes nothing but still tells who listens to it. Nobody attacks the
//! characters, so HP is lost only to their own abilities and reactions.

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

    /// Whether HP is above a threshold of a talent or a set. Shares are added and subtracted, so a character
    /// left with exactly half can read a hair above it: that hair does not count.
    pub fn hp_above(&self, c: usize, share: f64) -> bool {
        self.hp_ratio(c) > share + ROUNDING
    }

    /// Bonus to healing the character receives.
    pub fn incoming_healing(&self, c: usize) -> Num {
        let mut out = lit(0.0);
        for m in self.chars[c].mods.iter().filter(|m| m.active(self.f)) {
            if let Kind::HealBonus(amount) = &m.kind {
                out += amount.call(self);
            }
        }
        out
    }

    /// Character `by` restores `amount` HP to character `to` with the healing bonus `by` has now.
    pub fn heal(&mut self, by: usize, to: usize, amount: Num) {
        let bonus = self.char_stat(by, st::HEAL);
        self.heal_with(by, to, amount, bonus);
    }

    /// One healing of the whole party. It differs from healing them one by one: who listens sees a
    /// healing of everyone, whoever is on the field (Furina's A1 answers only to that one or to the
    /// active character's).
    pub fn heal_all(&mut self, by: usize, amount: Num) {
        let bonus = self.char_stat(by, st::HEAL);
        self.heal_all_with(by, amount, bonus);
    }

    /// The same with a given healing bonus.
    pub fn heal_all_with(&mut self, by: usize, amount: Num, bonus: Num) {
        for to in 0..self.chars.len() {
            let share = amount / self.char_max_hp(to);
            self.restore_by(by, to, true, share, bonus);
        }
    }

    /// One character's healing with a given healing bonus.
    pub fn heal_with(&mut self, by: usize, to: usize, amount: Num, bonus: Num) {
        let share = amount / self.char_max_hp(to);
        self.restore_by(by, to, false, share, bonus);
    }

    /// Everyone restores a share of their own max HP.
    pub fn heal_all_by_share(&mut self, by: usize, share: f64) {
        for to in 0..self.chars.len() {
            let bonus = self.char_stat(by, st::HEAL);
            self.restore_by(by, to, true, num(share), bonus);
        }
    }

    /// The character heals themselves by a share of their max HP even if nobody else can.
    pub fn heal_self_through(&mut self, c: usize, share: Num) {
        let bonus = self.char_stat(c, st::HEAL);
        self.restore(c, c, false, share, bonus, true);
    }

    /// Changes the Bond of Life by a share of the max HP. It is never above two max HP.
    pub fn change_debt(&mut self, c: usize, by: Num) {
        let was = self.chars[c].hp_debt;
        let debt = (was + by).max(0.0).min(2.0);
        self.chars[c].hp_debt = debt;
        self.emit(Ev::HpDebt, &mut Args::Debt { char: c, changed: debt != was, change: debt - was });
    }

    /// The part of the healing that is left after the Bond of Life.
    fn pay_debt(&mut self, c: usize, healed: Num) -> Num {
        let debt = self.chars[c].hp_debt;
        if debt <= 0.0 {
            // gcsim reports the bond on every healing, also when there is nothing to pay
            if healed > 0.0 {
                self.emit(Ev::HpDebt, &mut Args::Debt { char: c, changed: false, change: lit(0.0) });
            }
            return healed;
        }
        if healed < debt {
            self.change_debt(c, -healed);
            return lit(0.0);
        }
        self.chars[c].hp_debt = lit(0.0);
        self.emit(Ev::HpDebt, &mut Args::Debt { char: c, changed: true, change: -debt });
        healed - debt
    }

    /// Healing that the character may refuse or turn into a Bond of Life.
    fn restore_by(&mut self, by: usize, to: usize, all: bool, share: Num, bonus: Num) {
        let kit = self.chars[to].kit;
        let Some(part) = kit.heals_into_debt(self, to) else {
            return self.restore(by, to, all, share, bonus, kit.takes_healing());
        };
        self.change_debt(to, share * (self.incoming_healing(to) + bonus + 1.0) * part);
        self.emit(Ev::Heal, &mut Args::Heal { by, to, all, healed: lit(0.0), gained: lit(0.0) });
    }

    fn restore(&mut self, by: usize, to: usize, all: bool, share: Num, bonus: Num, takes: bool) {
        let healed = share * (self.incoming_healing(to) + bonus + 1.0);
        let left = if takes { self.pay_debt(to, healed) } else { lit(0.0) };
        let before = self.chars[to].hp_ratio;
        let gained = if self.chars[to].hurt && takes {
            // `min` and not `if`: how much of the healing is lost does not change the fight by itself
            self.chars[to].hp_ratio = (before + left).min(1.0);
            left.min(lit(1.0) - before)
        } else {
            lit(0.0)
        };
        self.emit(Ev::Heal, &mut Args::Heal { by, to, all, healed: left, gained });
    }

    /// The character loses a share of their max HP. Subscribers of `PlayerPreHpDrain` may change it.
    pub fn drain(&mut self, c: usize, share: impl Into<Num>) {
        self.lose(c, share.into(), false);
    }

    /// The same by damage: some passives answer only to that.
    pub fn drain_by_damage(&mut self, c: usize, share: impl Into<Num>) {
        self.lose(c, share.into(), true);
    }

    fn lose(&mut self, c: usize, mut share: Num, external: bool) {
        self.emit(Ev::PlayerPreHpDrain, &mut Args::Drain { char: c, share: &mut share, external });
        let ch = &mut self.chars[c];
        ch.hp_ratio = (ch.hp_ratio - share).max(0.0);
        ch.hurt = true;
        self.emit(Ev::PlayerHpDrain, &mut Args::Drain { char: c, share: &mut share, external });
    }
}
