//! Ротация с нуля: по отряду и сборке, без готового примера (docs/search/solve.md).
//!
//! `solve отряд.txt [-carry герой] [-s секунд] [-o out] [-seeds] [-walk]`. Из файла берётся только сборка — всё до
//! `active`. Этапы: построить круг для каждого порядка поддержек; правки всех кругов — каждому началу; полный
//! спуск — лучшим; встряски — трём, потом двум; последняя четверть времени — то же на раскладах случайной энергии.
//! `-cut 0.05` — без случайности искать с запасом: частицы дают на 5 % меньше энергии (сам включается, когда нужно).
//! `-from ротация.txt` — начать с готовой, а не строить (можно несколько).
//! `-walk` — разрешить шаг после атаки и тем, у кого он в gcsim не измерен.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use ananke::search::acts;
use ananke::search::beam::{self, Team, groups, mean};
use ananke::search::measure::{Measure, SEARCH_SEED};
use ananke::search::plan::{self, Carry, Circle, Exit, Plan, Squad};
use ananke::search::polish::{Kick, Polish, Rot};
use rayon::prelude::*;

const ROUNDS: usize = 6;
/// На сколько вариант может отстать от исходной ротации на границе круга, доля урона боя.
const DROP: f64 = 0.005;
/// Если на раскладах энергии ротация теряет больше этой доли, встряски идут с запасом: частицы дают меньше на [`MARGIN`].
const TIGHT: f64 = 0.015;
const MARGIN: f64 = 0.05;
/// Виды встрясок: пачка мелких правок и одна крупная, которая меняет строение круга.
const KICKS: [Kick; 2] = [Kick { edits: (2, 4), loss: (0.0, 0.03) }, Kick { edits: (1, 1), loss: (0.02, 0.1) }];

struct Seed {
    dps: f64,
    rot: Rot,
    tag: String,
}

