//! Генератор кусочков (метод людей): для каждого героя — последовательности его действий из
//! словаря (`actions` в библиотеке эффектов), замер вклада каждой в обстановке боя и отбор тех,
//! кого никто не превосходит по всем признакам сразу.
//!
//! `genpieces config.txt [-lib каталог] [-o pieces.txt] [-depth n] [-beam k] [-keep m]
//!  [-tail кадров] [-ctx n] [-field кадров] [-pos x,y] [-eval pieces.txt]`
//!
//! С `-eval` кусочки из файла (например, ручные) меряются теми же пробами и сравниваются с
//! фронтом героя: кто из сгенерированных их превосходит.
//!
//! **Обстановка.** Бой ротации из конфига; места, где на поле выходит герой (до `-ctx` штук,
//! равномерно по бою). Ресурсы героя в обстановке восполняются: энергия полная, навык и взрыв
//! откатились — расход ресурсов виден в признаках. Кусочек идёт с этого места, потом смена на
//! следующего героя, и бой идёт ещё `-tail` кадров без действий.
//!
//! **Признаки** (среднее по обстановкам; кусочек годен, если в каждой прошёл целиком):
//! - время на поле (меньше — лучше);
//! - свой урон за кусочек и хвост;
//! - кадры эффектов героя у других (по записям библиотеки: получатели отряд, другие, враг; у
//!   постоянного модификатора — кадры его условия-статуса);
//! - нанесения стихий по стихии, на поле и вне поля;
//! - остаток своих статусов к смене (например, окно повторного навыка);
//! - ресурсы к смене: заряды и откат навыка, энергия.
//!
//! **Перебор** — по длине: к каждой оставленной последовательности по действию из словаря (две
//! обычные атаки подряд не ставятся). На каждой длине у каждого набора использованных
//! не-атакующих действий остаются лучшие по Парето, не больше `-beam` (по урону в секунду на
//! поле). В конце у героя — фронт Парето по всем признакам, не больше `-keep` кусочков: лучшие
//! по каждому признаку в секунду на поле, потом по своему урону в секунду.
//!
//! С `-pos x,y` у каждой последовательности есть и вариант с позиции (x, y): `set_player_pos` до
//! и возврат в (0, 0) после.

use std::collections::{BTreeMap, BTreeSet};

use ananke::effects::{Effect, load_dir};
use ananke::sim::eval::Fight;
use ananke::sim::pieces::Pieces;
use ananke::sim::run::Step;
use ananke::sim::types::Action;
use rayon::prelude::*;

struct Opts {
    depth: usize,
    beam: usize,
    keep: usize,
    tail: i32,
    ctx: usize,
    field: i32,
    pos: Option<(f64, f64)>,
}

/// Что считать у героя: модификатор и у кого.
#[derive(Clone)]
enum On {
    /// У других героев (кадры × число других с ним).
    Others,
    /// У врага.
    Enemy,
    /// У себя (кадры × число других: условие постоянного модификатора отряду).
    OwnerForTeam,
}

struct Character {
    c: usize,
    key: String,
    /// Имя в программе: ключ героя.
    name: String,
    tokens: Vec<String>,
    tracks: Vec<(String, On)>,
    /// Свои статусы с конечным сроком: остаток к смене.
    own: Vec<String>,
}

#[derive(Clone)]
struct Cand {
    seq: Vec<usize>,
    pos: bool,
    /// Признаки: [0] — время на поле (меньше — лучше), остальные — больше лучше.
    v: Vec<f64>,
}

