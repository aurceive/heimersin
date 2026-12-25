//! Поиск по свободным последовательностям кусочков (двухуровневая постановка, docs/search/human-method.md):
//! после каждого кусочка — любой возможный, без ограничения «цикл». Переход — настоящий бой, урон
//! найденной ротации точный.
//!
//! `seqsearch config.txt pieces.txt [-d кадров боя] [-rot n] [-b кадров в корзине] [-B состояний в корзине]
//!  [-K на ключ] [-status] [-roll "a b c; d e f"] [-tail "a b c ..."] [-near кадров] [-filler имя]`
//!
//! `-roll` — доигрывание: оценка состояния — урон боя, доигранного от него до конца циклом (каждый
//! из данных циклов с каждого его места; лучший). Без `-roll` оценка близорука: урон сейчас плюс
//! средняя скорость урона ротации из конфига до конца корзины. Каждое доигрывание — настоящая
//! ротация «префикс + цикл», лучшая из них тоже кандидат в ответ.
//!
//! `-tail` — доигрывание хвостом готовой ротации (несколько — через `;`): с каждого её места, до
//! которого она сама доходит в пределах `-near` кадров (300) от кадра состояния. Ответ не хуже
//! такой ротации. Можно вместе с `-roll`.
//!
//! `-rot n` — бой ровно в `n` ротаций, оценка — DPS (docs/theory/rotation.md); нужны `-roll` или `-tail`,
//! `-d` тогда — предел.
//!
//! **Без случайности.** Узел — один бой, поэтому поиск идёт по детерминированной мере, а не по цели.
//! Он даёт начала для `seqpolish`; у найденного хвостом печатается и проверка на 300 раскладах
//! случайной энергии.
//!
//! `-K` — сколько лучших держать на один ключ (по умолчанию 1: слияние); `-status` — в ключе и
//! остаток статусов героев с конечным сроком (до 2 с, до 5 с, дольше).
//!
//! Состояния идут по времени корзинами по `-b` кадров. Абстракция состояния (из замера
//! аддитивности: урон по выполненному почти сумма вкладов с двумя предыдущими кусочками) — два
//! последних кусочка и грубая готовность ресурсов каждого героя (откат навыка, заряды, энергия).
//! Равные по абстракции в одной корзине сливаются — остаётся лучшее по оценке «урон + средняя
//! скорость урона × кадры до конца корзины»; в корзине — не больше `-B` лучших. Это эвристика:
//! абстракция теряет часть состояния, поэтому результат — лучший найденный, а не доказанный.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::Instant;

use ananke::sim::Oracle;
use ananke::sim::eval::Fight;
use pronoia::search::measure::{FAILED, Measure, places};
use ananke::sim::pieces::{Cycle, Pieces, Plan};
use ananke::sim::run::Step;
use ananke::sim::types::Action;
use rayon::prelude::*;

#[derive(Clone)]
struct Node {
    /// Бой перед `to_boundary`, в котором будет выбран следующий кусочек.
    f: Fight,
    seq: Vec<u16>,
    /// Оценка доигрыванием (если есть) и каким циклом.
    val: f64,
    roll: Option<(usize, usize)>,
}

/// Чем доигрывать: циклы (по кругу с каждого места), готовые ротации с кадрами их мест (с места
/// рядом по времени) и заполнитель.
struct Roll {
    cycles: Vec<Vec<u16>>,
    tails: Vec<(Vec<u16>, Vec<i32>)>,
    near: i32,
    fill: u16,
    lib: Arc<Pieces>,
}

impl Roll {
    /// Продолжение (что, место): циклы, потом хвосты.
    fn plan(&self, i: usize, r: usize) -> Cycle {
        match self.cycles.get(i) {
            Some(c) => Cycle { opener: vec![], order: c[r..].iter().chain(&c[..r]).copied().collect(), filler: self.fill },
            None => {
                let seq = self.tails[i - self.cycles.len()].0[r..].to_vec();
                Cycle::clone(measure().sequence(&self.lib, seq, self.fill).cycle.as_ref().unwrap())
            }
        }
    }
}

static MEASURE: std::sync::OnceLock<Measure> = std::sync::OnceLock::new();

fn measure() -> &'static Measure {
    MEASURE.get().unwrap()
}

static ROLL: std::sync::OnceLock<Roll> = std::sync::OnceLock::new();

