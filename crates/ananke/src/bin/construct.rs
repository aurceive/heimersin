//! Ротация по шагам теории (docs/rotation-theory.md), без готовых примеров.
//!
//! `construct config.txt -o out [-orders] [-check k] [-one] [-carry имя] [-energy k] [-all] [-wide] [-exits n]`
//!
//! Из конфига берутся отряд и сборка, его программа не читается. Ротация — один и тот же круг: выходы
//! поддержек и выход носителя; потом круг раздваивается на чётный и нечётный, и каждый подбирается сам
//! (`-one` — без этого: так теория была записана до проверки).
//! - **Выход поддержки**: сколько раз навык, взрыв до или после него, обычная атака до или после, и
//!   ждать ли готовности каста или пропускать неготовый. За круг поддержка может выйти до `n` раз
//!   (`-exits`, обычно 2; 1 — как теория была записана).
//! - **Выход носителя**: касты, как только готовы, и одна связка по кругу, пока не выйдет время поля:
//!   `k` обычных атак и отмена — ничего, рывок, прыжок, шаг или заряженная с ними.
//!
//! Шаги: носителем пробуется каждый герой; для него по очереди подбираются связка, время поля (период,
//! закон 2), выходы поддержек (цена времени, закон 1) и порядок поддержек (закон 5); носитель всегда
//! последний (закон 4). Повтор, пока растёт DPS; `-all` — с каждого порядка поддержек отдельно,
//! `-wide` — связка носителя вместе с порядком его особых навыков (Анастасия): шире и в разы дольше.
//! Мера — бой без случайности или, с `-energy k`, среднее по `k` раскладам: отряду со случайными
//! умениями нужно второе. Итог — на 300 других (`-check`). `-orders` — таблицы для законов 2, 4 и 5
//! вокруг построенной ротации, если в ней один круг и по одному выходу.
//!
//! `out.txt` — программа, `out-circles.txt` — она же кругами, для `rounds`.

use std::time::Instant;

use ananke::sim::measure::{Measure, SEARCH_SEED};
use rayon::prelude::*;

#[derive(Clone, Debug, PartialEq)]
struct Exit {
    skills: usize,
    /// −1 — взрыв до навыка, 1 — после, 0 — без взрыва.
    burst: i32,
    attack: i32,
    wait: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Carry {
    hits: usize,
    cancel: usize,
    /// Касты: 0 — нет, 1 — готов ли, проверяется после каждой связки, 2 — после каждой атаки.
    skill: usize,
    burst: usize,
    /// Вид первого навыка и порядок особых (снятие печатей).
    first: usize,
    extra: usize,
    field: i32,
}

/// Круг: выходы по порядку — герой и его выход; у поддержки их может быть несколько. Для носителя
/// выход — `main`, а записанный в списке не нужен.
#[derive(Clone, Debug)]
struct Circle {
    slots: Vec<(usize, Exit)>,
    main: Carry,
}

impl Circle {
    fn count(&self, c: usize) -> usize {
        self.slots.iter().filter(|x| x.0 == c).count()
    }

    /// Подряд два выхода одного героя — это один выход.
    fn apart(&self) -> bool {
        self.slots.windows(2).all(|w| w[0].0 != w[1].0)
    }
}

/// Один круг или два по очереди.
#[derive(Clone, Debug)]
struct Plan {
    carry: usize,
    half: Vec<Circle>,
}

impl Plan {
    fn with(&self, h: usize, f: impl FnOnce(&mut Circle)) -> Plan {
        let mut p = self.clone();
        f(&mut p.half[h]);
        p
    }
}

const CANCELS: [&[&str]; 8] =
    [&[], &["dash"], &["jump"], &["walk"], &["charge"], &["charge", "dash"], &["charge", "walk"], &["charge", "jump"]];

struct Squad {
    head: String,
    names: Vec<String>,
    hits: Vec<usize>,
    m: Measure,
    wide: bool,
    /// Сколько раз поддержка может выйти за круг.
    exits: usize,
    rolls: u32,
}

/// Навыки с параметрами — из описания умений: вид первого навыка и то, что жмут после взрыва.
fn special(key: &str) -> (Vec<&'static str>, Vec<Vec<&'static str>>) {
    match key {
        "anastasya" => {
            let u = ["skill[unseal=2]", "skill[unseal=3]", "skill[unseal=4]"];
            let mut v = vec![vec![]];
            for a in 0..3 {
                for b in (0..3).filter(|&b| b != a) {
                    v.push(vec![u[a], u[b]]);
                    v.push(vec![u[a], u[b], u[3 - a - b]]);
                }
            }
            (vec!["skill", "skill[hold=1]"], v)
        }
        _ => (vec!["skill"], vec![vec![]]),
    }
}

impl Squad {
    fn cast(&self, c: usize, what: &str, wait: bool) -> String {
        let n = &self.names[c];
        let kind = what.split('[').next().unwrap();
        if wait { format!("{n} {what}; ") } else { format!("if .{n}.{kind}.ready {{ {n} {what}; }} ") }
    }

