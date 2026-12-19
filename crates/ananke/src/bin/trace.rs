//! След одного боя по конфигу, в том же виде, что у `gcsimref trace -meancrit -expectedenergy`.
//!
//! `trace config.txt` — строки JSON в stdout; ошибка боя — в stderr, след до неё всё равно печатается.

use std::io::Write;

use ananke::sim::{Flags, Sim, eval};

fn main() {
    let path = std::env::args().nth(1).expect("usage: trace config.txt");
    let src = std::fs::read_to_string(&path).expect("read config");
    let (cfg, prog) = match ananke::gcsl::parse(&src) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("parse: {e}");
            std::process::exit(1);
        }
    };
    if let Some(e) = cfg.errors.first() {
        eprintln!("config: {e}");
        std::process::exit(1);
    }
    let flags = Flags { mean_crit: true, expected_hit_energy: true, ..Flags::default() };
    let mut sim = match Sim::new(&cfg, flags) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("setup: {e}");
            std::process::exit(1);
        }
    };
    sim.attach_trace();
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| eval::run(&mut sim, &prog)));
    let out = std::io::stdout();
    let mut w = std::io::BufWriter::new(out.lock());
    let ok = matches!(res, Ok(Ok(())));
    if ok {
        sim.trace_end();
    }
    for l in sim.trace.as_ref().unwrap().lines.iter() {
        writeln!(w, "{l}").unwrap();
    }
    w.flush().unwrap();
    match res {
        Ok(Ok(())) => {}
        Ok(Err(e)) => {
            eprintln!("frame {}: {e}", sim.f);
            std::process::exit(1);
        }
        Err(_) => {
            eprintln!("frame {}: panic", sim.f);
            std::process::exit(1);
        }
    }
}
