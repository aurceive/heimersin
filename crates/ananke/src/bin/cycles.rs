//! Ротация циклом из кусочков (метод людей): полный перебор циклов — у каждого героя не больше
//! одного кусочка за цикл, в любом порядке. Цикл повторяется весь бой; кусочек, невозможный в
//! свой черёд, пропускается, а если невозможны все — заполнитель.
//!
//! `cycles config.txt pieces.txt [-d кадров боя] [-rot n] [-filler имя] [-top n] [-open n]`
//!
//! `-rot n` — бой ровно в `n` ротаций (docs/rotation.md), сборки сравниваются по DPS; `-d` тогда —
//! предел боя (сборка, не успевшая сделать `n` ротаций, не годится).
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
    let (mut screen, mut rot) = (0usize, 0u32);
    let mut files = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-d" => d = args.next().and_then(|x| x.parse().ok()).expect("-d"),
            "-filler" => filler = args.next().expect("-filler"),
            "-top" => top = args.next().and_then(|x| x.parse().ok()).expect("-top"),
            "-open" => open = args.next().and_then(|x| x.parse().ok()).expect("-open"),
            "-rot" => rot = args.next().and_then(|x| x.parse().ok()).expect("-rot"),
            "-screen" => screen = args.next().and_then(|x| x.parse().ok()).expect("-screen"),
            _ => files.push(a),
        }
    }
    let src = std::fs::read_to_string(&files[0]).expect("read config");
    let text = std::fs::read_to_string(&files[1]).expect("read pieces");
    let flags = ananke::sim::Flags { mean_crit: true, expected_hit_energy: true, ..Default::default() };
    let mut base = ananke::sim::trace::new_fight_with(&src, false, flags).expect("fight");
    base.sim.duration = d as f64 / 60.0;
    // бой в `-rot` ротаций кончается вместе с программой, а `-d` — только предел
    base.sim.flags.damage_mode = rot > 0;
    base.sim.rotations.limit = rot;
    if rot > 0 {
        // ожидание дольше 10 с — действие пропускается
        base.sim.flags.skip_waiting_after = 600;
    }
    base.sim.flags.skip_invalid = true;
    // оценка: урон боя, а при счёте ротаций — DPS; бой, где их не набралось, не годится
    let value = |f: &ananke::sim::eval::Fight| -> f64 {
        match rot {
            0 => f.sim.combat.total_damage,
            n if f.sim.rotation_count() == n => f.sim.combat.total_damage * 60.0 / f.sim.f as f64,
            _ => f64::NEG_INFINITY,
        }
    };
    // бой до конца, но не дальше кадра `d`
    let play = |f: &mut ananke::sim::eval::Fight| -> Result<(), String> {
        while f.to_boundary()? == ananke::sim::run::Step::Frame {
            if f.sim.f >= d && rot > 0 {
                return Err("too long".into());
            }
            f.frame()?;
        }
        Ok(())
    };
    // ротация из конфига на той же длине боя
    let mut cfg = base.clone();
    play(&mut cfg).expect("config rotation");
    let cfg_dmg = value(&cfg);
    if rot > 0 {
        println!("ротация из конфига: {} ротаций за {:.1} с", cfg.sim.rotation_count(), cfg.sim.f as f64 / 60.0);
    }
    let lib = Arc::new(Pieces::parse(&base.sim, &text, d).expect("pieces"));
    let fill = lib.list.iter().position(|p| p.name == filler).expect("filler piece") as u16;
    // кусочки по героям; у каждого героя — один из его кусочков или ни одного
    let heroes: Vec<usize> = {
        let mut h: Vec<usize> = lib.list.iter().map(|p| p.char).collect();
        h.sort();
        h.dedup();
        h
    };
    // оценка сборки и средняя длина её ротации, с
    let run = |opener: &[u16], order: &[u16]| -> (f64, f64) {
        let mut f = base.clone();
        f.plan = Some(Plan::cycle(lib.clone(), Cycle { opener: opener.to_vec(), order: order.to_vec(), filler: fill }));
        match play(&mut f) {
            Ok(()) => (value(&f), f.sim.f as f64 / 60.0 / rot.max(1) as f64),
            Err(e) => {
                if std::env::var("ERRS").is_ok() {
                    eprintln!("{opener:?} {order:?}: {e}");
                }
                (f64::NEG_INFINITY, 0.0)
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
            let best = cycles.par_iter().map(|c| (run(&[], c).0, c.clone())).max_by(|a, b| a.0.partial_cmp(&b.0).unwrap()).unwrap();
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
                        (run(&[], &c).0, p)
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
    let mut cycles = all_cycles(&sets);
    if rot > 0 {
        // без каста каждого героя ротации нет: цикл без кого-то из них не годится
        cycles.retain(|c| c.len() == heroes.len());
    }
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
    let mut res: Vec<((f64, f64), (Vec<u16>, Vec<u16>))> = plans
        .into_par_iter()
        .map(|(opener, order)| (run(&opener, &order), (opener, order)))
        .collect();
    res.sort_by(|a, b| b.0.0.partial_cmp(&a.0.0).unwrap());
    let failed = res.iter().filter(|r| r.0.0 == f64::NEG_INFINITY).count();
    println!("перебор {:.1} с; с ошибкой боя {failed}", t.elapsed().as_secs_f64());
    let name = |v: &[u16]| v.iter().map(|&k| lib.list[k as usize].name.as_str()).collect::<Vec<_>>().join(" → ");
    if rot > 0 {
        // лучшая сборка по средней длине ротации: выгодно ли её укорачивать
        println!("средняя длина ротации, с: сборок, лучшая");
        for a in (0..40).step_by(2) {
            let mut it = res.iter().filter(|((v, l), _)| *v > 0.0 && *l >= a as f64 && *l < a as f64 + 2.0).peekable();
            if let Some(((dps, l), (o, c))) = it.peek().copied() {
                println!("  {a:2}–{:2}: {:6}  {dps:.0}  {:+.2}%  {l:.1} с  [{}] {}", a + 2, it.count(), (dps / cfg_dmg - 1.0) * 100.0, name(o), name(c));
            }
        }
    }
    for ((dmg, len), (opener, order)) in res.iter().take(top) {
        let len = if rot > 0 { format!("{len:5.1} с  ") } else { String::new() };
        println!("{dmg:12.0}  {:+6.2}%  {len}[{}] {}", (dmg / cfg_dmg - 1.0) * 100.0, name(opener), name(order));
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
