//! Журнал урона: формула одного боя даёт для другой сборки тот же урон, что и новый бой, — до бита.

use pronoia::build::{Art, TeamConfig};
use pronoia::kqms::{SANDS, sub};
use pronoia::search::journal::{Journal, Look, SURE, build, stat_name};
use pronoia::search::measure::{CHECK_SEED, Measure};
use rayon::prelude::*;

const TEAMS: [&str; 6] = ["user", "varka", "flins", "mitya", "mizuki", "sandrone"];

fn config(team: &str) -> String {
    std::fs::read_to_string(format!("{}/../../rotations/{team}/best.txt", env!("CARGO_MANIFEST_DIR"))).expect("config")
}

/// Сколько раз формула дала ответ; каждый ответ сверен с боем.
fn check(team: &str, builds: u64, same_er: bool) -> (usize, usize) {
    let src = config(team);
    let (s, own) = TeamConfig::parse(&src).expect("team");
    let m = Measure::new(30000, 6).energy(480, 720, 4, CHECK_SEED);
    let j = Journal::new(&m, &src).expect("journal");
    let er = sub("er").unwrap();
    let known: usize = (0..builds)
        .into_par_iter()
        .map(|i| {
            let arts: Vec<Art> = own.iter().enumerate().map(|(c, o)| {
                let a = Art::random(i * 100 + c as u64 + 1);
                if same_er { a.with_er(o.free[er], SANDS[o.sands as usize] == "er") } else { a }
            }).collect();
            let text = s.text(&arts);
            let by = j.each(&build(&text).expect("build"));
            let fights = m.roots(&m.fight(&text).expect("fight"));
            by.iter().zip(fights).filter(|(x, _)| x.is_some()).map(|(x, mut f)| {
                m.play(&mut f).expect("fight");
                let (ends, played) = (x.clone().unwrap(), f.sim.results());
                assert_eq!(ends, played, "{team}, сборка {i}");
            }).count()
        })
        .sum();
    (known, builds as usize * j.parts.len())
}

#[test]
fn formula_equals_fight() {
    for s in TEAMS {
        let (known, all) = check(s, 50, true);
        // у Мити и Мидзуки ход боя зависит ещё от крит. шанса носителя «Фавония»
        let least = if matches!(s, "mitya" | "mizuki") { 0 } else { all };
        assert!(known >= least, "{s}: {known} из {all}");
        assert!(known > 0, "{s}");
    }
}

/// С другим ВЭ ход боя меняется, и формула обязана это заметить, а не ошибиться.
#[test]
fn formula_refuses_other_course() {
    for s in TEAMS {
        let (known, all) = check(s, 50, false);
        assert!(known < all, "{s}: {known} из {all}");
    }
}

#[test]
fn reason_is_named() {
    let src = config("user");
    let (s, own) = TeamConfig::parse(&src).expect("team");
    let m = Measure::new(30000, 6).energy(480, 720, 4, CHECK_SEED);
    let j = Journal::new(&m, &src).expect("journal");
    let same = build(&src).unwrap();
    assert!(j.parts.iter().all(|f| f.why(&same).is_empty()));
    // у Даники нет свободных роллов ВЭ — взрывы опаздывают
    let mut arts = own.clone();
    arts[2] = arts[2].with_er(0, false);
    let b = build(&s.text(&arts)).unwrap();
    let why: std::collections::BTreeSet<String> = j.parts.iter().flat_map(|f| f.why(&b)).map(|i| stat_name(&src, i)).collect();
    assert_eq!(why.into_iter().collect::<Vec<_>>(), ["danica er"]);
}

