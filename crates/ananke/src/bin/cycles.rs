//! Ротация циклом из кусочков (метод людей): полный перебор циклов — у каждого героя не больше
//! одного кусочка за цикл, в любом порядке. Цикл повторяется весь бой; кусочек, невозможный в
//! свой черёд, пропускается, а если невозможны все — заполнитель.
//!
//! `cycles config.txt pieces.txt [-d кадров боя] [-filler имя] [-top n] [-open n]`
//!
//! Перед циклом — открытие: до `-open` кусочков (по умолчанию 1), по одному разу. Действие,
//! невозможное в свой черёд (например, снятие печати, которая уже сошла), пропускается.
//!
//! Для сравнения считается и ротация из конфига на той же длине боя. Без случайности: средний
//! крит, ожидаемая энергия атак.
//!
//! `-screen n` — отбор из большого пула (например, от `genpieces`): у каждого героя сначала
//! первые `n` кусочков файла; перебор циклов без открытия даёт лучший цикл; каждый кусочек пула
//! ставится в него на место кусочка своего героя (или в конец, если героя в цикле нет), у героя
//! остаются `n` лучших по урону боя. Повтор, пока набор меняется (до 6 раз); потом полный
//! перебор с открытиями на отобранных. Это эвристика отбора: строгий топ-1 — внутри отобранных.

use std::sync::Arc;
use std::time::Instant;

use ananke::sim::pieces::{Cycle, Pieces, Plan};
use rayon::prelude::*;

