//! Сколько состояний пришлось бы держать ветвям и границам при поиске ротации: точный оптимум
//! по всем ротациям коротких боёв ([`ananke::sim::choose::exact_optimum`]) и по каждому
//! состоянию — лучший урон пути через него.
//!
//! `bound config.txt [-H кадр,кадр,...] [-m кадров в слое] [-core] [-shift]`; `-shift` — отсекать
//! состояние, если та же ситуация с точностью до сдвига во времени была раньше с не меньшим уроном. Решения — до кадра H, бой —
//! ещё 120 кадров (урон после последнего действия). Без случайности: средний крит, ожидаемая
//! энергия атак.
//!
//! Печатает по горизонту: оптимум и, по слоям, наибольшее число состояний, которые
//! - лежат на пути не хуже оптимума − δ (их держит даже точная граница с рекордом-оптимумом);
//! - не отсекаются границей, завышенной на долю ε остатка: префикс + (1 + ε) · остаток ≥ оптимум;
//! - не отсекаются границей, завышенной на A урона: префикс + остаток + A ≥ оптимум.

use std::time::Instant;

use ananke::sim::choose::{Free, exact_optimum};

fn main() {
    ananke::init_threads();
    let (mut hs, mut every, mut core, mut file, mut shift) = (vec![60, 90, 120, 150], 10, false, None, false);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-H" => hs = args.next().expect("-H").split(',').map(|x| x.parse().expect("frame")).collect(),
            "-m" => every = args.next().and_then(|x| x.parse().ok()).expect("-m"),
            "-core" => core = true,
            "-shift" => shift = true,
            "-shiftwhy" => {
                let f: i32 = args.next().and_then(|x| x.parse().ok()).expect("-shiftwhy");
                shift_why(&file_or(&file), f, core);
                return;
            }
            _ => file = Some(a),
        }
    }
    let file = file.expect("config");
    let src = std::fs::read_to_string(&file).expect("read config");
    let flags = ananke::sim::Flags { mean_crit: true, expected_hit_energy: true, ..Default::default() };
    let deltas = [0.0, 0.001, 0.01, 0.05];
    let eps = [0.01, 0.05, 0.2, 1.0];
    let slack = [1e3, 1e4, 1e5, 3e5];
    println!("H | оптимум | состояний (макс. слой / всего) | на пути ≥ опт.·(1−δ), δ = {deltas:?} | не отсечены при ε = {eps:?} | при ошибке границы A = {slack:?} | с");
    for h in hs {
        let mut fight = ananke::sim::trace::new_fight_with(&src, false, flags.clone()).expect("fight");
        fight.free = Some(Free { horizon: h, core });
        fight.sim.duration = (h + 120) as f64 / 60.0;
        let t = Instant::now();
        let dp = exact_optimum(fight, every, shift).expect("optimum");
        let opt = dp.opt;
        let tol = 1e-9 * opt;
        let maxl = |pred: &dyn Fn(&(f64, f64, f64)) -> bool| dp.through.iter().map(|l| l.iter().filter(|x| pred(x)).count()).max().unwrap_or(0);
        let near: Vec<usize> = deltas.iter().map(|&d| maxl(&|x| x.0 >= opt * (1.0 - d) - tol)).collect();
        let surv: Vec<usize> = eps.iter().map(|&e| maxl(&|x| x.1 + (1.0 + e) * x.2 >= opt - tol)).collect();
        let abs: Vec<usize> = slack.iter().map(|&a| maxl(&|x| x.0 + a >= opt - tol)).collect();
        let total: usize = dp.layers.iter().map(|l| l.1).sum();
        let widest = dp.layers.iter().map(|l| l.1).max().unwrap_or(0);
        println!(
            "{h} | {opt:.1} | {widest} / {total} | {near:?} | {surv:?} | {abs:?} | {:.1}{}",
            t.elapsed().as_secs_f64(),
            if shift { format!(" | отсечено сдвигом {}", dp.shifted) } else { String::new() }
        );
    }
}

fn file_or(f: &Option<String>) -> String {
    f.clone().expect("config before -shiftwhy")
}

