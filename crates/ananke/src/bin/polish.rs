//! Спуск по правкам круга во всех кругах сразу (docs/solve.md): `polish ротация.txt [-o out] [-s секунд] [-pairs n] [-climb] [-drop доля]`.
//! `-shake 0.02` — встряски из правок, которые портят не больше чем на 2 %.
//! `-climb` — чередовать с проходами пучка.
//! Без случайности.

use std::time::Instant;

use ananke::sim::beam::Team;
use ananke::sim::measure::Measure;
use ananke::sim::polish::Polish;

fn main() {
    ananke::init_threads();
    let (mut files, mut out, mut secs, mut pairs, mut all, mut drop, mut climb) = (vec![], None, 60.0f64, 40usize, false, 0.01f64, false);
    let (mut shake, mut seed) = (0.0f64, 1u64);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut val = || args.next().unwrap_or_else(|| panic!("{a} needs a value"));
        match a.as_str() {
            "-o" => out = Some(val()),
            "-s" => secs = val().parse().expect("-s"),
            "-pairs" => pairs = val().parse().expect("-pairs"),
            "-all" => all = true,
            // только причесать конец
            "-trim" => secs = -1.0,
            "-climb" => climb = true,
            "-seed" => seed = val().parse().expect("-seed"),
            "-shake" => shake = val().parse().expect("-shake"),
            "-drop" => drop = val().parse().expect("-drop"),
            _ => files.push(a),
        }
    }
    let src = std::fs::read_to_string(&files[0]).expect("read rotation");
    let m = Measure::new(14400, 6);
    let (team, start) = Team::new(&m, &src, 6, false, all);
    let mut p = Polish::new(&m, &team, &[(0, 1.0)]);
    p.drop = drop;
    let r = p.read(&start).expect("unknown action");
    let t = Instant::now();
    println!("начало {:.0}", p.value(&r).expect("the rotation has no value"));
    let log = |what: &str, d: f64| println!("[{:5.1} с] {what}: {d:.0}", t.elapsed().as_secs_f64());
    let late = || t.elapsed().as_secs_f64() > secs;
    let (d, x) = if shake > 0.0 { p.shake(&r, &[], &[shake / 3.0, shake], false, seed, &late, &log) } else if climb { p.climb(&r, &late, &log) } else { p.descend(&r, true, pairs, &late, &log) }.expect("value");
    println!("итог {d:.1} за {:.1} с", t.elapsed().as_secs_f64());
    if let Some(o) = out {
        std::fs::write(format!("{o}.txt"), team.file(&p.write(&p.trim(&x)))).expect("write");
    }
}
