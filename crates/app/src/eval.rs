//! Оценка вариантов. Считает отдельный процесс (`heimersin eval`): ошибка в бою, бесконечный цикл в ротации или нехватка
//! памяти не роняют сервер.

use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use pronoia::search::hp;
use pronoia::search::measure::Measure;
use ananke::sim::enemy::Hp;
use ananke::sim::eval::Fight;
use ananke::sim::trace::Samples;
use ananke::sim::types::tag;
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
    /// Fights whose text was played to the end before the time limit, and fights with an action that cannot be played. Not the
    /// measure of the search and the Base, which asks for six rounds in which everyone casts: an optional burst that is a whole
    /// turn and is skipped leaves such a round out.
    pub whole: usize,
    pub skipped: usize,
    /// Средняя длина боя, с.
    pub seconds: f64,
    /// The HP of the enemy, if the model asks for it and something in the team looks at it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hp: Option<f64>,
    pub detail: Option<Value>,
}

/// Проверочные расклады, те же, что у `score`.
fn measure(lag: (i32, i32)) -> Measure {
    Measure::new(2400 * ROUNDS as i32, ROUNDS as u32).lag(lag.0, lag.1)
}

/// The measure with the conditions of the model that its config does not hold: the HP of the enemy, found for the fights of `c`.
pub fn conditions(c: Measure, m: &Model, src: &str) -> Result<Measure, String> {
    Ok(if m.hp && hp::matters(&c, src)? { hp::own(&c, src, None)?.0 } else { c })
}

pub fn score(m: &Model, t: &Task) -> Result<Score, String> {
    let src = m.text()?;
    if !m.has_rotation() {
        return Err("ротации ещё нет: запустите поиск или впишите круги".into());
    }
    let c = conditions(measure(t.lag).check(t.rolls.clamp(1, 3000)), m, &src)?;
    let plain = Measure { hp: c.hp, ..measure(t.lag) };
    let f = c.fight(&src)?;
    let one = |g: Fight| {
        let mut g = g;
        c.play(&mut g).map(|_| (c.value(&g), g.sim.dropped > 0, g.sim.results(), g.sim.run.ended))
    };
    let v: Vec<_> = c.roots(&f).into_par_iter().map(one).collect::<Result<_, String>>()?;
    let skipped = v.iter().filter(|x| x.1).count();
    let s = c.stats_of(v.iter().map(|x| Some(x.0)).collect());
    let length: f64 = v.iter().map(|x| x.2[s.end.min(x.2.len() - 1)].0 as f64).sum::<f64>() / v.len() as f64;
    Ok(Score {
        mean: s.mean,
        se: s.se,
        min: s.min,
        whole: v.iter().filter(|x| x.3).count(),
        skipped,
        seconds: length / 60.0,
        hp: match c.hp {
            Hp::Pool(x) => Some(x),
            Hp::Full => None,
        },
        each: s.each,
        detail: if t.detail { Some(detail(&plain, &c, &src, m)?) } else { None },
    })
}