/// Какие части состояния не совпадают с точностью до сдвига: состояния на кадрах `f` и `f + 10`
/// (свободный выбор, без случайности); у скольких поздних есть ранний с той же частью.
fn shift_why(file: &str, f: i32, core: bool) {
    use ananke::sim::explore::{Opts, explore_with, parts_in};
    use std::collections::HashSet;
    let src = std::fs::read_to_string(file).expect("read config");
    let flags = ananke::sim::Flags { mean_crit: true, expected_hit_energy: true, ..Default::default() };
    // один бой на оба прогона: указатели на код программы у копий общие
    let mut base = ananke::sim::trace::new_fight_with(&src, false, flags.clone()).expect("fight");
    base.free = Some(Free { horizon: 6000, core });
    let at = |k: i32| {
        let fight = base.clone();
        let o = Opts { merge_every: 10, keep_frontier_at: k, stop_at: k, ..Opts::default() };
        explore_with(fight, &o).expect("explore").frontier_states
    };
    let (a, b) = (at(f), at(f + 10));
    let pa: Vec<_> = a.iter().map(|x| parts_in(&x.0, true)).collect();
    let pb: Vec<_> = b.iter().map(|x| parts_in(&x.0, true)).collect();
    println!("кадр {f}: {} состояний, кадр {}: {}", pa.len(), f + 10, pb.len());
    let names: Vec<String> = pa[0].iter().map(|x| x.0.clone()).collect();
    let all: HashSet<String> = pa.iter().map(|p| format!("{:?}", p.iter().filter(|x| x.0 != "f").map(|x| &x.1).collect::<Vec<_>>())).collect();
    let hit = pb.iter().filter(|p| all.contains(&format!("{:?}", p.iter().filter(|x| x.0 != "f").map(|x| &x.1).collect::<Vec<_>>()))).count();
    println!("поздних с ранним, равным со сдвигом целиком: {hit}");
    // самая близкая пара: поздний и ранний с наибольшим числом равных частей — чем различаются
    let dg: Vec<Vec<u128>> = pa.iter().map(|p| p.iter().map(|x| x.1.digest()).collect()).collect();
    let dgb: Vec<Vec<u128>> = pb.iter().map(|p| p.iter().map(|x| x.1.digest()).collect()).collect();
    let mut best = (0, 0, 0);
    for (j, b) in dgb.iter().enumerate() {
        for (i, a) in dg.iter().enumerate() {
            let same = a.iter().zip(b).filter(|(x, y)| x == y).count();
            if same > best.0 {
                best = (same, i, j);
            }
        }
    }
    println!("ближайшая пара: равных частей {} из {}", best.0, names.len());
    for (x, y) in pa[best.1].iter().zip(pb[best.2].iter()) {
        if x.1 != y.1 && x.0 != "f" {
            let (u, v) = (x.1.words(), y.1.words());
            let d: Vec<String> = (0..u.len().max(v.len()))
                .filter(|&i| u.get(i) != v.get(i))
                .take(10)
                .map(|i| format!("[{i}] {:?}→{:?}", u.get(i).map(|w| *w as i64), v.get(i).map(|w| *w as i64)))
                .collect();
            println!("  {} ({} / {} слов): {}", x.0, u.len(), v.len(), d.join(", "));
        }
    }
    println!("часть: у скольких поздних есть ранний с той же частью / то же без этой части");
    for n in names.iter().filter(|n| *n != "f") {
        let one: HashSet<_> = pa.iter().map(|p| p.iter().find(|x| &x.0 == n).unwrap().1.clone()).collect();
        let c1 = pb.iter().filter(|p| one.contains(&p.iter().find(|x| &x.0 == n).unwrap().1)).count();
        let key = |p: &Vec<(String, ananke::sim::data::Words)>| format!("{:?}", p.iter().filter(|x| x.0 != "f" && &x.0 != n).map(|x| &x.1).collect::<Vec<_>>());
        let rest: HashSet<String> = pa.iter().map(key).collect();
        let c2 = pb.iter().filter(|p| rest.contains(&key(p))).count();
        println!("  {n:24} {c1:6} / {c2}");
    }
}
