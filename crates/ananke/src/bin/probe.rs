//! Разбор обхода ветвей: куда уходит время, как растут ветви и чем они различаются.
//! `probe config.txt [-m кадров между слияниями] [-at кадр] [-stop кадр] [-k ветвей] [-v]`; `-v` — каждое слияние в stderr.

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use ananke::sim::data::Words;
use ananke::sim::explore::{Opts, explore_with, parts};

fn main() {
    ananke::init_threads();
    let mut o = Opts { keep_frontier_at: 0, ..Opts::default() };
    let mut file = String::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut num = || args.next().and_then(|v| v.parse::<f64>().ok()).expect("number");
        match a.as_str() {
            "-m" => o.merge_every = num() as i32,
            "-at" => o.keep_frontier_at = num() as i32,
            "-stop" => o.stop_at = num() as i32,
            "-v" => o.verbose = true,
            "-k" => o.max_branches = num() as usize,
            _ => file = a,
        }
    }
    let flags = ananke::sim::Flags { mean_crit: true, ..Default::default() };
    let src = std::fs::read_to_string(&file).expect("read config");
    let fight = ananke::sim::trace::new_fight_with(&src, false, flags).expect("fight");
    let t = Instant::now();
    let r = explore_with(fight, &o).expect("explore");
    let total = t.elapsed().as_secs_f64();
    let p = &r.profile;
    println!("{file}: DPS {:.4}; всего {total:.2} с", r.dps_estimate());
    println!(
        "время потоков (сумма): шаг на месте {:.2} с, повтор {:.2} с, копии {:.2} с; слияние (по часам) {:.2} с",
        p.t_step, p.t_replay, p.t_clone, p.t_merge
    );
    println!(
        "шагов ветвей {}, с бросками {} ({:.2} %), добавочных исходов {}, кадров повтора {} (в среднем {:.1} на исход); кадров счёта {}",
        p.steps,
        p.steps_drawn,
        100.0 * p.steps_drawn as f64 / p.steps as f64,
        p.extra_outcomes,
        p.replay_frames,
        p.replay_frames as f64 / p.extra_outcomes.max(1) as f64,
        r.frames_run
    );
    // рост ветвей: каждое 10-е слияние
    println!("кадр: до слияния → после (после отбора)");
    for (i, m) in p.merges.iter().enumerate() {
        if i % 10 == 0 || i + 1 == p.merges.len() {
            println!("  {:6}: {:6} → {:6} ({})", m.0, m.1, m.2, m.3);
        }
    }
    let fr = &r.frontier_states;
    if fr.is_empty() {
        return;
    }
    println!("ветвей на кадре {}: {}", fr[0].0.sim.f, fr.len());
    // точки распределения энергии: чем различаются
    if fr[0].0.sim.edist.is_some() {
        let pts: Vec<&ananke::sim::energy::Point> = fr.iter().flat_map(|x| x.0.sim.edist.as_ref().unwrap().pts.iter()).collect();
        let count = |f: &dyn Fn(&ananke::sim::energy::Point) -> String| pts.iter().map(|p| f(p)).collect::<HashSet<_>>().len();
        println!(
            "точек {}: энергий {}, энергий до 1e-9 {}, отсчётов частиц {}, частиц в пути {}, шансов и ICD {}, всё без энергии {}",
            pts.len(),
            count(&|p| format!("{:?}", p.e.map(f64::to_bits))),
            count(&|p| format!("{:?}", p.e.map(|x| (x * 1e9).round() as i64))),
            count(&|p| p.last_drop.to_string()),
            count(&|p| format!("{:?}", p.wait.as_ref().map(|w| (w.from, w.next)))),
            count(&|p| format!("{:?}{}", p.ch, p.icd)),
            count(&|p| format!("{:?}{}{}{:?}", p.ch, p.icd, p.last_drop, p.wait.as_ref().map(|w| (w.from, w.next)))),
        );
        println!(
            "все части точки до 1e-9: {}",
            count(&|p| format!("{:?}{:?}{}{}{:?}", p.e.map(|x| (x * 1e9).round() as i64), p.ch, p.icd, p.last_drop, p.wait.as_ref().map(|w| (w.from, w.next))))
        );
    }
    // две самые вероятные ветви: в каких словах частей они различаются
    {
        let mut idx: Vec<usize> = (0..fr.len()).collect();
        idx.sort_by(|&a, &b| fr[b].1.total_cmp(&fr[a].1));
        if idx.len() > 1 {
            let (a, b) = (parts(&fr[idx[0]].0), parts(&fr[idx[1]].0));
            println!("две самые вероятные ветви ({:.3e}, {:.3e}):", fr[idx[0]].1, fr[idx[1]].1);
            for (x, y) in a.iter().zip(b.iter()) {
                if x.1 != y.1 {
                    let (u, v) = (x.1.words(), y.1.words());
                    let diffs: Vec<String> = (0..u.len().max(v.len()))
                        .filter(|&i| u.get(i) != v.get(i))
                        .take(12)
                        .map(|i| format!("[{i}] {:?}→{:?}", u.get(i).map(|w| *w as i64), v.get(i).map(|w| *w as i64)))
                        .collect();
                    println!("  {} ({} / {} слов): {}", x.0, u.len(), v.len(), diffs.join(", "));
                }
            }
        }
    }
    // распределение вероятности: сколько ветвей набирают долю массы
    let mut ps: Vec<f64> = fr.iter().map(|x| x.1).collect();
    ps.sort_by(|a, b| b.total_cmp(a));
    let total_p: f64 = ps.iter().sum();
    let mut acc = 0.0;
    let mut marks = vec![0.5, 0.9, 0.99, 0.999, 0.9999];
    let mut line = String::new();
    for (i, x) in ps.iter().enumerate() {
        acc += x / total_p;
        while !marks.is_empty() && acc >= marks[0] {
            line += &format!(" {}%: {}", marks[0] * 100.0, i + 1);
            marks.remove(0);
        }
    }
    let ent: f64 = ps.iter().map(|x| x / total_p).filter(|&x| x > 0.0).map(|x| -x * x.ln()).sum();
    println!("доля вероятности по ветвям:{line}; эффективное число ветвей e^H = {:.0}", ent.exp());
    // части состояния: различных значений и сколько ветвей останется без части
    let ps_all: Vec<Vec<(String, Words)>> = fr.iter().map(|x| parts(&x.0)).collect();
    let names: Vec<String> = ps_all[0].iter().map(|x| x.0.clone()).collect();
    let distinct = |skip: &dyn Fn(&str) -> bool| -> usize {
        let mut set = HashSet::new();
        for st in ps_all.iter() {
            let k: Vec<&Words> = st.iter().filter(|x| !skip(&x.0)).map(|x| &x.1).collect();
            set.insert(format!("{k:?}"));
        }
        set.len()
    };
    println!("все части: {} различных", distinct(&|_| false));
    println!("часть: значений / ветвей без неё");
    for (j, n) in names.iter().enumerate() {
        let vals: HashSet<&Words> = ps_all.iter().map(|st| &st[j].1).collect();
        if vals.len() > 1 {
            println!("  {n:22} {:6} / {}", vals.len(), distinct(&|x| x == n));
        }
    }
    let groups: Vec<(&str, Box<dyn Fn(&str) -> bool>)> = vec![
        ("энергия и шанс энергии", Box::new(|x: &str| x.ends_with(".energy") || x.starts_with("hit_energy"))),
        ("шанс энергии", Box::new(|x: &str| x.starts_with("hit_energy"))),
        ("мёртвое ICD энергии", Box::new(|x: &str| x == "hit_energy.icd")),
        ("энергия", Box::new(|x: &str| x.ends_with(".energy"))),
        ("задачи и ВМ", Box::new(|x: &str| x == "tasks" || x == "vm")),
    ];
    for (g, f) in groups.iter() {
        println!("без группы «{g}»: {} ветвей", distinct(f.as_ref()));
    }
    // энергия с точностью до 1e-9: сколько различий — только порядок сложения чисел
    let mut set = HashSet::new();
    for (st, x) in ps_all.iter().zip(fr.iter()) {
        let k: Vec<&Words> = st.iter().filter(|p| !p.0.ends_with(".energy")).map(|p| &p.1).collect();
        let e: Vec<i64> = x.0.sim.chars.iter().map(|c| (c.energy * 1e9).round() as i64).collect();
        set.insert(format!("{k:?}{e:?}"));
    }
    println!("энергия с точностью до 1e-9: {} ветвей", set.len());
    // размер частей канонического вида
    let sizes: Vec<String> = ps_all[0].iter().map(|p| format!("{} {}", p.0, p.1.len())).collect();
    println!("слов в частях: {}", sizes.join(", "));
    // энергия: значения по персонажам
    let mut ev: HashMap<usize, HashSet<u64>> = HashMap::new();
    for x in fr.iter() {
        for (i, c) in x.0.sim.chars.iter().enumerate() {
            ev.entry(i).or_default().insert(c.energy.to_bits());
        }
    }
    for (i, c) in fr[0].0.sim.chars.iter().enumerate() {
        let mut v: Vec<f64> = ev[&i].iter().map(|b| f64::from_bits(*b)).collect();
        v.sort_by(|a, b| a.total_cmp(b));
        let shown: Vec<String> = v.iter().take(12).map(|x| format!("{x:.3}")).collect();
        println!("  энергия {}: {} значений: {}{}", c.key, v.len(), shown.join(" "), if v.len() > 12 { " …" } else { "" });
    }
}
