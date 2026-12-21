//! Оценка ротаций из конфигов одной мерой ([`ananke::sim::measure`]).
//!
//! `score [-rot n] [-tail | -notail] [-gcsim] [-energy от,до,k] [-d кадров] config.txt ...`
//!
//! Без `-rot` бой идёт до конца программы. Печатает число ротаций, их границы, длину боя, урон и
//! DPS. `-notail` — без хвоста после последнего действия, как в gcsim.
//! `-energy 480,720,16` — ещё среднее по 16 раскладам энергии противника раз в 480–720 кадров
//! (та же мера, что у `seqpolish -energy`).
//! `-gcsim` — правила gcsim там, где игра ведёт себя иначе (иначе — правила игры).

use ananke::sim::measure::{FAILED, Measure};
use ananke::sim::run::Step;

fn main() {
    let (mut rot, mut d, mut tail, mut gcsim) = (0u32, 30000, true, false);
    let mut energy: Option<Vec<i64>> = None;
    let mut files = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-rot" => rot = args.next().and_then(|x| x.parse().ok()).expect("-rot"),
            "-d" => d = args.next().and_then(|x| x.parse().ok()).expect("-d"),
            "-tail" => tail = true,
            "-notail" => tail = false,
            "-gcsim" => gcsim = true,
            "-energy" => energy = args.next().map(|x| x.split(',').map(|y| y.trim().parse().expect("-energy")).collect()),
            _ => files.push(a),
        }
    }
    for p in files {
        let src = std::fs::read_to_string(&p).expect("read config");
        // мера с ротациями, а предел числа ротаций ставится отдельно: 0 — вся программа
        let mut f = Measure::new(d, 1).gcsim(gcsim).fight(&src).expect("fight");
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
        if let Some(e) = &energy {
            let m = Measure::new(d, rot).gcsim(gcsim).energy(e[0], e[1], e[2] as u32, 1);
            let f = m.fight(&src).expect("fight");
            let v: Vec<f64> = m.roots(&f).into_iter().map(|g| m.score(g)).collect();
            let ok: Vec<f64> = v.iter().copied().filter(|&x| x > FAILED).collect();
            let mean = ok.iter().sum::<f64>() / ok.len().max(1) as f64;
            let sd = (ok.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (ok.len().max(2) - 1) as f64).sqrt();
            println!("  расклады энергии {}–{}: {} из {} годны, среднее {mean:.1} ± {:.1}, разброс {:.0}–{:.0}", e[0], e[1], ok.len(), v.len(), sd / (ok.len().max(1) as f64).sqrt(),
                ok.iter().copied().fold(f64::INFINITY, f64::min), ok.iter().copied().fold(0.0, f64::max));
        }
    }
}
