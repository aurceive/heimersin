//! Сколько состояний пришлось бы держать ветвям и границам при поиске ротации: точный оптимум
//! по всем ротациям коротких боёв ([`ananke::sim::choose::exact_optimum`]) и по каждому
//! состоянию — лучший урон пути через него.
//!
//! `bound config.txt [-H кадр,кадр,...] [-m кадров в слое] [-core]`. Решения — до кадра H, бой —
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
    let (mut hs, mut every, mut core, mut file) = (vec![60, 90, 120, 150], 10, false, None);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-H" => hs = args.next().expect("-H").split(',').map(|x| x.parse().expect("frame")).collect(),
            "-m" => every = args.next().and_then(|x| x.parse().ok()).expect("-m"),
            "-core" => core = true,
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
        let dp = exact_optimum(fight, every).expect("optimum");
        let opt = dp.opt;
        let tol = 1e-9 * opt;
        let maxl = |pred: &dyn Fn(&(f64, f64, f64)) -> bool| dp.through.iter().map(|l| l.iter().filter(|x| pred(x)).count()).max().unwrap_or(0);
        let near: Vec<usize> = deltas.iter().map(|&d| maxl(&|x| x.0 >= opt * (1.0 - d) - tol)).collect();
        let surv: Vec<usize> = eps.iter().map(|&e| maxl(&|x| x.1 + (1.0 + e) * x.2 >= opt - tol)).collect();
        let abs: Vec<usize> = slack.iter().map(|&a| maxl(&|x| x.0 + a >= opt - tol)).collect();
        let total: usize = dp.layers.iter().map(|l| l.1).sum();
        let widest = dp.layers.iter().map(|l| l.1).max().unwrap_or(0);
        println!("{h} | {opt:.1} | {widest} / {total} | {near:?} | {surv:?} | {abs:?} | {:.1}", t.elapsed().as_secs_f64());
    }
}
