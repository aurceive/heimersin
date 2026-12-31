//! Reference data for the page: what ananke supports. Names, elements and rarity come from the catalog of giplest
//! (`crates/base/data/catalog.json`), the project's previous version, where `scripts/gen-catalog.mjs` makes it.

use std::collections::HashMap;

use ananke::gcsl::names::TABLES;
use ananke::sim::types::WeaponClass;
use ananke::sim::{equip, kits};
pub use base::catalog::character_name;
use base::catalog::{CATALOG, Item};
use pronoia::gear;
use pronoia::kqms::{CIRCLET, GOBLET, SANDS, SUBS};
use serde_json::{Value, json};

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

/// Where a bonus comes from: character, weapon or set. Ananke's keys start with the source; here are the key's start and the gcsim key.
pub fn source(id: &str) -> Option<String> {
    named(id, false)
}

/// The same in English.
pub fn source_en(id: &str) -> Option<String> {
    named(id, true)
}

/// The gcsim key of the character, weapon or set a bonus comes from.
pub fn source_key(id: &str) -> Option<&'static str> {
    const FROM: [(&str, &str); 283] = [
        ("alyosha", "alyosha"), ("anastasya", "anastasya"), ("columbina", "columbina"), ("danica", "danica"), ("durin", "durin"), ("faruzan", "faruzan"), ("flins", "flins"),
        ("ineffa", "ineffa"), ("travelercryo", "luminecryo"), ("mitya", "mitya"), ("mizuki", "yumemizukimizuki"),
        ("nicole", "nicole"), ("grace-of-kenosis", "nicole"), ("guidance-of-theosis", "nicole"), ("odette", "odette"), ("prune", "prune"),
        ("sandrone", "sandrone"), ("sucrose", "sucrose"), ("valeriy", "valeriy"), ("varka", "varka"), ("yaemiko", "yaemiko"), ("yae", "yaemiko"),
        ("jade-vista", "jadevista"), ("echoes-of-the-heart", "echoesoftheheart"), ("winters-heavy", "wintersheavyheart"), ("oathsworn", "oathsworneye"),
        ("ttds", "thrillingtalesofdragonslayers"), ("sacrificial-jade", "sacrificialjade"), ("wanderingevenstar", "wanderingevenstar"),
        ("dawning-frost", "dawningfrost"), ("widsith", "thewidsith"), ("deathmatch", "deathmatch"), ("blade-of-atonement", "bladeofatonement"),
        ("prospectors-shovel", "prospectorsshovel"), ("epochal", "epochaladvent"), ("winters-", "wintersheavyheart"), ("spine", "serpentspine"), ("mailed", "mailedflower"), ("exaiphanes", "exaiphanesblade"), ("wolf", "wolffang"), ("newbough", "newbough"),
        ("disenchantment", "disenchantmentindeepshadow"), ("a-day-carved", "adaycarvedfromrisingwinds"), ("blessing-of-pastoral", "adaycarvedfromrisingwinds"),
        ("resolve-of-pastoral", "adaycarvedfromrisingwinds"), ("nob-", "noblesseoblige"), ("vv-", "viridescentvenerer"), ("celestial", "celestialgift"),
        ("skys-unveiling", "nightoftheskysunveiling"), ("gleaming-moon-intent", "nightoftheskysunveiling"), ("aubade", "aubadeofmorningstarandmoon"),
        ("gleaming-moon-devotion", "silkenmoonsserenade"), ("silken-moon", "silkenmoonsserenade"), ("tom-", "tenacityofthemillelith"), ("furnace", "heartofthefurnace"),
        ("bennett", "bennett"), ("xiangling", "xiangling"), ("xingqiu", "xingqiu"), ("kazuha", "kaedeharakazuha"), ("fischl", "fischl"), ("kaeya", "kaeya"),
        ("the-catch", "thecatch"), ("stringless", "thestringless"), ("xiphos", "xiphosmoonlight"), ("wt-", "wandererstroupe"), ("scarlet-proof", "scarletproof"),
        ("emblem", "emblemofseveredfate"), ("troupe", "goldentroupe"), ("crimson", "crimsonwitchofflames"),
        ("raiden", "raidenshogun"), ("furina", "furina"), ("hutao", "hutao"), ("paramita", "hutao"), ("engulfing", "engulfinglightning"), ("homa", "staffofhoma"), ("dragonbane", "dragonsbane"),
        ("whitetassel", "whitetassel"), ("festering", "festeringdesire"), ("fleuvecendreferryman", "fleuvecendreferryman"), ("splendoroftranquilwaters", "splendoroftranquilwaters"), ("mh-", "marechausseehunter"), ("shim-", "shimenawasreminiscence"),
        ("nahida", "nahida"), ("kuki", "kukishinobu"), ("magic-guide", "magicguide"), ("mappa-mare", "mappamare"), ("fruitoffulfillment", "fruitoffulfillment"), ("ironsting", "ironsting"),
        ("dm-", "deepwoodmemories"), ("gd-", "gildeddreams"), ("flower-", "flowerofparadiselost"),
        ("albedo", "albedo"), ("zhongli", "zhongli"), ("cinnabar", "cinnabarspindle"), ("archaic", "archaicpetra"), ("husk", "huskofopulentdreams"),
        ("lauma", "lauma"), ("light-for-the-frosty-night", "lauma"), ("blackmarrow-lantern", "blackmarrowlantern"),
        ("illuga", "illuga"), ("haunted-night-oriole-song", "illuga"), ("linnea", "linnea"), ("footprint", "footprintoftherainbow"),
        ("song-of-the-vigil", "songofthevigil"), ("balladofthefjords", "balladofthefjords"), ("covenant-of-frost-and-snow", "covenantoffrostandsnow"),
        ("zibai", "zibai"), ("flute-of-ezpitzal", "fluteofezpitzal"), ("yelan", "yelan"), ("sequence-of-solitude", "sequenceofsolitude"), ("hod-", "heartofdepth"),
        ("arlecchino", "arlecchino"), ("masque-of-the-red-death", "arlecchino"), ("missive", "missivewindspear"), ("crimsonmoonssemblance", "crimsonmoonssemblance"),
        ("glad-", "gladiatorsfinale"), ("fragmentofharmonicwhimsy", "fragmentofharmonicwhimsy"),
        ("citlali", "citlali"), ("starcallerswatch", "starcallerswatch"), ("scroll-", "scrolloftheheroofcindercity"), ("obsidiancodex", "obsidiancodex"), ("xilonen", "xilonen"), ("peakpatrolsong", "peakpatrolsong"), ("mavuika", "mavuika"), ("neuvillette", "neuvillette"), ("escoffier", "escoffier"), ("skirk", "skirk"), ("deep-galleries", "finaleofthedeepgalleries"), ("iansan", "iansan"), ("precise-movement", "iansan"), ("warming-up", "iansan"), ("chevreuse", "chevreuse"), ("chev-", "chevreuse"), ("nilou", "nilou"), ("lunarprayer", "nilou"), ("kokomi", "sangonomiyakokomi"), ("emilie", "emilie"), ("kinich", "kinich"), ("ajaw", "kinich"), ("hunters-experience", "kinich"), ("desolation", "kinich"), ("unfinishedreverie", "unfinishedreverie"), ("ororon", "ororon"), ("supersonic-oculus", "ororon"), ("hypersense", "ororon"), ("baizhu", "baizhu"), ("shenhe", "shenhe"), ("ayaka", "kamisatoayaka"), ("bs-", "blizzardstrayer"), ("varesa", "varesa"), ("apex-drive", "varesa"), ("rainbow-crash", "varesa"), ("follow-up", "varesa"), ("diligent-refinement", "varesa"), ("longnightsoath", "longnightsoath"), ("mualani", "mualani"), ("marked-as-prey", "mualani"), ("ganyu", "ganyu"), ("alhaitham", "alhaitham"), ("yoimiya", "yoimiya"), ("clorinde", "clorinde"), ("navia", "navia"), ("wriothesley", "wriothesley"), ("sara-", "kujousara"), ("aino", "aino"), ("tighnari", "tighnari"), ("chiori", "chiori"), ("chasca", "chasca"), ("vijnanasuffusion", "tighnari"), ("jahoda", "jahoda"), ("dahlia", "dahlia"), ("ifa", "ifa"), ("collei", "collei"), ("thoma", "thoma"), ("lanyan", "lanyan"), ("lyney", "lyney"), ("keqing", "keqing"), ("beidou", "beidou"), ("jean", "jean"), ("ayato", "kamisatoayato"), ("mona", "mona"), ("xiao", "xiao"), ("rosaria", "rosaria"), ("diona", "diona"), ("chongyun", "chongyun"), ("ningguang", "ningguang"), ("gorou", "gorou"), ("layla", "layla"), ("yanfei", "yanfei"), ("sethos", "sethos"), ("barbara", "barbara"), ("dori", "dori"), ("yunjin", "yunjin"), ("charlotte", "charlotte"), ("noelle", "noelle"), ("candace", "candace"), ("dehya", "dehya"), ("lisa", "lisa"), ("gaming", "gaming"), ("sayu", "sayu"), ("razor", "razor"), ("qiqi", "qiqi"), ("yaoyao", "yaoyao"), ("kirara", "kirara"), ("kaveh", "kaveh"), ("amber", "amber"), ("dmc-", "luminedendro"), ("travelerdendro", "luminedendro"), ("sourcewater-droplet", "luminehydro"), ("travelerhydro", "luminehydro"), ("travelerpyro", "luminepyro"), ("kachina", "kachina"), ("nefer", "nefer"), ("diluc", "diluc"), ("xinyan", "xinyan"), ("freminet", "freminet"), ("lynette", "lynette"), ("mika", "mika"), ("soulwind", "mika"), ("detector-buff", "mika"), ("heizou", "shikanoinheizou"), ("venti", "venti"), ("tartaglia", "tartaglia"), ("klee", "klee"), ("eula", "eula"), ("itto", "aratakiitto"), ("cyno", "cyno"), ("wanderer", "wanderer"), ("aloy", "aloy"), ("sigewinne", "sigewinne"), ("traveleranemo", "lumineanemo"), ("travelerelectro", "lumineelectro"), ("travelergeo", "luminegeo"), ("xianyun", "xianyun"), ("vodyanitsa", "vodyanitsa"), ("vesna", "vesna"), ("lohen", "lohen"), ("aurous-blaze", "yoimiya"),
        ("abundance-amulet", "lumineelectro"), ("amc-c2", "lumineanemo"), ("geo-traveler-c1", "luminegeo"), ("bell", "thebell"),
        ("blade-of-the-daylight-hours", "athameartis"), ("breezeborne", "breezebornerefrain"),
        ("calamity-consummation", "calamityqueller"), ("canopy-favor", "fangofthemountainking"), ("cashflow", "cashflowsupervision"),
        ("fractured-halo", "fracturedhalo"), ("gest-of-the-mighty-wolf", "gestofthemightywolf"), ("harbinger", "harbingerofdawn"),
        ("heartstrings", "silvershowerheartstrings"), ("jade-cutter", "primordialjadecutter"), ("jadefall", "jadefallssplendor"),
        ("kaguras-verity", "kagurasverity"), ("lost-prayer", "lostprayertothesacredwinds"), ("maelstrom", "hymnofthemaelstrom"),
        ("mistsplitter", "mistsplitterreforged"), ("nightweavers", "nightweaverslookingglass"), ("ning-", "ningguang"),
        ("nocturne-", "nocturnescurtaincall"), ("pathfinders-light", "angelosheptades"), ("pf-", "paleflame"), ("pines-", "songofbrokenpines"),
        ("polar-star", "polarstar"), ("reliquary-", "reliquaryoftruth"), ("ring-of-yaxche", "ringofyaxche"), ("scion", "scionoftheblazingsun"),
        ("sharpshooter", "sharpshootersoath"), ("starsealed", "starsealededict"), ("stirring-dawn-breeze", "thedaybreakchronicles"),
        ("sunny-morning", "sunnymorningsleepin"), ("symphonist", "symphonistofscents"), ("thundering-pulse", "thunderingpulse"),
        ("twilight-", "fadingtwilight"), ("whitelake-frostfeather", "whitelakefrostfeather"), ("eternalflow", "tomeoftheeternalflow"),
        ("beacon-of-the-reed-sea", "beaconofthereedsea"), ("amos", "amosbow"), ("alleyflash", "thealleyflash"), ("vvpyro", "viridescentvenerer"),
        ("vvhydro", "viridescentvenerer"), ("vvelectro", "viridescentvenerer"), ("vvcryo", "viridescentvenerer"),
    ];
    let c = &*CATALOG;
    // a key that begins with the full name of its source needs no line above
    let own = || c.sets.keys().chain(c.weapons.keys()).chain(c.characters.keys()).filter(|k| id.starts_with(k.as_str())).max_by_key(|k| k.len());
    FROM.iter().find(|x| id.starts_with(x.0)).map(|x| x.1).or_else(|| own().map(String::as_str))
}

