//! Счёт ротаций (docs/theory/rotation.md): число, границы и конец боя.

use ananke::sim::Flags;
use ananke::sim::data::{Canon, Words};
use ananke::sim::eval::Fight;
use pronoia::search::measure::{Dps, FAILED, Measure, Outcome, best_end};
use ananke::sim::rotation::{ENDS, Tail};
use ananke::sim::run::Step;
use ananke::sim::trace::new_fight_with;

fn fight(limit: u32) -> Fight {
    let flags = Flags { mean_crit: true, expected_hit_energy: true, ..Default::default() };
    let mut f = new_fight_with(include_str!("../../ananke/tests/fight/user.txt"), false, flags).unwrap();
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
    let src = include_str!("../../../rotations/user/history/t1.txt");
    let (head, body) = src.split_once("active yaemiko;").unwrap();
    // в файле цикл из 8 кругов, в круге — шесть одинаковых ротаций т1
    let one = body.split("# rotation").nth(1).unwrap().split_once('\n').unwrap().1;
    for (reps, tail, dps) in [(5, true, 278084.3), (5, false, 278298.3), (8, true, 285472.5), (8, false, 285447.2)] {
        let m = Measure::new(9000, 1).gcsim(true);
        let mut f = m.fight(&format!("{head}active danica;\n{}", one.repeat(reps))).unwrap();
        f.sim.rotations.limit = 0;
        f.sim.end.tail = if tail { Tail::Hits } else { Tail::None };
        m.play(&mut f).unwrap();
        let (len, dmg) = f.sim.result();
        let got = dmg * 60.0 / len as f64;
        assert!((got - dps).abs() < 0.06, "{reps} раз, хвост {tail}: {got}, у т1 {dps}");
    }
}

/// Реестр А17: ушла с поля в чести — вернулась без неё; в правилах gcsim честь остаётся.
#[test]
fn honor_ends_when_anastasya_leaves_the_field() {
    let src = include_str!("../../ananke/tests/fight/user.txt");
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
    let src = include_str!("../../../rotations/user/history/no-lag.txt");
    let m = Measure::new(14400, 6).energy(480, 720, 4, 1);
    let f = m.fight(src).unwrap();
    assert_eq!((f.sim.energy.start, f.sim.energy.end), (480, 720));
    let each: Vec<Dps> = m.roots(&f).into_iter().map(|g| m.outcome(g).unwrap().dps).collect();
    assert_eq!(each.len(), 4);
    let (end, mean) = best_end(&each);
    let each: Vec<f64> = each.iter().map(|x| x[end]).collect();
    assert_eq!(mean, each.iter().sum::<f64>() / 4.0);
    assert_eq!(m.score(f.clone()), mean);
    assert_eq!(m.stats(&f).each, each);
    assert_eq!(Measure::new(14400, 6).energy(480, 720, 4, 1).score(f.clone()), mean);
    let firsts: Vec<u16> = m.rolls.iter().map(|r| r.1[0]).collect();
    assert!(firsts.iter().any(|&x| x != firsts[0]), "расклады одинаковы: {firsts:?}");
    assert!(m.rolls.iter().all(|r| r.1.iter().all(|&x| x < 240)));
}

/// Поиск и проверка — на разных раскладах.
#[test]
fn check_layouts_are_not_the_search_ones() {
    let m = Measure::new(9000, 6).with_energy_arg(None, false, 64);
    let c = m.check(300);
    assert_eq!((m.rolls.len(), c.rolls.len(), c.span), (64, 300, (480, 720)));
    assert!(m.rolls.iter().all(|a| c.rolls.iter().all(|b| a.0 != b.0 && a.1 != b.1)));
}

/// Сорванный бой входит в среднее; оценки нет, когда сорвана больше чем половина или есть ошибка.
#[test]
fn broken_fights_count_in_the_mean() {
    let o = |value, whole| Some(Outcome { dps: [value; ENDS], whole });
    assert_eq!(Measure::mean([o(300.0, true), o(200.0, true), o(100.0, false)]), 200.0);
    assert_eq!(Measure::mean([o(300.0, true), o(200.0, false), o(100.0, false)]), FAILED);
    assert_eq!(Measure::mean([o(300.0, true), None]), FAILED);
    assert_eq!(Measure::mean([o(300.0, false)]), FAILED);
}

