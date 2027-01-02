//! Наполнение и проверка базы:
//!
//! - `base fill [-own] [отряд …]` — собрать `base/base.json` из `rotations`: ротации, их расчёты и ростеры (`-own` —
//!   без ростеров);
//! - `base more [team …]` — calculate what the best baseline build of each team has not been tried with yet, one weapon or set at a
//!   time: needed after ananke learns new gear;
//! - `base trials [-new] [-short] [team …]` — count every weapon outside the baseline and other main stats around the best build of each team
//!   (`base/trials.json`); `-new` leaves out the teams that have them;
//!   `-short` fits the whole team only for the best weapons, for teams that are slow to count;
//! - `base pulls [-new] [team …]` — the best use of one to six five-star copies for each team (`base/pulls.json`), after `trials`;
//! - `base raises [-new] [team …]` — what talents, levels and artifacts are worth in each team (`base/raises.json`), after `trials`;
//! - `base best team [-dry]` — print the config of the best baseline calculation of the team (`-dry` — without energy);
//! - `base merge` — перенести досчитанное на странице (`base/added.json`) в общую базу, повторив каждый расчёт;
//! - `base recount [team …]` — count the calculations of earlier versions of ananke again with the same builds; with teams (ids like
//!   `escoffier-furina-skirk-xingqiu`) — all their calculations;
//! - `base check` — повторить все расчёты и сверить до бита;
//! - `base rules конфиг.txt …` — подходит ли конфиг под условия теоретических отрядов.

use std::path::{Path, PathBuf};
use std::time::Instant;

use base::count::{calc, count, measure, play, repeat};
use base::data::{Base, Calc, Rotation};
use base::plan::{Job, next, run};
use base::model::Model;
use base::{pulls, raises, rules, trials};
use pronoia::search::measure::{Measure, SEARCH_SEED};
use pronoia::search::polish::even;
use pronoia::search::ranking::{changes, ranking};
use rayon::prelude::*;

const FILE: &str = "base/base.json";
/// The day written to rotations added now; what is already in the base keeps its own.
const DAY: &str = "2026-12-31";
/// Ротации, найденные поиском.
const AUTHOR: &str = "Пронойя";
/// How long to look for a rotation for the best set of every number of copies, seconds.
const SEARCH: f64 = 12.0;
const TEAMS: [&str; 30] = ["national", "raiden", "hutao", "nahida", "zhongli", "lauma", "linnea", "zibai", "yelan", "arlecchino", "citlali", "xilonen", "mavuika", "nilou", "skirk", "neuvillette", "varesa", "ayaka", "nefer", "nefernilou", "diluc", "heizou", "user", "varka", "flins", "sandrone", "mitya", "mizuki", "asya", "valeriy"];

fn main() {
    ananke::init_threads();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("fill") => fill(&args[1..]),
        Some("more") => more(&args[1..]),
        Some("trials") => try_all(&args[1..]),
        Some("pulls") => pull_all(&args[1..]),
        Some("raises") => raise_all(&args[1..]),
        Some("best") => best(&args[1..]),
        Some("check") => check(),
        Some("recount") => recount(&args[1..]),
        Some("merge") => merge(),
        Some("rules") => args[1..].iter().for_each(|p| match rules::check(&std::fs::read_to_string(p).expect("read")) {
            Ok(m) => println!("{p}: подходит; созвездия не как на базовой линии: {:?}", rules::level(&m)),
            Err(e) => println!("{p}: не подходит\n  {}", e.join("\n  ")),
        }),
        _ => println!("base fill [отряд …] | base check | base rules конфиг.txt …"),
    }
}

