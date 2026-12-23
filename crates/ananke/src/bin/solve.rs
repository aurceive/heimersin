//! Ротация с нуля: по отряду и сборке, без готового примера (docs/solve.md).
//!
//! `solve отряд.txt [-carry герой] [-s секунд] [-o out] [-seeds] [-walk]`. Из файла берётся только сборка — всё до
//! `active`. Этапы: построить круг для каждого порядка поддержек; правки всех кругов — каждому началу; полный
//! спуск — лучшим; правки и пучок по очереди — двум последним. Случайности нет, в конце — проверка на раскладах.
//! `-walk` — разрешить шаг после атаки и тем, у кого он в gcsim не измерен.

use std::time::Instant;

use ananke::sim::acts;
use ananke::sim::beam::{Team, mean};
use ananke::sim::measure::{Measure, SEARCH_SEED};
use ananke::sim::plan::{self, Carry, Circle, Exit, Plan, Squad};
use ananke::sim::polish::{Polish, Rot};
use rayon::prelude::*;

const ROUNDS: usize = 6;

struct Seed {
    dps: f64,
    rot: Rot,
    tag: String,
}

fn main() {
    ananke::init_threads();
    let (mut files, mut out, mut secs, mut carry, mut laps) = (vec![], None, 120.0f64, None, 2usize);
    let (mut seeds_only, mut walk) = (false, false);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut val = || args.next().unwrap_or_else(|| panic!("{a} needs a value"));
        match a.as_str() {
            "-o" => out = Some(val()),
            "-s" => secs = val().parse().expect("-s"),
            "-carry" => carry = Some(val()),
            "-laps" => laps = val().parse().expect("-laps"),
            "-seeds" => seeds_only = true,
            "-walk" => walk = true,
            _ => files.push(a),
        }
    }
    let t0 = Instant::now();
    let now = || t0.elapsed().as_secs_f64();
    let src = std::fs::read_to_string(&files[0]).expect("read config");
    let head: String = src.lines().take_while(|l| !l.starts_with("active") && !l.starts_with("fn ")).map(|l| format!("{l}\n")).collect();
    let fixed = Measure::new(2400 * ROUNDS as i32, ROUNDS as u32);
    let first = head.lines().find_map(|l| l.split_once(" char ").map(|x| x.0)).expect("a hero");
    let any = fixed.fight(&format!("{head}active {first};\n")).expect("config");
    let names: Vec<String> = any.sim.chars.iter().map(|c| c.key.clone()).collect();
    let hits: Vec<usize> = any.sim.chars.iter().map(|c| c.normal_hit_num as usize).collect();
    let squad = Squad { head: head.clone(), names: names.clone(), hits, m: fixed.clone(), wide: false, exits: 1, rolls: 0, keep: true, laps, walk };

    // начала: каждый порядок поддержек, касты по готовности и с ожиданием
    let mut jobs: Vec<(usize, Vec<usize>, bool)> = vec![];
    for c in (0..names.len()).filter(|&c| carry.as_ref().is_none_or(|x| *x == names[c])) {
        for o in plan::orders(&(0..names.len()).filter(|&x| x != c).collect::<Vec<_>>()) {
            jobs.extend([false, true].map(|wait| (c, o.clone(), wait)));
        }
    }
    let build = |(c, order, wait): &(usize, Vec<usize>, bool)| {
        let main = Carry { hits: squad.hits[*c], cancel: 0, skill: 1, burst: 1, first: 0, extra: 0, field: 600 };
        let exit = |wait| Exit { skills: 1, burst: 1, attack: 0, wait };
        let mut slots: Vec<(usize, Exit)> = order.iter().map(|&x| (x, exit(*wait))).collect();
        slots.push((*c, exit(false)));
        let mut cur = Plan { carry: *c, half: vec![Circle { slots, main }] };
        let mut best = squad.play(&cur).map_or(0.0, |x| x.0);
        plan::fit_circle(&squad, &mut cur, &mut best, 0);
        let circles = fixed.circles(&squad.program(&cur)).ok().filter(|c| best > 0.0 && c.len() == ROUNDS)?;
        let tag: Vec<String> = cur.half[0].slots.iter().map(|x| names[x.0].chars().take(3).collect()).collect();
        Some((best, circles, tag.join("-")))
    };
    let mut built: Vec<(f64, Vec<String>, String)> = jobs.par_iter().filter_map(build).collect();
    built.sort_by(|a, b| b.0.total_cmp(&a.0));
    built.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-6);
    let show = |v: &mut dyn Iterator<Item = (&str, f64)>| v.take(8).map(|x| format!("{} {:.0}", x.0, x.1)).collect::<Vec<_>>().join(", ");
    println!("[{:5.1} с] начала: {}", now(), show(&mut built.iter().map(|x| (x.2.as_str(), x.0))));
    if seeds_only {
        return;
    }

    let program = |c: &[String]| format!("{head}active {};\n{}", c[0].split(' ').next().unwrap(), c.iter().map(|x| format!("{x};\n")).collect::<String>());
    // отмены — все, какими пользуется хоть одно начало
    let (team, _) = Team::new(&fixed, &program(&built[0].1), ROUNDS, false, true);
    let mut team = team;
    for who in (0..names.len()).filter(|&c| walk && !acts::walks(&names[c])) {
        team.list.push(acts::Act { who, what: "walk", counts: false });
    }
    let mut p = Polish::new(&fixed, &team, &[(0, 1.0)]);
    p.drop = 0.005;
    let mut pool: Vec<Seed> = vec![];
    for (_, c, tag) in built {
        if let Some((dps, rot)) = p.read(&c).and_then(|r| Some((p.value(&r)?, r))) {
            pool.push(Seed { dps, rot, tag });
        }
    }
    let quiet = |_: &str, _: f64| ();
    let stage = |name: &str, pool: &mut Vec<Seed>, keep: usize, until: f64, f: &dyn Fn(&Rot, &dyn Fn() -> bool) -> Option<(f64, Rot)>| {
        pool.truncate(keep);
        let n = pool.len();
        for (i, x) in pool.iter_mut().enumerate() {
            // остаток времени этапа — поровну на оставшихся
            let end = now() + (until * secs - now()).max(0.0) / (n - i) as f64;
            if let Some((d, r)) = f(&x.rot, &|| now() > end) {
                (x.dps, x.rot) = (d, r);
            }
        }
        pool.sort_by(|a, b| b.dps.total_cmp(&a.dps));
        pool.dedup_by(|a, b| a.rot == b.rot);
        println!("[{:5.1} с] {name}: {}", now(), show(&mut pool.iter().map(|x| (x.tag.as_str(), x.dps))));
    };
    stage("правки всех кругов", &mut pool, 99, 0.35, &|r, late| p.descend(r, false, 0, late, &quiet));
    stage("полный спуск", &mut pool, 4, 0.65, &|r, late| p.descend(r, true, 0, late, &quiet));
    stage("с пучком", &mut pool, 2, 1.0, &|r, late| p.climb(r, late, &quiet));

    // проверка на раскладах энергии: выбирается тот, кто лучше на них
    let m = Measure::new(2400 * ROUNDS as i32, ROUNDS as u32).energy(480, 720, 300, SEARCH_SEED);
    let mut v: Vec<(f64, &Seed)> = pool.iter().map(|x| (team.each(&m, &p.write(&x.rot)).map_or(0.0, |v| mean(&v)), x)).collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (d, x) in &v {
        println!("[{:5.1} с] {}: без случайности {:.0}, 300 раскладов {d:.0}", now(), x.tag, x.dps);
    }
    if let Some(o) = out {
        std::fs::write(format!("{o}.txt"), team.file(&p.write(&p.trim(&v[0].1.rot)))).expect("write");
    }
}