/// Случайная энергия противника и атак — как в gcsim: `gcsimref mean` без `-meancrit` и
/// `-expectedenergy`, 1000 боёв с интервалом 480,720 (зёрна с 5000). Бой кончается последним действием, как в gcsim;
/// с ожидаемой энергией атак «устойчивая» ротация выходила лучше конфига
/// на 2 %, а на деле хуже.
#[test]
fn random_energy_agrees_with_gcsim() {
    // прежние ротации user отменяют н5 Анастасии раньше, чем можно в игре (А23), и сверяются по правилам gcsim
    let c = Measure::new(9000, 6).gcsim(true).ending(Tail::None).check(600);
    let run = |src: &str| c.stats(&c.fight(src).unwrap());
    let cfg = run(include_str!("../../ananke/tests/fight/user.txt"));
    let fixed = run(include_str!("../../../rotations/user/history/fixed.txt"));
    let robust = run(include_str!("../../../rotations/user/history/robust.txt"));
    // 600 боёв gcsim (зёрна с 9000); у `pair` — 2000
    let er = run(include_str!("../../../rotations/user/history/er.txt"));
    let rounds = run(include_str!("../../../rotations/user/history/rounds.txt"));
    let pair = run(include_str!("../../../rotations/user/history/early-n5.txt"));
    for (s, dps, se) in [(&cfg, 281_100.0, 142.0), (&fixed, 285_291.0, 247.0), (&robust, 278_826.0, 787.0), (&er, 291_366.0, 174.0), (&rounds, 293_665.0, 197.0), (&pair, 299_658.0, 93.0)] {
        let d: f64 = s.mean - dps;
        assert!(d.abs() < 3.0 * (s.se * s.se + se * se).sqrt() + 0.002 * dps, "{} ± {}, gcsim {dps} ± {se}", s.mean, s.se);
    }
    // лучшая до задержек — по правилам игры; эталон — gcsim с правкой fight/anastasya-live.patch, 1200 боёв
    let g = Measure::new(9000, 6).lag(0, 0).ending(Tail::None).check(600);
    let best = g.stats(&g.fight(include_str!("../../../rotations/user/history/no-lag.txt")).unwrap());
    assert!((best.mean - 272_760.0).abs() < 3.0 * (best.se * best.se + 130.0f64.powi(2)).sqrt() + 0.002 * 272_760.0, "{} ± {}", best.mean, best.se);
    // другие отряды и лучшая пара: 300 боёв gcsim
    let varka = run(include_str!("../../../rotations/varka/history/no-lag.txt"));
    let flins = run(include_str!("../../../rotations/flins/history/no-lag.txt"));
    for (s, dps, se) in [(&varka, 145_342.0, 81.0), (&flins, 153_906.0, 93.0)] {
        assert!((s.mean - dps).abs() < 3.0 * (s.se * s.se + se * se).sqrt() + 0.002 * dps, "{} ± {}, gcsim {dps} ± {se}", s.mean, s.se);
    }
    assert!(robust.mean < cfg.mean && cfg.mean < fixed.mean && fixed.mean < er.mean && er.mean < rounds.mean && rounds.mean < pair.mean);
}

/// Задержка перед действиями — то же, что `delay` перед каждым действием программы, и у смены тоже.
#[test]
fn lag_is_a_delay_before_every_action() {
    let head = include_str!("../../ananke/tests/fight/user.txt").split("active ").next().unwrap();
    let acts = ["yaemiko skill", "yaemiko skill", "odette swap", "odette skill", "danica swap", "danica burst", "anastasya swap", "anastasya skill[hold=1]", "anastasya attack", "anastasya attack", "anastasya dash", "anastasya attack"];
    let text = |before: &str| format!("{head}active yaemiko;\n{}", acts.iter().map(|a| format!("{before}{a};\n")).collect::<String>());
    let play = |src: &str, lag: i32| {
        let m = Measure::new(3000, 1).lag(lag, lag);
        let mut f = m.fight(src).unwrap();
        m.play(&mut f).unwrap();
        assert_eq!(f.sim.dropped, 0);
        f.sim.result()
    };
    assert_eq!(play(&text(""), 7), play(&text("delay(7);\n"), 0));
    assert_ne!(play(&text(""), 7), play(&text(""), 0));
}