fn main() {
    ananke::init_threads();
    let (mut files, mut out, mut secs, mut carry, mut laps, mut seed) = (vec![], None, 60.0f64, None, 1usize, 1u64);
    let (mut seeds_only, mut walk) = (false, false);
    let mut from_files: Vec<String> = vec![];
    let mut cut: Option<f64> = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut val = || args.next().unwrap_or_else(|| panic!("{a} needs a value"));
        match a.as_str() {
            "-o" => out = Some(val()),
            "-s" => secs = val().parse().expect("-s"),
            "-carry" => carry = Some(val()),
            "-seed" => seed = val().parse().expect("-seed"),
            "-laps" => laps = val().parse().expect("-laps"),
            "-cut" => cut = Some(val().parse().expect("-cut")),
            "-from" => from_files.push(val()),
            "-seeds" => seeds_only = true,
            "-walk" => walk = true,
            _ => files.push(a),
        }
    }
    let t0 = Instant::now();
    let now = || t0.elapsed().as_secs_f64();
    let src = std::fs::read_to_string(&files[0]).expect("read config");
    let head: String = src.lines().take_while(|l| !l.starts_with("active") && !l.starts_with("fn ")).map(|l| format!("{l}\n")).collect();
    let plain = Measure::new(2400 * ROUNDS as i32, ROUNDS as u32);
    let fixed = Measure { cut: cut.unwrap_or(0.0), ..plain.clone() };
    let first = head.lines().find_map(|l| l.split_once(" char ").map(|x| x.0)).expect("a hero");
    let any = fixed.fight(&format!("{head}active {first};\n")).expect("config");
    let names: Vec<String> = any.sim.chars.iter().map(|c| c.key.clone()).collect();
    let hits: Vec<usize> = any.sim.chars.iter().map(|c| c.normal_hit_num as usize).collect();
    let vortex = any.sim.custom.contains_key("stellar-swirl-enabled") && any.sim.chars.iter().any(|c| c.element == ananke::sim::types::Element::Anemo);
    let squad = Squad { head: head.clone(), names: names.clone(), hits, m: fixed.clone(), wide: false, exits: 1, rolls: 0, keep: true, laps, walk, vortex, longest: i32::MAX };

    // начала: каждый порядок поддержек, касты по готовности и с ожиданием
    let mut jobs: Vec<(usize, Vec<usize>, bool)> = vec![];
    for c in (0..names.len()).filter(|&c| carry.as_ref().is_none_or(|x| names[c].contains(x.as_str()))) {
        for o in plan::orders(&(0..names.len()).filter(|&x| x != c).collect::<Vec<_>>()) {
            jobs.extend([false, true].map(|wait| (c, o.clone(), wait)));
        }
    }
    let build = |squad: &Squad, (c, order, wait): &(usize, Vec<usize>, bool)| {
        let main = Carry { hits: squad.hits[*c], cancel: 0, skill: 1, burst: 1, first: 0, extra: 0, field: squad.longest.min(600) };
        let exit = |wait| Exit { skills: 1, burst: 1, attack: 0, wait };
        let mut slots: Vec<(usize, Exit)> = order.iter().map(|&x| (x, exit(*wait))).collect();
        slots.push((*c, exit(false)));
        let mut cur = Plan { carry: *c, half: vec![Circle { slots, main }] };
        let mut best = squad.play(&cur).map_or(0.0, |x| x.0);
        plan::fit_circle(squad, &mut cur, &mut best, 0);
        let circles = fixed.circles(&squad.program(&cur)).ok().filter(|c| best > 0.0 && c.len() == ROUNDS)?;
        let tag: Vec<String> = cur.half[0].slots.iter().map(|x| names[x.0].chars().take(3).collect()).collect();
        Some((best, circles, tag.join("-"), cur.half[0].main.field))
    };
    // готовые ротации (`-from`) вместо построенных: сборка — из первого файла, круги — то, что в них сыграно
    let ready: Vec<(Vec<String>, String)> = from_files
        .iter()
        .map(|f| {
            let t = std::fs::read_to_string(f).expect("read a start");
            (beam::lines(&t), format!("{head}{}", t.lines().skip_while(|l| !l.starts_with("active")).map(|l| format!("{l}\n")).collect::<String>()))
        })
        .collect();
    let mut built: Vec<(f64, Vec<String>, String)> = if ready.is_empty() {
        let mut v: Vec<(usize, _)> = jobs.par_iter().enumerate().filter_map(|(i, j)| Some((i, build(&squad, j)?))).collect();
        v.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
        // двум лучшим — ещё и круг, где носитель на поле не дольше половины: из длинного круга в короткий правками не
        // перейти
        let short: Vec<_> = v
            .iter()
            .take(2)
            .flat_map(|x| [2, 4].map(|k| (x.0, x.1.3 / k)))
            .collect::<Vec<_>>()
            .into_par_iter()
            .filter_map(|(i, f)| build(&Squad { longest: f.max(40), head: squad.head.clone(), names: squad.names.clone(), hits: squad.hits.clone(), m: squad.m.clone(), ..squad }, &jobs[i]))
            .map(|x| (x.0, x.1, format!("{}*", x.2)))
            .collect();
        v.into_iter().map(|x| (x.1.0, x.1.1, x.1.2)).chain(short).collect()
    } else {
        ready.iter().enumerate().filter_map(|(i, x)| Some((0.0, fixed.circles(&x.1).ok().filter(|c| c.len() == ROUNDS)?, format!("начало {}", i + 1)))).collect()
    };
    built.sort_by(|a, b| b.0.total_cmp(&a.0));
    if ready.is_empty() {
        built.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-6);
    }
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
    p.drop = DROP;
    let mut pool: Vec<Seed> = vec![];
    for (_, c, tag) in built {
        if let Some((dps, rot)) = p.read(&c).and_then(|r| Some((p.value(&r)?, r))) {
            pool.push(Seed { dps, rot, tag });
        }
    }
    let quiet = |_: &str, _: f64| ();
    // все ротации этапа — одновременно: пачки правок у одной ротации занимают не все потоки
    type Step<'a> = &'a (dyn Fn(&Rot, u64, &dyn Fn() -> bool) -> Option<(f64, Rot)> + Sync);
    let stage = |name: &str, pool: &mut Vec<Seed>, keep: usize, until: f64, f: Step| {
        pool.truncate(keep);
        let late = || now() > until * secs;
        std::thread::scope(|s| {
            for (i, x) in pool.iter_mut().enumerate() {
                let late = &late;
                s.spawn(move || {
                    if let Some((d, r)) = f(&x.rot, i as u64, late) {
                        (x.dps, x.rot) = (d, r);
                    }
                });
            }
        });
        pool.sort_by(|a, b| b.dps.total_cmp(&a.dps));
        pool.dedup_by(|a, b| a.rot == b.rot);
        println!("[{:5.1} с] {name}: {}", now(), show(&mut pool.iter().map(|x| (x.tag.as_str(), x.dps))));
    };
    stage("правки всех кругов", &mut pool, 99, 0.3, &|r, _, late| p.descend(r, false, 0, late, &quiet));
    stage("полный спуск", &mut pool, 4, 0.5, &|r, _, late| p.descend(r, true, 0, late, &quiet));
    let from: Vec<Rot> = pool.iter().map(|x| x.rot.clone()).collect();
    // энергия впритык: на раскладах лучшая теряет заметно — дальше ищем с запасом
    let few = plain.clone().energy(480, 720, 32, SEARCH_SEED);
    let kept = pool.first().and_then(|x| Some(mean(&team.each(&few, &p.write(&x.rot))?) / x.dps)).unwrap_or(1.0);
    let tight = Measure { cut: cut.unwrap_or(if kept < 1.0 - TIGHT { MARGIN } else { 0.0 }), ..plain.clone() };
    if tight.cut != fixed.cut {
        println!("[{:5.1} с] на раскладах −{:.1} %: дальше с запасом энергии {:.0} %", now(), (1.0 - kept) * 100.0, tight.cut * 100.0);
    }
    // с запасом ротация может и не сыграться целиком — тогда без него
    let shaker = |r: &Rot| {
        let mut q = Polish::new(&tight, &team, &[(0, 1.0)]);
        if q.value(r).is_none() {
            q = Polish::new(&fixed, &team, &[(0, 1.0)]);
        }
        q.drop = DROP;
        q
    };
    stage("встряски", &mut pool, 3, 0.62, &|r, i, late| shaker(r).shake(r, &from, &KICKS, false, seed * 100 + i, late, &quiet));
    let from: Vec<Rot> = from.into_iter().chain(pool.iter().map(|x| x.rot.clone())).collect();
    // отставшая цепочка — копия лучшей с другим зерном
    if let [a, b, ..] = &mut pool[..] {
        if b.dps < a.dps * 0.99 {
            (b.dps, b.rot, b.tag) = (a.dps, a.rot.clone(), a.tag.clone());
        }
    }
    stage("ещё", &mut pool, 2, 0.75, &|r, i, late| shaker(r).shake(r, &from, &KICKS, false, seed * 100 + 50 + i, late, &quiet));

    // случайная энергия: спуск и встряски на представителях раскладов; принимается то, что лучше на всех 200
    // здесь есть и «взрыв, если готов»: без него в неудачном раскладе ротация стоит и ждёт энергию
    let m = Measure::new(2400 * ROUNDS as i32, ROUNDS as u32).energy(480, 720, 200, SEARCH_SEED);
    let old = p;
    let mut team = team.clone();
    team.list.extend((0..names.len()).map(|who| acts::Act { who, what: "burst?", counts: true }));
    let p = Polish::new(&plain, &team, &[(0, 1.0)]);
    for x in &mut pool {
        x.rot = p.read(&old.write(&x.rot)).expect("known actions");
    }
    let from: Vec<Rot> = from.iter().map(|r| p.read(&old.write(r)).expect("known actions")).collect();
    let score = |m: &Measure, r: &Rot| team.each(m, &p.write(r)).unwrap_or_else(|| vec![0.0]);
    // и сами готовые ротации, с условиями
    pool.extend(ready.iter().filter_map(|x| Some(Seed { dps: 0.0, rot: p.read(&x.0)?, tag: "как было".into() })));
    let mut v: Vec<(Vec<f64>, Seed)> = pool.into_iter().map(|x| (score(&m, &x.rot), x)).collect();
    v.sort_by(|a, b| mean(&b.0).total_cmp(&mean(&a.0)));
    println!("[{:5.1} с] 200 раскладов: {}", now(), show(&mut v.iter().map(|x| (x.1.tag.as_str(), mean(&x.0)))));
    let (mut each, mut best) = v.swap_remove(0);
    let late = || now() > secs;
    let mut turn = 0;
    while !late() {
        let (pick, weights) = groups(&each, 3 + turn as usize % 3);
        let chosen: Vec<(usize, f64)> = pick.into_iter().zip(weights).collect();
        // две встряски разом; первая удача останавливает другую
        let stop = AtomicBool::new(false);
        let quit = || late() || stop.load(Ordering::Relaxed);
        let one = |k: u64| {
            let mut q = Polish::new(&m, &team, &chosen);
            q.drop = DROP;
            let was = q.value(&best.rot)?;
            let x = if turn == 0 { q.descend(&best.rot, true, 0, &quit, &quiet) } else { q.shake(&best.rot, &from, &KICKS, true, seed + 2 * turn + k, &quit, &quiet) };
            if x.as_ref().is_some_and(|x| x.0 > was) {
                stop.store(true, Ordering::Relaxed);
            }
            x
        };
        let found: Vec<Rot> = std::thread::scope(|s| {
            let v: Vec<_> = (0..if turn == 0 { 1 } else { 2 }).map(|k| s.spawn(move || one(k))).collect();
            v.into_iter().filter_map(|h| h.join().expect("a chain")).map(|x| x.1).collect()
        });
        turn += 1;
        let fresh = found.into_iter().map(|r| (score(&m, &r), r)).max_by(|a, b| mean(&a.0).total_cmp(&mean(&b.0)));
        let Some((e, r)) = fresh.filter(|x| mean(&x.0) > mean(&each) + 1e-6) else { continue };
        (each, best.rot) = (e, r);
        println!("[{:5.1} с] на раскладах: {:.0}", now(), mean(&each));
    }
    let sure = score(&m.check(300), &best.rot);
    println!("[{:5.1} с] итог {}: без случайности {:.0}, другие 300 раскладов {:.0}", now(), best.tag, p.value(&best.rot).unwrap_or(0.0), mean(&sure));
    if let Some(o) = out {
        std::fs::write(format!("{o}.txt"), team.file(&p.write(&p.trim(&best.rot)))).expect("write");
    }
}
