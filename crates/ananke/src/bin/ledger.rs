//! Бухгалтерия урона одного боя: у каждого удара — множители формулы урона.
//!
//! `ledger [-game] config.txt` — строки JSON следа и строки `hit` в stdout. `-game` — по правилам игры, как у поиска.

use std::io::Write;

fn main() {
    ananke::init_threads();
    let game = std::env::args().any(|a| a == "-game");
    let path = std::env::args().skip(1).find(|a| a != "-game").expect("usage: ledger [-game] config.txt");
    let src = std::fs::read_to_string(&path).expect("read config");
    let mut f = if game {
        let flags = ananke::sim::Flags { mean_crit: true, expected_hit_energy: true, honor_ends_on_swap: true, honor_n5_in_turn: true, ..Default::default() };
        ananke::sim::trace::new_fight_with(&src, true, flags)
    } else {
        ananke::sim::trace::new_fight(&src, true)
    }
    .expect("fight");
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
