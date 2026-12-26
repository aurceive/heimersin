//! Записи базы. Ротация хранится один раз и без сборки; сборка и DPS — в расчётах, их у ротации много. Отряд не
//! хранится: это набор героев ротации.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::catalog::in_squad;
use crate::model::{Hero, Model, alias};
use crate::rules::{Energy, Level, level};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rotation {
    pub id: String,
    /// Набор героев, [`squad_id`].
    pub squad: String,
    pub author: String,
    /// День, когда добавлена: 2026-12-26.
    pub added: String,
    /// Герои по местам: от мест зависят печати Анастасии. У Путешественника здесь тот близнец, которого выбрал автор.
    pub order: Vec<String>,
    /// Шесть кругов короткой записью.
    pub circles: Vec<String>,
}

fn zero(x: &i32) -> bool {
    *x == 0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Calc {
    pub id: String,
    pub rotation: String,
    pub energy: Energy,
    /// Созвездия не как на базовой линии.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub level: Level,
    /// Снаряжение и статы героев, по местам ротации.
    pub heroes: Vec<Hero>,
    pub engine: String,
    pub version: u32,
    /// На скольких проверочных раскладах.
    pub rolls: u32,
    pub mean: f64,
    pub se: f64,
    pub min: f64,
    /// В скольких раскладах собрались все круги. Меньше чем в половине — ротация не играется, и DPS записан нулём.
    pub whole: u32,
    /// Задержка после последнего действия, кадры: самая выгодная.
    #[serde(default, skip_serializing_if = "zero")]
    pub delay: i32,
    /// Среднее, биты: по ним расчёт сверяют при повторе.
    pub exact: String,
    /// Кто посчитал.
    pub by: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Base {
    #[serde(default)]
    pub rotations: Vec<Rotation>,
    #[serde(default)]
    pub calcs: Vec<Calc>,
}

/// Лучшее в одних условиях.
#[derive(Clone, Debug, Serialize)]
pub struct Best {
    pub energy: Energy,
    pub level: Level,
    pub mean: f64,
}

/// Отряд в списке.
#[derive(Clone, Debug, Serialize)]
pub struct Summary {
    pub id: String,
    pub heroes: Vec<String>,
    pub rotations: usize,
    pub best: Vec<Best>,
}

/// Отряд: герои по алфавиту ключей. Порядок в ротации не важен.
pub fn squad_id<'a>(heroes: impl IntoIterator<Item = &'a String>) -> String {
    let mut v: Vec<String> = heroes.into_iter().map(|h| in_squad(h)).collect();
    v.sort();
    v.join("-")
}

/// FNV-1a, 128 бит: простой и одинаковый везде.
fn hash(s: &str) -> String {
    let h = s.bytes().fold(0x6c62_272e_07bb_0142_62b8_2175_6295_c58d_u128, |h, b| (h ^ b as u128).wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b));
    format!("{:016x}", (h >> 64) as u64 ^ h as u64)
}

/// Действия ротации в едином виде: сокращённые имена, пробелы, «атака:3» и «атака, атака, атака», один выход двумя
/// командами — всё равно. Печать называется героем, а не местом. Деление на строки не важно: круги считает бой.
fn canonical(order: &[String], circles: &[String]) -> String {
    let mut out: Vec<String> = vec![];
    for c in circles {
        if c.contains(['{', '}']) {
            // условия, которых короткая запись не знает, — как есть
            out.push(c.split_whitespace().collect::<Vec<_>>().join(" "));
            continue;
        }
        for cmd in c.split(';').map(str::trim).filter(|c| !c.is_empty()) {
            let Some((who, acts)) = cmd.split_once(' ') else {
                out.push(cmd.to_string());
                continue;
            };
            let who = alias(who);
            for a in split(acts) {
                let (what, n) = match a.rsplit_once(':').and_then(|(w, n)| Some((w, n.trim().parse::<usize>().ok()?))) {
                    Some((w, n)) => (w.trim(), n),
                    None => (a, 1),
                };
                let what: String = what.split_whitespace().collect();
                let what = match what.split_once("unseal=").map(|(x, y)| (x, y.split_at(y.find(|c: char| !c.is_ascii_digit()).unwrap_or(y.len())))) {
                    Some((x, (k, rest))) => {
                        let hero = k.parse::<usize>().ok().and_then(|k| order.get(k.checked_sub(1)?));
                        format!("{x}unseal={}{rest}", hero.map_or(k, String::as_str))
                    }
                    None => what,
                };
                out.extend(std::iter::repeat_n(format!("{who} {what}"), n));
            }
        }
    }
    out.join(";")
}

