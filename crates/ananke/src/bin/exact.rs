//! Матожидание боя по всем ветвям случайности (средний крит, случайная энергия):
//! `exact config.txt... [-m кадров между слияниями] [-p мин. вероятность] [-k ветвей]
//! [-cap DPS] [-full] [-nodist] [-why]`. С отбором (`-p`, `-k`) ответ — строгий интервал при скорости
//! урона не выше `-cap`; `-full` — слияние по самому виду, а не по хешу; `-nodist` — энергия без распределения; `-why` — чем
//! различаются конечные состояния.

use std::time::Instant;

use ananke::sim::explore::{Opts, diff, explore_with};

fn main() {
    ananke::init_threads();
    let mut o = Opts::default();
    let mut files = Vec::new();
    let mut args = std::env::args().skip(1);
    let num = |args: &mut dyn Iterator<Item = String>, what: &str| -> f64 {
        args.next().and_then(|v| v.parse().ok()).unwrap_or_else(|| panic!("{what}: number"))
    };
    while let Some(a) = args.next() {
        match a.as_str() {
            "-why" => o.keep_ends = true,
            "-full" => o.full_keys = true,
            "-nodist" => o.energy_dist = false,
            "-m" => o.merge_every = num(&mut args, "-m") as i32,
            "-p" => o.min_prob = num(&mut args, "-p"),
            "-k" => o.max_branches = num(&mut args, "-k") as usize,
            "-cap" => o.dps_cap = num(&mut args, "-cap"),
            _ => files.push(a),
        }
    }
    let flags = ananke::sim::Flags { mean_crit: true, ..Default::default() };
    for f in files {
        let src = std::fs::read_to_string(&f).expect("read config");
        let fight = ananke::sim::trace::new_fight_with(&src, false, flags.clone()).expect("fight");
        let t = Instant::now();
        let r = explore_with(fight, &o).expect("explore");
        if o.keep_ends {
            // чем различаются конечные состояния: части и сколько пар ими различаются
            let mut count = std::collections::BTreeMap::new();
            let e = &r.end_states;
            for i in 0..e.len().min(60) {
                for j in i + 1..e.len().min(60) {
                    for d in diff(&e[i].0, &e[j].0) {
                        *count.entry(d).or_insert(0) += 1;
                    }
                }
            }
            println!("{count:?}");
        }
        let b = r.dps_bounds;
        println!(
            "{f}: DPS {:.4} в [{:.4}, {:.4}] (ширина {:.3e}), урон {:.2}, кадров {:.3}; отброшено {:.3e}; концов {}, ветвей на кадре до {}{}, кадров счёта {}; {:.2} с",
            r.dps_estimate(),
            b.lo,
            b.hi,
            b.hi - b.lo,
            r.damage / r.prob,
            r.frames / r.prob,
            r.dropped,
            r.ends,
            r.peak,
            if r.energy_dist { format!(" (точек энергии до {})", r.peak_points) } else { String::new() },
            r.frames_run,
            t.elapsed().as_secs_f64()
        );
    }
}
