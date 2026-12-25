//! Улучшение ротации подстановкой кусочков из большого пула — отбор пула в обстановке свободной
//! ротации, а не цикла.
//!
//! `seqpolish config.txt pieces.txt -seq "a b c ..." -filler имя [-d кадров боя] [-rot n] [-s секунд]
//!  [-short n] [-top n] [-energy от,до,k | -fixed] [-check k] [-o отбор.txt] [-replay ротация.txt]`
//!
//! Для каждого места ротации пробуются: замена на любой кусочек пула, вставка любого кусочка перед
//! местом, удаление, обмен с соседом. Каждая проба — настоящий бой до конца от снимка перед этим
//! местом. Лучшее улучшение принимается сразу. Первый проход — по всему пулу; следующие — по
//! коротком списку (лучшие `-short` на каждом месте), пока улучшают; потом снова по всему пулу.
//! Конец — полный проход без улучшений (местный оптимум по этим ходам) или время `-s`.
//!
//! `-rot n` — бой ровно в `n` ротаций, оценка — DPS (docs/theory/rotation.md); `-d` тогда — предел.
//!
//! `-energy 480,720,32` — оценка средняя по 32 раскладам случайной энергии противника (раз в 480–720
//! кадров вместо интервала из конфига) и обычных атак; снимки боя — по каждому раскладу. В бою на
//! `n` ротаций это по умолчанию. `-fixed` — один бой без случайности, как в т1: только для отсева.
//!
//! `-check` — начало и итог на `k` (300) раскладах, которых поиск не видел. Верить этому числу, а
//! не оценке поиска: та завышена отбором.
//!
//! `-o` — кусочки для `seqsearch`: из самой ротации и лучшие `-top` на каждом месте (последний
//! полный проход). `-replay` — ротация программой конфига, для проверки обычным прогоном.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::time::Instant;

use ananke::sim::eval::Fight;
use pronoia::search::measure::{FAILED, Measure, places};
use ananke::sim::pieces::{Cycle, Pieces, Plan};
use rayon::prelude::*;

/// Бой с другой последовательностью; место в ней и текущий кусочек сохраняются.
fn with_seq(m: &Measure, f: &Fight, seq: Vec<u16>, filler: u16) -> Fight {
    let mut g = f.clone();
    let p = g.plan.as_mut().unwrap();
    p.cycle = m.sequence(&p.lib, seq, filler).cycle;
    g
}

/// Снимок боя перед местом `i`: после кадра `at`, до `to_boundary`.
fn snapshot(root: &Fight, at: i32) -> Fight {
    let mut g = root.clone();
    while g.sim.f < at {
        g.to_boundary().expect("fight");
        g.frame().expect("frame");
    }
    g
}