/// Бой со следом и бухгалтерией урона; строки следа.
/// Without `ask` the last part of the answer is the attacks that conditional bonuses are for ([`ananke::sim::Sim::samples`]). With them the third
/// part is when every bonus acts ([`ananke::sim::Sim::watched`]).
fn traced(m: &Measure, mut f: Fight, ask: Option<Samples>) -> Result<(Vec<Value>, Fight, Vec<Value>, Samples), String> {
    f.sim.attach_trace();
    f.sim.attach_ledger();
    match ask {
        None => f.sim.attach_samples(),
        Some(samples) => f.sim.attach_watch(samples),
    }
    m.play(&mut f)?;
    let (watched, samples) = (f.sim.watched(), f.sim.samples());
    let lines = f.sim.trace.take().expect("a trace").lines;
    Ok((lines.iter().filter_map(|l| serde_json::from_str(l).ok()).collect(), f, watched, samples))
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

/// The stats from which the kit of this character counts what it adds to the damage of hits as a number, besides or instead of a percent of
/// a stat. The engine keeps only the sum. `None` for a kit that adds none: a number in its hits comes from a teammate or a weapon, and which
/// of the character's own stats make that one bigger is not known. A test looks for kits missing here.
pub(crate) fn flat_from(char: &str) -> Option<&'static [&'static str]> {
    Some(match char {
        "furina" | "yelan" | "nilou" | "hutao" | "sangonomiyakokomi" | "mualani" | "candace" | "sigewinne" | "thoma" | "neuvillette" | "dehya" | "layla"
        | "zhongli" | "baizhu" | "kamisatoayato" | "luminehydro" | "vodyanitsa" | "columbina" => &["hp"],
        "nahida" | "nefer" | "aino" | "lauma" | "alhaitham" | "mitya" | "sethos" | "citlali" | "lanyan" | "cyno" | "yumemizukimizuki" => &["em"],
        "chiori" | "albedo" | "gorou" | "kachina" | "zibai" | "aratakiitto" | "linnea" | "xilonen" | "yunjin" => &["def"],
        "arlecchino" | "clorinde" | "durin" | "emilie" | "escoffier" | "jahoda" | "kinich" | "mavuika" | "nicole" | "qiqi" | "razor" | "shenhe" | "valeriy"
        | "varesa" | "xianyun" | "yaemiko" => &["atk"],
        "kukishinobu" => &["hp", "em"],
        "illuga" => &["em", "def"],
        "sayu" => &["atk", "em"],
        // from base ATK, which no bonus changes
        "faruzan" => &[],
        _ => return None,
    })
}

