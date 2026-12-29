//! Построение круга по шагам теории (docs/theory/rotation-theory.md): выходы поддержек и выход носителя как несколько чисел,
//! подбор по одному. Им пользуются программы `construct` и `solve`.

use rayon::prelude::*;

use super::acts;
use super::measure::{Dps, Measure};

#[derive(Clone, Debug, PartialEq)]
pub struct Exit {
    pub skills: usize,
    /// −1 — взрыв до навыка, 1 — после, 0 — без взрыва.
    pub burst: i32,
    pub attack: i32,
    pub wait: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Carry {
    pub hits: usize,
    pub cancel: usize,
    /// Касты: 0 — нет, 1 — готов ли, проверяется после каждой связки, 2 — после каждой атаки.
    pub skill: usize,
    pub burst: usize,
    /// Вид первого навыка и порядок особых (снятие печатей).
    pub first: usize,
    pub extra: usize,
    pub field: i32,
}

/// Круг: выходы по порядку — герой и его выход; у поддержки их может быть несколько. Для носителя
/// выход — `main`, а записанный в списке не нужен.
#[derive(Clone, Debug)]
pub struct Round {
    pub slots: Vec<(usize, Exit)>,
    pub main: Carry,
}

impl Round {
    pub fn count(&self, c: usize) -> usize {
        self.slots.iter().filter(|x| x.0 == c).count()
    }

    /// Подряд два выхода одного героя — это один выход.
    pub fn apart(&self) -> bool {
        self.slots.windows(2).all(|w| w[0].0 != w[1].0)
    }
}

/// Один круг или два по очереди.
#[derive(Clone, Debug)]
pub struct Plan {
    pub carry: usize,
    pub half: Vec<Round>,
}

impl Plan {
    pub fn with(&self, h: usize, f: impl FnOnce(&mut Round)) -> Plan {
        let mut p = self.clone();
        f(&mut p.half[h]);
        p
    }
}

pub const CANCELS: [&[&str]; 8] =
    [&[], &["dash"], &["jump"], &["walk"], &["charge"], &["charge", "dash"], &["charge", "walk"], &["charge", "jump"]];

/// Чем кончается связка носителя: отмены, у Сандроне — ещё лучи.
pub fn cancels(key: &str) -> Vec<Vec<&'static str>> {
    let v = CANCELS.iter().map(|c| c.to_vec());
    if key == "sandrone" { v.filter(|c| !c.contains(&"charge")).chain(acts::BEAMS.map(|b| vec![b])).collect() } else { v.collect() }
}

pub struct Planner {
    pub head: String,
    pub names: Vec<String>,
    pub hits: Vec<usize>,
    pub m: Measure,
    pub wide: bool,
    /// Сколько раз поддержка может выйти за круг.
    pub exits: usize,
    pub rolls: u32,
    /// Не менять порядок поддержек.
    pub keep: bool,
    /// Сколько раз пройти все шаги подбора, если они ещё помогают.
    pub laps: usize,
    /// Шаг после атаки и тем, у кого он в gcsim не измерен.
    pub walk: bool,
    /// Звёздное рассеивание в отряде: без прыжков.
    pub vortex: bool,
    /// Наибольшее время поля носителя, кадры.
    pub longest: i32,
    /// Без раскладов: сначала все варианты играют полбоя, до конца — только лучшая десятая часть.
    pub brief: bool,
}

/// Навыки с параметрами — из описания умений: вид первого навыка и то, что жмут после взрыва.
pub fn special(names: &[String], c: usize) -> (Vec<&'static str>, Vec<Vec<&'static str>>) {
    match names[c].as_str() {
        "anastasya" => {
            // печати — на остальных героях отряда, сколько бы их ни было
            let u: Vec<&str> = (0..names.len()).filter(|&k| k != c).map(|k| acts::UNSEAL[k]).collect();
            let mut v = vec![vec![]];
            if u.len() == 1 {
                v.push(u.clone());
            }
            for a in 0..u.len() {
                for b in (0..u.len()).filter(|&b| b != a) {
                    v.push(vec![u[a], u[b]]);
                    if u.len() == 3 {
                        v.push(vec![u[a], u[b], u[3 - a - b]]);
                    }
                }
            }
            (vec!["skill", "skill[hold=1]"], v)
        }
        "mitya" | "kaedeharakazuha" | "zhongli" | "lauma" | "illuga" => (vec!["skill", "skill[hold=1]"], vec![vec![]]),
        "linnea" => (vec!["skill", acts::CRUSH], vec![vec![]]),
        _ => (vec!["skill"], vec![vec![]]),
    }
}

impl Planner {
    pub fn cast(&self, c: usize, what: &str, wait: bool) -> String {
        let n = &self.names[c];
        let kind = what.split(['[', ',']).next().unwrap();
        let what = acts::then(n, what).map_or(what.to_string(), |t| format!("{what}, {t}"));
        if wait { format!("{n} {what}; ") } else { format!("if .{n}.{kind}.ready {{ {n} {what}; }} ") }
    }

