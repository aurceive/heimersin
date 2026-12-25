use std::time::Instant;
fn main() {
    rayon::ThreadPoolBuilder::new().num_threads(1).build_global().unwrap();
    for f in std::env::args().skip(1) {
        let src = std::fs::read_to_string(&f).unwrap();
        probe::score(&src, 0, 5);
        let t = Instant::now();
        let v = probe::score(&src, 0, 300);
        let a = t.elapsed().as_secs_f64();
        let bits: Vec<String> = v.iter().map(|x| format!("{:016x}", x.to_bits())).collect();
        std::fs::write(format!("{f}.bits"), bits.join("\n")).unwrap();
        println!("{f}: {:.0} DPS, {:.2} мс на бой", v.iter().sum::<f64>() / 300.0, a * 1000.0 / 300.0);
    }
    let src = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    let t = Instant::now();
    let (d, x) = probe::descend(&src, 3);
    println!("спуск {d:.3}, {:.1} с\n{x}", t.elapsed().as_secs_f64());
}
