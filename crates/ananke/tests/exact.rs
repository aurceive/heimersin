//! Точное матожидание по всем ветвям случайности (средний крит, случайная энергия обычных
//! атак) против среднего gcsim по многим боям: `gcsimref mean -meancrit -n N config.txt`.

use ananke::sim::Flags;
use ananke::sim::explore::{Outcome, explore};
use ananke::sim::trace::new_fight_with;

fn exact(cfg: &str, merge_every: i32) -> Outcome {
    let flags = Flags { mean_crit: true, ..Default::default() };
    explore(new_fight_with(cfg, false, flags).unwrap(), merge_every).unwrap()
}

/// В пределах четырёх стандартных ошибок среднего gcsim.
fn near_gcsim(name: &str, r: &Outcome, mean: f64, se: f64) {
    assert!((r.prob - 1.0).abs() < 1e-12, "{name}: probability {}", r.prob);
    assert!((r.dps - mean).abs() < 4.0 * se, "{name}: exact {} vs gcsim {mean} ± {se}", r.dps);
}

/// Заряженная атака — только при энергии: случайная энергия решает ход боя.
#[test]
fn energy_decides_the_rotation() {
    let cfg = include_str!("fight/energy.txt");
    let a = exact(cfg, 60);
    // gcsimref mean -n 40000 -meancrit energy.txt
    near_gcsim("energy", &a, 3569.7609365125277, 0.3490415305637614);
    // другой шаг слияния и точек возврата — тот же ответ
    let b = exact(cfg, 7);
    assert!((a.dps - b.dps).abs() < 1e-9 * a.dps, "merge every 60: {}, every 7: {}", a.dps, b.dps);
    assert!((a.frames - b.frames).abs() < 1e-9 * a.frames);
}

/// Долгие бои: `cargo test --release -p ananke --test exact -- --ignored`.
#[test]
#[ignore]
fn user_and_honor() {
    // у user случайная энергия на урон не влияет: ответ — детерминированный
    let u = exact(include_str!("fight/user.txt"), 60);
    near_gcsim("user", &u, 281559.57912872004, 0.01);
    // gcsimref mean -n 2000 -meancrit honor.txt
    let h = exact(include_str!("fight/honor.txt"), 60);
    near_gcsim("honor", &h, 162237.82010991484, 82.9610529956386);
}
