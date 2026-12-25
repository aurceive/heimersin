//! Небольшое пространство ротаций целиком: дерево, где на каждом слое — выбор куска программы.
//!
//! `space config.txt space.txt -o out [-rot 6] [-free | -fixed | -energy от,до,k] [-beam n [-look r]]`
//!
//! Файл пространства:
//! ```text
//! before: программа до дерева            # можно не писать
//! layer 1                                # один слой; ниже — его варианты
//! s: yae skill:3; odette skill:2; danica skill, burst; anastasya ...
//! layer 5                                # ещё пять слоёв с одними вариантами
//! s: yae skill:3; ...
//! after: программа после дерева          # можно не писать
//! ```
//! Узел дерева — копия боя перед выбором, поэтому общее начало играется один раз. Из конфига
//! берутся отряд и сборка, его программа не нужна.
//!
//! `-free` — бесплатная энергия, `-fixed` — строгая, `-energy` — среднее по раскладам
//! (по умолчанию 480,720,8).
//!
//! `-beam n` — пространство, которое целиком не помещается. Начало — лучший лист с одним вариантом на
//! всех слоях или ротация самого конфига, если каждая её строка — вариант своего слоя. Потом проходы: на каждой глубине остаются `n` узлов с лучшей оценкой «урон − λ·время»,
//! λ — DPS лучшего найденного; и так, пока ответ растёт. Оценка снимается не сразу после выбора, а
//! после ещё `-look r` слоёв лучшего найденного (по умолчанию 1): сразу не видно, что ротация взяла в
//! долг у следующей — откаты, энергию, баффы. Лучший лист — программой в `out.txt`. Это эвристика.
//!
//! Без `-beam`: `out.json` — устройство, `out.bin` — f64: для каждой глубины 0..L урон и длина (с) к моменту
//! выбора в каждом узле, потом урон и длина всего боя в каждом листе. Порядок — первый слой старший.
//! Разбор — `tools/study/landscape.py`.

use std::io::Write;
use std::sync::Arc;
use std::time::Instant;

use ananke::gcsl;
use ananke::sim::eval::{Code, Fight, compile};
use pronoia::search::measure::Measure;
use rayon::prelude::*;

type Point = [f64; 2];

struct Space {
    m: Measure,
    layers: Vec<Arc<Vec<Arc<Code>>>>,
    after: Arc<Code>,
}

fn mean(v: impl Iterator<Item = Point>) -> Point {
    let (s, n) = v.fold(([0.0; 2], 0.0), |(s, n), p| ([s[0] + p[0], s[1] + p[1]], n + 1.0));
    [s[0] / n, s[1] / n]
}

/// Урон и время (с) к моменту выбора.
fn here(node: &[(Fight, bool)]) -> Point {
    mean(node.iter().map(|(f, _)| [f.sim.combat.total_damage, f.sim.f as f64 / 60.0]))
}

impl Space {
    fn root(&self, base: &Fight, before: &Arc<Code>) -> Vec<(Fight, bool)> {
        let start = |mut f: Fight| {
            let on = f.extend(before.clone(), self.m.d).expect("before");
            (f, on)
        };
        self.m.roots(base).into_iter().map(start).collect()
    }

    fn step(&self, node: &[(Fight, bool)], code: &Arc<Code>) -> Vec<(Fight, bool)> {
        node.iter()
            .map(|(f, alive)| {
                let mut g = f.clone();
                let on = *alive && g.extend(code.clone(), self.m.d).unwrap_or(false);
                (g, on)
            })
            .collect()
    }

    /// Урон и длина всего боя, когда дерево пройдено.
    fn end(&self, node: &[(Fight, bool)]) -> Point {
        mean(self.step(node, &self.after).into_iter().map(|(mut g, _)| {
            // программа кончилась: конец боя с хвостом
            let _ = self.m.play(&mut g);
            let (t, d) = g.sim.result();
            [d, t as f64 / 60.0]
        }))
    }