/// Случайные задержки: в пределах, повторяются, зависят от расклада и не сдвигаются от правки в другом месте.
#[test]
fn random_lag_stays_with_its_action() {
    let head = include_str!("../../ananke/tests/fight/user.txt").split("active ").next().unwrap();
    let m = Measure::new(3000, 1).energy(480, 720, 40, 3);
    // кадры, на которых герой делает действие `what`
    let frames = |body: &str, k: usize, who: &str, what: &str| -> Vec<i64> {
        let mut f = m.roots(&m.fight(&format!("{head}active yaemiko;\n{body}")).unwrap()).swap_remove(k);
        f.sim.attach_trace();
        m.play(&mut f).unwrap();
        let v = f.sim.trace.take().unwrap().lines.iter().map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap()).collect::<Vec<_>>();
        v.iter().filter(|v| v["ev"] == "action" && v["char"] == who && v["action"] == what).map(|v| v["f"].as_i64().unwrap()).collect()
    };
    let body = "yaemiko skill, skill; odette skill, skill; danica burst; anastasya skill[hold=1], attack:3;";
    let first: Vec<i64> = (0..40).map(|k| frames(body, k, "yaemiko", "skill")[0]).collect();
    let (a, b) = (first.iter().min().unwrap(), first.iter().max().unwrap());
    assert!(b - a <= 10 && b - a >= 8, "{first:?}");
    assert_eq!(first[5], frames(body, 5, "yaemiko", "skill")[0]);
    // лишняя атака Яэ не меняет промежуток между навыками Одетты
    let more = body.replacen("skill, skill;", "skill, skill, attack;", 1);
    let gap = |body: &str| (0..10).map(|k| frames(body, k, "odette", "skill")).map(|v| v[1] - v[0]).collect::<Vec<_>>();
    assert_eq!(gap(body), gap(&more));
}

/// Узел дерева ротаций: бой, сыгранный кусками с копиями между ними, — тот же, что бой целой
/// программой, а ветвь от общего начала не трогает само начало.
#[test]
fn a_fight_in_parts_equals_the_whole_program() {
    let parts = [
        "yae skill:3; odette skill:2; danica skill, burst; anastasya skill[hold=1], attack:3, burst, attack:5, skill[unseal=2], attack:3;",
        "yae skill:3; odette skill:2; danica burst; anastasya skill[hold=1], attack:3, burst, attack:5, dash, attack:5;",
    ];
    let src = include_str!("../../ananke/tests/fight/user.txt");
    let head = format!("{}active danica;\n", src.split("active danica;").next().unwrap());
    let m = Measure::new(6000, 2).energy(480, 720, 2, 7);
    let end = |mut f: Fight| {
        m.play(&mut f).unwrap();
        f.sim.result()
    };
    let whole: Vec<_> = m.roots(&m.fight(&format!("{head}{}{}", parts[0], parts[1])).unwrap()).into_iter().map(end).collect();
    let code = |p: &str| ananke::sim::eval::compile(&ananke::gcsl::parse(p).unwrap().1);
    let split: Vec<_> = m
        .roots(&m.fight(&head).unwrap())
        .into_iter()
        .map(|mut f| {
            assert!(f.extend(code(parts[0]), 6000).unwrap());
            let before = f.canon_hash();
            let mut other = f.clone();
            other.extend(code("yae attack:3;"), 6000).unwrap();
            assert_eq!(f.canon_hash(), before);
            f.extend(code(parts[1]), 6000).unwrap();
            f.extend(code(""), 6000).unwrap();
            end(f)
        })
        .collect();
    assert_eq!(split, whole);
    assert!(whole[0].1 > 0.0);
}

/// Чужое оружие: gcsim такой бой играет, а в игре его нет — мера поиска от него отказывается.
#[test]
fn a_weapon_of_another_class_is_refused() {
    let src = include_str!("../../ananke/tests/fight/user.txt");
    let m = Measure::new(6000, 1);
    assert!(m.fight(src).is_ok());
    for (own, other) in [("jadevista\" refine=1", "echoesoftheheart\" refine=5"), ("bladeofatonement", "exaiphanesblade")] {
        assert!(src.contains(own));
        let e = m.fight(&src.replace(own, other)).err().expect("refused").to_string();
        assert!(e.contains("another class"), "{e}");
    }
}

