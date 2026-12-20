//! Замер: сходятся ли близкие состояния боя при одной и той же последовательности действий.
//!
//! `couple config.txt [-f 120] [-n 30] [-max 600] [-pairs 300] [-core]`
//!
//! Состояния — слой точного обхода всех ротаций на кадре `-f`. Пара — состояние и ближайшее к нему
//! по числу различающихся частей вида. Каждая пара прогоняется по `-n` случайным
//! последовательностям действий (каждое — как можно раньше), до `-max` кадров.

use std::collections::BTreeMap;

use ananke::sim::choose::{Coupling, Free, couple, layer_at};
use ananke::sim::explore::parts;
use rayon::prelude::*;

fn main() {
    ananke::init_threads();
    let (mut frame, mut n, mut max, mut npairs, mut core, mut file) = (120, 30, 600, 300usize, false, None);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-f" => frame = args.next().and_then(|x| x.parse().ok()).expect("-f"),
            "-n" => n = args.next().and_then(|x| x.parse().ok()).expect("-n"),
            "-max" => max = args.next().and_then(|x| x.parse().ok()).expect("-max"),
            "-pairs" => npairs = args.next().and_then(|x| x.parse().ok()).expect("-pairs"),
            "-core" => core = true,
            _ => file = Some(a),
        }
    }
    let src = std::fs::read_to_string(file.expect("config")).expect("read config");
    let flags = ananke::sim::Flags { mean_crit: true, expected_hit_energy: true, ..Default::default() };
    let mut fight = ananke::sim::trace::new_fight_with(&src, false, flags).expect("fight");
    fight.free = Some(Free { horizon: 1 << 30, core, allow: 0 });
    fight.sim.flags.damage_mode = false;
    fight.sim.duration = 600.0;
    let layer = layer_at(fight, 10, frame).expect("layer");
    let dg: Vec<Vec<(String, u128)>> = layer.iter().map(|(x, _)| parts(x).into_iter().map(|(k, w)| (k, w.digest())).collect()).collect();
    // ближайший сосед каждого состояния
    let mut pairs: Vec<(usize, usize, Vec<String>)> = (0..layer.len())
        .into_par_iter()
        .map(|i| {
            let mut best = (usize::MAX, 0);
            for j in 0..layer.len() {
                if j != i {
                    let d = dg[i].iter().zip(&dg[j]).filter(|(a, b)| a.1 != b.1).count();
                    if d < best.0 {
                        best = (d, j);
                    }
                }
            }
            let names = dg[i].iter().zip(&dg[best.1]).filter(|(a, b)| a.1 != b.1).map(|(a, _)| a.0.clone()).collect();
            (i, best.1, names)
        })
        .collect();
    pairs.sort_by_key(|p| p.2.len());
    let step = (pairs.len() / npairs).max(1);
    let pairs: Vec<_> = pairs.into_iter().step_by(step).collect();
    println!("кадр {frame}: состояний {}, пар {}, продолжений на пару {n}, до {max} кадров", layer.len(), pairs.len());
    let res: Vec<(usize, Vec<Coupling>)> = pairs
        .par_iter()
        .map(|(i, j, names)| {
            let r = (0..n).map(|s| couple(&layer[*i].0, &layer[*j].0, s as u64 + 1, max).expect("couple")).collect();
            (names.len(), r)
        })
        .collect();
    // по числу различающихся частей: доля пар, сошедшихся при всех продолжениях; доли исходов
    let mut by: BTreeMap<usize, (usize, usize, usize, usize, usize, Vec<i32>)> = BTreeMap::new();
    for (d, r) in res.iter() {
        let e = by.entry(*d).or_default();
        e.0 += 1;
        if r.iter().all(|x| matches!(x, Coupling::Met { .. })) {
            e.1 += 1;
        }
        for x in r {
            match x {
                Coupling::Met { frames, .. } => {
                    e.2 += 1;
                    e.5.push(*frames);
                }
                Coupling::Split { .. } => e.3 += 1,
                Coupling::Apart => e.4 += 1,
            }
        }
    }
    println!("частей различно | пар | сошлись при всех | продолжений: сошлись / разошлись по действию / не сошлись | кадров до схождения (медиана, 90 %)");
    for (d, e) in by.iter_mut() {
        e.5.sort();
        let q = |p: f64| e.5.get(((e.5.len() as f64 - 1.0) * p) as usize).copied().unwrap_or(-1);
        println!("{d} | {} | {} | {} / {} / {} | {}, {}", e.0, e.1, e.2, e.3, e.4, q(0.5), q(0.9));
    }
    // какие части различаются у пар, сошедшихся всегда и никогда
    let mut never: BTreeMap<String, usize> = BTreeMap::new();
    let mut always: BTreeMap<String, usize> = BTreeMap::new();
    for ((_, _, names), (_, r)) in pairs.iter().zip(res.iter()) {
        let all = r.iter().all(|x| matches!(x, Coupling::Met { .. }));
        let none = r.iter().all(|x| !matches!(x, Coupling::Met { .. }));
        for nm in names {
            if all {
                *always.entry(nm.clone()).or_default() += 1;
            }
            if none {
                *never.entry(nm.clone()).or_default() += 1;
            }
        }
    }
    println!("части у пар, сошедшихся всегда: {always:?}");
    // отсечение: у пар, сошедшихся при всех продолжениях, разница урона до схождения Δ (первое
    // минус второе) лежит в [lo, hi]; первое отбрасывается, если G₁ + hi ≤ G₂, второе — если
    // G₂ − lo ≤ G₁ (по выборке продолжений — оценка, не доказательство)
    let (mut met, mut prune, mut eq) = (0, 0, 0);
    let mut spans = Vec::new();
    for ((i, j, _), (_, r)) in pairs.iter().zip(res.iter()) {
        if !r.iter().all(|x| matches!(x, Coupling::Met { .. })) {
            continue;
        }
        met += 1;
        let ds: Vec<f64> = r.iter().map(|x| if let Coupling::Met { diff, .. } = x { *diff } else { 0.0 }).collect();
        let lo = ds.iter().cloned().fold(f64::INFINITY, f64::min);
        let hi = ds.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let (g1, g2) = (layer[*i].1, layer[*j].1);
        if g1 + hi <= g2 + 1e-6 || g2 - lo <= g1 + 1e-6 {
            prune += 1;
        }
        if (g1 - g2).abs() < 1e-6 {
            eq += 1;
        }
        spans.push(format!("{:.0}:[{lo:.0},{hi:.0}]", g1 - g2));
    }
    println!("сошлись всегда: {met}, из них одно отбрасывается: {prune}, равный урон пути: {eq}");
    println!("ΔG:[Δ мин, Δ макс] у первых 30: {}", spans.iter().take(30).cloned().collect::<Vec<_>>().join(" "));
    // что различается в «игроке» у пар с одной различной частью
    let mut words: BTreeMap<String, usize> = BTreeMap::new();
    for (i, j, names) in pairs.iter() {
        if names.len() == 1 && names[0] == "player" {
            let pa = parts(&layer[*i].0);
            let pb = parts(&layer[*j].0);
            let (u, v) = (pa.iter().find(|x| x.0 == "player").unwrap().1.words(), pb.iter().find(|x| x.0 == "player").unwrap().1.words());
            let d: Vec<usize> = (0..u.len().max(v.len())).filter(|&k| u.get(k) != v.get(k)).collect();
            *words.entry(format!("{d:?}")).or_default() += 1;
        }
    }
    println!("слова «игрока», которыми различаются пары: {words:?}");
    println!("части у пар, не сошедшихся ни разу: {never:?}");
}
