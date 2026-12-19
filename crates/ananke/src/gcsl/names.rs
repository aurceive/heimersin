//! Имена языка: характеристики, стихии, действия, бонусы реакций — и таблицы из данных gcsim
//! (персонажи, оружие, сеты с псевдонимами, стихии персонажей, монстры для `target type=`).
//! Таблицы — факты игры и gcsim, выгружены `gcsimref names` в `data/gcsim-names.json`.

use std::collections::HashMap;
use std::sync::LazyLock;

use serde::Deserialize;

/// Характеристика из `add stats`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Stat(pub u8);

/// Имена характеристик; индекс — [`Stat`].
pub const STATS: [&str; 21] = [
    "def%", "def", "hp", "hp%", "atk", "atk%", "er", "em", "cr", "cd", "heal", "pyro%", "hydro%",
    "cryo%", "electro%", "anemo%", "geo%", "phys%", "dendro%", "atkspd%", "dmg%",
];

impl Stat {
    pub fn from_name(s: &str) -> Option<Stat> {
        STATS.iter().position(|&n| n == s).map(|i| Stat(i as u8))
    }
    pub fn name(self) -> &'static str {
        STATS[self.0 as usize]
    }
}

/// Стихия.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Element {
    None,
    Pyro,
    Hydro,
    Dendro,
    Electro,
    Cryo,
    Anemo,
    Geo,
    Physical,
}

impl Element {
    pub fn from_name(s: &str) -> Option<Element> {
        Some(match s {
            "none" => Element::None,
            "pyro" => Element::Pyro,
            "hydro" => Element::Hydro,
            "dendro" => Element::Dendro,
            "electro" => Element::Electro,
            "cryo" => Element::Cryo,
            "anemo" => Element::Anemo,
            "geo" => Element::Geo,
            "physical" => Element::Physical,
            _ => return None,
        })
    }
    pub fn name(self) -> &'static str {
        match self {
            Element::None => "none",
            Element::Pyro => "pyro",
            Element::Hydro => "hydro",
            Element::Dendro => "dendro",
            Element::Electro => "electro",
            Element::Cryo => "cryo",
            Element::Anemo => "anemo",
            Element::Geo => "geo",
            Element::Physical => "physical",
        }
    }
}

/// Стихии, к которым относится `resist=` у цели (все, кроме «none»).
pub const RESIST_ELEMENTS: [Element; 8] = [
    Element::Electro,
    Element::Cryo,
    Element::Hydro,
    Element::Physical,
    Element::Pyro,
    Element::Geo,
    Element::Dendro,
    Element::Anemo,
];

/// Действие персонажа в ротации.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    Skill,
    Burst,
    Attack,
    Charge,
    HighPlunge,
    LowPlunge,
    Aim,
    Dash,
    Jump,
    Walk,
    Swap,
}

impl Action {
    pub fn from_name(s: &str) -> Option<Action> {
        Some(match s {
            "skill" => Action::Skill,
            "burst" => Action::Burst,
            "attack" => Action::Attack,
            "charge" => Action::Charge,
            "high_plunge" => Action::HighPlunge,
            "low_plunge" => Action::LowPlunge,
            "aim" => Action::Aim,
            "dash" => Action::Dash,
            "jump" => Action::Jump,
            "walk" => Action::Walk,
            "swap" => Action::Swap,
            _ => return None,
        })
    }
    pub fn name(self) -> &'static str {
        match self {
            Action::Skill => "skill",
            Action::Burst => "burst",
            Action::Attack => "attack",
            Action::Charge => "charge",
            Action::HighPlunge => "high_plunge",
            Action::LowPlunge => "low_plunge",
            Action::Aim => "aim",
            Action::Dash => "dash",
            Action::Jump => "jump",
            Action::Walk => "walk",
            Action::Swap => "swap",
        }
    }
}