    /// Пучок: выборы лучшего листа, его DPS и сколько узлов сыграно.
    fn beam(&self, root: &[(Fight, bool)], width: usize, look: usize, (known, lam): (&[usize], f64)) -> (Vec<usize>, f64, usize) {
        let mut nodes = vec![(Vec::new(), root.to_vec())];
        let mut seen = 0;
        for (k, list) in self.layers.iter().enumerate() {
            let last = k + 1 == self.layers.len();
            let tries: Vec<(usize, usize)> = (0..nodes.len()).flat_map(|n| (0..list.len()).map(move |c| (n, c))).collect();
            seen += tries.len();
            let mut v: Vec<(f64, usize, usize)> = tries
                .par_iter()
                .map(|&(n, c)| {
                    let mut g = self.step(&nodes[n].1, &list[c]);
                    let to = (k + 1 + look).min(self.layers.len());
                    for (l, &c) in self.layers[k + 1..to].iter().zip(&known[k + 1..to]) {
                        g = self.step(&g, &l[c]);
                    }
                    let p = if to == self.layers.len() { self.end(&g) } else { here(&g) };
                    (if last { p[0] / p[1] } else { p[0] - lam * p[1] }, n, c)
                })
                .collect();
            v.sort_by(|a, b| b.0.total_cmp(&a.0));
            let path = |n: usize, c: usize| [nodes[n].0.as_slice(), &[c]].concat();
            if last {
                return (path(v[0].1, v[0].2), v[0].0, seen);
            }
            nodes = v[..width.min(v.len())].par_iter().map(|&(_, n, c)| (path(n, c), self.step(&nodes[n].1, &list[c]))).collect();
        }
        unreachable!("no layers")
    }

    /// Поддерево: точки узлов по глубинам, последняя — листья. `alive` — бой ещё идёт.
    fn walk(&self, k: usize, node: &[(Fight, bool)]) -> Vec<Vec<Point>> {
        if k == self.layers.len() {
            return vec![vec![here(node)], vec![self.end(node)]];
        }
        let sub = |code: &Arc<Code>| self.walk(k + 1, &self.step(node, code));
        let list: &Vec<Arc<Code>> = &self.layers[k];
        let kids: Vec<_> = if k < 3 { list.par_iter().map(sub).collect() } else { list.iter().map(sub).collect() };
        let mut out = vec![vec![here(node)]];
        for d in 0..kids[0].len() {
            out.push(kids.iter().flat_map(|x| x[d].iter().copied()).collect());
        }
        out
    }
}

