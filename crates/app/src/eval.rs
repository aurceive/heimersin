//! Оценка вариантов. Считает отдельный процесс (`heimersin eval`): ошибка в бою, бесконечный цикл в ротации или нехватка
//! памяти не роняют сервер.

use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use pronoia::search::measure::Measure;
use ananke::sim::eval::Fight;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::meta::{source, source_en};
use crate::model::{Model, ROUNDS};

/// На скольких раскладах снимается разбор урона.
const DETAIL: usize = 12;

#[derive(Clone, Serialize, Deserialize)]
pub struct Task {
    pub items: Vec<Model>,
    pub lag: (i32, i32),
    pub rolls: u32,
    /// С разбором урона и лентой боя.
    pub detail: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Score {
    pub mean: f64,
    pub se: f64,
    pub min: f64,
    /// DPS в каждом раскладе; у разных вариантов расклады одни и те же.
    pub each: Vec<f64>,
    /// Боёв, где набрались все круги, и боёв с действием, которое сыграть нельзя.
    pub whole: usize,
    pub skipped: usize,
    /// Средняя длина боя, с.
    pub seconds: f64,
    pub detail: Option<Value>,
}

/// Проверочные расклады, те же, что у `score`.
fn measure(lag: (i32, i32)) -> Measure {
    Measure::new(2400 * ROUNDS as i32, ROUNDS as u32).lag(lag.0, lag.1)
}

pub fn score(m: &Model, t: &Task) -> Result<Score, String> {
    let src = m.text()?;
    if !m.has_rotation() {
        return Err("ротации ещё нет: запустите поиск или впишите круги".into());
    }
    let plain = measure(t.lag);
    let c = plain.check(t.rolls.clamp(1, 3000));
    let f = c.fight(&src)?;
    let one = |g: Fight| {
        let mut g = g;
        c.play(&mut g).map(|_| (c.value(&g), g.sim.dropped > 0, g.sim.results()))
    };
    let v: Vec<_> = c.roots(&f).into_par_iter().map(one).collect::<Result<_, String>>()?;
    let skipped = v.iter().filter(|x| x.1).count();
    let s = c.stats_of(v.iter().map(|x| Some(x.0)).collect());
    let length: f64 = v.iter().map(|x| x.2[s.end.min(x.2.len() - 1)].0 as f64).sum::<f64>() / v.len() as f64;
    Ok(Score {
        mean: s.mean,
        se: s.se,
        min: s.min,
        whole: s.whole,
        skipped,
        seconds: length / 60.0,
        each: s.each,
        detail: if t.detail { Some(detail(&plain, &c, &src)?) } else { None },
    })
}

/// Бой со следом и бухгалтерией урона; строки следа.
fn traced(m: &Measure, mut f: Fight) -> Result<(Vec<Value>, Fight), String> {
    f.sim.attach_trace();
    f.sim.attach_ledger();
    m.play(&mut f)?;
    let lines = f.sim.trace.take().expect("a trace").lines;
    Ok((lines.iter().filter_map(|l| serde_json::from_str(l).ok()).collect(), f))
}

/// What each bonus gave: the least and the most of every stat. Many bonuses grow during a fight, so one value would lie.
type Ranges = BTreeMap<String, BTreeMap<String, (f64, f64)>>;

fn widen(r: &mut Ranges, id: &str, give: &Value) {
    let own = r.entry(id.to_string()).or_default();
    for (stat, v) in give.as_object().into_iter().flatten().filter_map(|(k, v)| Some((k, v.as_f64()?))) {
        let x = own.entry(stat.clone()).or_insert((v, v));
        *x = (x.0.min(v), x.1.max(v));
    }
}

/// Which bonuses made this hit bigger and what of each: a bonus to ATK does nothing for a hit counted from HP. With them what
/// lowers the enemy's resistance and defense.
fn boosts(h: &Value) -> serde_json::Map<String, Value> {
    let (is, num) = (|k: &str| h[k].as_bool().unwrap_or(false), |k: &str| h[k].as_f64().unwrap_or(0.0));
    let (of, own) = (h["of"].as_str().unwrap_or("atk"), format!("{}p", h["ele"].as_str().unwrap_or("").replace("physical", "phy")));
    // a reaction by itself: its damage comes from the level of the character and their mastery
    let reaction = is("reaction") && !is("direct");
    let reacts = is("reaction") || is("amped") || h["cat"].as_str().is_some_and(|x| !x.is_empty());
    // what the flat part was counted from is not known, but mostly it is ATK or mastery
    let flat = num("flat") != 0.0 && !reaction;
    let scales = |k: &str| !reaction && (of == k && num("mult") != 0.0 || k == "atk" && flat);
    let counts = |stat: &str| match stat {
        "atk" | "atkp" => scales("atk"),
        "hp" | "hpp" => scales("hp"),
        "def" | "defp" => scales("def"),
        // a lunar reaction is made of the damage of several characters and carries no stats of its own
        "em" => if reaction { num("em") > 0.0 } else { reacts || of == "em" || flat },
        "cr" | "cd" => !reaction && num("cr") > 0.0,
        "rb" => reacts,
        "dmgp" => !is("reaction"),
        "res" => true,
        "edef" => num("def") != 1.0,
        x => !is("reaction") && x == own,
    };
    let all = ["parts", "shred"].into_iter().filter_map(|k| h[k].as_object()).flatten();
    all.filter_map(|(k, v)| {
        let v: serde_json::Map<String, Value> = v.as_object()?.iter().filter(|x| counts(x.0)).map(|(s, v)| (if s == "res" { format!("res-{}", h["ele"].as_str().unwrap_or("")) } else { s.clone() }, v.clone())).collect();
        (!v.is_empty()).then(|| (k.clone(), Value::Object(v)))
    })
    .collect()
}

fn most(r: &BTreeMap<String, (f64, f64)>) -> BTreeMap<&String, f64> {
    r.iter().map(|(k, v)| (k, v.1)).collect()
}

/// Кто чем бьёт, какие прибавки накрывают урон и лента боя.
fn detail(plain: &Measure, c: &Measure, src: &str) -> Result<Value, String> {
    let some: Vec<Fight> = c.roots(&c.fight(src)?).into_iter().take(DETAIL).collect();
    let logs: Vec<Vec<Value>> = some.into_par_iter().map(|f| traced(c, f).map(|x| x.0)).collect::<Result<_, String>>()?;
    let (mut total, n) = (0.0, logs.len() as f64);
    let mut ranges = Ranges::default();
    let mut hits: BTreeMap<(String, String), (f64, f64)> = BTreeMap::new();
    let mut buffs: BTreeMap<String, (f64, BTreeMap<String, f64>)> = BTreeMap::new();
    let mut own: BTreeMap<String, f64> = BTreeMap::new();
    for h in logs.iter().flatten().filter(|v| v["ev"] == "hit") {
        let (who, dmg) = (h["char"].as_str().unwrap_or("?").to_string(), h["dmg"].as_f64().unwrap_or(0.0));
        total += dmg;
        *own.entry(who.clone()).or_default() += dmg;
        let x = hits.entry((who.clone(), h["abil"].as_str().unwrap_or("?").to_string())).or_default();
        x.0 += dmg;
        x.1 += 1.0;
        for (k, v) in &boosts(h) {
            let b = buffs.entry(k.clone()).or_insert_with(|| (0.0, BTreeMap::new()));
            b.0 += dmg;
            *b.1.entry(who.clone()).or_default() += dmg;
            widen(&mut ranges, k, v);
        }
    }
    if total <= 0.0 {
        return Err("в бою нет урона".into());
    }
    // лента — бой без случайности, задержка перед действием средняя
    let (log, f) = traced(plain, plain.fight(src)?)?;
    for (k, v) in log.iter().filter(|v| v["ev"] == "hit").flat_map(boosts) {
        widen(&mut ranges, &k, &v);
    }
    // пока смены не было, на поле тот, с кого бой начался: его первое нажатие и есть первое событие
    let mut on = String::new();
    let mut line: Vec<Value> = vec![];
    // the number of a press, to which its hits refer; that of a switch comes before the switch itself
    let (mut last, mut switch): (Option<usize>, _) = (None, json!({}));
    for v in &log {
        match v["ev"].as_str() {
            Some("press") => match last.take() {
                Some(i) => {
                    line[i]["id"] = v["cause"].clone();
                    // which action of the program's text it is, from 0: `attack:3` counts as three
                    line[i]["place"] = v["place"].clone();
                    line[i]["lost"] = v["lost"].clone();
                }
                None => switch = v.clone(),
            },
            Some("swap") => {
                on = v["to"].as_str().unwrap_or("").into();
                // `at` is the press, `f` the moment the character is on the field
                line.push(json!({"f": v["f"], "swap": on, "id": switch["cause"], "at": switch["f"], "lost": switch["lost"]}));
                switch = json!({});
            }
            // навык, который герой делает сам при выходе, — не нажатие
            Some("action") if v["action"] != "swap" => {
                let auto = !on.is_empty() && v["char"] != on.as_str();
                line.push(json!({"f": v["f"], "char": v["char"], "action": v["action"], "params": v["params"], "auto": auto}));
                last = (!auto).then_some(line.len() - 1);
            }
            _ => {}
        }
    }
    let share = |x: f64| x / total;
    let mut hits: Vec<Value> = hits.into_iter().map(|((c, a), (d, k))| json!({"char": c, "abil": a, "share": share(d), "count": k / n})).collect();
    hits.sort_by(|a, b| b["share"].as_f64().unwrap_or(0.0).total_cmp(&a["share"].as_f64().unwrap_or(0.0)));
    let mut buffs: Vec<Value> = buffs
        .into_iter()
        .map(|(k, (d, by))| {
            let by: BTreeMap<String, f64> = by.into_iter().map(|(c, x)| (c.clone(), x / own[&c])).collect();
            json!({"name": source(&k), "en": source_en(&k), "id": k, "share": share(d), "by": by, "give": most(&ranges[&k]), "range": ranges[&k]})
        })
        .collect();
    buffs.sort_by(|a, b| b["share"].as_f64().unwrap_or(0.0).total_cmp(&a["share"].as_f64().unwrap_or(0.0)));
    let (len, dmg) = f.sim.result();
    Ok(json!({
        "characters": own.iter().map(|(k, v)| (k.clone(), share(*v))).collect::<BTreeMap<_, _>>(),
        "hits": hits, "buffs": buffs, "rolls": n, "ribbon": ribbon(&log, &f.sim.rotations.closed, len, &ranges),
        "line": line, "energy": energy(&log, f.sim.chars.iter().map(|c| (&*c.key, c.energy_max))), "closed": f.sim.rotations.closed, "end": len, "calm": dmg * 60.0 / len.max(1) as f64,
    }))
}

/// The energy of every character over the fight, as steps: `[frame, energy after it]`, and the frames of their bursts with the
/// energy they had. Characters without a single change are left out: then energy is ignored.
fn energy<'a>(log: &[Value], max: impl Iterator<Item = (&'a str, f64)>) -> Value {
    // the trace keeps numbers as the bits of a float
    let num = |v: &Value| v.as_str().and_then(|s| u64::from_str_radix(s, 16).ok()).map_or(0.0, f64::from_bits);
    let round = |x: f64| (x * 10.0).round() / 10.0;
    let mut out = serde_json::Map::new();
    for (who, max) in max {
        let (mut steps, mut bursts): (Vec<(i64, f64)>, Vec<Value>) = (vec![], vec![]);
        for v in log.iter().filter(|v| v["char"] == who) {
            let (f, pre) = (v["f"].as_i64().unwrap_or(0), num(&v["pre"]));
            let after = match v["ev"].as_str() {
                Some("energy") => (pre + num(&v["change"])).clamp(0.0, max),
                Some("burst") => {
                    bursts.push(json!([f, round(pre)]));
                    (pre - num(&v["cost"])).max(0.0)
                }
                _ => continue,
            };
            if steps.is_empty() {
                steps.push((0, round(pre)));
            }
            match steps.last_mut() {
                Some(s) if s.0 == f => s.1 = round(after),
                _ => steps.push((f, round(after))),
            }
        }
        if !steps.is_empty() {
            out.insert(who.to_string(), json!({"max": max, "steps": steps, "bursts": bursts}));
        }
    }
    Value::Object(out)
}