/// Лучшее доигрывание от узла: урон и (цикл, место).
fn rollout(f: &Fight) -> Option<(f64, (usize, usize))> {
    let ro = ROLL.get()?;
    let mut from: Vec<(usize, usize)> = ro.cycles.iter().enumerate().flat_map(|(i, c)| (0..c.len()).map(move |r| (i, r))).collect();
    for (i, (_, at)) in ro.tails.iter().enumerate() {
        let i = i + ro.cycles.len();
        let n = from.len();
        from.extend((0..at.len()).filter(|&r| (at[r] - f.sim.f).abs() <= ro.near).map(|r| (i, r)));
        // рядом по времени ничего — ближайшее место
        if from.len() == n
            && let Some(r) = (0..at.len()).min_by_key(|&r| (at[r] - f.sim.f).abs())
        {
            from.push((i, r));
        }
    }
    let mut best: Option<(f64, (usize, usize))> = None;
    for (i, r) in from {
        let mut g = f.clone();
        g.plan = Some(Plan::cycle(ro.lib.clone(), ro.plan(i, r)));
        let v = measure().score(g);
        if v > FAILED && best.is_none_or(|b| v > b.0) {
            best = Some((v, (i, r)));
        }
    }
    best
}

fn node(f: Fight, seq: Vec<u16>) -> Node {
    match rollout(&f) {
        Some((v, r)) => Node { f, seq, val: v, roll: Some(r) },
        // доигрывать есть чем, но ни одно продолжение не годится
        None if ROLL.get().is_some() => Node { f, seq, val: FAILED, roll: None },
        None => Node { f, seq, val: f64::NAN, roll: None },
    }
}

type Key = (u16, u16, Vec<u8>);

static STATUS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn key(n: &Node) -> Key {
    let s = &n.f.sim;
    let last = |i: usize| if n.seq.len() > i { n.seq[n.seq.len() - 1 - i] } else { u16::MAX };
    let mut r = Vec::new();
    if s.rotations.limit > 0 {
        // сколько ротаций позади и кто уже сделал каст
        r.push(s.rotations.closed.len() as u8);
        r.push(s.rotations.seen as u8);
    }
    for c in 0..s.chars.len() {
        let cd = s.char_cooldown(c, Action::Skill);
        r.push(match cd {
            x if x <= 0 => 0,
            x if x <= 60 => 1,
            x if x <= 180 => 2,
            x if x <= 360 => 3,
            _ => 4,
        });
        r.push(s.char_charges(c, Action::Skill).min(3) as u8);
        let ch = &s.chars[c];
        r.push(if ch.energy >= ch.energy_max { 5 } else { (ch.energy / ch.energy_max * 5.0) as u8 });
        if STATUS.load(std::sync::atomic::Ordering::Relaxed) {
            let mut st: Vec<(&str, u8)> = ch
                .mods
                .iter()
                .filter(|m| m.dur > 0 && m.active(s.f))
                .map(|m| {
                    let left = m.expiry() - s.f;
                    (m.key, if left <= 120 { 1 } else if left <= 300 { 2 } else { 3 })
                })
                .collect();
            st.sort();
            st.dedup();
            r.push(255);
            for (k, b) in st {
                r.extend(k.bytes());
                r.push(b);
            }
        }
    }
    (last(0), last(1), r)
}

enum Out {
    Next(Node),
    End(f64, Vec<u16>),
}