fn main() {
    ananke::init_threads();
    let (mut d, mut filler, mut top, mut open) = (6000, "t-attack".to_string(), 15usize, 1usize);
    let mut screen = 0usize;
    let mut files = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-d" => d = args.next().and_then(|x| x.parse().ok()).expect("-d"),
            "-filler" => filler = args.next().expect("-filler"),
            "-top" => top = args.next().and_then(|x| x.parse().ok()).expect("-top"),
            "-open" => open = args.next().and_then(|x| x.parse().ok()).expect("-open"),
            "-screen" => screen = args.next().and_then(|x| x.parse().ok()).expect("-screen"),
            _ => files.push(a),
        }
    }
    let src = std::fs::read_to_string(&files[0]).expect("read config");
    let text = std::fs::read_to_string(&files[1]).expect("read pieces");
    let flags = ananke::sim::Flags { mean_crit: true, expected_hit_energy: true, ..Default::default() };
    let mut base = ananke::sim::trace::new_fight_with(&src, false, flags).expect("fight");
    base.sim.duration = d as f64 / 60.0;
    base.sim.flags.damage_mode = false;
    base.sim.flags.skip_invalid = true;
    // ротация из конфига на той же длине боя
    let mut cfg = base.clone();
    cfg.run().expect("config rotation");
    let cfg_dmg = cfg.sim.combat.total_damage;
    let lib = Arc::new(Pieces::parse(&base.sim, &text, d).expect("pieces"));
    let fill = lib.list.iter().position(|p| p.name == filler).expect("filler piece") as u16;
    // кусочки по героям; у каждого героя — один из его кусочков или ни одного
    let heroes: Vec<usize> = {
        let mut h: Vec<usize> = lib.list.iter().map(|p| p.char).collect();
        h.sort();
        h.dedup();
        h
    };
    let run = |opener: &[u16], order: &[u16]| -> f64 {
        let mut f = base.clone();
        f.plan = Some(Plan::cycle(lib.clone(), Cycle { opener: opener.to_vec(), order: order.to_vec(), filler: fill }));
        match f.run() {
            Ok(()) => f.sim.combat.total_damage,
            Err(e) => {
                if std::env::var("ERRS").is_ok() {
                    eprintln!("{opener:?} {order:?}: {e}");
                }
                f64::NEG_INFINITY
            }
        }
    };
    let own_of = |h: usize| -> Vec<u16> { (0..lib.list.len() as u16).filter(|&k| lib.list[k as usize].char == h).collect() };
    let mut sets: Vec<Vec<u16>> = heroes.iter().map(|&h| own_of(h)).collect();
    if screen > 0 {
        let pool = sets.clone();
        for s in sets.iter_mut() {
            s.truncate(screen);
        }
        let t = Instant::now();
        for round in 1..=6 {
            let cycles = all_cycles(&sets);
            let best = cycles.par_iter().map(|c| (run(&[], c), c.clone())).max_by(|a, b| a.0.partial_cmp(&b.0).unwrap()).unwrap();
            let mut next = Vec::new();
            for (i, &h) in heroes.iter().enumerate() {
                let at = best.1.iter().position(|&k| lib.list[k as usize].char == h);
                let mut scored: Vec<(f64, u16)> = pool[i]
                    .par_iter()
                    .map(|&p| {
                        let mut c = best.1.clone();
                        match at {
                            Some(j) => c[j] = p,
                            None => c.push(p),
                        }
                        (run(&[], &c), p)
                    })
                    .collect();
                scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
                let mut keep: Vec<u16> = scored.iter().take(screen).map(|x| x.1).collect();
                if let Some(j) = at
                    && !keep.contains(&best.1[j])
                {
                    keep.pop();
                    keep.push(best.1[j]);
                }
                keep.sort();
                next.push(keep);
            }
            println!(
                "отбор, круг {round}: лучший цикл {:.0} {:+.2}%  {}",
                best.0,
                (best.0 / cfg_dmg - 1.0) * 100.0,
                best.1.iter().map(|&k| lib.list[k as usize].name.as_str()).collect::<Vec<_>>().join(" → ")
            );
            let mut cur = sets.clone();
            for s in cur.iter_mut() {
                s.sort();
            }
            if next == cur {
                break;
            }
            sets = next;
        }
        println!("отбор {:.1} с; у героев {:?}", t.elapsed().as_secs_f64(), sets.iter().map(|s| s.len()).collect::<Vec<_>>());
        println!("отобраны: {}", sets.concat().iter().map(|&k| lib.list[k as usize].name.as_str()).collect::<Vec<_>>().join(" "));
    }
    let cycles = all_cycles(&sets);
    let pieces_in: Vec<u16> = sets.concat();
    // открытия: до `open` кусочков подряд
    let mut openers: Vec<Vec<u16>> = vec![Vec::new()];
    let mut last = vec![Vec::new()];
    for _ in 0..open {
        last = last.iter().flat_map(|o: &Vec<u16>| pieces_in.iter().map(move |&k| [o.clone(), vec![k]].concat())).collect();
        openers.extend(last.iter().cloned());
    }
    let plans: Vec<(Vec<u16>, Vec<u16>)> = openers.iter().flat_map(|o| cycles.iter().map(move |c| (o.clone(), c.clone()))).collect();
    println!(
        "кусочков {}, героев {}, циклов {}, открытий {}, всего {}; бой {d} кадров; ротация из конфига {cfg_dmg:.0}",
        lib.list.len(),
        heroes.len(),
        cycles.len(),
        openers.len(),
        plans.len()
    );
    let t = Instant::now();
    let mut res: Vec<(f64, (Vec<u16>, Vec<u16>))> = plans
        .into_par_iter()
        .map(|(opener, order)| (run(&opener, &order), (opener, order)))
        .collect();
    res.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    let failed = res.iter().filter(|r| r.0 == f64::NEG_INFINITY).count();
    println!("перебор {:.1} с; с ошибкой боя {failed}", t.elapsed().as_secs_f64());
    let name = |v: &[u16]| v.iter().map(|&k| lib.list[k as usize].name.as_str()).collect::<Vec<_>>().join(" → ");
    // все сборки с уроном: урон, открытие, цикл (имена через пробел)
    if let Ok(path) = std::env::var("DUMP") {
        use std::io::Write;
        let mut w = std::io::BufWriter::new(std::fs::File::create(&path).expect("DUMP file"));
        let names = |v: &[u16]| v.iter().map(|&k| lib.list[k as usize].name.as_str()).collect::<Vec<_>>().join(" ");
        // и что выполнилось: кусочки по порядку в бою (повтор боя)
        let realized: Vec<String> = res
            .par_iter()
            .map(|(_, (opener, order))| {
                let mut f = base.clone();
                f.plan = Some(Plan::cycle(lib.clone(), Cycle { opener: opener.clone(), order: order.clone(), filler: fill }));
                let mut seq: Vec<&str> = Vec::new();
                let mut last = None;
                loop {
                    let Ok(s) = f.to_boundary() else { break };
                    let cur = f.plan.as_ref().unwrap().cur.map(|x| x.0);
                    if cur != last {
                        if let Some(p) = cur {
                            seq.push(lib.list[p as usize].name.as_str());
                        }
                        last = cur;
                    }
                    if s == ananke::sim::run::Step::End || f.frame().is_err() {
                        break;
                    }
                }
                seq.join(" ")
            })
            .collect();
        for ((dmg, (opener, order)), r) in res.iter().zip(&realized) {
            writeln!(w, "{dmg}\t{}\t{}\t{r}", names(opener), names(order)).unwrap();
        }
    }
    if let Ok(want) = std::env::var("FIND") {
        for (i, (dmg, (opener, order))) in res.iter().enumerate() {
            let t = format!("[{}] {}", name(opener), name(order));
            if t == want {
                println!("место {}: {dmg:.0} {:+.2}%  {t}", i + 1, (dmg / cfg_dmg - 1.0) * 100.0);
            }
        }
    }
    for (dmg, (opener, order)) in res.iter().take(top) {
        println!("{dmg:12.0}  {:+6.2}%  [{}] {}", (dmg / cfg_dmg - 1.0) * 100.0, name(opener), name(order));
    }
}

/// Все циклы: у каждого героя не больше одного кусочка из его набора, в любом порядке.
fn all_cycles(sets: &[Vec<u16>]) -> Vec<Vec<u16>> {
    let mut picks: Vec<Vec<u16>> = vec![Vec::new()];
    for own in sets {
        picks = picks.into_iter().flat_map(|p| std::iter::once(p.clone()).chain(own.iter().map(move |&k| [p.clone(), vec![k]].concat()))).collect();
    }
    let mut cycles: Vec<Vec<u16>> = Vec::new();
    for p in picks.into_iter().filter(|p| !p.is_empty()) {
        permutations(&p, &mut cycles);
    }
    cycles
}

fn permutations(p: &[u16], out: &mut Vec<Vec<u16>>) {
    fn go(cur: &mut Vec<u16>, rest: &mut Vec<u16>, out: &mut Vec<Vec<u16>>) {
        if rest.is_empty() {
            out.push(cur.clone());
            return;
        }
        for i in 0..rest.len() {
            let x = rest.remove(i);
            cur.push(x);
            go(cur, rest, out);
            cur.pop();
            rest.insert(i, x);
        }
    }
    go(&mut Vec::new(), &mut p.to_vec(), out);
}
