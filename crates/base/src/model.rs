//! Вариант — отряд, сборка и ротация в том виде, в каком их правит страница. Туда и обратно — конфиг gcsim.

use std::collections::BTreeMap;

use ananke::gcsl::{self, config};
use pronoia::search::beam;
use pronoia::search::measure::Measure;
use pronoia::search::ready::unfold;
use pronoia::build::{Art, Squad};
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
pub struct Hero {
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
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Model {
    pub heroes: Vec<Hero>,
    /// Круги короткой записью (`flins burst?` — взрыв, если готов); пусто — ротации ещё нет.
    pub circles: Vec<String>,
    /// Без энергии: пусто на старте, враги её не дают.
    pub dry: bool,
}

impl Hero {
    fn art(&self) -> Result<Art, String> {
        let at = |v: &[&str], k: &str| v.iter().position(|x| *x == k).map(|i| i as u8).ok_or_else(|| format!("{}: нет основного стата «{k}»", self.key));
        let a = Art { sands: at(&SANDS, &self.sands)?, goblet: at(&GOBLET, &self.goblet)?, circlet: at(&CIRCLET, &self.circlet)?, free: self.free };
        if a.valid() {
            return Ok(a);
        }
        let n: u32 = self.free.iter().map(|&x| x as u32).sum();
        Err(if n != 20 { format!("{}: свободных роллов {n}, а должно быть 20", self.key) } else { format!("{}: в одной характеристике роллов больше предела", self.key) })
    }
}

/// Имя из конфига или со страницы: только буквы и цифры, чтобы в конфиг не попало ничего лишнего.
fn word(s: &str) -> Result<&str, String> {
    if !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') { Ok(s) } else { Err(format!("недопустимое имя «{s}»")) }
}

impl Model {
    /// Сборка и условия — всё, что до `active`.
    pub fn head(&self) -> Result<String, String> {
        if self.heroes.is_empty() || self.heroes.len() > SLOTS {
            return Err(format!("в отряде должно быть от одного до четырёх героев, а в нём {}", self.heroes.len()));
        }
        let mut out = String::new();
        for (i, h) in self.heroes.iter().enumerate() {
            let n = word(&h.key)?;
            if self.heroes[..i].iter().any(|x| x.key == h.key) {
                return Err(format!("{n} в отряде дважды"));
            }
            let [a, b, c] = h.talents;
            let dry = if self.dry { " +params=[start_energy=0]" } else { "" };
            out += &format!("{n} char lvl=90/90 cons={} talent={a},{b},{c}{dry};\n", h.cons);
            let p: Vec<String> = h.params.iter().map(|(k, v)| Ok(format!("{}={v}", word(k)?))).collect::<Result<_, String>>()?;
            let p = if p.is_empty() { String::new() } else { format!(" +params=[{}]", p.join(",")) };
            out += &format!("{n} add weapon=\"{}\" refine={} lvl=90/90{p};\n", word(&h.weapon)?, h.refine);
            for s in &h.sets {
                out += &format!("{n} add set=\"{}\" count={};\n", word(&s.key)?, s.count);
            }
            let (m, s) = h.art()?.lines(n);
            out += &format!("{m}\n{s}\n\n");
        }
        out += "options swap_delay=12 iteration=1000;\ntarget lvl=100 resist=0.1 radius=2 pos=0,2.4 hp=99999999999;\n";
        if !self.dry {
            out += "energy every interval=600,601 amount=1;\n";
        }
        Ok(out + "\n")
    }

