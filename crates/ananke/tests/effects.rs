//! Библиотека эффектов (`data/effects`) сходится с боем ротации user: получатели, сроки, величины,
//! и у каждого модификатора боя есть запись.

#[test]
fn effect_library_matches_the_fight() {
    let cfg = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fight/user.txt");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_effects")).args(["check", cfg]).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{text}");
}
