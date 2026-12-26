//! Журнал урона: формула одного боя даёт для другой сборки тот же урон, что и новый бой, — до бита.

use pronoia::build::{Art, Squad};
use pronoia::kqms::{SANDS, sub};
use pronoia::search::journal::{Journal, build, stat_name};
use pronoia::search::measure::{CHECK_SEED, Measure};
use rayon::prelude::*;

const SQUADS: [&str; 6] = ["user", "varka", "flins", "mitya", "mizuki", "sandrone"];

fn config(squad: &str) -> String {
    std::fs::read_to_string(format!("{}/../../rotations/{squad}/best.txt", env!("CARGO_MANIFEST_DIR"))).expect("config")
}

/// Сколько раз формула дала ответ; каждый ответ сверен с боем.
fn check(squad: &str, builds: u64, same_er: bool) -> (usize, usize) {
    let src = config(squad);
    let (s, own) = Squad::parse(&src).expect("squad");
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
                let ((d, l), (len, dmg)) = (x.unwrap(), f.sim.result_num());
                assert_eq!((d.to_bits(), l), (dmg.to_bits(), len), "{squad}, сборка {i}: {d} и {dmg}");
            }).count()
        })
        .sum();
    (known, builds as usize * j.parts.len())
}

#[test]
fn formula_equals_fight() {
    for s in SQUADS {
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
    for s in SQUADS {
        let (known, all) = check(s, 50, false);
        assert!(known < all, "{s}: {known} из {all}");
    }
}

#[test]
fn reason_is_named() {
    let src = config("user");
    let (s, own) = Squad::parse(&src).expect("squad");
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
    let (s, own) = Squad::parse(&src).expect("squad");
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
        let d = f.gradient(&b, 1.0, &mut g, &mut buf, &mut adj).unwrap();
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
