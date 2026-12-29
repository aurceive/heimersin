//! Описание из конфига: персонажи, цели, энергия, урон по команде, опции.

use std::collections::BTreeMap;

use super::names::{Element, STATS, Stat};

/// Характеристики по [`Stat`].
pub type Stats = [f64; STATS.len()];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Weapon {
    /// Ключ оружия; пусто, если не задано.
    pub key: String,
    pub refine: i64,
    pub level: i64,
    pub max_level: i64,
    pub params: BTreeMap<String, i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RandomSubstats {
    pub rarity: i64,
    pub sand: Stat,
    pub goblet: Stat,
    pub circlet: Stat,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Character {
    pub key: String,
    pub element: Element,
    pub level: i64,
    pub max_level: i64,
    pub cons: i64,
    /// Обычная атака, навык, взрыв.
    pub talents: [i64; 3],
    pub params: BTreeMap<String, i64>,
    pub weapon: Weapon,
    /// Ключ сета → число предметов.
    pub sets: BTreeMap<String, i64>,
    pub set_params: BTreeMap<String, BTreeMap<String, i64>>,
    /// Сумма всех `add stats`.
    pub stats: Stats,
    /// Суммы по меткам `label=`; без метки — "".
    pub stats_by_label: BTreeMap<String, Stats>,
    pub random_substats: Option<RandomSubstats>,
    pub react_bonus: BTreeMap<&'static str, f64>,
}

impl Character {
    pub fn new(key: String, element: Element) -> Character {
        Character {
            key,
            element,
            level: 0,
            max_level: 0,
            cons: 0,
            talents: [0; 3],
            params: BTreeMap::new(),
            weapon: Weapon::default(),
            sets: BTreeMap::new(),
            set_params: BTreeMap::new(),
            stats: [0.0; STATS.len()],
            stats_by_label: BTreeMap::new(),
            random_substats: None,
            react_bonus: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub level: i64,
    pub hp: f64,
    /// Сопротивления; стихии без записи — 0.
    pub resist: BTreeMap<Element, f64>,
    pub pos: [f64; 3],
    pub particle_threshold: f64,
    pub particle_drop_count: f64,
    pub particle_element: Element,
    pub freeze_resist: f64,
    /// Пороги частиц монстра по доле HP: (id выпадения, доля).
    pub hp_drops: Vec<(u32, f64)>,
    pub hp_base: f64,
    pub hp_curve: String,
    pub monster_id: i64,
    pub monster_name: String,
    pub modified: bool,
}

impl Default for Target {
    fn default() -> Target {
        Target {
            level: 0,
            hp: 0.0,
            resist: BTreeMap::new(),
            pos: [0.0; 3],
            particle_threshold: 0.0,
            particle_drop_count: 0.0,
            particle_element: Element::None,
            freeze_resist: 0.0,
            hp_drops: Vec::new(),
            hp_base: 0.0,
            hp_curve: String::new(),
            monster_id: 0,
            monster_name: String::new(),
            modified: false,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Energy {
    pub active: bool,
    pub once: bool,
    pub start: i64,
    pub end: i64,
    pub amount: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hurt {
    pub active: bool,
    pub once: bool,
    pub start: i64,
    pub end: i64,
    pub min: f64,
    pub max: f64,
    pub element: Element,
}

/// Задержки ввода по видам действий.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Delays {
    pub skill: i64,
    pub burst: i64,
    pub attack: i64,
    pub charge: i64,
    pub aim: i64,
    pub dash: i64,
    pub jump: i64,
    pub swap: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// The version of the game; gcsim has no such option. Without it, [`crate::game::CURRENT`].
    pub game: Option<crate::game::Game>,
    pub damage_mode: bool,
    pub hitlag: bool,
    pub defhalt: bool,
    pub ignore_burst_energy: bool,
    pub iterations: i64,
    pub duration: f64,
    pub workers: i64,
    pub delays: Delays,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    /// В порядке первого появления.
    pub characters: Vec<Character>,
    /// Ключ активного персонажа; пусто, если не задан.
    pub initial_char: String,
    pub targets: Vec<Target>,
    pub player_pos: [f64; 3],
    pub energy: Energy,
    pub hurt: Hurt,
    pub settings: Settings,
    /// Ошибки, найденные после разбора (gcsim не запускает такой конфиг).
    pub errors: Vec<String>,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            characters: Vec::new(),
            initial_char: String::new(),
            targets: Vec::new(),
            player_pos: [0.0, 0.0, 0.3],
            energy: Energy::default(),
            hurt: Hurt {
                active: false,
                once: false,
                start: 0,
                end: 0,
                min: 0.0,
                max: 0.0,
                element: Element::None,
            },
            settings: Settings {
                game: None,
                damage_mode: false,
                hitlag: true,
                defhalt: true,
                ignore_burst_energy: false,
                iterations: 1000,
                duration: 0.0,
                workers: 20,
                delays: Delays {
                    swap: 1,
                    ..Delays::default()
                },
            },
            errors: Vec::new(),
        }
    }
}
