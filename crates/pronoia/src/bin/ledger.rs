//! Бухгалтерия урона одного боя: у каждого удара — множители формулы урона.
//!
//! `ledger [-game [k]] config.txt` — строки JSON следа и строки `hit` в stdout. `-game` — в мере поиска: бой в 6 кругов по
//! правилам игры; с номером `k` — в этом проверочном раскладе энергии и задержек, без него — без случайности.

use std::io::Write;

use pronoia::search::measure::Measure;

fn main() {
    ananke::init_threads();
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let game = args.iter().position(|a| a == "-game").map(|i| {
        args.remove(i);
        let k = args.get(i).and_then(|x| x.parse::<usize>().ok());
        if k.is_some() {
            args.remove(i);
        }
        k
    });
    let path = args.pop().expect("usage: ledger [-game [k]] config.txt");
    let src = std::fs::read_to_string(&path).expect("read config");
    let mut f = match game {
        Some(k) => {
            let m = Measure::new(14400, 6);
            let m = k.map_or(m.clone(), |k| m.check(k as u32 + 1));
            let mut f = m.roots(&m.fight(&src).expect("fight")).pop().expect("a fight");
            f.sim.attach_trace();
            f
        }
        None => ananke::sim::trace::new_fight(&src, true).expect("fight"),
    };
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
