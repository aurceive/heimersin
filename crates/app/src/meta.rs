//! Справочник для страницы: кого и что умеет ананке. Русские названия, стихии и редкость — из каталога giplest
//! (`data/catalog.json`), прежней версии проекта; его там делает `scripts/gen-catalog.mjs`.

use std::collections::HashMap;
use std::sync::LazyLock;

use ananke::gcsl::names::TABLES;
use ananke::sim::types::WeaponClass;
use ananke::sim::{equip, kits};
use pronoia::kqms::{CIRCLET, GOBLET, SANDS, SUBS};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Item {
    key: String,
    name: String,
    /// Английское название: по нему тоже ищут.
    en: String,
    #[serde(default)]
    element: String,
    #[serde(default)]
    rarity: u8,
}

#[derive(Deserialize)]
struct Raw {
    characters: Vec<Item>,
    weapons: Vec<Item>,
    sets: Vec<Item>,
}

struct Catalog {
    heroes: HashMap<String, Item>,
    weapons: HashMap<String, Item>,
    sets: HashMap<String, Item>,
}

static CATALOG: LazyLock<Catalog> = LazyLock::new(|| {
    let raw: Raw = serde_json::from_str(include_str!("../data/catalog.json")).expect("the catalog");
    let by_key = |v: Vec<Item>| v.into_iter().map(|x| (x.key.clone(), x)).collect();
    Catalog { heroes: by_key(raw.characters), weapons: by_key(raw.weapons), sets: by_key(raw.sets) }
});

fn class(c: Option<WeaponClass>) -> &'static str {
    match c {
        Some(WeaponClass::Sword) => "Одноручный меч",
        Some(WeaponClass::Claymore) => "Двуручный меч",
        Some(WeaponClass::Spear) => "Древковое",
        Some(WeaponClass::Bow) => "Лук",
        Some(WeaponClass::Catalyst) => "Катализатор",
        _ => "?",
    }
}

pub fn hero_name(key: &str) -> &str {
    match key {
        // в каталоге у них только английские имена
        "anastasya" => "Анастасия",
        "danica" => "Даника",
        k => CATALOG.heroes.get(k).map_or(k, |x| x.name.as_str()),
    }
}

/// Пробуждение по базовой линии (docs/v1.md, «Оружие»); что не ясно — R1.
fn refine(key: &str) -> i64 {
    let five = ["exaiphanesblade", "echoesoftheheart", "bladeofatonement", "oathsworneye", "thrillingtalesofdragonslayers", "thewidsith", "mailedflower"];
    if five.contains(&key) || key.starts_with("favonius") || key.starts_with("sacrificialf") || key == "sacrificialsword" { 5 } else { 1 }
}

/// Реакции, которых ананке не умеет: бой с такой парой стихий обрывается.
pub const CLASHES: [(&str, &str, &str); 4] = [("pyro", "cryo", "таяние"), ("pyro", "hydro", "пар"), ("pyro", "electro", "перегрузка"), ("cryo", "hydro", "заморозка")];

pub fn meta() -> Value {
    let c = &*CATALOG;
    let en = |m: &'static HashMap<String, Item>, k: &'static str| m.get(k).map_or(k, |x| x.en.as_str());
    let name = |m: &'static HashMap<String, Item>, k: &'static str| m.get(k).map_or(k, |x| x.name.as_str());
    let rarity = |m: &HashMap<String, Item>, k: &str| m.get(k).map_or(0, |x| x.rarity);
    let hero = |k: &&'static str| json!({"key": k, "name": hero_name(k), "en": en(&c.heroes, k), "element": c.heroes.get(*k).map_or("", |x| x.element.as_str()), "class": class(kits::weapon_class(k)), "rarity": rarity(&c.heroes, k)});
    let weapon = |k: &&'static str| {
        let params = if *k == "serpentspine" { json!({"stacks": 5}) } else { json!({}) };
        json!({"key": k, "name": name(&c.weapons, k), "en": en(&c.weapons, k), "class": class(equip::weapon_class(k)), "rarity": rarity(&c.weapons, k), "refine": refine(k), "params": params})
    };
    json!({
        "heroes": kits::HEROES.iter().map(hero).collect::<Vec<_>>(),
        "weapons": equip::WEAPONS.iter().map(weapon).collect::<Vec<_>>(),
        "sets": equip::SETS.iter().map(|k| json!({"key": k, "name": name(&c.sets, k), "en": en(&c.sets, k)})).collect::<Vec<_>>(),
        // другие имена героев, под которыми их знает gcsim
        "alias": TABLES.chars.iter().filter(|x| kits::HEROES.contains(&x.1.as_str())).collect::<std::collections::BTreeMap<_, _>>(),
        "clashes": CLASHES,
        "sands": SANDS, "goblet": GOBLET, "circlet": CIRCLET,
        "subs": SUBS.iter().map(|s| s.0).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Всё, что умеет ананке, есть в каталоге, а стихии и типы оружия в нём те же, что в бою.
    #[test]
    fn the_catalog_knows_everything_ananke_does() {
        let raw: Value = serde_json::from_str(include_str!("../data/catalog.json")).unwrap();
        let of = |group: &str, k: &str| raw[group].as_array().unwrap().iter().find(|x| x["key"] == k).unwrap_or_else(|| panic!("{k} нет в каталоге")).clone();
        let kind = |c: Option<WeaponClass>| match c.unwrap() {
            WeaponClass::Sword => "sword",
            WeaponClass::Claymore => "claymore",
            WeaponClass::Spear => "polearm",
            WeaponClass::Bow => "bow",
            WeaponClass::Catalyst => "catalyst",
        };
        for k in kits::HEROES {
            let x = of("characters", k);
            assert_eq!((x["element"].as_str().unwrap(), x["weapon"].as_str().unwrap()), (TABLES.char_elements[k].name(), kind(kits::weapon_class(k))), "{k}");
            assert!(hero_name(k).chars().next().unwrap() >= 'А', "{k}: нет русского имени");
        }
        for k in equip::WEAPONS {
            assert_eq!(of("weapons", k)["weapon"], kind(equip::weapon_class(k)), "{k}");
        }
        for k in equip::SETS {
            of("sets", k);
        }
    }
}