    pub fn exit(&self, c: usize, e: &Exit) -> String {
        let n = &self.names[c];
        let attack = |on: bool| if on { format!("{n} attack; ") } else { String::new() };
        let burst = |on: bool| if on { self.cast(c, "burst", e.wait) } else { String::new() };
        let skills = self.cast(c, "skill", e.wait).repeat(e.skills);
        [attack(e.attack < 0), burst(e.burst < 0), skills, burst(e.burst > 0), attack(e.attack > 0)].concat()
    }

    pub fn main(&self, c: usize, p: &Carry) -> String {
        let n = &self.names[c];
        let (first, extra) = special(&self.names, c);
        let casts = |at: usize| {
            let one = |k: usize, w: &str| if k >= at { self.cast(c, w, false) } else { String::new() };
            // у навыка с видами повтор — другой навык: он идёт отдельно
            let s = if first.len() > 1 { String::new() } else { one(p.skill, "skill") };
            s + &one(p.burst, "burst")
        };
        let hits = format!("{n} attack; {}", casts(2)).repeat(p.hits);
        let cancel: String = cancels(n)[p.cancel].iter().map(|a| format!("{n} {a}; ")).collect();
        let open = if p.skill > 0 { self.cast(c, first[p.first], true) } else { String::new() };
        let extra: String = extra[p.extra].iter().map(|u| format!("{hits}{cancel}{n} {u}; ")).collect();
        // особые навыки бывают только после взрыва: нет энергии — нет и их
        let burst = if extra.is_empty() { String::new() } else { format!("{hits}if .{n}.burst.ready {{ {n} burst; {extra}}} ") };
        format!("let t = f(); {open}{burst}while f() - t < {} {{ {}{hits}{cancel}}} ", p.field, casts(1))
    }

    pub fn round(&self, carry: usize, p: &Round) -> String {
        p.slots.iter().map(|(c, e)| if *c == carry { self.main(*c, &p.main) } else { self.exit(*c, e) }).collect()
    }

    pub fn program(&self, p: &Plan) -> String {
        let v: Vec<String> = p.half.iter().map(|h| self.round(p.carry, h)).collect();
        let body = if v.len() == 1 { v[0].clone() } else { format!("if is_even(i) {{ {}}} else {{ {}}} ", v[0], v[1]) };
        format!("{}active {};\nfor let i = 0; i < 14; i = i + 1 {{ {body}}}\n", self.head, self.names[p.half[0].slots[0].0])
    }

    /// DPS и длина круга, с; `None` — круги не набрались или что-то оказалось невозможным.
    pub fn play(&self, p: &Plan) -> Option<(f64, f64)> {
        self.play_on(p, usize::MAX)
    }

    /// То же на первых `k` раскладах.
    pub fn play_on(&self, p: &Plan, k: usize) -> Option<(f64, f64)> {
        self.play_with(&self.m, p, k)
    }

    fn play_with(&self, m: &Measure, p: &Plan, k: usize) -> Option<(f64, f64)> {
        let f = m.fight(&self.program(p)).ok()?;
        let mut v = m.roots(&f);
        v.truncate(k);
        let n = v.len() as f64;
        let (dps, time) = v.into_iter().try_fold((Dps::default(), 0.0), |(d, t), mut g| {
            m.play(&mut g).ok()?;
            let o = m.value(&g);
            (o.whole && g.sim.dropped == 0).then(|| (std::array::from_fn(|e| d[e] + o.dps[e] / n), t + g.sim.result().0 as f64 / 360.0 / n))
        })?;
        Some((dps.into_iter().fold(f64::MIN, f64::max), time))
    }