    /// Конфиг целиком. Без ротации — с одной лишь строкой `active`: такой годится началом поиска, но не для боя.
    pub fn text(&self) -> Result<String, String> {
        let head = self.head()?;
        let lines: Vec<String> = self.circles.iter().map(|c| c.replace(['\n', '\r'], " ").trim().trim_end_matches(';').trim().to_string()).collect();
        if lines.iter().all(|c| c.is_empty()) {
            return Ok(format!("{head}active {};\n", self.heroes[0].key));
        }
        if lines.len() != ROUNDS || lines.iter().any(|c| c.is_empty()) {
            return Err(format!("в ротации должно быть ровно {ROUNDS} непустых кругов"));
        }
        let who = lines[0].split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or("");
        let first = alias(who);
        if !self.heroes.iter().any(|h| h.key == first) {
            return Err(format!("первый круг должен начинаться с героя отряда, а не с «{who}»"));
        }
        Ok(format!("{head}active {first};\n{}", lines.iter().map(|c| if c.ends_with('}') { format!("{c}\n") } else { unfold(&format!("{c};")) + "\n" }).collect::<String>()))
    }

    pub fn has_rotation(&self) -> bool {
        self.circles.len() == ROUNDS && self.circles.iter().all(|c| !c.trim().is_empty())
    }

    /// Ротация для этого отряда: в ней только свои герои, и каждый хоть раз выходит. После замены или добавления героя
    /// прежняя ротация такой быть перестаёт.
    pub fn fits(&self) -> bool {
        // круг с условиями и циклами разберёт сам бой
        let who = |e: &str| (!e.contains(['{', '}', '('])).then(|| alias(e.split_whitespace().next().unwrap_or("")));
        let all: Vec<Option<String>> = self.circles.iter().flat_map(|c| c.split(';')).filter(|e| !e.trim().is_empty()).map(who).collect();
        let odd = self.circles.iter().any(|c| c.contains('{'));
        self.has_rotation() && (odd || all.iter().flatten().all(|k| self.heroes.iter().any(|h| h.key == *k)) && self.heroes.iter().all(|h| all.iter().flatten().any(|k| *k == h.key)))
    }

    pub fn parse(src: &str) -> Result<Model, String> {
        let (cfg, _) = gcsl::parse(src).map_err(|e| format!("строка {}: {}", e.line, e.msg))?;
        if cfg.characters.is_empty() {
            return Err("в конфиге нет героев".into());
        }
        let (squad, arts) = Squad::parse(src).map_err(|e| format!("артефакты записаны не по KQMS: {e}"))?;
        let heroes = cfg.characters.iter().map(|c| hero(c, &squad, &arts)).collect::<Result<Vec<_>, String>>()?;
        let dry = cfg.characters.iter().all(|c| c.params.get("start_energy") == Some(&0)) && !cfg.energy.active;
        let mut circles = beam::lines(src);
        // циклы, функции и всё, что записано не шестью строками, — тем, что программа сыграла
        let plain = circles.len() == ROUNDS && !circles.iter().any(|c| c.contains(['{', '}']));
        if !plain && !circles.is_empty() {
            circles = Measure::new(2400 * ROUNDS as i32, ROUNDS as u32).circles(src).map_err(|e| format!("ротация не сыгралась: {e}"))?;
        }
        Ok(Model { heroes, circles: circles.iter().map(|c| canonical(c)).collect(), dry })
    }
}

/// Полное имя героя по любому его имени в gcsim.
pub fn alias(name: &str) -> String {
    ananke::gcsl::names::TABLES.chars.get(name).cloned().unwrap_or_else(|| name.to_string())
}

/// Круг с полными именами героев.
fn canonical(c: &str) -> String {
    let one = |e: &str| match e.split_once(' ') {
        Some((w, r)) if !w.contains('(') => format!("{} {r}", alias(w)),
        _ => e.to_string(),
    };
    c.split(';').map(str::trim).filter(|e| !e.is_empty()).map(one).collect::<Vec<_>>().join("; ")
}

fn hero(c: &config::Character, squad: &Squad, arts: &[Art]) -> Result<Hero, String> {
    let i = squad.at.iter().position(|a| alias(&a.0) == c.key).ok_or_else(|| format!("{}: нет строк add stats", c.key))?;
    let m = arts[i].mains();
    Ok(Hero {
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
    })
}
