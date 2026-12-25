//! Ротация как линии: баффы, удары и касты на одной шкале времени (docs/theory/lines.md).
//!
//! `align ротация.txt [-o out] [-top n | -real] [-steps n] [-energy k] [-check k] [-lag от,до] [-lines] [-why]`
//!
//! Один бой записывается с причинами: от какого действия пошёл каждый удар и каждый бафф. Действие —
//! то, что можно двигать; удары и баффы едут за ним. Перестановка оценивается без нового боя: у каждого удара
//! пересчитываются множители по баффам, которые окажутся над ним. Потом все перестановки
//! играются по-настоящему, и предсказание сравнивается с боем.
//!
//! Перестановки: выход целиком на другое место круга; одно-два действия из выхода — отдельным выходом
//! или в другой выход того же героя; копия обычной атаки отдельным выходом. Каждая — в одном круге и сразу
//! во всех, где она возможна.
//!
//! `-steps n` — применить лучшую из первых `-top` по предсказанию (с `-real` — из всех), если бой её подтвердил,
//! и повторить; `-energy k` — подтверждать на `k` раскладах случайной энергии. `-lines` — напечатать линии,
//! `-why` — откуда ошибка предсказания. Чего модель не знает: реакции и ауры после перестановки, замену
//! призванного раньше срока.

use std::collections::{BTreeMap, HashMap};

use pronoia::search::measure::{Measure, SEARCH_SEED};
use ananke::sim::mods::Kind;
use ananke::sim::run::Step;
use ananke::sim::types::Action;
use rayon::prelude::*;

const SWAP: i32 = 12;
const STAY: i32 = 60;

/// Прибавки к статам от одного баффа: атака, атака %, мастерство, шанс, урон крита, бонус урона (с бонусом
/// стихии), бонус реакций.
type Part = [f64; 7];