/// Подбор статов по журналу доходит до сборки, которую прежняя мера — настоящие бои — не улучшает ни одним ходом.
#[test]
fn fitted_build_is_a_local_optimum() {
    use pronoia::search::fit::{Scorer, climb};
    let src = config("varka");
    let (s, own) = TeamConfig::parse(&src).expect("team");
    let m = Measure::new(30000, 6).energy(480, 720, 8, CHECK_SEED);
    // испорченные статы одного героя
    let mut arts = own.clone();
    arts[0] = Art::random(7);
    let scorer = Scorer::new(&m, &s, &arts).unwrap();
    let fight = |a: &[Art]| m.score(m.fight(&s.text(a)).expect("fight"));
    let from = fight(&arts);
    let v = climb(&scorer, &mut arts, &[None; 4], &mut |_, _, _| {});
    assert!((v / fight(&arts) - 1.0).abs() < 1e-12, "оценка журнала и боя");
    assert!(v > from * 1.05, "{from} → {v}");
    let all: Vec<(usize, Art)> = arts.iter().enumerate().flat_map(|(c, a)| a.moves().into_iter().map(move |b| (c, b))).collect();
    let best = all.par_iter().map(|&(c, a)| {
        let mut x = arts.clone();
        x[c] = a;
        fight(&x)
    }).reduce(|| 0.0, f64::max);
    assert!(best <= v * (1.0 + 1e-9), "{v}, а ход даёт {best}");
}

/// Производные формулы — те же, что у разностей.
#[test]
fn gradient_matches_differences() {
    let src = config("flins");
    let m = Measure::new(30000, 6).energy(480, 720, 2, CHECK_SEED);
    let j = Journal::new(&m, &src).expect("journal");
    let b = build(&src).unwrap();
    let (mut buf, mut adj) = (vec![], vec![]);
    for f in &j.parts {
        let mut g = vec![0.0; b.len()];
        let d = f.gradient(&b, 0, 1.0, &mut g, &mut buf, &mut adj).unwrap();
        assert_eq!(Some(d), f.damage(&b, &mut buf));
        let mut some = 0;
        for i in 0..b.len() {
            let h = 1e-6 * b[i].abs().max(1.0);
            let (mut x, mut y) = (b.clone(), b.clone());
            x[i] += h;
            y[i] -= h;
            let (Some(p), Some(q)) = (f.damage(&x, &mut buf), f.damage(&y, &mut buf)) else { continue };
            let n = (p - q) / (2.0 * h);
            assert!((n - g[i]).abs() <= 1e-4 * n.abs().max(g[i].abs()) + 1e-7 * d, "стат {i}: {n} и {}", g[i]);
            some += (g[i] != 0.0) as usize;
        }
        assert!(some > 10);
    }
}

/// Every team there is.
fn teams() -> Vec<String> {
    let dir = format!("{}/../../rotations", env!("CARGO_MANIFEST_DIR"));
    let mut all: Vec<String> = std::fs::read_dir(dir).unwrap().map(|x| x.unwrap()).filter(|x| x.path().join("best.txt").exists()).map(|x| x.file_name().into_string().unwrap()).collect();
    all.sort();
    all
}

