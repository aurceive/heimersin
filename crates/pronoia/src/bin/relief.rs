//! Замеры рельефа пространства ротаций (docs/theory/relief.md): срезы, правки, местные вершины. Рисует и разбирает
//! `tools/study/relief.py`.
//!
//! - `relief eval отряд.txt [-energy k]` — ротации со стандартного ввода, по одной в строке; в ответ строка
//!   `DPS длина_с` или `-`, если шесть кругов не сыгрались. Без `-energy` боя без случайности.
//! - `relief edits ротация.txt [-top n]` — правки круга: DPS при правке в каждом из 63 наборов кругов. Берутся `n`
//!   лучших по правке всех кругов и `n` лучших по правке одного.
//! - `relief pairs ротация.txt [-top n] [-n пар]` — `n` лучших правок всех кругов и случайные пары из них, ротациями:
//!   `номер номер ротация`; DPS и длину им считает `eval`.
//! - `relief peaks начало.txt… [-n цепочек] [-far от,до] [-one] [-pick k] [-stay] [-deep] [-s секунд] [-seed z]` — от начала
//!   отойти на случайное число случайных правок (`-one` — каждая в одном круге, иначе во всех) и спуститься:
//!   `начало правок DPS_до DPS_после ротация`. `-pick k` — взять случайную из лучшей пятой части `k` попыток, как
//!   встряски у `solve`. `-stay` — не спускаться, `-deep` — полный спуск.
//!
//! Сборка — из первого файла, правила игры. Без ключей случайности нет, задержка перед действиями — средняя. `-lag от,до` —
//! другая задержка, `-rolls k` (у `eval` — `-energy k`) — среднее по `k` раскладам энергии и задержек.

use std::io::{BufRead, Write};
use std::time::Instant;

use pronoia::search::acts::{Act, code};
use pronoia::search::beam::{Team, lines, mean};
use pronoia::search::measure::{Dps, mean as dps_of, Measure, SEARCH_SEED};
use pronoia::search::polish::{Edit, Polish, Rot};
use ananke::sim::data::mix;
use rayon::prelude::*;

const ROUNDS: usize = 6;