#[derive(Clone)]
struct Hit {
    act: usize,
    f: i32,
    snap: i32,
    who: usize,
    abil: String,
    ele: String,
    dmg: f64,
    /// База атаки, множитель, плоская часть.
    batk: f64,
    atkp: f64,
    atkf: f64,
    plain: bool,
    share: f64,
    em: f64,
    cr: f64,
    cd: f64,
    bonus: f64,
    rb: f64,
    res: f64,
    kind: Formula,
    parts: Vec<(usize, Part)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Formula {
    Common,
    Amped,
    Direct,
    Reaction,
}

/// Ключ линии: на ком и что.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
struct Key {
    /// Герой; у врага — [`FOE`].
    on: usize,
    name: String,
}
const FOE: usize = 9;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Sort {
    /// Читается, когда снимаются статы.
    Stat,
    /// Читается в момент удара.
    Late,
    Resist,
}

struct Line {
    key: Key,
    sort: Sort,
    ele: String,
    value: f64,
    /// Чем держится: линия-статус и условие на поле (0 — нет, 1 — герой на поле, 2 — вне его).
    driver: usize,
    field: u8,
}

/// Бафф поставлен: действие, через сколько кадров и на сколько.
#[derive(Clone, Copy)]
struct Set {
    line: usize,
    act: usize,
    at: i32,
    len: i32,
}

#[derive(Clone)]
struct Act {
    f: i32,
    who: usize,
    text: String,
    /// Вид: герой, действие и номер атаки в серии.
    kind: (usize, String, usize),
    /// Сколько кадров откат после него, если он тратит заряд.
    cd: Option<i32>,
    charges: i32,
}

#[derive(Clone, PartialEq, Debug)]
struct Exit {
    who: usize,
    acts: Vec<usize>,
}
type Circles = Vec<Vec<Exit>>;
/// Вид действия: герой, что делает и номер атаки в серии; `swap` — выход на поле.
type Kind3 = (usize, String, usize);

/// Энергия пришла или (меньше нуля) потрачена взрывом.
#[derive(Clone, Copy)]
struct Gain {
    act: usize,
    at: i32,
    who: usize,
    sum: f64,
    /// У частицы — был ли герой на поле.
    active: Option<bool>,
}

struct Fight {
    names: Vec<String>,
    acts: Vec<Act>,
    circles: Circles,
    hits: Vec<Hit>,
    lines: Vec<Line>,
    sets: Vec<Set>,
    /// Кадры между соседними действиями: что было до первого, его вид и второе (смена — пустая строка).
    gaps: HashMap<(String, Kind3, String), i32>,
    /// Кто на поле в начале боя.
    opens: usize,
    energy: Vec<Gain>,
    /// Энергия героев: на старте и потолок.
    full: Vec<(f64, f64)>,
    len: i32,
    damage: f64,
    /// Кадры от последнего действия до конца.
    tail: i32,
}

fn num(v: &serde_json::Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}

/// Промежутки, где `on(f)` верно.
fn spans(on: &[bool]) -> Vec<(i32, i32)> {
    let mut out = vec![];
    let mut from = None;
    for (f, &x) in on.iter().chain([&false]).enumerate() {
        match (from, x) {
            (None, true) => from = Some(f as i32),
            (Some(a), false) => {
                out.push((a, f as i32));
                from = None;
            }
            _ => {}
        }
    }
    out
}

fn record(m: &Measure, src: &str) -> Fight {
    let program = m.circles(src).expect("circles");
    let mut f = m.roots(&m.fight(src).expect("fight")).swap_remove(0);
    f.sim.attach_ledger();
    f.sim.attach_causes();
    let full: Vec<(f64, f64)> = f.sim.chars.iter().map(|c| (c.energy, c.energy_max)).collect();
    let names: Vec<String> = f.sim.chars.iter().map(|c| c.key.clone()).collect();
    let n = names.len();
    // по кадрам: что действует, что даёт постоянный бафф с условием, кто на поле, заряды
    let mut index: BTreeMap<Key, usize> = BTreeMap::new();
    let mut live: Vec<Vec<bool>> = vec![];
    let mut info: Vec<(Sort, String, f64, bool)> = vec![];
    let mut field: Vec<usize> = vec![];
    let mut charges: Vec<Vec<[i32; 2]>> = vec![];
    let mut now = 0usize;
    while f.to_boundary().expect("fight") == Step::Frame && f.sim.f < m.d {
        f.frame().expect("frame");
        now = f.sim.f as usize;
        field.resize(now + 1, f.sim.player.active);
        charges.resize(now + 1, f.sim.chars.iter().map(|c| [c.charges(Action::Skill), c.charges(Action::Burst)]).collect());
        let mut see = |key: Key, sort: Sort, ele: String, value: f64, forever: bool, on: bool| {
            let i = *index.entry(key).or_insert_with(|| {
                live.push(vec![]);
                info.push((sort, ele, value, forever));
                live.len() - 1
            });
            info[i].3 &= forever;
            live[i].resize(now + 1, false);
            live[i][now] = on;
        };
        for (c, ch) in f.sim.chars.iter().enumerate() {
            for md in ch.mods.iter().filter(|x| x.active(f.sim.f)) {
                let key = Key { on: c, name: md.key.to_string() };
                let forever = md.dur < 0;
                let (sort, on) = match &md.kind {
                    Kind::Stat { amount, .. } => (Sort::Stat, !forever || amount.call(&f.sim).is_some_and(|v| v.iter().any(|x| *x != 0.0))),
                    Kind::Status | Kind::Attack(_) | Kind::ReactBonus(_) => (Sort::Late, true),
                    _ => continue,
                };
                see(key, sort, String::new(), 0.0, forever, on);
            }
        }
        for md in f.sim.combat.enemies[0].mods.iter().filter(|x| x.active(f.sim.f)) {
            let key = Key { on: FOE, name: md.key.to_string() };
            match &md.kind {
                Kind::Resist { ele, value } => see(key, Sort::Resist, ele.name().to_string(), *value, false, true),
                Kind::Status => see(key, Sort::Late, String::new(), 0.0, false, true),
                _ => {}
            }
        }
    }
    live.iter_mut().for_each(|v| v.resize(now + 1, false));
    let (len, damage) = f.sim.result();
    let trace = f.sim.trace.take().expect("trace");
    let log = trace.causes.expect("causes");

    // действия: программа по кругам; что в ней не записано, герой сделал сам
    let mut acts: Vec<Act> = vec![];
    let mut of_cause: HashMap<u32, usize> = HashMap::new();
    let mut circles: Circles = vec![];
    let mut raw = log.acts.iter().peekable();
    let mut series = 0;
    let mut gaps: HashMap<(String, Kind3, String), i32> = HashMap::new();
    // действие до предыдущего
    let mut past = String::new();
    let opens = field.get(1).copied().unwrap_or(0);
    let mut before: Option<usize> = None;
    let mut arrive = 1;
    for line in &program {
        let mut circle: Vec<Exit> = vec![];
        for exit in line.split("; ") {
            let (who, list) = exit.split_once(' ').expect("exit");
            let who = names.iter().position(|x| x == who).expect("hero");
            let mut e = Exit { who, acts: vec![] };
            for want in list.split(", ") {
                loop {
                    let a = raw.next().unwrap_or_else(|| panic!("{want}: no action in the fight"));
                    if a.action == Action::Swap {
                        if let Some(b) = before.take() {
                            let g = a.f - acts[b].f;
                            let x: &mut i32 = gaps.entry((past.clone(), acts[b].kind.clone(), String::new())).or_insert(g);
                            // смена могла ждать своего отката
                            *x = (*x).min(g);
                        }
                        past = String::new();
                        arrive = a.f + SWAP;
                        of_cause.insert(a.cause, acts.len());
                        series = 0;
                        continue;
                    }
                    if a.text != want {
                        // сам: причина — следующее действие программы
                        of_cause.insert(a.cause, acts.len());
                        continue;
                    }
                    let kind = (who, a.text.clone(), if a.action == Action::Attack { series } else { 0 });
                    series = if a.action == Action::Attack { series + 1 } else { 0 };
                    let g = a.f - before.map_or(arrive, |b| acts[b].f);
                    let from = before.map_or((who, "swap".to_string(), 0), |b| acts[b].kind.clone());
                    let x = gaps.entry((past.clone(), from.clone(), a.text.clone())).or_insert(g);
                    *x = (*x).min(g);
                    past = from.1;
                    // заряд тратится не сразу
                    let slot = match a.action {
                        Action::Skill => Some(0),
                        Action::Burst => Some(1),
                        _ => None,
                    };
                    let mut cd = None;
                    let mut most = 1;
                    if let Some(s) = slot {
                        let at = a.f as usize;
                        let had = charges[at][who][s];
                        most = charges[1][who][s].max(1);
                        if (at..(at + 45).min(now)).any(|x| charges[x][who][s] < had) {
                            let spent = (at..now).find(|&x| charges[x][who][s] < had).unwrap();
                            cd = (spent..now).find(|&x| charges[x][who][s] > charges[x - 1][who][s]).map(|x| x as i32 - a.f);
                        }
                    }
                    of_cause.insert(a.cause, acts.len());
                    before = Some(acts.len());
                    e.acts.push(acts.len());
                    acts.push(Act { f: a.f, who, text: a.text.clone(), kind, cd, charges: most });
                    break;
                }
            }
            circle.push(e);
        }
        circles.push(circle);
    }
    // откат каста — самый короткий из виденных: у второго заряда он длиннее
    let mut cds: HashMap<(usize, String), i32> = HashMap::new();
    for a in &acts {
        if let Some(c) = a.cd {
            let x = cds.entry((a.who, a.text.clone())).or_insert(c);
            *x = (*x).min(c);
        }
    }
    acts.iter_mut().for_each(|a| a.cd = a.cd.and(cds.get(&(a.who, a.text.clone())).copied()));
    let last = acts.last().expect("actions").f;

    // линии
    let keys: Vec<Key> = {
        let mut v: Vec<(usize, Key)> = index.into_iter().map(|(k, i)| (i, k)).collect();
        v.sort_by_key(|x| x.0);
        v.into_iter().map(|x| x.1).collect()
    };
    let mut lines: Vec<Line> = vec![];
    for (i, key) in keys.iter().enumerate() {
        let (sort, ele, value, forever) = info[i].clone();
        let mut l = Line { key: key.clone(), sort, ele, value, driver: i, field: 0 };
        // бессрочный бафф с условием держится чьим-то статусом
        let on = live[i].iter().filter(|x| **x).count();
        if forever && on < now {
            let miss = |d: usize, cond: u8| {
                (1..=now).filter(|&x| {
                    let ok = match cond { 1 => field[x] == key.on, 2 => field[x] != key.on, _ => true };
                    live[i][x] != (live[d][x] && ok)
                }).count()
            };
            let all = (0..keys.len()).filter(|&d| !info[d].3).flat_map(|d| (0..3).map(move |c| (d, c)));
            let (m, d, c) = all.map(|(d, c)| (miss(d, c), d, c)).min().unwrap_or((usize::MAX, i, 0));
            if std::env::var("DBG").is_ok() {
                eprintln!("{key:?} {} кадров; ближе всего {:?} условие {c}, мимо {m}", on, keys.get(d));
            }
            if m * 50 < now {
                (l.driver, l.field) = (d, c);
            }
        }
        lines.push(l);
    }
    let by_key: HashMap<&Key, usize> = keys.iter().enumerate().map(|(i, k)| (k, i)).collect();
    let mut sets: Vec<Set> = vec![];
    for (j, s) in log.sets.iter().enumerate() {
        let key = Key { on: s.on.unwrap_or(FOE), name: s.key.clone() };
        let (Some(&line), true) = (by_key.get(&key), s.dur > 0) else { continue };
        // до конца действия или до следующей постановки; поставленное действием видно с его следующего кадра
        let next = log.sets[j + 1..].iter().find(|x| x.on == s.on && x.key == s.key).map_or(i32::MAX, |x| x.f);
        let mut end = s.f.max(0) + 1;
        while (end as usize) <= now && live[line][end as usize] {
            end += 1;
        }
        let len = if end >= next || end as usize > now { s.dur } else { end - s.f };
        let act = of_cause.get(&s.cause).copied().filter(|&a| a < acts.len());
        // без причины — с начала боя
        sets.push(match act {
            Some(act) => Set { line, act, at: s.f - acts[act].f, len },
            None => Set { line, act: usize::MAX, at: s.f, len },
        });
    }

    let gain = |&(f, who, sum, particle, cause): &(i32, usize, f64, bool, u32)| {
        let act = of_cause.get(&cause).copied().filter(|&a| a < acts.len());
        let active = particle.then(|| field.get(f as usize).is_none_or(|&x| x == who));
        match act {
            Some(act) => Gain { act, at: f - acts[act].f, who, sum, active },
            None => Gain { act: usize::MAX, at: f, who, sum, active },
        }
    };
    let energy: Vec<Gain> = log.energy.iter().map(gain).collect();

    // удары
    let mut hits = vec![];
    for l in &trace.lines {
        let v: serde_json::Value = serde_json::from_str(l).expect("json");
        if v["ev"] != "hit" {
            continue;
        }
        let who = names.iter().position(|x| v["char"] == x.as_str()).expect("hero");
        let elem = v["ele"].as_str().unwrap_or("").to_string();
        let mut parts = vec![];
        for (k, p) in v["parts"].as_object().expect("parts") {
            let Some(&i) = by_key.get(&Key { on: who, name: k.clone() }) else { continue };
            let own = match elem.as_str() { "cryo" => "cryop", "electro" => "electrop", "physical" => "phyp", _ => "-" };
            parts.push((i, [num(p, "atk"), num(p, "atkp"), num(p, "em"), num(p, "cr"), num(p, "cd"), num(p, "dmgp") + num(p, own), num(p, "rb")]));
        }
        let (batk, atkp, atkf) = (num(&v, "batk"), num(&v, "atkp"), num(&v, "atkf"));
        let atk = batk * (1.0 + atkp) + atkf;
        let base = num(&v, "mult") * num(&v, "base") * (1.0 + num(&v, "bdb"));
        let kind = if v["direct"] == true {
            Formula::Direct
        } else if v["reaction"] == true {
            Formula::Reaction
        } else if v["amped"] == true {
            Formula::Amped
        } else {
            Formula::Common
        };
        let act = of_cause.get(&(num(&v, "cause") as u32)).copied().filter(|&a| a < acts.len());
        let Some(act) = act else { continue };
        let at = num(&v, "f") as i32;
        let snap = num(&v, "snap") as i32;
        hits.push(Hit {
            act,
            f: at,
            snap: if snap > 0 { snap } else { at },
            who,
            abil: v["abil"].as_str().unwrap_or("").to_string(),
            ele: elem,
            dmg: num(&v, "dmg"),
            batk,
            atkp,
            atkf,
            plain: (atk - num(&v, "base")).abs() < 1.0,
            share: if base + num(&v, "flat") > 0.0 { base / (base + num(&v, "flat")) } else { 0.0 },
            em: num(&v, "em"),
            cr: num(&v, "cr"),
            cd: num(&v, "cd"),
            bonus: num(&v, "dmgp") + num(&v, "elep"),
            rb: num(&v, "rb"),
            res: num(&v, "res"),
            kind,
            parts,
        });
    }
    let _ = n;
    Fight { names, acts, circles, hits, lines, sets, gaps, opens, energy, full, len, damage, tail: len - last }
}

/// Множитель урона удара с прибавками `d` и сменой сопротивления `r`.
fn factor(h: &Hit, d: &Part, r: f64) -> f64 {
    let em = (h.em + d[2]).max(0.0);
    let rb = h.rb + d[6];
    let bonus = 1.0 + h.bonus + d[5];
    let crit = 1.0 + (h.cr + d[3]).clamp(0.0, 1.0) * (h.cd + d[4]);
    let atk = |p: f64, f: f64| h.batk * (1.0 + h.atkp + p) + h.atkf + f;
    let base = if h.plain { 1.0 - h.share + h.share * atk(d[1], d[0]) / atk(0.0, 0.0) } else { 1.0 };
    // сопротивление из его множителя и обратно
    let was = if h.res > 1.0 { 2.0 * (1.0 - h.res) } else if h.res > 0.25 { 1.0 - h.res } else { (1.0 / h.res - 1.0) / 4.0 };
    let now = was + r;
    let res = if now < 0.0 { 1.0 - now / 2.0 } else if now < 0.75 { 1.0 - now } else { 1.0 / (4.0 * now + 1.0) };
    res * match h.kind {
        Formula::Common => base * bonus * crit,
        Formula::Amped => base * bonus * crit * (1.0 + 2.78 * em / (1400.0 + em) + rb),
        Formula::Direct => base * crit * (1.0 + 6.0 * em / (2000.0 + em) + rb),
        Formula::Reaction => 1.0 + 16.0 * em / (2000.0 + em) + rb,
    }
}

/// Когда какое действие начнётся и чем кончится бой.
struct Plan {
    /// Действие и его новый кадр; у копии — своя строка.
    at: Vec<(usize, i32)>,
    /// Кто на поле: с какого кадра.
    field: Vec<(i32, usize)>,
    len: i32,
}

impl Fight {
    fn gap(&self, past: &str, a: &Kind3, b: &str) -> i32 {
        if let Some(&g) = self.gaps.get(&(past.to_string(), a.clone(), b.to_string())) {
            return g;
        }
        // такого соседства в бою не было: самое похожее, что было
        let near = |f: &dyn Fn(&(String, Kind3, String)) -> bool| self.gaps.iter().filter(|(k, _)| f(k)).map(|x| *x.1).min();
        near(&|k| k.1 == *a && k.2 == b)
            .or_else(|| (a.1 == "swap").then_some(0))
            .or_else(|| near(&|k| k.1 == *a && k.0 == past))
            .or_else(|| near(&|k| k.1 == *a))
            .or_else(|| near(&|k| k.1.0 == a.0 && k.1.1 == a.1))
            .unwrap_or(30)
    }

