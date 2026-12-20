//! Сверка ananke с эталоном gcsim:
//!
//!     gcsimcheck parse all.json parse.jsonl
//!     gcsimcheck stats all.json stats.jsonl
//!
//! all.json — массив записей с _id и config (выгрузка базы ротаций KQM или свой набор).
//! Эталон делает gcsimref из giplest: `gcsimref parse` — разбор конфигов, `gcsimref stats` —
//! базовые статы персонажей после настройки боя. Код выхода 1 — есть расхождения.

use std::collections::HashMap;
use std::process::exit;

use ananke::gcsl::reference::{Entry, compare, compare_stats, read_refs, read_stats_refs};

fn main() {
    ananke::init_threads();
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 4 || !matches!(args[1].as_str(), "parse" | "stats") {
        eprintln!("usage: gcsimcheck parse|stats all.json reference.jsonl");
        exit(2);
    }
    let entries: Vec<Entry> =
        serde_json::from_str(&std::fs::read_to_string(&args[2]).expect("read entries"))
            .expect("parse entries");
    let text = std::fs::read_to_string(&args[3]).expect("read reference");
    // id → (gcsim отверг, сравнение).
    type Check = Box<dyn Fn(&str) -> Option<String>>;
    let refs: HashMap<String, (bool, Check)> = if args[1] == "parse" {
        read_refs(&text)
            .expect("reference")
            .into_iter()
            .map(|r| {
                let id = r.id.clone();
                let check: Check = Box::new(move |src: &str| compare(src, &r));
                (id, (false, check))
            })
            .collect()
    } else {
        read_stats_refs(&text)
            .expect("reference")
            .into_iter()
            .map(|r| {
                let id = r.id.clone();
                let skipped = r.random;
                let check: Check = Box::new(move |src: &str| compare_stats(src, &r));
                (id, (skipped, check))
            })
            .collect()
    };
    let (mut ok, mut skipped, mut bad) = (0, 0, 0);
    for e in &entries {
        let problem = match refs.get(&e.id) {
            None => Some("no reference".to_string()),
            Some((skip, check)) => {
                skipped += *skip as usize;
                check(&e.config)
            }
        };
        match problem {
            None => ok += 1,
            Some(p) => {
                bad += 1;
                if bad <= 20 {
                    println!("{}: {p}", e.id);
                }
            }
        }
    }
    let skipped = if skipped > 0 {
        format!(" ({skipped} with random substats, not compared)")
    } else {
        String::new()
    };
    println!(
        "{} configs: {ok} match{skipped}, {bad} differ",
        entries.len()
    );
    if bad > 0 {
        exit(1);
    }
}