    /// Лучший из вариантов, если он лучше нынешнего. Когда раскладов много, все варианты играют на
    /// четверти (не меньше двух), а на остальных — лучшая двадцатая часть.
    pub fn improve(&self, cur: &mut Plan, best: &mut f64, mut v: Vec<Plan>) -> bool {
        const FEW: usize = 40;
        if self.rolls > 3 && v.len() > FEW {
            let mut r: Vec<(f64, Plan)> = v.into_par_iter().filter_map(|p| Some((self.play_on(&p, (self.rolls as usize / 4).max(2))?.0, p))).collect();
            r.sort_by(|a, b| b.0.total_cmp(&a.0));
            let n = FEW.max(r.len() / 20);
            v = r.into_iter().take(n).map(|x| x.1).collect();
        }
        if self.brief && v.len() > 2 * FEW {
            // сначала — половина боя: круги одинаковые, и плохие видны сразу
            let m = Measure { rot: self.m.rot / 2, ..self.m.clone() };
            let mut r: Vec<(f64, Plan)> = v.into_par_iter().filter_map(|p| Some((self.play_with(&m, &p, 1)?.0, p))).collect();
            r.sort_by(|a, b| b.0.total_cmp(&a.0));
            let n = FEW.max(r.len() / 10);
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

    pub fn describe(&self, p: &Plan) -> String {
        let one = |h: &Round| -> String {
            let v: Vec<String> = h.slots.iter().map(|(c, e)| if *c == p.carry { format!("[{}]", self.main(*c, &h.main).trim()) } else { self.exit(*c, e).trim().to_string() }).collect();
            v.join("  →  ")
        };
        p.half.iter().map(one).collect::<Vec<_>>().join("\n  ")
    }
}

pub fn exits() -> Vec<Exit> {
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
pub fn second(cur: &Plan, h: usize, c: usize) -> Vec<Plan> {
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

pub fn orders<T: Clone>(v: &[T]) -> Vec<Vec<T>> {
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
pub fn fit_round(s: &Planner, cur: &mut Plan, best: &mut f64, h: usize) -> bool {
    let carry = cur.carry;
    let (first, extra) = special(&s.names, carry);
    let mut any = false;
    for _ in 0..s.laps {
        let mut changed = false;
        // связка, касты носителя и время поля — вместе: они и есть его выход; вид навыка и порядок
        // особых — следом, иначе вариантов в десятки раз больше (`-wide` — всё сразу)
        const FIELDS: [i32; 9] = [60, 120, 240, 360, 480, 600, 720, 840, 960];
        // короткие поля — только когда длинные запрещены: иначе вариантов больше, а толку нет
        let fields = || FIELDS.into_iter().filter(|&f| f <= s.longest && (f >= 240 || s.longest < 960));
        let mut v = vec![];
        let ends = cancels(&s.names[carry]);
        // звёздный вихрь подбрасывает прыгнувшего
        let vortex = s.vortex;
        // без ударов — только если связка что-то делает и так
        for hits in 0..=s.hits[carry] {
            for cancel in (0..ends.len()).filter(|&k| !(vortex && ends[k].contains(&"jump"))).filter(|&k| s.walk || acts::walks(&s.names[carry]) || !ends[k].contains(&"walk")) {
                if hits == 0 && !ends[cancel].iter().any(|a| a.contains('[')) {
                    continue;
                }
                for (skill, burst) in [(0, 1), (0, 2), (1, 0), (1, 1), (2, 0), (2, 2)] {
                    for field in fields() {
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
                        for field in fields() {
                            v.push(cur.with(h, |x| x.main = Carry { hits, first: f, extra: e, field, ..x.main.clone() }));
                        }
                    }
                }
            }
            changed |= s.improve(cur, best, v);
        }
        let v = (if s.longest < 960 { 20 } else { 120 }..1500).step_by(20).filter(|&f| f <= s.longest).map(|field| cur.with(h, |x| x.main.field = field)).collect();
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
        let v = v.filter(|p| !s.keep && p.half[h].apart()).collect();
        changed |= s.improve(cur, best, v);
        if !changed && s.exits > 1 {
            // лишний выход убрать, недостающий добавить: дорогой шаг, только когда остальное устоялось
            let round = &cur.half[h];
            let mut v: Vec<Plan> = (0..round.slots.len()).filter(|&i| round.count(round.slots[i].0) > 1).map(|i| cur.with(h, |x| drop(x.slots.remove(i)))).collect();
            v.retain(|p| p.half[h].apart());
            for c in (0..s.names.len()).filter(|&c| c != carry && round.count(c) < s.exits) {
                v.extend(second(cur, h, c));
            }
            if s.improve(cur, best, v) {
                println!("    {best:.0}: выходов {}", cur.half.iter().map(|x| (x.slots.len()).to_string()).collect::<Vec<_>>().join(" и "));
                changed = true;
            }
        }
        if !changed {
            break;
        }
        any = true;
    }
    any
}

/// Построение по этапам: один круг с одним выходом у каждого героя, потом чётный и нечётный круг, потом
/// вторые выходы поддержек. `all` — с каждого порядка поддержек; дальше идут три лучших.
pub fn build(s: &mut Planner, carry: usize, two: bool, all: bool) -> Option<(f64, Plan)> {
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
        let mut cur = Plan { carry, half: vec![Round { slots, main }] };
        let mut best = s.play(&cur).map_or(0.0, |x| x.0);
        fit_round(s, &mut cur, &mut best, 0);
        if best > 0.0 {
            v.push((best, cur));
        }
    }
    let stage = |s: &Planner, v: &mut Vec<(f64, Plan)>, name: &str| {
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        v.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-6);
        v.truncate(3);
        for (best, cur) in v.iter_mut() {
            // круги по очереди, пока меняется хоть один
            while (0..cur.half.len()).rev().fold(false, |any, h| fit_round(s, cur, best, h) | any) {}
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_exit_is_apart_and_keeps_the_rest() {
        let e = Exit { skills: 1, burst: 1, attack: 0, wait: false };
        let main = Carry { hits: 1, cancel: 0, skill: 1, burst: 1, first: 0, extra: 0, field: 600 };
        let slots: Vec<(usize, Exit)> = [2, 0, 1, 3].iter().map(|&c| (c, e.clone())).collect();
        let p = Plan { carry: 3, half: vec![Round { slots, main }] };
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