/// Which bonuses made this hit bigger and what of each: a bonus to ATK does nothing for a hit counted from HP. With them what
/// lowers the enemy's resistance and defense.
fn boosts(h: &Value) -> serde_json::Map<String, Value> {
    let (is, num) = (|k: &str| h[k].as_bool().unwrap_or(false), |k: &str| h[k].as_f64().unwrap_or(0.0));
    let (of, own) = (h["of"].as_str().unwrap_or("atk"), format!("{}p", h["ele"].as_str().unwrap_or("").replace("physical", "phy")));
    // a reaction by itself: its damage comes from the level of the character and their mastery
    let reaction = is("reaction") && !is("direct");
    let reacts = is("reaction") || is("amped") || h["cat"].as_str().is_some_and(|x| !x.is_empty());
    let flat = if num("flat") != 0.0 && !reaction { flat_from(h["char"].as_str().unwrap_or("")).unwrap_or(&[]) } else { &[] };
    let scales = |k: &str| !reaction && (of == k && num("mult") != 0.0 || flat.contains(&k));
    let counts = |stat: &str| match stat {
        "atk" | "atkp" => scales("atk"),
        "hp" | "hpp" => scales("hp"),
        "def" | "defp" => scales("def"),
        // a lunar reaction is made of the damage of several characters and carries no stats of its own
        "em" => if reaction { num("em") > 0.0 } else { reacts || scales("em") },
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
fn detail(plain: &Measure, c: &Measure, src: &str, m: &Model) -> Result<Value, String> {
    let some: Vec<Fight> = c.roots(&c.fight(src)?).into_iter().take(DETAIL).collect();
    // when a bonus to attacks acts can be asked only about an attack it is for, so such attacks are looked for here
    let mut samples = Samples::new();
    let mut logs: Vec<Vec<Value>> = vec![];
    for (log, _, _, found) in some.into_par_iter().map(|f| traced(c, f, None)).collect::<Result<Vec<_>, String>>()? {
        logs.push(log);
        for (k, x) in found {
            if samples.get(&k).is_none_or(|y| y.2 < x.2) {
                samples.insert(k, x);
            }
        }
    }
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
    let (log, f, watched, _) = traced(plain, plain.fight(src)?, Some(samples))?;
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
    let (len, dmg) = f.sim.result();
    // A round ends where everyone has cast. Where that glues written rounds together, such as after a skipped burst that was a whole
    // turn, the rounds of the text are shown instead.
    let counts = (1..=m.rounds.len()).map(|n| Ok(plain.fight(&m.program(n)?)?.actions() as u64)).collect::<Result<Vec<_>, String>>();
    let cast = &f.sim.rotations.closed;
    let written = counts.ok().and_then(|counts| borders(&line, &counts)).map(|v| v.into_iter().take_while(|&at| at < len).collect::<Vec<_>>());
    let closed = written.filter(|v| v.len() > cast.len()).unwrap_or_else(|| cast.clone());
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
    let acts: HashMap<u64, &str> = line.iter().filter_map(|e| Some((e["id"].as_u64()?, e["char"].as_str().or(e["swap"].as_str())?))).collect();
    let wearers = |k: &str| f.sim.chars.iter().filter(|c| c.key == k || c.weapon.key == k || c.sets.contains_key(k)).map(|c| &*c.key).collect::<Vec<_>>();
    let ribbon = ribbon(&log, &closed, len, &ranges, &Watch { list: &watched, acts, wearers: &wearers });
    Ok(json!({
        "characters": own.iter().map(|(k, v)| (k.clone(), share(*v))).collect::<BTreeMap<_, _>>(),
        "hits": hits, "buffs": buffs, "rolls": n, "ribbon": ribbon,
        "line": line, "energy": energy(&log, f.sim.chars.iter().map(|c| (&*c.key, c.energy_max))), "closed": closed, "ended": f.sim.run.ended, "end": len, "calm": dmg * 60.0 / len.max(1) as f64,
    }))
}

/// The frame at which each written round gives way to the next: that of the switch before its first press, or of the press itself
/// when the same character goes on. `counts` are the actions in the first one, two and more rounds. `None` if a press is not from these
/// rounds or they were not played in their order.
fn borders(line: &[Value], counts: &[u64]) -> Option<Vec<i32>> {
    let mut out = vec![];
    for (i, e) in line.iter().enumerate() {
        if e.get("swap").is_some() || e["auto"] == true {
            continue;
        }
        let place = e["place"].as_u64()?;
        let round = counts.iter().position(|&n| place < n)?;
        if round < out.len() {
            return None;
        }
        let swap = line[..i].last().filter(|x| x.get("swap").is_some());
        let at = swap.map_or(&e["f"], |x| &x["f"]).as_i64()? as i32;
        out.resize(round, at);
    }
    (!counts.is_empty()).then_some(out)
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

/// What acted in the fight and who could have given it.
struct Watch<'a> {
    /// What [`ananke::sim::Sim::watched`] tells.
    list: &'a [Value],
    /// The character of each press, by its number.
    acts: HashMap<u64, &'a str>,
    /// Whose character, weapon or set this is.
    wearers: &'a dyn Fn(&str) -> Vec<&'a str>,
}

type Spans = Vec<(i64, i64)>;

/// Stretches that touch become one; an effect set again as it ends misses a frame.
fn joined(mut v: Spans) -> Spans {
    v.sort();
    let mut out: Spans = vec![];
    for (a, b) in v {
        match out.last_mut() {
            Some(x) if a <= x.1 + 2 => x.1 = x.1.max(b),
            _ => out.push((a, b)),
        }
    }
    out
}

impl<'a> Watch<'a> {
    fn spans(x: &Value) -> Spans {
        x["spans"].as_array().into_iter().flatten().filter_map(|s| Some((s[0].as_i64()?, s[1].as_i64()?))).collect()
    }
    /// The bonus on every character it gives something to; on all who have it if it gives nothing to anyone.
    fn of<'b>(&'b self, key: &'b str) -> impl Iterator<Item = &'b Value> {
        let gave = |x: &Value| x["gave"].as_array().is_some_and(|g| !g.is_empty());
        let own = move |x: &&Value| x["key"] == key && x["kind"] != "element";
        let any = self.list.iter().filter(own).any(gave);
        self.list.iter().filter(own).filter(move |x| !any || gave(x))
    }
    /// The character who gives this bonus: whose talent it is or who carries the weapon or the set. If several do, the one whose press
    /// set it. Nothing for what the whole team gives, such as a resonance.
    fn giver(&self, key: &str) -> Option<&'a str> {
        let who = (self.wearers)(crate::meta::source_key(key)?);
        let by = self.of(key).flat_map(|x| x["spans"].as_array().into_iter().flatten()).find_map(|s| self.acts.get(&s[2].as_u64()?));
        let on = who.iter().copied().find(|c| self.of(key).any(|x| x["on"] == *c));
        [by.copied(), on].into_iter().flatten().find(|x| who.contains(x)).or(who.first().copied())
    }
    /// How big the bonus is over the time, as steps `[frame, share of its most]`, if it changes.
    fn grows(&self, key: &str) -> Vec<(i64, f64)> {
        let mut steps: Vec<(i64, f64)> = vec![];
        // the character whose bonus changes the most often tells the most
        let Some(x) = self.of(key).max_by_key(|x| x["gave"].as_array().map_or(0, Vec::len)) else { return steps };
        let gave = || x["gave"].as_array().into_iter().flatten().filter_map(|g| Some((g[0].as_i64()?, g[1].as_object()?)));
        let mut most: BTreeMap<&str, f64> = BTreeMap::new();
        for (k, v) in gave().flat_map(|g| g.1) {
            let m = most.entry(k).or_default();
            *m = m.max(v.as_f64().unwrap_or(0.0).abs());
        }
        for (f, g) in gave() {
            let part = g.iter().map(|(k, v)| v.as_f64().unwrap_or(0.0).abs() / most[k.as_str()]).fold(0.0, f64::max);
            let part = (part * 100.0).round() / 100.0;
            if steps.last().is_none_or(|x| x.1 != part) {
                steps.push((f, part));
            }
        }
        if steps.len() < 2 { vec![] } else { steps }
    }
}

/// The fight as it goes: every hit with its time, and when each bonus acts, exactly.
///
/// `buffs`: `from` is the character who gives it, `on` those who have it, none if it is on the enemy; `grows` is [`Watch::grows`]; `under`
/// counts the hits of each round it acted on, whether they had a use for it or not; `by` is the share of the round's damage it made bigger.
/// Those that made no hit bigger are listed after the others. `lasts`: the frames it is set for, null if it has no end.
///
/// `enemy`: which elements were on the first enemy and when, and the reactions: `[frame, name, character]`.
///
/// `why` explains each hit in the same order: `[press, element, reactions, stats, gives, seen, kind]`. The press is an `id` of `line`, 0 if it is not
/// known; `stats` and `gives` are places in the lists of those names, where equal ones are kept once; `seen` is the frame at which the stats
/// were taken; [`kind`] is what damage it is. A give is a bonus, by its place in `buffs`, and what it added to this hit.
fn ribbon(log: &[Value], closed: &[i32], end: i32, ranges: &Ranges, watch: &Watch) -> Value {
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
    let mut buffs = vec![];
    let mut add = |k: &str, range: Value, give: Value| {
        let (mut under, mut part, mut on) = ([0; ROUNDS], [0.0; ROUNDS], vec![]);
        let mut spans: Spans = vec![];
        for x in watch.of(k) {
            let own = Watch::spans(x);
            let whose = |h: &Value| x["on"].is_null() || x["on"] == h["char"];
            hits.iter().filter(|(f, h)| whose(h) && own.iter().any(|s| (s.0..=s.1).contains(f))).for_each(|(f, _)| under[round(*f)] += 1);
            spans.extend(own);
            on.extend(x["on"].as_str());
        }
        hits.iter().zip(&all).filter(|x| x.1.contains_key(k)).for_each(|((f, h), _)| part[round(*f)] += dmg(h));
        let lasts = watch.of(k).filter_map(|x| x["lasts"].as_i64()).max();
        let by: Vec<f64> = part.iter().zip(&total).map(|(a, b)| if *b > 0.0 { a / b } else { 0.0 }).collect();
        buffs.push(json!({
            "id": k, "name": source(k), "en": source_en(k), "give": give, "range": range, "spans": joined(spans), "by": by,
            "from": watch.giver(k), "on": on, "grows": watch.grows(k), "under": under, "lasts": lasts,
        }));
    };
    for k in keys.keys() {
        add(k, json!(ranges[*k]), json!(most(&ranges[*k])));
    }
    let mut idle: BTreeMap<&str, Ranges> = BTreeMap::new();
    for x in watch.list.iter().filter(|x| x["kind"] != "element") {
        let k = x["key"].as_str().unwrap_or("");
        if !keys.contains_key(k) {
            let own = idle.entry(k).or_default();
            x["gave"].as_array().into_iter().flatten().for_each(|g| widen(own, k, &g[1]));
        }
    }
    for (k, mut r) in idle {
        let r = r.remove(k).unwrap_or_default();
        add(k, json!(r), json!(most(&r)));
    }
    let elements: Vec<Value> = watch.list.iter().filter(|x| x["kind"] == "element").map(|x| json!({"id": x["key"], "spans": Watch::spans(x)})).collect();
    let mut reactions: Vec<Value> = vec![];
    for v in log.iter().filter(|v| v["ev"] == "reaction" && v["f"].as_i64().unwrap_or(0) <= end as i64) {
        let x = json!([v["f"], v["name"], v["char"]]);
        if !reactions.contains(&x) {
            reactions.push(x);
        }
    }
    json!({
        "chars": chars, "abils": abils, "hits": list, "buffs": buffs, "why": why.0, "stats": why.1, "gives": why.2,
        "enemy": {"elements": elements, "reactions": reactions},
    })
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
        json!([h["cause"], h["ele"], names.unwrap_or(&vec![]), once(&mut stats, &mut seen[0], Value::Object(s)), gives, taken, kind(h["tag"].as_u64().unwrap_or(0) as u8)])
    };
    let why = hits.iter().zip(all).map(one).collect();
    (why, stats, gives)
}

