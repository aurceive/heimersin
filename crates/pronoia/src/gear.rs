//! Доступное снаряжение по базовой линии (docs/v1.md, "Weapons: the baseline") и его замена в конфиге. Здесь только то,
//! что ананке умеет.

/// Оружие: ключ, пробуждение, одно ли оно на отряд.
pub const WEAPONS: [(&str, i64, bool); 44] = [
    ("jadevista", 1, false),
    ("favoniuswarbow", 5, false),
    ("echoesoftheheart", 5, false),
    ("wintersheavyheart", 1, false),
    ("oathsworneye", 5, true),
    ("thrillingtalesofdragonslayers", 5, false),
    ("sacrificialjade", 1, false),
    ("wanderingevenstar", 1, false),
    ("favoniuscodex", 5, false),
    ("sacrificialfragments", 5, false),
    ("dawningfrost", 1, false),
    ("thewidsith", 5, false),
    ("deathmatch", 1, false),
    ("favoniuslance", 5, false),
    ("prospectorsshovel", 5, false),
    ("bladeofatonement", 5, false),
    ("serpentspine", 1, false),
    ("favoniusgreatsword", 5, false),
    ("mailedflower", 5, true),
    ("exaiphanesblade", 5, true),
    ("wolffang", 1, false),
    ("favoniussword", 5, false),
    ("sacrificialsword", 5, false),
    ("newbough", 1, false),
    ("thecatch", 5, false),
    ("thestringless", 5, false),
    ("xiphosmoonlight", 1, false),
    ("dragonsbane", 5, false),
    ("whitetassel", 5, false),
    ("festeringdesire", 5, true),
    ("fleuvecendreferryman", 5, false),
    ("magicguide", 5, false),
    ("mappamare", 5, false),
    ("fruitoffulfillment", 5, false),
    ("ironsting", 5, false),
    ("cinnabarspindle", 5, true),
    ("blackmarrowlantern", 5, false),
    ("footprintoftherainbow", 5, false),
    ("songofthevigil", 5, false),
    ("balladofthefjords", 1, false),
    ("covenantoffrostandsnow", 5, false),
    ("fluteofezpitzal", 5, false),
    ("sequenceofsolitude", 5, false),
    ("missivewindspear", 5, false),
];

/// Сеты, у которых ананке знает четыре предмета.
pub const SETS: [&str; 33] = [
    "disenchantmentindeepshadow",
    "epochaladvent",
    "adaycarvedfromrisingwinds",
    "noblesseoblige",
    "viridescentvenerer",
    "celestialgift",
    "nightoftheskysunveiling",
    "aubadeofmorningstarandmoon",
    "silkenmoonsserenade",
    "tenacityofthemillelith",
    "heartofthefurnace",
    "scarletproof",
    "wandererstroupe",
    "emblemofseveredfate",
    "goldentroupe",
    "crimsonwitchofflames",
    "marechausseehunter",
    "shimenawasreminiscence",
    "deepwoodmemories",
    "gildeddreams",
    "flowerofparadiselost",
    "archaicpetra",
    "heartofdepth",
    "gladiatorsfinale",
    "fragmentofharmonicwhimsy",
    "scrolloftheheroofcindercity",
    "obsidiancodex",
    "finaleofthedeepgalleries",
    "unfinishedreverie",
    "blizzardstrayer",
    "longnightsoath",
    "huskofopulentdreams",
    "paleflame",
];

/// Пробуждение по базовой линии; `None` — оружия нет в списке.
pub fn refine(key: &str) -> Option<i64> {
    WEAPONS.iter().find(|w| w.0 == key).map(|w| w.1)
}

/// Герои конфига по порядку, как они в нём названы.
pub fn characters(src: &str) -> Vec<String> {
    src.lines().filter_map(|l| l.trim().split_once(" char ").filter(|(n, _)| !n.contains([' ', '#', '/'])).map(|(n, _)| n.to_string())).collect()
}

fn line<'a>(src: &'a str, who: &str, what: &str) -> Option<&'a str> {
    src.lines().find(|l| l.trim_start().starts_with(&format!("{who} add {what}=\"")))
}

/// Ключ оружия или сета героя (`what` — `weapon` или `set`), как он записан в конфиге.
pub fn worn(src: &str, who: &str, what: &str) -> Option<String> {
    line(src, who, what)?.split('"').nth(1).map(String::from)
}

/// Конфиг, где у героя другое оружие уровня 90.
pub fn with_weapon(src: &str, who: &str, key: &str, refine: i64) -> Option<String> {
    let old = line(src, who, "weapon")?;
    // «Меч драконьей кости» — как всюду в проекте: стаки набраны
    let extra = if key == "serpentspine" { " +params=[stacks=5]" } else { "" };
    Some(src.replacen(old, &format!("{who} add weapon=\"{key}\" refine={refine} lvl=90/90{extra};"), 1))
}

/// Конфиг, где у героя четыре предмета другого сета. Если сетов было два, меняются оба.
pub fn with_set(src: &str, who: &str, key: &str) -> Option<String> {
    line(src, who, "set")?;
    let mut done = false;
    let new = format!("{who} add set=\"{key}\" count=4;");
    let out: Vec<&str> = src
        .lines()
        .filter_map(|l| {
            if !l.trim_start().starts_with(&format!("{who} add set=")) {
                return Some(l);
            }
            (!std::mem::replace(&mut done, true)).then_some(new.as_str())
        })
        .collect();
    Some(out.join("\n") + "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Всё из списков ананке умеет: бой с этим снаряжением начинается.
    #[test]
    fn ananke_knows_the_lists() {
        for (k, ..) in WEAPONS {
            assert!(ananke::sim::equip::weapon_class(k).is_some(), "{k}");
        }
        let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../rotations/user/best.txt")).unwrap();
        assert_eq!(characters(&src), ["tsaritsa", "yae", "danica", "odette"]);
        let m = crate::search::measure::Measure::new(30000, 6);
        for k in SETS {
            let t = with_set(&src, "danica", k).unwrap();
            assert_eq!(worn(&t, "danica", "set").as_deref(), Some(k));
            m.fight(&t).unwrap_or_else(|e| panic!("{k}: {e}"));
        }
        let t = with_weapon(&src, "yae", "thewidsith", 5).unwrap();
        assert_eq!(worn(&t, "yae", "weapon").as_deref(), Some("thewidsith"));
        assert_eq!(worn(&t, "danica", "weapon"), worn(&src, "danica", "weapon"));
        m.fight(&t).unwrap();
    }
}
