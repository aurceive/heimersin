//! Что считать дальше: следующая порция сборок для ротации. Сначала замены по одной от лучшей сборки, потом сочетания:
//! в каждой строке ростера (герой с данным оружием или сетом) остальным героям пробуют то, что само по себе почти не
//! уступало лучшему. Все сочетания не перебираются, их десятки тысяч.

use std::collections::{HashMap, HashSet};

use pronoia::build::TeamConfig;
use pronoia::gear::{SETS, WEAPONS};
use pronoia::search::fit::{Scorer, climb};
use pronoia::search::measure::{Measure, SEARCH_SEED};
use serde::{Deserialize, Serialize};

use crate::count::{measure, play};
use crate::data::{Calc, Rotation};
use crate::model::{Character, Model, Piece};
use crate::rules::{Energy, Level, problems};

/// На сколько замена может уступать лучшей сборке, чтобы её ещё пробовали в сочетаниях.
const NEAR: f64 = 0.03;
/// На сколько ожидаемое сочетание может уступать лучшему в своей строке.
const HOPE: f64 = 0.012;

/// Снаряжение без статов: по нему видно, считали ли уже.
type Gear = Vec<(String, String)>;

fn worn(h: &Character) -> (String, String) {
    let mut s: Vec<String> = h.sets.iter().map(|p| format!("{}{}", p.key, p.count)).collect();
    s.sort();
    (h.weapon.clone(), s.join("+"))
}

pub fn gear(characters: &[Character]) -> Gear {
    characters.iter().map(worn).collect()
}

/// Сборка, которую надо посчитать: с чего начать подбор статов.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Job {
    pub characters: Vec<Character>,
    pub energy: Energy,
    /// Сколько ждут от сборки: по одиночным заменам.
    pub hope: f64,
}

