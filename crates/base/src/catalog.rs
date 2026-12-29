//! Каталог: все герои, оружие и сеты, а не только те, что умеет ананке. Русские названия, стихии и редкость — из giplest,
//! прежней версии проекта; файл там делает `scripts/gen-catalog.mjs`.

use std::collections::HashMap;
use std::sync::LazyLock;

use serde::Deserialize;

pub const SOURCE: &str = include_str!("../data/catalog.json");

#[derive(Deserialize)]
pub struct Item {
    pub key: String,
    pub name: String,
    /// Английское название: по нему тоже ищут.
    pub en: String,
    #[serde(default)]
    pub element: String,
    #[serde(default)]
    pub rarity: u8,
    /// Класс оружия; у сетов пусто.
    #[serde(default)]
    pub weapon: String,
    /// The number in the game files, which other sites use in their addresses.
    #[serde(default, rename = "enka")]
    pub id: String,
}

#[derive(Deserialize)]
struct Raw {
    characters: Vec<Item>,
    weapons: Vec<Item>,
    sets: Vec<Item>,
}

pub struct Catalog {
    pub characters: HashMap<String, Item>,
    pub weapons: HashMap<String, Item>,
    pub sets: HashMap<String, Item>,
}

pub static CATALOG: LazyLock<Catalog> = LazyLock::new(|| {
    let raw: Raw = serde_json::from_str(SOURCE).expect("the catalog");
    let by_key = |v: Vec<Item>| v.into_iter().map(|x| (x.key.clone(), x)).collect();
    Catalog { characters: by_key(raw.characters), weapons: by_key(raw.weapons), sets: by_key(raw.sets) }
});

pub fn character_name(key: &str) -> &str {
    match key {
        // в каталоге у них только английские имена
        "anastasya" => "Анастасия",
        "danica" => "Даника",
        k => CATALOG.characters.get(k).map_or(k, |x| x.name.as_str()),
    }
}

/// Герой в составе отряда: у Путешественника важна только стихия, близнец — нет (`luminecryo` → `travelercryo`).
pub fn team_key(key: &str) -> String {
    match key.strip_prefix("aether").or_else(|| key.strip_prefix("lumine")).filter(|e| !e.is_empty()) {
        Some(e) => format!("traveler{e}"),
        None => key.to_string(),
    }
}

/// Имя героя в составе отряда.
pub fn team_name(key: &str) -> String {
    match key.strip_prefix("traveler") {
        Some(e) => character_name(&format!("lumine{e}")).replace("Люмин", "Путешественник"),
        None => character_name(key).to_string(),
    }
}
