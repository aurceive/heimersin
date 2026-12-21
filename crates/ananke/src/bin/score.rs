//! Оценка ротаций из конфигов одной мерой ([`ananke::sim::measure`]).
//!
//! `score [-rot n] [-tail | -notail] [-gcsim] [-d кадров] config.txt ...`
//!
//! Без `-rot` бой идёт до конца программы. Печатает число ротаций, их границы, длину боя, урон и
//! DPS. `-notail` — без хвоста после последнего действия, как в gcsim.
//! `-gcsim` — правила gcsim там, где игра ведёт себя иначе (иначе — правила игры).

use ananke::sim::measure::Measure;
use ananke::sim::run::Step;

fn main() {
    let (mut rot, mut d, mut tail, mut gcsim) = (0u32, 30000, true, false);
    let mut files = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-rot" => rot = args.next().and_then(|x| x.parse().ok()).expect("-rot"),
            "-d" => d = args.next().and_then(|x| x.parse().ok()).expect("-d"),
            "-tail" => tail = true,
            "-notail" => tail = false,
            "-gcsim" => gcsim = true,
            _ => files.push(a),
        }
    }
    for p in files {
        let src = std::fs::read_to_string(&p).expect("read config");
        // мера с ротациями, а предел числа ротаций ставится отдельно: 0 — вся программа
        let mut f = Measure { d, rot: 1, gcsim }.fight(&src).expect("fight");
        f.sim.rotations.limit = rot;
        f.sim.end.tail = tail;
        while f.to_boundary().expect("fight") == Step::Frame {
            assert!(f.sim.f < d, "{p}: longer than {d} frames");
            f.frame().expect("frame");
        }
        let (len, dmg) = f.sim.result();
        let ends: Vec<String> = f.sim.rotations.closed.iter().map(|&x| format!("{:.1}", x as f64 / 60.0)).collect();
        println!(
            "{p}: {} ротаций, {:.2} с, урон {dmg:.0}, {:.1} DPS; пропущено действий {}; границы, с: {}",
            f.sim.rotation_count(),
            len as f64 / 60.0,
            dmg * 60.0 / len as f64,
            f.sim.dropped,
            ends.join(" ")
        );
    }
}
