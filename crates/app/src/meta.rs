//! Справочник для страницы: кого и что умеет ананке.

use ananke::gcsl::names::TABLES;
use ananke::sim::types::WeaponClass;
use ananke::sim::{equip, kits};
use pronoia::kqms::{CIRCLET, GOBLET, SANDS, SUBS};
use serde_json::{Value, json};

fn class(c: Option<WeaponClass>) -> &'static str {
    match c {
        Some(WeaponClass::Sword) => "меч",
        Some(WeaponClass::Claymore) => "двуручник",
        Some(WeaponClass::Spear) => "копьё",
        Some(WeaponClass::Bow) => "лук",
        Some(WeaponClass::Catalyst) => "катализатор",
        _ => "?",
    }
}

pub fn hero_name(key: &str) -> &str {
    match key {
        "anastasya" => "Анастасия",
        "yaemiko" => "Яэ Мико",
        "danica" => "Даника",
        "odette" => "Одетта",
        "varka" => "Варка",
        "prune" => "Прюн",
        "nicole" => "Николь",
        "durin" => "Дурин",
        "flins" => "Флинс",
        "ineffa" => "Инеффа",
        "columbina" => "Коломбина",
        "sucrose" => "Сахароза",
        "sandrone" => "Сандроне",
        "mitya" => "Митя",
        "valeriy" => "Валерий",
        "yumemizukimizuki" => "Мидзуки",
        "luminecryo" => "Люмин (крио)",
        "faruzan" => "Фарузан",
        k => k,
    }
}

/// Пробуждение по базовой линии (docs/v1.md, «Оружие»); что не ясно — R1.
fn refine(key: &str) -> i64 {
    let five = ["exaiphanesblade", "echoesoftheheart", "bladeofatonement", "oathsworneye", "thrillingtalesofdragonslayers", "thewidsith", "mailedflower"];
    if five.contains(&key) || key.starts_with("favonius") || key.starts_with("sacrificialf") || key == "sacrificialsword" { 5 } else { 1 }
}

pub fn meta() -> Value {
    let element = |k: &str| TABLES.char_elements.get(k).map_or("", |e| e.name());
    json!({
        "heroes": kits::HEROES.iter().map(|k| json!({"key": k, "name": hero_name(k), "element": element(k), "class": class(kits::weapon_class(k))})).collect::<Vec<_>>(),
        "weapons": equip::WEAPONS.iter().map(|k| json!({"key": k, "class": class(equip::weapon_class(k)), "refine": refine(k), "params": if *k == "serpentspine" { json!({"stacks": 5}) } else { json!({}) }})).collect::<Vec<_>>(),
        // другие имена героев, под которыми их знает gcsim
        "alias": TABLES.chars.iter().filter(|x| kits::HEROES.contains(&x.1.as_str())).collect::<std::collections::BTreeMap<_, _>>(),
        "sets": equip::SETS,
        "sands": SANDS, "goblet": GOBLET, "circlet": CIRCLET,
        "subs": SUBS.iter().map(|s| s.0).collect::<Vec<_>>(),
        "threads": std::thread::available_parallelism().map_or(2, |n| n.get()).saturating_sub(2).max(1).min(10),
    })
}
