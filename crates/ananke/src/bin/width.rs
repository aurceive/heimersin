//! Ширина графа ротаций: бой без программы, на каждом шаге — все допустимые действия
//! ([`ananke::sim::choose`]), равные состояния сливаются. Печатает, сколько различных состояний
//! на кадре.
//!
//! `width config.txt [-m кадров между слияниями] [-h кадр конца решений] [-stop кадр]
//! [-cap состояний] [-det] [-nodist] [-mix]`. `-det` — ожидаемая энергия обычных атак (без
//! случайности, как O т1); `-nodist` — энергия без распределения; `-mix` — смешивать
//! распределения энергии при слиянии (верно только для готовой ротации).

use std::time::Instant;

use ananke::sim::choose::Free;
use std::collections::HashSet;

use ananke::sim::data::Words;
use ananke::sim::explore::{Opts, explore_with, parts};

fn main() {
    ananke::init_threads();
    let mut o = Opts { merge_every: 10, strict_points: true, verbose: true, ..Opts::default() };
    let (mut horizon, mut det, mut file, mut core, mut why) = (6000, false, None, false, false);
    let mut args = std::env::args().skip(1);
    let num = |args: &mut dyn Iterator<Item = String>, what: &str| -> f64 {
        args.next().and_then(|v| v.parse().ok()).unwrap_or_else(|| panic!("{what}: number"))
    };
    while let Some(a) = args.next() {
        match a.as_str() {
            "-m" => o.merge_every = num(&mut args, "-m") as i32,
            "-h" => horizon = num(&mut args, "-h") as i32,
            "-stop" => o.stop_at = num(&mut args, "-stop") as i32,
            "-cap" => o.stop_above = num(&mut args, "-cap") as usize,
            "-det" => det = true,
            "-nodist" => o.energy_dist = false,
            "-mix" => o.strict_points = false,
            "-core" => core = true,
            "-why" => why = true,
            _ => file = Some(a),
        }
    }
    let file = file.expect("config");
    let flags = ananke::sim::Flags { mean_crit: true, expected_hit_energy: det, ..Default::default() };
    let src = std::fs::read_to_string(&file).expect("read config");
    let mut fight = ananke::sim::trace::new_fight_with(&src, false, flags).expect("fight");
    fight.free = Some(Free { horizon, core, allow: 0 });
    if why {
        o.keep_frontier_at = o.stop_at.max(1);
    }
    let t = Instant::now();
    let r = explore_with(fight, &o).expect("explore");
    let m = &r.profile.merges;
    let peak = m.iter().max_by_key(|x| x.2).copied().unwrap_or_default();
    println!(
        "{file}: слияний {}, последнее на кадре {}; наибольшая ширина {} на кадре {}; концов {}; кадров счёта {}; {:.2} с",
        m.len(),
        m.last().map_or(0, |x| x.0),
        peak.2,
        peak.0,
        r.ends,
        r.frames_run,
        t.elapsed().as_secs_f64()
    );
    if why && !r.frontier_states.is_empty() {
        // части состояния: различных значений и сколько состояний без части
        let untimed_parts = std::env::var_os("UNTIMED").is_some();
        let all: Vec<Vec<(String, Words)>> = r
            .frontier_states
            .iter()
            .map(|x| if untimed_parts { ananke::sim::explore::parts_untimed(&x.0) } else { parts(&x.0) })
            .collect();
        let names: Vec<String> = all[0].iter().map(|x| x.0.clone()).collect();
        let distinct = |keep: &dyn Fn(&str) -> bool| -> usize {
            let mut set = HashSet::new();
            for st in all.iter() {
                let k: Vec<u128> = st.iter().filter(|x| keep(&x.0)).map(|x| x.1.digest()).collect();
                set.insert(k);
            }
            set.len()
        };
        println!("состояний {}, по частям: {}", all.len(), distinct(&|_| true));
        let mut fr: Vec<_> = r.frontier_states.iter().map(|x| x.0.clone()).collect();
        let untimed: HashSet<u128> = fr.iter_mut().map(ananke::sim::explore::untimed_key).collect();
        let shifted: HashSet<u128> = fr.iter_mut().map(ananke::sim::explore::shift_key).collect();
        println!("с точностью до сдвига: {}; без кадров событий и энергии: {}", shifted.len(), untimed.len());
        // какие части надо забыть, чтобы состояния слились: жадно по наибольшему слиянию
        let mut dropped: Vec<String> = Vec::new();
        let mut line = Vec::new();
        while dropped.len() < 8 {
            let best = names
                .iter()
                .filter(|n| !dropped.contains(n))
                .map(|n| (distinct(&|x| x != n && !dropped.iter().any(|d| d == x)), n))
                .min();
            let Some((k, n)) = best else { break };
            dropped.push(n.clone());
            line.push(format!("−{n} → {k}"));
        }
        println!("забывая части: {}", line.join(", "));
        println!("часть: значений / состояний без неё");
        for n in names.iter() {
            println!("  {n:24} {:6} / {}", distinct(&|x| x == n), distinct(&|x| x != n));
        }
    }
}
