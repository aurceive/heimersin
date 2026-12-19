//! Сверка с эталоном gcsim: строки `gcsimref parse` и `gcsimref stats` против ananke.

use serde::Deserialize;
use serde_json::Value;

use super::print;

/// Запись базы: id и текст конфига.
#[derive(Deserialize)]
pub struct Entry {
    #[serde(rename = "_id")]
    pub id: String,
    pub config: String,
}

/// Разбор gcsim: ошибка или описание и программа в каноническом виде.
#[derive(Deserialize)]
pub struct Ref {
    pub id: String,
    pub error: Option<String>,
    pub config: Option<Value>,
    pub program: Option<String>,
}

/// Читает выгрузку `gcsimref parse` (по строке JSON на конфиг).
pub fn read_refs(text: &str) -> serde_json::Result<Vec<Ref>> {
    text.lines().map(serde_json::from_str).collect()
}

/// Первое различие двух значений JSON: путь и пара значений.
fn diff(path: &str, a: &Value, b: &Value) -> Option<String> {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => x.keys().chain(y.keys()).find_map(|k| {
            let (va, vb) = (
                x.get(k).unwrap_or(&Value::Null),
                y.get(k).unwrap_or(&Value::Null),
            );
            diff(&format!("{path}.{k}"), va, vb)
        }),
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => x
            .iter()
            .zip(y)
            .enumerate()
            .find_map(|(i, (va, vb))| diff(&format!("{path}[{i}]"), va, vb)),
        _ if a == b => None,
        _ => Some(format!("{path}: ananke {a}, gcsim {b}")),
    }
}

/// Первое различие двух строк с окрестностью.
fn diff_text(a: &str, b: &str) -> String {
    let i = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
    let from = a[..i].char_indices().rev().nth(60).map_or(0, |(j, _)| j);
    let cut = |s: &str| {
        s.get(from..)
            .unwrap_or("")
            .chars()
            .take(160)
            .collect::<String>()
    };
    format!(
        "program differs at byte {i}:\n    ananke {}\n    gcsim  {}",
        cut(a),
        cut(b)
    )
}

/// Сравнивает разбор конфига с эталоном; None — совпадает (в том числе если оба отвергают).
pub fn compare(src: &str, r: &Ref) -> Option<String> {
    match (super::parse(src), &r.error) {
        (Err(_), Some(_)) => None,
        (Err(err), None) => Some(format!("ananke fails: {err}")),
        (Ok(_), Some(err)) => Some(format!("gcsim fails: {err}")),
        (Ok((cfg, prog)), None) => {
            let null = Value::Null;
            if let Some(d) = diff(
                "config",
                &print::config(&cfg),
                r.config.as_ref().unwrap_or(&null),
            ) {
                return Some(d);
            }
            let p = print::sexpr(&prog);
            let want = r.program.as_deref().unwrap_or("");
            (p != want).then(|| diff_text(&p, want))
        }
    }
}

/// Базовые статы по gcsim: ошибка настройки или статы каждого персонажа.
#[derive(Deserialize)]
pub struct StatsRef {
    pub id: String,
    pub error: Option<String>,
    /// Случайные сабстаты: статы зависят от зерна, не сравниваются.
    #[serde(default)]
    pub random: bool,
    pub chars: Option<Value>,
}

/// Читает выгрузку `gcsimref stats`.
pub fn read_stats_refs(text: &str) -> serde_json::Result<Vec<StatsRef>> {
    text.lines().map(serde_json::from_str).collect()
}

/// Базовые статы ananke в виде эталона.
pub fn stats_json(cfg: &super::config::Config) -> Result<Value, String> {
    let mut chars = Vec::new();
    for c in &cfg.characters {
        let b = crate::stats::base(c)?;
        let st: serde_json::Map<String, Value> = b
            .stats
            .iter()
            .enumerate()
            .filter(|(_, v)| **v != 0.0)
            .map(|(i, v)| {
                (
                    crate::stats::FullStat(i as u8).name().to_string(),
                    Value::String(super::names::hex(*v)),
                )
            })
            .collect();
        chars.push(serde_json::json!({"key": c.key, "ascension": b.ascension, "base_stats": st}));
    }
    Ok(Value::Array(chars))
}

/// Сравнивает базовые статы с эталоном; None — совпадают (или оба отвергают, или случайные сабстаты).
pub fn compare_stats(src: &str, r: &StatsRef) -> Option<String> {
    if r.random {
        return None;
    }
    let ours = super::parse(src)
        .map_err(|e| e.to_string())
        .and_then(|(cfg, _)| match cfg.errors.first() {
            Some(e) => Err(e.clone()),
            None => stats_json(&cfg),
        });
    match (ours, &r.error) {
        (Err(_), Some(_)) => None,
        (Err(err), None) => Some(format!("ananke fails: {err}")),
        (Ok(_), Some(err)) => Some(format!("gcsim fails: {err}")),
        (Ok(v), None) => diff("chars", &v, r.chars.as_ref().unwrap_or(&Value::Null)),
    }
}
