//! Правила артефактов KQMS (docs/v1.md, "Artifacts: KQMS"): предметы 5★ уровня 20, 40 роллов
//! сабстатов среднего размера — по 2 закреплённых в каждую из 10 характеристик и 20 свободных,
//! свободных в характеристику не больше 2 на каждый предмет, где она не основная.

/// Сабстаты: имя в gcsl и размер ролла 5★.
pub const SUBS: [(&str, f64); 10] = [
    ("hp", 253.94),
    ("hp%", 0.0496),
    ("atk", 16.54),
    ("atk%", 0.0496),
    ("def", 19.68),
    ("def%", 0.062),
    ("em", 19.82),
    ("er", 0.0551),
    ("cr", 0.0331),
    ("cd", 0.0662),
];

/// Закреплённых роллов в каждой характеристике.
pub const FIXED: u8 = 2;
/// Свободных роллов на персонажа.
pub const FREE: u8 = 20;

/// Основные статы цветка и пера.
pub const FLOWER: (&str, f64) = ("hp", 4780.0);
pub const PLUME: (&str, f64) = ("atk", 311.0);

pub const SANDS: [&str; 5] = ["hp%", "atk%", "def%", "em", "er"];
pub const GOBLET: [&str; 12] =
    ["hp%", "atk%", "def%", "em", "pyro%", "hydro%", "cryo%", "electro%", "anemo%", "geo%", "dendro%", "phys%"];
pub const CIRCLET: [&str; 7] = ["hp%", "atk%", "def%", "em", "cr", "cd", "heal"];

/// Значение основного стата 5★ уровня 20.
pub fn main_value(k: &str) -> f64 {
    match k {
        "hp%" | "atk%" => 0.466,
        "def%" | "phys%" => 0.583,
        "em" => 186.5,
        "er" => 0.518,
        "cr" => 0.311,
        "cd" => 0.622,
        "heal" => 0.359,
        "pyro%" | "hydro%" | "cryo%" | "electro%" | "anemo%" | "geo%" | "dendro%" => 0.466,
        _ => panic!("not a main stat: {k}"),
    }
}

/// Номер сабстата по имени.
pub fn sub(k: &str) -> Option<usize> {
    SUBS.iter().position(|s| s.0 == k)
}