fn main() {
    ananke::init_threads();
    let (mut d, mut rot, mut secs, mut short, mut top) = (0, 0u32, 540.0, 40usize, 4usize);
    let (mut energy, mut fixed, mut check): (Option<String>, bool, u32) = (None, false, 300);
    let (mut spec, mut filler, mut out, mut replay): (Option<String>, Option<String>, Option<String>, Option<String>) = (None, None, None, None);
    let mut files = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut val = || args.next().unwrap_or_else(|| panic!("{a} needs a value"));
        match a.as_str() {
            "-d" => d = val().parse().expect("-d"),
            "-rot" => rot = val().parse().expect("-rot"),
            "-s" => secs = val().parse().expect("-s"),
            "-short" => short = val().parse().expect("-short"),
            "-top" => top = val().parse().expect("-top"),
            "-seq" => spec = Some(val()),
            "-filler" => filler = Some(val()),
            "-o" => out = Some(val()),
            "-replay" => replay = Some(val()),
            "-energy" => energy = Some(val()),
            "-fixed" => fixed = true,
            "-check" => check = val().parse().expect("-check"),
            _ => files.push(a),
        }
    }
    if d == 0 {
        d = if rot > 0 { 1500 * rot as i32 } else { 6000 };
    }
    let src = std::fs::read_to_string(&files[0]).expect("read config");
    let text = std::fs::read_to_string(&files[1]).expect("read pieces");
    let m = Measure::new(d, rot).with_energy_arg(energy.as_deref(), fixed, 32);
    let mut base = m.fight(&src).expect("fight");
    let cfg = m.score(base.clone());
    let lib = Arc::new(Pieces::parse(&base.sim, &text, d).expect("pieces"));
    let ids: HashMap<&str, u16> = lib.list.iter().enumerate().map(|(i, p)| (p.name.as_str(), i as u16)).collect();
    let id = |n: &str| *ids.get(n).unwrap_or_else(|| panic!("no piece {n}"));
    let name = |k: u16| lib.list[k as usize].name.as_str();
    let show = |s: &[u16]| s.iter().map(|&k| name(k)).collect::<Vec<_>>().join(" ");
    let fill = id(&filler.expect("-filler"));
    let mut seq: Vec<u16> = spec.expect("-seq").split_whitespace().map(id).collect();
    base.plan = Some(Plan::cycle(lib.clone(), Cycle { opener: vec![], order: vec![fill], filler: fill }));

    let t = Instant::now();
    let first = seq.clone();
    let mut cur = m.score(with_seq(&m, &base, seq.clone(), fill));
    assert!(cur > FAILED, "-seq does not play {rot} rotations");
    m.pad(&base, &lib, &mut seq, fill);
    let pct = |x: f64| (x / cfg - 1.0) * 100.0;
    println!("кусочков {}; {}; ротация из конфига {cfg:.0}; начало {cur:.0} {:+.2}%", lib.list.len(), m.name(), pct(cur));
    let all: Vec<u16> = (0..lib.list.len() as u16).collect();
    let mut list = all.clone();
    let mut full = true;
    let mut tried = 0usize;
    // лучшие кусочки на каждом месте в последнем полном проходе
    let mut ranked: Vec<Vec<u16>> = Vec::new();
    'time: loop {
        let before = cur;
        if full {
            ranked.clear();
        }
        let mut i = 0;
        loop {
            let roots = m.roots(&with_seq(&m, &base, seq.clone(), fill));
            let (frames, _) = places(&roots[0]);
            if i >= frames.len() {
                break;
            }
            // снимок перед местом в каждом раскладе; где до места бой не дошёл — с начала
            let snaps: Vec<Fight> = roots
                .iter()
                .map(|r| {
                    let (fr, _) = places(r);
                    if i < fr.len() { snapshot(r, fr[i]) } else { r.clone() }
                })
                .collect();
            let mut moves: Vec<(Vec<u16>, Option<u16>)> = Vec::new();
            for &p in &list {
                if p != seq[i] {
                    let mut s = seq.clone();
                    s[i] = p;
                    moves.push((s, Some(p)));
                }
                let mut s = seq.clone();
                s.insert(i, p);
                moves.push((s, Some(p)));
            }
            let mut s = seq.clone();
            s.remove(i);
            moves.push((s, None));
            if i + 1 < seq.len() {
                let mut s = seq.clone();
                s.swap(i, i + 1);
                moves.push((s, None));
            }
            let vals: Vec<f64> = moves
                .par_iter()
                .map(|x| Measure::mean(snaps.iter().map(|s| m.outcome(with_seq(&m, s, x.0.clone(), fill)))))
                .collect();
            tried += moves.len();
            let mut order: Vec<usize> = (0..moves.len()).collect();
            order.sort_by(|&a, &b| vals[b].partial_cmp(&vals[a]).unwrap());
            if full {
                let mut r: Vec<u16> = Vec::new();
                for &k in &order {
                    if let Some(p) = moves[k].1
                        && !r.contains(&p)
                    {
                        r.push(p);
                        if r.len() == short.max(top) {
                            break;
                        }
                    }
                }
                ranked.push(r);
            }
            if vals[order[0]] > cur * (1.0 + 1e-9) {
                cur = vals[order[0]];
                seq = moves.swap_remove(order[0]).0;
                println!("  место {:2}: {cur:.0} {:+.2}%  ({:.0} с, проб {tried})", i + 1, pct(cur), t.elapsed().as_secs_f64());
            }
            if t.elapsed().as_secs_f64() > secs {
                println!("время вышло: проход не закончен");
                break 'time;
            }
            i += 1;
        }
        // невыполненные кусочки — прочь, если урон от этого не меняется
        seq = m.clean(&base, &lib, &seq, fill);
        m.pad(&base, &lib, &mut seq, fill);
        println!("проход {} кончен: {cur:.0} {:+.2}%  ({:.0} с)", if full { "полный" } else { "короткий" }, pct(cur), t.elapsed().as_secs_f64());
        let gained = cur > before * (1.0 + 1e-9);
        if full && !gained {
            println!("местный оптимум по замене, вставке, удалению и обмену");
            break;
        }
        // короткий список — пока улучшает; потом снова весь пул
        full = !full && !gained;
        list = if full {
            all.clone()
        } else {
            let s: BTreeSet<u16> = ranked.iter().flat_map(|r| r.iter().take(short)).chain(&seq).copied().collect();
            s.into_iter().collect()
        };
    }
    seq = m.clean(&base, &lib, &seq, fill);
    println!("\nлучшая: {cur:.0}  {:+.2}% к конфигу; проб {tried}, {:.0} с\n{}", pct(cur), t.elapsed().as_secs_f64(), show(&seq));
    let (frames, _) = places(&m.roots(&with_seq(&m, &base, seq.clone(), fill)).swap_remove(0));
    println!("начала, с: {}", frames.iter().map(|f| format!("{:.1}", *f as f64 / 60.0)).collect::<Vec<_>>().join(" "));
    if check > 0 && rot > 0 {
        let c = m.check(check);
        let b = c.fight(&src).expect("fight");
        let s0 = c.stats(&b);
        println!("проверка, {check} других раскладов: конфиг {:.0} ± {:.0}", s0.mean, s0.se);
        for (what, q) in [("начало", &first), ("итог", &seq)] {
            let s = c.stats(&c.with(&b, &lib, q, fill));
            let (p, e) = s.versus(&s0);
            println!("  {what}: {:.0} ± {:.0}, {p:+.2} ± {e:.2}% к конфигу; худший {:.0}, все ротации в {} из {check}", s.mean, s.se, s.min, s.whole);
        }
    }
    // программы кусочков — из текста пула
    let progs: HashMap<&str, &str> =
        text.lines().filter_map(|l| l.split('#').next().unwrap().trim().split_once(':')).map(|(n, p)| (n.trim(), p.trim().trim_end_matches(';'))).collect();
    if let Some(p) = out {
        let mut keep: Vec<u16> = Vec::new();
        for k in seq.iter().copied().chain([fill]).chain(ranked.iter().flat_map(|r| r.iter().take(top)).copied()) {
            // в пуле бывают разные имена одной программы: своя у ротации остаётся, повтор — нет
            if !keep.contains(&k) && (seq.contains(&k) || k == fill || keep.iter().all(|&x| progs[name(x)] != progs[name(k)])) {
                keep.push(k);
            }
        }
        let body: String = keep.iter().map(|&k| format!("{}: {}\n", name(k), progs[name(k)])).collect();
        std::fs::write(&p, body).expect("write -o");
        println!("отобрано {} кусочков — {p}", keep.len());
    }
    if let Some(p) = replay {
        let head: Vec<&str> = src.lines().take_while(|l| !l.starts_with("active")).collect();
        let active = src.lines().find(|l| l.starts_with("active")).expect("active");
        let body: String = seq.iter().map(|&k| format!("{};\n", progs[name(k)])).collect();
        std::fs::write(&p, format!("{}\n{active}\n{body}", head.join("\n"))).expect("write -replay");
        println!("ротация записана в {p}");
    }
}