fn main() {
    ananke::init_threads();
    let mut eval_file: Option<String> = None;
    let mut o = Opts { depth: 16, beam: 4, keep: 8, tail: 1260, ctx: 3, field: 1200, pos: None };
    let (mut lib_dir, mut out) = (concat!(env!("CARGO_MANIFEST_DIR"), "/../ananke/data/effects").to_string(), None);
    let mut files = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut num = |n: &str| args.next().and_then(|x| x.parse::<i64>().ok()).unwrap_or_else(|| panic!("{n}"));
        match a.as_str() {
            "-depth" => o.depth = num("-depth") as usize,
            "-beam" => o.beam = num("-beam") as usize,
            "-keep" => o.keep = num("-keep") as usize,
            "-tail" => o.tail = num("-tail") as i32,
            "-ctx" => o.ctx = num("-ctx") as usize,
            "-field" => o.field = num("-field") as i32,
            "-lib" => lib_dir = args.next().expect("-lib"),
            "-o" => out = args.next(),
            "-eval" => eval_file = args.next(),
            "-pos" => {
                let s = args.next().expect("-pos");
                let (x, y) = s.split_once(',').expect("-pos x,y");
                o.pos = Some((x.trim().parse().unwrap(), y.trim().parse().unwrap()));
            }
            _ => files.push(a),
        }
    }
    let src = std::fs::read_to_string(&files[0]).expect("read config");
    let lib = load_dir(std::path::Path::new(&lib_dir)).expect("library");
    let flags = ananke::sim::Flags { mean_crit: true, expected_hit_energy: true, honor_ends_on_swap: true, anastasya_live: true, ..Default::default() };
    let mut base = ananke::sim::trace::new_fight_with(&src, false, flags).expect("fight");
    base.sim.flags.damage_mode = false;
    base.sim.flags.skip_invalid = true;
    let n = base.sim.chars.len();
    let characters: Vec<Character> = (0..n).map(|c| character(&base, &lib, c)).collect();
    let contexts = contexts(&base, o.ctx);
    let mut text = String::from(
        "# Кусочки, сгенерированные `genpieces` по словарю действий и записям библиотеки эффектов.\n# Признаки: поле — секунды на поле; урон — свой за кусочек и хвост; дальше — кадры эффектов у других, нанесения, ресурсы.\n",
    );
    let mut filler = String::new();
    let mut best_rate = 0.0;
    for h in &characters {
        let ctx = &contexts[h.c];
        if ctx.is_empty() {
            println!("{}: в бою ротации из конфига не выходит на поле — пропуск", h.key);
            continue;
        }
        let t = std::time::Instant::now();
        let (names, all, evals) = search(&base, h, &characters, ctx, &o);
        let front = pareto(&all);
        let kept = select(&front, o.keep);
        println!(
            "\n{} ({}): словарь {} действий, обстановок {}, проб {evals}, годных {}, фронт {}, оставлено {} ({:.1} с)",
            h.key,
            h.name,
            h.tokens.len(),
            ctx.len(),
            all.len(),
            front.len(),
            kept.len(),
            t.elapsed().as_secs_f64()
        );
        if let Some(ef) = &eval_file {
            let et = std::fs::read_to_string(ef).expect("read -eval");
            let el = Pieces::parse(&base.sim, &et, i32::MAX).expect("-eval pieces");
            for (line, p) in et.lines().filter_map(|l| l.split('#').next().unwrap().trim().split_once(':').map(|x| (x.0.trim().to_string(), x.1.trim().to_string()))).zip(el.list.iter()) {
                if p.char != h.c {
                    continue;
                }
                let next = &characters[(h.c + 1) % characters.len()];
                let probe_src = format!("{}; {} swap;", line.1, next.name);
                let (_, block) = ananke::gcsl::parse(&probe_src).expect("parse");
                let code = ananke::sim::eval::compile(&block);
                let mut sum: Option<Vec<f64>> = None;
                for c in ctx.iter() {
                    match probe(c, h, &code, &base, o.tail) {
                        None => {
                            sum = None;
                            break;
                        }
                        Some(v) => sum = Some(match sum { None => v, Some(s) => s.iter().zip(&v).map(|(a, b)| a + b).collect() }),
                    }
                }
                match sum {
                    None => println!("  ручной {}: не прошёл целиком хотя бы в одной обстановке", line.0),
                    Some(s) => {
                        let v: Vec<f64> = s.into_iter().map(|x| x / ctx.len() as f64).collect();
                        let by: Vec<String> = kept.iter().filter(|&&k| dominates(&front[k].v, &v)).map(|&k| format!("{}-g{}", h.key, kept.iter().position(|&x| x == k).unwrap() + 1)).collect();
                        let any = all.iter().filter(|c| dominates(&c.v, &v)).count();
                        println!("  ручной {}: {}\n      превосходят: из оставленных {:?}, из всех годных {any}", line.0, describe(&names, &v), by);
                    }
                }
            }
        }
        text.push_str(&format!("\n# {}\n", h.key));
        for (i, k) in kept.iter().enumerate() {
            let p = &front[*k];
            let name = format!("{}-g{}", h.key, i + 1);
            let prog = program(h, &p.seq, p.pos, &o);
            let desc = describe(&names, &p.v);
            println!("  {name}: {prog}\n      {desc}");
            text.push_str(&format!("# {desc}\n{name}: {prog}\n"));
        }
        // заполнитель: чистая атака героя с лучшим уроном в секунду на поле
        if let Some(a) = h.tokens.iter().filter(|t| t.starts_with("attack:")).max_by_key(|t| t[7..].parse::<i32>().unwrap_or(0)) {
            let p = all.iter().find(|x| x.seq.len() == 1 && h.tokens[x.seq[0]] == *a && !x.pos);
            if let Some(p) = p {
                let rate = p.v[1] / p.v[0].max(1.0);
                let name = format!("{}-fill", h.key);
                text.push_str(&format!("{name}: {} {a}\n", h.name));
                if rate > best_rate {
                    best_rate = rate;
                    filler = name;
                }
            }
        }
    }
    text.push_str(&format!("\n# заполнитель для `cycles -filler`: {filler}\n"));
    println!("\nзаполнитель: {filler}");
    if let Some(p) = out {
        std::fs::write(&p, text).expect("write");
        println!("записано в {p}");
    }
}

