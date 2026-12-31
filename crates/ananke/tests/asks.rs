//! The reference on the site tells what a condition can ask about each character (`crates/app/ui/asks.js`). Here the engine is asked every line of it.

use std::path::Path;

use ananke::sim::kits;
use ananke::sim::trace::new_fight;
use ananke::sim::types::WeaponClass;

/// The lines of the reference: a character and what is written after the name.
fn lines() -> Vec<(String, Vec<String>)> {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../app/ui/asks.js")).unwrap();
    let whats = |l: &str| l.split("['").skip(1).map(|x| x.split('\'').next().unwrap().to_string()).collect::<Vec<_>>();
    let nightsoul = whats(text.lines().find(|l| l.starts_with("const NIGHTSOUL")).unwrap());
    let mut out = vec![];
    for l in text.lines() {
        let Some((who, rest)) = l.strip_prefix("  ").and_then(|l| l.split_once(": [")) else { continue };
        let mut v = whats(rest);
        if rest.contains("...NIGHTSOUL") {
            v.extend(nightsoul.clone());
        }
        out.push((who.to_string(), v));
    }
    out
}

/// Plays a fight of one character, with all constellations if the kit has them; what the engine has to say against it.
fn play(who: &str, program: &str) -> Result<(), String> {
    match fight(who, 6, program) {
        Err(e) if e.starts_with("setup:") => fight(who, 0, program),
        r => r,
    }
}
fn fight(who: &str, cons: u8, program: &str) -> Result<(), String> {
    let weapon = match kits::weapon_class(who).unwrap_or_else(|| panic!("{who} is not a character")) {
        WeaponClass::Sword => "favoniussword",
        WeaponClass::Claymore => "favoniusgreatsword",
        WeaponClass::Spear => "favoniuslance",
        WeaponClass::Bow => "favoniuswarbow",
        WeaponClass::Catalyst => "favoniuscodex",
    };
    let src = format!("{who} char lvl=90/90 cons={cons} talent=9,9,9; {who} add weapon=\"{weapon}\" refine=5 lvl=90/90; options swap_delay=12 iteration=1; target lvl=100 resist=0.1 radius=2 pos=0,2.4 hp=99999999999; active {who}; {program}");
    let mut f = new_fight(&src, false)?;
    while f.to_boundary()? == ananke::sim::run::Step::Frame {
        f.frame()?;
    }
    Ok(())
}

#[test]
fn the_engine_answers_every_line_of_the_reference() {
    let all = lines();
    assert!(all.len() > 90 && all.iter().any(|x| x.0 == "nefer" && x.1.iter().any(|w| w == "status.nefer-seeds")));
    let mut wrong = vec![];
    for (who, whats) in &all {
        for what in whats {
            let name = what.trim_end_matches(['?', '~']);
            let ask = match name.strip_prefix("field.") {
                Some(key) => format!(".status.{key}"),
                None => format!(".{who}.{}", name.replace("each.", "status.")),
            };
            // before the skill and after it
            if let Err(e) = play(who, &format!("if {ask} > 0 {{ wait(1); }} {who} skill; if {ask} > 0 {{ wait(1); }}")) {
                wrong.push(format!("{who} {what}: {e}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Some lines, seen in a fight: the time left and the number are really there after the skill.
#[test]
fn a_status_of_the_reference_is_there_after_the_cast() {
    for (who, cast, ask) in [("faruzan", "skill", ".faruzan.status.faruzan-e"), ("bennett", "burst", ".status.bennettburst"), ("diluc", "burst", ".diluc.status.diluc-q"), ("lohen", "skill", ".lohen.status.lohen-masterstroke")] {
        // a condition that is true asks for a field that does not exist
        let told = play(who, &format!("{who} {cast}; wait(60); if {ask} > 60 {{ if .{who}.nothing > 0 {{ wait(1); }} }}"));
        assert!(told.is_err(), "{ask} is not there");
    }
}
