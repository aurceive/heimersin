//! Оценка ротаций из конфигов одной мерой ([`pronoia::search::measure`]).
//!
//! `score [-rot n] [-hits | -notail] [-gcsim] [-energy от,до,k | -fixed] [-lag от,до] [-d кадров] [-hp] config.txt ...`
//!
//! Без `-rot` бой идёт до конца программы. Печатает число ротаций, их границы, длину боя, урон и
//! DPS. Последняя ротация длится как одна из второй–пятой, самая выгодная (docs/theory/rotation.md); без `-rot` бой
//! кончается последним действием. `-hits` — прежним правилом, `-notail` — самим действием, как в gcsim.
//! Первая строка — один бой без случайности. С `-rot` вторая — среднее по случайной энергии
//! противника и атак (по умолчанию `-energy 480,720,300`), это и есть цель; расклады — проверочные,
//! поиск их не видел. Первый конфиг в списке — основа для процентов. `-fixed` — без второй строки.
//! `-lag` — задержка перед каждым действием, кадры: по умолчанию 0–10, `0,0` — без неё; в первой строке — средняя.
//! `-hp`: the enemy has as much HP as the team deals on average, so effects of its HP count (docs/v1.md, "The HP of the
//! enemy"); in the second line only.
//! `-gcsim` — правила gcsim без задержки, там, где игра ведёт себя иначе (иначе — правила игры).

use pronoia::search::hp;
use pronoia::search::measure::{Measure, Stats};
use ananke::sim::rotation::Tail;
use ananke::sim::run::Step;
use rayon::prelude::*;

fn main() {
    let (mut rot, mut d, mut tail, mut gcsim) = (0u32, 30000, Tail::Best, false);
    let mut own_hp = false;
    let (mut energy, mut fixed, mut lag): (Option<String>, bool, Option<String>) = (None, false, None);
    let mut first: Option<Stats> = None;
    let mut files = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-rot" => rot = args.next().and_then(|x| x.parse().ok()).expect("-rot"),
            "-d" => d = args.next().and_then(|x| x.parse().ok()).expect("-d"),
            "-hits" => tail = Tail::Hits,
            "-notail" => tail = Tail::None,
            "-gcsim" => gcsim = true,
            "-hp" => own_hp = true,
            "-energy" => energy = args.next(),
            "-fixed" => fixed = true,
            "-lag" => lag = args.next(),
            _ => files.push(a),
        }
    }
    for p in files {
        let src = std::fs::read_to_string(&p).expect("read config");
        // мера с ротациями, а предел числа ротаций ставится отдельно: 0 — вся программа
        let mut f = Measure::new(d, 1).gcsim(gcsim).with_lag_arg(lag.as_deref()).fight(&src).expect("fight");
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
        let m = Measure { tail, ..Measure::new(d, rot).gcsim(gcsim).with_lag_arg(lag.as_deref()).with_energy_arg(energy.as_deref(), fixed, 300) };
        if !m.rolls.is_empty() {
            let c = m.check(m.rolls.len() as u32);
            let (c, s) = if own_hp {
                let (c, s) = hp::own(&c, &src, None).expect("fight");
                if let ananke::sim::enemy::Hp::Pool(hp) = c.hp {
                    println!("  enemy HP {hp:.0}");
                }
                (c, s)
            } else {
                let s = c.stats(&c.fight(&src).expect("fight"));
                (c, s)
            };
            let vs = first.as_ref().map_or(String::new(), |b| {
                let (p, e) = s.versus(b);
                format!(", {p:+.2} ± {e:.2}% к первой")
            });
            // действие, которое в каком-то раскладе невозможно (gcsim на нём бой прекращает), здесь пропускается
            let skipped = c.roots(&c.fight(&src).expect("fight")).into_par_iter().filter(|f| {
                let mut g = f.clone();
                c.play(&mut g).is_ok() && g.sim.dropped > 0
            });
            let skipped = match skipped.count() {
                0 => String::new(),
                n => format!("; с невозможным действием {n}"),
            };
            println!("  случайная энергия: {:.0} ± {:.0}{vs}; худший бой {:.0}, все ротации в {} из {}{skipped}", s.mean, s.se, s.min, s.whole, s.each.len());
            first.get_or_insert(s);
        }
    }
}