/// Словарь и что считать у героя по библиотеке.
fn character(base: &Fight, lib: &ananke::effects::File, c: usize) -> Character {
    let key = base.sim.chars[c].key.clone();
    let n = base.sim.chars.len();
    let raw = lib.actions.get(&key).cloned().unwrap_or_else(|| {
        let hits = base.sim.chars[c].normal_hit_num;
        vec!["attack:1".into(), format!("attack:{hits}"), "skill".into(), "burst".into()]
    });
    let mut tokens = Vec::new();
    for t in raw {
        if t.contains("$other") {
            for o in (0..n).filter(|&o| o != c) {
                tokens.push(t.replace("$other", &(o + 1).to_string()));
            }
        } else {
            tokens.push(t);
        }
    }
    let mine: Vec<&Effect> = lib.effect.iter().filter(|e| e.owner_key() == key && !e.id.starts_with('~')).collect();
    let by_id: BTreeMap<&str, &Effect> = mine.iter().map(|e| (e.id.as_str(), *e)).collect();
    let mut tracks: Vec<(String, On)> = Vec::new();
    let mut own = Vec::new();
    for e in &mine {
        let on = match e.target.as_str() {
            "team" | "others" => On::Others,
            "enemy" => On::Enemy,
            _ => {
                if e.duration > 0 {
                    own.push(e.id.clone());
                }
                continue;
            }
        };
        if e.duration >= 0 {
            tracks.push((e.id.clone(), on));
        } else {
            // постоянный модификатор: считаются кадры его условия-статуса
            for g in &e.condition {
                if let Some(gate) = by_id.get(g.as_str()) {
                    let on = if gate.target == "owner" { On::OwnerForTeam } else { On::Others };
                    tracks.push((gate.id.clone(), on));
                }
            }
        }
    }
    let mut seen = BTreeSet::new();
    tracks.retain(|t| seen.insert(t.0.clone()));
    Character { c, key: key.clone(), name: key, tokens, tracks, own }
}

/// Места выхода героев на поле в бою ротации из конфига — бой ждёт действия, и конфиг даёт смену
/// на героя (или первое действие боя): по герою до `k`, равномерно.
fn contexts(base: &Fight, k: usize) -> Vec<Vec<Fight>> {
    let n = base.sim.chars.len();
    let mut all: Vec<Vec<Fight>> = vec![Vec::new(); n];
    let mut f = base.clone();
    let mut first = true;
    loop {
        match f.sim.run_phases().expect("config fight") {
            Step::Await => {
                let snap = f.clone();
                let next = f.vm.resume(&mut f.sim).expect("config program");
                if let Some(a) = &next {
                    if a.action == Action::Swap {
                        all[a.char].push(snap);
                    } else if first {
                        all[f.sim.player.active].push(snap);
                    }
                    first = false;
                }
                f.sim.input(next).expect("input");
            }
            Step::Frame => f.frame().expect("frame"),
            Step::End => break,
        }
    }
    all.into_iter()
        .map(|v| {
            if v.len() <= k {
                return v;
            }
            (0..k).map(|i| v[i * (v.len() - 1) / (k - 1).max(1)].clone()).collect()
        })
        .collect()
}

