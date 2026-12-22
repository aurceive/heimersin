//! Подбор взрывов и ВЭ без энергии от врагов: пустой старт, поэтому в первом круге взрыва нет, а во
//! втором есть; сборки — по правилам KQMS, ответ не хуже начала.

use std::process::Command;

use ananke::sim::measure::Measure;
use pronoia::build::Squad;

#[test]
fn bursts_wait_for_energy() {
    let src = include_str!("../../../tools/human/user-no-energy.txt");
    let (head, body) = src.split_once("active danica;\n").unwrap();
    let circles: Vec<&str> = body.lines().take(2).collect();
    // взрыв хочется и в первом круге
    let first = circles[0].replace("danica skill;", "danica skill, burst;");
    let dir = std::env::temp_dir();
    let (start, out) = (dir.join("pronoia-energy-start.txt"), dir.join("pronoia-energy-out"));
    let text = format!("{head}active danica;\n{first}\n{}\n", circles[1]);
    std::fs::write(&start, &text).unwrap();
    let run = Command::new(env!("CARGO_BIN_EXE_energy"))
        .args([start.to_str().unwrap(), "-o", out.to_str().unwrap(), "-energy", "480,720,1", "-check", "1", "-starts", "1", "-keep", "1"])
        .output()
        .unwrap();
    assert!(run.status.success(), "{}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
    let got = std::fs::read_to_string(format!("{}1.txt", out.display())).unwrap();
    let (_, arts) = Squad::parse(&got).unwrap();
    assert!(arts.iter().all(|a| a.valid()));
    let lines: Vec<&str> = got.lines().skip_while(|l| !l.starts_with("active")).skip(1).collect();
    assert_eq!(lines.len(), 2);
    let m = Measure::new(9000, 2).energy(480, 720, 1, 1);
    let play = |s: &str| {
        let mut f = m.roots(&m.fight(s).unwrap()).swap_remove(0);
        assert!(f.sim.chars.iter().all(|c| c.energy == 0.0) && !f.sim.energy.active, "пустой старт, выпадений нет");
        m.play(&mut f).unwrap();
        (m.value(&f).value, f.sim.dropped)
    };
    let ((was, _), (now, dropped)) = (play(&text), play(&got));
    assert!(now > was && dropped == 0, "{was} → {now}\n{got}");
    assert!(!lines[0].contains("danica burst") || lines[0].contains(".danica.burst.ready"), "{}", lines[0]);
}