    fn plan(&self, c: &Circles) -> Plan {
        let mut p = Plan { at: vec![], field: vec![], len: 0 };
        // первый герой уже на поле или на него ещё надо сменить
        let mut t = if c[0][0].who == self.opens { 1 } else { 1 + SWAP };
        // у каждого каста — кадры, когда вернутся его заряды
        let mut back: HashMap<(usize, &str), Vec<i32>> = HashMap::new();
        let exits: Vec<&Exit> = c.iter().flatten().collect();
        // энергия по кадрам: от врага — на своих местах, остальная едет за действиями
        let mut flow: Vec<(i32, usize, f64, Option<bool>)> = self.energy.iter().filter(|g| g.act == usize::MAX).map(|g| (g.at, g.who, g.sum, g.active)).collect();
        let party = 1.0 - 0.1 * self.names.len() as f64;
        for (i, e) in exits.iter().enumerate() {
            let arrive = t;
            p.field.push((arrive, e.who));
            let mut prev = (e.who, "swap".to_string(), 0);
            let mut past = String::new();
            let mut series = 0;
            for &a in &e.acts {
                let act = &self.acts[a];
                t += self.gap(&past, &prev, &act.text);
                if let Some(cd) = act.cd {
                    let v = back.entry((e.who, act.text.as_str())).or_default();
                    v.retain(|x| *x > t);
                    if v.len() as i32 >= act.charges {
                        t = v[0];
                        v.remove(0);
                    }
                    let from = v.last().copied().unwrap_or(t).max(t);
                    v.push(from + cd);
                }
                let need = self.energy.iter().find(|g| g.act == a && g.who == e.who && g.sum < 0.0).map(|g| -g.sum);
                if let Some(need) = need {
                    // частица даёт больше тому, кто на поле, когда она долетит
                    let on = |f: i32| p.field.iter().rev().find(|x| x.0 <= f).is_some_and(|x| x.1 == e.who);
                    let part = |x: &(i32, usize, f64, Option<bool>)| {
                        let k = match (x.3, on(x.0)) { (Some(true), false) => party, (Some(false), true) => 1.0 / party, _ => 1.0 };
                        (x.0, x.2 * k)
                    };
                    let mut v: Vec<(i32, f64)> = flow.iter().filter(|x| x.1 == e.who).map(part).collect();
                    v.sort_by_key(|x| x.0);
                    let (mut have, top) = self.full[e.who];
                    let mut when = None;
                    for (f, x) in v {
                        if f > t && have >= need - 1e-9 {
                            break;
                        }
                        have = (have + x).clamp(0.0, top);
                        when = Some(f);
                    }
                    // не хватило — ждёт до предела и пропускает
                    t = if have >= need - 1e-9 { t.max(when.unwrap_or(0)) } else { t + 600 };
                }
                p.at.push((a, t));
                flow.extend(self.energy.iter().filter(|g| g.act == a).map(|g| (t + g.at, g.who, g.sum, g.active)));
                past = prev.1;
                prev = (act.who, act.text.clone(), if act.text == "attack" { series } else { 0 });
                series = if act.text == "attack" { series + 1 } else { 0 };
            }
            if i + 1 < exits.len() {
                // первый выход отката смены не ждёт
                t = (t + self.gap(&past, &prev, "")).max(if i > 0 { arrive + STAY } else { 0 }) + SWAP;
            }
        }
        p.len = t + self.tail;
        p
    }

