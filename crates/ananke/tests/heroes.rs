//! Kachina, Nefer and the Hexerei part of Venti: gcsim does not have them, so their fights have no references. What the talent text says is checked
//! here, and the damage of one hit is counted by hand.

use ananke::sim::Sim;
use ananke::sim::character::Value;
use ananke::sim::combat::GadgetTyp;
use ananke::sim::eval::Fight;
use ananke::sim::run::Step;
use ananke::sim::trace::new_fight;
use ananke::sim::types::st;

const KACHINA: &str = include_str!("fight/kachina.txt");
const NEFER: &str = include_str!("fight/nefer.txt");
const VENTI: &str = include_str!("fight/venti.txt");

/// The fight at this constellation with another rotation after `active`.
fn fight(src: &str, who: &str, cons: u8, rotation: Option<&str>) -> (Fight, usize) {
    let start = format!("{who} char ");
    let mut text: Vec<String> = src.lines().map(|l| if l.starts_with(&start) { l.replace("cons=0", &format!("cons={cons}")) } else { l.into() }).collect();
    if let Some(r) = rotation {
        let from = text.iter().position(|l| l.starts_with("active ")).unwrap() + 1;
        text.truncate(from);
        text.push(r.into());
    }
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

/// Frames and damage of every hit with this name.
fn hits(f: &Fight, abil: &str) -> Vec<(i64, f64)> {
    let lines = &f.sim.trace.as_ref().unwrap().lines;
    let all = lines.iter().map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap());
    let mine = all.filter(|v| v["ev"] == "damage" && v["abil"] == abil);
    mine.map(|v| (v["f"].as_i64().unwrap(), f64::from_bits(u64::from_str_radix(v["dmg"].as_str().unwrap(), 16).unwrap()))).collect()
}

fn grows(src: &str, who: &str) {
    let d: Vec<f64> = (0..=6).map(|n| watch(&mut fight(src, who, n, None).0, |_| {})).collect();
    assert!(d.windows(2).all(|w| w[1] >= w[0] * 0.99) && d[6] > d[0] * 1.1, "{who}: {d:?}");
}

/// Only the hero's own lines, with this rotation: nobody else's buffs.
fn alone(src: &str, who: &str, cons: u8, rotation: &str) -> (Fight, usize) {
    let own = [who, "options", "target", "active"];
    let text: Vec<&str> = src.lines().filter(|l| own.iter().any(|k| l.starts_with(k))).collect();
    fight(&text.join("\n"), who, cons, Some(rotation))
}

/// Plays the fight and takes these stats of the hero at frame `at`.
fn stats(f: &mut Fight, c: usize, at: i32) -> impl Fn(usize) -> f64 + use<> {
    let mut v = vec![0.0; 64];
    watch(f, |s| {
        if s.f == at {
            v = (0..=st::BASE_DEF).map(|i| s.char_stat(c, i)).collect();
        }
    });
    move |i| v[i]
}

fn near(a: f64, b: f64) {
    assert!((a / b - 1.0).abs() < 1e-9, "{a} {b}");
}

#[test]
fn constellations_grow() {
    grows(KACHINA, "kachina");
    grows(NEFER, "nefer");
    grows(VENTI, "venti");
}

/// Sixty points are six slams, two seconds apart by itself and half a second apart when she rides.
#[test]
fn turbo_twirly_slams_six_times() {
    let (mut f, c) = alone(KACHINA, "kachina", 0, "kachina skill, attack; wait(1500);");
    let s = stats(&mut f, c, 150);
    let h = hits(&f, "Turbo Twirly (Independent)");
    assert_eq!(h.len(), 6);
    assert!(h.windows(2).all(|w| w[1].0 - w[0].0 == 120));
    let def = s(st::BASE_DEF) * (1.0 + s(st::DEFP)) + s(st::DEF);
    let crit = 1.0 + s(st::CR) * s(st::CD);
    near(h[0].1, (1.08392 + 0.2) * def * (1.0 + s(st::GEOP) + s(st::DMGP)) * crit * (190.0 / 390.0) * 0.9);

    let (mut f, c) = alone(KACHINA, "kachina", 0, "kachina skill[hold=1], attack:7; wait(300);");
    watch(&mut f, |_| {});
    let h = hits(&f, "Turbo Twirly (Mounted)");
    assert_eq!(h.len(), 6);
    assert!(h.windows(2).all(|w| w[1].0 - w[0].0 == 30));
    assert!(!f.sim.blessed(c) && hits(&f, "Turbo Twirly (Independent)").is_empty());
    assert_eq!(hits(&f, "Normal 0").len(), 1, "the seventh attack is on foot");
}

