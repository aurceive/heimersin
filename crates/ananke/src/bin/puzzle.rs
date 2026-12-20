//! Ротация из кусочков (метод людей): точный оптимум по всем сборкам ротации отряда из
//! кусочков героев.
//!
//! `puzzle config.txt pieces.txt [-H кадр] [-d кадров боя] [-m кадров в слое]`
//!
//! Новый кусочек начинается до кадра H; бой длится d кадров (по умолчанию H + 120). Без
//! случайности: средний крит, ожидаемая энергия атак.

use std::sync::Arc;
use std::time::Instant;

use ananke::sim::choose::exact_optimum;
use ananke::sim::pieces::{Pieces, Plan};

fn main() {
    ananke::init_threads();
    let (mut h, mut d, mut every) = (600, None, 30);
    let mut files = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-H" => h = args.next().and_then(|x| x.parse().ok()).expect("-H"),
            "-d" => d = args.next().and_then(|x| x.parse().ok()),
            "-m" => every = args.next().and_then(|x| x.parse().ok()).expect("-m"),
            _ => files.push(a),
        }
    }
    let d = d.unwrap_or(h + 120);
    let src = std::fs::read_to_string(&files[0]).expect("read config");
    let text = std::fs::read_to_string(&files[1]).expect("read pieces");
    let flags = ananke::sim::Flags { mean_crit: true, expected_hit_energy: true, ..Default::default() };
    let mut fight = ananke::sim::trace::new_fight_with(&src, false, flags).expect("fight");
    let lib = Pieces::parse(&fight.sim, &text, h).expect("pieces");
    println!("кусочков {}: {}", lib.list.len(), lib.list.iter().map(|p| format!("{} ({})", p.name, p.acts.len())).collect::<Vec<_>>().join(", "));
    fight.plan = Some(Plan::free(Arc::new(lib)));
    fight.sim.duration = d as f64 / 60.0;
    fight.sim.flags.damage_mode = false;
    let start = fight.clone();
    let t = Instant::now();
    let dp = exact_optimum(fight, every, false).expect("optimum");
    let widest = dp.layers.iter().map(|l| l.1).max().unwrap_or(0);
    let total: usize = dp.layers.iter().map(|l| l.1).sum();
    println!("H {h}, бой {d} кадров: оптимум {:.1}, состояний (макс. слой / всего) {widest} / {total}, {:.1} с", dp.opt, t.elapsed().as_secs_f64());
    if std::env::var("LAYERS").is_ok() {
        for (fr, n) in dp.layers.iter() {
            print!("{fr}:{n} ");
        }
        println!();
    }
    let names = start.piece_names(&dp.path).expect("replay");
    println!("ротация: {}", names.iter().map(|(f, n)| format!("{f}:{n}")).collect::<Vec<_>>().join(" "));
}
