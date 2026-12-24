//! Оценка вариантов. Считает отдельный процесс (`heimersin eval`): ошибка в бою, бесконечный цикл в ротации или нехватка
//! памяти не роняют сервер.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ananke::search::measure::Measure;
use ananke::sim::eval::Fight;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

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
        c.play(&mut g).map(|_| (c.value(&g), g.sim.dropped > 0, g.sim.result().0 as f64 / 60.0))
    };
    let v: Vec<_> = c.roots(&f).into_par_iter().map(one).collect::<Result<_, String>>()?;
    let n = v.len() as f64;
    let each: Vec<f64> = v.iter().map(|x| x.0.value).collect();
    let mean = each.iter().sum::<f64>() / n;
    let se = (each.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0) / n).sqrt();
    Ok(Score {
        mean,
        se,
        min: each.iter().copied().fold(f64::INFINITY, f64::min),
        whole: v.iter().filter(|x| x.0.whole).count(),
        skipped: v.iter().filter(|x| x.1).count(),
        seconds: v.iter().map(|x| x.2).sum::<f64>() / n,
        each,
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

/// Кто чем бьёт, какие прибавки накрывают урон и лента боя.
fn detail(plain: &Measure, c: &Measure, src: &str) -> Result<Value, String> {
    let some: Vec<Fight> = c.roots(&c.fight(src)?).into_iter().take(DETAIL).collect();
    let logs: Vec<Vec<Value>> = some.into_par_iter().map(|f| traced(c, f).map(|x| x.0)).collect::<Result<_, String>>()?;
    let (mut total, n) = (0.0, logs.len() as f64);
    let mut hits: BTreeMap<(String, String), (f64, f64)> = BTreeMap::new();
    let mut buffs: BTreeMap<String, (f64, BTreeMap<String, f64>, Value)> = BTreeMap::new();
    let mut own: BTreeMap<String, f64> = BTreeMap::new();
    for h in logs.iter().flatten().filter(|v| v["ev"] == "hit") {
        let (who, dmg) = (h["char"].as_str().unwrap_or("?").to_string(), h["dmg"].as_f64().unwrap_or(0.0));
        total += dmg;
        *own.entry(who.clone()).or_default() += dmg;
        let x = hits.entry((who.clone(), h["abil"].as_str().unwrap_or("?").to_string())).or_default();
        x.0 += dmg;
        x.1 += 1.0;
        for (k, v) in h["parts"].as_object().into_iter().flatten() {
            let b = buffs.entry(k.clone()).or_insert_with(|| (0.0, BTreeMap::new(), v.clone()));
            b.0 += dmg;
            *b.1.entry(who.clone()).or_default() += dmg;
        }
    }
    if total <= 0.0 {
        return Err("в бою нет урона".into());
    }
    // лента — бой без случайности, задержка перед действием средняя
    let (log, f) = traced(plain, plain.fight(src)?)?;
    // пока смены не было, на поле тот, с кого бой начался: его первое нажатие и есть первое событие
    let mut on = String::new();
    let mut line = vec![];
    for v in &log {
        match v["ev"].as_str() {
            Some("swap") => {
                on = v["to"].as_str().unwrap_or("").into();
                line.push(json!({"f": v["f"], "swap": on}));
            }
            // навык, который герой делает сам при выходе, — не нажатие
            Some("action") if v["action"] != "swap" => {
                let auto = !on.is_empty() && v["char"] != on.as_str();
                line.push(json!({"f": v["f"], "char": v["char"], "action": v["action"], "params": v["params"], "auto": auto}));
            }
            _ => {}
        }
    }
    let share = |x: f64| x / total;
    let mut hits: Vec<Value> = hits.into_iter().map(|((c, a), (d, k))| json!({"char": c, "abil": a, "share": share(d), "count": k / n})).collect();
    hits.sort_by(|a, b| b["share"].as_f64().unwrap_or(0.0).total_cmp(&a["share"].as_f64().unwrap_or(0.0)));
    let name = names();
    let mut buffs: Vec<Value> = buffs
        .into_iter()
        .map(|(k, (d, by, give))| {
            let by: BTreeMap<String, f64> = by.into_iter().map(|(c, x)| (c.clone(), x / own[&c])).collect();
            json!({"name": name.get(k.as_str()), "id": k, "share": share(d), "by": by, "give": give})
        })
        .collect();
    buffs.sort_by(|a, b| b["share"].as_f64().unwrap_or(0.0).total_cmp(&a["share"].as_f64().unwrap_or(0.0)));
    let (len, dmg) = f.sim.result();
    Ok(json!({
        "heroes": own.iter().map(|(k, v)| (k.clone(), share(*v))).collect::<BTreeMap<_, _>>(),
        "hits": hits, "buffs": buffs, "rolls": n,
        "line": line, "closed": f.sim.rotations.closed, "end": len, "calm": dmg * 60.0 / len.max(1) as f64,
    }))
}

/// Русские названия эффектов: из библиотеки ананке, остальные ключи страница показывает как есть.
fn names() -> BTreeMap<&'static str, &'static str> {
    const FILES: [&str; 7] = [
        include_str!("../../ananke/data/effects/anastasya.toml"),
        include_str!("../../ananke/data/effects/common.toml"),
        include_str!("../../ananke/data/effects/danica.toml"),
        include_str!("../../ananke/data/effects/odette.toml"),
        include_str!("../../ananke/data/effects/sets.toml"),
        include_str!("../../ananke/data/effects/weapons.toml"),
        include_str!("../../ananke/data/effects/yaemiko.toml"),
    ];
    let mut out = BTreeMap::new();
    for part in FILES.iter().flat_map(|f| f.split("[[effect]]").skip(1)) {
        let get = |k: &str| part.lines().find_map(|l| l.strip_prefix(k)?.trim().strip_prefix('=')?.trim().strip_prefix('"')?.split('"').next());
        if let (Some(id), Some(name)) = (get("id"), get("name")) {
            out.insert(id, name);
        }
    }
    out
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
