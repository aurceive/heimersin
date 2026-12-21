//! Точное матожидание по всем ветвям случайности (средний крит, случайная энергия обычных
//! атак) против среднего gcsim по многим боям: `gcsimref mean -meancrit -n N config.txt`.

use ananke::sim::event::{Args, Ev};
use ananke::sim::{Flags, Sim};
use ananke::sim::explore::{Opts, Outcome, explore, explore_with};
use ananke::sim::trace::new_fight_with;

fn exact(cfg: &str, merge_every: i32) -> Outcome {
    let flags = Flags { mean_crit: true, ..Default::default() };
    explore(new_fight_with(cfg, false, flags).unwrap(), merge_every).unwrap()
}

/// В пределах четырёх стандартных ошибок среднего gcsim.
fn near_gcsim(name: &str, r: &Outcome, mean: f64, se: f64) {
    assert!((r.prob - 1.0).abs() < 1e-12, "{name}: probability {}", r.prob);
    assert!((r.dps - mean).abs() < 4.0 * se, "{name}: exact {} vs gcsim {mean} ± {se}", r.dps);
}

/// Заряженная атака — только при энергии: случайная энергия решает ход боя.
#[test]
fn energy_decides_the_rotation() {
    let cfg = include_str!("fight/energy.txt");
    let a = exact(cfg, 60);
    // gcsimref mean -n 40000 -meancrit energy.txt
    near_gcsim("energy", &a, 3569.7609365125277, 0.3490415305637614);
    // другой шаг слияния и точек возврата — тот же ответ
    let b = exact(cfg, 7);
    assert!((a.dps - b.dps).abs() < 1e-9 * a.dps, "merge every 60: {}, every 7: {}", a.dps, b.dps);
    assert!((a.frames - b.frames).abs() < 1e-9 * a.frames);
}

/// Слияние по 128-битному хешу вида и по самому виду, в одном потоке и во многих, даёт один и
/// тот же ответ до бита.
#[test]
fn hash_keys_and_threads_do_not_change_the_answer() {
    let cfg = include_str!("fight/energy.txt");
    let flags = Flags { mean_crit: true, ..Default::default() };
    let run = |o: Opts, threads: usize| {
        let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap();
        pool.install(|| explore_with(new_fight_with(cfg, false, flags.clone()).unwrap(), &o).unwrap())
    };
    let a = run(Opts::default(), 1);
    let b = run(Opts { full_keys: true, ..Opts::default() }, 1);
    let c = run(Opts::default(), 8);
    for r in [&b, &c] {
        assert_eq!(r.dps.to_bits(), a.dps.to_bits());
        assert_eq!(r.frames.to_bits(), a.frames.to_bits());
        assert_eq!(r.ends, a.ends);
        assert_eq!(r.peak, a.peak);
    }
}

/// Отбор ветвей: строгий интервал содержит точный ответ и сужается с числом ветвей; без отбора
/// он сходится в точку.
#[test]
fn pruning_gives_strict_bounds() {
    let cfg = include_str!("fight/energy.txt");
    let flags = Flags { mean_crit: true, ..Default::default() };
    // с энергией-распределением ветвей мало: отбор проверяется на полном ветвлении
    let run = |o: Opts| {
        let o = Opts { energy_dist: false, ..o };
        explore_with(new_fight_with(cfg, false, flags.clone()).unwrap(), &o).unwrap()
    };
    let full = run(Opts { dps_cap: 20_000.0, ..Opts::default() });
    assert_eq!(full.dropped, 0.0);
    assert_eq!((full.dps_bounds.lo, full.dps_bounds.hi), (full.dps, full.dps));
    let mut last = f64::INFINITY;
    for k in [5, 15, 40] {
        let r = run(Opts { max_branches: k, dps_cap: 20_000.0, ..Opts::default() });
        let b = r.dps_bounds;
        assert!(r.dropped > 0.0 && (r.prob + r.dropped - 1.0).abs() < 1e-12, "k {k}: mass {} + {}", r.prob, r.dropped);
        // суммы в другом порядке: допуск на округление
        let eps = 1e-12 * full.dps;
        assert!(b.lo - eps <= full.dps && full.dps <= b.hi + eps, "k {k}: {} not in [{}, {}]", full.dps, b.lo, b.hi);
        assert!(b.hi - b.lo <= last, "k {k}: width {} above {last}", b.hi - b.lo);
        println!("k {k}: dropped {:.3e}, width {:.3e}", r.dropped, b.hi - b.lo);
        last = b.hi - b.lo;
    }
    // граница скорости урона ниже настоящей — ошибка, а не неверный интервал
    let low = explore_with(
        new_fight_with(cfg, false, flags.clone()).unwrap(),
        &Opts { max_branches: 30, dps_cap: 1000.0, energy_dist: false, ..Opts::default() },
    );
    assert!(low.is_err());
}

