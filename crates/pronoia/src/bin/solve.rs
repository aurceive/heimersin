//! Ротация с нуля: по отряду и сборке, без готового примера (docs/search/solve.md).
//!
//! `solve отряд.txt [-carry герой] [-s секунд] [-o out] [-seeds] [-walk]`. Из файла берётся только сборка — всё до
//! `active`. Этапы: построить круг для каждого порядка поддержек; правки всех кругов — каждому началу; полный
//! спуск — лучшим; встряски — трём; остаток времени — от лучшей. После правок всех кругов всё идёт на раскладах
//! случайных энергии и задержек (docs/search/lag.md), в конце — защита от редких срывов и чистка лишних действий.
//! `-cut 0.05` — начала и правки всех кругов искать с запасом: частицы дают на 5 % меньше энергии.
//! `-from ротация.txt` — начать с готовой, а не строить (можно несколько).
//! `-seeds` — только начала, `-o x` — в файлы `x0.txt`, `x1.txt`…
//! `-rolls 4,4,4` — на скольких раскладах играет вариант: в полном спуске, во встрясках, в конце; `-drop 0.005` — на сколько он может отстать, прежде чем бой обрывается.
//! `-lag от,до` — другая задержка перед действиями.
//! `-walk` — разрешить шаг после атаки и тем, у кого он в gcsim не измерен.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use pronoia::search::acts;
use pronoia::search::beam::{self, Team, mean};
use pronoia::search::measure::{Measure, SEARCH_SEED};
use pronoia::search::plan::{self, Carry, Circle, Exit, Plan, Squad};
use pronoia::search::polish::{Kick, Polish, Rot};
use ananke::sim::data::mix;
use rayon::prelude::*;

