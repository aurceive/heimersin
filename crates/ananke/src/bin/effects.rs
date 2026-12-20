//! Библиотека эффектов против боя.
//!
//! `effects observe config.txt` — какие модификаторы появились в бою ротации из конфига: у кого,
//! с каким сроком, как обновлялись, какие величины дали ударам.
//!
//! `effects check config.txt [каталог]` — сверка записей `data/effects` (по умолчанию) с боем:
//! кому достался эффект, срок, величины; и модификаторы боя без записи.

use std::collections::{BTreeMap, BTreeSet};

use ananke::effects::{Effect, load_dir};
use ananke::sim::mods::Kind;
use ananke::sim::run::Step;

/// Что видно в бою о модификаторе одного держателя.
#[derive(Default, Debug)]
struct Seen {
    kind: &'static str,
    /// Сроки, с которыми модификатор ставили (поле `dur`).
    durs: BTreeSet<i32>,
    /// Сколько раз ставили, сколько раз — пока прежний ещё действовал, сколько продлевали.
    sets: usize,
    resets: usize,
    extends: usize,
    first: i32,
    /// Величины по статам (из бухгалтерии урона), без повторов.
    values: BTreeMap<String, BTreeSet<String>>,
}

fn kind_name(k: &Kind) -> &'static str {
    match k {
        Kind::Status => "status",
        Kind::Stat { .. } => "stat",
        Kind::Attack(_) => "attack",
        Kind::Cooldown(_) => "cooldown",
        Kind::DamageReduction(_) => "damage-reduction",
        Kind::HealBonus(_) => "heal-bonus",
        Kind::ReactBonus(_) => "react-bonus",
        Kind::Resist { .. } => "resist",
        Kind::Def { .. } => "def",
    }
}

fn observe(path: &str) -> BTreeMap<(String, String), Seen> {
    let src = std::fs::read_to_string(path).expect("read config");
    let mut f = ananke::sim::trace::new_fight(&src, true).expect("fight");
    f.sim.attach_ledger();
    let mut seen: BTreeMap<(String, String), Seen> = BTreeMap::new();
    let mut last: BTreeMap<(String, String), i32> = BTreeMap::new();
    loop {
        let s = f.to_boundary().expect("fight");
        let now = f.sim.f;
        let mut holders: Vec<(String, &Vec<ananke::sim::mods::Mod>)> =
            f.sim.chars.iter().map(|c| (c.key.clone(), &c.mods)).collect();
        for e in f.sim.combat.enemies.iter() {
            holders.push(("enemy".into(), &e.mods));
        }
        for (h, mods) in holders {
            for m in mods.iter().filter(|m| m.active(now)) {
                let k = (m.key.clone(), h.clone());
                let e = m.expiry();
                let x = seen.entry(k.clone()).or_insert_with(|| Seen { first: now, ..Default::default() });
                x.kind = kind_name(&m.kind);
                match last.get(&k) {
                    Some(&old) if old == e => {}
                    Some(&old) if old > now && e > old && m.dur > 0 && e - now < m.dur => {
                        // срок дальше прежнего, но короче нового: продление (хитлаг)
                        x.extends += 1;
                    }
                    Some(&old) => {
                        x.sets += 1;
                        x.durs.insert(m.dur);
                        if old == -1 || old > now {
                            x.resets += 1;
                        }
                    }
                    None => {
                        x.sets += 1;
                        x.durs.insert(m.dur);
                    }
                }
                last.insert(k, e);
            }
        }
        if s == Step::End {
            break;
        }
        f.frame().expect("frame");
    }
    for l in &f.sim.trace.as_ref().unwrap().lines {
        if !l.contains("\"ev\":\"hit\"") {
            continue;
        }
        let v: serde_json::Value = serde_json::from_str(l).unwrap();
        let c = v["char"].as_str().unwrap().to_string();
        if let Some(parts) = v["parts"].as_object() {
            for (k, p) in parts {
                let x = seen.entry((k.clone(), c.clone())).or_default();
                for (stat, val) in p.as_object().unwrap() {
                    x.values.entry(stat.clone()).or_default().insert(format!("{:.6}", val.as_f64().unwrap()));
                }
            }
        }
    }
    seen
}

