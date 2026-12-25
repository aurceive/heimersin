//! Кого и когда покрывают временные бонусы: урон и сроки по двум частям круга — вне поля носителя и на нём.
//!
//! `cover носитель config.txt ... [-undo ключ,ключ] [-energy k]`
//!
//! Среднее по `k` (24) проверочным раскладам, бой в 6 кругов. Для каждого героя — доля урона вне поля
//! носителя и на нём; для каждого временного модификатора — доля времени, когда он действует. С `-undo`
//! названные модификаторы — снижения сопротивления врага, и ещё печатается:
//! - доля урона героя, нанесённая под снижением его стихии;
//! - опыт: снижение отменено только на поле носителя или только вне его — кто сколько теряет.

use std::collections::BTreeMap;

use ananke::sim::eval::Fight;
use pronoia::search::measure::Measure;
use ananke::sim::mods::Kind;
use ananke::sim::run::Step;
use rayon::prelude::*;

/// Вне поля носителя и на нём.
type Parts = [f64; 2];

#[derive(Default)]
struct Cover {
    dps: f64,
    time: Parts,
    damage: BTreeMap<String, Parts>,
    /// Урон под снижением сопротивления своей стихии.
    under: BTreeMap<String, Parts>,
    mods: BTreeMap<String, Parts>,
}

impl Cover {
    fn add(&mut self, o: &Cover, w: f64) {
        self.dps += o.dps * w;
        for i in 0..2 {
            self.time[i] += o.time[i] * w;
        }
        for (to, from) in [(&mut self.damage, &o.damage), (&mut self.under, &o.under), (&mut self.mods, &o.mods)] {
            for (k, x) in from {
                let e = to.entry(k.clone()).or_default();
                for i in 0..2 {
                    e[i] += x[i] * w;
                }
            }
        }
    }
}

/// `part` — на какой части круга отменить `undo`.
fn run(f: &Fight, carry: usize, undo: &[String], part: Option<usize>, limit: i32) -> Cover {
    let mut f = f.clone();
    f.sim.attach_trace();
    let (mut o, mut seen) = (Cover::default(), 0);
    while f.to_boundary().expect("fight") == Step::Frame && f.sim.f < limit {
        let now = f.sim.f;
        let on = (f.sim.active() == carry) as usize;
        let mut keys: Vec<String> = f.sim.chars.iter().flat_map(|c| &c.mods).chain(&f.sim.combat.enemies[0].mods).filter(|m| m.active(now)).map(|m| m.key.to_string()).collect();
        keys.retain(|k| !k.starts_with("undo-"));
        keys.sort();
        keys.dedup();
        o.time[on] += 1.0;
        for k in keys {
            o.mods.entry(k).or_default()[on] += 1.0;
        }
        let shred: Vec<_> = f.sim.combat.enemies[0]
            .mods
            .iter()
            .filter(|m| m.active(now) && undo.iter().any(|u| u == m.key))
            .filter_map(|m| if let Kind::Resist { ele, value } = m.kind { Some((format!("undo-{}", m.key), ele, value)) } else { None })
            .collect();
        if part == Some(on) {
            for (k, ele, value) in &shred {
                f.sim.enemy_add_resist_mod(0, k, 2, false, *ele, -value);
            }
        }
        f.frame().expect("frame");
        let lines = &f.sim.trace.as_ref().expect("trace").lines;
        for l in &lines[seen..] {
            let v: serde_json::Value = serde_json::from_str(l).expect("trace line");
            if v["ev"] != "damage" {
                continue;
            }
            let dmg = f64::from_bits(u64::from_str_radix(v["dmg"].as_str().unwrap_or("0"), 16).expect("dmg"));
            let who = v["char"].as_str().unwrap_or_default().to_string();
            let is = shred.iter().any(|x| Some(x.1.name()) == v["ele"].as_str());
            o.under.entry(who.clone()).or_default()[on] += if is { dmg } else { 0.0 };
            o.damage.entry(who).or_default()[on] += dmg;
        }
        seen = lines.len();
    }
    let (len, dmg) = f.sim.result();
    o.dps = dmg * 60.0 / len.max(1) as f64;
    o
}

fn main() {
    ananke::init_threads();
    let (mut files, mut undo, mut k) = (vec![], vec![], 24u32);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-undo" => undo = args.next().expect("-undo").split(',').map(|x| x.to_string()).collect(),
            "-energy" => k = args.next().and_then(|x| x.parse().ok()).expect("-energy"),
            _ => files.push(a),
        }
    }
    let carry = files.remove(0);
    let limit = 15000;
    let m = Measure::new(limit, 6).check(k);
    for p in files {
        let f = m.fight(&std::fs::read_to_string(&p).expect("read config")).expect("fight");
        let c = f.sim.chars.iter().position(|c| c.key == carry).expect("carry");
        let v = m.roots(&f);
        let mean = |part: Option<usize>| {
            let r: Vec<Cover> = v.par_iter().map(|g| run(g, c, &undo, part, limit)).collect();
            let mut o = Cover::default();
            r.iter().for_each(|x| o.add(x, 1.0 / r.len() as f64));
            o
        };
        let b = mean(None);
        let all: f64 = b.damage.values().flatten().sum();
        println!("{p}: {:.0} DPS, поле носителя {:.0}% времени", b.dps, b.time[1] / (b.time[0] + b.time[1]) * 100.0);
        println!("  урон, % всего: вне поля носителя | на нём");
        let share = |a: f64, b: f64| if b > 0.0 { format!("{:.0}%", a / b * 100.0) } else { "—".to_string() };
        for (who, x) in &b.damage {
            let u = b.under[who];
            let under = if undo.is_empty() { String::new() } else { format!("   под снижением: {} | {}", share(u[0], x[0]), share(u[1], x[1])) };
            println!("    {who:12} {:5.1} | {:5.1}{under}", x[0] / all * 100.0, x[1] / all * 100.0);
        }
        println!("  действует, % времени: вне поля носителя | на нём");
        for (k, x) in &b.mods {
            let r = (x[0] + x[1]) / (b.time[0] + b.time[1]);
            if (0.03..0.985).contains(&r) && !k.contains("icd") {
                println!("    {k:32} {:3.0} | {:3.0}", x[0] / b.time[0] * 100.0, x[1] / b.time[1] * 100.0);
            }
        }
        for (part, name) in [(1, "на поле носителя"), (0, "вне поля носителя")].into_iter().filter(|_| !undo.is_empty()) {
            let r = mean(Some(part));
            let who: Vec<String> = r.damage.iter().map(|(k, x)| format!("{k} {:+.1}%", ((x[0] + x[1]) / b.damage[k].iter().sum::<f64>() - 1.0) * 100.0)).collect();
            println!("  отменить {name}: {:+.1}%; {}", (r.dps / b.dps - 1.0) * 100.0, who.join(", "));
        }
    }
}
