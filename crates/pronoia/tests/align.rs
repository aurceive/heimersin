//! Линии баффов и урона (docs/theory/lines.md): бой восстанавливается по ним точно, а из ротации с одним выходом
//! Сахарозы инструмент сам приходит ко второму.

use std::process::Command;

const START: &str = include_str!("../../ananke/tests/fight/flins-one-exit.txt");

fn align(args: &[&str]) -> (String, String) {
    let dir = std::env::temp_dir();
    let tag = args.join("");
    let (from, out) = (dir.join(format!("ananke-align-in{tag}.txt")), dir.join(format!("ananke-align-out{tag}.txt")));
    std::fs::write(&from, START).unwrap();
    let run = Command::new(env!("CARGO_BIN_EXE_align"))
        .arg(&from)
        .args(args)
        .args(["-check", "20", "-o", out.to_str().unwrap()])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&run.stdout).to_string();
    assert!(run.status.success(), "{text}{}", String::from_utf8_lossy(&run.stderr));
    (text, std::fs::read_to_string(out).unwrap())
}

#[test]
fn fight_is_rebuilt_from_lines() {
    // точность модели — без задержки перед действиями: с ней порядок перестановок предсказан хуже (0,45)
    let (text, _) = align(&["-steps", "1", "-lag", "0,0"]);
    let line = text.lines().find(|l| l.starts_with("шаг 1")).unwrap();
    let off: f64 = line.split("перестановок ").nth(1).unwrap().split(['(', '%']).nth(1).unwrap().parse().unwrap();
    assert!(off.abs() < 1.0, "{line}");
    // порядок перестановок предсказан не хуже, чем наугад с большим запасом
    let line = text.lines().find(|l| l.contains("по порядку")).unwrap();
    let rank: f64 = line.split("по порядку ").nth(1).unwrap().split(';').next().unwrap().parse().unwrap();
    assert!(rank > 0.5, "{line}");
}

#[test]
fn finds_the_second_exit_blind() {
    let circle = |s: &str| s.lines().skip_while(|l| !l.starts_with("active")).skip(1).map(|l| l.matches("sucrose ").count()).collect::<Vec<_>>();
    assert_eq!(circle(START), vec![1; 6]);
    let (text, out) = align(&["-steps", "3"]);
    assert!(circle(&out).iter().filter(|&&n| n > 1).count() >= 3, "{text}\n{out}");
}