    /// Урон по линиям при таком плане.
    fn damage(&self, p: &Plan) -> f64 {
        self.damage_with(p, None, &[])
    }

    /// То же, но баффы — как в другом бою с теми же действиями по порядку плана; баффов `hide` нет вовсе.
    fn damage_with(&self, p: &Plan, other: Option<&Fight>, hide: &[&str]) -> f64 {
        // действие может стоять в плане дважды
        let mut copies: Vec<Vec<i32>> = vec![vec![]; self.acts.len()];
        p.at.iter().for_each(|&(a, t)| copies[a].push(t));
        let paint = |copies: &[Vec<i32>], len: i32| -> Vec<Vec<bool>> {
            let mut v = vec![vec![false; len as usize + 1]; self.lines.len()];
            for s in &self.sets {
                let starts: Vec<i32> = if s.act == usize::MAX { vec![s.at] } else { copies[s.act].iter().map(|t| t + s.at).collect() };
                for a in starts {
                    let (from, to) = (a.max(0) as usize, (a + s.len).clamp(0, len + 1) as usize);
                    if from < to {
                        v[s.line][from..to].fill(true);
                    }
                }
            }
            v
        };
        let first: Vec<Vec<i32>> = self.acts.iter().map(|a| vec![a.f]).collect();
        let (old, new) = (paint(&first, self.len + 200), paint(&copies, p.len + 200));
        let new = match other {
            None => new,
            Some(g) => {
                let mut v = vec![vec![false; p.len as usize + 201]; self.lines.len()];
                let at: HashMap<&Key, usize> = self.lines.iter().enumerate().map(|(i, l)| (&l.key, i)).collect();
                for s in &g.sets {
                    let Some(&i) = at.get(&g.lines[s.line].key) else { continue };
                    // действие с тем же номером по порядку
                    let start = if s.act == usize::MAX { 0 } else { p.at.get(s.act).map_or(0, |x| x.1) };
                    let (a, b) = ((start + s.at).max(0) as usize, ((start + s.at + s.len).max(0) as usize).min(v[i].len()));
                    if a < b {
                        v[i][a..b].fill(true);
                    }
                }
                v
            }
        };
        let who = |f: i32| p.field.iter().rev().find(|x| x.0 <= f).map_or(p.field[0].1, |x| x.1);
        let mut was_field: Vec<(i32, usize)> = vec![];
        for e in self.circles.iter().flatten() {
            was_field.push((self.acts[e.acts[0]].f, e.who));
        }
        let was_who = |f: i32| was_field.iter().rev().find(|x| x.0 <= f).map_or(was_field[0].1, |x| x.1);
        // бафф, которого над ударом не было: сколько он даёт таким ударам в среднем
        let mut mean: HashMap<(usize, usize), (Part, f64)> = HashMap::new();
        let mut alike: HashMap<(usize, &str), (Part, f64)> = HashMap::new();
        for h in &self.hits {
            for (i, x) in &h.parts {
                for e in [mean.entry((*i, h.who)).or_default(), alike.entry((*i, h.abil.as_str())).or_default()] {
                    (0..7).for_each(|k| e.0[k] += x[k]);
                    e.1 += 1.0;
                }
            }
        }
        let on = |v: &[Vec<bool>], l: &Line, f: i32, field: usize| {
            let x = v[l.driver].get(f.max(0) as usize).copied().unwrap_or(false);
            x && match l.field { 1 => field == l.key.on, 2 => field != l.key.on, _ => true }
        };
        let one = |h: &Hit| -> f64 {
            let mut sum = 0.0;
            for &t in &copies[h.act] {
                let shift = t - self.acts[h.act].f;
                let f = h.f + shift;
                if f > p.len {
                    continue;
                }
                let (mut d, mut r) = ([0.0; 7], 0.0);
                for (i, l) in self.lines.iter().enumerate() {
                    let mine = l.key.on == h.who || l.key.on == FOE;
                    if !mine || l.driver == i && l.sort != Sort::Resist && self.sets.iter().all(|s| s.line != i) {
                        continue;
                    }
                    let (x, y) = if l.sort == Sort::Stat { (h.snap, h.snap + shift) } else { (h.f, f) };
                    let (a, b) = (on(&old, l, x, was_who(x)), on(&new, l, y, who(y)) && !hide.contains(&l.key.name.as_str()));
                    if a == b {
                        continue;
                    }
                    if l.sort == Sort::Resist {
                        if l.ele == h.ele {
                            r += if b { l.value } else { -l.value };
                        }
                        continue;
                    }
                    if a {
                        if let Some((_, x)) = h.parts.iter().find(|x| x.0 == i) {
                            (0..7).for_each(|k| d[k] -= x[k]);
                        }
                    } else {
                        let e = alike.get(&(i, h.abil.as_str())).or(if l.sort == Sort::Stat { mean.get(&(i, h.who)) } else { None });
                        if let Some((x, n)) = e {
                            (0..7).for_each(|k| d[k] += x[k] / n);
                        }
                    }
                }
                sum += h.dmg * factor(h, &d, r) / factor(h, &[0.0; 7], 0.0).max(1e-9);
            }
            sum
        };
        self.hits.iter().map(one).sum()
    }