/// Энергия как распределение и полное ветвление по каждому броску энергии дают один ответ
/// (с точностью до порядка сложения).
#[test]
fn energy_distribution_equals_full_branching() {
    let flags = Flags { mean_crit: true, ..Default::default() };
    for cfg in [include_str!("fight/energy.txt"), include_str!("fight/user.txt")] {
        let run = |energy_dist| {
            let o = Opts { energy_dist, ..Opts::default() };
            explore_with(new_fight_with(cfg, false, flags.clone()).unwrap(), &o).unwrap()
        };
        let (a, b) = (run(true), run(false));
        assert!(a.energy_dist && !b.energy_dist);
        assert!((a.dps - b.dps).abs() < 1e-12 * b.dps, "distribution {} vs branching {}", a.dps, b.dps);
        assert!((a.frames - b.frames).abs() < 1e-12 * b.frames);
        assert!((a.prob - 1.0).abs() < 1e-12);
        assert!(a.peak <= b.peak, "distribution must not branch more: {} vs {}", a.peak, b.peak);
    }
}

/// Частицы противника в случайное время разыгрываются в точках — ответ тот же, что при ветвлении
/// на каждом исходе. С частицами раз в 300–308 кадров полное ветвление ещё считается быстро.
#[test]
fn enemy_particles_in_points_equal_branching() {
    let cfg = include_str!("fight/energy.txt").replace("interval=600,601", "interval=300,308");
    let flags = Flags { mean_crit: true, ..Default::default() };
    let run = |energy_dist| {
        let o = Opts { energy_dist, ..Opts::default() };
        explore_with(new_fight_with(&cfg, false, flags.clone()).unwrap(), &o).unwrap()
    };
    let (a, b) = (run(true), run(false));
    let f = new_fight_with(&cfg, false, flags.clone()).unwrap();
    let mut s = f.sim;
    assert!(s.enable_energy_dist() && s.dist_drops(), "particles must go to the points");
    assert!((a.dps - b.dps).abs() < 1e-12 * b.dps, "points {} vs branching {}", a.dps, b.dps);
    assert!((a.frames - b.frames).abs() < 1e-12 * b.frames);
    assert!(a.peak * 100 < b.peak, "points must branch far less: {} vs {}", a.peak, b.peak);
}

/// Бой drops: частицы противника раз в 240–300 кадров и случайная энергия от ударов решают,
/// будет ли заряженная атака. gcsimref mean -n 40000 -meancrit drops.txt.
#[test]
fn drops_against_gcsim() {
    let r = exact(include_str!("fight/drops.txt"), 60);
    near_gcsim("drops", &r, 3841.6731898522607, 0.17518623221486662);
}

/// Свободный выбор действий: обход перебирает все допустимые действия, ответ не зависит от
/// числа потоков. Ширина графа на первых кадрах user (без случайности, основные действия) —
/// замер для docs/archive/pronoia-architectures.md.
#[test]
fn free_choice_explores_all_actions() {
    let flags = Flags { mean_crit: true, expected_hit_energy: true, ..Default::default() };
    let run = |threads| {
        let mut f = new_fight_with(include_str!("fight/user.txt"), false, flags.clone()).unwrap();
        f.free = Some(ananke::sim::choose::Free { horizon: 6000, core: true, allow: 0 });
        let o = Opts { merge_every: 30, stop_at: 90, ..Opts::default() };
        let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap();
        pool.install(|| explore_with(f, &o).unwrap()).profile.merges
    };
    let a = run(1);
    assert_eq!(a, run(4));
    let widths: Vec<usize> = a.iter().map(|m| m.2).collect();
    assert_eq!(widths, vec![1, 49, 119, 715]);
}

/// Точный оптимум по всем ротациям короткого боя user: решения до кадра 90, бой — 210 кадров.
/// Число — замер для docs/archive/pronoia-architectures.md, раздел 8.
#[test]
fn exact_optimum_of_a_short_fight() {
    let flags = Flags { mean_crit: true, expected_hit_energy: true, ..Default::default() };
    let mut f = new_fight_with(include_str!("fight/user.txt"), false, flags).unwrap();
    f.free = Some(ananke::sim::choose::Free { horizon: 90, core: true, allow: 0 });
    // бой до своего конца (а не до конца программы, как при HP цели): удары долетают
    f.sim.duration = 210.0 / 60.0;
    f.sim.flags.damage_mode = false;
    let dp = ananke::sim::choose::exact_optimum(f.clone(), 10, false).unwrap();
    assert!((dp.opt - 145601.6).abs() < 0.1, "optimum {}", dp.opt);
    assert_eq!(dp.layers.iter().map(|l| l.1).max(), Some(667));
    // слияние не меняет ответ: слои реже — то же
    assert!((ananke::sim::choose::exact_optimum(f.clone(), 45, false).unwrap().opt - dp.opt).abs() < 1e-6);
    // оптимальный путь повторяется
    let mut g = f;
    g.sim.oracle = Some(ananke::sim::Oracle::new(dp.path.clone()));
    g.run().unwrap();
    assert!((g.sim.combat.total_damage - dp.opt).abs() < 1e-6);
}

