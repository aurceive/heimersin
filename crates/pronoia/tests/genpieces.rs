//! Генератор кусочков на отряде user сам находит кусочки поддержки, которые раньше писались
//! руками: три навыка Яэ, два навыка Одетты (повтор), взрыв Даники.

#[test]
fn generator_finds_support_pieces() {
    let cfg = concat!(env!("CARGO_MANIFEST_DIR"), "/../ananke/tests/fight/user.txt");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_genpieces")).args([cfg, "-depth", "3", "-keep", "100"]).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{text}");
    let progs: Vec<&str> = text.lines().filter_map(|l| l.trim().split_once(": ").map(|x| x.1)).collect();
    for want in ["yaemiko skill, skill, skill", "odette skill, skill", "danica burst", "danica skill, burst"] {
        assert!(progs.contains(&want), "no `{want}` among generated pieces:\n{text}");
    }
}
