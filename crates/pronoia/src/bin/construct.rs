//! Ротация по шагам теории (docs/theory/rotation-theory.md), без готовых примеров.
//!
//! `construct config.txt -o out [-orders] [-check k] [-one] [-carry имя] [-energy k] [-all] [-wide] [-exits n]`
//!
//! Из конфига берутся отряд и сборка, его программа не читается. Ротация — один и тот же круг: выходы
//! поддержек и выход носителя; потом круг раздваивается на чётный и нечётный, и каждый подбирается сам
//! (`-one` — без этого: так теория была записана до проверки).
//! - **Выход поддержки**: сколько раз навык, взрыв до или после него, обычная атака до или после, и
//!   ждать ли готовности каста или пропускать неготовый. За круг поддержка может выйти до `n` раз
//!   (`-exits`, обычно 2; 1 — как теория была записана).
//! - **Выход носителя**: касты, как только готовы, и одна связка по кругу, пока не выйдет время поля:
//!   `k` обычных атак и отмена — ничего, рывок, прыжок, шаг или заряженная с ними.
//!
//! Шаги: носителем пробуется каждый герой; для него по очереди подбираются связка, время поля (период,
//! закон 2), выходы поддержек (цена времени, закон 1) и порядок поддержек (закон 5); носитель всегда
//! последний (закон 4). Повтор, пока растёт DPS; `-all` — с каждого порядка поддержек отдельно,
//! `-wide` — связка носителя вместе с порядком его особых навыков (Анастасия): шире и в разы дольше.
//! Мера — бой без случайности или, с `-energy k`, среднее по `k` раскладам: отряду со случайными
//! умениями нужно второе. Итог — на 300 других (`-check`). `-orders` — таблицы для законов 2, 4 и 5
//! вокруг построенной ротации, если в ней один круг и по одному выходу.
//!
//! `out.txt` — программа, `out-circles.txt` — она же кругами, для `rounds`.

use std::time::Instant;

use pronoia::search::measure::{Measure, SEARCH_SEED};
use pronoia::search::plan::*;
use rayon::prelude::*;