/// Действия через запятую; запятые внутри скобок — параметры.
fn split(acts: &str) -> Vec<&str> {
    let (mut depth, mut from, mut out) = (0, 0, vec![]);
    for (i, c) in acts.char_indices() {
        match c {
            '[' => depth += 1,
            ']' => depth -= 1,
            ',' if depth == 0 => {
                out.push(acts[from..i].trim());
                from = i + 1;
            }
            _ => {}
        }
    }
    out.push(acts[from..].trim());
    out.into_iter().filter(|a| !a.is_empty()).collect()
}

impl Rotation {
    pub fn new(m: &Model, author: &str, added: &str) -> Rotation {
        let order: Vec<String> = m.heroes.iter().map(|h| h.key.clone()).collect();
        let squad = squad_id(&order);
        let id = hash(&format!("{squad}|{}", canonical(&order, &m.circles)));
        Rotation { id, squad, author: author.into(), added: added.into(), order, circles: m.circles.clone() }
    }

    /// Ротация с этой сборкой.
    pub fn with(&self, heroes: &[Hero], energy: Energy) -> Model {
        Model { heroes: heroes.to_vec(), circles: self.circles.clone(), dry: energy == Energy::None }
    }
}

impl Calc {
    /// Ротация с этой сборкой играется.
    pub fn plays(&self) -> bool {
        2 * self.whole >= self.rolls
    }

    /// Расчёт годится для базы: условия соблюдены, номер, уровень и биты — те, что должны быть. Само число так не
    /// проверить, для этого есть повтор ([`crate::count::repeat`]).
    pub fn check(&self, r: &Rotation) -> Result<(), String> {
        let m = r.with(&self.heroes, self.energy);
        let keys = |v: Vec<&String>| squad_id(v);
        if self.rotation != r.id || keys(m.heroes.iter().map(|h| &h.key).collect()) != r.squad || m.heroes.iter().zip(&r.order).any(|(h, k)| h.key != *k) {
            return Err("расчёт не этой ротации".into());
        }
        if let Some(p) = crate::rules::problems(&m).first() {
            return Err(p.clone());
        }
        if Calc::id(&r.id, &m, &self.engine, self.version) != self.id || level(&m) != self.level || self.exact != format!("{:016x}", self.mean.to_bits()) {
            return Err("расчёт записан неправильно".into());
        }
        if self.rolls != crate::count::ROLLS || self.whole > self.rolls || !(0..=ananke::sim::rotation::DELAY_CAP).contains(&self.delay) || !(0.0..1e9).contains(&self.mean) {
            return Err("расчёт сделан не по мере базы".into());
        }
        Ok(())
    }

    /// Номер расчёта: та же ротация, сборка, условия и версия — тот же расчёт.
    pub fn id(rotation: &str, m: &Model, engine: &str, version: u32) -> String {
        hash(&format!("{rotation}|{:?}|{}|{engine}|{version}", Energy::of(m), serde_json::to_string(&m.heroes).expect("json")))
    }

    pub fn level(m: &Model) -> Level {
        level(m)
    }
}

impl Base {
    pub fn read(p: &Path) -> Result<Base, String> {
        let t = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
        serde_json::from_str(&t).map_err(|e| format!("{}: {e}", p.display()))
    }

    /// Запись на строку: так видно, что изменилось.
    pub fn write(&self, p: &Path) -> Result<(), String> {
        let list = |v: Vec<String>| v.join(",\n");
        let j = |e: serde_json::Error| e.to_string();
        let r = self.rotations.iter().map(serde_json::to_string).collect::<Result<_, _>>().map_err(j)?;
        let c = self.calcs.iter().map(serde_json::to_string).collect::<Result<_, _>>().map_err(j)?;
        let t = format!("{{\"rotations\": [\n{}\n],\n\"calcs\": [\n{}\n]}}\n", list(r), list(c));
        let tmp = p.with_extension("tmp");
        std::fs::write(&tmp, t).and_then(|()| std::fs::rename(&tmp, p)).map_err(|e| format!("{}: {e}", p.display()))
    }

    /// Дописывает записи другой базы; своё важнее.
    pub fn merge(&mut self, o: Base) {
        for r in o.rotations {
            self.add_rotation(r);
        }
        for c in o.calcs {
            self.add_calc(c);
        }
    }

    /// Добавляет ротацию; `false` — такая уже есть, автор — первый.
    pub fn add_rotation(&mut self, r: Rotation) -> bool {
        let new = !self.rotations.iter().any(|x| x.id == r.id);
        if new {
            self.rotations.push(r);
        }
        new
    }

