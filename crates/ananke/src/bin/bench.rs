//! Скорость боя: `bench config.txt... [-n повторов]` — время одного боя без следа.

use std::time::Instant;

fn main() {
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
        println!("{f}: {ms:.2} мс на бой");
    }
}
