//! База, которая лежит в проекте, и правила, по которым в неё попадают.

use std::path::Path;

use base::count::{count, play, repeat};
use base::data::{Base, Rotation, team_id};
use base::model::Model;
use base::rules::{baseline, check, level, problems};

fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn read() -> Base {
    Base::read(&root().join("base/base.json")).expect("base/base.json")
}

fn config(p: &str) -> String {
    std::fs::read_to_string(root().join("rotations").join(p)).expect("config")
}

/// Всё, что лежит в базе, проходит её же правила, номера верны, у каждого расчёта есть ротация.
#[test]
fn the_base_keeps_its_own_rules() {
    let b = read();
    assert_eq!(b.teams().len(), 29);
    for r in &b.rotations {
        assert_eq!(r.team, team_id(&r.order));
        assert!(b.calcs.iter().any(|c| c.rotation == r.id), "{}: ни одного расчёта", r.id);
    }
    for c in &b.calcs {
        let r = b.rotations.iter().find(|r| r.id == c.rotation).expect("rotation");
        let m = c.model(r);
        assert_eq!(problems(&m), Vec::<String>::new(), "{}", c.id);
        assert_eq!(Rotation::new(&m, "", "").id, r.id);
        assert_eq!(base::data::Calc::id(&r.id, &m, &c.engine, c.version), c.id);
        assert_eq!(level(&m), c.level);
        assert_eq!(c.mean.to_bits(), u64::from_str_radix(&c.exact, 16).unwrap(), "{}: число прочиталось не до бита", c.id);
    }
    let ids: std::collections::BTreeSet<_> = b.calcs.iter().map(|c| &c.id).collect();
    assert_eq!(ids.len(), b.calcs.len());
}

/// A calculation of the present engine version repeats to the last bit. If this fails, the rules of the fight have changed: raise
/// `ananke::VERSION`, or old numbers pass for present ones. Those of an earlier version wait for `base recount`; until then they must
/// at least agree within chance, so that nothing but the intended change slips in meanwhile.
#[test]
fn numbers_repeat() {
    let b = read();
    for s in b.teams() {
        // по расчёту на отряд: лучший и последний
        let of: Vec<_> = b.calcs.iter().filter(|c| b.rotations.iter().any(|r| r.id == c.rotation && r.team == s)).collect();
        let best = of.iter().max_by(|a, b| a.mean.total_cmp(&b.mean)).unwrap();
        for c in [best, of.last().unwrap()] {
            let r = b.rotations.iter().find(|r| r.id == c.rotation).unwrap();
            if c.version == ananke::VERSION {
                assert_eq!(repeat(r, c), Ok(true), "{s}: {}", c.id);
                continue;
            }
            let now = play(r, &c.model(r), "").unwrap();
            let far = (now.mean - c.mean).abs() / now.se.hypot(c.se).max(1.0);
            assert!(far < 5.0, "{s}: {}: {} was {}, {far:.1} errors away", c.id, now.mean, c.mean);
        }
    }
}

#[test]
fn conditions_are_strict() {
    let good = config("user/best.txt");
    assert_eq!(level(&check(&good).unwrap()).len(), 0);
    for s in ["varka", "flins", "sandrone", "mizuki"] {
        assert!(check(&config(&format!("{s}/best.txt"))).is_ok(), "{s}");
    }
    // у Валерия созвездие ниже базовой линии: это другой уровень, а не нарушение
    assert_eq!(level(&check(&config("mitya/best.txt")).unwrap()).into_iter().collect::<Vec<_>>(), [("valeriy".to_string(), 0)]);
    for (from, to, why) in [
        ("talent=10,10,10", "talent=9,10,10", "таланты"),
        ("lvl=90/90 cons=0", "lvl=80/90 cons=0", "уровень"),
        ("weapon=\"jadevista\" refine=1", "weapon=\"jadevista\" refine=5", "R5"),
        ("weapon=\"jadevista\" refine=1", "weapon=\"aquasimulacra\" refine=1", "недоступно"),
        ("resist=0.1", "resist=0.0", "враг"),
        ("swap_delay=12", "swap_delay=8", "правила боя"),
        ("amount=1;", "amount=5;", "энергия"),
        ("cd=0.0662*10", "cd=0.0662*11", "KQMS"),
    ] {
        let t = good.replacen(from, to, 1);
        assert_ne!(t, good, "{from}");
        let e = check(&t).unwrap_err().join("; ");
        assert!(e.contains(why), "{to}: {e}");
    }
}

