//! Лучшие артефакты отряда при заданной ротации: подъём по ходам (docs/v1.md, «Правила KQMS»).
//!
//! `artsearch ротация.txt [-energy от,до,k] [-check k] [-starts n] [-er имя=k,…] [-o сборка.txt]`
//!
//! Ротация — конфиг с программой, как у `score`; оружие и сеты — его. Мера — бой ровно в 6
//! ротаций, среднее по `k` раскладам энергии противника и атак (по умолчанию 480–720 кадров, 32).
//! Ходы: свободный ролл из одного сабстата в другой; смена основного стата песков, кубка или
//! короны (лишние роллы, если их больше предела, переходят в один сабстат — все варианты).
//! Каждый шаг пробует все ходы всех героев и берёт лучший; конец — когда ни один не улучшает.
//! `-er tsaritsa=3,danica=7` — свободных роллов ВЭ у этих героев ровно столько, песков ВЭ нет: лучшая
//! сборка при заданном ВЭ (ход боя зависит от сборки почти только через него, docs/rotation-space.md).
//! `-starts n` — ещё `n` подъёмов от случайных сборок (основные статы и роллы наугад); итог —
//! лучший из всех. `-check` — итог и начало ещё на `k` раскладах, которых подъём не видел. Это эвристика: местный
//! оптимум, не доказательство.

use std::time::Instant;

use ananke::sim::measure::{FAILED, Measure, SEARCH_SEED};
use pronoia::build::{Art, Squad};
use pronoia::kqms::{CIRCLET, FREE, GOBLET, SANDS, sub};
use rayon::prelude::*;

fn moves(a: &Art) -> Vec<Art> {
    let mut out = Vec::new();
    for i in 0..10 {
        for j in 0..10 {
            if i != j && a.free[i] > 0 && a.free[j] < a.cap(j) {
                let mut b = *a;
                b.free[i] -= 1;
                b.free[j] += 1;
                out.push(b);
            }
        }
    }
    let mut mains = Vec::new();
    for s in 0..SANDS.len() as u8 {
        mains.push(Art { sands: s, ..*a });
    }
    for g in 0..GOBLET.len() as u8 {
        mains.push(Art { goblet: g, ..*a });
    }
    for c in 0..CIRCLET.len() as u8 {
        mains.push(Art { circlet: c, ..*a });
    }
    for m in mains {
        if m == *a {
            continue;
        }
        if m.valid() {
            out.push(m);
            continue;
        }
        // лишние роллы — в один сабстат, где есть место
        let mut base = m;
        let mut extra = 0;
        for i in 0..10 {
            let c = base.cap(i);
            if base.free[i] > c {
                extra += base.free[i] - c;
                base.free[i] = c;
            }
        }
        for j in 0..10 {
            let mut b = base;
            if b.free[j] + extra <= b.cap(j) {
                b.free[j] += extra;
                out.push(b);
            }
        }
    }
    out
}

/// Случайная сборка по KQMS: основные статы и свободные роллы наугад.
fn random(seed: u64) -> Art {
    let mut x = seed;
    let mut next = |n: usize| {
        x = ananke::sim::data::mix(x.wrapping_add(0x9E37_79B9_7F4A_7C15));
        (x % n as u64) as usize
    };
    let mut a = Art { sands: next(SANDS.len()) as u8, goblet: next(GOBLET.len()) as u8, circlet: next(CIRCLET.len()) as u8, free: [0; 10] };
    let mut left = FREE;
    while left > 0 {
        let i = next(10);
        if a.free[i] < a.cap(i) {
            a.free[i] += 1;
            left -= 1;
        }
    }
    a
}

/// Сборка с `k` свободными роллами ВЭ: лишние роллы — в крит. шанс, крит. урон, атаку; недостающие —
/// оттуда же в обратном порядке.
fn with_er(a: &Art, k: u8) -> Art {
    let i = |s: &str| sub(s).expect("substat");
    let (er, order) = (i("er"), ["cr", "cd", "atk%", "atk", "em", "hp%", "hp", "def%", "def"].map(i));
    let mut b = *a;
    if SANDS[b.sands as usize] == "er" {
        b.sands = SANDS.iter().position(|s| *s == "atk%").expect("sands") as u8;
    }
    b.free[er] = 0;
    // при смене песков предел мог уменьшиться
    (0..10).for_each(|j| b.free[j] = b.free[j].min(b.cap(j)));
    b.free[er] = k;
    let sum = |b: &Art| b.free.iter().sum::<u8>();
    while sum(&b) > FREE {
        let j = *order.iter().rev().find(|&&j| b.free[j] > 0).expect("rolls");
        b.free[j] -= 1;
    }
    while sum(&b) < FREE {
        let j = *order.iter().find(|&&j| b.free[j] < b.cap(j)).expect("room");
        b.free[j] += 1;
    }
    b
}

