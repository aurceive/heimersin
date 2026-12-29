//! What the game is: its version, and the upgrades of old characters that a player may have or not have. How to use both and
//! what to do when the game changes: docs/game-versions.md.
//!
//! It has nothing to do with [`crate::VERSION`]: that one grows when our program gives another number for the same game.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A version of the game: `7.3` is released, `7.4 v2` is the second build of a beta. A beta comes before its release.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Game {
    major: u8,
    minor: u8,
    /// The build of the beta; [`RELEASE`] for the released version.
    build: u8,
}

const RELEASE: u8 = u8::MAX;

impl Game {
    pub const fn new(major: u8, minor: u8) -> Game {
        Game { major, minor, build: RELEASE }
    }
    pub const fn beta(major: u8, minor: u8, build: u8) -> Game {
        Game { major, minor, build }
    }
    pub fn released(self) -> bool {
        self.build == RELEASE
    }
}

impl fmt::Display for Game {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)?;
        if self.released() { Ok(()) } else { write!(f, " v{}", self.build) }
    }
}

impl FromStr for Game {
    type Err = String;
    fn from_str(s: &str) -> Result<Game, String> {
        let read = || {
            let (version, build) = match s.split_once(" v") {
                Some((v, b)) => (v, b.parse().ok().filter(|b| *b != RELEASE)?),
                None => (s, RELEASE),
            };
            let (major, minor) = version.split_once('.')?;
            Some(Game { major: major.parse().ok()?, minor: minor.parse().ok()?, build })
        };
        // one version has one spelling: it is a part of the ids of calculations
        read().filter(|g| g.to_string() == s).ok_or_else(|| format!("\"{s}\" is not a version of the game: write 7.3 or 7.4 v2"))
    }
}

impl Serialize for Game {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}
impl<'de> Deserialize<'de> for Game {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Game, D::Error> {
        String::deserialize(d)?.parse().map_err(serde::de::Error::custom)
    }
}

/// The version a fight is played by unless it names another: the newest released one that ananke knows.
pub const CURRENT: Game = Game::new(7, 3);
/// The version of the oldest calculations of the base: they were stored before versions were.
pub const FIRST: Game = Game::new(7, 3);
/// The versions whose data ananke has, from the oldest. Any other stops the fight: its numbers would be made up.
#[cfg(not(test))]
pub const KNOWN: &[Game] = &[CURRENT];

/// How a character, a weapon or a set changed between the versions of [`KNOWN`]. What is not listed is the same in all of them.
pub struct Change {
    /// The key of the character, the weapon or the set.
    pub key: &'static str,
    /// The version it appeared in, if that is later than the oldest known one.
    pub came: Option<Game>,
    /// The versions that changed it, from the oldest.
    pub changed: &'static [Game],
}

#[cfg(not(test))]
pub const CHANGES: &[Change] = &[];

// an invented future, so that the rules are tested before the game changes
#[cfg(test)]
pub const KNOWN: &[Game] = &[CURRENT, Game::beta(99, 0, 1), Game::beta(99, 0, 2), Game::new(99, 0)];
#[cfg(test)]
pub const CHANGES: &[Change] = &[
    Change { key: "aloy", came: Some(Game::beta(99, 0, 1)), changed: &[] },
    Change { key: "amber", came: None, changed: &[Game::beta(99, 0, 2)] },
];

fn change(key: &str) -> Option<&'static Change> {
    CHANGES.iter().find(|c| c.key == key)
}

/// Whether the change of `key` made in `at` is in force in the version `game`. A kit asks this where its versions differ. An unlisted
/// change is an error of the code: the base would not know that its numbers are old.
pub fn changed(key: &str, at: Game, game: Game) -> bool {
    assert!(change(key).is_some_and(|c| c.changed.contains(&at)), "{key}: the change of {at} is not in CHANGES");
    game >= at
}

/// The change in force: which data `key` has in this version. Nothing is what it has been from the start.
fn data(key: &str, game: Game) -> Option<Game> {
    change(key)?.changed.iter().rev().find(|c| **c <= game).copied()
}

/// Whether the fight can be played by this version.
pub fn check<'a>(game: Game, keys: impl IntoIterator<Item = &'a str>) -> Result<(), String> {
    if !KNOWN.contains(&game) {
        return Err(format!("no data of game version {game}"));
    }
    match keys.into_iter().find_map(|k| Some((k, change(k)?.came.filter(|c| game < *c)?))) {
        Some((k, came)) => Err(format!("{k} is not in game version {game}: it came in {came}")),
        None => Ok(()),
    }
}

/// Whether these things are the same in two versions: then a fight between them gives the same number in both.
pub fn same<'a>(a: Game, b: Game, keys: impl IntoIterator<Item = &'a str>) -> bool {
    a == b || keys.into_iter().all(|k| data(k, a) == data(k, b))
}

/// What of these things is not as in [`FIRST`], for the id of a calculation: `amber 99.0 v2`. Calculations on equal data have one id
/// whatever their versions, and the ids from before versions stay.
pub fn marks<'a>(game: Game, keys: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut v: Vec<String> = keys.into_iter().filter(|k| data(k, game) != data(k, FIRST)).map(|k| format!("{k} {}", data(k, game).map_or("first".into(), |g| g.to_string()))).collect();
    v.sort();
    v.dedup();
    v
}