const ROUNDS: usize = 6;
/// На сколько вариант может отстать от исходной ротации на границе круга, доля урона боя.
const DROP: f64 = 0.005;
/// На скольких раскладах играет вариант: в полном спуске, во встрясках и в конце.
const ROLLS: [usize; 3] = [4, 4, 4];
/// Сколько DPS можно отдать за то, чтобы убрать лишние действия, на всю ротацию.
const SPARE: f64 = 0.001;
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
    let (mut rolls, mut drop) = (ROLLS, DROP);
    let mut lag: Option<String> = None;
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
            "-rolls" => rolls = val().split(',').map(|x| x.parse().expect("-rolls")).collect::<Vec<_>>().try_into().expect("-rolls a,b,c"),
            "-drop" => drop = val().parse().expect("-drop"),
            "-lag" => lag = Some(val()),
            "-seeds" => seeds_only = true,
            "-walk" => walk = true,
            _ => files.push(a),
        }
    }
    let t0 = Instant::now();
    let now = || t0.elapsed().as_secs_f64();
    let src = std::fs::read_to_string(&files[0]).expect("read config");
    let head: String = src.lines().take_while(|l| !l.starts_with("active") && !l.starts_with("fn ")).map(|l| format!("{l}\n")).collect();
    let plain = Measure::new(2400 * ROUNDS as i32, ROUNDS as u32).with_lag_arg(lag.as_deref());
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
    let program = |c: &[String]| format!("{head}active {};\n{}", c[0].split(' ').next().unwrap(), c.iter().map(|x| format!("{x};\n")).collect::<String>());
    if seeds_only {
        for (i, x) in built.iter().enumerate().filter(|_| out.is_some()) {
            std::fs::write(format!("{}{i}.txt", out.as_ref().unwrap()), program(&x.1)).expect("write");
        }
        return;
    }
    // отмены — все, какими пользуется хоть одно начало
    let (team, _) = Team::new(&fixed, &program(&built[0].1), ROUNDS, false, true);
    let mut team = team;
    for who in (0..names.len()).filter(|&c| walk && !acts::walks(&names[c])) {
        team.list.push(acts::Act { who, what: "walk", counts: false });
    }
    let mut p = Polish::new(&fixed, &team, &[(0, 1.0)]);
    p.drop = drop;
    let mut pool: Vec<Seed> = vec![];
    for (_, c, tag) in built {
        if let Some((dps, rot)) = p.read(&c).and_then(|r| Some((p.value(&r)?, r))) {
            pool.push(Seed { dps, rot, tag });
        }
    }
    let quiet = |_: &str, _: f64| ();
    // доли времени — от того, что осталось после начал
    let begun = now().min(secs * 0.7);
    // все ротации этапа — одновременно: пачки правок у одной ротации занимают не все потоки
    type Step<'a> = &'a (dyn Fn(&Rot, u64, &dyn Fn() -> bool) -> Option<(f64, Rot)> + Sync);
    let stage = |name: &str, pool: &mut Vec<Seed>, keep: usize, until: f64, f: Step| {
        pool.truncate(keep);
        let late = || now() > begun + until * (secs - begun);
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
    stage("правки всех кругов", &mut pool, 99, 0.08, &|r, _, late| p.descend(r, false, 0, late, &quiet));
    // дальше — условия проекта: случайные энергия и задержки. Вариант играет на нескольких раскладах, у каждой цепочки
    // своих; итог этапа — на всех 200. Здесь есть и «взрыв, если готов»: без него в неудачном раскладе ротация стоит и
    // ждёт энергию
    let m = plain.clone().energy(480, 720, 200, SEARCH_SEED);
    let old = p;
    let mut team = team.clone();
    team.list.extend((0..names.len()).map(|who| acts::Act { who, what: "burst?", counts: true }));
    let p = Polish::new(&plain, &team, &[(0, 1.0)]);
    for x in &mut pool {
        x.rot = p.read(&old.write(&x.rot)).expect("known actions");
    }
    // и сами готовые ротации, с условиями
    pool.extend(ready.iter().filter_map(|x| Some(Seed { dps: 0.0, rot: p.read(&x.0)?, tag: "как было".into() })));
    let score = |m: &Measure, r: &Rot| team.each(m, &p.write(r)).unwrap_or_else(|| vec![0.0]);
    // `k` случайных раскладов из 200
    let some = |turn: u64, k: usize| -> Vec<(usize, f64)> {
        let mut v: Vec<(u64, usize)> = (0..m.rolls.len()).map(|i| (mix(seed << 32 ^ turn << 16 ^ i as u64), i)).collect();
        v.sort();
        v.into_iter().take(k).map(|x| (x.1, 1.0 / k as f64)).collect()
    };
    let on = |turn: u64, k: usize| {
        let mut q = Polish::new(&m, &team, &some(turn, k));
        q.drop = drop;
        q
    };
    let all = |pool: &mut Vec<Seed>, name: &str| {
        for x in pool.iter_mut() {
            x.dps = mean(&score(&m, &x.rot));
        }
        pool.sort_by(|a, b| b.dps.total_cmp(&a.dps));
        println!("[{:5.1} с] {name}, 200 раскладов: {}", now(), show(&mut pool.iter().map(|x| (x.tag.as_str(), x.dps))));
    };
    // лучшее на сейчас — сразу в файл: остановленный на полпути поиск не пропадает даром
    let keep = |r: &Rot| {
        if let Some(o) = &out {
            let (now, next) = (format!("{o}.txt"), format!("{o}.part"));
            let _ = std::fs::write(&next, team.file(&p.write(r))).and_then(|()| std::fs::rename(&next, &now));
        }
    };
    all(&mut pool, "условия проекта");
    keep(&pool[0].rot);
    stage("полный спуск", &mut pool, 4, 0.35, &|r, i, late| on(i, rolls[0]).descend(r, true, 0, late, &quiet));
    all(&mut pool, "полный спуск");
    keep(&pool[0].rot);
    let from: Vec<Rot> = pool.iter().map(|x| x.rot.clone()).collect();
    stage("встряски", &mut pool, 3, 0.55, &|r, i, late| on(10 + i, rolls[1]).shake(r, &from, &KICKS, false, seed * 100 + i, late, &quiet));
    all(&mut pool, "встряски");
    keep(&pool[0].rot);
    let from: Vec<Rot> = from.into_iter().chain(pool.iter().map(|x| x.rot.clone())).collect();

    // последнее — от лучшей: каждый раз другие расклады, принимается то, что лучше на всех 200
    let Seed { rot, tag, .. } = pool.swap_remove(0);
    let mut best = Seed { dps: 0.0, rot, tag };
    let mut each = score(&m, &best.rot);
    // взрыв, на который в редком раскладе не хватает энергии, останавливает бой на минуту. На нескольких раскладах этого
    // не видно, и на 200 бывает не видно, поэтому условие готовности ставится отдельно: редкие плохие расклады ищутся среди
    // 1000 и входят в оценку со своим весом
    let act = |who: usize, what: &str| team.list.iter().position(|a| a.who == who && a.what == what).expect("a burst") as u8;
    let guard = |best: &mut Rot, each: &mut Vec<f64>| {
        let wide = plain.clone().energy(480, 720, 1000, SEARCH_SEED + 1);
        let long = score(&wide, best);
        let floor = mean(&long) * 0.9;
        let rolls: Vec<_> = wide.rolls.iter().zip(&long).filter(|x| *x.1 < floor).map(|x| x.0.clone()).collect();
        let bad = Measure { rolls, ..wide.clone() };
        let w = bad.rolls.len() as f64 / 1000.0;
        if w == 0.0 {
            return;
        }
        // 200 обычных раскладов — без плохих среди них, иначе те вошли бы дважды
        let value = |e: &[f64], x: &Rot| {
            let good: Vec<f64> = e.iter().zip(each.iter()).filter(|x| *x.1 >= floor).map(|x| *x.0).collect();
            mean(&good) * (1.0 - w) + mean(&score(&bad, x)) * w
        };
        let (was, mut now_is) = (value(each, best), value(each, best));
        let (mut e1, mut x1) = (each.clone(), best.clone());
        loop {
            let mut v: Vec<Rot> = vec![];
            for who in 0..names.len() {
                let (hard, soft) = (act(who, "burst"), act(who, "burst?"));
                for set in (0..ROUNDS).map(|c| 1u32 << c).chain([63, 62]) {
                    let mut x = x1.clone();
                    for (_, l) in x.iter_mut().enumerate().filter(|x| set >> x.0 & 1 == 1) {
                        l.iter_mut().filter(|a| **a == hard).for_each(|a| *a = soft);
                    }
                    if x != x1 && !v.contains(&x) {
                        v.push(x);
                    }
                }
            }
            let next = v.into_iter().map(|x| (score(&m, &x), x)).map(|(e, x)| (value(&e, &x), e, x)).max_by(|a, b| a.0.total_cmp(&b.0));
            let Some((d, e, x)) = next.filter(|x| x.0 > now_is + 1e-6) else { break };
            (now_is, e1, x1) = (d, e, x);
        }
        if now_is > was {
            println!("[{:5.1} с] плохих раскладов {:.1} %, взрывы по готовности: {was:.0} → {now_is:.0}", now(), w * 100.0);
            (*each, *best) = (e1, x1);
        }
    };
    guard(&mut best.rot, &mut each);
    // разница на всех 200 должна быть больше своей ошибки, иначе поиск подгоняет ротацию под расклады
    let surer = |new: &[f64], old: &[f64]| {
        let d: Vec<f64> = new.iter().zip(old).map(|(a, b)| a - b).collect();
        let (n, a) = (d.len() as f64, mean(&d));
        a > 1e-6 && a > (d.iter().map(|x| (x - a).powi(2)).sum::<f64>() / (n * n)).sqrt()
    };
    let late = || now() > secs;
    let mut turn = 0;
    while !late() {
        // две встряски разом; первая удача останавливает другую
        let stop = AtomicBool::new(false);
        let quit = || late() || stop.load(Ordering::Relaxed);
        let one = |k: u64| {
            let mut q = on(100 + 2 * turn + k, rolls[2]);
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
        let Some((e, r)) = fresh.filter(|x| surer(&x.0, &each)) else { continue };
        (each, best.rot) = (e, r);
        keep(&best.rot);
        println!("[{:5.1} с] на раскладах: {:.0}", now(), mean(&each));
    }
    guard(&mut best.rot, &mut each);
    // лишние действия: без них ротация проще, а DPS почти тот же
    let end = now() + 0.12 * secs;
    let (q, goal) = (on(7, 8), mean(&each) * (1.0 - SPARE));
    let mut gone = 0;
    while now() < end {
        let fewer: Vec<Rot> = (0..ROUNDS)
            .flat_map(|c| (0..best.rot[c].len()).map(move |k| (c, k)))
            .map(|(c, k)| {
                let mut x = best.rot.clone();
                x[c].remove(k);
                x
            })
            .filter(|x| x.iter().all(|c| !c.is_empty()))
            .collect();
        let mut v: Vec<(f64, Rot)> = fewer.into_par_iter().filter_map(|x| Some((q.value(&x)?, x))).collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        let Some((e, r)) = v.into_iter().take(12).map(|x| (score(&m, &x.1), x.1)).find(|x| mean(&x.0) >= goal) else { break };
        (each, best.rot, gone) = (e, r, gone + 1);
    }
    if gone > 0 {
        println!("[{:5.1} с] без {gone} лишних действий: {:.0}", now(), mean(&each));
    }
    let sure = score(&m.check(300), &best.rot);
    println!("[{:5.1} с] итог {}: без случайности {:.0}, другие 300 раскладов {:.0}", now(), best.tag, p.value(&best.rot).unwrap_or(0.0), mean(&sure));
    if let Some(o) = out {
        std::fs::write(format!("{o}.txt"), team.file(&p.write(&p.trim(&best.rot)))).expect("write");
    }
}