fn program(h: &Character, seq: &[usize], pos: bool, o: &Opts) -> String {
    let acts: Vec<&str> = seq.iter().map(|&i| h.tokens[i].as_str()).collect();
    let body = format!("{} {}", h.name, acts.join(", "));
    match (pos, o.pos) {
        (true, Some((x, y))) => format!("set_player_pos({x}, {y}); {body}; set_player_pos(0, 0)"),
        _ => body,
    }
}

/// Перебор по длине с пучком на каждом наборе не-атакующих действий.
fn search(base: &Fight, h: &Character, characters: &[Character], ctx: &[Fight], o: &Opts) -> (Vec<String>, Vec<Cand>, usize) {
    let names = feature_names(h, base);
    let next = (h.c + 1) % characters.len();
    let mut all: Vec<Cand> = Vec::new();
    let mut evals = 0;
    let poss: Vec<bool> = if o.pos.is_some() { vec![false, true] } else { vec![false] };
    let mut layer: Vec<(Vec<usize>, bool)> =
        (0..h.tokens.len()).flat_map(|t| poss.iter().map(move |&p| (vec![t], p))).collect();
    for _ in 0..o.depth {
        evals += layer.len() * ctx.len();
        let got: Vec<Cand> = layer
            .par_iter()
            .filter_map(|(seq, pos)| probe_all(base, h, &characters[next], ctx, seq, *pos, o).map(|v| Cand { seq: seq.clone(), pos: *pos, v }))
            .filter(|c| c.v[0] <= o.field as f64)
            .collect();
        // пучок: по набору не-атакующих действий — фронт, не больше beam
        let mut groups: BTreeMap<(Vec<usize>, bool), Vec<Cand>> = BTreeMap::new();
        for c in &got {
            let mut k: Vec<usize> = c.seq.iter().copied().filter(|&t| !h.tokens[t].starts_with("attack")).collect();
            k.sort();
            groups.entry((k, c.pos)).or_default().push(c.clone());
        }
        let mut keep: Vec<Cand> = Vec::new();
        for (_, g) in groups {
            let mut f = pareto(&g);
            f.sort_by(|a, b| rate(b).partial_cmp(&rate(a)).unwrap());
            f.truncate(o.beam);
            keep.extend(f);
        }
        all.extend(got);
        layer = keep
            .iter()
            .flat_map(|c| {
                let last_attack = h.tokens[*c.seq.last().unwrap()].starts_with("attack");
                (0..h.tokens.len())
                    .filter(move |&t| !(last_attack && h.tokens[t].starts_with("attack")))
                    .map(move |t| ([c.seq.clone(), vec![t]].concat(), c.pos))
            })
            .collect();
        if layer.is_empty() {
            break;
        }
    }
    (names, all, evals)
}

fn rate(c: &Cand) -> f64 {
    c.v[1] / c.v[0].max(1.0)
}

fn feature_names(h: &Character, base: &Fight) -> Vec<String> {
    let mut v = vec!["поле".to_string(), "урон".to_string()];
    for (k, _) in &h.tracks {
        v.push(k.clone());
    }
    for e in elements(base) {
        v.push(format!("{e} на поле"));
        v.push(format!("{e} вне поля"));
    }
    for k in &h.own {
        v.push(format!("остаток {k}"));
    }
    v.extend(["заряды навыка".into(), "−откат навыка".into(), "энергия".into()]);
    v
}

fn elements(base: &Fight) -> Vec<String> {
    let mut v: Vec<String> = base.sim.chars.iter().map(|c| format!("{:?}", c.element).to_lowercase()).collect();
    v.sort();
    v.dedup();
    v
}

/// Среднее признаков по обстановкам; `None`, если хоть в одной кусочек не прошёл целиком.
fn probe_all(base: &Fight, h: &Character, next: &Character, ctx: &[Fight], seq: &[usize], pos: bool, o: &Opts) -> Option<Vec<f64>> {
    let prog = program(h, seq, pos, o);
    let text = format!("p: {prog}");
    let probe_src = format!("{prog}; {} swap;", next.name);
    // программа кусочка должна разбираться как кусочек (действия одного героя)
    let lib = match Pieces::parse(&base.sim, &text, i32::MAX) {
        Ok(l) => l,
        Err(e) => {
            if std::env::var("DEBUG").is_ok() {
                eprintln!("{text}: {e}");
            }
            return None;
        }
    };
    drop(lib);
    let (_, block) = ananke::gcsl::parse(&probe_src).ok()?;
    let code = ananke::sim::eval::compile(&block);
    let mut sum: Option<Vec<f64>> = None;
    for c in ctx {
        let v = probe(c, h, &code, base, o.tail)?;
        sum = Some(match sum {
            None => v,
            Some(s) => s.iter().zip(&v).map(|(a, b)| a + b).collect(),
        });
    }
    sum.map(|s| s.into_iter().map(|x| x / ctx.len() as f64).collect())
}