/// An upgrade turned off survives a config, changes the damage and does not get into the base; the version of the game is in the record.
#[test]
fn upgrades_and_versions_of_the_game() {
    let on = Model::parse(&config("user/best.txt")).unwrap();
    assert!(on.characters.iter().all(|h| h.off.is_empty()) && !on.text().unwrap().contains("revelation"));
    let mut off = on.clone();
    off.characters.iter_mut().find(|h| h.key == "yaemiko").unwrap().off = vec!["revelation".into()];
    off.dry = true;
    assert_eq!(Model::parse(&off.text().unwrap()).unwrap(), off);
    off.dry = on.dry;
    assert!(problems(&off).join("; ").contains("revelation") && check(&off.text().unwrap()).is_err());
    let r = Rotation::new(&on, "", "");
    let (a, b) = (count(&r, &on, "").unwrap(), count(&r, &off, "").unwrap());
    assert!(b.mean < 0.95 * a.mean, "{} and {}", a.mean, b.mean);
    assert_ne!(a.id, b.id);

    // Hexerei is a part of Varka from the release: a saved team that turns it off is the same team
    let varka = Model::parse(&config("varka/best.txt")).unwrap();
    let mut odd = varka.clone();
    odd.characters.iter_mut().for_each(|h| h.off = vec!["hexerei".into()]);
    assert_eq!(odd.text().unwrap(), varka.text().unwrap());

    assert_eq!((a.game, a.current()), (ananke::game::CURRENT, true));
    let mut later = on.clone();
    later.game = Some("99.0 v2".parse().unwrap());
    assert_eq!(Model::parse(&later.text().unwrap()).unwrap(), later);
    assert!(count(&r, &later, "").unwrap_err().contains("99.0 v2"));
    let text = serde_json::to_string(&a).unwrap();
    assert!(text.contains(&format!("\"game\":\"{}\"", ananke::game::CURRENT)));
}

/// Only the first round may differ, and one line holds exactly one round.
#[test]
fn rounds_are_the_same() {
    let good = Model::parse(&config("user/best.txt")).unwrap();
    let with = |f: &dyn Fn(&mut Vec<String>)| {
        let mut m = good.clone();
        f(&mut m.rounds);
        m
    };
    let odd = with(&|c| c[0] = c[1].clone() + "; odette attack");
    assert_eq!(problems(&odd), Vec::<String>::new());
    let e = problems(&with(&|c| c[3] = c[1].clone() + "; odette attack")).join("; ");
    assert!(e.contains("одинаковыми"), "{e}");
    let twice = with(&|c| c.iter_mut().for_each(|x| *x = format!("{x}; {x}")));
    assert_eq!(problems(&twice), Vec::<String>::new());
    let e = count(&Rotation::new(&twice, "", ""), &twice, "").unwrap_err();
    assert!(e.contains("больше одного круга"), "{e}");
}

#[test]
fn baseline_is_as_decided() {
    for (k, c) in [("sucrose", 6), ("valeriy", 6), ("yumemizukimizuki", 2), ("jean", 2), ("yaemiko", 1), ("wriothesley", 1), ("anastasya", 0), ("varka", 0), ("luminecryo", 6), ("aethergeo", 6), ("travelercryo", 6)] {
        assert_eq!(baseline(k), c, "{k}");
    }
}

/// Одна ротация из двух файлов второй раз не добавляется, автор — первый.
#[test]
fn the_first_author_stays() {
    let mut b = Base::default();
    let m = Model::parse(&config("sandrone/best.txt")).unwrap();
    assert!(b.add_rotation(Rotation::new(&m, "первый", "2026-12-26")));
    // тот же текст с другим оружием
    let mut old = m.clone();
    old.characters[0].weapon = "другое".into();
    assert!(!b.add_rotation(Rotation::new(&old, "второй", "2026-12-27")));
    assert_eq!((b.rotations.len(), b.rotations[0].author.as_str()), (1, "первый"));
}