    /// Откуда ошибка предсказания: своё время и баффы; время боя; время и баффы боя. В процентах к `real`.
    fn blame(&self, c: &Circles, g: &Fight) -> [f64; 3] {
        let own = self.plan(c);
        let mut real = self.plan(c);
        real.at.iter_mut().zip(&g.acts).for_each(|(x, a)| x.1 = a.f);
        real.field = g.circles.iter().flatten().map(|e| (g.acts[e.acts[0]].f, e.who)).collect();
        real.len = g.len;
        let truth = g.damage / g.len as f64;
        let e = |d: f64, len: i32| (d / len as f64 / truth - 1.0) * 100.0;
        [e(self.damage(&own), own.len), e(self.damage(&real), real.len), e(self.damage_with(&real, Some(g), &[]), real.len)]
    }

    fn dps(&self, c: &Circles) -> f64 {
        let p = self.plan(c);
        self.damage(&p) * 60.0 / p.len as f64
    }

    fn text(&self, c: &Circles) -> String {
        let exit = |e: &Exit| format!("{} {}", self.names[e.who], e.acts.iter().map(|&a| self.acts[a].text.as_str()).collect::<Vec<_>>().join(", "));
        c.iter().map(|x| x.iter().map(exit).collect::<Vec<_>>().join("; ") + ";\n").collect()
    }
}

/// Перестановка: словами и как её сделать в круге.
#[derive(Clone, PartialEq, Debug)]
struct Move {
    /// Откуда: чей выход (который за круг) и какие действия — `None` весь выход.
    who: usize,
    exit: usize,
    acts: Option<(usize, usize)>,
    /// Те же ли действия должны стоять в другом круге.
    texts: Vec<String>,
    /// Куда: перед каким по счёту выходом прежнего круга.
    to: usize,
    /// Кто стоит на этих местах: круги с другим порядком не трогаются.
    order: Vec<usize>,
    copy: bool,
}

fn order(c: &[Exit]) -> Vec<usize> {
    c.iter().map(|e| e.who).collect()
}

fn moves(f: &Fight, c: &[Exit]) -> Vec<Move> {
    let mut out = vec![];
    for (i, e) in c.iter().enumerate() {
        let exit = c[..i].iter().filter(|x| x.who == e.who).count();
        let texts = |a: usize, b: usize| e.acts[a..b].iter().map(|&x| f.acts[x].text.clone()).collect::<Vec<_>>();
        let mut parts = vec![(None, texts(0, e.acts.len()), false)];
        for a in 0..e.acts.len() {
            for b in a + 1..=(a + 2).min(e.acts.len()) {
                // серию атак носителя не разбирать: это содержимое поля, а не расположение линий
                let t = texts(a, b);
                if b - a < e.acts.len() && t.iter().any(|x| x.starts_with("skill") || x.starts_with("burst")) {
                    parts.push((Some((a, b)), t, false));
                }
            }
        }
        if let Some(a) = e.acts.iter().position(|&x| f.acts[x].text == "attack") {
            parts.push((Some((a, a + 1)), texts(a, a + 1), true));
        }
        for (acts, texts, copy) in parts {
            for to in 0..=c.len() {
                // рядом с собой — это порядок внутри выхода, а не расположение линий
                if to == i || to == i + 1 {
                    continue;
                }
                out.push(Move { who: e.who, exit, acts, texts: texts.clone(), to, order: order(c), copy });
            }
        }
    }
    out
}

/// Круг после перестановки; `None` — в этом круге её не сделать.
fn apply(f: &Fight, c: &[Exit], m: &Move) -> Option<Vec<Exit>> {
    if order(c) != m.order {
        return None;
    }
    let i = c.iter().enumerate().filter(|x| x.1.who == m.who).nth(m.exit)?.0;
    let (a, b) = m.acts.unwrap_or((0, c[i].acts.len()));
    if b > c[i].acts.len() || c[i].acts[a..b].iter().map(|&x| f.acts[x].text.as_str()).ne(m.texts.iter().map(|x| x.as_str())) {
        return None;
    }
    let taken: Vec<usize> = c[i].acts[a..b].to_vec();
    let mut v: Vec<Exit> = c.to_vec();
    if !m.copy {
        v[i].acts.drain(a..b);
    }
    v.insert(m.to, Exit { who: m.who, acts: taken });
    v.retain(|e| !e.acts.is_empty());
    // соседние выходы одного героя — один выход
    let mut out: Vec<Exit> = vec![];
    for e in v {
        match out.last_mut() {
            Some(l) if l.who == e.who => l.acts.extend(e.acts),
            _ => out.push(e),
        }
    }
    (out != c).then_some(out)
}

fn joined(c: &Circles) -> bool {
    c.windows(2).all(|w| w[0].last().map(|e| e.who) != w[1].first().map(|e| e.who))
}

fn say(f: &Fight, m: &Move, where_: &str) -> String {
    let to = if m.to == m.order.len() { "в конец".to_string() } else { format!("перед {} ({}-й выход)", f.names[m.order[m.to]], m.to + 1) };
    let what = if m.acts.is_none() { "выход".to_string() } else { m.texts.join(", ") };
    format!("{}{}: {what} из {}-го выхода — {to}; {where_}", if m.copy { "ещё " } else { "" }, f.names[m.who], m.exit + 1)
}

struct Tried {
    name: String,
    circles: Circles,
    guess: f64,
    real: Option<f64>,
}

fn ranks(v: &[f64]) -> Vec<f64> {
    let mut i: Vec<usize> = (0..v.len()).collect();
    i.sort_by(|&a, &b| v[a].total_cmp(&v[b]));
    let mut r = vec![0.0; v.len()];
    i.iter().enumerate().for_each(|(k, &x)| r[x] = k as f64);
    r
}
fn corr(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len() as f64;
    let (x, y) = (a.iter().sum::<f64>() / n, b.iter().sum::<f64>() / n);
    let s = |p: &[f64], q: &[f64], x: f64, y: f64| p.iter().zip(q).map(|(a, b)| (a - x) * (b - y)).sum::<f64>();
    s(a, b, x, y) / (s(a, a, x, x) * s(b, b, y, y)).sqrt()
}

fn main() {
    ananke::init_threads();
    let (mut files, mut out, mut top, mut steps, mut check, mut show) = (vec![], None, 12usize, 1usize, 300u32, false);
    let (mut real_best, mut why) = (false, false);
    let mut rolls = 0u32;
    let mut args = std::env::args().skip(1);
    let mut lag: Option<String> = None;
    while let Some(a) = args.next() {
        let mut val = || args.next().unwrap_or_else(|| panic!("{a} needs a value"));
        match a.as_str() {
            "-o" => out = Some(val()),
            "-top" => top = val().parse().expect("-top"),
            "-steps" => steps = val().parse().expect("-steps"),
            "-check" => check = val().parse().expect("-check"),
            "-lag" => lag = Some(val()),
            "-lines" => show = true,
            "-why" => why = true,
            "-energy" => rolls = val().parse().expect("-energy"),
            "-real" => real_best = true,
            _ => files.push(a),
        }
    }
    let src = std::fs::read_to_string(&files[0]).expect("read rotation");
    let head: String = src.lines().take_while(|l| !l.starts_with("active")).map(|l| format!("{l}\n")).collect();
    let m = Measure::new(15000, 6).with_lag_arg(lag.as_deref());
    let program = |f: &Fight, c: &Circles| format!("{head}active {};\n{}", f.names[f.opens], f.text(c));
    let mut now = src.clone();
    let start = m.check(check).stats(&m.check(check).fight(&src).expect("fight"));
    for step in 1..=steps {
        let f = record(&m, &now);
        let base = f.dps(&f.circles);
        let real = f.damage * 60.0 / f.len as f64;
        let p0 = f.plan(&f.circles);
        let got: f64 = f.hits.iter().map(|h| h.dmg).sum();
        println!("шаг {step}: бой {real:.0} DPS, {:.1} с; по линиям без перестановок {base:.0} ({:+.1}%, длина {:+.1}%, урон {:+.1}%); ударов {}, линий {}, урона с известной причиной {:.1}%", f.len as f64 / 60.0, (base / real - 1.0) * 100.0, (p0.len as f64 / f.len as f64 - 1.0) * 100.0, (f.damage(&p0) / f.damage - 1.0) * 100.0, f.hits.len(), f.lines.len(), got / f.damage * 100.0);
        if std::env::var("DBG").is_ok() {
            let mut d = 0;
            for &(a, t) in &p0.at {
                if f.acts[a].f - t != d {
                    eprintln!("  {} {} {}: бой {} план {t}, сдвиг {:+}, откат {:?}, зарядов {}", a, f.names[f.acts[a].who], f.acts[a].text, f.acts[a].f, f.acts[a].f - t - d, f.acts[a].cd, f.acts[a].charges);
                    d = f.acts[a].f - t;
                }
            }
        }
        if show {
            print_lines(&f);
        }
        // перестановки: в одном круге и во всех таких же
        let mut list: Vec<Tried> = vec![];
        let mut seen: Vec<Circles> = vec![f.circles.clone()];
        let mut done: Vec<Move> = vec![];
        for (k, c) in f.circles.iter().enumerate() {
            for mv in moves(&f, c) {
                let mut add = |v: Circles, name: String| {
                    if joined(&v) && !seen.contains(&v) {
                        seen.push(v.clone());
                        list.push(Tried { name, circles: v, guess: 0.0, real: None });
                    }
                };
                if let Some(x) = apply(&f, c, &mv) {
                    let mut v = f.circles.clone();
                    v[k] = x;
                    add(v, say(&f, &mv, &format!("круг {}", k + 1)));
                }
                if !done.contains(&mv) {
                    done.push(mv.clone());
                    let v: Circles = f.circles.iter().map(|c| apply(&f, c, &mv).unwrap_or_else(|| c.clone())).collect();
                    let n = v.iter().zip(&f.circles).filter(|(a, b)| a != b).count();
                    if n > 1 {
                        add(v, say(&f, &mv, &format!("кругов {n}")));
                    }
                }
            }
        }
        let clock = std::time::Instant::now();
        list.par_iter_mut().for_each(|x| x.guess = (f.dps(&x.circles) / base - 1.0) * 100.0);
        let fast = clock.elapsed().as_secs_f64();
        let clock = std::time::Instant::now();
        list.par_iter_mut().for_each(|x| {
            let Ok(mut g) = m.fight(&program(&f, &x.circles)) else { return };
            if m.play(&mut g).is_ok() {
                let o = m.value(&g);
                x.real = (o.whole && g.sim.dropped == 0).then_some((o.value / real - 1.0) * 100.0);
            }
        });
        let slow = clock.elapsed().as_secs_f64();
        list.sort_by(|a, b| b.guess.total_cmp(&a.guess));
        let ok: Vec<&Tried> = list.iter().filter(|x| x.real.is_some()).collect();
        let (g, r): (Vec<f64>, Vec<f64>) = ok.iter().map(|x| (x.guess, x.real.unwrap())).unzip();
        let miss = |v: &[(f64, f64)]| v.iter().map(|x| (x.0 - x.1).abs()).sum::<f64>() / v.len().max(1) as f64;
        let pairs: Vec<(f64, f64)> = g.iter().copied().zip(r.iter().copied()).collect();
        println!("  перестановок {}, сыграно {}; предсказание {fast:.2} с, бои {slow:.2} с", list.len(), ok.len());
        println!("  связь предсказания с боем: {:.2}, по порядку {:.2}; ошибка в среднем {:.1} % DPS", corr(&g, &r), corr(&ranks(&g), &ranks(&r)), miss(&pairs));
        if why {
            let v: Vec<[f64; 3]> = ok.par_iter().map(|x| f.blame(&x.circles, &record(&m, &program(&f, &x.circles)))).collect();
            let mean = |k: usize| v.iter().map(|x| x[k].abs()).sum::<f64>() / v.len() as f64;
            println!("  ошибка урона в секунду в среднем: {:.1} %; с настоящим временем {:.1} %; ещё и с настоящими баффами {:.1} %", mean(0), mean(1), mean(2));
        }
        let mut best: Vec<usize> = (0..ok.len()).collect();
        best.sort_by(|&a, &b| r[b].total_cmp(&r[a]));
        if let Some(&b) = best.first() {
            println!("  лучшая в бою: {:+.1}% — в предсказании на {}-м месте ({:+.1}%): {}", r[b], b + 1, g[b], ok[b].name);
        }
        println!("  предсказано | в бою");
        for x in list.iter().take(top) {
            println!("    {:+6.1}% | {}  {}", x.guess, x.real.map_or("не играется".into(), |r| format!("{r:+6.1}%")), x.name);
        }
        // дальше — от лучшей из верхушки предсказания (или из всех), если бой её подтвердил; со случайной
        // энергией подтверждать должны расклады
        let mut pick: Vec<(&Tried, f64)> = ok.iter().take(if real_best { ok.len() } else { top }).map(|x| (*x, x.real.unwrap())).collect();
        if rolls > 0 {
            let e = m.clone().energy(480, 720, rolls, SEARCH_SEED);
            // все круги должны набираться в каждом раскладе и без пропусков: иначе это не та же ротация
            let mean = |s: &str| {
                let v: Option<Vec<f64>> = e.roots(&e.fight(s).expect("fight")).into_iter().map(|mut g| {
                    e.play(&mut g).ok()?;
                    let o = e.value(&g);
                    (o.whole && g.sim.dropped == 0).then_some(o.value)
                }).collect();
                v.map_or(f64::NEG_INFINITY, |v| v.iter().sum::<f64>() / v.len() as f64)
            };
            let was = mean(&now);
            pick.sort_by(|a, b| b.1.total_cmp(&a.1));
            pick.truncate(60);
            pick = pick.into_par_iter().map(|(x, _)| (x, if was > 0.0 { (mean(&program(&f, &x.circles)) / was - 1.0) * 100.0 } else { mean(&program(&f, &x.circles)) })).collect();
        }
        let next = pick.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).filter(|x| x.1 > 0.05).map(|x| x.0);
        let Some(x) = next else {
            println!("  в верхушке предсказания лучше нет");
            break;
        };
        println!("  берём: {}", x.name);
        now = program(&f, &x.circles);
    }
    let end = m.check(check).stats(&m.check(check).fight(&now).expect("fight"));
    let (p, e) = end.versus(&start);
    println!("{check} раскладов: {:.0} ± {:.0} → {:.0} ± {:.0}, {p:+.2} ± {e:.2}%", start.mean, start.se, end.mean, end.se);
    if let Some(o) = out {
        std::fs::write(o, now).expect("write");
    }
}