/// What kind of damage this is by the name on the page: an attack of the character or a reaction. The elements of swirls stand beside.
fn kind(t: u8) -> &'static str {
    match t {
        tag::NORMAL => "normal",
        tag::EXTRA => "charged",
        tag::PLUNGE => "plunge",
        tag::ELEMENTAL_ART | tag::ELEMENTAL_ART_HOLD => "skill",
        tag::ELEMENTAL_BURST => "burst",
        tag::OVERLOAD => "overload",
        tag::SUPERCONDUCT => "superconduct",
        tag::EC => "electrocharged",
        tag::SHATTER => "shatter",
        tag::SWIRL_PYRO | tag::SWIRL_HYDRO | tag::SWIRL_CRYO | tag::SWIRL_ELECTRO => "swirl-pyro",
        tag::BURNING => "burning",
        tag::BLOOM | tag::BOUNTIFUL_CORE => "bloom",
        tag::BURGEON => "burgeon",
        tag::HYPERBLOOM => "hyperbloom",
        tag::REACTION_LUNAR_CHARGE | tag::DIRECT_LUNAR_CHARGED => "lunarcharged",
        tag::REACTION_LUNAR_CRYSTALLIZE | tag::DIRECT_LUNAR_CRYSTALLIZE => "lunarcrystallize",
        tag::DIRECT_LUNAR_BLOOM => "lunarbloom",
        tag::REACTION_STELLAR_SWIRL | tag::DIRECT_STELLAR_SWIRL => "stellarswirl",
        tag::DIRECT_STELLAR_CONDUCT => "stellarconduct",
        _ => "other",
    }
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