fn named(id: &str, en: bool) -> Option<String> {
    let c = &*CATALOG;
    const RESONANCE: [(&str, &str); 7] = [("cryo", "Крио"), ("pyro", "Пиро"), ("electro", "Электро"), ("hydro", "Гидро"), ("anemo", "Анемо"), ("dendro", "Дендро"), ("geo", "Гео")];
    if let Some((e, "" | "-cd" | "-hpp" | "-50" | "-30" | "-20")) = id.split_once("-res") {
        if let Some((_, ru)) = RESONANCE.iter().find(|x| x.0 == e) {
            return Some(if en { format!("{}{} Resonance", e[..1].to_uppercase(), &e[1..]) } else { format!("Резонанс {ru}") });
        }
    }
    if id.starts_with("polestar-field") {
        return Some(if en { "Polestar Field" } else { "Поле Полярной звезды" }.into());
    }
    if id.starts_with("ascendant-gleam") {
        return Some(if en { "Ascendant Gleam" } else { "Знак луны" }.into());
    }
    if id.starts_with("traveler-story") {
        return Some(if en { "Traveler, story quests" } else { "Путешественник, задания историй" }.into());
    }
    for (k, en_name, ru) in [("superconduct", "Superconduct", "Сверхпроводник"), ("royal", "Royal weapon", "Королевское оружие"), ("golden-majesty", "Golden Majesty", "Золотое величие")] {
        if id.starts_with(k) {
            return Some(if en { en_name } else { ru }.into());
        }
    }
    let key = source_key(id)?;
    if let Some(x) = c.weapons.get(key) {
        return Some(if en { &x.en } else { &x.name }.clone());
    }
    if let Some(x) = c.sets.get(key) {
        return Some(format!("{} ({})", if en { &x.en } else { &x.name }, if id.ends_with("2pc") { 2 } else { 4 }));
    }
    const TALENT: [(&str, &str); 40] = [
        ("alyosha-hunters-precision", "skill"), ("alyosha-ssc", "passive"), ("aloy-strong-strike", "a4"), ("aloy-", "skill"), ("arlecchino-passive", "passive"),
        ("beidouc6", "c6"), ("bennett-field", "burst"), ("chongyun-field", "a1"), ("cyno-together-we-rise", "c1"), ("eula-icewhirl", "skill"),
        ("fischl-hexerei", "upgrade"), ("ganyu-field", "a4"), ("paramita", "skill"), ("precise-movement", "a1"), ("warming-up", "a4"), ("kleec2", "c2"),
        ("kokomi-passive", "passive"), ("lohen-hexerei", "upgrade"), ("abundance-amulet", "skill"), ("light-for-the-frosty-night", "a1"), ("detector-buff", "a1"),
        ("soulwind", "skill"), ("mizuki-revelation", "upgrade"), ("mizuki-swirl-buff", "skill"), ("mona-hexerei", "upgrade"), ("mona-omen", "burst"), ("nefer-veils", "burst"),
        ("ning-screen", "a4"), ("prune-hex", "upgrade"), ("prune-tolling-rally", "a4"), ("qiqi-revelation", "upgrade"), ("razor-sigil", "skill"), ("sara-attack-buff", "skill"),
        ("sigewinne-bubble-tier", "skill"), ("rainbow-crash", "a1"), ("diligent-refinement", "c4"), ("venti-secret-rite", "upgrade"), ("zhongli-", "skill"),
        ("aurous-blaze", "burst"), ("haunted-night-oriole-song", "burst"),
    ];
    let known = |w: &str| Some(match w {
        "a1" => ["а1", "A1"],
        "a4" => ["а4", "A4"],
        "c1" => ["С1", "C1"],
        "c2" => ["С2", "C2"],
        "c4" => ["С4", "C4"],
        "c6" => ["С6", "C6"],
        "burst" | "q" | "dream" => ["взрыв", "burst"],
        "skill" | "kenosis" | "e" => ["навык", "skill"],
        "passive" => ["пассивный талант", "passive"],
        "upgrade" => ["усиление", "upgrade"],
        "theosis" => ["а1", "A1"],
        _ => return None,
    });
    // most keys say the talent by themselves
    let what = id.split('-').find_map(known).or_else(|| known(TALENT.iter().find(|x| id.starts_with(x.0))?.1));
    let who = if en { c.characters.get(key).map_or(key, |x| x.en.as_str()) } else { character_name(key) };
    Some(match what {
        Some(w) => format!("{who}, {}", w[en as usize]),
        None => who.into(),
    })
}

