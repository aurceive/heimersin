//! Построение ротации по шагам теории: программа конфига не нужна, записанная ротация обычным
//! прогоном даёт названный DPS, а её запись кругами — тот же бой.

use std::process::Command;

use pronoia::search::measure::Measure;

#[test]
fn built_rotation_replays_and_needs_no_program() {
    let src = include_str!("../../ananke/tests/fight/varka.txt");
    let head: String = src.lines().take_while(|l| !l.starts_with("active") && !l.starts_with("fn ")).map(|l| format!("{l}\n")).collect();
    let tmp = std::env::temp_dir();
    let (start, out) = (tmp.join("ananke-construct-start.txt"), tmp.join("ananke-construct-out"));
    // программы нет совсем: только отряд, сборка и кто на поле
    std::fs::write(&start, format!("{head}active prune;\n")).unwrap();
    let run = Command::new(env!("CARGO_BIN_EXE_construct"))
        .args([start.to_str().unwrap(), "-o", out.to_str().unwrap(), "-one", "-carry", "varka", "-check", "2"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&run.stdout).to_string();
    assert!(run.status.success(), "{text}{}", String::from_utf8_lossy(&run.stderr));
    let at = text.find("построено: ").unwrap() + "построено: ".len();
    let built: f64 = text[at..].split(',').next().unwrap().trim().parse().unwrap();
    assert!(built > 110_000.0, "{text}");
    let m = Measure::new(15000, 6);
    for f in ["", "-circles"] {
        let src = std::fs::read_to_string(format!("{}{f}.txt", out.display())).unwrap();
        let d = m.score(m.fight(&src).unwrap());
        assert!((d - built).abs() <= 1.0, "{f}: {d} и {built}");
    }
}