/// При HP цели бой кончается вместе с программой, и ветви кончаются на разных кадрах: точный
/// оптимум не обрывает слой на первой закончившейся ветви.
#[test]
fn exact_optimum_with_branches_ending_apart() {
    let flags = Flags { mean_crit: true, expected_hit_energy: true, ..Default::default() };
    let mut f = new_fight_with(include_str!("fight/user.txt"), false, flags).unwrap();
    assert!(f.sim.flags.damage_mode);
    f.free = Some(ananke::sim::choose::Free { horizon: 90, core: true, allow: 0 });
    f.sim.duration = 210.0 / 60.0;
    let a = ananke::sim::choose::exact_optimum(f.clone(), 10, false).unwrap().opt;
    let b = ananke::sim::choose::exact_optimum(f, 200, false).unwrap().opt;
    assert!((a - b).abs() < 1e-6, "{a} {b}");
}

/// Вид с точностью до сдвига во времени: тот же бой, начатый на 10 кадров позже, на
/// соответствующих кадрах даёт тот же вид, а на тех же кадрах — другой. Без энергии противника:
/// её часы общие для всех ветвей, и сдвинутый бой ждёт частицу на 10 кадров дольше.
#[test]
fn shift_key_sees_the_same_fight_later() {
    let flags = Flags { mean_crit: true, expected_hit_energy: true, ..Default::default() };
    let src = include_str!("fight/user.txt").replace("energy every interval=600,601 amount=1;", "");
    // один бой на все прогоны: код программы у копий общий
    let base = new_fight_with(&src, false, flags).unwrap();
    let run_to = |delay: i32, f: i32| {
        let mut x = base.clone();
        x.sim.delay_start(delay);
        while x.sim.f < f {
            assert_eq!(x.to_boundary().unwrap(), ananke::sim::run::Step::Frame);
            x.frame().unwrap();
        }
        x.to_boundary().unwrap();
        x
    };
    for f in [200, 700, 1500, 3000] {
        let (mut a, mut b, mut c) = (run_to(0, f), run_to(10, f + 10), run_to(10, f));
        let k = ananke::sim::explore::shift_key(&mut a);
        assert_eq!(k, ananke::sim::explore::shift_key(&mut b), "frame {f}");
        assert_ne!(k, ananke::sim::explore::shift_key(&mut c), "frame {f}");
    }
}

/// Эффект «при крите» для проверки: крит обычной или заряженной атаки даёт атакующему единицу
/// энергии (в бою energy от энергии зависит, будет ли заряженная атака).
fn energy_on_crit(sim: &mut Sim, a: &mut Args<'_>, _: &()) {
    let Args::Damage { atk, .. } = a else { return };
    let (actor, tag) = (atk.info.actor, atk.info.attack_tag);
    if (tag == ananke::sim::types::tag::NORMAL || tag == ananke::sim::types::tag::EXTRA) && sim.hit_crit() {
        sim.add_energy(actor, "test-crit", 1.0);
    }
}

/// Крит разыгрывается, только когда его спрашивают, — и даёт тот же ответ, что бросок на каждом
/// ударе. Без эффекта «при крите» ответ другой: проверка не пустая.
#[test]
fn crit_is_drawn_only_when_read() {
    let cfg = include_str!("fight/energy.txt");
    let run = |mean_crit: bool, reader: bool| {
        let flags = Flags { mean_crit, ..Default::default() };
        let mut f = new_fight_with(cfg, false, flags).unwrap();
        if reader {
            f.sim.subscribe(Ev::EnemyDamage, "test-crit", (), energy_on_crit);
        }
        // при броске на каждом ударе ветви копятся быстро: сливать каждый кадр
        explore_with(f, &Opts { merge_every: 1, ..Opts::default() }).unwrap()
    };
    let lazy = run(true, true);
    let eager = run(false, true);
    let none = run(true, false);
    for r in [&lazy, &eager] {
        assert!((r.prob - 1.0).abs() < 1e-12);
    }
    assert!((lazy.dps - eager.dps).abs() < 1e-9 * eager.dps, "lazy {} vs eager {}", lazy.dps, eager.dps);
    assert!((lazy.frames - eager.frames).abs() < 1e-9 * eager.frames);
    assert!((lazy.dps - none.dps).abs() > 1e-3 * none.dps, "the crit effect must change the answer");
    println!("lazy {} (peak {}), eager {} (peak {}), none {}", lazy.dps, lazy.peak, eager.dps, eager.peak, none.dps);
}

/// Бои отряда user против среднего gcsim по многим боям.
#[test]
fn user_honor_love() {
    // у user случайная энергия на урон не влияет: ответ — детерминированный
    let u = exact(include_str!("fight/user.txt"), 60);
    near_gcsim("user", &u, 281559.57912872004, 0.01);
    // gcsimref mean -n 2000 -meancrit honor.txt
    let h = exact(include_str!("fight/honor.txt"), 60);
    near_gcsim("honor", &h, 162237.82010991484, 82.9610529956386);
    // gcsimref mean -n 2000 -meancrit love.txt
    let l = exact(include_str!("fight/love.txt"), 60);
    near_gcsim("love", &l, 48076.04534000372, 16.41555599676205);
}
