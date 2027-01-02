//! An enemy with as much HP as the team deals (`search/hp.rs`).

use ananke::sim::enemy::Hp;
use pronoia::search::hp::{matters, own};
use pronoia::search::journal::{Journal, build};
use pronoia::search::measure::{CHECK_SEED, Measure, Stats};

const DILUC: &str = include_str!("../../../rotations/diluc/best.txt");
const MAVUIKA: &str = include_str!("../../../rotations/mavuika/best.txt");
const ALBEDO: &str = include_str!("../../../rotations/zhongli/best.txt");

fn wolf(src: &str) -> String {
    let new = src.replace("\"serpentspine\" refine=1 lvl=90/90 +params=[stacks=5]", "\"wolfsgravestone\" refine=1 lvl=90/90");
    assert_ne!(new, src);
    new
}

fn measure() -> Measure {
    Measure::new(30000, 6).energy(480, 720, 40, CHECK_SEED)
}

fn plain(m: &Measure, src: &str) -> Stats {
    m.stats(&m.fight(src).unwrap())
}

/// The HP is the mean damage of the fights with that very HP, and one pass with it gives the same numbers to the bit.
#[test]
fn hp_is_the_damage_of_its_own_fights() {
    let m = measure();
    for src in [wolf(MAVUIKA), wolf(DILUC), ALBEDO.into(), DILUC.into()] {
        assert!(matters(&m, &src).unwrap());
        let (with, s) = own(&m, &src, None).unwrap();
        let Hp::Pool(hp) = with.hp else { panic!("no pool") };
        let again = plain(&with, &src);
        assert_eq!(s.each, again.each);
        let f = with.fight(&src).unwrap();
        let damage: f64 = with.roots(&f).into_iter().map(|mut f| { with.play(&mut f).unwrap(); f.sim.results()[s.end].1 }).sum::<f64>() / 40.0;
        assert!((damage / hp - 1.0).abs() < 1e-9, "{damage} {hp}");
        // from another guess the same answer
        let (_, t) = own(&m, &src, Some(hp * 1.03)).unwrap();
        assert!((t.mean / s.mean - 1.0).abs() < 1e-3, "{} {}", t.mean, s.mean);
    }
}

/// The bonus counts for about a third of the fight: more than never, less than always.
#[test]
fn wolf_works_below_a_third() {
    let (m, src) = (measure(), wolf(MAVUIKA));
    let never = plain(&m, &src).mean;
    let always = plain(&Measure { hp: Hp::Pool(1.0), ..m.clone() }, &src).mean;
    let real = own(&m, &src, None).unwrap().1.mean;
    assert!(never * 1.003 < real && real < never + 0.6 * (always - never), "{never} {real} {always}");
}

/// C1 of Diluc works on the contrary while the enemy is healthy.
#[test]
fn diluc_likes_a_healthy_enemy() {
    let m = measure();
    let always = plain(&Measure { hp: Hp::Pool(f64::INFINITY), ..m.clone() }, DILUC).mean;
    let (never, real) = (plain(&m, DILUC).mean, own(&m, DILUC, None).unwrap().1.mean);
    assert!(never < real && real < always, "{never} {real} {always}");
}

/// A team without such effects has the same numbers to the bit.
#[test]
fn others_do_not_notice() {
    let m = measure();
    assert!(!matters(&m, MAVUIKA).unwrap());
    assert_eq!(own(&m, MAVUIKA, None).unwrap().1.each, plain(&m, MAVUIKA).each);
}

/// The formulas of damage count the same fights.
#[test]
fn journal_knows_the_hp() {
    let src = wolf(MAVUIKA);
    let (m, s) = own(&measure(), &src, None).unwrap();
    let j = Journal::new(&m, &src).unwrap();
    assert_eq!(j.mean(&build(&src).unwrap(), &mut vec![]), Some(s.mean));
}

/// The effects that look at the HP of the enemy: more damage to a weak one. Not here: C6 of Chongyun, for whom a scratch on
/// the enemy is enough, so he has it in the standard conditions too.
#[test]
fn constellations_ask_for_the_hp() {
    for (who, cons, weapon, acts) in [
        ("eula", 4, "wastergreatsword", "skill, burst, attack:4, skill, attack:4"),
        ("razor", 2, "wastergreatsword", "skill, attack:4, burst, attack:4"),
        ("ayato", 1, "dullblade", "skill, attack:5"),
        ("yanfei", 2, "apprenticesnotes", "skill, attack:3, charge"),
        ("albedo", 0, "dullblade", "skill, attack:5, attack:5"),
    ] {
        let src = format!(
            "{who} char lvl=90/90 cons={cons} talent=9,9,9;\n{who} add weapon=\"{weapon}\" refine=1 lvl=70/70;\n{who} add stats atk%=0.5;\n\
             target lvl=100 resist=0.1 radius=2 pos=0,2.4 hp=99999999999;\nactive {who};\n{who} {acts};\nwait(200);\n"
        );
        let m = Measure::new(1200, 0);
        let damage = |hp| plain(&Measure { hp, ..m.clone() }, &src).mean;
        let (full, weak) = (damage(Hp::Full), damage(Hp::Pool(1.0)));
        assert!(weak > full * 1.001, "{who}: {full} {weak}");
        assert!(matters(&m, &src).unwrap(), "{who}");
    }
}

/// A ranking with a pool counts every row with its own HP.
#[test]
fn ranking_gives_every_row_its_own_hp() {
    use pronoia::search::measure::SEARCH_SEED;
    use pronoia::search::ranking::{Change, ranking};
    let hp = Hp::Pool(f64::INFINITY);
    let (m, c) = (Measure { hp, ..Measure::new(30000, 6).energy(480, 720, 4, SEARCH_SEED) }, Measure { hp, ..measure() });
    let rows = ranking(MAVUIKA, vec![Change { who: 0, what: "weapon", key: "wolfsgravestone", refine: 1 }], &m, &c).unwrap();
    for r in &rows {
        assert_eq!(r.check.as_ref().unwrap().each, own(&c, &r.text, None).unwrap().1.each);
    }
    assert!(rows[1].check.as_ref().unwrap().mean > plain(&measure(), &rows[1].text).mean * 1.003);
}