fn main() {
    ananke::init_threads();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args.first().map(|s| s.as_str()).unwrap_or("");
    let cfg = args.get(1).expect("config");
    let seen = observe(cfg);
    let chars: BTreeSet<String> = seen.keys().map(|k| k.1.clone()).filter(|h| h != "enemy").collect();
    match mode {
        "observe" => {
            println!("ключ | держатель | вид | срок при постановке | поставлен / поверх действующего / продлён | первый кадр | величины");
            for ((k, h), x) in &seen {
                let vals: Vec<String> = x.values.iter().map(|(s, v)| format!("{s}={}", v.iter().cloned().collect::<Vec<_>>().join("|"))).collect();
                println!("{k} | {h} | {} | {:?} | {} / {} / {} | {} | {}", x.kind, x.durs, x.sets, x.resets, x.extends, x.first, vals.join(" "));
            }
        }
        "check" => {
            let dir = args.get(2).cloned().unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/data/effects").to_string());
            let lib = load_dir(std::path::Path::new(&dir)).expect("library");
            let mut bad = 0;
            let mut unseen = Vec::new();
            let mut covered: BTreeSet<String> = BTreeSet::new();
            // записи с одним ключом (сет у двух носителей) сверяются вместе
            let mut by_id: BTreeMap<&str, Vec<&Effect>> = BTreeMap::new();
            for e in &lib.effect {
                covered.insert(e.id.clone());
                if !e.id.starts_with('~') {
                    by_id.entry(e.id.as_str()).or_default().push(e);
                }
            }
            for (id, es) in &by_id {
                match check(es, &seen, &chars) {
                    None => unseen.push(*id),
                    Some(v) => {
                        for m in v {
                            println!("{id}: {m}");
                            bad += 1;
                        }
                    }
                }
            }
            if !unseen.is_empty() {
                println!("в этом бою не встретились (не ошибка): {}", unseen.join(", "));
            }
            let mut missing: BTreeSet<&str> = BTreeSet::new();
            for ((k, _), x) in &seen {
                if !covered.contains(k) && x.kind != "status" {
                    missing.insert(k);
                }
            }
            for k in &missing {
                println!("{k}: модификатор боя без записи");
            }
            println!(
                "эффектов {}, исключающих выборов {}, ролей {}; расхождений {bad}, без записи {}, не встретились {}",
                lib.effect.len(),
                lib.exclusive.len(),
                lib.role.len(),
                missing.len(),
                unseen.len()
            );
            if bad + missing.len() > 0 {
                std::process::exit(1);
            }
        }
        _ => panic!("usage: effects observe|check config.txt [dir]"),
    }
}

/// Расхождения записей одного ключа с боем; `None` — эффекта в бою не было.
fn check(es: &[&Effect], seen: &BTreeMap<(String, String), Seen>, chars: &BTreeSet<String>) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let id = &es[0].id;
    let holders: BTreeSet<String> = seen.iter().filter(|(k, x)| &k.0 == id && x.sets > 0).map(|(k, _)| k.1.clone()).collect();
    if holders.is_empty() {
        return None;
    }
    let mut want: Option<BTreeSet<String>> = Some(BTreeSet::new());
    for e in es {
        let owner = e.owner.clone().unwrap_or_else(|| e.source.split(':').nth(1).unwrap_or("").to_string());
        let w: Option<BTreeSet<String>> = match e.target.as_str() {
            "owner" => Some([owner.clone()].into()),
            "team" => Some(chars.clone()),
            "others" => Some(chars.iter().filter(|c| **c != owner).cloned().collect()),
            "enemy" => Some(["enemy".to_string()].into()),
            _ => None,
        };
        want = match (want, w) {
            (Some(a), Some(b)) => Some(a.union(&b).cloned().collect()),
            _ => None,
        };
    }
    if let Some(w) = want
        && w != holders
    {
        out.push(format!("достался {holders:?}, по записи {w:?}"));
    }
    let e = es[0];
    for h in &holders {
        let x = &seen[&(id.clone(), h.clone())];
        if x.durs.iter().any(|&d| d != e.duration) {
            out.push(format!("у {h} срок {:?}, по записи {}", x.durs, e.duration));
        }
        if !e.hitlag && x.extends > 0 {
            out.push(format!("у {h} продлевался {} раз, а по записи хитлага нет", x.extends));
        }
        for (stat, v) in &e.give {
            let Some(want) = v.as_float().or(v.as_integer().map(|i| i as f64)) else { continue };
            let Some(got) = x.values.get(stat) else { continue };
            for g in got {
                let g: f64 = g.parse().unwrap();
                if (g - want).abs() > 1e-6 * want.abs().max(1.0) {
                    out.push(format!("у {h} {stat} = {g}, по записи {want}"));
                }
            }
        }
    }
    Some(out)
}