fn recount(teams: &[String]) {
    let path = Path::new(FILE);
    let mut b = Base::read(path).expect("base");
    let of: std::collections::BTreeSet<_> = b.rotations.iter().filter(|r| teams.contains(&r.team.to_string())).map(|r| r.id.clone()).collect();
    let old: Vec<_> = b.calcs.extract_if(.., |c| if teams.is_empty() { c.version != ananke::VERSION } else { of.contains(&c.rotation) }).collect();
    let t = Instant::now();
    let new: Vec<_> = old.par_iter().map(|c| {
        let r = b.rotations.iter().find(|r| r.id == c.rotation).expect("rotation");
        // with some gear a line holds two rounds: that is stored as a rotation that cannot be played
        play(r, &c.model(r), &c.by).unwrap_or_else(|e| panic!("{}: {e}", c.id))
    }).collect();
    let up = old.iter().zip(&new).map(|(a, b)| if a.mean > 0.0 { b.mean / a.mean - 1.0 } else { 0.0 });
    let (lo, hi) = up.fold((0.0f64, 0.0f64), |s, x| (s.0.min(x), s.1.max(x)));
    println!("пересчитано {}, изменение от {:+.2} до {:+.2} %, {:.0} с", new.len(), lo * 100.0, hi * 100.0, t.elapsed().as_secs_f64());
    new.into_iter().for_each(|c| {
        b.add_calc(c);
    });
    b.write(path).expect("write");
}

/// One-item swaps missing around the best build of every team at the baseline, for both kinds of energy. A swap that wins becomes the
/// next starting point.
fn more(only: &[String]) {
    let path = Path::new(FILE);
    let mut b = Base::read(path).expect("base");
    let t = Instant::now();
    let teams: Vec<String> = b.teams().iter().map(|s| s.to_string()).filter(|s| only.is_empty() || only.contains(s)).collect();
    for team in teams {
        let mut kinds: Vec<_> = b.calcs.iter().filter(|c| b.rotations.iter().any(|r| r.id == c.rotation && r.team == team)).map(|c| (c.energy, c.level.clone())).collect();
        kinds.sort();
        kinds.dedup();
        // the other levels are left to whoever needs them: the page can calculate the same swaps
        for (energy, level) in kinds.into_iter().filter(|k| k.1.is_empty()) {
            loop {
                let of = |c: &&Calc| (c.energy, &c.level) == (energy, &level) && c.plays() && c.current() && b.rotations.iter().any(|r| r.id == c.rotation && r.team == team);
                let Some(best) = b.calcs.iter().filter(of).max_by(|x, y| x.mean.total_cmp(&y.mean)) else { break };
                let r = b.rotations.iter().find(|r| r.id == best.rotation).expect("rotation").clone();
                let known: Vec<&Calc> = b.calcs.iter().filter(|c| c.rotation == r.id).collect();
                let jobs: Vec<Job> = next(&known, energy, &level, usize::MAX).into_iter().filter(|j| j.hope == 0.0).collect();
                println!("{team} {energy:?} {level:?}: {:.0}, swaps to try {}, {:.0} s", best.mean, jobs.len(), t.elapsed().as_secs_f64());
                if jobs.is_empty() {
                    break;
                }
                let made: Vec<_> = jobs.par_iter().map(|j| run(&r, j, AUTHOR)).collect();
                made.into_iter().for_each(|c| {
                    b.add_calc(c.expect("calc"));
                });
                b.write(path).expect("write");
            }
        }
    }
}

fn try_all(args: &[String]) {
    let (b, path) = (Base::read(Path::new(FILE)).expect("base"), Path::new("base/trials.json"));
    let mut all = if path.exists() { trials::read(path).expect("trials") } else { vec![] };
    let (new, short) = (args.iter().any(|a| a == "-new"), args.iter().any(|a| a == "-short"));
    let only: Vec<&String> = args.iter().filter(|a| !a.starts_with('-')).collect();
    all.retain(|t| b.teams().contains(&t.team.as_str()));
    for team in b.teams().into_iter().filter(|t| only.is_empty() || only.iter().any(|o| o == t)) {
        if new && all.iter().any(|t| t.team == team) || trials::start(&b, team).is_none() {
            continue;
        }
        let t = Instant::now();
        let mut v = trials::run(&b, team, short).unwrap_or_else(|e| panic!("{team}: {e}"));
        trials::replay(&b, &mut v).unwrap_or_else(|e| panic!("{team}: {e}"));
        println!("{team}: {:.0}, weapons {}, main stats {}, {:.0} s", v.mean, v.weapons.len(), v.mains.len(), t.elapsed().as_secs_f64());
        all.retain(|t| t.team != team);
        all.push(v);
        all.sort_by(|a, b| a.team.cmp(&b.team));
        trials::write(&all, path).expect("write");
    }
}