/// Бонусы реакций из `add stats`.
pub const REACTIONS: [&str; 26] = [
    "aggravate%",
    "bloom%",
    "burgeon%",
    "burning%",
    "crystallize-electro%",
    "crystallize-hydro%",
    "crystallize-pyro%",
    "crystallize-cryo%",
    "electrocharged%",
    "hyperbloom%",
    "lunarcharged%",
    "lunarbloom%",
    "lunarcrystallize%",
    "melt%",
    "overload%",
    "quicken%",
    "shatter%",
    "spread%",
    "stellar-conduct%",
    "stellar-swirl%",
    "superconduct%",
    "swirl-electro%",
    "swirl-hydro%",
    "swirl-pyro%",
    "swirl-cryo%",
    "vaporize%",
];

/// Данные монстра для `target type=`.
#[derive(Debug, Clone)]
pub struct Monster {
    pub id: i64,
    pub key: String,
    pub base_hp: f64,
    pub hp_curve: String,
    pub freeze_resist: f64,
    pub resist: Vec<(Element, f64)>,
    /// Пороги частиц по доле HP: (id выпадения, доля).
    pub hp_drops: Vec<(u32, f64)>,
}

/// Таблицы из данных gcsim.
#[derive(Debug)]
pub struct Tables {
    /// Имя или псевдоним персонажа → ключ.
    pub chars: HashMap<String, String>,
    pub weapons: HashMap<String, String>,
    pub sets: HashMap<String, String>,
    /// Ключ персонажа → стихия.
    pub char_elements: HashMap<String, Element>,
    pub monsters: HashMap<String, Monster>,
    /// Кривая роста HP монстров по уровню (индекс — уровень − 1).
    pub hp_curves: HashMap<String, Vec<f64>>,
}

#[derive(Deserialize)]
struct RawDrop {
    drop_id: u32,
    hp_percent: String,
}

#[derive(Deserialize)]
struct RawMonster {
    id: i64,
    key: String,
    base_hp: String,
    hp_curve: String,
    freeze_resist: String,
    resist: HashMap<String, String>,
    hp_drops: Option<Vec<RawDrop>>,
}

#[derive(Deserialize)]
struct Raw {
    chars: HashMap<String, String>,
    weapons: HashMap<String, String>,
    sets: HashMap<String, String>,
    char_elements: HashMap<String, String>,
    monsters: HashMap<String, RawMonster>,
    hp_curves: HashMap<String, Vec<String>>,
}

/// Число из выгрузки: биты f64 в шестнадцатеричном виде.
pub fn unhex(s: &str) -> f64 {
    f64::from_bits(u64::from_str_radix(s, 16).expect("hex float in data"))
}

/// f64 в виде выгрузки: биты в шестнадцатеричном виде.
pub fn hex(v: f64) -> String {
    format!("{:016x}", v.to_bits())
}

pub static TABLES: LazyLock<Tables> = LazyLock::new(|| {
    let raw: Raw =
        serde_json::from_str(include_str!("../../data/gcsim-names.json")).expect("gcsim names");
    let element = |s: &str| Element::from_name(s).expect("element name in data");
    let mut monsters = HashMap::new();
    for (name, m) in raw.monsters {
        // Порядок стихий не важен: у монстра каждая задана один раз.
        let mut resist: Vec<(Element, f64)> = m
            .resist
            .iter()
            .map(|(k, v)| (element(k), unhex(v)))
            .collect();
        resist.sort_by_key(|&(e, _)| e);
        monsters.insert(
            name,
            Monster {
                id: m.id,
                key: m.key,
                base_hp: unhex(&m.base_hp),
                hp_curve: m.hp_curve,
                freeze_resist: unhex(&m.freeze_resist),
                resist,
                hp_drops: m
                    .hp_drops
                    .unwrap_or_default()
                    .iter()
                    .map(|d| (d.drop_id, unhex(&d.hp_percent)))
                    .collect(),
            },
        );
    }
    Tables {
        chars: raw.chars,
        weapons: raw.weapons,
        sets: raw.sets,
        char_elements: raw
            .char_elements
            .iter()
            .map(|(k, v)| (k.clone(), element(v)))
            .collect(),
        monsters,
        hp_curves: raw
            .hp_curves
            .into_iter()
            .map(|(k, v)| (k, v.iter().map(|s| unhex(s)).collect()))
            .collect(),
    }
});