fn main() {
    ananke::init_threads();
    let mut files: Vec<String> = vec![];
    let (mut energy, mut top, mut n, mut far, mut seed, mut secs) = (0u32, 200usize, 200usize, (4usize, 12usize), 1u64, 1e9f64);
    let (mut rolls, mut lag) = (0usize, None::<String>);
    let (mut one, mut stay, mut deep, mut pick) = (false, false, false, 1usize);
    let mut args = std::env::args().skip(1);
    let mode = args.next().expect("eval | edits | pairs | peaks");
    while let Some(a) = args.next() {
        let mut val = || args.next().unwrap_or_else(|| panic!("{a} needs a value"));
        match a.as_str() {
            "-energy" => energy = val().parse().expect("-energy"),
            "-rolls" => rolls = val().parse().expect("-rolls"),
            "-lag" => lag = Some(val()),
            "-top" => top = val().parse().expect("-top"),
            "-n" => n = val().parse().expect("-n"),
            "-seed" => seed = val().parse().expect("-seed"),
            "-s" => secs = val().parse().expect("-s"),
            "-far" => {
                let v = val();
                let (x, y) = v.split_once(',').expect("-far от,до");
                far = (x.parse().expect("-far"), y.parse().expect("-far"));
            }
            "-pick" => pick = val().parse().expect("-pick"),
            "-one" => one = true,
            "-stay" => stay = true,
            "-deep" => deep = true,
            _ => files.push(a),
        }
    }
    let src: Vec<String> = files.iter().map(|f| std::fs::read_to_string(f).unwrap_or_else(|e| panic!("{f}: {e}"))).collect();
    let head: String = src[0].lines().take_while(|l| !l.starts_with("active")).map(|l| format!("{l}\n")).collect();
    let plain = Measure::new(2400 * ROUNDS as i32, ROUNDS as u32).with_lag_arg(lag.as_deref());
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());

    if mode == "eval" {
        let m = if energy > 0 { plain.energy(480, 720, energy, SEARCH_SEED) } else { plain };
        let rots: Vec<String> = std::io::stdin().lock().lines().map(|l| l.expect("stdin")).map(|l| l.trim().trim_end_matches(';').replace(" | ", "; ")).filter(|l| !l.is_empty()).collect();
        let who = |r: &str| r.trim().split(' ').next().unwrap().to_string();
        let mut roots: std::collections::HashMap<String, Vec<ananke::sim::eval::Fight>> = Default::default();
        for r in &rots {
            roots.entry(who(r)).or_insert_with_key(|w| m.roots(&m.fight(&format!("{head}active {w};\n")).expect("fight")));
        }
        let play = |r: &String| -> Option<(f64, f64)> {
            let (all, end) = (code(r), code(""));
            let v: Option<Vec<(Dps, f64)>> = roots[&who(r)]
                .iter()
                .map(|f| {
                    let mut f = f.clone();
                    f.extend(end.clone(), i32::MAX).ok()?;
                    if f.extend(all.clone(), m.d).ok()? {
                        f.extend(end.clone(), m.d).ok()?;
                    }
                    m.play(&mut f).ok()?;
                    let o = m.value(&f);
                    // со случайной энергией сорванный бой входит в среднее, без неё это не ротация
                    (energy > 0 || o.whole && f.sim.dropped == 0).then(|| (o.dps, f.sim.result().0 as f64 / 60.0))
                })
                .collect();
            let (d, t): (Vec<Dps>, Vec<f64>) = v?.into_iter().unzip();
            Some((dps_of(&d), mean(&t)))
        };
        let v: Vec<Option<(f64, f64)>> = rots.par_iter().map(play).collect();
        for x in v {
            match x {
                Some((d, t)) => writeln!(out, "{d:.1} {t:.3}"),
                None => writeln!(out, "-"),
            }
            .expect("write");
        }
        return;
    }

    // отмены — все, как у solve
    let (mut team, _) = Team::new(&plain, &src[0], ROUNDS, false, true);
    for s in &src[1..] {
        for a in Team::new(&plain, &format!("{head}{}", tail(s)), ROUNDS, false, true).0.list {
            if !team.list.iter().any(|b: &Act| b.who == a.who && b.what == a.what) {
                team.list.push(a);
            }
        }
    }
    let m = if rolls > 0 { plain.clone().energy(480, 720, rolls as u32, SEARCH_SEED) } else { plain.clone() };
    let chosen: Vec<(usize, f64)> = (0..rolls.max(1)).map(|i| (i, 1.0 / rolls.max(1) as f64)).collect();
    let mut p = Polish::new(&m, &team, &chosen);
    let starts: Vec<Rot> = src.iter().zip(&files).map(|(s, f)| p.read(&lines(s)).unwrap_or_else(|| panic!("{f}: an unknown action"))).collect();
    let text = |r: &Rot| p_text(&team, r);

    if mode == "edits" {
        p.drop = 9.0;
        let r = &starts[0];
        let base = p.value(r).expect("a whole fight");
        writeln!(out, "{base:.1}").unwrap();
        let like = ROUNDS / 2;
        let all = (1u32 << ROUNDS) - 1;
        let edits = p.edits(&r[like]);
        let sweep = |set: u32, v: &[Edit]| -> Vec<(f64, Edit)> {
            let jobs = v.iter().filter_map(|&e| Some((Polish::with(r, set, like, e)?, e))).collect();
            let mut v: Vec<(f64, Edit)> = p.play(r, base, jobs).into_iter().map(|x| (x.0, x.2)).collect();
            v.sort_by(|a, b| b.0.total_cmp(&a.0));
            v
        };
        let (a, b) = (sweep(all, &edits), sweep(1 << like, &edits));
        eprintln!("правок круга {}, играются во всех {}, в одном {}", edits.len(), a.len(), b.len());
        let mut pick: Vec<Edit> = vec![];
        for (_, e) in a.iter().take(top).chain(b.iter().take(top)) {
            if !pick.contains(e) {
                pick.push(*e);
            }
        }
        let mut table = vec![vec![f64::NAN; all as usize + 1]; pick.len()];
        for set in 1..=all {
            for (d, e) in sweep(set, &pick) {
                table[pick.iter().position(|x| *x == e).unwrap()][set as usize] = d;
            }
        }
        for (e, row) in pick.iter().zip(&table) {
            let one = Polish::with(r, 1 << like, like, *e).map(|x| team_text(&team, &x[like])).unwrap_or_default();
            let v: Vec<String> = row[1..].iter().map(|x| format!("{x:.0}")).collect();
            writeln!(out, "{e:?}\t{}\t{one}", v.join(" ")).unwrap();
        }
        return;
    }

    if mode == "pairs" {
        // правки всех кругов и пары из них — ротациями; считает их `eval`
        p.drop = 9.0;
        let r = &starts[0];
        let base = p.value(r).expect("a whole fight");
        let (like, all) = (ROUNDS / 2, (1u32 << ROUNDS) - 1);
        let mut seen = std::collections::HashSet::from([r.clone()]);
        let jobs: Vec<(Rot, Edit)> = p.edits(&r[like]).into_iter().filter_map(|e| Some((Polish::with(r, all, like, e)?, e))).filter(|x| seen.insert(x.0.clone())).collect();
        let mut v = p.play(r, base, jobs);
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        v.truncate(top);
        writeln!(out, "-\t-\t{}", text(r)).unwrap();
        for (i, x) in v.iter().enumerate() {
            writeln!(out, "{i}\t-\t{}", text(&x.1)).unwrap();
        }
        let place = |e: &Edit| match *e {
            Edit::Insert(p, _) | Edit::Delete(p, _) | Edit::Replace(p, _) => p,
            Edit::Move(a, _, b) => a.max(b),
        };
        let mut done = 0;
        for k in 0..n as u64 * 20 {
            let (i, j) = (mix(seed ^ k << 20) as usize % v.len(), mix(!seed ^ k << 20) as usize % v.len());
            // сначала дальняя правка: она не сдвигает места ближней
            if done == n || i == j || place(&v[i].2) <= place(&v[j].2) {
                continue;
            }
            let Some(x) = Polish::with(&v[i].1, all, like, v[j].2) else { continue };
            if seen.insert(x.clone()) {
                writeln!(out, "{i}\t{j}\t{}", text(&x)).unwrap();
                done += 1;
            }
        }
        return;
    }

    assert_eq!(mode, "peaks");
    let t0 = Instant::now();
    let late = || t0.elapsed().as_secs_f64() > secs;
    let quiet = |_: &str, _: f64| ();
    let all = (1u32 << ROUNDS) - 1;
    let chain = |k: usize| -> Option<String> {
        if late() {
            return None;
        }
        let mut turn = (seed << 40) + ((k as u64) << 20);
        let mut roll = |n: usize| {
            turn += 1;
            (mix(turn) % n.max(1) as u64) as usize
        };
        let from = k % starts.len();
        let d0 = p.value(&starts[from])?;
        let mut tries: Vec<(f64, Rot, usize)> = vec![];
        for _ in 0..pick {
            let want = far.0 + roll(far.1 - far.0 + 1);
            let (mut d, mut x, mut done) = (d0, starts[from].clone(), 0);
            // правка, с которой бой не играется, не считается
            for _ in 0..want * 20 {
                if done == want {
                    break;
                }
                let like = roll(ROUNDS);
                let edits = p.edits(&x[like]);
                let Some(y) = Polish::with(&x, if one { 1 << like } else { all }, like, edits[roll(edits.len())]) else { continue };
                if let Some(v) = p.value(&y).filter(|_| y != x) {
                    (x, d, done) = (y, v, done + 1);
                }
            }
            tries.push((d, x, done));
        }
        tries.sort_by(|a, b| b.0.total_cmp(&a.0));
        let (d, x, done) = tries.swap_remove(roll(pick.div_ceil(5)));
        let end = if stay { (d, x) } else { p.descend(&x, deep, 0, &late, &quiet)? };
        (stay || !late()).then(|| format!("{from}\t{done}\t{d:.0}\t{:.0}\t{}", end.0, text(&end.1)))
    };
    let v: Vec<String> = (0..n).into_par_iter().with_max_len(1).filter_map(chain).collect();
    for l in v {
        writeln!(out, "{l}").unwrap();
    }
    eprintln!("{:.1} с", t0.elapsed().as_secs_f64());
}

/// Программа конфига.
fn tail(s: &str) -> String {
    s.lines().skip_while(|l| !l.starts_with("active")).map(|l| format!("{l}\n")).collect()
}

fn team_text(team: &Team, c: &[u8]) -> String {
    pronoia::search::acts::text(&team.list, &team.names, c)
}

fn p_text(team: &Team, r: &Rot) -> String {
    r.iter().map(|c| team_text(team, c)).collect::<Vec<_>>().join(" | ")
}
