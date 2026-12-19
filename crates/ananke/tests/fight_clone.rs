//! Бой — данные: копия на границе кадра доигрывает бой так же, как оригинал (тот же след, тот же
//! канонический вид в конце), а сборка мусора окружений программы ход боя не меняет.

use ananke::sim::eval::Fight;
use ananke::sim::run::Step;
use ananke::sim::trace::new_fight;

const FIGHTS: [(&str, &str); 5] = [
    ("user", include_str!("fight/user.txt")),
    ("love", include_str!("fight/love.txt")),
    ("honor", include_str!("fight/honor.txt")),
    ("lang", include_str!("fight/lang.txt")),
    ("gc", include_str!("fight/gc.txt")),
];

fn lines(f: &Fight) -> Vec<String> {
    f.sim.trace.as_ref().unwrap().lines.clone()
}

#[test]
fn clone_mid_fight_continues_identically() {
    for (name, cfg) in FIGHTS {
        let start = new_fight(cfg, true).unwrap();
        let mut full = start.clone();
        full.run().unwrap();
        let (want, want_hash) = (lines(&full), full.canon_hash());
        // копии на каждой 97-й границе кадра, оригинал идёт дальше
        let mut a = start.clone();
        let mut copies = Vec::new();
        while a.to_boundary().unwrap() == Step::Frame {
            if a.sim.f % 97 == 0 {
                copies.push(a.clone());
            }
            a.frame().unwrap();
        }
        assert_eq!(lines(&a), want, "{name}: stepped run");
        assert_eq!(a.canon_hash(), want_hash, "{name}: stepped run canon");
        assert!(!copies.is_empty(), "{name}: no copies taken");
        for mut c in copies {
            let at = c.sim.f;
            c.run().unwrap();
            assert_eq!(lines(&c), want, "{name}: copy at frame {at}");
            assert_eq!(c.canon_hash(), want_hash, "{name}: copy at frame {at} canon");
        }
    }
}

#[test]
fn canon_tells_states_apart() {
    let mut f = new_fight(FIGHTS[0].1, false).unwrap();
    let mut seen = std::collections::BTreeSet::new();
    let mut n = 0;
    while f.to_boundary().unwrap() == Step::Frame {
        assert!(seen.insert(f.canon_hash()), "two boundaries share a canon at frame {}", f.sim.f);
        n += 1;
        f.frame().unwrap();
    }
    assert!(n > 1000);
}

#[test]
fn garbage_collection_keeps_the_fight() {
    let mut a = new_fight(FIGHTS[4].1, true).unwrap();
    let mut b = a.clone();
    a.run().unwrap();
    let mut peak = 0;
    while b.to_boundary().unwrap() == Step::Frame {
        b.vm.collect();
        peak = peak.max(b.vm.env_count());
        b.frame().unwrap();
    }
    assert_eq!(lines(&a), lines(&b));
    assert_eq!(a.canon_hash(), b.canon_hash());
    assert!(peak < 50, "live environments after collection: {peak}");
    assert!(a.vm.env_count() < 1000, "environments without forced collection: {}", a.vm.env_count());
}