/// Неполный отряд: у двоих круг — выходы обоих, у одного — навык и взрыв, а бой кончается вместо каста, который
/// открыл бы лишний круг.
#[test]
fn teams_of_one_and_two_have_rounds() {
    let src = include_str!("../../../rotations/mizuki/best.txt");
    let own = |who: &[&str]| -> String { src.lines().take_while(|l| !l.starts_with("active")).filter(|l| l.starts_with(['o', 't', 'e']) && !l.starts_with("odette") || who.iter().any(|w| l.starts_with(w))).map(|l| format!("{l}\n")).collect() };
    let m = Measure::new(14400, 3).lag(0, 0);
    let play = |cfg: String| {
        let mut f = m.fight(&cfg).unwrap();
        m.play(&mut f).unwrap();
        f
    };
    let f = play(format!("{}active odette;\nwhile 1 {{ odette skill, burst, attack:3; faruzan skill, attack; }}\n", own(&["odette", "faruzan"])));
    assert_eq!((f.sim.chars.len(), f.sim.rotation_count(), f.sim.rotations.closed.len()), (2, 3, 2));
    assert!(m.value(&f).whole);
    let solo = own(&["odette"]);
    let f = play(format!("{solo}active odette;\nwhile 1 {{ odette skill, attack:3, burst, attack:3; }}\n"));
    assert_eq!((f.sim.chars.len(), f.sim.rotation_count(), f.sim.rotations.closed.len()), (1, 3, 2));
    assert!(m.value(&f).whole);
    // одних навыков мало
    let f = play(format!("{solo}active odette;\nwhile 1 {{ odette skill, attack:3; }}\n"));
    assert_eq!(f.sim.rotation_count(), 0);
}

/// The last round may last as long as round two, three, four or five: damage after that does not count, and if the actions
/// end earlier, the fight waits.
#[test]
fn the_last_round_is_as_long_as_a_former_one() {
    let src = include_str!("../../../rotations/mizuki/best.txt");
    let m = Measure::new(15000, 6).energy(480, 720, 24, 5);
    let plain = m.clone().ending(Tail::None);
    // the actions of the sixth round are shorter than the others, then longer
    for more in ["", "wait(900);\n"] {
        let src = format!("{src}\n{more}");
        let long = plain.fight(&format!("{src}wait(2000);\n")).unwrap();
        for (f, g) in m.roots(&m.fight(&src).unwrap()).into_iter().zip(plain.roots(&long)) {
            let mut f = f;
            m.play(&mut f).unwrap();
            let c = &f.sim.rotations.closed;
            let ends: Vec<(i32, f64)> = (0..4)
                .map(|k| {
                    let (mut g, end) = (g.clone(), c[4] + c[k + 1] - c[k]);
                    while g.sim.f < end {
                        assert_eq!(g.to_boundary().unwrap(), Step::Frame);
                        g.frame().unwrap();
                    }
                    (end, g.sim.combat.total_damage)
                })
                .collect();
            assert_eq!(f.sim.results(), ends, "{more}");
            let o = m.value(&f);
            assert!(o.whole);
            assert_eq!(o.dps.to_vec(), ends.iter().map(|e| e.1 * 60.0 / e.0 as f64).collect::<Vec<_>>());
            // alone, a fight has the end that is the best for it
            let (len, damage) = f.sim.result();
            assert!((damage * 60.0 / len as f64 - o.value()).abs() < 1e-6);
        }
    }
}

/// The length of the last round is chosen for the rotation, not in every fight: a fight where another round happened to be
/// luckier does not raise the mean.
#[test]
fn the_end_is_chosen_once_for_all_fights() {
    let o = |dps| Some(Outcome { dps, whole: true });
    let fights = [o([100.0, 130.0, 90.0, 90.0]), o([120.0, 80.0, 90.0, 90.0])];
    assert_eq!(Measure::mean(fights), 110.0);
    let s = Measure::new(9000, 6).stats_of(fights.to_vec());
    assert_eq!((s.mean, s.end, s.each), (110.0, 0, vec![100.0, 120.0]));
}

/// Two rotations in one line are not six rounds: the limit would cut the program at the third line.
#[test]
fn one_line_is_one_round() {
    let src = include_str!("../../ananke/tests/fight/pair-even.txt");
    let head = src.split("active").next().unwrap();
    let m = Measure::new(30000, 6).lag(0, 0);
    let file = |line: &str| format!("{head}active prune;\n{}", format!("{line}\n").repeat(6));
    let one = "prune skill, attack:3; sucrose skill, attack:4;";
    assert!(!m.crowded(&file(one)).unwrap());
    assert!(m.crowded(&file(&format!("{one} {one}"))).unwrap());
}
