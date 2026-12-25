//! Подстановка кусочков в ротацию: результат не хуже начала, и записанная ротация (`-replay`)
//! обычным прогоном конфига даёт тот же урон.

use std::process::Command;

fn number_after(text: &str, mark: &str) -> f64 {
    let at = text.find(mark).unwrap_or_else(|| panic!("no {mark}: {text}")) + mark.len();
    text[at..].split_whitespace().next().unwrap().parse().unwrap()
}

#[test]
fn polished_rotation_replays_as_config() {
    let dir = env!("CARGO_MANIFEST_DIR");
    let cfg = format!("{dir}/../ananke/tests/fight/user.txt");
    let pieces = format!("{dir}/../../rotations/user/pieces/hand.txt");
    let names: Vec<String> = std::fs::read_to_string(&pieces)
        .unwrap()
        .lines()
        .filter_map(|l| l.split('#').next().unwrap().split_once(':').map(|x| x.0.trim().to_string()))
        .collect();
    let tmp = std::env::temp_dir();
    let (replay, dummy) = (tmp.join("ananke-seqpolish-replay.txt"), tmp.join("ananke-seqpolish-dummy.txt"));
    // начало — нарочно плохое: первые кусочки файла подряд
    let out = Command::new(env!("CARGO_BIN_EXE_seqpolish"))
        .args([&cfg, &pieces, "-d", "1200", "-seq", &names[..3].join(" "), "-filler", &names[0], "-replay", replay.to_str().unwrap()])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(out.status.success(), "{text}{}", String::from_utf8_lossy(&out.stderr));
    let (start, dmg) = (number_after(&text, "начало "), number_after(&text, "лучшая: "));
    assert!(dmg > start, "{text}");
    std::fs::write(&dummy, "x: tsaritsa attack:1\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_cycles"))
        .args([replay.to_str().unwrap(), dummy.to_str().unwrap(), "-d", "1200", "-filler", "x", "-open", "0", "-top", "0"])
        .output()
        .unwrap();
    let t = String::from_utf8_lossy(&out.stdout).to_string();
    let again: f64 = t.lines().next().unwrap().rsplit(' ').next().unwrap().parse().unwrap();
    assert!((again - dmg).abs() <= 1.0, "polish {dmg} vs replay {again}\n{text}\n{t}");
}

/// Бой ровно в две ротации: улучшенная последовательность записывается программой, и общая мера
/// (`Measure`, как у `score -rot 2`) даёт тот же DPS; `seqsearch -tail` от неё не хуже.
#[test]
fn two_rotations_replay_and_search() {
    use pronoia::search::measure::Measure;
    let dir = env!("CARGO_MANIFEST_DIR");
    let cfg = format!("{dir}/../ananke/tests/fight/user.txt");
    let pieces = format!("{dir}/../../rotations/user/pieces/hand.txt");
    let replay = std::env::temp_dir().join("ananke-seqpolish-rot.txt");
    let start = "danica-skill-far yae-3 odette-2 danica-burst honor-432 yae-2 odette-2 danica-burst honor-432";
    let out = Command::new(env!("CARGO_BIN_EXE_seqpolish"))
        .args([&cfg, &pieces, "-rot", "2", "-d", "4800", "-fixed", "-seq", start, "-filler", "t-attack", "-replay", replay.to_str().unwrap()])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(out.status.success(), "{text}{}", String::from_utf8_lossy(&out.stderr));
    let (first, dps) = (number_after(&text, "начало "), number_after(&text, "лучшая: "));
    assert!(dps >= first, "{text}");
    let m = Measure::new(4800, 2);
    let again = m.score(m.fight(&std::fs::read_to_string(&replay).unwrap()).unwrap());
    assert!((again - dps).abs() <= 1.0, "polish {dps}, replay {again}\n{text}");

    let seq = text.split("лучшая: ").nth(1).unwrap().lines().nth(1).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_seqsearch"))
        .args([&cfg, &pieces, "-rot", "2", "-d", "4800", "-tail", seq, "-filler", "t-attack", "-B", "3", "-b", "120"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(out.status.success(), "{text}{}", String::from_utf8_lossy(&out.stderr));
    let found = number_after(&text, "целиком: ");
    assert!(found >= dps - 1.0, "search {found}, start {dps}\n{text}");
}

/// Со случайной энергией (по умолчанию для боя в n ротаций): записанная ротация на тех же раскладах
/// даёт ту же оценку, а итог проверяется на других.
#[test]
fn polish_with_random_energy_replays_and_checks() {
    use pronoia::search::measure::Measure;
    let dir = env!("CARGO_MANIFEST_DIR");
    let cfg = format!("{dir}/../ananke/tests/fight/user.txt");
    let pieces = format!("{dir}/../../rotations/user/pieces/hand.txt");
    let replay = std::env::temp_dir().join("ananke-seqpolish-energy.txt");
    let start = "danica-skill-far yae-3 odette-2 danica-burst honor-432 yae-2 odette-2 danica-burst honor-432";
    let out = Command::new(env!("CARGO_BIN_EXE_seqpolish"))
        .args([&cfg, &pieces, "-rot", "2", "-d", "4800", "-energy", "480,720,3", "-check", "20", "-s", "3"])
        .args(["-seq", start, "-filler", "t-attack", "-replay", replay.to_str().unwrap()])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(out.status.success(), "{text}{}", String::from_utf8_lossy(&out.stderr));
    assert!(text.contains("проверка, 20 других раскладов"), "{text}");
    let dps = number_after(&text, "лучшая: ");
    let m = Measure::new(4800, 2).with_energy_arg(Some("480,720,3"), false, 0);
    let again = m.score(m.fight(&std::fs::read_to_string(&replay).unwrap()).unwrap());
    assert!((again - dps).abs() <= 1.0, "polish {dps}, replay {again}\n{text}");
}
