//! Constellations up to C3 of Flins, Columbina and Mitya, in the fights that have gcsim references for C0.

use ananke::sim::eval::Fight;
use ananke::sim::mods::Kind;
use ananke::sim::run::Step;
use ananke::sim::trace::new_fight;
use ananke::sim::types::{Element, st};
use ananke::sim::Sim;

const FLINS: &str = include_str!("fight/flins.txt");
const MITYA: &str = include_str!("fight/mitya.txt");

fn fight(src: &str, who: &str, cons: u8) -> (Fight, usize) {
    let start = format!("{who} char ");
    let text: Vec<String> = src.lines().map(|l| if l.starts_with(&start) { l.replace("cons=0", &format!("cons={cons}")) } else { l.into() }).collect();
    let f = new_fight(&text.join("\n"), true).unwrap();
    let c = f.sim.chars.iter().position(|c| c.key == who).unwrap();
    assert_eq!(f.sim.chars[c].cons, cons as i64);
    (f, c)
}

fn watch(f: &mut Fight, mut see: impl FnMut(&Sim)) -> f64 {
    while f.to_boundary().unwrap() == Step::Frame {
        see(&f.sim);
        f.frame().unwrap();
    }
    f.sim.combat.total_damage
}

/// Frames at which energy came from `src`.
fn energy(f: &Fight, src: &str) -> Vec<i64> {
    let mark = format!("\"{src}\"");
    let lines = &f.sim.trace.as_ref().unwrap().lines;
    lines.iter().filter(|l| l.contains(&mark) && l.contains("\"energy\"")).map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap()["f"].as_i64().unwrap()).collect()
}

/// How many times an attack hit.
fn hits(f: &Fight, abil: &str) -> usize {
    f.sim.trace.as_ref().unwrap().lines.iter().filter(|l| l.contains("\"dmg\"") && l.contains(abil)).count()
}

fn mod_stat(sim: &Sim, c: usize, key: &str, s: usize) -> Option<f64> {
    let m = sim.chars[c].mods.iter().find(|m| m.active(sim.f) && *m.key == *key)?;
    let Kind::Stat { amount, .. } = &m.kind else { return None };
    amount.call(sim).map(|v| v[s])
}

fn resist(sim: &Sim, key: &str) -> Option<(Element, f64)> {
    sim.combat.enemies[0].mods.iter().find(|m| m.active(sim.f) && *m.key == *key).and_then(|m| if let Kind::Resist { ele, value } = m.kind { Some((ele, value)) } else { None })
}

/// No constellation lowers the damage, C3 included. In a fixed rotation some give only energy.
fn grows(src: &str, who: &str) {
    let d: Vec<f64> = (0..=3).map(|n| watch(&mut fight(src, who, n).0, |_| {})).collect();
    assert!(d.windows(2).all(|w| w[1] >= w[0]) && d[3] > d[2] && d[2] > d[0], "{who}: {d:?}");
}

#[test]
fn flins() {
    grows(FLINS, "flins");
    let (mut f, _) = fight(FLINS, "flins", 2);
    let mut shred = 0;
    watch(&mut f, |sim| {
        if let Some(r) = resist(sim, "flins-c2-res") {
            assert_eq!(r, (Element::Electro, -0.25));
            shred += 1;
        }
    });
    let e = energy(&f, "flins-c1");
    assert!(e.len() > 3 && e.windows(2).all(|w| w[1] - w[0] >= 330), "{e:?}");
    assert!(hits(&f, "The Devil's Wall (C2)") > 0 && shred > 0);
    assert!(hits(&f, "The Devil's Wall (C2)") <= hits(&f, "Northland Spearstorm"));
}

#[test]
fn columbina() {
    grows(FLINS, "columbina");
    let strikes = |n| {
        let (mut f, c) = fight(FLINS, "columbina", n);
        let mut seen = 0;
        watch(&mut f, |sim| {
            let hp = mod_stat(sim, c, "columbina-c2", st::HPP);
            assert!(hp.is_none_or(|v| v == 0.4));
            let on = sim.player.active;
            if let Some(atk) = mod_stat(sim, on, "columbina-c2-atk", st::ATK) {
                assert!(hp.is_some() && (atk / (0.01 * sim.char_max_hp(c)) - 1.0).abs() < 1e-9);
                assert!((0..sim.chars.len()).filter(|&i| i != on).all(|i| mod_stat(sim, i, "columbina-c2-atk", st::ATK).is_none()));
                seen += 1;
            }
        });
        assert_eq!(seen > 0, n >= 2);
        let n = hits(&f, "Gravity Interference");
        (n, energy(&f, "columbina-c1").len())
    };
    let (none, one, two) = (strikes(0), strikes(1), strikes(2));
    assert!(none.1 == 0 && one.0 > none.0 && two.0 > one.0, "{none:?} {one:?} {two:?}");
    // a strike may still be on its way when the fight ends
    assert!(one.1 - one.0 <= 1 && two.1 - two.0 <= 1, "{one:?} {two:?}");
}

#[test]
fn mitya() {
    grows(MITYA, "mitya");
    let (mut f, c) = fight(MITYA, "mitya", 2);
    let (mut crit, mut em, mut shred) = (0, 0, 0);
    watch(&mut f, |sim| {
        for i in 0..sim.chars.len() {
            let on = i == sim.player.active;
            if let Some(v) = mod_stat(sim, i, "mitya-c1", st::CD) {
                assert!(on && v == 0.4 && sim.status_active(c, "mitya-skill"));
                crit += 1;
            }
            if let Some(v) = mod_stat(sim, i, "mitya-c2", st::EM) {
                assert!(v == 123.0 || on && v == 234.0, "{v}");
                em += 1;
            }
        }
        if let Some(r) = resist(sim, "mitya-c2-cryo") {
            assert_eq!(r, (Element::Cryo, -0.2));
            shred += 1;
        }
    });
    let e = energy(&f, "mitya-c1");
    assert!(e.len() > 3 && e.windows(2).all(|w| w[1] - w[0] >= 480), "{e:?}");
    assert!(crit > 0 && em > 0 && shred > 0, "{crit} {em} {shred}");
}