fn pull_all(args: &[String]) {
    let (b, path) = (Base::read(Path::new(FILE)).expect("base"), Path::new("base/pulls.json"));
    let all = trials::read(Path::new("base/trials.json")).expect("trials");
    let mut out = if path.exists() { pulls::read(path).expect("pulls") } else { vec![] };
    let new = args.iter().any(|a| a == "-new");
    let only: Vec<&String> = args.iter().filter(|a| !a.starts_with('-')).collect();
    out.retain(|p| all.iter().any(|t| t.team == p.team));
    for t in all.iter().filter(|t| only.is_empty() || only.iter().any(|o| **o == t.team)) {
        if new && out.iter().any(|p| p.team == t.team) {
            continue;
        }
        let from = Instant::now();
        let v = pulls::run(&b, t, SEARCH).unwrap_or_else(|e| panic!("{}: {e}", t.team));
        println!("{}: {:.0}, sets {}, lacking {}, {:.0} s", t.team, v.mean, v.sets.len(), v.lacking.len(), from.elapsed().as_secs_f64());
        out.retain(|p| p.team != t.team);
        out.push(v);
        out.sort_by(|a, b| a.team.cmp(&b.team));
        pulls::write(&out, path).expect("write");
    }
}

fn raise_all(args: &[String]) {
    let (b, path) = (Base::read(Path::new(FILE)).expect("base"), Path::new("base/raises.json"));
    let all = trials::read(Path::new("base/trials.json")).expect("trials");
    let mut out = if path.exists() { raises::read(path).expect("raises") } else { vec![] };
    let new = args.iter().any(|a| a == "-new");
    let only: Vec<&String> = args.iter().filter(|a| !a.starts_with('-')).collect();
    out.retain(|p| all.iter().any(|t| t.team == p.team));
    for t in all.iter().filter(|t| only.is_empty() || only.iter().any(|o| **o == t.team)) {
        if new && out.iter().any(|p| p.team == t.team) {
            continue;
        }
        let from = Instant::now();
        let v = raises::run(&b, t).unwrap_or_else(|e| panic!("{}: {e}", t.team));
        println!("{}: {:.0}, rows {}, {:.0} s", t.team, v.mean, v.rows.len(), from.elapsed().as_secs_f64());
        out.retain(|p| p.team != t.team);
        out.push(v);
        out.sort_by(|a, b| a.team.cmp(&b.team));
        raises::write(&out, path).expect("write");
    }
}

fn best(args: &[String]) {
    let b = Base::read(Path::new(FILE)).expect("base").team(&args[0]);
    let energy = if args.iter().any(|a| a == "-dry") { rules::Energy::None } else { rules::Energy::Usual };
    let c = b.calcs.iter().filter(|c| c.energy == energy && c.level.is_empty() && c.plays()).max_by(|x, y| x.mean.total_cmp(&y.mean)).expect("no calculations");
    let r = b.rotations.iter().find(|r| r.id == c.rotation).expect("rotation");
    print!("{}", c.model(r).text().expect("config"));
}

fn merge() {
    let added = Path::new("base/added.json");
    let (mut b, new) = (Base::read(Path::new(FILE)).expect("base"), Base::read(added).expect("base/added.json"));
    b.merge(Base { rotations: new.rotations, calcs: vec![] });
    let (mut n, mut bad) = (0, 0);
    for c in new.calcs {
        let r = b.rotations.iter().find(|r| r.id == c.rotation).cloned();
        match r.map(|r| c.check(&r).and_then(|()| repeat(&r, &c))) {
            Some(Ok(true)) => n += b.add_calc(c) as usize,
            x => {
                println!("  {} не принят: {x:?}", c.id);
                bad += 1;
            }
        }
    }
    b.write(Path::new(FILE)).expect("write");
    std::fs::remove_file(added).expect("remove");
    println!("перенесено {n}, не принято {bad}; всего расчётов {}", b.calcs.len());
}

