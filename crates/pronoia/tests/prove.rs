//! Доказательство лучшей ротации пары Прюн + Сахароза (docs/proof.md): модель и граница против симулятора,
//! один круг — против полного перебора в самом симуляторе, готовые цены — закрывают отрезок.

use std::process::Command;

use ananke::sim::measure::Measure;
use rayon::prelude::*;

const BEST: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/proof/best.txt");

fn prove(args: &[&str]) -> String {
    let run = Command::new(env!("CARGO_BIN_EXE_prove")).arg(BEST).args(args).output().unwrap();
    let text = String::from_utf8_lossy(&run.stdout).to_string();
    assert!(run.status.success(), "{text}{}", String::from_utf8_lossy(&run.stderr));
    text
}

#[test]
fn model_is_not_stricter_and_bound_is_not_lower() {
    let text = prove(&["-rot", "2", "-test", "300"]);
    assert!(text.contains("строже — 0"), "{text}");
    assert!(text.contains("ниже боя — 0"), "{text}");
}

/// Все последовательности действий в симуляторе, пока последнее начинается не позже предела: ни модели, ни
/// границы, ни сравнения состояний здесь нет. Ожидание и шаг — не больше одного на бой.
#[test]
fn one_circle_equals_brute_force() {
    const LIMIT: i32 = 80;
    let src = std::fs::read_to_string(BEST).unwrap();
    let head: String = src.lines().take_while(|l| !l.starts_with("active")).map(|l| format!("{l}\n")).collect();
    let m = Measure::new(2000, 1);
    let names = ["prune", "sucrose"];
    let play = |first: usize, text: &str, tail: bool| {
        let mut f = m.fight(&format!("{head}active {};\n{text}\n", names[first])).unwrap();
        f.sim.end.tail = tail;
        m.play(&mut f).unwrap();
        (f.sim.dropped, f.sim.result().0, m.value(&f))
    };
    let mut layer: Vec<(usize, usize, String)> = (0..2).map(|h| (h, h, String::new())).collect();
    let (mut best, mut fights) = (0.0f64, 0);
    while !layer.is_empty() {
        let next = |(first, h, text): &(usize, usize, String)| -> Vec<(f64, Option<(usize, usize, String)>)> {
            let all = ["attack", "charge", "skill", "burst", "dash", "jump", "walk", "swap", "wait"];
            let one = |a: &&str| {
                let (to, cmd) = match *a {
                    "swap" => (1 - h, format!("{} swap;", names[1 - h])),
                    "wait" => (*h, "wait(7);".to_string()),
                    _ => (*h, format!("{} {a};", names[*h])),
                };
                if matches!(*a, "wait" | "walk") && text.contains(a) {
                    return None;
                }
                let text = format!("{text}{cmd}");
                let (dropped, end, _) = play(*first, &text, false);
                if dropped > 0 || end > LIMIT + 60 {
                    return None;
                }
                let (_, _, o) = play(*first, &text, true);
                // круг полон — дальше бой только длиннее; смена его кончает
                let more = end <= LIMIT && !(o.whole && *a == "swap");
                Some((if o.whole { o.value } else { 0.0 }, more.then_some((*first, to, text))))
            };
            all.iter().filter_map(one).collect()
        };
        let r: Vec<_> = layer.par_iter().flat_map_iter(next).collect();
        fights += r.len();
        best = r.iter().map(|x| x.0).fold(best, f64::max);
        layer = r.into_iter().filter_map(|x| x.1).collect();
    }
    assert!(fights > 10_000, "{fights}");
    let text = prove(&["-rot", "1", "-lambda", "6500", "-s", "4", "-from", "1", "-horizon", "300", "-beam", "100"]);
    let line = text.lines().find(|l| l.contains("ДОКАЗАНО для боёв этой длины")).unwrap_or_else(|| panic!("{text}"));
    let got: f64 = line.split(": ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
    assert!((got - best).abs() < 1e-3, "доказано {got}, перебором {best} за {fights} боёв");
}

#[test]
fn saved_prices_close_their_part() {
    let part = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/proof/5000.txt");
    let text = prove(&["-rot", "6", "-known", BEST, "-s", "0", "-from", "5000", "-horizon", "6500", "-flat", "3500", "-prices", part]);
    assert!(text.contains("ДОКАЗАНО для любой длины"), "{text}");
}
