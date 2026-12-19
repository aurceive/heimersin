//! Пограничные случаи gcsl против разбора самого gcsim.
//!
//! tests/gcsl/edge.json строит make_edge.py; эталон edge-gcsim.jsonl — `gcsimref parse
//! edge.json` из giplest. После правки набора оба файла пересобираются.

use ananke::gcsl::reference::{Entry, compare, read_refs};

/// Известные расхождения: фрагмент конфига и причина.
const KNOWN: &[(&str, &str)] = &[(
    "let x = (1 + 2;",
    "gcsim принимает незакрытую скобку, подставляя пустое выражение; ananke отвергает",
)];

#[test]
fn edge_cases_match_gcsim() {
    let entries: Vec<Entry> = serde_json::from_str(include_str!("gcsl/edge.json")).unwrap();
    let refs = read_refs(include_str!("gcsl/edge-gcsim.jsonl")).unwrap();
    assert_eq!(entries.len(), refs.len());
    let mut bad = Vec::new();
    for (e, r) in entries.iter().zip(&refs) {
        assert_eq!(e.id, r.id);
        let known = KNOWN.iter().any(|(frag, _)| e.config.contains(frag));
        match (compare(&e.config, r), known) {
            (None, false) => {}
            (Some(_), true) => {}
            (None, true) => bad.push(format!("{}: known difference is gone", e.id)),
            (Some(p), false) => bad.push(format!("{}: {p}", e.id)),
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
