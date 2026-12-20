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

use std::sync::Arc;
use std::time::Instant;

use ananke::sim::pieces::{Cycle, Pieces, Plan};
use rayon::prelude::*;

fn main() {
    ananke::init_threads();
    let (mut d, mut filler, mut top, mut open) = (6000, "t-attack".to_string(), 15usize, 1usize);
    let mut files = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-d" => d = args.next().and_then(|x| x.parse().ok()).expect("-d"),
            "-filler" => filler = args.next().expect("-filler"),
            "-top" => top = args.next().and_then(|x| x.parse().ok()).expect("-top"),
            "-open" => open = args.next().and_then(|x| x.parse().ok()).expect("-open"),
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
    let mut picks: Vec<Vec<u16>> = vec![Vec::new()];
    for &h in &heroes {
        let own: Vec<u16> = (0..lib.list.len() as u16).filter(|&k| lib.list[k as usize].char == h).collect();
        picks = picks.into_iter().flat_map(|p| std::iter::once(p.clone()).chain(own.iter().map(move |&k| [p.clone(), vec![k]].concat()))).collect();
    }
    let mut cycles: Vec<Vec<u16>> = Vec::new();
    for p in picks.into_iter().filter(|p| !p.is_empty()) {
        permutations(&p, &mut cycles);
    }
    // открытия: до `open` кусочков подряд
    let mut openers: Vec<Vec<u16>> = vec![Vec::new()];
    let mut last = vec![Vec::new()];
    for _ in 0..open {
        last = last.iter().flat_map(|o: &Vec<u16>| (0..lib.list.len() as u16).map(move |k| [o.clone(), vec![k]].concat())).collect();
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
        .map(|(opener, order)| {
            let mut f = base.clone();
            f.plan = Some(Plan::cycle(lib.clone(), Cycle { opener: opener.clone(), order: order.clone(), filler: fill }));
            let order = (opener, order);
            match f.run() {
                Ok(()) => (f.sim.combat.total_damage, order),
                Err(e) => {
                    if std::env::var("ERRS").is_ok() {
                        eprintln!("{order:?}: {e}");
                    }
                    (f64::NEG_INFINITY, order)
                }
            }
        })
        .collect();
    res.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    let failed = res.iter().filter(|r| r.0 == f64::NEG_INFINITY).count();
    println!("перебор {:.1} с; с ошибкой боя {failed}", t.elapsed().as_secs_f64());
    let name = |v: &[u16]| v.iter().map(|&k| lib.list[k as usize].name.as_str()).collect::<Vec<_>>().join(" → ");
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