/// Герой с другим оружием или сетом.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Item {
    Weapon(&'static str, i64),
    Set(&'static str),
}

fn put(characters: &[Character], c: usize, x: Item) -> Vec<Character> {
    let mut v = characters.to_vec();
    match x {
        Item::Weapon(k, r) => {
            v[c].weapon = k.into();
            v[c].refine = r;
            v[c].params = if k == "serpentspine" { [("stacks".to_string(), 5)].into() } else { Default::default() };
        }
        Item::Set(k) => v[c].sets = vec![Piece { key: k.into(), count: 4 }],
    }
    v
}

/// Всё, что герою можно надеть вместо нынешнего.
fn items(h: &Character) -> Vec<Item> {
    let class = |k: &str| ananke::sim::equip::weapon_class(k);
    let w = WEAPONS.iter().filter(|w| class(w.0) == class(&h.weapon) && w.0 != h.weapon).map(|w| Item::Weapon(w.0, w.1));
    let now = worn(h).1;
    w.chain(SETS.iter().filter(|s| format!("{s}4") != now).map(|s| Item::Set(s))).collect()
}

/// Одиночное оружие ни у кого второй раз.
fn allowed(v: &[Character]) -> bool {
    WEAPONS.iter().filter(|w| w.2).all(|w| v.iter().filter(|h| h.weapon == w.0).count() < 2)
}

/// Следующие сборки для ротации в данных условиях; `known` — её расчёты. Пусто — считать больше нечего.
pub fn next(known: &[&Calc], energy: Energy, level: &Level, most: usize) -> Vec<Job> {
    let mine: Vec<&Calc> = known.iter().copied().filter(|c| c.energy == energy && c.level == *level && c.current()).collect();
    let Some(best) = mine.iter().filter(|c| c.plays()).max_by(|a, b| a.mean.total_cmp(&b.mean)) else { return vec![] };
    let mut seen: HashSet<Gear> = mine.iter().map(|c| gear(&c.characters)).collect();
    let mut out: Vec<Job> = vec![];
    // замены по одной от лучшей сборки
    let mut ones: Vec<(usize, Item, Vec<Character>)> = vec![];
    for c in 0..best.characters.len() {
        for x in items(&best.characters[c]) {
            let v = put(&best.characters, c, x);
            if allowed(&v) {
                ones.push((c, x, v));
            }
        }
    }
    for (_, _, v) in &ones {
        if seen.insert(gear(v)) {
            out.push(Job { characters: v.clone(), energy, hope: 0.0 });
        }
    }
    if !out.is_empty() {
        // оружие важнее: оно в ростере первое
        out.sort_by_key(|j| (0..j.characters.len()).filter(|&i| j.characters[i].weapon != best.characters[i].weapon).count() == 0);
        out.truncate(most);
        return out;
    }
    // чего стоит каждая замена сама по себе
    let at: HashMap<Gear, &Calc> = mine.iter().map(|c| (gear(&c.characters), *c)).collect();
    let cost: HashMap<(usize, Item), f64> = ones.iter().filter_map(|(c, x, v)| Some(((*c, *x), at.get(&gear(v)).filter(|c| c.plays())?.mean / best.mean))).collect();
    // строки ростера: лучшая сборка, где у героя именно это
    for (c, x, v) in &ones {
        let want = worn(&v[*c]);
        let same = |h: &Character| match x {
            Item::Weapon(..) => worn(h).0 == want.0,
            Item::Set(_) => worn(h).1 == want.1,
        };
        let Some(row) = mine.iter().filter(|k| k.plays() && same(&k.characters[*c])).max_by(|a, b| a.mean.total_cmp(&b.mean)) else { continue };
        for (d, y, _) in ones.iter().filter(|o| o.0 != *c) {
            let Some(k) = cost.get(&(*d, *y)).filter(|k| **k > 1.0 - NEAR) else { continue };
            let u = put(&row.characters, *d, *y);
            if allowed(&u) && *k > 1.0 - HOPE - 0.5 * NEAR && seen.insert(gear(&u)) {
                out.push(Job { characters: u, energy, hope: row.mean * k });
            }
        }
    }
    out.sort_by(|a, b| b.hope.total_cmp(&a.hope));
    out.truncate(most);
    out
}

/// Посчитать сборку: подобрать статы всему отряду и сыграть проверочные расклады. Подобранное принимается, только если на
/// них не хуже исходного: подгонка под расклады подбора иногда вредит.
pub fn run(r: &Rotation, j: &Job, by: &str) -> Result<Calc, String> {
    let m = r.with(&j.characters, j.energy);
    if let Some(p) = problems(&m).first() {
        return Err(p.clone());
    }
    let was = play(r, &m, by)?;
    let text = m.text()?;
    let fit = Measure::new(measure().d, 6).energy(480, 720, 32, SEARCH_SEED);
    let (team, mut arts) = TeamConfig::parse(&text)?;
    let v = climb(&Scorer::new(&fit, &team, &arts)?, &mut arts, &vec![None; m.characters.len()], &mut |_, _, _| {});
    if !v.is_finite() {
        return Ok(was);
    }
    let now = play(r, &Model::parse(&team.text(&arts))?, by)?;
    Ok(if now.plays() && now.mean > was.mean { now } else { was })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Base;

    fn base() -> Base {
        Base::read(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../base/base.json"))).unwrap()
    }

    /// Порции кончаются одиночными заменами, потом идут сочетания; посчитанное второй раз не предлагается.
    #[test]
    fn singles_first_then_combinations() {
        let b = base();
        let r = b.rotations.iter().find(|r| r.team == "anastasya-danica-odette-yaemiko").unwrap();
        let all: Vec<&Calc> = b.calcs.iter().filter(|c| c.rotation == r.id && c.energy == Energy::Usual && c.level.is_empty()).collect();
        let best = all.iter().max_by(|a, b| a.mean.total_cmp(&b.mean)).unwrap();
        let few = [*best];
        let one = next(&few, Energy::Usual, &Level::new(), 1000);
        let differs = |j: &Job| gear(&j.characters).iter().zip(gear(&best.characters)).filter(|(a, b)| **a != *b).count();
        assert!(one.len() > 40 && one.iter().all(|j| differs(j) == 1));
        assert_ne!(one[0].characters.iter().map(|h| &h.weapon).collect::<Vec<_>>(), best.characters.iter().map(|h| &h.weapon).collect::<Vec<_>>(), "сначала оружие");
        // в базе все одиночные уже есть
        let two = next(&all, Energy::Usual, &Level::new(), 50);
        assert!(!two.is_empty() && two.len() <= 50 && two.iter().all(|j| differs(j) >= 2));
        assert!(two.windows(2).all(|w| w[0].hope >= w[1].hope));
        let seen: HashSet<Gear> = all.iter().map(|c| gear(&c.characters)).collect();
        assert!(two.iter().all(|j| !seen.contains(&gear(&j.characters)) && allowed(&j.characters)));
        // без единого расчёта начинать не с чего
        assert!(next(&[], Energy::Usual, &Level::new(), 9).is_empty());
    }

    /// Сборка считается по правилам, и расчёт повторяется.
    #[test]
    fn a_job_makes_a_repeatable_calc() {
        let b = base();
        let r = b.rotations.iter().find(|r| r.team == "durin-nicole-prune-varka").unwrap();
        let known: Vec<&Calc> = b.calcs.iter().filter(|c| c.rotation == r.id).collect();
        let j = next(&known, Energy::Usual, &Level::new(), 1).remove(0);
        let c = run(r, &j, "я").unwrap();
        assert!(c.plays() && gear(&c.characters) == gear(&j.characters));
        assert!((c.mean / j.hope - 1.0).abs() < 0.05, "ждали {}, вышло {}", j.hope, c.mean);
        assert_eq!(crate::count::repeat(r, &c), Ok(true));
    }
}
