//! Вариант — отряд, сборка и ротация в том виде, в каком их правит страница. Туда и обратно — конфиг gcsim.

use std::collections::BTreeMap;

use ananke::game::{Game, upgraded, upgrades};
use ananke::gcsl::{self, config};
use pronoia::search::beam;
use pronoia::search::measure::Measure;
use pronoia::search::ready::unfold;
use pronoia::build::{Art, TeamConfig};
use pronoia::kqms::{CIRCLET, GOBLET, SANDS};
use serde::{Deserialize, Serialize};

pub const ROUNDS: usize = 6;
pub const SLOTS: usize = 4;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    pub key: String,
    pub count: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Character {
    pub key: String,
    pub cons: i64,
    pub talents: [i64; 3],
    pub weapon: String,
    pub refine: i64,
    /// Параметры оружия, например стаки.
    #[serde(default)]
    pub params: BTreeMap<String, i64>,
    pub sets: Vec<Piece>,
    pub sands: String,
    pub goblet: String,
    pub circlet: String,
    /// Свободные роллы по порядку [`pronoia::kqms::SUBS`].
    pub free: [u8; 10],
    /// Level and its cap, which depends on the ascension; of the character and of the weapon.
    #[serde(default = "top", skip_serializing_if = "is_top")]
    pub level: [i64; 2],
    #[serde(default = "top", skip_serializing_if = "is_top")]
    pub arm: [i64; 2],
    /// Sums of the stats of real artifacts, by gcsl names. They replace the standard ones: the main stats and the rolls
    /// above are only kept for a return to them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<BTreeMap<String, f64>>,
    /// Upgrades the character does not have, by the keys of [`ananke::game::UPGRADES`]. Usually none: everything is opened.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub off: Vec<String>,
    /// Does the character of an own team follow the user's inventory? Absent: nobody has chosen. Only the page uses it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linked: Option<bool>,
    /// What the team has picked for a linked character out of the user's inventory. Only the page uses it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picked: Option<Picked>,
}

/// Owned things by what they are; an absent one means "as worn".
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Picked {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weapon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifacts: Option<Vec<String>>,
}

pub const TOP: [i64; 2] = [90, 90];
fn top() -> [i64; 2] {
    TOP
}
fn is_top(x: &[i64; 2]) -> bool {
    *x == TOP
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Model {
    #[serde(alias = "heroes")]
    pub characters: Vec<Character>,
    /// Круги короткой записью (`flins burst?` — взрыв, если готов); пусто — ротации ещё нет.
    #[serde(alias = "circles")]
    pub rounds: Vec<String>,
    /// Без энергии: пусто на старте, враги её не дают.
    pub dry: bool,
    /// The enemy has as much HP as the team deals in one fight, not always full HP (docs/v1.md). Only own teams: the Base refuses it.
    /// It is not a part of the config.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hp: bool,
    /// The version of the game to play by; without it, the current one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game: Option<Game>,
    /// All rotations of an own team in the user's order, if there are several or something is said about the only one. Only the page uses them: a fight plays `rounds`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rotations: Vec<Named>,
}

/// One of the rotations of a team. The chosen one has no rounds here: they are the `rounds` of the model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Named {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rounds: Option<Vec<String>>,
    /// The saved version, while the rounds have changes that are not saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saved: Option<Vec<String>>,
}

impl Character {
    fn art(&self) -> Result<Art, String> {
        let at = |v: &[&str], k: &str| v.iter().position(|x| *x == k).map(|i| i as u8).ok_or_else(|| format!("{}: нет основной характеристики «{k}»", self.key));
        let a = Art { sands: at(&SANDS, &self.sands)?, goblet: at(&GOBLET, &self.goblet)?, circlet: at(&CIRCLET, &self.circlet)?, free: self.free };
        if a.valid() {
            return Ok(a);
        }
        let n: u32 = self.free.iter().map(|&x| x as u32).sum();
        Err(if n != 20 { format!("{}: свободных бросков {n}, а должно быть 20", self.key) } else { format!("{}: в одной характеристике бросков больше предела", self.key) })
    }
}

/// The line with the sums of real artifacts.
fn own_line(name: &str, own: &BTreeMap<String, f64>) -> Result<String, String> {
    let mut out = format!("{name} add stats");
    for (k, v) in own {
        if gcsl::names::Stat::from_name(k).is_none() || !v.is_finite() {
            return Err(format!("{name}: bad stat {k}={v}"));
        }
        out += &format!(" {k}={v}");
    }
    // the line must be there even without artifacts
    Ok(out + if own.is_empty() { " hp=0;" } else { ";" })
}

/// Имя из конфига или со страницы: только буквы и цифры, чтобы в конфиг не попало ничего лишнего.
fn word(s: &str) -> Result<&str, String> {
    if !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') { Ok(s) } else { Err(format!("недопустимое имя «{s}»")) }
}

