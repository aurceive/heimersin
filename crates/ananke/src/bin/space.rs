//! Размер пространства ротаций: число различных ротаций (последовательностей выборов
//! действий) и число различных состояний боя по времени — точная динамика по всем ротациям
//! коротких боёв ([`ananke::sim::choose::exact_optimum`] без отсечений).
//!
//! `space config.txt [-H кадр конца решений] [-m кадров в слое] [-core]`.
//!
//! `space config.txt -walk [-d кадров]` — проход по ротации из конфига: на каждом шаге, где бою
//! нужно действие, — сколько действий возможно (полный набор и `core`); сумма log10 по бою —
//! оценка числа ротаций «той же плотности решений». Ротация — выбор на
//! каждом шаге, когда бою нужно действие: любое допустимое действие активного героя или смена;
//! действие начинается, как только возможно (без ожиданий по своей воле, без позиций и
//! параметров, кроме удержания навыка). Без случайности: средний крит, ожидаемая энергия атак.

use ananke::sim::choose::{Free, exact_optimum};

fn main() {
    ananke::init_threads();
    let (mut h, mut every, mut core, mut file) = (180, 10, false, None);
    let (mut walk, mut d) = (false, 9000);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-H" => h = args.next().and_then(|x| x.parse().ok()).expect("-H"),
            "-m" => every = args.next().and_then(|x| x.parse().ok()).expect("-m"),
            "-core" => core = true,
            "-walk" => walk = true,
            "-d" => d = args.next().and_then(|x| x.parse().ok()).expect("-d"),
            _ => file = Some(a),
        }
    }
    let src = std::fs::read_to_string(file.expect("config")).expect("read config");
    let flags = ananke::sim::Flags { mean_crit: true, expected_hit_energy: true, ..Default::default() };
    let mut fight = ananke::sim::trace::new_fight_with(&src, false, flags).expect("fight");
    if walk {
        return walk_config(fight, d);
    }
    fight.free = Some(Free { horizon: h, core, allow: 0 });
    fight.sim.duration = (h + 120) as f64 / 60.0;
    fight.sim.flags.damage_mode = false;
    let t = std::time::Instant::now();
    let dp = exact_optimum(fight, every, false).expect("optimum");
    println!("кадр | состояний в слое | log10 ротаций (префиксов) | log10 закончившихся");
    for ((f, n), (all, ended)) in dp.layers.iter().zip(&dp.paths) {
        println!("{f:5} | {n:8} | {all:8.3} | {ended:8.3}");
    }
    println!("за {:.1} с; оптимум {:.0}", t.elapsed().as_secs_f64(), dp.opt);
}

fn walk_config(mut f: ananke::sim::eval::Fight, d: i32) {
    use ananke::sim::choose::options;
    use ananke::sim::run::Step;
    f.sim.duration = d as f64 / 60.0;
    f.sim.flags.damage_mode = false;
    f.sim.flags.skip_invalid = true;
    let (mut n, mut lf, mut lc) = (0usize, 0.0f64, 0.0f64);
    let mut hist: std::collections::BTreeMap<usize, usize> = Default::default();
    let mut marks = vec![];
    loop {
        match f.sim.run_phases().expect("fight") {
            Step::Await => {
                let (a, b) = (options(&f.sim, false), options(&f.sim, true));
                if a > 0 {
                    n += 1;
                    lf += (a as f64).log10();
                    lc += (b.max(1) as f64).log10();
                    *hist.entry(a).or_default() += 1;
                }
                let next = f.vm.resume(&mut f.sim).expect("program");
                f.sim.input(next).expect("input");
            }
            Step::Frame => {
                if f.sim.f % 1500 == 0 {
                    marks.push((f.sim.f, n, lf, lc));
                }
                f.frame().expect("frame");
            }
            Step::End => break,
        }
    }
    println!("кадр | решений | log10 ротаций (полный набор) | log10 (core)");
    for (fr, n, a, b) in marks {
        println!("{fr:5} | {n:5} | {a:8.1} | {b:8.1}");
    }
    let secs = f.sim.f as f64 / 60.0;
    println!("итого за {secs:.0} с: решений {n} ({:.2} в секунду); log10 ротаций: полный набор {lf:.1} ({:.2} в секунду, на решение {:.2}), core {lc:.1}", n as f64 / secs, lf / secs, lf / n as f64);
    println!("на 150 с: полный набор ~10^{:.0}, core ~10^{:.0}", lf / secs * 150.0, lc / secs * 150.0);
    println!("вариантов на решении (полный набор): {hist:?}");
}
