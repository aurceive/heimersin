//! Поиск кругов из отдельных действий: лучше начала, записанная ротация обычным прогоном даёт тот
//! же DPS, и ничего в ней не пропускается.

use std::process::Command;

use pronoia::search::measure::Measure;

fn number_after(text: &str, mark: &str) -> f64 {
    let at = text.find(mark).unwrap_or_else(|| panic!("no {mark}: {text}")) + mark.len();
    text[at..].split_whitespace().next().unwrap().parse().unwrap()
}

#[test]
fn found_circles_replay_as_config() {
    let head = include_str!("../../ananke/tests/fight/user.txt").split("active danica;").next().unwrap().to_string();
    let tmp = std::env::temp_dir();
    let (start, out) = (tmp.join("ananke-rounds-start.txt"), tmp.join("ananke-rounds-out"));
    let circle = |d: &str| format!("yae skill:3; odette skill:2; {d}; anastasya skill[hold=1], attack:3, burst, attack:5, dash, attack:5, dash, attack:5, dash, attack:3;\n");
    std::fs::write(&start, format!("{head}active danica;\n{}{}", circle("danica skill, burst"), circle("danica burst"))).unwrap();
    let run = Command::new(env!("CARGO_BIN_EXE_rounds"))
        .args([start.to_str().unwrap(), "-o", out.to_str().unwrap(), "-rot", "2", "-fixed", "-width", "2", "-inserts", "1", "-s", "1"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&run.stdout).to_string();
    assert!(run.status.success(), "{text}{}", String::from_utf8_lossy(&run.stderr));
    let first = number_after(&text, "начало ");
    let found: f64 = text.lines().filter(|l| l.contains("круг ")).map(|l| number_after(l, ": ")).last().unwrap();
    assert!(found > first, "{text}");
    let m = Measure::new(4800, 2);
    let mut f = m.fight(&std::fs::read_to_string(format!("{}.txt", out.display())).unwrap()).unwrap();
    m.play(&mut f).unwrap();
    let o = m.value(&f);
    assert!(o.whole && f.sim.dropped == 0);
    assert!((o.value - found).abs() <= 1.0, "{} и {found}", o.value);
}

/// Даника, выходя на поле, сама делает навык. Он есть в следе, но в программу попасть не должен.
#[test]
fn automatic_skill_is_not_a_program_action() {
    let head = include_str!("../../ananke/tests/fight/user.txt").split("active danica;").next().unwrap().to_string();
    let hits = "attack, attack, attack, attack, attack";
    let circle = format!("odette skill, skill; danica skill, burst; yaemiko skill, skill, skill; anastasya skill[hold=1], {hits}, burst, {hits}, skill[unseal=4], {hits}, skill[unseal=3], {hits}");
    let m = Measure::new(4800, 3);
    let got = m.circles(&format!("{head}active odette;\n{}", format!("{circle};\n").repeat(3))).unwrap();
    assert_eq!(got, vec![circle; 3]);
}

/// Взрыв по готовности переживает поиск: файл понимает обычный разбор, DPS тот же. И круги другой ротации
/// (`-more`) — тоже начала.
#[test]
fn ready_bursts_and_other_circles() {
    let head = include_str!("../../ananke/tests/fight/user.txt").split("active danica;").next().unwrap().to_string();
    let tmp = std::env::temp_dir();
    let [start, other, out] = ["start", "other", "out"].map(|n| tmp.join(format!("ananke-rounds-ready-{n}.txt")));
    let circle = |d: &str, end: &str| format!("yae skill:3; odette skill:2; {d} anastasya skill[hold=1], attack:3, burst, attack:5, dash, attack:5{end};\n");
    let if_ready = "danica skill; if .danica.burst.ready { danica burst; }";
    std::fs::write(&start, format!("{head}active danica;\n{}{}", circle("danica skill, burst;", ""), circle(if_ready, ""))).unwrap();
    std::fs::write(&other, format!("{head}active danica;\n{}", circle("danica skill, burst;", ", dash, attack:5, dash, attack:3"))).unwrap();
    let run = Command::new(env!("CARGO_BIN_EXE_rounds"))
        .args([start.to_str().unwrap(), "-o", out.to_str().unwrap(), "-more", other.to_str().unwrap()])
        .args(["-rot", "2", "-fixed", "-nowait", "-width", "1", "-inserts", "0", "-places", "1", "-s", "0"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&run.stdout).to_string();
    assert!(run.status.success(), "{text}{}", String::from_utf8_lossy(&run.stderr));
    assert!(text.contains("начал 3"), "{text}");
    let found = number_after(text.lines().filter(|l| l.contains("круг ")).last().unwrap(), ": ");
    let got = std::fs::read_to_string(format!("{}.txt", out.display())).unwrap();
    assert!(got.contains("if .danica.burst.ready { danica burst; }"), "{got}");
    let m = Measure::new(4800, 2);
    let mut f = m.fight(&got).unwrap();
    m.play(&mut f).unwrap();
    assert!((m.value(&f).value - found).abs() <= 1.0);
}
