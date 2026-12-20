//! Скорость боя: `bench config.txt... [-n повторов]` — время одного боя без следа, а также
//! цена копии боя и его канонического вида на границе кадра (в среднем по всем границам).

use std::time::Instant;

use ananke::sim::data::{Canon, Words};
use ananke::sim::run::Step;

fn main() {
    ananke::init_threads();
    let mut n = 20;
    let mut files = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "-n" {
            n = args.next().and_then(|v| v.parse().ok()).expect("-n count");
        } else {
            files.push(a);
        }
    }
    for f in files {
        let src = std::fs::read_to_string(&f).expect("read config");
        let (_, r) = ananke::sim::trace::fight_config(&src, false);
        r.expect("fight");
        let t = Instant::now();
        for _ in 0..n {
            let _ = ananke::sim::trace::fight_config(&src, false);
        }
        let ms = t.elapsed().as_secs_f64() * 1000.0 / n as f64;

        let mut fight = ananke::sim::trace::new_fight(&src, false).expect("fight");
        let (mut frames, mut clone_t, mut canon_t, mut words) = (0u64, 0.0, 0.0, 0usize);
        while fight.to_boundary().expect("fight") == Step::Frame {
            let t = Instant::now();
            let c = fight.clone();
            clone_t += t.elapsed().as_secs_f64();
            drop(c);
            let t = Instant::now();
            let mut w = Words::default();
            fight.canon(&mut w);
            canon_t += t.elapsed().as_secs_f64();
            words += w.len();
            frames += 1;
            fight.frame().expect("fight");
        }
        let per = |s: f64| s * 1e6 / frames as f64;
        println!(
            "{f}: {ms:.2} мс на бой; {frames} кадров; копия {:.1} мкс, канон {:.1} мкс ({} слов)",
            per(clone_t),
            per(canon_t),
            words / frames as usize
        );
    }
}