/// The table says the same as the formulas: which builds it holds for exactly, and the damage to rounding. Builds are near
/// the recorded one, so that every team has some with the same course of the fight, and far from it.
#[test]
fn table_equals_formulas() {
    use ananke_journal::journal::Formula;
    let n = ananke::stats::FULL_STATS;
    let er = ananke::gcsl::names::Stat::from_name("er").unwrap().0 as usize;
    let all = teams();
    assert!(all.len() > 15);
    all.par_iter().for_each(|team| {
        let m = Measure::new(14400, 6).energy(480, 720, 4, CHECK_SEED);
        let j = Journal::new(&m, &config(team)).expect("journal");
        let parts: Vec<(&Formula, Vec<f64>)> = j.parts.iter().enumerate().map(|(i, f)| (&**f, (0..4).map(|e| 1.0 + (i + 3 * e) as f64 / 7.0).collect())).collect();
        let mut x = 1u64;
        let mut next = || {
            x = ananke::sim::data::mix(x.wrapping_add(0x9E37_79B9_7F4A_7C15));
            (x >> 11) as f64 / (1u64 << 53) as f64
        };
        // nothing is still; Energy Recharge is; everybody but the first character is
        for what in 0..3 {
            let still: Vec<bool> = (0..j.base.len()).map(|i| [false, i % n == er, i >= n][what]).collect();
            let known: Vec<Option<f64>> = j.base.iter().zip(&still).map(|(v, s)| s.then_some(*v)).collect();
            let t = Formula::collapse(&parts, &known, 0).expect("table");
            let (mut buf, mut both) = (vec![], 0);
            for k in 0..300 {
                // the usual size of a stat of an artifact is a tenth of these
                let far = [0.3, 1e-3, 0.03, 0.3, 1.0, 3.0][k % 6];
                // one stat, half of them or all
                let one = (next() * j.base.len() as f64) as usize;
                let b: Vec<f64> = j.base.iter().enumerate().map(|(i, v)| if still[i] || k % 6 == 0 && i != one || k > 5 && next() < 0.5 { *v } else { v * (1.0 + far * (next() - 0.4)) + if v.abs() < 5.0 { far * (next() - 0.4) } else { 0.0 } }).collect();
                let by: Option<Vec<Vec<f64>>> = parts.iter().map(|(f, k)| f.damage(&b, &mut buf).map(|_| (0..4).map(|e| f.by(e, &buf) * k[e]).collect())).collect();
                let one = t.damage(&b, &mut buf);
                assert_eq!(by.is_some(), one.is_some(), "{team} {what} {k}: guards");
                if let (Some(v), Some(_)) = (by, one) {
                    for e in 0..4 {
                        let (d, v) = (t.by(e, &buf), v.iter().map(|x| x[e]).sum::<f64>());
                        assert!((d / v - 1.0).abs() < 1e-12, "{team} {what} {k}, end {e}: {d}, not {v}");
                    }
                    both += 1;
                }
            }
            println!("{team} {what}: {both} of 300, {:?} for {:?}", t.size(), parts.iter().fold((0, 0), |a, p| (a.0 + p.0.size().0, a.1 + p.0.size().1)));
            assert!(both >= 20, "{team} {what}: {both}");
        }
    });
}

/// The table is made after enough builds, answers for the builds it was made for, and only for them.
#[test]
fn table_is_made_in_time() {
    for team in ["user", "flins", "sandrone"] {
        // as many rolls as the page fits artifacts on: with fewer, chance decides whether the table is short enough to be worth it
        let m = Measure::new(14400, 6).energy(480, 720, 24, CHECK_SEED);
        let j = Journal::new(&m, &config(team)).expect("journal");
        let still: Vec<bool> = (0..j.base.len()).map(|i| i >= ananke::stats::FULL_STATS).collect();
        let mut buf = vec![];
        let exact = j.mean(&j.base, &mut buf).unwrap();
        assert!(matches!(j.look(&j.base, &mut buf), Look::Unknown));
        assert!((0..40).all(|_| j.count(&j.base, &still)), "{team}");
        let Look::About(v) = j.look(&j.base, &mut buf) else { panic!("{team}") };
        assert!((v / exact - 1.0).abs() < SURE / 100.0, "{team}");
        // another character's stat: the table is not for this build
        let mut b = j.base.clone();
        b[ananke::stats::FULL_STATS + 1] += 1.0;
        assert!(matches!(j.look(&b, &mut buf), Look::Unknown), "{team}");
    }
}

/// A rotation whose fights have little in common is left as it is.
#[test]
fn table_is_not_made_in_vain() {
    let m = Measure::new(14400, 6).energy(480, 720, 12, CHECK_SEED);
    let j = Journal::new(&m, &config("hutao")).expect("journal");
    let still = vec![false; j.base.len()];
    assert!(!(0..40).all(|_| j.count(&j.base, &still)));
    assert!(matches!(j.look(&j.base, &mut vec![]), Look::Unknown));
}