/// Подъём: лучший ход всех героев, пока улучшает.
fn climb(arts: &mut [Art], er: &[Option<u8>], score: &(dyn Fn(&[Art]) -> f64 + Sync), names: &[&str], t: &Instant, verbose: bool) -> (f64, usize) {
    let mut cur = score(arts);
    let mut tried = 0;
    loop {
        let all: Vec<(usize, Art)> = arts.iter().enumerate().flat_map(|(k, a)| {
                let ok = move |b: &Art| er[k].is_none_or(|e| b.free[sub("er").unwrap()] == e && SANDS[b.sands as usize] != "er");
                moves(a).into_iter().filter(ok).map(move |b| (k, b))
            }).collect();
        let base = arts.to_vec();
        let vals: Vec<f64> = all
            .par_iter()
            .map(|(k, b)| {
                let mut x = base.clone();
                x[*k] = *b;
                score(&x)
            })
            .collect();
        tried += all.len();
        let best = (0..all.len()).max_by(|&a, &b| vals[a].partial_cmp(&vals[b]).unwrap()).unwrap();
        if vals[best] <= cur * (1.0 + 1e-9) {
            return (cur, tried);
        }
        let (k, b) = all[best];
        cur = vals[best];
        if verbose {
            println!("  {cur:.1}  {}: {}  ({:.0} с, проб {tried})", names[k], b.show(), t.elapsed().as_secs_f64());
        }
        arts[k] = b;
    }
}

fn main() {
    ananke::init_threads();
    let (mut energy, mut check, mut out, mut starts) = ((480i64, 720i64, 32u32), 300u32, None::<String>, 0u64);
    let mut fix: Option<String> = None;
    let mut files = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-energy" => {
                let v: Vec<i64> = args.next().expect("-energy").split(',').map(|x| x.parse().unwrap()).collect();
                energy = (v[0], v[1], v[2] as u32);
            }
            "-check" => check = args.next().and_then(|x| x.parse().ok()).expect("-check"),
            "-starts" => starts = args.next().and_then(|x| x.parse().ok()).expect("-starts"),
            "-er" => fix = args.next(),
            "-o" => out = args.next(),
            _ => files.push(a),
        }
    }
    let src = std::fs::read_to_string(&files[0]).expect("read rotation");
    let (squad, mut arts) = Squad::parse(&src).expect("builds");
    let m = Measure::new(9000, 6).energy(energy.0, energy.1, energy.2, SEARCH_SEED);
    let score = |m: &Measure, a: &[Art]| m.fight(&squad.text(a)).map_or(FAILED, |f| m.score(f));
    let f = |a: &[Art]| score(&m, a);
    let names: Vec<&str> = squad.at.iter().map(|x| x.0.as_str()).collect();
    let mut er: Vec<Option<u8>> = vec![None; names.len()];
    for x in fix.iter().flat_map(|f| f.split(',')) {
        let (n, k) = x.split_once('=').expect("-er имя=k");
        let i = names.iter().position(|y| *y == n).unwrap_or_else(|| panic!("no character {n}"));
        er[i] = Some(k.parse().expect("-er имя=k"));
    }
    let start = arts.clone();
    for (a, e) in arts.iter_mut().zip(&er) {
        if let Some(e) = e {
            *a = with_er(a, *e);
        }
    }
    let t = Instant::now();
    println!("герои: {}; начало {:.1}", names.join(", "), f(&arts));
    for (k, a) in arts.iter().enumerate() {
        println!("  {}: {}", names[k], a.show());
    }
    let (mut cur, mut tried) = climb(&mut arts, &er, &f, &names, &t, true);
    println!("от конфига: {cur:.1}");
    for s in 0..starts {
        let mut x: Vec<Art> = (0..arts.len() as u64).map(|k| random(s * 16 + k + 1)).collect();
        let x0 = f(&x);
        for (a, e) in x.iter_mut().zip(&er) {
            if let Some(e) = e {
                *a = with_er(a, *e);
            }
        }
        let (v, n) = climb(&mut x, &er, &f, &names, &t, false);
        tried += n;
        println!("старт {}: {x0:.1} → {v:.1}  ({:.0} с)  {}", s + 1, t.elapsed().as_secs_f64(), x.iter().map(|a| a.show()).collect::<Vec<_>>().join(" | "));
        if v > cur {
            cur = v;
            arts = x;
        }
    }
    println!("\nлучшая: {cur:.1}; проб {tried}, {:.0} с", t.elapsed().as_secs_f64());
    for (k, a) in arts.iter().enumerate() {
        println!("  {}: {}", names[k], a.show());
    }
    if check > 0 {
        let c = m.check(check);
        let stats = |a: &[Art]| c.stats(&c.fight(&squad.text(a)).expect("fight"));
        let (s0, s1) = (stats(&start), stats(&arts));
        let (p, e) = s1.versus(&s0);
        println!("проверка, {check} других раскладов: начало {:.0} ± {:.0}, итог {:.0} ± {:.0} ({p:+.2} ± {e:.2}%), все ротации в {}", s0.mean, s0.se, s1.mean, s1.se, s1.whole);
    }
    if let Some(p) = out {
        std::fs::write(&p, squad.text(&arts)).expect("write -o");
        println!("сборка записана в {p}");
    }
}
