//! Спуск по правкам круга во всех кругах сразу (docs/search/solve.md): `polish ротация.txt [-o out] [-s секунд] [-pairs n] [-climb] [-drop доля]`.
//! `-shake 2,4,0,0.01/1,1,0.03,0.1` — встряски, виды через `/`: правок от и до, потеря от и до.
//! `-climb` — чередовать с проходами пучка.
//! Без случайности.

use std::time::Instant;

use pronoia::search::beam::Team;
use pronoia::search::measure::Measure;
use pronoia::search::polish::{Kick, Polish, even};

fn main() {
    ananke::init_threads();
    let (mut files, mut out, mut secs, mut pairs, mut all, mut drop, mut climb) = (vec![], None, 60.0f64, 40usize, false, 0.01f64, false);
    let (mut shake, mut seed, mut deep) = (String::new(), 1u64, 0.997f64);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut val = || args.next().unwrap_or_else(|| panic!("{a} needs a value"));
        match a.as_str() {
            "-o" => out = Some(val()),
            "-s" => secs = val().parse().expect("-s"),
            "-pairs" => pairs = val().parse().expect("-pairs"),
            "-all" => all = true,
            "-climb" => climb = true,
            "-deep" => deep = val().parse().expect("-deep"),
            "-seed" => seed = val().parse().expect("-seed"),
            "-shake" => shake = val(),
            "-drop" => drop = val().parse().expect("-drop"),
            _ => files.push(a),
        }
    }
    let src = std::fs::read_to_string(&files[0]).expect("read rotation");
    let m = Measure::new(14400, 6);
    let (team, start) = Team::new(&m, &src, 6, false, all);
    let num = |x: &str| x.parse::<f64>().expect("-shake");
    let kinds: Vec<Kick> = shake
        .split('/')
        .filter(|x| !x.is_empty())
        .map(|k| {
            let v: Vec<f64> = k.split(',').map(num).collect();
            Kick { edits: (v[0] as usize, v[1] as usize), loss: (v[2], v[3]) }
        })
        .collect();
    let mut p = Polish::new(&m, &team, &[(0, 1.0)]);
    p.drop = drop;
    p.deep = deep;
    let r = p.read(&start).expect("unknown action");
    // круги ротации одинаковы, кроме первого
    let r = if even(&r) { r } else { p.level(&r).expect("no circle can be repeated").1 };
    let t = Instant::now();
    println!("начало {:.0}", p.value(&r).expect("the rotation has no value"));
    let log = |what: &str, d: f64| println!("[{:5.1} с] {what}: {d:.0}", t.elapsed().as_secs_f64());
    let late = || t.elapsed().as_secs_f64() > secs;
    let (d, x) = if !kinds.is_empty() { p.shake(&r, &[], &kinds, false, seed, &late, &log) } else if climb { p.climb(&r, &late, &log) } else { p.descend(&r, true, pairs, &late, &log) }.expect("value");
    println!("итог {d:.1} за {:.1} с", t.elapsed().as_secs_f64());
    if let Some(o) = out {
        std::fs::write(format!("{o}.txt"), team.file(&p.write(&x))).expect("write");
    }
}