pub fn meta() -> Value {
    let c = &*CATALOG;
    let en = |m: &'static HashMap<String, Item>, k: &'static str| m.get(k).map_or(k, |x| x.en.as_str());
    let name = |m: &'static HashMap<String, Item>, k: &'static str| m.get(k).map_or(k, |x| x.name.as_str());
    let rarity = |m: &HashMap<String, Item>, k: &str| m.get(k).map_or(0, |x| x.rarity);
    let character = |k: &&'static str| json!({"key": k, "name": character_name(k), "en": en(&c.characters, k), "element": c.characters.get(*k).map_or("", |x| x.element.as_str()), "class": class(kits::weapon_class(k)), "rarity": rarity(&c.characters, k)});
    let weapon = |k: &&'static str| {
        let params = match *k {
            "serpentspine" => json!({"stacks": 5}),
            // the leaf that carries the passive is picked up a second after it drops
            "forestregalia" | "moonpiercer" | "sapwoodblade" => json!({"pickup_delay": 60}),
            _ => json!({}),
        };
        json!({"key": k, "name": name(&c.weapons, k), "en": en(&c.weapons, k), "class": class(equip::weapon_class(k)), "rarity": rarity(&c.weapons, k), "refine": gear::refine(k).unwrap_or(1), "params": params})
    };
    json!({
        "characters": kits::CHARACTERS.iter().map(character).collect::<Vec<_>>(),
        "weapons": equip::WEAPONS.iter().map(weapon).collect::<Vec<_>>(),
        "sets": equip::SETS.iter().map(|k| json!({"key": k, "name": name(&c.sets, k), "en": en(&c.sets, k)})).collect::<Vec<_>>(),
        // every weapon and set in the game, for the user's inventory
        "arms": c.weapons.values().map(|x| json!({"key": x.key, "name": x.name, "en": x.en, "class": x.weapon, "rarity": x.rarity, "id": x.id})).collect::<Vec<_>>(),
        "suits": c.sets.values().map(|x| json!({"key": x.key, "name": x.name, "en": x.en})).collect::<Vec<_>>(),
        // the version of the game, and the upgrades a character may be without
        "game": ananke::game::CURRENT,
        "upgrades": ananke::game::UPGRADES.iter().map(|u| json!({"key": u.key, "en": u.name, "ru": u.ru, "characters": u.characters})).collect::<Vec<_>>(),
        // other character names known to gcsim
        "alias": TABLES.chars.iter().filter(|x| kits::CHARACTERS.contains(&x.1.as_str())).collect::<std::collections::BTreeMap<_, _>>(),
        // every character in the game: searchable even without teams yet
        "everyone": everyone(),
        // how many 3-4 star weapons of each class the team calculations do not try (five-star ones are not allowed in theory)
        "unknown": unknown(),
        "sands": SANDS, "goblet": GOBLET, "circlet": CIRCLET,
        "subs": SUBS.iter().map(|s| s.0).collect::<Vec<_>>(),
    })
}

