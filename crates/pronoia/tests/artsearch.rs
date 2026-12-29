//! Подбор артефактов при заданном ВЭ: роллов ВЭ ровно столько, сборка по правилам KQMS, и урон не
//! меньше, чем у начала с тем же ВЭ.

use std::process::Command;

use pronoia::build::TeamConfig;

#[test]
fn er_is_held_and_the_build_is_valid() {
    let src = concat!(env!("CARGO_MANIFEST_DIR"), "/../../rotations/user/history/rounds.txt");
    let out = std::env::temp_dir().join("pronoia-artsearch-er.txt");
    let run = Command::new(env!("CARGO_BIN_EXE_artsearch"))
        .args([src, "-energy", "480,720,1", "-check", "0", "-er", "tsaritsa=5,danica=8", "-o", out.to_str().unwrap()])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&run.stdout).to_string();
    assert!(run.status.success(), "{text}{}", String::from_utf8_lossy(&run.stderr));
    let (team, arts) = TeamConfig::parse(&std::fs::read_to_string(&out).unwrap()).unwrap();
    let er = pronoia::kqms::sub("er").unwrap();
    for (name, k) in [("tsaritsa", 5), ("danica", 8)] {
        let i = team.at.iter().position(|x| x.0 == name).unwrap();
        assert_eq!(arts[i].free[er], k, "{name}");
        assert_ne!(arts[i].mains()[2], "er", "{name}");
    }
    assert!(arts.iter().all(|a| a.valid()));
    // первый шаг подъёма печатается, только когда он лучше начала
    let steps: Vec<f64> = text.lines().filter(|l| l.contains(" проб ") && l.contains('(')).filter_map(|l| l.split_whitespace().next()?.parse().ok()).collect();
    assert!(!steps.is_empty() && steps.windows(2).all(|w| w[1] > w[0]), "{text}");
}
