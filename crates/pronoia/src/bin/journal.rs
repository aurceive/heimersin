//! Сверка журнала урона с боем: `journal конфиг.txt [-builds 300] [-rolls 8] [-near | -close] [-seed n]`.
//!
//! Бой конфига записывается формулой, потом для случайных сборок всего отряда урон по формуле сравнивается с настоящим
//! боем. Где формула говорит «ход боя тот же», урон и длина боя обязаны совпасть до бита. `-near` — сборки, у которых
//! ход боя, скорее всего, тот же: ВЭ как в конфиге, а у носителя «Фавония» — ещё и крит. шанс. `-close` is for teams
//! whose fight depends on HP (Furina, Hu Tao): the build of the config with a few rolls moved between attack, elemental
//! mastery and crits.

use std::time::Instant;

use pronoia::build::{Art, TeamConfig};
use pronoia::kqms::{SANDS, sub};
use pronoia::search::journal::{Journal, build, stat_name};
use pronoia::search::measure::{CHECK_SEED, Measure};
use rayon::prelude::*;

/// `own` with four rolls moved, where possible, between the stats `free`.
fn moved(own: &Art, free: &[usize], seed: u64) -> Art {
    let mut a = *own;
    let mut x = seed;
    let mut any = || {
        x = x.wrapping_add(1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        x ^= x >> 29;
        free[(x >> 7) as usize % free.len()]
    };
    for _ in 0..4 {
        let (i, j) = (any(), any());
        if i != j && a.free[i] > 0 && a.free[j] < a.cap(j) {
            a.free[i] -= 1;
            a.free[j] += 1;
        }
    }
    a
}

fn main() {
    ananke::init_threads();
    let (mut builds, mut rolls, mut near, mut close, mut seed) = (300u64, 8u32, false, false, 1u64);
    let mut files = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut n = |k: &str| args.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or_else(|| panic!("{k}"));
        match a.as_str() {
            "-builds" => builds = n("-builds"),
            "-rolls" => rolls = n("-rolls") as u32,
            "-seed" => seed = n("-seed"),
            "-near" => near = true,
            "-close" => close = true,
            _ => files.push(a),
        }
    }
    let (er, cr) = (sub("er").expect("er"), sub("cr").expect("cr"));
    let free = ["cr", "atk", "atk%", "em", "cd"].map(|k| sub(k).expect("substat"));
    let mut bad = 0;
    for p in files {
        let src = std::fs::read_to_string(&p).expect("read config");
        let (team, own) = TeamConfig::parse(&src).expect("team");
        let fight = Measure::new(30000, 6).fight(&src).expect("fight");
        let favonius: Vec<bool> = fight.sim.chars.iter().map(|c| c.weapon.key.starts_with("favonius")).collect();
        let m = Measure::new(30000, 6).energy(480, 720, rolls, CHECK_SEED);
        let t = Instant::now();
        let j = Journal::new(&m, &src).expect("journal");
        let made = t.elapsed();
        let size = |k: fn(&(usize, usize)) -> usize| j.parts.iter().map(|f| k(&f.size())).sum::<usize>() / j.parts.len();
        let arts = |i: u64| -> Vec<Art> {
            own.iter().enumerate().map(|(c, own)| {
                let mut k = seed.wrapping_mul(1 << 40).wrapping_add(i * 1000 + c as u64);
                if close {
                    return moved(own, &free[favonius[c] as usize..], k);
                }
                loop {
                    let a = Art::random(k);
                    let a = if near { a.with_er(own.free[er], SANDS[own.sands as usize] == "er") } else { a };
                    if !near || !favonius[c] || (a.free[cr] == own.free[cr] && a.circlet == own.circlet) {
                        return a;
                    }
                    k = k.wrapping_add(0x1000_0000_0000);
                }
            }).collect()
        };
        // [совпало, не совпало, ход мог измениться и изменился, мог измениться, но тот же]
        let sums: Vec<[usize; 4]> = (0..builds).into_par_iter().map(|i| {
            let text = team.text(&arts(i));
            let by = j.each(&build(&text).expect("build"));
            let real = m.roots(&m.fight(&text).expect("fight")).into_iter().map(|mut f| {
                m.play(&mut f).expect("fight");
                f.sim.result_num()
            });
            let mut n = [0; 4];
            for ((x, (len, dmg)), base) in by.iter().zip(real).zip(&j.parts) {
                let k = match x {
                    Some((d, l)) => (d.to_bits() != dmg.to_bits() || *l != len) as usize,
                    None => 2 + (len == base.frames) as usize,
                };
                n[k] += 1;
            }
            n
        }).collect();
        // из-за чего ход мог измениться
        let mut why = std::collections::BTreeMap::<Vec<u32>, usize>::new();
        for i in 0..builds.min(100) {
            let b = build(&team.text(&arts(i))).expect("build");
            for f in &j.parts {
                let w = f.why(&b);
                if !w.is_empty() {
                    *why.entry(w).or_default() += 1;
                }
            }
        }
        let mut why: Vec<_> = why.into_iter().collect();
        why.sort_by_key(|x| std::cmp::Reverse(x.1));
        let n = sums.iter().fold([0; 4], |a, b| std::array::from_fn(|i| a[i] + b[i]));
        bad += n[1];
        // скорость: одна сборка на всех раскладах, один поток
        let some: Vec<_> = (0..20).map(|i| build(&team.text(&arts(i))).expect("build")).collect();
        let t = Instant::now();
        let mut sum = 0.0;
        for b in &some {
            sum += j.each(b).iter().flatten().map(|x| x.0).sum::<f64>();
        }
        let one = t.elapsed().as_secs_f64() / (some.len() * j.parts.len()) as f64;
        std::hint::black_box(sum);
        let mut f = m.roots(&fight).swap_remove(0);
        let t = Instant::now();
        m.play(&mut f).expect("fight");
        let fight = t.elapsed().as_secs_f64();
        println!(
            "{p}: сборок {builds}, раскладов {rolls}. До бита {}, НЕ СОВПАЛО {}, ход мог измениться {} (длина боя та же в {}). \
             Записано за {:.2} с; в формуле боя {} действий и {} охран; сборка на расклад {:.1} мкс, бой {:.0} мкс",
            n[0], n[1], n[2] + n[3], n[3], made.as_secs_f64(), size(|x| x.0), size(|x| x.1), one * 1e6, fight * 1e6
        );
        for (w, k) in why.iter().take(4) {
            println!("  новый бой из-за: {} ({k})", w.iter().map(|&i| stat_name(&src, i)).collect::<Vec<_>>().join(", "));
        }
    }
    if bad > 0 {
        std::process::exit(1);
    }
}
