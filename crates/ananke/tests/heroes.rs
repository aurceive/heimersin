//! Kachina, Nefer, Vesna, Lohen and the Hexerei part of Venti and Klee: gcsim does not have them, so their fights have no references. What the talent text says is checked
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
const KLEE: &str = include_str!("fight/klee.txt");
const LOHEN: &str = include_str!("fight/lohen.txt");
const VESNA: &str = include_str!("fight/vesna.txt");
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

/// Only the character's own lines, with this rotation: nobody else's buffs.
fn alone(src: &str, who: &str, cons: u8, rotation: &str) -> (Fight, usize) {
    let own = [who, "options", "target", "active"];
    let active = format!("active {who};");
    let mine = src.lines().filter(|l| own.iter().any(|k| l.starts_with(k)));
    let text: Vec<&str> = mine.map(|l| if l.starts_with("active ") { &active } else { l }).collect();
    fight(&text.join("\n"), who, cons, Some(rotation))
}

/// Plays the fight and takes these stats of the character at frame `at`.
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
    grows(KLEE, "klee");
    grows(VESNA, "vesna");
    grows(LOHEN, "lohen");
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

/// Frames counted from recordings (docs/characters/nefer.md): the windup of 20, the hits, and what may follow them.
#[test]
fn nefer_frames() {
    let play = |rotation: &str| {
        let (mut f, _) = alone(NEFER, "nefer", 0, &format!("set_starting_verdant_dew(3); {rotation}; wait(300);"));
        f.sim.chars[0].energy = 60.0;
        watch(&mut f, |_| {});
        f
    };
    let at = |f: &Fight, abil: &str| hits(f, abil).iter().map(|h| h.0).collect::<Vec<_>>();
    // the skill is pressed at frame 1, the charged attack at 30, and its windup ends at 50
    let f = play("nefer skill, charge, burst, attack");
    assert_eq!(at(&f, "Phantasm Performance 1 (Nefer)"), [60]);
    assert_eq!([1, 2, 3].map(|i| at(&f, &format!("Phantasm Performance {i} (Shades)"))[0]), [75, 83, 107]);
    // the burst comes right after her first hit and cuts off the second one
    assert_eq!((at(&f, "Phantasm Performance 2 (Nefer)").len(), at(&f, "Sacred Vow 1"), at(&f, "Sacred Vow 2")), (0, vec![161], vec![205]));
    // nothing cuts it, and the next performance needs no windup of its own
    let f = play("nefer skill, charge, charge");
    assert_eq!((at(&f, "Phantasm Performance 1 (Nefer)"), at(&f, "Phantasm Performance 2 (Nefer)")), (vec![60, 125], vec![107, 172]));
    // the skill cannot cut it and starts when the whole animation is over, 105 frames after the windup; through a dash it is sooner
    let second = |rotation: &str| {
        let f = play(rotation);
        (at(&f, "Phantasm Performance 2 (Nefer)").len(), at(&f, "Senet Strategy")[1])
    };
    let (whole, dashed) = (second("nefer skill, charge, skill"), second("nefer skill, charge, dash, skill"));
    assert_eq!(whole, (1, 50 + 105 + 24));
    assert!(dashed.0 == 0 && dashed.1 < whole.1, "{dashed:?}");
}

/// Held without dew, she slithers until there is some and performs at once; A4 gathers dew beside the usual, at 0.5 to 0.75 of its speed.
#[test]
fn slither_waits_for_dew() {
    let run = |hold: i32| {
        let (mut f, _) = fight(NEFER, "nefer", 0, Some(&format!("furina skill; lauma skill, attack:2; nefer skill, charge[hold={hold}]; wait(200);")));
        let mut dew = vec![];
        watch(&mut f, |s| dew.push((s.f, s.player.dew.total(), s.player.dew.slither, s.player.stam)));
        (hits(&f, "Phantasm Performance 1 (Nefer)").len(), hits(&f, "Charge").len(), dew)
    };
    let (n, usual, dew) = run(150);
    assert_eq!((n, usual), (1, 0));
    let slow: Vec<_> = dew.iter().filter(|d| d.2 > 0).collect();
    // every frame of slithering takes stamina, and the last of them brings the dew
    let (first, last) = (slow[0], slow[slow.len() - 1]);
    assert!(slow.len() > 5 && last.0 - first.0 == slow.len() as i32 - 1 && slow.iter().all(|d| d.1 == 0 && (500..=750).contains(&d.2)), "{first:?} {last:?}");
    near(first.3 - last.3, (slow.len() - 1) as f64 * 18.15 / 60.0);
    // too short: she lets go of the usual charged attack
    let (n, usual, _) = run(5);
    assert_eq!((n, usual), (0, 1));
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
    // a swirl of the character on the field: 35% for the wind of the Stormeye, and half as much damage again for the character
    let (a, b) = (hits(&witches, "Wind's Grand Ode"), hits(&one, "Wind's Grand Ode"));
    near(a[0].1, b[0].1);
    near(a[1].1, b[1].1 * 1.35);
    // his arrow: 240% at this level, and it uses the goblet, two pieces of Viridescent Venerer and the bonus
    let (a, b) = (hits(&witches, "Normal 0"), hits(&one, "Normal 0"));
    near(a[0].1, b[0].1 * 2.4 * (1.0 + 0.466 + 0.15 + 0.5));
    // C1: two more arrows, a fifth of the damage each
    assert!(count(&run(VENTI, 1), "Normal 0 (C1)") >= 2);
}

