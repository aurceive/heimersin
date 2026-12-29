//! Ротация пучком по всему бою, из отдельных действий (docs/search/wide.md).
//!
//! `wide ротация.txt -o out [-tail] [-ahead n] [-width n] [-part n] [-bin кадров] [-memory кадров] [-cap секунд]
//!  [-fixed | -energy от,до,k] [-rolls k] [-pick n] [-tops n] [-lambda x] [-settle кадров] [-ready] [-all] [-rot n] [-s секунд]`
//!
//! `-all` — рывок, прыжок, шаг и заряженная у каждого героя, даже если в его списке их нет.
//!
//! Узел — бой, где сыграно начало. Узлы идут по времени корзинами по `-bin` кадров; в корзине остаётся `-width`
//! лучших, не больше `-part` с одинаковым положением (кто на поле, кто кастовал в круге, круг, атака в серии).
//! **Порядок** — урон минус λ·время. Урон считается:
//! - без `-tail` — вместе с тем, что ещё долетит за `-settle` кадров. Из ротации в файле берётся только отряд и λ;
//! - с `-tail` — доигрыванием: остаток круга по ротации из файла и ещё `-ahead` её кругов. Поддержка, которая
//!   окупается позже, тогда видна.
//!
//! - с `-repeat` — ещё и вторым доигрыванием: дальше повторяется сам новый круг. Иначе новый порядок выходов не
//!   окупается: следующие круги играются по-старому.
//!
//! **Сравнение** — приближённое: узел выбрасывается, если другой в том же положении обгоняет его больше, чем стоит
//! отставание в откатах, энергии и выносливости. Ауры и остатки баффов не сравниваются. Доказательства нет.
//!
//! **Случайная энергия**: узел — бой на `-pick` представителях раскладов с весами, как в `rounds`. Каждая корзина
//! отдаёт `-tops` лучших доигранных ротаций; они сравниваются на представителях, сотня лучших — на всех `-rolls`,
//! двенадцать — ещё на вчетверо большем числе. С `-tail` ответ хуже начала не принимается.
//!
//! Повторяется от найденного, пока растёт и не вышло время.

use std::time::Instant;

use pronoia::search::beam::{self, Opts, Team};
use pronoia::search::measure::{Measure, mean as dps_of};

fn main() {
    ananke::init_threads();
    let (mut files, mut out, mut secs, mut lam, mut rounds) = (vec![], None, 60.0f64, 0.0f64, 6usize);
    let mut o = Opts { width: 100, part: 0, bin: 12, cap: 130, tail: false, ahead: 1, ..Opts::default() };
    let (mut energy, mut fixed, mut ready, mut all, mut rolls) = (None, false, false, false, 64u32);
    let mut lag: Option<String> = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut val = || args.next().unwrap_or_else(|| panic!("{a} needs a value"));
        match a.as_str() {
            "-o" => out = Some(val()),
            "-width" => o.width = val().parse().expect("-width"),
            "-part" => o.part = val().parse().expect("-part"),
            "-bin" => o.bin = val().parse().expect("-bin"),
            "-memory" => o.memory = val().parse().expect("-memory"),
            "-cap" => o.cap = val().parse().expect("-cap"),
            "-settle" => o.settle = val().parse().expect("-settle"),
            "-tail" => o.tail = true,
            "-ahead" => o.ahead = val().parse().expect("-ahead"),
            "-repeat" => o.repeat = true,
            "-pick" => o.pick = val().parse().expect("-pick"),
            "-slack" => o.slack = val().parse().expect("-slack"),
            "-tops" => o.tops = val().parse().expect("-tops"),
            "-energy" => energy = Some(val()),
            "-fixed" => fixed = true,
            "-rolls" => rolls = val().parse().expect("-rolls"),
            "-ready" => ready = true,
            "-all" => all = true,
            "-lambda" => lam = val().parse().expect("-lambda"),
            "-lag" => lag = Some(val()),
            "-rot" => rounds = val().parse().expect("-rot"),
            "-s" => secs = val().parse().expect("-s"),
            _ => files.push(a),
        }
    }
    if o.part == 0 {
        o.part = o.width;
    }
    let src = std::fs::read_to_string(&files[0]).expect("read rotation");
    // второй отбор: раскладов вчетверо больше, чем видел пучок
    let more = energy.as_ref().map(|e: &String| {
        let (a, k) = e.rsplit_once(',').expect("-energy от,до,k");
        format!("{a},{}", 4 * k.trim().parse::<u32>().expect("-energy"))
    });
    let measure = |e: Option<&str>, k: u32| Measure::new(2400 * rounds as i32, rounds as u32).with_lag_arg(lag.as_deref()).with_energy_arg(e, fixed, k);
    let m = measure(energy.as_deref(), rolls);
    let check = measure(more.as_deref(), 4 * rolls);
    let (team, start) = Team::new(&m, &src, rounds, ready, all);
    let base = dps_of(&team.each(&m, &start).expect("the rotation has no value"));
    println!("{}; начало {base:.0} DPS", m.name());
    if lam == 0.0 {
        lam = base;
    }
    let clock = Instant::now();
    let mut best: Option<beam::Found> = None;
    for turn in 1.. {
        let (found, plays) = beam::pass(&m, &check, &team, best.as_ref().map_or(&start, |b| &b.rounds), lam, &o, 1);
        let Some(x) = found.into_iter().next() else {
            println!("шаг {turn}: лучше не нашлось, {plays} проб, {:.1} с", clock.elapsed().as_secs_f64());
            break;
        };
        println!("шаг {turn}: λ {lam:.0} → {:.0} DPS; {plays} проб, {:.1} с", x.dps, clock.elapsed().as_secs_f64());
        let grew = best.as_ref().is_none_or(|b| x.dps > b.dps * (1.0 + 1e-9));
        lam = x.dps;
        if grew {
            best = Some(x);
        }
        if !grew || clock.elapsed().as_secs_f64() > secs {
            break;
        }
    }
    let (Some(o), Some(b)) = (out, best) else { return };
    let text = team.file(&b.rounds);
    std::fs::write(format!("{o}.txt"), &text).expect("write");
    let again = dps_of(&team.each(&check, &beam::lines(&text)).expect("value"));
    println!("итог {:.1}, в файле {again:.1} DPS ({:+.2}% к началу)", b.dps, (b.dps / base - 1.0) * 100.0);
}
