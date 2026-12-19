//! Точное матожидание боя по всем ветвям случайности (средний крит, случайная энергия):
//! `exact config.txt... [-m кадров между слияниями] [-why]` (`-why` — чем различаются конечные состояния).

use std::time::Instant;

fn main() {
    let mut m = 60;
    let mut why = false;
    let mut files = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "-why" {
            why = true;
        } else if a == "-m" {
            m = args.next().and_then(|v| v.parse().ok()).expect("-m frames");
        } else {
            files.push(a);
        }
    }
    let flags = ananke::sim::Flags { mean_crit: true, ..Default::default() };
    for f in files {
        let src = std::fs::read_to_string(&f).expect("read config");
        let fight = ananke::sim::trace::new_fight_with(&src, false, flags.clone()).expect("fight");
        let t = Instant::now();
        let r = ananke::sim::explore::explore_with(fight, m, why).expect("explore");
        if why {
            // чем различаются конечные состояния: части и сколько пар ими различаются
            let mut count = std::collections::BTreeMap::new();
            let e = &r.end_states;
            for i in 0..e.len().min(60) {
                for j in i + 1..e.len().min(60) {
                    for d in ananke::sim::explore::diff(&e[i].0, &e[j].0) {
                        *count.entry(d).or_insert(0) += 1;
                    }
                }
            }
            println!("{count:?}");
        }
        println!(
            "{f}: DPS {:.4}, урон {:.2}, кадров {:.3}, вероятность {:.12}; концов {}, ветвей на кадре до {}, кадров счёта {}; {:.2} с",
            r.dps,
            r.damage,
            r.frames,
            r.prob,
            r.ends,
            r.peak,
            r.frames_run,
            t.elapsed().as_secs_f64()
        );
    }
}