/// A spark brings one more strike with the third attack, and three badges make it half as strong again. The homework ends
/// the burst with an explosion.
#[test]
fn boom_boom_strike() {
    let run = |src: &str, cons, rotation| {
        let (mut f, c) = fight(src, "klee", cons, Some(rotation));
        f.sim.chars[c].energy = 60.0;
        watch(&mut f, |_| {});
        f
    };
    let lonely = KLEE.replace("fischl char lvl=90/90 cons=6 talent=9,9,9;", "fischl char lvl=90/90 cons=6 talent=9,9,9 +params=[hexerei=0];");
    let all = "fischl attack; klee skill, burst, attack:3, charge; wait(700);";
    let (rite, one) = (run(KLEE, 0, all), run(&lonely, 0, all));
    let (free, charge) = (hits(&rite, "Boom-Boom Strike"), hits(&rite, "Charge"));
    assert!(free.len() == 1 && charge.len() == 1 && hits(&one, "Boom-Boom Strike").is_empty());
    near(free[0].1, charge[0].1);
    near(charge[0].1, hits(&one, "Charge")[0].1 * 1.5);
    // twice the bonus when she stays, and at once when she leaves
    let end = |rotation| hits(&run(KLEE, 4, rotation), "Sparkly Explosion (C4)");
    let (stays, leaves) = (end("fischl attack; klee burst; wait(800);"), end("fischl attack; klee burst; fischl attack; wait(800);"));
    assert!(stays.len() == 1 && leaves.len() == 1 && stays[0].0 > leaves[0].0 + 600 && stays[0].1 > leaves[0].1 * 1.4, "{stays:?} {leaves:?}");
}

/// The third Windborne Sword of the third level ends Armed for Action, with C1 it is the fourth, and the first is free.
#[test]
fn windborne_sword() {
    let rotation = "vesna skill, skill, skill, burst, skill, attack, charge, attack, charge, skill, attack, charge, attack, charge, skill, attack:2; wait(100);";
    let (mut f, c) = alone(VESNA, "vesna", 0, rotation);
    let s = stats(&mut f, c, 30);
    let count = |f: &Fight, abil| hits(f, abil).len();
    let last = "Windborne Sword Lv. 3 Spirit Blade Final Hit";
    assert_eq!((count(&f, "Windborne Sword Lv. 3 Spirit Blade"), count(&f, last)), (12, 3));
    // N1 and the charged attack twice, twice: a pinion for each, and none for the attacks after the mode is over
    assert_eq!((count(&f, "Wind Pinion"), count(&f, "Normal 0"), count(&f, "Normal 1")), (8, 5, 1));
    // one stack of A1 by the first sword's own blades: level 1, level 2, burst and this sword make four
    let atk = s(st::BASE_ATK) * (1.0 + s(st::ATKP)) + s(st::ATK);
    let crit = 1.0 + s(st::CR) * s(st::CD);
    let shred = 1.0 - 0.1;
    near(hits(&f, last)[0].1, 2.6656 * 1.4 * atk * (1.0 + s(st::ANEMOP)) * crit * (190.0 / 390.0) * shred);
    let (mut f, _) = alone(VESNA, "vesna", 1, "vesna skill, skill, skill, skill, attack, charge, attack, charge, skill; wait(100);");
    watch(&mut f, |_| {});
    // two pieces of essence for the first two levels, nothing for the third
    assert!(hits(&f, last)[0].0 < 250 && hits(&f, last).len() == 2);
}

/// A hundred of Joy is six hits, and Will makes the burst up to 2.2 times as strong with C4.
#[test]
fn etched_into_bone_and_soul() {
    let run = |cons, rotation| {
        let (mut f, _) = alone(LOHEN, "lohen", cons, rotation);
        f.sim.chars[0].energy = 60.0;
        watch(&mut f, |_| {});
        f
    };
    let f = run(0, "lohen skill, attack, charge, attack, charge, skill; wait(1500);");
    assert_eq!((hits(&f, "Etched Into Bone and Soul").len(), hits(&f, "Charge Attack (Masterstroke)").len()), (4, 4));
    let (inside, outside) = (run(4, "lohen skill, burst; wait(200);"), run(4, "lohen burst; wait(200);"));
    let burst = |f: &Fight| hits(f, "Manifest Judgment");
    assert_eq!((burst(&inside).len(), burst(&outside).len()), (6, 6));
    near(burst(&inside)[0].1, burst(&outside)[0].1 * 2.2);
}
