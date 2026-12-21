//! Счёт ротаций (docs/rotation.md): число, границы и конец боя.

use ananke::sim::Flags;
use ananke::sim::data::{Canon, Words};
use ananke::sim::eval::Fight;
use ananke::sim::trace::new_fight_with;

fn fight(limit: u32) -> Fight {
    let flags = Flags { mean_crit: true, expected_hit_energy: true, ..Default::default() };
    let mut f = new_fight_with(include_str!("fight/user.txt"), false, flags).unwrap();
    f.sim.rotations.limit = limit;
    f
}

/// Ротация конфига: открытие, круг и пять кругов цикла — по автору шесть ротаций.
#[test]
fn author_count_of_the_config_rotation() {
    let mut f = fight(0);
    f.run().unwrap();
    assert_eq!(f.sim.rotation_count(), 6);
    // шестая закрыта концом боя, а не сменой
    assert_eq!(f.sim.rotations.closed.len(), 5);
}

/// Бой в `n` ротаций — начало того же боя до смены, открывшей бы следующую ротацию.
#[test]
fn limit_ends_the_fight_with_the_rotation() {
    let mut whole = fight(0);
    whole.run().unwrap();
    for n in 1..=6 {
        let mut f = fight(n);
        f.run().unwrap();
        assert_eq!(f.sim.rotation_count(), n);
        assert_eq!(f.sim.rotations.closed, whole.sim.rotations.closed[..n as usize - 1]);
        match whole.sim.rotations.closed.get(n as usize - 1) {
            // смена занимает кадры, поэтому бой кончается чуть раньше границы
            Some(&end) => assert!(f.sim.f <= end && end - f.sim.f < 60, "{n}: {} и {end}", f.sim.f),
            None => assert_eq!((f.sim.f, f.sim.combat.total_damage), (whole.sim.f, whole.sim.combat.total_damage)),
        }
    }
}

/// Счёт входит в вид боя, только когда от него зависит конец.
#[test]
fn count_is_in_the_canonical_view_only_with_a_limit() {
    let view = |limit: u32, seen: usize| {
        let mut f = fight(limit);
        for _ in 0..seen {
            f.to_boundary().unwrap();
            f.frame().unwrap();
        }
        let mut w = Words::default();
        f.sim.rotations.canon(&mut w);
        w.hash64()
    };
    assert_eq!(view(0, 0), view(0, 400));
    assert_ne!(view(6, 0), view(6, 400));
}