/// Выбор `k` в узле: кусочек и бой до следующего выбора (или до конца боя). Второй проход
/// останавливается за кадр до выбора, чтобы узел можно было раскрыть снова.
fn step(n: &Node, k: u32) -> Result<(u32, Option<Out>), String> {
    let mut g = n.f.clone();
    g.sim.oracle = Some(Oracle::new(vec![k]));
    let mut s = g.to_boundary()?;
    let o = g.sim.oracle.as_ref().unwrap();
    let options = o.made.first().map(|x| x.1).unwrap_or(0);
    if o.made.len() != 1 {
        // кусочек не сделал ничего (или выбора не было)
        return Ok((options, None));
    }
    let chosen = g.plan.as_ref().unwrap().cur.map(|x| x.0).unwrap();
    let mut seq = n.seq.clone();
    seq.push(chosen);
    let mut at = None;
    while s != Step::End {
        g.frame()?;
        let fr = g.sim.f;
        s = g.to_boundary()?;
        if g.sim.oracle.as_ref().unwrap().made.len() > 1 {
            at = Some(fr);
            break;
        }
    }
    let Some(at) = at else {
        if std::env::var("DEBUG").is_ok() && g.sim.f < 5000 {
            eprintln!("early end at {} after {} pieces, last {chosen}", g.sim.f, seq.len());
        }
        return Ok((options, Some(Out::End(Measure::mean([Some(measure().value(&g))]), seq))));
    };
    let mut h = n.f.clone();
    h.sim.oracle = Some(Oracle::new(vec![k]));
    h.to_boundary()?;
    loop {
        h.frame()?;
        if h.sim.f == at {
            break;
        }
        h.to_boundary()?;
    }
    h.sim.oracle = None;
    Ok((options, Some(Out::Next(node(h, seq)))))
}

/// Бой до первого выбора: кадр перед `to_boundary`, в котором бою понадобится кусочек.
fn to_first_choice(f: &Fight) -> Fight {
    let mut g = f.clone();
    g.sim.oracle = Some(Oracle::new(vec![]));
    let mut at = None;
    if g.to_boundary().expect("fight") == Step::Frame && g.sim.oracle.as_ref().unwrap().made.is_empty() {
        loop {
            g.frame().expect("frame");
            let fr = g.sim.f;
            let s = g.to_boundary().expect("fight");
            if !g.sim.oracle.as_ref().unwrap().made.is_empty() {
                at = Some(fr);
                break;
            }
            assert!(s != Step::End, "no choice in the whole fight");
        }
    }
    let Some(at) = at else { return f.clone() };
    let mut h = f.clone();
    h.sim.oracle = Some(Oracle::new(vec![]));
    h.to_boundary().expect("fight");
    loop {
        h.frame().expect("frame");
        if h.sim.f == at {
            break;
        }
        h.to_boundary().expect("fight");
    }
    h.sim.oracle = None;
    h
}

fn expand(n: &Node) -> Vec<Out> {
    let mut out = Vec::new();
    let (options, first) = match step(n, 0) {
        Ok(x) => x,
        Err(e) => {
            if std::env::var("DEBUG").is_ok() {
                eprintln!("frame {}: {e}", n.f.sim.f);
            }
            return out;
        }
    };
    if std::env::var("DEBUG").is_ok() && first.is_none() {
        eprintln!("frame {}: option 0 gave nothing, {options} options", n.f.sim.f);
    }
    out.extend(first);
    for k in 1..options {
        if let Ok((_, Some(x))) = step(n, k) {
            out.push(x);
        }
    }
    out
}

