//! Базовые статы всех персонажей и оружия gcsim на разных уровнях против самого gcsim.
//!
//! tests/stats/all.json строит make_all.py; эталон all-gcsim.jsonl — `gcsimref stats all.json`
//! из giplest. После обновления данных оба файла пересобираются.

use ananke::gcsl::reference::{Entry, compare_stats, read_stats_refs};

#[test]
fn base_stats_match_gcsim() {
    let entries: Vec<Entry> = serde_json::from_str(include_str!("stats/all.json")).unwrap();
    let refs = read_stats_refs(include_str!("stats/all-gcsim.jsonl")).unwrap();
    assert_eq!(entries.len(), refs.len());
    let bad: Vec<String> = entries
        .iter()
        .zip(&refs)
        .filter_map(|(e, r)| {
            assert_eq!(e.id, r.id);
            compare_stats(&e.config, r).map(|p| format!("{}: {p}", e.id))
        })
        .collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
