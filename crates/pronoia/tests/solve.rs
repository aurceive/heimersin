//! Без задержки перед действиями: лучшая доказана для такого боя. Поиск с нуля (`solve`, docs/search/solve.md) на паре с доказанной лучшей ротацией (docs/proof/proof.md: 4 200,3 DPS).

use std::process::Command;

/// Начало — только сборка. Начала с одной длиной круга давали здесь 3 923; с короткими кругами — около 4 100.
#[test]
fn finds_a_short_circle_from_scratch() {
    let cfg = concat!(env!("CARGO_MANIFEST_DIR"), "/../ananke/tests/fight/pair-even.txt");
    let out = std::env::temp_dir().join(format!("solve-{}", std::process::id()));
    let run = Command::new(env!("CARGO_BIN_EXE_solve")).args([cfg, "-carry", "prune", "-lag", "0,0", "-s", "20", "-o", out.to_str().unwrap()]).output().unwrap();
    let text = String::from_utf8_lossy(&run.stdout).to_string();
    assert!(run.status.success(), "{text}{}", String::from_utf8_lossy(&run.stderr));
    let file = format!("{}.txt", out.display());
    assert!(std::fs::read_to_string(&file).unwrap().contains("active "));
    let _ = std::fs::remove_file(file);
    let line = text.lines().find(|l| l.contains("итог")).unwrap_or_else(|| panic!("{text}"));
    let dps: f64 = line.rsplit(' ').next().unwrap().parse().unwrap();
    // время ограничено часами, поэтому порог с запасом для занятой машины
    assert!(dps > 3700.0 && dps < 4200.3126, "{dps}");
}
