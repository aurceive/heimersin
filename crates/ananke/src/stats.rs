//! Базовые статы персонажа: статы конфига (`add stats`), персонажа по уровню и возвышению,
//! оружия по уровню и возвышению. Порядок сложения — как в gcsim, чтобы числа совпадали побитово.

use crate::data::{DATA, Promo};
use crate::gcsl::config::Character;
use crate::gcsl::names::STATS;

/// Все статы: статы языка ([`STATS`]), затем «none» (стат без названия в данных) и базовые.
pub const FULL_STATS: usize = STATS.len() + 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FullStat(pub u8);

impl FullStat {
    pub const NONE: FullStat = FullStat(STATS.len() as u8);
    pub const BASE_HP: FullStat = FullStat(STATS.len() as u8 + 1);
    pub const BASE_ATK: FullStat = FullStat(STATS.len() as u8 + 2);
    pub const BASE_DEF: FullStat = FullStat(STATS.len() as u8 + 3);
    pub const ER: FullStat = FullStat(6);
    pub const EM: FullStat = FullStat(7);
    pub const CR: FullStat = FullStat(8);
    pub const CD: FullStat = FullStat(9);

    pub fn from_name(s: &str) -> Option<FullStat> {
        (0..FULL_STATS as u8).map(FullStat).find(|f| f.name() == s)
    }
    pub fn name(self) -> &'static str {
        match self.0 as usize {
            i if i < STATS.len() => STATS[i],
            i if i == STATS.len() => "none",
            i if i == STATS.len() + 1 => "base_hp",
            i if i == STATS.len() + 2 => "base_atk",
            _ => "base_def",
        }
    }
}

pub type FullStats = [f64; FULL_STATS];

#[derive(Debug, Clone, PartialEq)]
pub struct Base {
    /// Номер возвышения: последний бонус, доступный при максимальном уровне.
    pub ascension: i64,
    pub stats: FullStats,
}

/// Бонус возвышения для максимального уровня: последний, чей порог не выше.
fn promo_index(promo: &[Promo], max_level: i64) -> Option<usize> {
    promo.iter().rposition(|p| max_level >= p.max_level)
}

fn curve(name: &str, i: i64) -> Result<f64, String> {
    DATA.grow_curves
        .get(name)
        .and_then(|c| c.get(i as usize))
        .copied()
        .ok_or_else(|| format!("no grow curve {name} at {i}"))
}

/// Базовые статы персонажа перед боем.
pub fn base(c: &Character) -> Result<Base, String> {
    let d = DATA
        .chars
        .get(&c.key)
        .ok_or_else(|| format!("no data for character {}", c.key))?;
    let mut st = [0.0; FULL_STATS];
    st[..STATS.len()].copy_from_slice(&c.stats);

    // Персонаж.
    let mut res = [0.0; FULL_STATS];
    let lvl = (c.level - 1).clamp(0, 99);
    res[FullStat::BASE_HP.0 as usize] = d.base_hp * curve(&d.hp_curve, lvl)?;
    res[FullStat::BASE_ATK.0 as usize] = d.base_atk * curve(&d.atk_curve, lvl)?;
    res[FullStat::BASE_DEF.0 as usize] = d.base_def * curve(&d.def_curve, lvl)?;
    res[FullStat::EM.0 as usize] = d.em;
    res[FullStat::ER.0 as usize] += 1.0;
    res[FullStat::CD.0 as usize] += 0.5;
    res[FullStat::CR.0 as usize] += 0.05;
    let asc = promo_index(&d.promo, c.max_level);
    if let Some(i) = asc {
        for &(s, v) in &d.promo[i].props {
            res[s.0 as usize] += v;
        }
    }
    for (s, r) in st.iter_mut().zip(res) {
        *s += r;
    }

    // Оружие.
    let w = DATA
        .weapons
        .get(&c.weapon.key)
        .ok_or_else(|| format!("no data for weapon {:?} of {}", c.weapon.key, c.key))?;
    let mut res = [0.0; FULL_STATS];
    let lvl = (c.weapon.level - 1).clamp(0, 89);
    for p in &w.base_props {
        res[p.stat.0 as usize] = p.initial * curve(&p.curve, lvl)?;
    }
    if let Some(i) = promo_index(&w.promo, c.weapon.max_level) {
        for &(s, v) in &w.promo[i].props {
            res[s.0 as usize] += v;
        }
    }
    for (s, r) in st.iter_mut().zip(res) {
        *s += r;
    }
    Ok(Base {
        ascension: asc.unwrap_or(0) as i64,
        stats: st,
    })
}