fn probe(ctx: &Fight, h: &Character, code: &Code, base: &Fight, tail: i32) -> Option<Vec<f64>> {
    match probe_r(ctx, h, code, base, tail) {
        Ok(v) => v,
        Err(e) => {
            if std::env::var("DEBUG").is_ok() {
                eprintln!("{}: {e}", h.key);
            }
            None
        }
    }
}

type Code = std::sync::Arc<ananke::sim::eval::Code>;

fn probe_r(ctx: &Fight, h: &Character, code: &Code, base: &Fight, tail: i32) -> Result<Option<Vec<f64>>, String> {
    let mut f = ctx.clone();
    let c = h.c;
    // ресурсы героя восполнены
    f.sim.chars[c].energy = f.sim.chars[c].energy_max;
    for a in [Action::Skill, Action::Burst] {
        for _ in 0..6 {
            f.sim.char_reset_cd(c, a);
        }
    }
    f.sim.flags.skip_waiting_after = 300;
    f.plan = None;
    f.free = None;
    f.vm = ananke::sim::eval::Vm::new(code.clone());
    f.sim.attach_applications();
    f.sim.duration = f64::INFINITY;
    let start = f.sim.f;
    let dropped0 = f.sim.dropped;
    let d0 = f.sim.char_damage.get(c).copied().unwrap_or(0.0);
    let others = f.sim.chars.len() - 1;
    let mut tracks = vec![0.0; h.tracks.len()];
    let mut swap_at: Option<i32> = None;
    // на поле ли уже герой кусочка (в обстановке бой ждёт смены на него)
    let mut on = f.sim.player.active == c;
    let mut res = (0.0, 0.0, 0.0);
    let mut own = vec![0.0; h.own.len()];
    loop {
        let s = f.to_boundary()?;
        let now = f.sim.f;
        if !on && f.sim.player.active == c {
            on = true;
        }
        if on && swap_at.is_none() && f.sim.player.active != c {
            swap_at = Some(now);
            let ch = &f.sim.chars[c];
            res = (f.sim.char_charges(c, Action::Skill) as f64, -(f.sim.char_cooldown(c, Action::Skill) as f64), ch.energy);
            for (i, k) in h.own.iter().enumerate() {
                own[i] = ch.mods.iter().find(|m| &m.key == k && m.active(now)).map(|m| (m.expiry() - now).max(0) as f64).unwrap_or(0.0);
            }
        }
        for (i, (k, on)) in h.tracks.iter().enumerate() {
            tracks[i] += match on {
                On::Others => f.sim.chars.iter().enumerate().filter(|(j, ch)| *j != c && ch.mods.iter().any(|m| &m.key == k && m.active(now))).count() as f64,
                On::Enemy => f.sim.combat.enemies.iter().filter(|e| e.mods.iter().any(|m| &m.key == k && m.active(now))).count() as f64,
                On::OwnerForTeam => {
                    if f.sim.chars[c].mods.iter().any(|m| &m.key == k && m.active(now)) {
                        others as f64
                    } else {
                        0.0
                    }
                }
            };
        }
        if s == Step::End || swap_at.is_some_and(|t| now >= t + tail) {
            break;
        }
        if now - start > 60 * 60 {
            return Err("piece longer than a minute".into());
        }
        f.frame()?;
    }
    let Some(swap_at) = swap_at else { return Err("no swap".into()) };
    // кусочек прошёл целиком: ни одно действие не пропущено
    if f.sim.dropped != dropped0 {
        if std::env::var("DEBUG").is_ok() {
            eprintln!("{}: dropped {}", h.key, f.sim.dropped - dropped0);
        }
        return Ok(None);
    }
    let lines = &f.sim.trace.as_ref().unwrap().lines;
    let mut v = vec![(swap_at - start) as f64, f.sim.char_damage.get(c).copied().unwrap_or(0.0) - d0];
    v.extend(tracks);
    let els = elements(base);
    let mut apps = vec![0.0; 2 * els.len()];
    for l in lines.iter().filter(|l| l.contains("\"ev\":\"apply\"")) {
        let x: serde_json::Value = serde_json::from_str(l).map_err(|e| e.to_string())?;
        if x["char"].as_str() != Some(h.key.as_str()) || x["durability"].as_f64().unwrap_or(0.0) <= 0.0 {
            continue;
        }
        let Some(e) = els.iter().position(|e| x["ele"].as_str() == Some(e.as_str())) else { continue };
        let off = !x["onfield"].as_bool().unwrap_or(true);
        apps[2 * e + off as usize] += 1.0;
    }
    v.extend(apps);
    v.extend(own);
    v.extend([res.0, res.1, res.2]);
    Ok(Some(v))
}

