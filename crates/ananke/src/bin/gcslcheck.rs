//! Сверка разбора gcsl с эталоном gcsim:
//!
//!     gcslcheck all.json parse.jsonl
//!
//! all.json — выгрузка базы ротаций KQM (массив записей с _id и config), parse.jsonl — разбор
//! тех же конфигов самим gcsim (`gcsimref parse all.json` из giplest). Для каждой записи
//! сравниваются успех разбора, описание и программа. Код выхода 1 — есть расхождения.

use std::collections::HashMap;
use std::process::exit;

use ananke::gcsl::reference::{Entry, compare, read_refs};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        eprintln!("usage: gcslcheck all.json parse.jsonl");
        exit(2);
    }
    let entries: Vec<Entry> =
        serde_json::from_str(&std::fs::read_to_string(&args[1]).expect("read all.json"))
            .expect("parse all.json");
    let refs: HashMap<String, _> =
        read_refs(&std::fs::read_to_string(&args[2]).expect("read parse.jsonl"))
            .expect("parse.jsonl")
            .into_iter()
            .map(|r| (r.id.clone(), r))
            .collect();
    let (mut ok, mut rejected, mut bad) = (0, 0, 0);
    for e in &entries {
        let problem = match refs.get(&e.id) {
            None => Some("no reference".to_string()),
            Some(r) => {
                rejected += r.error.is_some() as usize;
                compare(&e.config, r)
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
    println!(
        "{} configs: {ok} match, {bad} differ; gcsim rejects {rejected}",
        entries.len()
    );
    if bad > 0 {
        exit(1);
    }
}