/// Лента боя: каждый удар со временем и сроки каждой прибавки. Срок виден по ударам: от первого удара под прибавкой до
/// последнего, пока между ними никто из тех, кому она достаётся, не ударил без неё.
///
/// `why` explains each hit in the same order: `[press, element, reactions, stats, gives, seen]`. The press is an `id` of `line`, 0 if it is not
/// known; `stats` and `gives` are places in the lists of those names, where equal ones are kept once; `seen` is the frame at which the stats
/// were taken. A give is a bonus, by its place in `buffs`, and what it added to this hit.
fn ribbon(log: &[Value], closed: &[i32], end: i32, ranges: &Ranges) -> Value {
    /// Перерыв короче этого, кадров, — не перерыв: так бьют удары, которым прибавка не нужна.
    const GAP: i64 = 45;
    /// А столько без единого удара — перерыв: действовала ли прибавка, пока её героя нет на поле, не видно.
    const LONG: i64 = 240;
    let hits: Vec<(i64, &Value)> = log.iter().filter(|v| v["ev"] == "hit").map(|v| (v["f"].as_i64().unwrap_or(0), v)).filter(|x| x.0 <= end as i64).collect();
    let round = |f: i64| closed.iter().filter(|&&c| c as i64 <= f).count().min(ROUNDS - 1);
    let dmg = |h: &Value| h["dmg"].as_f64().unwrap_or(0.0);
    let mut total = [0.0; ROUNDS];
    let (mut chars, mut abils): (Vec<&str>, Vec<&str>) = (vec![], vec![]);
    let all: Vec<_> = hits.iter().map(|x| boosts(x.1)).collect();
    let mut keys: BTreeMap<&str, &Value> = BTreeMap::new();
    let mut list = vec![];
    fn place<'a>(v: &mut Vec<&'a str>, k: &'a str) -> usize {
        v.iter().position(|x| *x == k).unwrap_or_else(|| {
            v.push(k);
            v.len() - 1
        })
    }
    for ((f, h), b) in hits.iter().zip(&all) {
        total[round(*f)] += dmg(h);
        list.push(json!([f, place(&mut chars, h["char"].as_str().unwrap_or("?")), place(&mut abils, h["abil"].as_str().unwrap_or("?")), dmg(h).round()]));
        keys.extend(b.iter().map(|(k, v)| (k.as_str(), v)));
    }
    let why = why(log, &hits, &all, &keys);
    // a bonus acts also on the hits that have no use of it
    let own = |h: &Value, k: &str| h["parts"].get(k).is_some() || h["emods"].as_array().is_some_and(|m| m.iter().any(|x| x == k));
    let listed = |h: &Value, k: &str| h["mods"].as_array().is_some_and(|m| m.iter().any(|x| x == k));
    let mut buffs = vec![];
    for (k, give) in keys {
        // бонус реакций виден только на ударах реакций, а действует и между ними: его срок — по списку модификаторов
        let quiet = give.as_object().is_some_and(|g| g.keys().all(|x| x == "rb")) && hits.iter().any(|x| listed(x.1, k));
        let on = |h: &Value| if quiet { listed(h, k) } else { own(h, k) };
        let who: Vec<&str> = hits.iter().filter(|x| on(x.1)).filter_map(|x| x.1["char"].as_str()).collect();
        let (mut spans, mut open): (Vec<(i64, i64)>, bool) = (vec![], false);
        for (f, h) in hits.iter().filter(|x| who.iter().any(|w| x.1["char"] == *w)) {
            match (on(h), spans.last_mut()) {
                (true, Some(s)) if f - s.1 < if open { LONG } else { GAP } => (s.1, open) = (*f, true),
                (true, _) => {
                    spans.push((*f, *f));
                    open = true;
                }
                (false, _) => open = false,
            }
        }
        let mut part = [0.0; ROUNDS];
        hits.iter().zip(&all).filter(|x| x.1.contains_key(k)).for_each(|((f, h), _)| part[round(*f)] += dmg(h));
        let by: Vec<f64> = part.iter().zip(&total).map(|(a, b)| if *b > 0.0 { a / b } else { 0.0 }).collect();
        buffs.push(json!({"id": k, "name": source(k), "en": source_en(k), "give": most(&ranges[k]), "range": ranges[k], "spans": spans, "by": by}));
    }
    json!({"chars": chars, "abils": abils, "hits": list, "buffs": buffs, "why": why.0, "stats": why.1, "gives": why.2})
}

