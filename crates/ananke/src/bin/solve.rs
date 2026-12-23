//! Ротация с нуля: по отряду и сборке, без готового примера (docs/solve.md).

use std::time::Instant;

use ananke::sim::beam::{self, Found, Opts, Team, mean};
use ananke::sim::measure::{Measure, SEARCH_SEED};
use ananke::sim::plan::{self, Carry, Circle, Exit, Plan, Squad};
use rayon::prelude::*;

struct Clock(Instant);
impl Clock {
    fn now(&self) -> f64 {
        self.0.elapsed().as_secs_f64()
    }
}

fn main() {
    ananke::init_threads();
    let (mut files, mut out, mut secs, mut carry, mut rolls) = (vec![], None, 120.0f64, None, 64u32);
    let mut seeds_only = false;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut val = || args.next().unwrap_or_else(|| panic!("{a} needs a value"));
        match a.as_str() {
            "-o" => out = Some(val()),
            "-s" => secs = val().parse().expect("-s"),
            "-carry" => carry = Some(val()),
            "-rolls" => rolls = val().parse().expect("-rolls"),
            "-seeds" => seeds_only = true,
            _ => files.push(a),
        }
    }
    let clock = Clock(Instant::now());
    let src = std::fs::read_to_string(&files[0]).expect("read config");
    let head: String = src.lines().take_while(|l| !l.starts_with("active") && !l.starts_with("fn ")).map(|l| format!("{l}\n")).collect();
    let rounds = 6;
    let fixed = Measure::new(2400 * rounds as i32, rounds as u32);
    let any = fixed.fight(&format!("{head}active {};\n", first_name(&head))).expect("config");
    let names: Vec<String> = any.sim.chars.iter().map(|c| c.key.clone()).collect();
    let hits: Vec<usize> = any.sim.chars.iter().map(|c| c.normal_hit_num as usize).collect();
    let squad = Squad { head: head.clone(), names: names.clone(), hits, m: fixed.clone(), wide: false, exits: 1, rolls: 0 };
    // начала: каждый порядок поддержек, касты по готовности и с ожиданием
    let carries: Vec<usize> = (0..names.len()).filter(|&c| carry.as_ref().is_none_or(|x| *x == names[c])).collect();
    let mut jobs: Vec<(usize, Vec<usize>, bool)> = vec![];
    for &c in &carries {
        for o in plan::orders(&(0..names.len()).filter(|&x| x != c).collect::<Vec<_>>()) {
            for wait in [false, true] {
                jobs.push((c, o.clone(), wait));
            }
        }
    }
    let built: Vec<(f64, Plan, f64)> = jobs
        .par_iter()
        .filter_map(|(c, order, wait)| {
            let main = Carry { hits: squad.hits[*c], cancel: 0, skill: 1, burst: 1, first: 0, extra: 0, field: 600 };
            let mut slots: Vec<(usize, Exit)> = order.iter().map(|&x| (x, Exit { skills: 1, burst: 1, attack: 0, wait: *wait })).collect();
            slots.push((*c, Exit { skills: 1, burst: 1, attack: 0, wait: false }));
            let mut cur = Plan { carry: *c, half: vec![Circle { slots, main }] };
            let mut best = squad.play(&cur).map_or(0.0, |x| x.0);
            plan::fit_circle(&squad, &mut cur, &mut best, 0);
            (best > 0.0).then(|| (best, cur, clock.now()))
        })
        .collect();
    let mut seeds: Vec<(f64, Vec<String>, String)> = vec![];
    for (d, p, _) in &built {
        let order: Vec<&str> = p.half[0].slots.iter().map(|x| &names[x.0][..3]).collect();
        let c = fixed.circles(&squad.program(p)).expect("circles");
        if c.len() == rounds {
            seeds.push((*d, c, order.join("-")));
        }
    }
    seeds.sort_by(|a, b| b.0.total_cmp(&a.0));
    seeds.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-6);
    println!("[{:5.1} с] начала: {}", clock.now(), seeds.iter().map(|x| format!("{} {:.0}", x.2, x.0)).collect::<Vec<_>>().join(", "));
    if seeds_only {
        return;
    }
    let (team, _) = Team::new(&fixed, &format!("{head}active {};\n{}", seeds[0].1[0].split(' ').next().unwrap(), seeds[0].1.iter().map(|x| format!("{x};\n")).collect::<String>()), rounds, false, false);
    // спуск: дешёвые проходы всем, дорогие — лучшим
    let mut pool: Vec<(Found, String)> = seeds.into_iter().map(|(dps, circles, tag)| (Found { dps, circles }, tag)).collect();
    let cheap = Opts { width: 2, part: 2, bin: 60, ahead: 9, ..Opts::default() };
    let mid = Opts { width: 10, part: 5, bin: 30, ahead: 1, ..Opts::default() };
    let dear = Opts { width: 40, part: 8, bin: 30, ahead: 1, ..Opts::default() };
    let stages: [(&str, &Opts, usize, usize); 4] = [("всем", &cheap, 99, 2), ("половине", &mid, 6, 1), ("четырём", &mid, 4, 3), ("двум", &dear, 2, 3)];
    for (name, o, keep, times) in stages {
        pool.truncate(keep);
        pool.par_iter_mut().for_each(|x| {
            for _ in 0..times {
                if clock.now() > secs {
                    break;
                }
                match beam::pass(&fixed, &fixed, &team, &x.0.circles, x.0.dps, o, 1).0.into_iter().next() {
                    Some(b) => x.0 = b,
                    None => break,
                }
            }
        });
        pool.sort_by(|a, b| b.0.dps.total_cmp(&a.0.dps));
        println!("[{:5.1} с] {name}: {}", clock.now(), pool.iter().take(8).map(|x| format!("{} {:.0}", x.1, x.0.dps)).collect::<Vec<_>>().join(", "));
    }
    let m = Measure::new(2400 * rounds as i32, rounds as u32).energy(480, 720, rolls, SEARCH_SEED);
    let score = |c: &[String]| team.each(&m.check(300), c).map_or(0.0, |v| mean(&v));
    for x in &pool {
        println!("[{:5.1} с] {}: без случайности {:.0}, 300 раскладов {:.0}", clock.now(), x.1, x.0.dps, score(&x.0.circles));
    }
    if let Some(o) = &out {
        std::fs::write(format!("{o}.txt"), team.file(&pool[0].0.circles)).expect("write");
    }
}

fn first_name(head: &str) -> &str {
    head.lines().find_map(|l| l.split_once(" char ").map(|x| x.0)).expect("a hero")
}
