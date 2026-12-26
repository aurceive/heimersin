//! Пучок по всему бою (docs/search/wide.md) на паре с доказанной лучшей ротацией (docs/proof/proof.md: 4 200,3 DPS).

use std::process::Command;

const EVEN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../ananke/tests/fight/pair-even.txt");

fn wide(args: &[&str], name: &str) -> (f64, f64) {
    let out = std::env::temp_dir().join(format!("wide-{name}-{}", std::process::id()));
    let out = out.to_str().unwrap();
    let run = Command::new(env!("CARGO_BIN_EXE_wide")).arg(EVEN).args(["-fixed", "-lag", "0,0", "-o", out]).args(args).output().unwrap();
    let text = String::from_utf8_lossy(&run.stdout).to_string();
    assert!(run.status.success(), "{text}{}", String::from_utf8_lossy(&run.stderr));
    let _ = std::fs::remove_file(format!("{out}.txt"));
    let line = text.lines().find(|l| l.starts_with("итог")).unwrap_or_else(|| panic!("{text}"));
    let n: Vec<f64> = line.split([' ', ',']).filter_map(|x| x.parse().ok()).collect();
    (n[0], n[1])
}

/// Ровные круги дают 3 690; правка кругов по одному доходит до 3 877. Лучшая не больше 4 200,3126.
#[test]
fn whole_fight_beam_beats_circle_edits_on_the_solved_pair() {
    let (dps, file) = wide(&["-lambda", "4100", "-cap", "70", "-width", "100", "-bin", "30", "-s", "1"], "free");
    // The beam does not keep the circles the same, and since rules version 3 a longer last circle is cut: 3 933 instead of 4 076.
    assert!(dps > 3900.0 && dps < 4200.3126, "{dps}");
    assert!((dps - file).abs() < 0.2, "в файле другая ротация: {dps} и {file}");
}

/// С доигрыванием до конца боя результат не хуже начала.
#[test]
fn playing_out_never_loses() {
    let (dps, file) = wide(&["-tail", "-ahead", "9", "-width", "4", "-bin", "60", "-s", "1"], "tail");
    assert!(dps > 3690.0 && dps < 4200.3126, "{dps}");
    assert!((dps - file).abs() < 0.2, "{dps} и {file}");
}