fn main() {
    ananke::init_threads();
    let (mut files, mut out, mut tables, mut check) = (vec![], None, false, 300u32);
    let (mut two, mut only, mut rolls, mut all, mut wide): (bool, Option<String>, u32, bool, bool) = (true, None, 0, false, false);
    let (mut exits, mut walk) = (2usize, false);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-o" => out = args.next(),
            "-orders" => tables = true,
            "-one" => two = false,
            "-exits" => exits = args.next().and_then(|x| x.parse().ok()).expect("-exits"),
            "-all" => all = true,
            "-wide" => wide = true,
            "-walk" => walk = true,
            "-energy" => rolls = args.next().and_then(|x| x.parse().ok()).expect("-energy"),
            "-carry" => only = args.next(),
            "-check" => check = args.next().and_then(|x| x.parse().ok()).expect("-check"),
            _ => files.push(a),
        }
    }
    let src = std::fs::read_to_string(&files[0]).expect("read config");
    let head: String = src.lines().take_while(|l| !l.starts_with("active") && !l.starts_with("fn ")).map(|l| format!("{l}\n")).collect();
    let m = Measure::new(15000, 6);
    let m = if rolls > 0 { m.energy(480, 720, rolls, SEARCH_SEED) } else { m };
    let any = src.lines().find(|l| l.starts_with("active")).expect("active").to_string();
    let f = m.fight(&format!("{head}{any}\n")).expect("fight");
    let names: Vec<String> = f.sim.chars.iter().map(|c| c.key.clone()).collect();
    let hits = f.sim.chars.iter().map(|c| c.normal_hit_num as usize).collect();
    let mut s = Squad { head, names, hits, m, wide, exits, rolls, keep: false, laps: usize::MAX, walk, vortex: false, longest: i32::MAX, brief: false };
    let t = Instant::now();
    let mut found: Vec<(f64, Plan)> = vec![];
    let carries: Vec<usize> = (0..s.names.len()).filter(|&c| only.as_ref().is_none_or(|o| *o == s.names[c])).collect();
    for c in carries {
        match build(&mut s, c, two, all) {
            Some((d, p)) => {
                let circle = s.play(&p).unwrap().1;
                println!("носитель {}: {d:.0} DPS, круг {circle:.1} с, поле носителя {:.1} с  ({:.0} с)", s.names[c], p.half[0].main.field as f64 / 60.0, t.elapsed().as_secs_f64());
                println!("  {}", s.describe(&p));
                found.push((d, p));
            }
            None => println!("носитель {}: круги не набираются", s.names[c]),
        }
    }
    let (d, p) = found.into_iter().max_by(|a, b| a.0.total_cmp(&b.0)).expect("no rotation");
    let c = s.m.check(check);
    let st = c.stats(&c.fight(&s.program(&p)).expect("fight"));
    println!("\nпостроено: {d:.0}, {}; {check} раскладов: {:.0} ± {:.0}", s.m.name(), st.mean, st.se);
    if let Some(o) = &out {
        std::fs::write(format!("{o}.txt"), s.program(&p)).expect("write");
        let circles = s.m.circles(&s.program(&p)).expect("circles");
        let body: String = circles.iter().map(|x| format!("{x};\n")).collect();
        std::fs::write(format!("{o}-circles.txt"), format!("{}active {};\n{body}", s.head, s.names[p.half[0].slots[0].0])).expect("write");
    }
    if !tables || p.half.len() > 1 || p.half[0].slots.len() > s.names.len() {
        return;
    }
    // законы 4 и 5: любой порядок, время поля подбирается заново
    let fit = |p: &Plan| {
        let v = (120..1500).step_by(20).filter_map(|field| s.play(&p.with(0, |x| x.main.field = field)));
        v.map(|x| x.0).fold(0.0, f64::max)
    };
    let all = orders(&(0..s.names.len()).collect::<Vec<_>>());
    let r: Vec<(f64, Vec<usize>)> = all.into_par_iter().map(|o| (fit(&p.with(0, |x| x.slots = o.iter().map(|c| x.slots.iter().find(|y| y.0 == *c).unwrap().clone()).collect())), o)).collect();
    println!("\nместо носителя: лучший DPS, к последнему");
    let at = |k: usize| r.iter().filter(|x| x.1[k] == p.carry).map(|x| x.0).fold(0.0, f64::max);
    for k in (0..s.names.len()).rev() {
        println!("  {}: {:.0}  {:+.1}%", k + 1, at(k), (at(k) / at(s.names.len() - 1) - 1.0) * 100.0);
    }
    let last: Vec<f64> = r.iter().filter(|x| *x.1.last().unwrap() == p.carry).map(|x| x.0).collect();
    let (lo, hi) = last.iter().fold((f64::INFINITY, 0.0f64), |(a, b), &x| (a.min(x), b.max(x)));
    println!("порядок поддержек при последнем носителе: {lo:.0}–{hi:.0}, разница {:.1}%", (1.0 - lo / hi) * 100.0);
    for (d, o) in r.iter().filter(|x| *x.1.last().unwrap() == p.carry) {
        println!("  {d:.0}  {}", o.iter().map(|&c| s.names[c].as_str()).collect::<Vec<_>>().join(" → "));
    }
    // закон 2: лучший DPS по длине круга; связка своя
    let mut v = vec![];
    for hits in 1..=s.hits[p.carry] {
        for cancel in 0..CANCELS.len() {
            for field in (60..1800).step_by(20) {
                v.push(p.with(0, |x| x.main = Carry { hits, cancel, field, ..x.main.clone() }));
            }
        }
    }
    let r: Vec<(f64, f64)> = v.par_iter().filter_map(|p| s.play(p)).collect();
    println!("длина круга, с: лучший DPS");
    for k in 10..32 {
        let b = r.iter().filter(|x| x.1 as i32 == k).map(|x| x.0).fold(0.0, f64::max);
        if b > 0.0 {
            println!("  {k}–{}: {b:.0}  {:+.1}%", k + 1, (b / d - 1.0) * 100.0);
        }
    }
    // закон 1: чего стоит каждый каст построенной ротации
    println!("без каста: DPS (время поля подобрано заново)");
    for c in (0..s.names.len()).filter(|&c| c != p.carry) {
        let i = p.half[0].slots.iter().position(|x| x.0 == c).unwrap();
        let e = &p.half[0].slots[i].1;
        for (what, x) in [("одного навыка", Exit { skills: e.skills.saturating_sub(1), ..e.clone() }), ("взрыва", Exit { burst: 0, ..e.clone() }), ("атаки", Exit { attack: 0, ..e.clone() })] {
            if x != *e && x.skills + x.burst.unsigned_abs() as usize > 0 {
                let q = p.with(0, |h| h.slots[i].1 = x);
                println!("  {} без {what}: {:+.1}%", s.names[c], (fit(&q) / d - 1.0) * 100.0);
            }
        }
    }
}
