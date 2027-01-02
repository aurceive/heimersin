//! The marks "does not change the rotation" (`search/steady.rs`) against fights.

use ananke::sim::equip::weapon_class;
use pronoia::gear::{characters, with_weapon, worn};
use pronoia::search::steady::{How, WEAPONS, course, level_only, steady, suit, suit_own_hp};
use rayon::prelude::*;

fn config(team: &str) -> String {
    std::fs::read_to_string(format!("{}/../../rotations/{team}/best.txt", env!("CARGO_MANIFEST_DIR"))).expect("config")
}

/// The config with another constellation of one character.
fn with_cons(src: &str, who: &str, n: i64) -> String {
    let line = src.lines().find(|l| l.starts_with(&format!("{who} char "))).expect("character");
    let old = line.split_whitespace().find(|w| w.starts_with("cons=")).expect("cons");
    src.replacen(line, &line.replacen(old, &format!("cons={n}"), 1), 1)
}

/// Maximum HP moves the moment when somebody crosses a share of it. Only next to Bennett C2 and Furina does it reach the energy.
const HP: [&str; 3] = ["primordialjadecutter", "blacktassel", "recurvebow"];

/// Whoever holds them, all marked weapons of a class give one course of the fight, whatever the refinement.
#[test]
fn marked_weapons_keep_the_course() {
    for w in WEAPONS {
        assert!(weapon_class(w).is_some(), "{w}");
    }
    let mut jobs = vec![];
    for team in ["national", "hutao", "flins", "raiden", "mitya", "varka", "nilou", "yelan"] {
        let src = config(team);
        for who in characters(&src) {
            let class = weapon_class(&worn(&src, &who, "weapon").unwrap());
            let all: Vec<&str> = WEAPONS.into_iter().filter(|w| class.is_some() && weapon_class(w) == class && !(team == "hutao" && HP.contains(w))).collect();
            jobs.extend(all.iter().skip(1).map(|w| (team, src.clone(), who.clone(), all[0], *w)));
        }
    }
    assert!(jobs.len() > 150, "{}", jobs.len());
    let bad: Vec<String> = jobs
        .par_iter()
        .filter(|(_, src, who, a, b)| course(&with_weapon(src, who, a, 1).unwrap()).unwrap() != course(&with_weapon(src, who, b, 5).unwrap()).unwrap())
        .map(|(team, _, who, a, b)| format!("{team}: {who}, {a} and {b}"))
        .collect();
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn talent_levels() {
    assert!(level_only("xiangling", 3, 2) && level_only("raidenshogun", 4, 5) && level_only("nahida", 1, 1));
    assert!(!level_only("raidenshogun", 2, 3) && !level_only("nahida", 4, 5));
    assert!(!level_only("xiangling", 3, 4) && !level_only("xiangling", 2, 5));
}

/// What gives energy or lasts longer is never taken for steady, in either direction; nor is a mark that this team refutes.
#[test]
fn the_rest_is_not_steady() {
    let src = config("national");
    let (lance, tassel) = (with_weapon(&src, "xiangling", "favoniuslance", 5).unwrap(), with_weapon(&src, "xiangling", "whitetassel", 5).unwrap());
    assert!(!steady(&lance, &tassel).unwrap() && !steady(&tassel, &lance).unwrap());
    // the course of the old rotation is the same here, but a new one could use the shorter Pyronado
    assert!(!steady(&src, &with_cons(&src, "xiangling", 3)).unwrap());
    assert!(steady(&with_cons(&src, "xiangling", 2), &with_cons(&src, "xiangling", 3)).unwrap());
    // Furina heals more, and Bennett C2 has more energy recharge at low HP
    let src = with_cons(&config("hutao"), "furina", 2);
    assert!(level_only("furina", 2, 3) && !steady(&src, &with_cons(&src, "furina", 3)).unwrap());
    let (dull, jade) = (with_weapon(&src, "bennett", "dullblade", 1).unwrap(), with_weapon(&src, "bennett", "primordialjadecutter", 1).unwrap());
    assert!(!steady(&dull, &jade).unwrap());
}

/// Without a search: a marked swap keeps the rotation, any other takes the best of the known ones.
#[test]
fn the_best_known_rotation() {
    let src = config("varka");
    let at = src.find("\nactive ").unwrap();
    // a worse rotation: nobody casts a burst
    let worse = format!("{}{}", &src[..at], src[at..].replace("varka skill, attack:1, charge", "varka attack:1, charge, skill"));
    let a = with_weapon(&worse, "varka", "wolfsgravestone", 1).unwrap();
    let b = with_weapon(&worse, "varka", "blackcliffslasher", 5).unwrap();
    let (text, how) = suit(&a, &b, std::slice::from_ref(&src), 0.0, 1).unwrap();
    assert_eq!((text.as_str(), how), (b.as_str(), How::Kept));
    // with an enemy that loses HP Wolf's Gravestone has a moment to use, and the mark does not hold
    assert_eq!(suit_own_hp(&a, &b, std::slice::from_ref(&src), 0.0, 1).unwrap(), (with_weapon(&src, "varka", "blackcliffslasher", 5).unwrap(), How::Known));
    // nobody else here looks at the HP
    let d = with_weapon(&worse, "varka", "wastergreatsword", 1).unwrap();
    assert_eq!(suit_own_hp(&d, &b, std::slice::from_ref(&src), 0.0, 1).unwrap(), (b.clone(), How::Kept));
    let c = with_weapon(&worse, "varka", "gestofthemightywolf", 1).unwrap();
    let (text, how) = suit(&a, &c, std::slice::from_ref(&src), 0.0, 1).unwrap();
    assert_eq!((text, how), (with_weapon(&src, "varka", "gestofthemightywolf", 1).unwrap(), How::Known));
}
