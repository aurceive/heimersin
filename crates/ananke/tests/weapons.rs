//! Every weapon is taken into a fight by a character of its class: none of them may stop it.

use ananke::sim::equip::{WEAPONS, weapon_class};
use ananke::sim::trace::trace_config_rand;
use ananke::sim::types::WeaponClass;

fn fight(weapon: &str) -> String {
    let character = match weapon_class(weapon).expect("a class") {
        WeaponClass::Bow => "fischl",
        WeaponClass::Catalyst => "nahida",
        WeaponClass::Claymore => "mavuika",
        WeaponClass::Spear => "xiangling",
        WeaponClass::Sword => "xingqiu",
    };
    // only bows aim
    let attack = if character == "fischl" { "aim" } else { "charge" };
    format!(
        "{character} char lvl=90/90 cons=6 talent=9,9,9;\n{character} add weapon=\"{weapon}\" refine=3 lvl=90/90;\n\
         bennett char lvl=90/90 cons=6 talent=9,9,9;\nbennett add weapon=\"dullblade\" refine=1 lvl=90/90;\n\
         options swap_delay=12 iteration=1;\ntarget lvl=100 resist=0.1 pos=0,2;\nactive {character};\n\
         {character} skill, attack:4, {attack}, burst, attack:4, dash, attack:4;\nbennett skill, burst, attack:3;\n\
         {character} attack:4, skill, attack:4, burst;\nwait(900);\n{character} skill, attack:4, {attack}, attack:4;\n"
    )
}

#[test]
fn every_weapon_fights() {
    let failed: Vec<String> = WEAPONS
        .iter()
        .filter_map(|&w| {
            let cfg = fight(w);
            // random procs at both ends of the roll
            [0.0, 0.5, 0.999].iter().find_map(|&roll| trace_config_rand(&cfg, roll).1.err().map(|e| format!("{w}: {e}")))
        })
        .collect();
    assert!(failed.is_empty(), "{failed:#?}");
}