/// Линии словами: сколько времени действует и сколько урона своих получателей накрывает; потом — чего стоит
/// каждый бафф и как пары влияют друг на друга.
fn print_lines(f: &Fight) {
    let first: Vec<Vec<i32>> = f.acts.iter().map(|a| vec![a.f]).collect();
    for (i, l) in f.lines.iter().enumerate() {
        let sets: Vec<&Set> = f.sets.iter().filter(|s| s.line == l.driver).collect();
        if sets.is_empty() || l.driver == i && !f.hits.iter().any(|h| h.parts.iter().any(|p| p.0 == i)) && l.sort != Sort::Resist {
            continue;
        }
        let mut on = vec![false; f.len as usize + 1];
        for s in &sets {
            for &t in if s.act == usize::MAX { &[0][..] } else { &first[s.act] } {
                let (a, b) = ((t + s.at).max(0) as usize, ((t + s.at + s.len).max(0) as usize).min(on.len()));
                if a < b {
                    on[a..b].fill(true);
                }
            }
        }
        let time = on.iter().filter(|x| **x).count() as f64 / on.len() as f64;
        let mine: Vec<&Hit> = f.hits.iter().filter(|h| if l.sort == Sort::Resist { h.ele == l.ele } else { h.who == l.key.on }).collect();
        let all: f64 = mine.iter().map(|h| h.dmg).sum();
        let under: f64 = mine.iter().filter(|h| on.get(h.f as usize) == Some(&true)).map(|h| h.dmg).sum();
        let who = if l.key.on == FOE { "враг" } else { &f.names[l.key.on] };
        if time < 0.99 {
            println!("    {who:10} {:32} время {:3.0}%  урон {:3.0}%  отрезков {}", l.key.name, time * 100.0, if all > 0.0 { under / all * 100.0 } else { 0.0 }, spans(&on).len());
        }
    }
    let p = Plan { at: f.acts.iter().enumerate().map(|(i, a)| (i, a.f)).collect(), field: f.circles.iter().flatten().map(|e| (f.acts[e.acts[0]].f, e.who)).collect(), len: f.len };
    let mut names: Vec<&str> = f.lines.iter().filter(|l| f.sets.iter().any(|s| s.line == l.driver)).map(|l| l.key.name.as_str()).collect();
    names.sort();
    names.dedup();
    let all = f.damage(&p);
    let lost = |hide: &[&str]| (1.0 - f.damage_with(&p, None, hide) / all) * 100.0;
    let mut one: Vec<(f64, &str)> = names.par_iter().map(|n| (lost(&[n]), *n)).filter(|x| x.0 > 0.3).collect();
    one.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("  без баффа теряется урона отряда:");
    one.iter().for_each(|(x, n)| println!("    {x:5.1}%  {n}"));
    let pairs: Vec<(usize, usize)> = (0..one.len()).flat_map(|i| (0..i).map(move |j| (j, i))).collect();
    let mut two: Vec<(f64, &str, &str)> = pairs.par_iter().map(|&(i, j)| (one[i].0 + one[j].0 - lost(&[one[i].1, one[j].1]), one[i].1, one[j].1)).collect();
    two.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
    println!("  пары: сколько урона даёт именно наложение (минус — мешают друг другу)");
    two.iter().take(8).for_each(|(x, a, b)| println!("    {x:+5.1}%  {a} и {b}"));
}