impl Model {
    /// Сборка и условия — всё, что до `active`.
    pub fn head(&self) -> Result<String, String> {
        if self.characters.is_empty() || self.characters.len() > SLOTS {
            return Err(format!("в отряде должно быть от одного до четырёх персонажей, а в нём {}", self.characters.len()));
        }
        let mut out = String::new();
        for (i, h) in self.characters.iter().enumerate() {
            let n = word(&h.key)?;
            if self.characters[..i].iter().any(|x| x.key == h.key) {
                return Err(format!("{n} в отряде дважды"));
            }
            let [a, b, c] = h.talents;
            // a saved team may name an upgrade that is not one for this character: they play as they are
            let off = upgrades(&h.key).filter(|u| h.off.iter().any(|x| x == u.key));
            let p: Vec<String> = self.dry.then(|| "start_energy=0".to_string()).into_iter().chain(off.map(|u| format!("{}=0", u.key))).collect();
            let special = if p.is_empty() { String::new() } else { format!(" +params=[{}]", p.join(",")) };
            out += &format!("{n} char lvl={}/{} cons={} talent={a},{b},{c}{special};\n", h.level[0], h.level[1], h.cons);
            let p: Vec<String> = h.params.iter().map(|(k, v)| Ok(format!("{}={v}", word(k)?))).collect::<Result<_, String>>()?;
            let p = if p.is_empty() { String::new() } else { format!(" +params=[{}]", p.join(",")) };
            out += &format!("{n} add weapon=\"{}\" refine={} lvl={}/{}{p};\n", word(&h.weapon)?, h.refine, h.arm[0], h.arm[1]);
            for s in &h.sets {
                out += &format!("{n} add set=\"{}\" count={};\n", word(&s.key)?, s.count);
            }
            match &h.own {
                Some(own) => out += &format!("{}\n\n", own_line(n, own)?),
                None => {
                    let (m, s) = h.art()?.lines(n);
                    out += &format!("{m}\n{s}\n\n");
                }
            }
        }
        let game = self.game.map_or(String::new(), |g| format!(" game=\"{g}\""));
        out += &format!("options swap_delay=12 iteration=1000{game};\n");
        out += "target lvl=105 resist=0.1 radius=2 pos=0,2.4 hp=99999999999;\n";
        if !self.dry {
            out += "energy every interval=600,601 amount=1;\n";
        }
        Ok(out + "\n")
    }

    /// Конфиг целиком. Без ротации — с одной лишь строкой `active`: такой годится началом поиска, но не для боя.
    pub fn text(&self) -> Result<String, String> {
        self.program(ROUNDS)
    }

    /// The config with only the first `n` rounds, such as to count what stands in them.
    pub fn program(&self, n: usize) -> Result<String, String> {
        let head = self.head()?;
        let lines: Vec<String> = self.rounds.iter().map(|c| c.replace(['\n', '\r'], " ").trim().trim_end_matches(';').trim().to_string()).collect();
        if lines.iter().all(|c| c.is_empty()) {
            return Ok(format!("{head}active {};\n", self.characters[0].key));
        }
        if lines.len() != ROUNDS || lines.iter().any(|c| c.is_empty()) {
            return Err(format!("в ротации должно быть ровно {ROUNDS} непустых кругов"));
        }
        let mut words = lines[0].split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty());
        let mut who = words.next().unwrap_or("");
        if who == "if" {
            // a round that begins with a condition: whoever it names first is on the field
            who = words.find(|w| self.characters.iter().any(|h| h.key == alias(w))).unwrap_or(who);
        }
        let first = alias(who);
        if !self.characters.iter().any(|h| h.key == first) {
            return Err(format!("первый круг должен начинаться с персонажа отряда, а не с «{who}»"));
        }
        let counts = lines.iter().any(|c| asks_round(c));
        let line = |(i, c): (usize, &String)| (if counts { count(i) } else { String::new() }) + &unfold(&if c.ends_with('}') { c.clone() } else { format!("{c};") }) + "\n";
        Ok(format!("{head}active {first};\n{}", lines.iter().take(n).enumerate().map(line).collect::<String>()))
    }

    pub fn has_rotation(&self) -> bool {
        self.rounds.len() == ROUNDS && self.rounds.iter().all(|c| !c.trim().is_empty())
    }

    /// Ротация для этого отряда: в ней только свои герои, и каждый хоть раз выходит. После замены или добавления героя
    /// прежняя ротация такой быть перестаёт.
    pub fn fits(&self) -> bool {
        // круг с условиями и циклами разберёт сам бой
        let who = |e: &str| (!e.contains(['{', '}', '('])).then(|| alias(e.split_whitespace().next().unwrap_or("")));
        let all: Vec<Option<String>> = self.rounds.iter().flat_map(|c| c.split(';')).filter(|e| !e.trim().is_empty()).map(who).collect();
        let odd = self.rounds.iter().any(|c| c.contains('{'));
        self.has_rotation() && (odd || all.iter().flatten().all(|k| self.characters.iter().any(|h| h.key == *k)) && self.characters.iter().all(|h| all.iter().flatten().any(|k| *k == h.key)))
    }

    pub fn parse(src: &str) -> Result<Model, String> {
        let (cfg, _) = gcsl::parse(src).map_err(|e| format!("строка {}: {}", e.line, e.msg))?;
        if cfg.characters.is_empty() {
            return Err("в конфиге нет персонажей".into());
        }
        let (team, arts) = TeamConfig::mixed(src);
        let characters = cfg.characters.iter().map(|c| character(c, &team, &arts)).collect::<Result<Vec<_>, String>>()?;
        let dry = cfg.characters.iter().all(|c| c.params.get("start_energy") == Some(&0)) && !cfg.energy.active;
        let mut rounds: Vec<String> = beam::lines(src).into_iter().enumerate().map(|(i, c)| c.strip_prefix(&count(i)).map(str::to_string).unwrap_or(c)).collect();
        // циклы, функции и всё, что записано не шестью строками, — тем, что программа сыграла.
        // Six lines with whole conditions inside are kept: that is how a team with conditions is written out
        let plain = rounds.len() == ROUNDS && rounds.iter().all(|c| whole(c));
        if !plain && !rounds.is_empty() {
            rounds = Measure::new(2400 * ROUNDS as i32, ROUNDS as u32).rounds(src).map_err(|e| format!("ротация не сыгралась: {e}"))?;
        }
        Ok(Model { characters, rounds: rounds.iter().map(|c| canonical(c)).collect(), dry, hp: false, game: cfg.settings.game, rotations: vec![] })
    }
}