fn main() {
    ananke::init_threads();
    let (mut beam, mut look) = (0usize, 1usize);
    let (mut files, mut out, mut rot, mut free, mut fixed, mut energy) = (Vec::new(), None, 6u32, false, false, None);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut val = || args.next().unwrap_or_else(|| panic!("{a} needs a value"));
        match a.as_str() {
            "-o" => out = Some(val()),
            "-rot" => rot = val().parse().expect("-rot"),
            "-beam" => beam = val().parse().expect("-beam"),
            "-look" => look = val().parse().expect("-look"),
            "-free" => free = true,
            "-fixed" => fixed = true,
            "-energy" => energy = Some(val()),
            _ => files.push(a),
        }
    }
    let out = out.expect("-o");
    let src = std::fs::read_to_string(&files[0]).expect("read config");
    let text = std::fs::read_to_string(&files[1]).expect("read space");
    let code = |p: &str| {
        let (_, b) = gcsl::parse(&format!("{};", p.trim().trim_end_matches(';'))).unwrap_or_else(|e| panic!("{p}: {e:?}"));
        compile(&b)
    };
    let none = || compile(&gcsl::parse("").expect("empty program").1);
    let (mut before, mut after) = (none(), none());
    let mut groups: Vec<(usize, Vec<(String, String)>)> = Vec::new();
    for l in text.lines().map(|l| l.split('#').next().unwrap().trim()).filter(|l| !l.is_empty()) {
        if let Some(n) = l.strip_prefix("layer ") {
            groups.push((n.trim().parse().expect("layer n"), vec![]));
            continue;
        }
        let (name, p) = l.split_once(':').expect("name: program");
        match name.trim() {
            "before" => before = code(p),
            "after" => after = code(p),
            n => groups.last_mut().expect("layer n").1.push((n.to_string(), p.trim().to_string())),
        }
    }
    let mut layers = Vec::new();
    let mut names: Vec<Vec<&str>> = Vec::new();
    let mut progs = Vec::new();
    for (n, alts) in &groups {
        let codes = Arc::new(alts.iter().map(|a| code(&a.1)).collect::<Vec<_>>());
        for _ in 0..*n {
            layers.push(codes.clone());
            names.push(alts.iter().map(|a| a.0.as_str()).collect());
            progs.push(alts);
        }
    }
    let m = Measure::new(2400 * rot as i32, rot).with_energy_arg(energy.as_deref(), fixed || free, 8);
    let head: Vec<&str> = src.lines().take_while(|l| !l.starts_with("active")).collect();
    let active = src.lines().find(|l| l.starts_with("active")).expect("active");
    let mut base = m.fight(&format!("{}\n{active}\n", head.join("\n"))).expect("fight");
    if free {
        (base.sim.energy.start, base.sim.energy.end, base.sim.energy.amount) = (60, 61, 100);
    }
    let energy = if free { "бесплатная энергия".into() } else { m.name() };
    let space = Space { m, layers, after };
    let root = space.root(&base, &before);
    let t = Instant::now();
    if beam > 0 {
        let show = |path: &[usize]| path.iter().enumerate().map(|(k, &c)| names[k][c]).collect::<Vec<_>>().join(" ");
        let same = names.iter().map(|l| l.len()).min().unwrap();
        let dps = |path: &[usize]| {
            let p = space.end(&space.layers.iter().zip(path).fold(root.clone(), |g, (l, &c)| space.step(&g, &l[c])));
            p[0] / p[1]
        };
        let v: Vec<f64> = (0..same).into_par_iter().map(|c| dps(&vec![c; space.layers.len()])).collect();
        let c = (0..same).max_by(|&a, &b| v[a].total_cmp(&v[b])).unwrap();
        let mut best = (vec![c; space.layers.len()], v[c]);
        let bare = |l: &str| l.trim().trim_end_matches(';').to_string();
        let own: Vec<String> = src.lines().skip_while(|l| !l.starts_with("active")).skip(1).map(bare).filter(|l| !l.is_empty()).collect();
        let path: Option<Vec<usize>> = own.iter().zip(&progs).map(|(l, alts)| alts.iter().position(|a| bare(&a.1) == *l)).collect();
        if let Some(path) = path.filter(|p| own.len() == progs.len() && p.len() == progs.len()) {
            let v = dps(&path);
            if v > best.1 {
                best = (path, v);
            }
        }
        println!("{energy}; начало {:.0} DPS, {:.1} с: {}", best.1, t.elapsed().as_secs_f64(), show(&best.0));
        loop {
            let (path, dps, seen) = space.beam(&root, beam, look, (&best.0, best.1));
            println!("пучок {beam}, вперёд {look}: {dps:.0} DPS, узлов {seen}, {:.1} с: {}", t.elapsed().as_secs_f64(), show(&path));
            if dps <= best.1 * (1.0 + 1e-9) {
                break;
            }
            best = (path, dps);
        }
        let body: String = best.0.iter().enumerate().map(|(k, &c)| format!("{};\n", progs[k][c].1.trim_end_matches(';'))).collect();
        std::fs::write(format!("{out}.txt"), format!("{}\n{active}\n{body}", head.join("\n"))).expect("write");
        return;
    }
    let pts = space.walk(0, &root);
    let mut w = std::io::BufWriter::new(std::fs::File::create(format!("{out}.bin")).expect("create"));
    for p in pts.iter().flatten().flatten() {
        w.write_all(&p.to_le_bytes()).expect("write");
    }
    w.flush().expect("write");
    let q: Vec<String> = names.iter().map(|l| format!("[{}]", l.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(", "))).collect();
    std::fs::write(format!("{out}.json"), format!("{{\"layers\": [{}]}}\n", q.join(", "))).expect("write");
    let leaves = pts.last().unwrap();
    let best = leaves.iter().map(|p| p[0] / p[1]).fold(0.0, f64::max);
    println!("{energy}; листьев {}, лучший {best:.0} DPS, {:.1} с", leaves.len(), t.elapsed().as_secs_f64());
}
