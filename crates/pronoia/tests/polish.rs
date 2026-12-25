//! Спуск правками кругов (`search/polish.rs`): результат — настоящая ротация с тем же DPS, что и при игре заново.

use pronoia::search::beam::Team;
use pronoia::search::measure::Measure;
use pronoia::search::polish::{Kick, Polish};

/// Пара Прюн + Сахароза из доказательства, шесть одинаковых кругов.
fn pair() -> (Measure, String) {
    let src = include_str!("../../ananke/tests/fight/pair-even.txt");
    let head: String = src.lines().take_while(|l| !l.starts_with("active")).map(|l| format!("{l}\n")).collect();
    let round = "prune skill, attack:3; sucrose skill, attack:4;\n";
    (Measure::new(14400, 6).lag(0, 0), format!("{head}active prune;\n{}", round.repeat(6)))
}

#[test]
fn descent_and_kicks_give_a_real_rotation() {
    let (m, src) = pair();
    let (team, start) = Team::new(&m, &src, 6, false, true);
    let mut p = Polish::new(&m, &team, &[(0, 1.0)]);
    let r = p.read(&start).expect("known actions");
    assert_eq!(p.write(&r), start);
    let was = p.value(&r).expect("a value");
    let (d, x) = p.descend(&r, true, 0, &|| false, &|_, _| ()).expect("a value");
    assert!(d > was * 1.02, "{was} -> {d}");
    // тот же DPS, если сыграть заново с начала — и у пути, и у файла
    assert_eq!(p.value(&x), Some(d));
    let each = |c: &[String]| team.each(&m, c).expect("six circles")[0];
    assert!((each(&p.write(&x)) - d).abs() < 1e-6 * d);
    // встряски только улучшают
    let n = std::cell::Cell::new(0);
    let late = || {
        n.set(n.get() + 1);
        n.get() > 60
    };
    let (k, y) = p.shake(&x, &[], &[Kick { edits: (2, 4), loss: (0.0, 0.03) }], false, 1, &late, &|_, _| ()).expect("a value");
    assert!(k >= d);
    assert_eq!(p.value(&y), Some(k));
    // конец без лишних действий — та же ротация
    let t = p.trim(&y);
    assert!((p.value(&t).expect("a value") - k).abs() < 1e-6 * k);
}

/// Перенос кусков: круг и выходы героя берутся целиком, число кругов не меняется.
#[test]
fn copies_keep_the_shape() {
    let (m, src) = pair();
    let (team, start) = Team::new(&m, &src, 6, false, false);
    let p = Polish::new(&m, &team, &[(0, 1.0)]);
    let a = p.read(&start).expect("known actions");
    let mut b = a.clone();
    b[2] = p.read(&["prune skill; sucrose attack:2, skill".to_string()]).expect("known actions").remove(0);
    let v = p.copies(&a, std::slice::from_ref(&b));
    assert!(v.contains(&vec![b[2].clone(); 6]), "целый круг во все круги");
    assert!(v.iter().all(|x| x.len() == 6 && x.iter().all(|c| !c.is_empty()) && *x != a));
    let mixed = p.read(&["prune skill, attack:3; sucrose attack:2, skill".to_string()]).expect("known actions").remove(0);
    assert!(v.iter().any(|x| x[4] == mixed && x[3] == a[3]), "выход одного героя в один круг");
}