    /// Добавляет расчёт; такой же второй раз не добавляется.
    pub fn add_calc(&mut self, c: Calc) -> bool {
        let new = !self.calcs.iter().any(|x| x.id == c.id);
        if new {
            self.calcs.push(c);
        }
        new
    }

    /// Отряд целиком: его ротации и расчёты.
    pub fn squad(&self, id: &str) -> Base {
        let rotations: Vec<Rotation> = self.rotations.iter().filter(|r| r.squad == id).cloned().collect();
        let calcs = self.calcs.iter().filter(|c| rotations.iter().any(|r| r.id == c.rotation)).cloned().collect();
        Base { rotations, calcs }
    }

    /// Отряды для списка: герои, сколько ротаций и лучший DPS в каждых условиях и на каждом уровне созвездий.
    pub fn summary(&self) -> Vec<Summary> {
        let mut out: Vec<Summary> = self
            .squads()
            .into_iter()
            .map(|id| {
                let b = self.squad(id);
                let mut best: Vec<Best> = vec![];
                for c in b.calcs.iter().filter(|c| c.plays()) {
                    match best.iter_mut().find(|x| (x.energy, &x.level) == (c.energy, &c.level)) {
                        Some(x) if x.mean >= c.mean => {}
                        Some(x) => x.mean = c.mean,
                        None => best.push(Best { energy: c.energy, level: c.level.clone(), mean: c.mean }),
                    }
                }
                best.sort_by(|a, b| b.mean.total_cmp(&a.mean));
                // порядок героев — как в лучшей ротации: главный обычно первый в конфиге
                let top = b.calcs.iter().max_by(|a, b| a.mean.total_cmp(&b.mean)).map(|c| c.rotation.clone());
                let r = b.rotations.iter().find(|r| Some(&r.id) == top.as_ref()).unwrap_or(&b.rotations[0]);
                Summary { id: id.into(), heroes: r.order.iter().map(|k| in_squad(k)).collect(), rotations: b.rotations.len(), best }
            })
            .collect();
        let top = |s: &Summary| s.best.first().map_or(0.0, |b| b.mean);
        out.sort_by(|a, b| top(b).total_cmp(&top(a)));
        out
    }

    pub fn squads(&self) -> Vec<&str> {
        let mut v: Vec<&str> = vec![];
        for r in &self.rotations {
            if !v.contains(&r.squad.as_str()) {
                v.push(&r.squad);
            }
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rotation(names: [&str; 2], circles: &[&str]) -> Rotation {
        let hero = |k: &str| Hero { key: k.into(), cons: 0, talents: [10; 3], weapon: "x".into(), refine: 1, params: BTreeMap::new(), sets: vec![], sands: "atk%".into(), goblet: "atk%".into(), circlet: "cr".into(), free: [2; 10] };
        Rotation::new(&Model { heroes: names.map(hero).to_vec(), circles: circles.iter().map(|c| c.to_string()).collect(), dry: false }, "я", "2026-12-26")
    }

    #[test]
    fn same_actions_are_one_rotation() {
        let a = rotation(["anastasya", "yaemiko"], &["yae skill, skill; tsaritsa attack:3, skill[unseal=2], burst?"]);
        // другие имена, запись, места и деление на строки
        for (n, c) in [
            (["anastasya", "yaemiko"], vec!["yaemiko skill;  yaemiko skill;", "anastasya attack, attack:2, skill[unseal=2],burst?"]),
            (["yaemiko", "anastasya"], vec!["yaemiko skill, skill; anastasya attack:3, skill[unseal=1], burst?"]),
        ] {
            assert_eq!(rotation(n, &c).id, a.id);
        }
        for c in ["yae skill, skill; tsaritsa attack:4, skill[unseal=2], burst?", "yae skill, skill; tsaritsa attack:3, skill[unseal=1], burst?", "yae skill, skill; tsaritsa attack:3, skill[unseal=2], burst"] {
            assert_ne!(rotation(["anastasya", "yaemiko"], &[c]).id, a.id, "{c}");
        }
    }

    #[test]
    fn traveler_is_one_hero_with_two_twins() {
        let (a, b) = (rotation(["luminecryo", "odette"], &["luminecryo skill"]), rotation(["odette", "aethercryo"], &["aethercryo skill"]));
        assert_eq!(a.squad, "odette-travelercryo");
        assert_eq!(a.squad, b.squad);
        // кадры у близнецов разные, поэтому ротации — разные
        assert_ne!(a.id, b.id);
        assert_ne!(rotation(["luminegeo", "odette"], &["luminegeo skill"]).squad, a.squad);
    }
}
