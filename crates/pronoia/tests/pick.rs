//! Picking from an inventory: made-up artifacts, compared with trying every five.

use std::collections::BTreeMap;

use pronoia::gear;
use pronoia::kqms::{CIRCLET, GOBLET, SANDS, SUBS, main_value};
use pronoia::search::measure::{Measure, SEARCH_SEED};
use pronoia::search::pick::{Found, Item, pick};

/// `n` artifacts for every slot, every second one of `set`.
fn inventory(n: usize, set: &str, seed: u64) -> Vec<Item> {
    let mut x = seed;
    let mut next = |n: usize| {
        x = ananke::sim::data::mix(x.wrapping_add(0x9E37_79B9_7F4A_7C15));
        (x % n as u64) as usize
    };
    let mut out = vec![];
    for slot in 0..5 {
        for i in 0..n {
            let main = match slot {
                0 => "hp",
                1 => "atk",
                2 => SANDS[next(SANDS.len())],
                3 => GOBLET[next(GOBLET.len())],
                _ => CIRCLET[next(CIRCLET.len())],
            };
            let mut stats = BTreeMap::from([(main.to_string(), [4780.0, 311.0].get(slot).copied().unwrap_or_else(|| main_value(main)))]);
            let mut left = 8;
            while left > 0 {
                let (k, v) = SUBS[next(10)];
                if k != main {
                    *stats.entry(k.into()).or_default() += v;
                    left -= 1;
                }
            }
            out.push(Item { slot, set: if i % 2 == 0 { set.into() } else { format!("other{i}") }, stats });
        }
    }
    out
}

fn played(m: &Measure, src: &str, who: &str, items: &[Item], five: &[usize]) -> f64 {
    let mut own: BTreeMap<&str, f64> = BTreeMap::new();
    for (k, v) in five.iter().flat_map(|i| &items[*i].stats) {
        *own.entry(k).or_default() += v;
    }
    let line = format!("{who} add stats{};", own.iter().map(|(k, v)| format!(" {k}={v}")).collect::<String>());
    let (mut out, mut first) = (vec![], true);
    for l in src.lines() {
        if !l.starts_with(&format!("{who} add stats")) {
            out.push(l.to_string());
        } else if std::mem::take(&mut first) {
            out.push(line.clone());
        }
    }
    m.fight(&(out.join("\n") + "\n")).map_or(f64::NEG_INFINITY, |f| m.score(f))
}

#[test]
fn nothing_better_among_all_fives() {
    for (team, who, set) in [("flins", "flins", "nightoftheskysunveiling"), ("varka", "varka", "adaycarvedfromrisingwinds"), ("mizuki", "yumemizukimizuki", "viridescentvenerer"), ("user", "danica", "tenacityofthemillelith"), ("user", "tsaritsa", "disenchantmentindeepshadow"), ("loops", "mitya", "disenchantmentindeepshadow"), ("loops", "anastasya", "tenacityofthemillelith"), ("loops", "odette", "heartofthefurnace")] {
        let path = match team {
            "loops" => concat!(env!("CARGO_MANIFEST_DIR"), "/tests/mizuki-loops.txt").to_string(),
            _ => format!("{}/../../rotations/{team}/best.txt", env!("CARGO_MANIFEST_DIR")),
        };
        let src = gear::with_set(&std::fs::read_to_string(path).unwrap(), who, set).unwrap();
        let m = Measure::new(14400, 6).energy(480, 720, 4, SEARCH_SEED);
        let items = inventory(4, set, 7);
        let Found { dps: v, five, .. } = pick(&m, &src, who, &[(set.into(), 4)], &items, None, 24).unwrap().unwrap();
        let five: Vec<usize> = five.into_iter().flatten().collect();
        assert!(five.iter().filter(|i| items[**i].set == set).count() >= 4);
        assert!((played(&m, &src, who, &items, &five) / v - 1.0).abs() < 1e-9, "{team}: the answer differs from the fight");
        let mut best = 0.0f64;
        let mut n = 0;
        for k in 0..4usize.pow(5) {
            let f: Vec<usize> = (0..5).map(|s| s * 4 + k / 4usize.pow(s as u32) % 4).collect();
            if f.iter().filter(|i| items[**i].set == set).count() >= 4 {
                best = best.max(played(&m, &src, who, &items, &f));
                n += 1;
            }
        }
        println!("{team}: {n} fives, best {best:.0}, picked {v:.0}");
        assert!(v >= best * (1.0 - 1e-9), "{team}: {v} < {best}");
    }
}

#[test]
fn a_set_the_inventory_lacks() {
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../rotations/flins/best.txt")).unwrap();
    let m = Measure::new(14400, 6).energy(480, 720, 2, SEARCH_SEED);
    assert!(pick(&m, &src, "flins", &[("noblesseoblige".into(), 4)], &inventory(3, "x", 1), None, 4).unwrap().is_none());
    assert!(pick(&m, &src, "nobody", &[], &[], None, 4).is_err());
}

/// A big inventory: starting again from the answer, with more fights allowed, finds hardly anything better.
#[test]
fn a_big_inventory() {
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../rotations/flins/best.txt")).unwrap();
    let m = Measure::new(14400, 6).energy(480, 720, 12, SEARCH_SEED);
    let set = "nightoftheskysunveiling";
    let items = inventory(200, set, 3);
    let t = std::time::Instant::now();
    let Found { dps: v, five, .. } = pick(&m, &src, "flins", &[(set.into(), 4)], &items, None, 24).unwrap().unwrap();
    println!("{v:.0} in {:?}", t.elapsed());
    let Found { dps: again, .. } = pick(&m, &src, "flins", &[(set.into(), 4)], &items, Some(five), 60).unwrap().unwrap();
    assert!(again >= v && again < v * 1.002, "{again} {v}");
}

/// The answer comes with builds of other amounts of energy, and starting from a build tells what that build gives.
#[test]
fn other_amounts_of_energy() {
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/mizuki-loops.txt")).unwrap();
    let m = Measure::new(14400, 6).energy(480, 720, 4, SEARCH_SEED);
    let set = "disenchantmentindeepshadow";
    let items = inventory(30, set, 5);
    let a = pick(&m, &src, "mitya", &[(set.into(), 4)], &items, None, 24).unwrap().unwrap();
    assert!(a.was.is_none() && !a.other.is_empty());
    let er = |f: &[Option<usize>]| f.iter().flatten().filter_map(|i| items[*i].stats.get("er")).sum::<f64>();
    assert!(a.other.iter().all(|f| (er(f) - er(&a.five)).abs() > 0.05));
    let start = a.other[0];
    let b = pick(&m, &src, "mitya", &[(set.into(), 4)], &items, Some(start), 24).unwrap().unwrap();
    let five: Vec<usize> = start.into_iter().flatten().collect();
    assert!((b.was.unwrap() / played(&m, &src, "mitya", &items, &five) - 1.0).abs() < 1e-9 && b.dps >= b.was.unwrap());
}
