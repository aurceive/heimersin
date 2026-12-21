//! Счёт ротаций (docs/rotation.md): число, границы и конец боя.

use ananke::sim::Flags;
use ananke::sim::data::{Canon, Words};
use ananke::sim::eval::Fight;
use ananke::sim::measure::Measure;
use ananke::sim::run::Step;
use ananke::sim::trace::new_fight_with;

fn fight(limit: u32) -> Fight {
    let flags = Flags { mean_crit: true, expected_hit_energy: true, ..Default::default() };
    let mut f = new_fight_with(include_str!("fight/user.txt"), false, flags).unwrap();
    f.sim.rotations.limit = limit;
    f
}

/// Ротация конфига: открытие, круг и пять кругов цикла — по автору шесть ротаций.
#[test]
fn author_count_of_the_config_rotation() {
    let mut f = fight(0);
    f.run().unwrap();
    assert_eq!(f.sim.rotation_count(), 6);
    // шестая закрыта концом боя, а не сменой
    assert_eq!(f.sim.rotations.closed.len(), 5);
}

/// Бой в `n` ротаций — начало того же боя до смены, открывшей бы следующую ротацию.
#[test]
fn limit_ends_the_fight_with_the_rotation() {
    let mut whole = fight(0);
    whole.run().unwrap();
    for n in 1..=6 {
        let mut f = fight(n);
        f.run().unwrap();
        assert_eq!(f.sim.rotation_count(), n);
        assert_eq!(f.sim.rotations.closed, whole.sim.rotations.closed[..n as usize - 1]);
        match whole.sim.rotations.closed.get(n as usize - 1) {
            // смена занимает кадры, поэтому бой кончается чуть раньше границы
            Some(&end) => assert!(f.sim.f <= end && end - f.sim.f < 60, "{n}: {} и {end}", f.sim.f),
            None => assert_eq!((f.sim.f, f.sim.combat.total_damage), (whole.sim.f, whole.sim.combat.total_damage)),
        }
    }
}

/// Счёт входит в вид боя, только когда от него зависит конец.
#[test]
fn count_is_in_the_canonical_view_only_with_a_limit() {
    let view = |limit: u32, seen: usize| {
        let mut f = fight(limit);
        for _ in 0..seen {
            f.to_boundary().unwrap();
            f.frame().unwrap();
        }
        let mut w = Words::default();
        f.sim.rotations.canon(&mut w);
        w.hash64()
    };
    assert_eq!(view(0, 0), view(0, 400));
    assert_ne!(view(6, 0), view(6, 400));
}

/// Конец боя с хвостом — как у оценщика т1 (`rot score`, giplest): лучшая ротация т1 повторена
/// 5 раз (`-reps 5 -minfight 1`) и 8 раз (до 100 с, цель T2 — 285 472,5).
#[test]
fn tail_ends_the_fight_as_t1_does() {
    let src = include_str!("../../../tools/human/user-t1-best.txt");
    let (head, body) = src.split_once("active yaemiko;").unwrap();
    // в файле цикл из 8 кругов, в круге — шесть одинаковых ротаций т1
    let one = body.split("# rotation").nth(1).unwrap().split_once('\n').unwrap().1;
    for (reps, tail, dps) in [(5, true, 278084.3), (5, false, 278298.3), (8, true, 285472.5), (8, false, 285447.2)] {
        let m = Measure::new(9000, 1).gcsim(true);
        let mut f = m.fight(&format!("{head}active danica;\n{}", one.repeat(reps))).unwrap();
        f.sim.rotations.limit = 0;
        f.sim.end.tail = tail;
        m.play(&mut f).unwrap();
        let (len, dmg) = f.sim.result();
        let got = dmg * 60.0 / len as f64;
        assert!((got - dps).abs() < 0.06, "{reps} раз, хвост {tail}: {got}, у т1 {dps}");
    }
}

/// Реестр А17: ушла с поля в чести — вернулась без неё; в правилах gcsim честь остаётся.
#[test]
fn honor_ends_when_anastasya_leaves_the_field() {
    let src = include_str!("fight/user.txt");
    let head = src.split("active ").next().unwrap();
    let cfg = format!(
        "{head}active anastasya;\nanastasya skill[hold=1], attack:3;\nyaemiko skill;\nanastasya attack:2;\nyaemiko skill;\n"
    );
    let after = |gcsim| {
        let m = Measure::new(9000, 0).gcsim(gcsim);
        let mut f = m.fight(&cfg).unwrap();
        let mut left = false;
        while f.to_boundary().unwrap() == Step::Frame && f.sim.f < 600 {
            let on = f.sim.chars.iter().position(|c| c.key == "anastasya").unwrap();
            let honor = f.sim.status_active(on, "anastasya-skill-hold");
            left |= honor && f.sim.player.active != on;
            f.frame().unwrap();
        }
        left
    };
    assert!(after(true), "в gcsim честь переживает уход с поля");
    assert!(!after(false), "по правилу игры честь спадает при уходе");
}

/// Расклады энергии: оценка — среднее по раскладам, розыгрыш повторяется, расклады различаются.
#[test]
fn energy_layouts_average_and_repeat() {
    let src = include_str!("fight/user.txt");
    let m = Measure::new(9000, 6).energy(480, 720, 4, 1);
    let f = m.fight(src).unwrap();
    assert_eq!((f.sim.energy.start, f.sim.energy.end), (480, 720));
    let each: Vec<f64> = m.roots(&f).into_iter().map(|g| m.score(g)).collect();
    assert_eq!(each.len(), 4);
    let mean = each.iter().sum::<f64>() / 4.0;
    assert_eq!(m.score(f.clone()), mean);
    assert_eq!(Measure::new(9000, 6).energy(480, 720, 4, 1).score(f.clone()), mean);
    let firsts: Vec<u16> = m.rolls.iter().map(|r| r[0]).collect();
    assert!(firsts.iter().any(|&x| x != firsts[0]), "расклады одинаковы: {firsts:?}");
    assert!(m.rolls.iter().all(|r| r.iter().all(|&x| x < 240)));
}