    fn exit(&self, c: usize, e: &Exit) -> String {
        let n = &self.names[c];
        let attack = |on: bool| if on { format!("{n} attack; ") } else { String::new() };
        let burst = |on: bool| if on { self.cast(c, "burst", e.wait) } else { String::new() };
        let skills = self.cast(c, "skill", e.wait).repeat(e.skills);
        [attack(e.attack < 0), burst(e.burst < 0), skills, burst(e.burst > 0), attack(e.attack > 0)].concat()
    }

    fn main(&self, c: usize, p: &Carry) -> String {
        let n = &self.names[c];
        let (first, extra) = special(n);
        let casts = |at: usize| {
            let one = |k: usize, w: &str| if k >= at { self.cast(c, w, false) } else { String::new() };
            // у навыка с видами повтор — другой навык: он идёт отдельно
            let s = if first.len() > 1 { String::new() } else { one(p.skill, "skill") };
            s + &one(p.burst, "burst")
        };
        let hits = format!("{n} attack; {}", casts(2)).repeat(p.hits);
        let cancel: String = CANCELS[p.cancel].iter().map(|a| format!("{n} {a}; ")).collect();
        let open = if p.skill > 0 { self.cast(c, first[p.first], true) } else { String::new() };
        let extra: String = extra[p.extra].iter().map(|u| format!("{hits}{cancel}{n} {u}; ")).collect();
        // особые навыки бывают только после взрыва: нет энергии — нет и их
        let burst = if extra.is_empty() { String::new() } else { format!("{hits}if .{n}.burst.ready {{ {n} burst; {extra}}} ") };
        format!("let t = f(); {open}{burst}while f() - t < {} {{ {}{hits}{cancel}}} ", p.field, casts(1))
    }

    fn circle(&self, carry: usize, p: &Circle) -> String {
        p.slots.iter().map(|(c, e)| if *c == carry { self.main(*c, &p.main) } else { self.exit(*c, e) }).collect()
    }

    fn program(&self, p: &Plan) -> String {
        let v: Vec<String> = p.half.iter().map(|h| self.circle(p.carry, h)).collect();
        let body = if v.len() == 1 { v[0].clone() } else { format!("if is_even(i) {{ {}}} else {{ {}}} ", v[0], v[1]) };
        format!("{}active {};\nfor let i = 0; i < 14; i = i + 1 {{ {body}}}\n", self.head, self.names[p.half[0].slots[0].0])
    }

    /// DPS и длина круга, с; `None` — круги не набрались или что-то оказалось невозможным.
    fn play(&self, p: &Plan) -> Option<(f64, f64)> {
        self.play_on(p, usize::MAX)
    }

    /// То же на первых `k` раскладах.
    fn play_on(&self, p: &Plan, k: usize) -> Option<(f64, f64)> {
        let f = self.m.fight(&self.program(p)).ok()?;
        let mut v = self.m.roots(&f);
        v.truncate(k);
        let n = v.len() as f64;
        v.into_iter().try_fold((0.0, 0.0), |(d, t), mut g| {
            self.m.play(&mut g).ok()?;
            let o = self.m.value(&g);
            (o.whole && g.sim.dropped == 0).then(|| (d + o.value / n, t + g.sim.result().0 as f64 / 360.0 / n))
        })
    }