/// An upgrade that the game gave to old characters after their release: the player opens it for every character by a quest. All
/// characters have it unless a parameter of their line turns it off: `mona char … +params=[hexerei=0]`.
pub struct Upgrade {
    /// The name of the parameter.
    pub key: &'static str,
    pub name: &'static str,
    pub ru: &'static str,
    /// Those who were released without it and got it later. Durin or Varka came with Hexerei as a part of their kit, so there is no
    /// other variant of them to switch to, and they are not here.
    pub characters: &'static [&'static str],
}

pub const HEXEREI: &str = "hexerei";
pub const REVELATION: &str = "revelation";

pub const UPGRADES: &[Upgrade] = &[
    Upgrade {
        key: HEXEREI,
        name: "Hexerei",
        ru: "Ведьмовство",
        characters: &["klee", "venti", "mona", "fischl", "sucrose", "razor"],
    },
    Upgrade {
        key: REVELATION,
        name: "Witch's Revelation",
        ru: "Пророчество ведьмы",
        characters: &["yaemiko", "cyno", "wriothesley", "qiqi", "yumemizukimizuki", "diona"],
    },
];

pub fn upgrades(character: &str) -> impl Iterator<Item = &'static Upgrade> {
    UPGRADES.iter().filter(move |u| u.characters.contains(&character))
}

/// Whether the character has the upgrade, by the parameters of their line in the config.
pub fn upgraded(params: &BTreeMap<String, i64>, key: &str) -> bool {
    params.get(key).is_none_or(|v| *v != 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{Flags, Sim};

    #[test]
    fn a_beta_comes_before_its_release() {
        let v: Vec<Game> = ["7.3", "7.4 v1", "7.4 v2", "7.4 v10", "7.4", "7.10"].iter().map(|s| s.parse().unwrap()).collect();
        assert!(v.windows(2).all(|w| w[0] < w[1]));
        assert_eq!((v[2], v[2].to_string().as_str()), (Game::beta(7, 4, 2), "7.4 v2"));
        for s in ["", "7", "7.4v2", "7.4-v2", "7.4 v", "7.04", "7.4 v255", "7.4 v2 ", "luna"] {
            assert!(s.parse::<Game>().is_err(), "{s}");
        }
    }

    #[test]
    fn the_lists_are_in_order() {
        let sorted = |v: &[Game]| v.windows(2).all(|w| w[0] < w[1]);
        assert!(sorted(KNOWN) && KNOWN.contains(&CURRENT) && KNOWN.contains(&FIRST) && CURRENT.released());
        for c in CHANGES {
            assert!(sorted(c.changed) && c.changed.iter().chain(&c.came).all(|g| KNOWN.contains(g)), "{}", c.key);
        }
        for k in UPGRADES.iter().flat_map(|u| u.characters) {
            assert!(crate::sim::kits::CHARACTERS.contains(k), "{k}");
        }
    }

    /// Those who came with the mechanic have no variant without it.
    #[test]
    fn only_a_later_gift_is_an_upgrade() {
        let keys = |c: &str| upgrades(c).map(|u| u.key).collect::<Vec<_>>();
        for c in ["durin", "varka", "nicole", "prune", "lohen", "sandrone"] {
            assert!(keys(c).is_empty(), "{c}");
        }
        assert_eq!((keys("mona"), keys("yaemiko")), (vec![HEXEREI], vec![REVELATION]));
    }

    #[test]
    fn only_what_changed_is_another_calculation() {
        let (v1, v2, out) = (Game::beta(99, 0, 1), Game::beta(99, 0, 2), Game::new(99, 0));
        assert!(!changed("amber", v2, v1) && changed("amber", v2, v2) && changed("amber", v2, out));
        assert!(same(CURRENT, v1, ["amber", "lisa"]) && !same(CURRENT, v2, ["amber", "lisa"]) && same(v2, out, ["amber"]));
        assert!(same(CURRENT, out, ["lisa"]));
        assert_eq!(marks(v1, ["lisa", "amber"]), Vec::<String>::new());
        assert_eq!(marks(out, ["lisa", "amber"]), ["amber 99.0 v2"]);
    }

    #[test]
    #[should_panic(expected = "not in CHANGES")]
    fn a_change_must_be_listed() {
        changed("lisa", Game::new(99, 0), CURRENT);
    }

    #[test]
    fn a_fight_names_its_version() {
        let sim = |who: &str, options: &str| {
            let text = format!("{who} char lvl=90/90 cons=0 talent=9,9,9;\n{who} add weapon=\"rust\" refine=1 lvl=90/90;\noptions swap_delay=12{options};\ntarget lvl=100 resist=0.1 pos=0,2;\nactive {who};\n");
            let (cfg, _) = crate::gcsl::parse(&text).map_err(|e| e.to_string())?;
            Sim::new(&cfg, Flags::default()).map(|s| s.game)
        };
        assert_eq!(sim("amber", ""), Ok(CURRENT));
        assert_eq!(sim("amber", " game=\"99.0 v2\""), Ok(Game::beta(99, 0, 2)));
        assert!(sim("amber", " game=\"99.1\"").unwrap_err().contains("no data"));
        assert!(sim("amber", " game=\"new\"").unwrap_err().contains("is not a version"));
        assert!(sim("aloy", "").unwrap_err().contains("came in 99.0 v1"));
        assert_eq!(sim("aloy", " game=\"99.0\""), Ok(Game::new(99, 0)));
    }
}
