//! То же, что `hunt` и `score` на странице: 10 цепочек и 300 боёв на десяти потоках.
use std::time::Instant;
fn main() {
    // пачки внутри цепочки идут на её потоке, как в браузере
    let src = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    let run = |f: &(dyn Fn(usize) -> f64 + Sync)| -> (f64, Vec<f64>) {
        let t = Instant::now();
        let v = std::thread::scope(|s| {
            let h: Vec<_> = (0..10).map(|i| s.spawn(move || { let p = rayon::ThreadPoolBuilder::new().num_threads(1).build().unwrap(); p.install(|| f(i)) })).collect();
            h.into_iter().map(|h| h.join().unwrap()).collect()
        });
        (t.elapsed().as_secs_f64(), v)
    };
    run(&|i| probe::score(&src, i * 30, 30).iter().sum());
    println!("300 боёв {:.0} мс", run(&|i| probe::score(&src, i * 30, 30).iter().sum()).0 * 1000.0);
    let (t, v) = run(&|i| probe::descend(&src, i as u64 + 1).0);
    println!("10 цепочек {t:.1} с: {v:.3?}");
}
