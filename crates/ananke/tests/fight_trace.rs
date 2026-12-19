//! Бои отряда пользователя (Анастасия, Яэ, Даника, Одетта) против gcsim: след событий
//! (действия, удары с уроном, энергия, частицы, ауры, реакции, смены) должен совпасть побайтно.
//!
//! Конфиги — tests/fight/*.txt, эталоны `*-gcsim.jsonl` строит tests/fight/make.sh.

use ananke::sim::trace::trace_config;

fn check(name: &str, cfg: &str, reference: &str) {
    let (lines, res) = trace_config(cfg);
    let want: Vec<&str> = reference.lines().filter(|l| !l.is_empty()).collect();
    if let Some(i) = (0..want.len().max(lines.len())).find(|&i| want.get(i).copied() != lines.get(i).map(|s| s.as_str())) {
        panic!(
            "{name}: line {} differs (gcsim {} lines, ananke {}, result {res:?})\n  gcsim:  {}\n  ananke: {}",
            i + 1,
            want.len(),
            lines.len(),
            want.get(i).unwrap_or(&"<none>"),
            lines.get(i).map(|s| s.as_str()).unwrap_or("<none>"),
        );
    }
    assert!(res.is_ok(), "{name}: {res:?}");
}

#[test]
fn user_rotation() {
    check("user", include_str!("fight/user.txt"), include_str!("fight/user-gcsim.jsonl"));
}

#[test]
fn love_blessing_rotation() {
    check("love", include_str!("fight/love.txt"), include_str!("fight/love-gcsim.jsonl"));
}

#[test]
fn honor_blessing_rotation() {
    check("honor", include_str!("fight/honor.txt"), include_str!("fight/honor-gcsim.jsonl"));
}

/// Причуды языка: return внутри цикла, switch с fallthrough и continue, замыкания, рекурсия,
/// пропуск ошибки в post у for, && и || без короткого замыкания, wait и delay.
#[test]
fn language_quirks() {
    check("lang", include_str!("fight/lang.txt"), include_str!("fight/lang-gcsim.jsonl"));
}

/// Сотни окружений и замыканий в цикле с ожиданием на каждом шаге.
#[test]
fn many_environments() {
    check("gc", include_str!("fight/gc.txt"), include_str!("fight/gc-gcsim.jsonl"));
}