/// Полное имя героя по любому его имени в gcsim.
pub fn alias(name: &str) -> String {
    ananke::gcsl::names::TABLES.chars.get(name).cloned().unwrap_or_else(|| name.to_string())
}

/// Conditions may ask for the number of the round, 1 to 6: `if is_even(round) { … }`. The program sets it before every round.
fn count(i: usize) -> String {
    format!("{}round = {}; ", if i == 0 { "let " } else { "" }, i + 1)
}

fn asks_round(c: &str) -> bool {
    c.split(|x: char| !x.is_ascii_alphanumeric() && x != '_' && x != '.').any(|w| w == "round")
}

/// Is this line a round by itself: every brace is closed in it, and it declares nothing and does not loop for ever?
fn whole(c: &str) -> bool {
    let mut depth = 0;
    for x in c.chars() {
        depth += (x == '{') as i32 - (x == '}') as i32;
        if depth < 0 {
            return false;
        }
    }
    let words: Vec<&str> = c.split(|x: char| !x.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect();
    depth == 0 && !words.iter().any(|w| ["let", "fn", "for", "switch", "break", "continue", "return"].contains(w)) && !words.windows(2).any(|w| w == ["while", "1"])
}

/// Круг с полными именами героев.
fn canonical(c: &str) -> String {
    if c.contains('{') {
        return c.to_string();
    }
    let one = |e: &str| match e.split_once(' ') {
        Some((w, r)) if !w.contains('(') => format!("{} {r}", alias(w)),
        _ => e.to_string(),
    };
    c.split(';').map(str::trim).filter(|e| !e.is_empty()).map(one).collect::<Vec<_>>().join("; ")
}

fn character(c: &config::Character, team: &TeamConfig, arts: &[Art]) -> Result<Character, String> {
    if c.random_substats.is_some() || !c.react_bonus.is_empty() {
        return Err(format!("{}: random substats and reaction bonuses are not supported", c.key));
    }
    // stats written in any other way are taken as they are
    let i = team.at.iter().position(|a| alias(&a.0) == c.key).ok_or_else(|| format!("{}: нет строк add stats", c.key))?;
    let own = team.fixed[i].is_some().then(|| gcsl::names::STATS.iter().zip(c.stats).filter(|x| x.1 != 0.0).map(|(k, v)| (k.to_string(), v)).collect());
    let m = arts[i].mains();
    Ok(Character {
        key: c.key.clone(),
        cons: c.cons,
        talents: c.talents,
        weapon: c.weapon.key.clone(),
        refine: c.weapon.refine,
        params: c.weapon.params.clone(),
        sets: c.sets.iter().map(|(k, n)| Piece { key: k.clone(), count: *n }).collect(),
        sands: m[2].into(),
        goblet: m[3].into(),
        circlet: m[4].into(),
        free: arts[i].free,
        level: [c.level, c.max_level],
        arm: [c.weapon.level, c.weapon.max_level],
        own,
        off: upgrades(&c.key).filter(|u| !upgraded(&c.params, u.key)).map(|u| u.key.to_string()).collect(),
        linked: None,
        picked: None,
    })
}