/// C2: the burst calls Turbo Twirly with twenty points; at C0 it does not.
#[test]
fn kachina_c2() {
    for (cons, n) in [(0, 0), (2, 2)] {
        let (mut f, _) = alone(KACHINA, "kachina", cons, "kachina burst; wait(900);");
        watch(&mut f, |_| {});
        assert_eq!(hits(&f, "Turbo Twirly (Independent)").len(), n);
    }
}

/// Three performances to a skill, one dew each; without dew the charged attack is the usual one.
#[test]
fn phantasm_performance() {
    let (mut f, c) = alone(NEFER, "nefer", 0, "set_starting_verdant_dew(3); nefer skill, charge, dash, charge, charge, charge; wait(200);");
    let s = stats(&mut f, c, 85);
    let h = hits(&f, "Phantasm Performance 1 (Shades)");
    assert_eq!((h.len(), hits(&f, "Charge").len(), f.sim.player.dew.total()), (3, 1, 0));
    let em = s(st::EM);
    let bonus = (1.0 + (em * 0.000175).min(0.14)) * (1.0 + 6.0 * em / (2000.0 + em));
    // four pieces of Deepwood Memories make the resistance 20 % below zero
    near(h[0].1, 1.632 * em * bonus * (1.0 + s(st::CR) * s(st::CD)) * 1.1);
}

/// With Ascendant Gleam cores become seeds, the performance takes them and three veils make it a quarter stronger.
#[test]
fn seeds_and_veils() {
    let (mut f, c) = fight(NEFER, "nefer", 0, None);
    let (mut seeds, mut veils, mut cores) = (0, 0, 0);
    let count = |s: &Sim, k: &str| match s.chars[c].kit.condition(s, c, &[k.to_string()]).unwrap() {
        Value::Int(n) => n,
        _ => unreachable!(),
    };
    watch(&mut f, |s| {
        (seeds, veils) = (seeds.max(count(s, "seeds")), veils.max(count(s, "veils")));
        if (300..1190).contains(&s.f) {
            cores += s.combat.gadgets.iter().flatten().filter(|g| g.typ == GadgetTyp::DendroCore).count();
        }
    });
    assert_eq!((seeds, veils, cores), (5, 3, 0));
}

/// With a second witch his arrows are wind while the Stormeye lasts, and make it two seconds longer.
#[test]
fn windsunder_arrows() {
    let run = |src: &str, cons| {
        let (mut f, c) = fight(src, "venti", cons, Some("fischl skill; venti burst, attack:6, attack:6; wait(600);"));
        // energy for the burst
        f.sim.chars[c].energy = 60.0;
        watch(&mut f, |_| {});
        f
    };
    let lonely = VENTI.replace("talent=9,9,9;", "talent=9,9,9 +params=[hexerei=0];");
    let (witches, one) = (run(VENTI, 0), run(&lonely, 0));
    let count = |f: &Fight, abil| hits(f, abil).len();
    assert_eq!((count(&witches, "Wind's Grand Ode"), count(&one, "Wind's Grand Ode")), (25, 20));
    // fifteen and six more, unless the Stormeye is over first
    assert_eq!((count(&witches, "Wind's Grand Ode (Absorbed)"), count(&one, "Wind's Grand Ode (Absorbed)")), (21, 15));
    // a swirl of the hero on the field: 35% for the wind of the Stormeye, and half as much damage again for the hero
    let (a, b) = (hits(&witches, "Wind's Grand Ode"), hits(&one, "Wind's Grand Ode"));
    near(a[0].1, b[0].1);
    near(a[1].1, b[1].1 * 1.35);
    // his arrow: 240% at this level, and it uses the goblet, two pieces of Viridescent Venerer and the bonus
    let (a, b) = (hits(&witches, "Normal 0"), hits(&one, "Normal 0"));
    near(a[0].1, b[0].1 * 2.4 * (1.0 + 0.466 + 0.15 + 0.5));
    // C1: two more arrows, a fifth of the damage each
    assert!(count(&run(VENTI, 1), "Normal 0 (C1)") >= 2);
}