/// `a` не хуже `b` во всём и лучше хоть в чём-то.
fn dominates(a: &[f64], b: &[f64]) -> bool {
    let eps = 1e-9;
    let mut better = false;
    for (i, (x, y)) in a.iter().zip(b).enumerate() {
        let (x, y) = if i == 0 { (-x, -y) } else { (*x, *y) };
        if x < y - eps * y.abs().max(1.0) {
            return false;
        }
        if x > y + eps * y.abs().max(1.0) {
            better = true;
        }
    }
    better
}

fn pareto(v: &[Cand]) -> Vec<Cand> {
    let mut out: Vec<Cand> = Vec::new();
    for c in v {
        if v.iter().any(|d| dominates(&d.v, &c.v)) {
            continue;
        }
        // равные по признакам — один (самый короткий)
        if out.iter().any(|d| d.v.iter().zip(&c.v).all(|(a, b)| (a - b).abs() <= 1e-9 * b.abs().max(1.0))) {
            continue;
        }
        out.push(c.clone());
    }
    out
}

/// До `m` кусочков фронта:
/// 1. кривая «время на поле → свой урон» (фронт по двум признакам) — до половины, равномерно по
///    времени, с самым сильным;
/// 2. лучшие по каждому признаку вклада в секунду на поле;
/// 3. остальные — по своему урону в секунду.
fn select(front: &[Cand], m: usize) -> Vec<usize> {
    let mut picked: Vec<usize> = Vec::new();
    let dims = front.first().map(|c| c.v.len()).unwrap_or(0);
    let mut curve: Vec<usize> = (0..front.len())
        .filter(|&k| !(0..front.len()).any(|j| front[j].v[0] <= front[k].v[0] && front[j].v[1] > front[k].v[1] || front[j].v[0] < front[k].v[0] && front[j].v[1] >= front[k].v[1]))
        .collect();
    curve.sort_by(|&a, &b| front[a].v[0].partial_cmp(&front[b].v[0]).unwrap());
    curve.dedup_by(|a, b| front[*a].v[0] == front[*b].v[0]);
    let half = m.div_ceil(2).min(curve.len());
    for i in 0..half {
        // от самого сильного (длинного) вниз, равномерно
        let k = curve[(curve.len() - 1) - i * (curve.len() - 1) / (half - 1).max(1)];
        if !picked.contains(&k) {
            picked.push(k);
        }
    }
    let mut order: Vec<usize> = (0..front.len()).collect();
    order.sort_by(|&a, &b| rate(&front[b]).partial_cmp(&rate(&front[a])).unwrap());
    // по каждому признаку вклада (кроме ресурсов) — лучший в секунду на поле
    for d in 2..dims.saturating_sub(3) {
        if let Some(k) = (0..front.len())
            .filter(|&k| front[k].v[d] > 0.0)
            .max_by(|&a, &b| (front[a].v[d] / front[a].v[0].max(1.0)).partial_cmp(&(front[b].v[d] / front[b].v[0].max(1.0))).unwrap())
            && !picked.contains(&k)
        {
            picked.push(k);
        }
    }
    for k in order {
        if !picked.contains(&k) {
            picked.push(k);
        }
    }
    picked.truncate(m);
    picked
}

fn describe(names: &[String], v: &[f64]) -> String {
    let mut parts = vec![format!("поле {:.2} с", v[0] / 60.0), format!("урон {:.0}", v[1])];
    for (n, x) in names.iter().zip(v).skip(2) {
        if x.abs() > 1e-9 {
            parts.push(format!("{n} {x:.0}"));
        }
    }
    parts.join("; ")
}
