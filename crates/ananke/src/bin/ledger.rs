//! Бухгалтерия урона одного боя: у каждого удара — множители формулы урона.
//!
//! `ledger config.txt` — строки JSON следа и строки `hit` в stdout.

use std::io::Write;

fn main() {
    ananke::init_threads();
    let path = std::env::args().nth(1).expect("usage: ledger config.txt");
    let src = std::fs::read_to_string(&path).expect("read config");
    let mut f = ananke::sim::trace::new_fight(&src, true).expect("fight");
    f.sim.attach_ledger();
    let res = f.run();
    let out = std::io::stdout();
    let mut w = std::io::BufWriter::new(out.lock());
    for l in &f.sim.trace.as_ref().unwrap().lines {
        writeln!(w, "{l}").unwrap();
    }
    writeln!(w, "{{\"ev\":\"end\",\"damage\":{},\"duration\":{}}}", f.sim.combat.total_damage, f.sim.f).unwrap();
    w.flush().unwrap();
    if let Err(e) = res {
        eprintln!("{e:?}");
        std::process::exit(1);
    }
}
