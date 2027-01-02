//! Ростер: чем заменить оружие и сеты в отряде с данной ротацией. Меняется что-то одно у одного героя, после каждой
//! замены статы всего отряда подбираются заново ([`super::fit`]), и ВЭ тоже.

use rayon::prelude::*;

use super::fit::{Scorer, climb};
use super::hp;
use super::measure::{Measure, Stats};
use ananke::sim::enemy::Hp;
use crate::build::{Art, TeamConfig};
use crate::gear::{self, SETS, WEAPONS};

/// Замена: у кого, что и на что.
#[derive(Clone, Debug)]
pub struct Change {
    pub who: usize,
    /// `weapon` или `set`.
    pub what: &'static str,
    pub key: &'static str,
    pub refine: i64,
}

/// Строка ростера.
pub struct Row {
    /// `None` — снаряжение как в конфиге.
    pub change: Option<Change>,
    pub arts: Vec<Art>,
    pub text: String,
    /// На раскладах, которых подбор не видел; `None` — ротация не играется.
    pub check: Option<Stats>,
}

/// Все замены по одной: оружие того же класса и сеты, доступные по базовой линии.
pub fn changes(src: &str, weapons: bool, sets: bool) -> Vec<Change> {
    let who = gear::characters(src);
    let worn: Vec<String> = who.iter().map(|w| gear::worn(src, w, "weapon").unwrap_or_default()).collect();
    let class = |k: &str| ananke::sim::equip::weapon_class(k);
    let mut out = vec![];
    for (c, w) in who.iter().enumerate() {
        for (key, refine, single) in WEAPONS.into_iter().filter(|_| weapons) {
            let taken = worn.iter().enumerate().any(|(i, x)| x == key && (i == c || single));
            if class(key) == class(&worn[c]) && !taken {
                out.push(Change { who: c, what: "weapon", key, refine });
            }
        }
        let set = gear::worn(src, w, "set").unwrap_or_default();
        for key in SETS.into_iter().filter(|k| sets && !same_set(k, &set)) {
            out.push(Change { who: c, what: "set", key, refine: 0 });
        }
    }
    out
}

fn apply(src: &str, who: &[String], c: &Change) -> Result<String, String> {
    let w = &who[c.who];
    let text = if c.what == "weapon" { gear::with_weapon(src, w, c.key, c.refine) } else { gear::with_set(src, w, c.key) };
    text.ok_or(format!("{w}: no {}", c.what))
}

/// Сеты в конфигах бывают записаны коротко.
fn same_set(key: &str, worn: &str) -> bool {
    key == match worn {
        "vv" => "viridescentvenerer",
        "tom" => "tenacityofthemillelith",
        "deepshadow" => "disenchantmentindeepshadow",
        x => x,
    }
}

/// Ростер конфига `src`: сначала он сам, потом замены по одной. `m` — расклады подбора, `check` — проверки.
///
/// If these measures have a pool of HP for the enemy, every row gets its own HP ([`hp::stats`]), and its stats are chosen with the HP
/// that the change has before that.
pub fn ranking(src: &str, list: Vec<Change>, m: &Measure, check: &Measure) -> Result<Vec<Row>, String> {
    let who = gear::characters(src);
    let mut first = row(src.to_string(), None, None, m, check)?;
    // подгонка под расклады подбора могла на других проиграть: тогда остаются статы конфига
    let own = hp::stats(check, src)?;
    if own.mean.is_finite() && mean(&first) < own.mean {
        first = Row { change: None, arts: TeamConfig::parse(src)?.1, text: src.to_string(), check: Some(own) };
    }
    let from = first.arts.clone();
    let mut rows: Vec<Row> = list
        .into_par_iter()
        .map(|c| {
            row(apply(src, &who, &c)?, Some(c), Some(&from), m, check)
        })
        .collect::<Result<_, String>>()?;
    rows.sort_by(|a, b| mean(b).total_cmp(&mean(a)));
    rows.insert(0, first);
    Ok(rows)
}

/// Расклады, на которых решают, помогла ли замена: ни подбор статов, ни итоговая проверка их не видят.
pub const JUDGE_SEED: u64 = 0x6A75_6467;

/// Подъём по снаряжению: лучшая одиночная замена принимается, и ростер считается заново, пока замены помогают. Так
/// находятся сочетания, где у нескольких героев другое оружие или сет. Это местный оптимум: замена двух вещей сразу,
/// из которых по отдельности ни одна не лучше, не найдётся.
///
/// `say` — каждый шаг: сколько замен попробовано и что вышло. Возвращает конфиг.
pub fn gear_up(src: &str, m: &Measure, say: &mut dyn FnMut(usize, &Row)) -> Result<String, String> {
    let judge = m.clone().energy(480, 720, 100, JUDGE_SEED);
    let who = gear::characters(src);
    let mut now = src.to_string();
    loop {
        let list = changes(&now, true, true);
        let n = list.len();
        let mut rows = ranking(&now, list, m, &judge)?;
        say(if rows[0].text == now { 0 } else { 1 }, &rows[0]);
        let mut best = rows.remove(0);
        // Every change that helps alone may help along with the others: they are tried one after another, the best one for
        // each weapon and set. The next round still tries every change around the result, so the end is the same kind of
        // local optimum, only reached in fewer rounds.
        let floor = mean(&best);
        let mut done: Vec<(usize, &str)> = vec![];
        let mut accepted = false;
        for r in rows.into_iter().take_while(|r| mean(r) > floor) {
            let c = r.change.clone().expect("every other row is a change");
            if done.contains(&(c.who, c.what)) {
                continue;
            }
            let (r, tried) = if accepted {
                done.push((c.who, c.what));
                let single = WEAPONS.iter().any(|w| w.2 && w.0 == c.key);
                if single && who.iter().any(|w| gear::worn(&best.text, w, "weapon").as_deref() == Some(c.key)) {
                    continue;
                }
                (row(apply(&best.text, &who, &c)?, Some(c.clone()), Some(&best.arts), m, &judge)?, 1)
            } else {
                (r, n)
            };
            if helps(&r, &best) {
                say(tried, &r);
                done.push((c.who, c.what));
                (best, accepted) = (r, true);
            }
        }
        if !accepted {
            return Ok(best.text);
        }
        now = best.text;
    }
}

/// The gain is above two errors of the difference and worth anything at all.
fn helps(r: &Row, base: &Row) -> bool {
    match (&r.check, &base.check) {
        (Some(x), Some(b)) => {
            let (d, e) = x.versus(b);
            d > 2.0 * e && d > 0.02
        }
        (Some(_), None) => true,
        _ => false,
    }
}

fn mean(r: &Row) -> f64 {
    r.check.as_ref().map_or(f64::NEG_INFINITY, |s| s.mean)
}

fn row(text: String, change: Option<Change>, from: Option<&[Art]>, m: &Measure, check: &Measure) -> Result<Row, String> {
    let (team, own) = TeamConfig::parse(&text)?;
    let mut arts = from.map_or(own, <[Art]>::to_vec);
    let m = &match m.hp {
        Hp::Full => m.clone(),
        Hp::Pool(x) => hp::own(m, &team.text(&arts), x.is_finite().then_some(x)).map_or_else(|_| m.clone(), |r| r.0),
    };
    let v = climb(&Scorer::new(m, &team, &arts)?, &mut arts, &vec![None; team.at.len()], &mut |_, _, _| {});
    let text = team.text(&arts);
    let check = if v.is_finite() { hp::stats(check, &text).ok().filter(|s| s.mean.is_finite()) } else { None };
    Ok(Row { change, arts, text, check })
}
