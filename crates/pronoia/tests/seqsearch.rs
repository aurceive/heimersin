//! Свободная сборка из кусочков: урон лучшей найденной ротации — урон настоящего боя. Короткий
//! поиск на ручных кусочках, затем найденная последовательность кусочков собирается в программу
//! конфига и прогоняется как обычный конфиг.

use std::process::Command;

#[test]
fn found_rotation_replays_as_config() {
    let dir = env!("CARGO_MANIFEST_DIR");
    let cfg = format!("{dir}/../ananke/tests/fight/user.txt");
    let pieces = format!("{dir}/../../rotations/user/pieces/hand.txt");
    let out = Command::new(env!("CARGO_BIN_EXE_seqsearch")).args([&cfg, &pieces, "-d", "1200", "-B", "5"]).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(out.status.success(), "{text}");
    let lines: Vec<&str> = text.lines().collect();
    let i = lines.iter().position(|l| l.starts_with("лучшая: ")).expect("result");
    let dmg: f64 = lines[i]["лучшая: ".len()..].split_whitespace().next().unwrap().parse().unwrap();
    let seq: Vec<&str> = lines[i + 1].split(" → ").collect();
    let lib = std::fs::read_to_string(&pieces).unwrap();
    let prog = |name: &str| {
        lib.lines()
            .map(|l| l.split('#').next().unwrap().trim())
            .find_map(|l| l.split_once(':').filter(|x| x.0.trim() == name).map(|x| x.1.trim().trim_end_matches(';').to_string()))
            .expect("piece")
    };
    let src = std::fs::read_to_string(&cfg).unwrap();
    let head: Vec<&str> = src.lines().take_while(|l| !l.starts_with("active")).collect();
    let active = src.lines().find(|l| l.starts_with("active")).unwrap();
    let body: Vec<String> = seq.iter().map(|n| format!("{};", prog(n))).collect();
    let replay = format!("{}\n{active}\n{}\n", head.join("\n"), body.join("\n"));
    let tmp = std::env::temp_dir().join("ananke-seqsearch-replay.txt");
    std::fs::write(&tmp, replay).unwrap();
    let dummy = std::env::temp_dir().join("ananke-seqsearch-dummy.txt");
    std::fs::write(&dummy, "x: tsaritsa attack:1\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_cycles"))
        .args([tmp.to_str().unwrap(), dummy.to_str().unwrap(), "-d", "1200", "-filler", "x", "-open", "0", "-top", "0"])
        .output()
        .unwrap();
    let t = String::from_utf8_lossy(&out.stdout).to_string();
    let cfg_dmg: f64 = t.lines().next().unwrap().rsplit(' ').next().unwrap().parse().unwrap();
    assert!((cfg_dmg - dmg).abs() <= 1e-6 * dmg, "search {dmg} vs replay {cfg_dmg}\n{text}\n{t}");
}