    /// Лучший из вариантов, если он лучше нынешнего. Когда раскладов много, все варианты играют на
    /// четверти (не меньше двух), а на остальных — лучшая двадцатая часть.
    fn improve(&self, cur: &mut Plan, best: &mut f64, mut v: Vec<Plan>) -> bool {
        const FEW: usize = 40;
        if self.rolls > 3 && v.len() > FEW {
            let mut r: Vec<(f64, Plan)> = v.into_par_iter().filter_map(|p| Some((self.play_on(&p, (self.rolls as usize / 4).max(2))?.0, p))).collect();
            r.sort_by(|a, b| b.0.total_cmp(&a.0));
            let n = FEW.max(r.len() / 20);
            v = r.into_iter().take(n).map(|x| x.1).collect();
        }
        let r = v.into_par_iter().filter_map(|p| Some((self.play(&p)?.0, p))).max_by(|a, b| a.0.total_cmp(&b.0));
        match r {
            Some((d, p)) if d > *best * (1.0 + 1e-9) => {
                (*best, *cur) = (d, p);
                true
            }
            _ => false,
        }
    }

    fn describe(&self, p: &Plan) -> String {
        let one = |h: &Circle| -> String {
            let v: Vec<String> = h.slots.iter().map(|(c, e)| if *c == p.carry { format!("[{}]", self.main(*c, &h.main).trim()) } else { self.exit(*c, e).trim().to_string() }).collect();
            v.join("  →  ")
        };
        p.half.iter().map(one).collect::<Vec<_>>().join("\n  ")
    }
}

fn exits() -> Vec<Exit> {
    let mut v = vec![];
    for skills in 0..4 {
        for burst in [-1i32, 0, 1] {
            for attack in [-1, 0, 1] {
                for wait in [true, false] {
                    if skills + burst.unsigned_abs() as usize > 0 && !(skills == 0 && burst < 0) {
                        v.push(Exit { skills, burst, attack, wait });
                    }
                }
            }
        }
    }
    v
}

/// Второй выход поддержки `c` в круг: всюду, где он не рядом с первым. Каст можно перенести в него из
/// первого, поэтому первый пробуется и без взрыва, и без навыков.
fn second(cur: &Plan, h: usize, c: usize) -> Vec<Plan> {
    let hit = Exit { skills: 0, burst: 0, attack: 1, wait: false };
    let old = cur.half[h].slots.iter().position(|x| x.0 == c).unwrap();
    let was = cur.half[h].slots[old].1.clone();
    let mut left = vec![was.clone()];
    for e in [Exit { burst: 0, ..was.clone() }, Exit { skills: 0, burst: was.burst.abs(), ..was.clone() }, hit.clone()] {
        if e.skills + e.burst.unsigned_abs() as usize + e.attack.unsigned_abs() as usize > 0 && !left.contains(&e) {
            left.push(e);
        }
    }
    let mut v = vec![];
    for at in 0..cur.half[h].slots.len() {
        for e in exits().into_iter().filter(|e| e.skills < 3).chain([hit.clone()]) {
            for l in &left {
                for d in [-60, 0] {
                    let p = cur.with(h, |x| {
                        x.slots[old].1 = l.clone();
                        x.slots.insert(at, (c, e.clone()));
                        x.main.field += d;
                    });
                    if p.half[h].apart() {
                        v.push(p);
                    }
                }
            }
        }
    }
    v
}

fn orders<T: Clone>(v: &[T]) -> Vec<Vec<T>> {
    if v.is_empty() {
        return vec![vec![]];
    }
    (0..v.len())
        .flat_map(|i| {
            let rest: Vec<T> = v.iter().enumerate().filter(|x| x.0 != i).map(|x| x.1.clone()).collect();
            orders(&rest).into_iter().map(move |mut o| {
                o.insert(0, v[i].clone());
                o
            })
        })
        .collect()
}

/// Улучшает круг `h`, пока улучшается; `true` — что-то изменилось.
fn fit_circle(s: &Squad, cur: &mut Plan, best: &mut f64, h: usize) -> bool {
    let carry = cur.carry;
    let (first, extra) = special(&s.names[carry]);
    let mut any = false;
    loop {
        let mut changed = false;
        // связка, касты носителя и время поля — вместе: они и есть его выход; вид навыка и порядок
        // особых — следом, иначе вариантов в десятки раз больше (`-wide` — всё сразу)
        const FIELDS: [i32; 7] = [240, 360, 480, 600, 720, 840, 960];
        let mut v = vec![];
        for hits in 1..=s.hits[carry] {
            for cancel in 0..CANCELS.len() {
                for (skill, burst) in [(0, 1), (0, 2), (1, 0), (1, 1), (2, 0), (2, 2)] {
                    for field in FIELDS {
                        let main = Carry { hits, cancel, skill, burst, field, ..cur.half[h].main.clone() };
                        if !s.wide {
                            v.push(cur.with(h, |x| x.main = main));
                            continue;
                        }
                        for f in 0..first.len() {
                            for e in 0..extra.len() {
                                v.push(cur.with(h, |x| x.main = Carry { first: f, extra: e, ..main.clone() }));
                            }
                        }
                    }
                }
            }
        }
        changed |= s.improve(cur, best, v);
        if !s.wide && first.len() * extra.len() > 1 {
            let mut v = vec![];
            for f in 0..first.len() {
                for e in 0..extra.len() {
                    for hits in 1..=s.hits[carry] {
                        for field in FIELDS {
                            v.push(cur.with(h, |x| x.main = Carry { hits, first: f, extra: e, field, ..x.main.clone() }));
                        }
                    }
                }
            }
            changed |= s.improve(cur, best, v);
        }
        let v = (120..1500).step_by(20).map(|field| cur.with(h, |x| x.main.field = field)).collect();
        changed |= s.improve(cur, best, v);
        for i in 0..cur.half[h].slots.len() - 1 {
            let more = cur.half[h].count(cur.half[h].slots[i].0) > 1;
            let hit = more.then_some(Exit { skills: 0, burst: 0, attack: 1, wait: false });
            let mut v = vec![];
            for e in exits().into_iter().chain(hit) {
                // другой выход — другой период
                for d in [-60, 0, 60] {
                    v.push(cur.with(h, |x| {
                        x.slots[i].1 = e.clone();
                        x.main.field += d;
                    }));
                }
            }
            changed |= s.improve(cur, best, v);
        }
        let mut sup = cur.half[h].slots.clone();
        let last = sup.pop().unwrap();
        let v = orders(&sup).into_iter().map(|mut o| {
            o.push(last.clone());
            cur.with(h, |x| x.slots = o)
        });
        let v = v.filter(|p| p.half[h].apart()).collect();
        changed |= s.improve(cur, best, v);
        if !changed && s.exits > 1 {
            // лишний выход убрать, недостающий добавить: дорогой шаг, только когда остальное устоялось
            let circle = &cur.half[h];
            let mut v: Vec<Plan> = (0..circle.slots.len()).filter(|&i| circle.count(circle.slots[i].0) > 1).map(|i| cur.with(h, |x| drop(x.slots.remove(i)))).collect();
            v.retain(|p| p.half[h].apart());
            for c in (0..s.names.len()).filter(|&c| c != carry && circle.count(c) < s.exits) {
                v.extend(second(cur, h, c));
            }
            if s.improve(cur, best, v) {
                println!("    {best:.0}: выходов {}", cur.half.iter().map(|x| (x.slots.len()).to_string()).collect::<Vec<_>>().join(" и "));
                changed = true;
            }
        }
        if !changed {
            return any;
        }
        any = true;
    }
}

/// Построение по этапам: один круг с одним выходом у каждого героя, потом чётный и нечётный круг, потом
/// вторые выходы поддержек. `all` — с каждого порядка поддержек; дальше идут три лучших.
fn build(s: &mut Squad, carry: usize, two: bool, all: bool) -> Option<(f64, Plan)> {
    let sup: Vec<usize> = (0..s.names.len()).filter(|&c| c != carry).collect();
    // порядок поддержек связан с их выходами: подбор от одного порядка застревает, поэтому начал шесть
    let starts = if all { orders(&sup) } else { vec![sup] };
    let exits = std::mem::replace(&mut s.exits, 1);
    let mut v: Vec<(f64, Plan)> = vec![];
    for mut order in starts {
        order.push(carry);
        // начало: у каждой поддержки навык и взрыв, если готов; у носителя — касты и вся серия
        let main = Carry { hits: s.hits[carry], cancel: 0, skill: 1, burst: 1, first: 0, extra: 0, field: 600 };
        let slots = order.into_iter().map(|c| (c, Exit { skills: 1, burst: 1, attack: 0, wait: false })).collect();
        let mut cur = Plan { carry, half: vec![Circle { slots, main }] };
        let mut best = s.play(&cur).map_or(0.0, |x| x.0);
        fit_circle(s, &mut cur, &mut best, 0);
        if best > 0.0 {
            v.push((best, cur));
        }
    }
    let stage = |s: &Squad, v: &mut Vec<(f64, Plan)>, name: &str| {
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        v.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-6);
        v.truncate(3);
        for (best, cur) in v.iter_mut() {
            // круги по очереди, пока меняется хоть один
            while (0..cur.half.len()).rev().fold(false, |any, h| fit_circle(s, cur, best, h) | any) {}
        }
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        println!("  {}: {name} — {}", s.names[carry], v.iter().map(|x| format!("{:.0}", x.0)).collect::<Vec<_>>().join(", "));
    };
    if two {
        for x in &mut v {
            let h = x.1.half[0].clone();
            x.1.half.push(h);
        }
        stage(s, &mut v, "два круга");
    }
    s.exits = exits;
    if exits > 1 {
        stage(s, &mut v, "вторые выходы");
    }
    v.into_iter().next()
}

