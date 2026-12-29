//! Доказательство лучшей ротации пары Прюн + Сахароза (docs/proof/proof.md): модель и граница против симулятора,
//! один круг — против полного перебора в самом симуляторе, готовые цены — закрывают отрезок.

use std::process::Command;

use ananke::sim::rotation::Tail;
use pronoia::search::measure::Measure;
use rayon::prelude::*;

const BEST: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/proof/c0/best.txt");
/// Та же пара с ведьминым кругом: баффы Сахарозы по таймеру.
const HEX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/proof/hex/best.txt");

fn prove(args: &[&str]) -> String {
    prove_for(BEST, args)
}

fn prove_for(best: &str, args: &[&str]) -> String {
    let run = Command::new(env!("CARGO_BIN_EXE_prove")).arg(best).args(args).output().unwrap();
    let text = String::from_utf8_lossy(&run.stdout).to_string();
    assert!(run.status.success(), "{text}{}", String::from_utf8_lossy(&run.stderr));
    text
}

/// Всё, что проверяет `-test`: модель, граница, сравнение, ожидания, продажа баффов, ограничения границы.
fn rules_hold(best: &str, args: &[&str]) {
    let text = prove_for(best, &[&["-test", "300"], args].concat());
    let clean = [
        "неверно — 0,",
        "позже срока — 0;",
        "помогло в 0 из",
        "строже — 0",
        "разошёлся в 0 действиях",
        "нарушены в 0 боях",
        "в кадре — 0,",
        "оплаченного — 0",
        "ниже боя — 0",
    ];
    for x in clean {
        assert!(text.contains(x), "{args:?}: нет «{x}»\n{text}");
    }
}

#[test]
fn rules_hold_without_buffs() {
    rules_hold(BEST, &["-rot", "2"]);
    rules_hold(BEST, &["-rot", "2", "-easy"]);
}

#[test]
fn rules_hold_with_buffs() {
    rules_hold(HEX, &["-rot", "2"]);
    rules_hold(HEX, &["-rot", "1", "-loose"]);
    rules_hold(HEX, &["-rot", "2", "-loose", "-easy"]);
    rules_hold(HEX, &["-rot", "2", "-near", "-easy"]);
}

/// Перебор с правилом сравнения — против перебора без него, с середины боя при малой выносливости. Прежняя
/// ошибка (ожидание отсекал его же родитель) здесь видна.
#[test]
fn comparison_loses_nothing() {
    for (best, mode) in [(BEST, vec![]), (HEX, vec!["-near", "-easy"])] {
        let text = prove_for(best, &[&["-small", "60"][..], &mode].concat());
        assert!(text.contains("разошлось 0;"), "{text}");
        if best == BEST {
            assert!(!text.contains("разошлось бы 0"), "{text}");
        }
    }
}

/// Все последовательности действий в симуляторе, пока последнее начинается не позже предела: ни модели, ни
/// границы, ни сравнения состояний здесь нет. Ожидание и шаг — не больше одного на бой.
#[test]
fn one_round_equals_brute_force() {
    const LIMIT: i32 = 80;
    let src = std::fs::read_to_string(BEST).unwrap();
    let head: String = src.lines().take_while(|l| !l.starts_with("active")).map(|l| format!("{l}\n")).collect();
    let m = Measure::new(2000, 1).lag(0, 0).ending(Tail::Hits);
    let names = ["prune", "sucrose"];
    let play = |first: usize, text: &str, tail: bool| {
        let mut f = m.fight(&format!("{head}active {};\n{text}\n", names[first])).unwrap();
        f.sim.end.tail = if tail { Tail::Hits } else { Tail::None };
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
                Some((if o.whole { o.value() } else { 0.0 }, more.then_some((*first, to, text))))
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
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/proof");
    let long = format!("{dir}/c0/5000.txt");
    let text = prove(&["-rot", "6", "-known", BEST, "-s", "0", "-from", "5000", "-horizon", "7000", "-flat", "3500", "-prices", &long]);
    assert!(text.contains("ДОКАЗАНО для любой длины"), "{text}");
    let hex = format!("{dir}/hex/2700.txt");
    let text = prove_for(HEX, &["-near", "-easy", "-rot", "6", "-known", HEX, "-s", "0", "-from", "2700", "-horizon", "2900", "-prices", &hex]);
    assert!(text.contains("ДОКАЗАНО для боёв этой длины") && !text.contains("нашлось лучше"), "{text}");
}
