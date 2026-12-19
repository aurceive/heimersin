//! Данные игры: базовые статы персонажей и оружия, кривые роста, бонусы возвышения.
//! Это факты игры; выгружены из данных gcsim (`gcsimref data` в giplest) в `data/gcsim-data.json`.

use std::collections::HashMap;
use std::sync::LazyLock;

use serde::Deserialize;

use crate::gcsl::names::unhex;
use crate::stats::FullStat;

/// Бонус возвышения: действует, если максимальный уровень не ниже `max_level`.
#[derive(Debug, Clone)]
pub struct Promo {
    pub max_level: i64,
    pub props: Vec<(FullStat, f64)>,
}

#[derive(Debug, Clone)]
pub struct CharData {
    pub rarity: i64,
    pub base_hp: f64,
    pub base_atk: f64,
    pub base_def: f64,
    pub hp_curve: String,
    pub atk_curve: String,
    pub def_curve: String,
    pub em: f64,
    pub promo: Vec<Promo>,
}

/// Стат оружия: начальное значение и кривая роста.
#[derive(Debug, Clone)]
pub struct WeaponProp {
    pub stat: FullStat,
    pub initial: f64,
    pub curve: String,
}

#[derive(Debug, Clone)]
pub struct WeaponData {
    pub rarity: i64,
    pub base_props: Vec<WeaponProp>,
    pub promo: Vec<Promo>,
}

#[derive(Debug)]
pub struct Data {
    pub chars: HashMap<String, CharData>,
    pub weapons: HashMap<String, WeaponData>,
    /// Кривая роста по уровню (индекс — уровень − 1).
    pub grow_curves: HashMap<String, Vec<f64>>,
}

#[derive(Deserialize)]
struct RawPromo {
    max_level: i64,
    props: Option<Vec<(String, String)>>,
}

#[derive(Deserialize)]
struct RawChar {
    rarity: i64,
    base_hp: String,
    base_atk: String,
    base_def: String,
    hp_curve: String,
    atk_curve: String,
    def_curve: String,
    em: String,
    promo: Option<Vec<RawPromo>>,
}

#[derive(Deserialize)]
struct RawProp {
    stat: String,
    initial: String,
    curve: String,
}

#[derive(Deserialize)]
struct RawWeapon {
    rarity: i64,
    base_props: Option<Vec<RawProp>>,
    promo: Option<Vec<RawPromo>>,
}

#[derive(Deserialize)]
struct Raw {
    chars: HashMap<String, RawChar>,
    weapons: HashMap<String, RawWeapon>,
    grow_curves: HashMap<String, Vec<String>>,
}

fn stat(s: &str) -> FullStat {
    FullStat::from_name(s).unwrap_or_else(|| panic!("stat {s} in data"))
}

fn promo(p: Option<Vec<RawPromo>>) -> Vec<Promo> {
    p.unwrap_or_default()
        .into_iter()
        .map(|p| Promo {
            max_level: p.max_level,
            props: p
                .props
                .unwrap_or_default()
                .iter()
                .map(|(s, v)| (stat(s), unhex(v)))
                .collect(),
        })
        .collect()
}

pub static DATA: LazyLock<Data> = LazyLock::new(|| {
    let raw: Raw =
        serde_json::from_str(include_str!("../data/gcsim-data.json")).expect("gcsim data");
    Data {
        chars: raw
            .chars
            .into_iter()
            .map(|(k, c)| {
                let d = CharData {
                    rarity: c.rarity,
                    base_hp: unhex(&c.base_hp),
                    base_atk: unhex(&c.base_atk),
                    base_def: unhex(&c.base_def),
                    hp_curve: c.hp_curve,
                    atk_curve: c.atk_curve,
                    def_curve: c.def_curve,
                    em: unhex(&c.em),
                    promo: promo(c.promo),
                };
                (k, d)
            })
            .collect(),
        weapons: raw
            .weapons
            .into_iter()
            .map(|(k, w)| {
                let d = WeaponData {
                    rarity: w.rarity,
                    base_props: w
                        .base_props
                        .unwrap_or_default()
                        .iter()
                        .map(|p| WeaponProp {
                            stat: stat(&p.stat),
                            initial: unhex(&p.initial),
                            curve: p.curve.clone(),
                        })
                        .collect(),
                    promo: promo(w.promo),
                };
                (k, d)
            })
            .collect(),
        grow_curves: raw
            .grow_curves
            .into_iter()
            .map(|(k, v)| (k, v.iter().map(|s| unhex(s)).collect()))
            .collect(),
    }
});
