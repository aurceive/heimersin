//! Оценка ротаций из конфигов одной мерой ([`ananke::search::measure`]).
//!
//! `score [-rot n] [-tail | -notail] [-gcsim] [-energy от,до,k | -fixed] [-d кадров] config.txt ...`
//!
//! Без `-rot` бой идёт до конца программы. Печатает число ротаций, их границы, длину боя, урон и
//! DPS. `-notail` — без хвоста после последнего действия, как в gcsim.
//! Первая строка — один бой без случайности. С `-rot` вторая — среднее по случайной энергии
//! противника и атак (по умолчанию `-energy 480,720,300`), это и есть цель; расклады — проверочные,
//! поиск их не видел. Первый конфиг в списке — основа для процентов. `-fixed` — без второй строки.
//! `-gcsim` — правила gcsim там, где игра ведёт себя иначе (иначе — правила игры).

use ananke::search::measure::{Measure, Stats};
use ananke::sim::run::Step;

fn main() {
    let (mut rot, mut d, mut tail, mut gcsim) = (0u32, 30000, true, false);
    let (mut energy, mut fixed): (Option<String>, bool) = (None, false);
    let mut first: Option<Stats> = None;
    let mut files = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-rot" => rot = args.next().and_then(|x| x.parse().ok()).expect("-rot"),
            "-d" => d = args.next().and_then(|x| x.parse().ok()).expect("-d"),
            "-tail" => tail = true,
            "-notail" => tail = false,
            "-gcsim" => gcsim = true,
            "-energy" => energy = args.next(),
            "-fixed" => fixed = true,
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
        let m = Measure::new(d, rot).gcsim(gcsim).with_energy_arg(energy.as_deref(), fixed, 300);
        if !m.rolls.is_empty() {
            let c = m.check(m.rolls.len() as u32);
            let s = c.stats(&c.fight(&src).expect("fight"));
            let vs = first.as_ref().map_or(String::new(), |b| {
                let (p, e) = s.versus(b);
                format!(", {p:+.2} ± {e:.2}% к первой")
            });
            println!("  случайная энергия: {:.0} ± {:.0}{vs}; худший бой {:.0}, все ротации в {} из {}", s.mean, s.se, s.min, s.whole, s.each.len());
            first.get_or_insert(s);
        }
    }
}