fn main() {
    ananke::init_threads();
    let (mut files, mut out, mut tables, mut check) = (vec![], None, false, 300u32);
    let (mut two, mut only, mut rolls, mut all, mut wide): (bool, Option<String>, u32, bool, bool) = (true, None, 0, false, false);
    let mut exits = 2usize;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-o" => out = args.next(),
            "-orders" => tables = true,
            "-one" => two = false,
            "-exits" => exits = args.next().and_then(|x| x.parse().ok()).expect("-exits"),
            "-all" => all = true,
            "-wide" => wide = true,
            "-energy" => rolls = args.next().and_then(|x| x.parse().ok()).expect("-energy"),
            "-carry" => only = args.next(),
            "-check" => check = args.next().and_then(|x| x.parse().ok()).expect("-check"),
            _ => files.push(a),
        }
    }
    let src = std::fs::read_to_string(&files[0]).expect("read config");
    let head: String = src.lines().take_while(|l| !l.starts_with("active") && !l.starts_with("fn ")).map(|l| format!("{l}\n")).collect();
    let m = Measure::new(15000, 6);
    let m = if rolls > 0 { m.energy(480, 720, rolls, SEARCH_SEED) } else { m };
    let any = src.lines().find(|l| l.starts_with("active")).expect("active").to_string();
    let f = m.fight(&format!("{head}{any}\n")).expect("fight");
    let names: Vec<String> = f.sim.chars.iter().map(|c| c.key.clone()).collect();
    let hits = f.sim.chars.iter().map(|c| c.normal_hit_num as usize).collect();
    let mut s = Squad { head, names, hits, m, wide, exits, rolls };
    let t = Instant::now();
    let mut found: Vec<(f64, Plan)> = vec![];
    let carries: Vec<usize> = (0..s.names.len()).filter(|&c| only.as_ref().is_none_or(|o| *o == s.names[c])).collect();
    for c in carries {
        match build(&mut s, c, two, all) {
            Some((d, p)) => {
                let circle = s.play(&p).unwrap().1;
                println!("носитель {}: {d:.0} DPS, круг {circle:.1} с, поле носителя {:.1} с  ({:.0} с)", s.names[c], p.half[0].main.field as f64 / 60.0, t.elapsed().as_secs_f64());
                println!("  {}", s.describe(&p));
                found.push((d, p));
            }
            None => println!("носитель {}: круги не набираются", s.names[c]),
        }
    }
    let (d, p) = found.into_iter().max_by(|a, b| a.0.total_cmp(&b.0)).expect("no rotation");
    let c = s.m.check(check);
    let st = c.stats(&c.fight(&s.program(&p)).expect("fight"));
    println!("\nпостроено: {d:.0}, {}; {check} раскладов: {:.0} ± {:.0}", s.m.name(), st.mean, st.se);
    if let Some(o) = &out {
        std::fs::write(format!("{o}.txt"), s.program(&p)).expect("write");
        let circles = s.m.circles(&s.program(&p)).expect("circles");
        let body: String = circles.iter().map(|x| format!("{x};\n")).collect();
        std::fs::write(format!("{o}-circles.txt"), format!("{}active {};\n{body}", s.head, s.names[p.half[0].slots[0].0])).expect("write");
    }
    if !tables || p.half.len() > 1 || p.half[0].slots.len() > s.names.len() {
        return;
    }
    // законы 4 и 5: любой порядок, время поля подбирается заново
    let fit = |p: &Plan| {
        let v = (120..1500).step_by(20).filter_map(|field| s.play(&p.with(0, |x| x.main.field = field)));
        v.map(|x| x.0).fold(0.0, f64::max)
    };
    let all = orders(&(0..s.names.len()).collect::<Vec<_>>());
    let r: Vec<(f64, Vec<usize>)> = all.into_par_iter().map(|o| (fit(&p.with(0, |x| x.slots = o.iter().map(|c| x.slots.iter().find(|y| y.0 == *c).unwrap().clone()).collect())), o)).collect();
    println!("\nместо носителя: лучший DPS, к последнему");
    let at = |k: usize| r.iter().filter(|x| x.1[k] == p.carry).map(|x| x.0).fold(0.0, f64::max);
    for k in (0..s.names.len()).rev() {
        println!("  {}: {:.0}  {:+.1}%", k + 1, at(k), (at(k) / at(s.names.len() - 1) - 1.0) * 100.0);
    }
    let last: Vec<f64> = r.iter().filter(|x| *x.1.last().unwrap() == p.carry).map(|x| x.0).collect();
    let (lo, hi) = last.iter().fold((f64::INFINITY, 0.0f64), |(a, b), &x| (a.min(x), b.max(x)));
    println!("порядок поддержек при последнем носителе: {lo:.0}–{hi:.0}, разница {:.1}%", (1.0 - lo / hi) * 100.0);
    for (d, o) in r.iter().filter(|x| *x.1.last().unwrap() == p.carry) {
        println!("  {d:.0}  {}", o.iter().map(|&c| s.names[c].as_str()).collect::<Vec<_>>().join(" → "));
    }
    // закон 2: лучший DPS по длине круга; связка своя
    let mut v = vec![];
    for hits in 1..=s.hits[p.carry] {
        for cancel in 0..CANCELS.len() {
            for field in (60..1800).step_by(20) {
                v.push(p.with(0, |x| x.main = Carry { hits, cancel, field, ..x.main.clone() }));
            }
        }
    }
    let r: Vec<(f64, f64)> = v.par_iter().filter_map(|p| s.play(p)).collect();
    println!("длина круга, с: лучший DPS");
    for k in 10..32 {
        let b = r.iter().filter(|x| x.1 as i32 == k).map(|x| x.0).fold(0.0, f64::max);
        if b > 0.0 {
            println!("  {k}–{}: {b:.0}  {:+.1}%", k + 1, (b / d - 1.0) * 100.0);
        }
    }
    // закон 1: чего стоит каждый каст построенной ротации
    println!("без каста: DPS (время поля подобрано заново)");
    for c in (0..s.names.len()).filter(|&c| c != p.carry) {
        let i = p.half[0].slots.iter().position(|x| x.0 == c).unwrap();
        let e = &p.half[0].slots[i].1;
        for (what, x) in [("одного навыка", Exit { skills: e.skills.saturating_sub(1), ..e.clone() }), ("взрыва", Exit { burst: 0, ..e.clone() }), ("атаки", Exit { attack: 0, ..e.clone() })] {
            if x != *e && x.skills + x.burst.unsigned_abs() as usize > 0 {
                let q = p.with(0, |h| h.slots[i].1 = x);
                println!("  {} без {what}: {:+.1}%", s.names[c], (fit(&q) / d - 1.0) * 100.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_exit_is_apart_and_keeps_the_rest() {
        let e = Exit { skills: 1, burst: 1, attack: 0, wait: false };
        let main = Carry { hits: 1, cancel: 0, skill: 1, burst: 1, first: 0, extra: 0, field: 600 };
        let slots: Vec<(usize, Exit)> = [2, 0, 1, 3].iter().map(|&c| (c, e.clone())).collect();
        let p = Plan { carry: 3, half: vec![Circle { slots, main }] };
        let v = second(&p, 0, 2);
        assert!(!v.is_empty());
        for q in v.iter().map(|q| &q.half[0]) {
            assert_eq!((q.count(2), q.slots.len()), (2, 5));
            assert!(q.apart());
            assert_eq!(q.slots.last().unwrap().0, 3, "носитель последний");
            assert!([0, 1].iter().all(|c| q.slots.contains(&(*c, e.clone()))));
        }
        // каст переносится: в первом выходе нет взрыва, во втором есть
        assert!(v.iter().any(|q| q.half[0].slots[0].1.burst == 0 && q.half[0].slots[2] == (2, Exit { skills: 0, burst: 1, attack: 0, wait: true })));
    }
}
