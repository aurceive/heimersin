//! След одного боя по конфигу, в том же виде, что у `gcsimref trace -meancrit -expectedenergy`.
//!
//! `trace config.txt` — строки JSON в stdout; ошибка боя — в stderr, след до неё всё равно печатается.

use std::io::Write;

fn main() {
    ananke::init_threads();
    let path = std::env::args().nth(1).expect("usage: trace config.txt");
    let src = std::fs::read_to_string(&path).expect("read config");
    // постоянный бросок вместо среднего — для сверки со случайными событиями
    let roll = std::env::var("ANANKE_RAND").ok().and_then(|x| x.parse().ok());
    let (lines, res) = match roll {
        Some(x) => ananke::sim::trace::trace_config_rand(&src, x),
        None => ananke::sim::trace::trace_config(&src),
    };
    let out = std::io::stdout();
    let mut w = std::io::BufWriter::new(out.lock());
    for l in &lines {
        writeln!(w, "{l}").unwrap();
    }
    w.flush().unwrap();
    if let Err(e) = res {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