/// Why each hit is as big as it is: what [`ribbon`] says about `why`, `stats` and `gives`. `all` are the bonuses of each hit, `keys` those of the
/// whole fight in their order.
fn why(log: &[Value], hits: &[(i64, &Value)], all: &[serde_json::Map<String, Value>], keys: &BTreeMap<&str, &Value>) -> (Vec<Value>, Vec<Value>, Vec<Value>) {
    fn once(v: &mut Vec<Value>, seen: &mut HashMap<String, usize>, x: Value) -> usize {
        *seen.entry(x.to_string()).or_insert_with(|| {
            v.push(x);
            v.len() - 1
        })
    }
    let round = |x: f64| (x * 1e4).round() / 1e4;
    let order: HashMap<&str, usize> = keys.keys().enumerate().map(|(i, k)| (*k, i)).collect();
    // reactions are recorded beside the hits that set them off
    let mut reactions: HashMap<(i64, &str, &str), Vec<&Value>> = HashMap::new();
    for v in log.iter().filter(|v| v["ev"] == "reaction") {
        if let (Some(f), Some(c), Some(a)) = (v["f"].as_i64(), v["char"].as_str(), v["abil"].as_str()) {
            let own = reactions.entry((f, c, a)).or_default();
            if !own.contains(&&v["name"]) {
                own.push(&v["name"]);
            }
        }
    }
    let (mut stats, mut gives, mut seen) = (vec![], vec![], [HashMap::new(), HashMap::new()]);
    let one = |((f, h), boosts): (&(i64, &Value), &serde_json::Map<String, Value>)| {
        let (is, num) = (|k: &str| h[k].as_bool().unwrap_or(false), |k: &str| h[k].as_f64().unwrap_or(0.0));
        let mut s = serde_json::Map::new();
        let mut put = |k: &str, x: f64| drop(s.insert(k.into(), json!(round(x))));
        let reaction = is("reaction") && !is("direct");
        let reacts = is("reaction") || is("amped") || h["cat"].as_str().is_some_and(|x| !x.is_empty());
        if !reaction && num("mult") != 0.0 && h["of"] != "em" {
            put(h["of"].as_str().unwrap_or("atk"), num("base"));
        }
        if if reaction { num("em") > 0.0 } else { reacts || h["of"] == "em" || num("flat") != 0.0 } {
            put("em", num("em"));
        }
        if num("cr") > 0.0 && num("cd") > 0.0 {
            put("cr", num("cr"));
            put("cd", num("cd"));
        }
        if !is("reaction") {
            put("dmgp", num("dmgp") + num("elep"));
        }
        if num("rb") != 0.0 && reacts {
            put("rb", num("rb"));
        }
        put("res", num("res"));
        let gives: Vec<usize> = boosts
            .iter()
            .map(|(k, v)| {
                let v: serde_json::Map<String, Value> = v.as_object().into_iter().flatten().map(|(s, x)| (s.clone(), json!(round(x.as_f64().unwrap_or(0.0))))).collect();
                once(&mut gives, &mut seen[1], json!([order[k.as_str()], v]))
            })
            .collect();
        let names = reactions.get(&(*f, h["char"].as_str().unwrap_or(""), h["abil"].as_str().unwrap_or("")));
        // a reaction by itself takes the mastery of its moment
        let taken = if reaction { *f } else { h["snap"].as_i64().unwrap_or(*f) };
        json!([h["cause"], h["ele"], names.unwrap_or(&vec![]), once(&mut stats, &mut seen[0], Value::Object(s)), gives, taken])
    };
    let why = hits.iter().zip(all).map(one).collect();
    (why, stats, gives)
}

