//! Ротация из кусочков: сборка, повторяющая программу конфига, даёт тот же бой.

use std::sync::Arc;

use ananke::sim::Flags;
use ananke::sim::pieces::{Cycle, Pieces, Plan};
use ananke::sim::trace::new_fight_with;

const PIECES: &str = "
danica-skill-far: set_player_pos(0, -10); danica skill; set_player_pos(0, 0)
yae-3: yae skill:3
odette-2: odette skill:2
danica-burst: danica burst
honor-3: tsaritsa skill[hold=1], attack:3, burst, attack:5, dash, attack:5, dash, attack:3, skill[unseal=4], attack:3, skill[unseal=3], attack:3, skill[unseal=2], attack:3
honor-1: tsaritsa skill[hold=1], attack:3, burst, attack:5, dash, attack:5, dash, attack:3, skill[unseal=4], attack:3, skill[unseal=3], attack:3, skill[unseal=2], attack:1
t-attack: tsaritsa attack:5, dash
";

#[test]
fn pieces_repeat_the_config_rotation() {
    let cfg = include_str!("fight/user.txt");
    let flags = Flags { mean_crit: true, expected_hit_energy: true, ..Default::default() };
    let mut base = new_fight_with(cfg, false, flags).unwrap();
    base.sim.duration = 100.0;
    base.sim.flags.damage_mode = false;
    let mut program = base.clone();
    program.run().unwrap();
    let lib = Arc::new(Pieces::parse(&base.sim, PIECES, 6000).unwrap());
    let id = |n: &str| lib.list.iter().position(|p| p.name == n).unwrap() as u16;
    // открытие конфига, потом его цикл (взрыв Даники — если готов: невозможный кусочек пропускается)
    let cycle = Cycle {
        opener: ["danica-skill-far", "yae-3", "odette-2", "danica-burst", "honor-3"].map(id).to_vec(),
        order: ["yae-3", "odette-2", "danica-burst", "honor-1"].map(id).to_vec(),
        filler: id("t-attack"),
    };
    let mut f = base.clone();
    f.plan = Some(Plan::cycle(lib.clone(), cycle));
    f.run().unwrap();
    let (a, b) = (program.sim.combat.total_damage, f.sim.combat.total_damage);
    assert!((a - b).abs() <= 1e-9 * a, "program {a}, pieces {b}");
}
