//! Ошибки программ ротации: текст ошибки и длина следа до неё — как у исходного интерпретатора
//! обходом дерева (он сверен с gcsim на tests/fight/lang.txt). Случаи — tests/lang/cases.txt,
//! по строке на программу; ожидания — tests/lang/expect.txt.

use ananke::sim::trace::fight_config;

fn header() -> String {
    let lang = include_str!("fight/lang.txt");
    let end = lang.find("energy every").unwrap();
    let end = end + lang[end..].find('\n').unwrap() + 1;
    format!("{}\nactive yae;\n", &lang[..end])
}

fn outcome(src: &str) -> String {
    let (lines, res) = fight_config(&format!("{}{src}\n", header()), true);
    format!("{} {}", lines.len(), match res {
        Ok(()) => "ok".to_string(),
        Err(e) => e,
    })
}

#[test]
fn program_errors() {
    let cases: Vec<&str> = include_str!("lang/cases.txt").lines().filter(|l| !l.is_empty()).collect();
    let got: Vec<String> = cases.iter().map(|c| outcome(c)).collect();
    if std::env::var("LANG_EXPECT_WRITE").is_ok() {
        std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/lang/expect.txt"), got.join("\n") + "\n").unwrap();
        return;
    }
    let want: Vec<&str> = include_str!("lang/expect.txt").lines().collect();
    for (i, c) in cases.iter().enumerate() {
        assert_eq!(got[i], want[i], "case {}: {c}", i + 1);
    }
}