/// Дочерний процесс: задача — со стандартного ввода, ответ — в вывод.
pub fn child() {
    let mut text = String::new();
    std::io::stdin().read_to_string(&mut text).expect("stdin");
    let t: Task = serde_json::from_str(&text).expect("a task");
    let v: Vec<Result<Score, String>> = t.items.iter().map(|m| score(m, &t)).collect();
    let v: Vec<Value> = v.into_iter().map(|r| r.map_or_else(|e| json!({"error": e}), |s| json!(s))).collect();
    std::io::stdout().write_all(json!(v).to_string().as_bytes()).expect("stdout");
}

/// Оценить в отдельном процессе. `threads` — сколько ему потоков.
pub fn run(t: &Task, threads: usize, limit: Duration) -> Result<Vec<Value>, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut p = Command::new(exe)
        .arg("eval")
        .env("RAYON_NUM_THREADS", threads.to_string())
        .env("ANANKE_MEM_GB", "1.2")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("не запустился счёт: {e}"))?;
    let task = serde_json::to_string(t).map_err(|e| e.to_string())?;
    let mut to = p.stdin.take().expect("piped");
    let (mut out, mut err) = (p.stdout.take().expect("piped"), p.stderr.take().expect("piped"));
    let write = std::thread::spawn(move || drop(to.write_all(task.as_bytes())));
    let read = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = out.read_to_string(&mut s);
        s
    });
    let bad = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = err.read_to_string(&mut s);
        s
    });
    let t0 = Instant::now();
    let done = loop {
        match p.try_wait().map_err(|e| e.to_string())? {
            Some(s) => break Some(s),
            None if t0.elapsed() > limit => {
                let _ = p.kill();
                let _ = p.wait();
                break None;
            }
            None => std::thread::sleep(Duration::from_millis(5)),
        }
    };
    let _ = write.join();
    let (out, bad) = (read.join().unwrap_or_default(), bad.join().unwrap_or_default());
    match done {
        None => Err(format!("счёт не уложился в {} с и остановлен: проверьте циклы в ротации", limit.as_secs())),
        Some(s) if s.success() => serde_json::from_str(&out).map_err(|e| format!("непонятный ответ счёта: {e}")),
        Some(_) if bad.contains("memory limit") => Err("счёту не хватило памяти: скорее всего, в ротации бесконечный цикл".into()),
        // сообщение паники — первая строка после места в коде
        Some(_) => Err(format!("бой прервался: {}", bad.lines().filter(|l| !l.trim().is_empty() && !l.contains("panicked at") && !l.starts_with("note:")).next().unwrap_or("причина неизвестна"))),
    }
}