fn check() {
    let b = Base::read(Path::new(FILE)).expect("base");
    let t = Instant::now();
    let bad: Vec<String> = b
        .calcs
        .iter()
        .filter_map(|c| {
            let r = b.rotations.iter().find(|r| r.id == c.rotation).expect("rotation of a calc");
            match repeat(r, c) {
                Ok(true) => None,
                Ok(false) => Some(format!("{}: другое число", c.id)),
                Err(e) => Some(format!("{}: {e}", c.id)),
            }
        })
        .collect();
    println!("расчётов {}, не повторились {}, {:.0} с", b.calcs.len(), bad.len(), t.elapsed().as_secs_f64());
    bad.iter().take(10).for_each(|b| println!("  {b}"));
    if !bad.is_empty() {
        std::process::exit(1);
    }
}

/// Конфиги отряда: нынешние рекорды, потом прежние.
fn files(team: &str) -> Vec<PathBuf> {
    let d = Path::new("rotations").join(team);
    let mut old: Vec<PathBuf> = std::fs::read_dir(d.join("history")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| {
        // ранние рекорды user сняты с невозможными отменами, их не берём
        p.file_stem().and_then(|s| s.to_str()).is_some_and(|s| s.starts_with("2026-12-") || s.starts_with("no-lag"))
    }).collect();
    old.sort_by(|a, b| b.cmp(a));
    ["best.txt", "no-energy.txt"].iter().map(|f| d.join(f)).chain(old).filter(|p| p.exists()).collect()
}

fn fill(args: &[String]) {
    let own_only = args.iter().any(|a| a == "-own");
    let only: Vec<&String> = args.iter().filter(|a| *a != "-own").collect();
    let path = Path::new(FILE);
    let mut b = if path.exists() { Base::read(path).expect("base") } else { Base::default() };
    let fit = Measure::new(measure().d, 6).energy(480, 720, 32, SEARCH_SEED);
    for team in TEAMS.iter().filter(|s| only.is_empty() || only.iter().any(|o| o.as_str() == **s)) {
        let t = Instant::now();
        for (k, p) in files(team).iter().enumerate() {
            let mut m = Model::parse(&std::fs::read_to_string(p).expect("read")).expect("config");
            // прежние рекорды Варки и Флинса — с талантами 9
            m.characters.iter_mut().for_each(|h| h.talents = [10; 3]);
            // before 26 December the rounds could differ
            if !even(&m.rounds) {
                println!("{}: круги разные, пропущен", p.display());
                continue;
            }
            let bad = rules::problems(&m);
            assert!(bad.is_empty(), "{}: {bad:?}", p.display());
            let r = Rotation::new(&m, AUTHOR, DAY);
            b.add_rotation(r.clone());
            // своя сборка в обоих условиях; у Яэ — ещё и без созвездия
            let mut own = vec![m.clone(), Model { dry: !m.dry, ..m.clone() }];
            if m.characters.iter().any(|h| h.key == "yaemiko") {
                let mut x = m.clone();
                x.characters.iter_mut().filter(|h| h.key == "yaemiko").for_each(|h| h.cons = 0);
                own.push(x);
            }
            let made: Vec<_> = own.par_iter().map(|m| count(&r, m, AUTHOR)).collect();
            made.into_iter().for_each(|c| match c {
                Ok(c) => drop(b.add_calc(c)),
                Err(e) => println!("  {}: {e}", p.display()),
            });
            // ростер: у нынешних рекордов — оружие и сеты, у прежних — оружие
            let text = m.text().expect("text");
            let rows = if own_only { vec![] } else { ranking(&text, changes(&text, true, k < 2), &fit, &measure()).expect("ranking") };
            for row in rows {
                // with some gear a line holds two rounds, and that build does not play this rotation
                if measure().crowded(&row.text).expect("row") {
                    continue;
                }
                let x = Model::parse(&row.text).expect("row");
                if let Some(s) = row.check.filter(|s| 2 * s.whole >= s.each.len()) {
                    assert!(rules::problems(&x).is_empty(), "{:?}", rules::problems(&x));
                    b.add_calc(calc(&r, &x, &s, AUTHOR));
                }
            }
            println!("{}: расчётов в базе {}, {:.0} с", p.display(), b.calcs.len(), t.elapsed().as_secs_f64());
            b.write(path).expect("write");
        }
    }
    println!("отрядов {}, ротаций {}, расчётов {}", b.teams().len(), b.rotations.len(), b.calcs.len());
}