fn everyone() -> Vec<Value> {
    let mut v: Vec<(String, String, &base::catalog::Item, i64)> = vec![];
    for (k, x) in &CATALOG.characters {
        let q = base::catalog::team_key(k);
        if !v.iter().any(|y| y.0 == q) {
            v.push((q.clone(), base::catalog::team_name(&q), x, base::rules::baseline(k)));
        }
    }
    v.sort_by(|a, b| a.1.cmp(&b.1));
    // the Traveler's twins share a team slot, see `team_name`
    let en = |k: &str| match k.strip_prefix("traveler") {
        Some(e) => CATALOG.characters.get(&format!("lumine{e}")).map(|x| x.en.replace("Lumine", "Traveler")),
        None => CATALOG.characters.get(k).map(|x| x.en.clone()),
    };
    v.into_iter().map(|(k, n, x, c)| json!({"key": k, "name": n, "en": en(&k), "element": x.element, "weapon": x.weapon, "rarity": x.rarity, "cons": c})).collect()
}

fn unknown() -> HashMap<&'static str, usize> {
    let mut out = HashMap::new();
    for w in CATALOG.weapons.values().filter(|w| (3..5).contains(&w.rarity) && gear::refine(&w.key).is_none()) {
        let c = match w.weapon.as_str() {
            "sword" => WeaponClass::Sword,
            "claymore" => WeaponClass::Claymore,
            "polearm" => WeaponClass::Spear,
            "bow" => WeaponClass::Bow,
            _ => WeaponClass::Catalyst,
        };
        *out.entry(class(Some(c))).or_default() += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A GOOD key is the English name without spaces and punctuation.
    #[test]
    fn keys_are_good_keys_in_lower_case() {
        // the page finds the user's things this way (`mine.js`)
        for x in CATALOG.characters.values().chain(CATALOG.weapons.values()).chain(CATALOG.sets.values()) {
            let good: String = x.en.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_lowercase();
            assert_eq!(good, x.key, "{}", x.en);
        }
    }

    /// Everything ananke supports is in the catalog, with the same elements and weapon types as in a fight.
    #[test]
    fn the_catalog_knows_everything_ananke_does() {
        let raw: Value = serde_json::from_str(base::catalog::SOURCE).unwrap();
        let of = |group: &str, k: &str| raw[group].as_array().unwrap().iter().find(|x| x["key"] == k).unwrap_or_else(|| panic!("{k} is not in the catalog")).clone();
        let kind = |c: Option<WeaponClass>| match c.unwrap() {
            WeaponClass::Sword => "sword",
            WeaponClass::Claymore => "claymore",
            WeaponClass::Spear => "polearm",
            WeaponClass::Bow => "bow",
            WeaponClass::Catalyst => "catalyst",
        };
        for k in kits::CHARACTERS {
            let x = of("characters", k);
            assert_eq!((x["element"].as_str().unwrap(), x["weapon"].as_str().unwrap()), (TABLES.char_elements[k].name(), kind(kits::weapon_class(k))), "{k}");
            assert!(character_name(k).chars().next().unwrap() >= 'Ё', "{k}: no Russian name");
        }
        for k in equip::WEAPONS {
            assert_eq!(of("weapons", k)["weapon"], kind(equip::weapon_class(k)), "{k}");
        }
        for k in equip::SETS {
            of("sets", k);
        }
    }

    /// The gcsim key and the source of every kit, without its tests.
    fn kit_sources() -> Vec<(String, String)> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ananke/src/sim/kits");
        let read = |name: &str| std::fs::read_to_string(dir.join(format!("{name}.rs"))).unwrap();
        let of = |line: &str| {
            let (key, file) = line.trim().strip_prefix('"')?.split_once("\" => &")?;
            Some((key.to_string(), read(file.split_once("::")?.0).split("#[cfg(test)]").next()?.to_string()))
        };
        let out: Vec<_> = read("mod").lines().filter_map(of).collect();
        assert_eq!(out.len(), kits::CHARACTERS.len());
        out
    }

    /// A kit that adds damage counted from a stat must say from which one, or the bonuses to that stat look useless.
    #[test]
    fn every_kit_with_flat_damage_names_its_stat() {
        for (k, src) in kit_sources() {
            assert!(!src.contains("flat_dmg") || crate::eval::flat_from(&k).is_some(), "{k} adds flat damage: name its stats in `flat_from`");
        }
    }

    /// A bonus of a character says which talent gives it.
    #[test]
    fn every_bonus_of_a_kit_names_its_talent() {
        let (mut seen, mut bad) = (0, vec![]);
        for (k, src) in kit_sources() {
            let calls = ["Mod::attack(", "Mod::stat(", "Mod::stat_const(", "Mod::react(", "Mod::new(", "_resist_mod(e, ", "_def_mod(e, "];
            for rest in calls.iter().flat_map(|c| src.split(c).skip(1)) {
                let arg = rest.trim_start().trim_start_matches("&format!(");
                let name: String = arg.chars().take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '_').collect();
                let value = |name: &str| Some(src.split_once(&format!("const {name}: &str = \""))?.1.split('"').next()?.to_string());
                let text = if name.is_empty() { arg.strip_prefix('"').and_then(|x| x.split('"').next()).map(String::from) } else { value(&name) };
                // the rest are variables and lists of keys
                let Some(mut id) = text else { continue };
                if let Some((first, end)) = id.strip_prefix('{').and_then(|x| x.split_once('}')) {
                    id = value(first).unwrap() + end;
                }
                if id.starts_with("traveler-story") {
                    continue;
                }
                seen += 1;
                if !source_en(&id).is_some_and(|x| x.contains(", ")) {
                    bad.push((k.clone(), id));
                }
            }
        }
        assert!(seen > 300, "{seen}");
        assert!(bad.is_empty(), "without a talent in `named`: {bad:?}");
    }
}
