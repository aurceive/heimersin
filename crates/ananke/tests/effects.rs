//! Библиотека эффектов (`data/effects`) сходится с боем ротации user: получатели, сроки, величины,
//! и у каждого модификатора боя есть запись.

#[test]
fn effect_library_matches_the_fight() {
    let cfg = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fight/user.txt");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_effects")).args(["check", cfg]).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{text}");
}

fn lib() -> ananke::effects::File {
    ananke::effects::load_dir(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/data/effects"))).unwrap()
}

fn squad(v: &[(&str, &str)]) -> Vec<(String, String)> {
    v.iter().map(|(c, e)| (c.to_string(), e.to_string())).collect()
}

#[test]
fn field_needs_converter_electro_and_cryo() {
    use ananke::effects::resolve;
    let lib = lib();
    // Яэ и Даника: электро и преобразователь есть, крио нет — ни сверхпроводимости, ни поля
    let sq = resolve(&lib, &squad(&[("yaemiko", "electro"), ("danica", "electro")]));
    assert!(!sq.caps.contains("field:polestar"));
    assert!(sq.unavailable.iter().any(|(id, miss)| id == "~polestar-field-open" && miss == &["reaction:superconduct"]));
    assert!(sq.unavailable.iter().any(|(id, _)| id == "danica-burst-buff"));
    // Яэ и Одетта: электро вне поля, крио вне поля, преобразователь у Одетты — поле есть
    let sq = resolve(&lib, &squad(&[("yaemiko", "electro"), ("odette", "cryo")]));
    assert!(sq.caps.contains("field:polestar"));
    assert!(sq.caps.contains("apply:electro:offfield") && sq.caps.contains("apply:cryo:offfield"));
    assert!(sq.available.iter().any(|id| id == "furnace-4pc-react"));
    // без преобразователя сверхпроводимость остаётся обычной
    let mut lib = lib;
    lib.capability.clear();
    let sq = resolve(&lib, &squad(&[("yaemiko", "electro"), ("odette", "cryo")]));
    assert!(sq.caps.contains("reaction:superconduct"));
    assert!(!sq.caps.contains("field:polestar"));
    assert!(sq.unavailable.iter().any(|(id, miss)| id == "~polestar-field-open" && miss == &["enable:stellar_conduct"]));
}