fn main() {
    ananke::init_threads();
    let (mut d, mut rot, mut bucket, mut beam, mut per_key) = (0, 0u32, 60, 300usize, 1usize);
    let (mut roll_spec, mut tail_spec, mut filler): (Option<String>, Option<String>, Option<String>) = (None, None, None);
    let mut near = 300;
    let mut files = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut num = |n: &str| args.next().and_then(|x| x.parse::<i64>().ok()).unwrap_or_else(|| panic!("{n}"));
        match a.as_str() {
            "-d" => d = num("-d") as i32,
            "-rot" => rot = num("-rot") as u32,
            "-b" => bucket = num("-b") as i32,
            "-B" => beam = num("-B") as usize,
            "-K" => per_key = num("-K") as usize,
            "-status" => STATUS.store(true, std::sync::atomic::Ordering::Relaxed),
            "-roll" => roll_spec = args.next(),
            "-tail" => tail_spec = args.next(),
            "-near" => near = num("-near") as i32,
            "-filler" => filler = args.next(),
            _ => files.push(a),
        }
    }
    if d == 0 {
        d = if rot > 0 { 1500 * rot as i32 } else { 6000 };
    }
    let src = std::fs::read_to_string(&files[0]).expect("read config");
    let text = std::fs::read_to_string(&files[1]).expect("read pieces");
    let m = MEASURE.get_or_init(|| Measure::new(d, rot)).clone();
    let mut base = m.fight(&src).expect("fight");
    let cfg_dmg = m.score(base.clone());
    assert!(cfg_dmg > FAILED, "the config rotation has no score");
    assert!(rot == 0 || roll_spec.is_some() || tail_spec.is_some(), "-rot needs -roll or -tail");
    let lib = Arc::new(Pieces::parse(&base.sim, &text, d).expect("pieces"));
    let rate = cfg_dmg / d as f64;
    let id = |n: &str| lib.list.iter().position(|p| p.name == n).unwrap_or_else(|| panic!("piece {n}")) as u16;
    if roll_spec.is_some() || tail_spec.is_some() {
        let lists = |spec: &Option<String>| -> Vec<Vec<u16>> {
            spec.iter().flat_map(|x| x.split(';')).map(|c| c.split_whitespace().map(id).collect()).collect()
        };
        let fill = id(filler.as_deref().expect("-roll and -tail need -filler"));
        let tails = lists(&tail_spec)
            .into_iter()
            .map(|mut t| {
                m.pad(&base, &lib, &mut t, fill);
                let mut g = base.clone();
                g.plan = Some(m.sequence(&lib, t.clone(), fill));
                let at = places(&g).0;
                (t, at)
            })
            .collect();
        ROLL.set(Roll { cycles: lists(&roll_spec), tails, near, fill, lib: lib.clone() }).ok().unwrap();
    }
    let start = base.clone();
    base.plan = Some(Plan::free(lib.clone()));
    let base = to_first_choice(&base);
    println!("кусочков {}; {}; корзина {bucket} кадров, до {beam} состояний; ротация из конфига {cfg_dmg:.0}", lib.list.len(), m.name());
    let t = Instant::now();
    let mut buckets: BTreeMap<i32, HashMap<Key, Vec<Node>>> = BTreeMap::new();
    let root = node(base, vec![]);
    let mut best_roll: Option<(f64, Vec<u16>, (usize, usize))> = root.roll.map(|r| (root.val, vec![], r));
    buckets.entry(0).or_default().insert(key(&root), vec![root]);
    let score = |n: &Node, end: i32| if n.val.is_nan() { n.f.sim.combat.total_damage + rate * (end - n.f.sim.f) as f64 } else { n.val };
    let mut best: Option<(f64, Vec<u16>)> = None;
    let (mut expanded, mut merged) = (0usize, 0usize);
    let mut last_print = 0;
    // TRACK="имена ...": где выпадает этот путь (префиксы в корзинах, слияния, обрезка)
    let track: Vec<u16> = std::env::var("TRACK")
        .map(|t| t.split_whitespace().map(|n| lib.list.iter().position(|p| p.name == n).expect("TRACK name") as u16).collect())
        .unwrap_or_default();
    let on_track = |seq: &[u16]| !track.is_empty() && seq.len() <= track.len() && track[..seq.len()] == *seq;
    while let Some((&b, _)) = buckets.iter().next() {
        let layer = buckets.remove(&b).unwrap();
        let end = (b + 1) * bucket;
        let mut nodes: Vec<Node> = layer.into_values().flatten().collect();
        nodes.sort_by(|x, y| score(y, end).partial_cmp(&score(x, end)).unwrap());
        if let Some(i) = nodes.iter().position(|n| on_track(&n.seq)) {
            let n = &nodes[i];
            println!(
                "  путь: корзина {b}, кадр {}, кусочков {}, место {} из {}, урон {:.0}, оценка {:.0} (лучшая {:.0}){}",
                n.f.sim.f,
                n.seq.len(),
                i + 1,
                nodes.len(),
                n.f.sim.combat.total_damage,
                score(n, end),
                score(&nodes[0], end),
                if i >= beam { " — ОБРЕЗАН" } else { "" }
            );
        }
        nodes.truncate(beam);
        expanded += nodes.len();
        let kids: Vec<Out> = nodes.par_iter().flat_map_iter(expand).collect();
        for k in kids {
            match k {
                Out::End(dmg, seq) => {
                    if best.as_ref().is_none_or(|b| dmg > b.0) {
                        best = Some((dmg, seq));
                    }
                }
                Out::Next(n) => {
                    if let Some(r) = n.roll
                        && best_roll.as_ref().is_none_or(|b| n.val > b.0)
                    {
                        best_roll = Some((n.val, n.seq.clone(), r));
                    }
                    let kb = n.f.sim.f / bucket;
                    let kend = (kb + 1) * bucket;
                    let m = buckets.entry(kb).or_default();
                    let v = m.entry(key(&n)).or_default();
                    v.push(n);
                    if v.len() > per_key {
                        merged += 1;
                        v.sort_by(|x, y| score(y, kend).partial_cmp(&score(x, kend)).unwrap());
                        let lost = v.pop().unwrap();
                        if on_track(&lost.seq) {
                            println!(
                                "  путь слит (корзина {kb}): его оценка {:.0}, остались {:?}",
                                score(&lost, kend),
                                v.iter().map(|x| format!("{:.0}: {}", score(x, kend), x.seq.iter().map(|&k| lib.list[k as usize].name.as_str()).collect::<Vec<_>>().join(" → "))).collect::<Vec<_>>()
                            );
                        }
                    }
                    // корзина сверх меры — обрезка до лучших
                    let total: usize = m.values().map(|v| v.len()).sum();
                    if total > 4 * beam {
                        let mut all: Vec<(Key, Node)> = m.drain().flat_map(|(k, v)| v.into_iter().map(move |n| (k.clone(), n))).collect();
                        all.sort_by(|x, y| score(&y.1, kend).partial_cmp(&score(&x.1, kend)).unwrap());
                        all.truncate(beam);
                        for (k, n) in all {
                            m.entry(k).or_default().push(n);
                        }
                    }
                }
            }
        }
        if b * bucket >= last_print + 600 {
            last_print = b * bucket;
            let pending: usize = buckets.values().map(|m| m.values().map(|v| v.len()).sum::<usize>()).sum();
            println!(
                "кадр {:5}: раскрыто {expanded}, слито {merged}, ждут {pending}, лучший конец {}  ({:.0} с)",
                b * bucket,
                best.as_ref().map(|x| format!("{:.0} {:+.2}%", x.0, (x.0 / cfg_dmg - 1.0) * 100.0)).unwrap_or("—".into()),
                t.elapsed().as_secs_f64()
            );
        }
    }
    if let Some((v, seq, (i, r))) = &best_roll {
        let ro = ROLL.get().unwrap();
        let c = ro.plan(*i, *r);
        let (what, order) = if *i < ro.cycles.len() { ("цикл", c.order) } else { ("хвост", c.opener) };
        println!(
            "\nлучшее доигрывание: {v:.0}  {:+.2}% к конфигу\nпрефикс: {}\nдальше {what}: {}",
            (v / cfg_dmg - 1.0) * 100.0,
            seq.iter().map(|&k| lib.list[k as usize].name.as_str()).collect::<Vec<_>>().join(" → "),
            order.iter().map(|&k| lib.list[k as usize].name.as_str()).collect::<Vec<_>>().join(" → ")
        );
    }
    // готовая последовательность — для `seqpolish -seq` и повторного `-tail`
    if let Some((_, seq, (i, r))) = &best_roll
        && *i >= ROLL.get().unwrap().cycles.len()
    {
        let ro = ROLL.get().unwrap();
        let whole: Vec<u16> = seq.iter().copied().chain(ro.plan(*i, *r).opener).collect();
        let whole = m.clean(&start, &lib, &whole, ro.fill);
        let mut g = start.clone();
        g.plan = Some(m.sequence(&lib, whole.clone(), ro.fill));
        let fill = ro.fill;
        println!("целиком: {:.0}\n{}", m.score(g), whole.iter().map(|&k| lib.list[k as usize].name.as_str()).collect::<Vec<_>>().join(" "));
        if rot > 0 {
            let c = m.check(300);
            let b = c.fight(&src).expect("fight");
            let (s0, s) = (c.stats(&b), c.stats(&c.with(&b, &lib, &whole, fill)));
            let (p, e) = s.versus(&s0);
            println!("проверка со случайной энергией: {:.0} ± {:.0}, {p:+.2} ± {e:.2}% к конфигу; все ротации в {} из 300", s.mean, s.se, s.whole);
        }
    }
    let (dmg, seq) = best.expect("no finished rotation");
    println!("\nлучшая: {dmg:.0}  {:+.2}% к конфигу; раскрыто {expanded}, {:.0} с", (dmg / cfg_dmg - 1.0) * 100.0, t.elapsed().as_secs_f64());
    println!("{}", seq.iter().map(|&k| lib.list[k as usize].name.as_str()).collect::<Vec<_>>().join(" → "));
}
