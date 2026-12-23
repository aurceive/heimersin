//! Ротация пучком по всему бою, из отдельных действий (docs/wide.md).
//!
//! `wide ротация.txt -o out [-tail] [-ahead n] [-width n] [-part n] [-bin кадров] [-memory кадров] [-cap секунд]
//!  [-fixed | -energy от,до,k] [-rolls k] [-pick n] [-tops n] [-lambda x] [-settle кадров] [-ready] [-all] [-rot n] [-s секунд]`
//!
//! `-all` — рывок, прыжок, шаг и заряженная у каждого героя, даже если в его списке их нет.
//!
//! Узел — бой, где сыграно начало. Узлы идут по времени корзинами по `-bin` кадров; в корзине остаётся `-width`
//! лучших, не больше `-part` с одинаковым положением (кто на поле, кто кастовал в круге, круг, атака в серии).
//! **Порядок** — урон минус λ·время. Урон считается:
//! - без `-tail` — вместе с тем, что ещё долетит за `-settle` кадров. Из ротации в файле берётся только отряд и λ;
//! - с `-tail` — доигрыванием: остаток круга по ротации из файла и ещё `-ahead` её кругов. Поддержка, которая
//!   окупается позже, тогда видна.
//!
//! - с `-repeat` — ещё и вторым доигрыванием: дальше повторяется сам новый круг. Иначе новый порядок выходов не
//!   окупается: следующие круги играются по-старому.
//!
//! **Сравнение** — приближённое: узел выбрасывается, если другой в том же положении обгоняет его больше, чем стоит
//! отставание в откатах, энергии и выносливости. Ауры и остатки баффов не сравниваются. Доказательства нет.
//!
//! **Случайная энергия**: узел — бой на `-pick` представителях раскладов с весами, как в `rounds`. Каждая корзина
//! отдаёт `-tops` лучших доигранных ротаций; они сравниваются на представителях, сотня лучших — на всех `-rolls`,
//! двенадцать — ещё на вчетверо большем числе. С `-tail` ответ хуже начала не принимается.
//!
//! Повторяется от найденного, пока растёт и не вышло время.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;

use ananke::sim::acts::{self, Act, WAIT, code};
use ananke::sim::eval::{Code, Fight};
use ananke::sim::measure::Measure;
use ananke::sim::ready::{fold, unfold};
use ananke::sim::types::Action;
use rayon::prelude::*;

/// Дольше этого готовности действия не ждут, кадров.
const LONG: i32 = 300;

type Key = (usize, u32, usize, u8);

/// Что нужно, чтобы сравнить два боя: чем меньше сроки и больше запасы, тем лучше.
#[derive(Clone)]
struct Look {
    /// Кто на поле, кто уже кастовал в круге, сколько кругов закрыто, атака в серии.
    key: Key,
    /// Откаты навыка и взрыва каждого, кадры; заряд — минус полный откат.
    cd: Vec<f64>,
    /// Недостающая энергия в кадрах.
    lack: Vec<f64>,
    /// Недостающая выносливость в кадрах.
    stam: f64,
}

struct Node {
    /// Бой в каждом из раскладов.
    fights: Vec<Fight>,
    /// Средний кадр.
    at: i32,
    look: Look,
    path: Vec<u8>,
    /// Касты каждого в этом круге и кадр последнего каста того, кто на поле (или его выхода).
    done: [u8; 4],
    mark: i32,
    /// С какого места записи начался этот круг.
    begin: usize,
    /// Урон к этому кадру вместе с тем, что ещё долетит, минус λ·время.
    value: f64,
    /// Чем бой доигрывается до конца.
    plan: Option<String>,
}

/// Выход опорной ротации: чей, сколько его кастов в круге было до него, действия (каст ли, кадр после прошлого
/// каста) и код с каждого места до конца выхода.
struct Exit {
    who: usize,
    before: u8,
    casts: Vec<bool>,
    since: Vec<i32>,
    tails: Vec<Arc<Code>>,
    texts: Vec<String>,
}

/// Опорная ротация: чем доигрывается бой.
struct Guide {
    circles: Vec<Vec<Exit>>,
    whole: Vec<Arc<Code>>,
    texts: Vec<String>,
}

struct Search<'a> {
    m: &'a Measure,
    acts: Vec<Arc<Code>>,
    list: Vec<Act>,
    names: Vec<String>,
    settle: Arc<Code>,
    settle_for: i32,
    lam: f64,
    /// Веса раскладов.
    weights: Vec<f64>,
    n: usize,
    /// Сколько кадров состояние ещё отсекает более поздние; 0 — без сравнения вовсе.
    memory: i32,
    guide: Option<Guide>,
    /// Сколько кругов опорной ротации играть после текущего.
    ahead: usize,
    /// Пробовать и такое доигрывание: дальше повторяется сам этот круг.
    repeat: bool,
}

impl Search<'_> {
    fn look(&self, v: &[Fight], series: u8) -> Look {
        let n = self.names.len();
        let (mut cd, mut lack, mut stam) = (vec![0.0; 2 * n], vec![0.0; n], 0.0);
        for (f, w) in v.iter().zip(&self.weights) {
            let s = &f.sim;
            for c in 0..n {
                for (i, a) in [Action::Skill, Action::Burst].into_iter().enumerate() {
                    let k = s.char_charges(c, a);
                    let left = s.char_cooldown(c, a);
                    cd[2 * c + i] += w * if k > 0 { (1 - k) * 600 + left.min(0) } else { left } as f64;
                }
                let ch = &s.chars[c];
                // взрыв копится примерно за круг в 20 с
                lack[c] += w * if ch.energy_max > 0.0 { (ch.energy_max - ch.energy) / ch.energy_max * 1200.0 } else { 0.0 };
            }
            stam += w * (240.0 - s.player.stam) / 5.0 * 12.0;
        }
        let s = &v[0].sim;
        Look { key: (s.player.active, s.rotations.seen, s.rotations.closed.len(), series), cd, lack, stam }
    }

    fn at(&self, v: &[Fight]) -> f64 {
        v.iter().zip(&self.weights).map(|(f, w)| f.sim.f as f64 * w).sum()
    }

    /// На сколько кадров `a` отстаёт от `b`.
    fn lag(a: &Look, b: &Look) -> f64 {
        let cd = a.cd.iter().zip(&b.cd).map(|(x, y)| x - y);
        let lack = a.lack.iter().zip(&b.lack).map(|(x, y)| x - y);
        cd.chain(lack).chain([a.stam - b.stam]).fold(0.0, f64::max)
    }

    /// Разбирает ротацию на выходы и засекает её действия.
    fn guide(&self, start: &Fight, circles: &[String]) -> Option<Guide> {
        let mut f = start.clone();
        let mut out = vec![];
        for c in circles {
            let acts = acts::actions(&self.list, &self.names, c)?;
            let mut exits: Vec<Exit> = vec![];
            let mut done = [0u8; 4];
            let mut mark = f.sim.f;
            let mut i = 0;
            while i < acts.len() {
                let who = self.list[acts[i] as usize].who;
                if who == WAIT {
                    i += 1;
                    continue;
                }
                // ожидание — часть выхода, в котором оно стоит
                let j = i + acts[i..].iter().take_while(|&&a| [who, WAIT].contains(&self.list[a as usize].who)).count();
                let mut e = Exit { who, before: done[who], casts: vec![], since: vec![], tails: vec![], texts: vec![] };
                mark = mark.max(f.sim.f);
                for k in i..j {
                    e.since.push(f.sim.f - mark);
                    let cast = self.list[acts[k] as usize].counts;
                    e.casts.push(cast);
                    e.texts.push(acts::text(&self.list, &self.names, &acts[k..j]));
                    e.tails.push(code(e.texts.last().unwrap()));
                    f.extend(self.acts[acts[k] as usize].clone(), i32::MAX).ok()?;
                    if cast {
                        done[who] += 1;
                        mark = f.sim.f;
                    }
                }
                exits.push(e);
                i = j;
            }
            out.push(exits);
        }
        Some(Guide { circles: out, whole: circles.iter().map(|c| code(c)).collect(), texts: circles.to_vec() })
    }

    /// Доигрывание: остаток круга по опорной ротации (и вариант «уйти сейчас»), потом ещё `ahead` её кругов.
    fn rollout(&self, v: &[Fight], look: &Look, done: &[u8; 4], mark: i32, g: &Guide, circle: &[u8]) -> (f64, Option<String>) {
        let (active, seen, closed, _) = look.key;
        let full = seen == (1 << self.names.len()) - 1;
        let k = closed.min(self.n - 1);
        let now = self.at(v) as i32;
        let mut rest: Vec<(&Arc<Code>, &String)> = vec![];
        let mut own: Option<(&Arc<Code>, &String)> = None;
        for e in &g.circles[k] {
            let m = done[e.who];
            let all = e.before + e.casts.iter().filter(|c| **c).count() as u8;
            if m <= e.before && !(m == all && m > 0) && !(e.who == active && m == 0 && now > mark && all == e.before) {
                // выход ещё впереди целиком
                rest.push((&e.tails[0], &e.texts[0]));
            } else if m > e.before && m <= all && e.who == active {
                // тот, кто на поле, доигрывает свой: с места после того же каста и того же времени
                let mut n = e.before;
                let at = (0..e.casts.len()).find(|&i| {
                    let here = n == m && e.since[i] >= now - mark;
                    n += e.casts[i] as u8;
                    here || n > m
                });
                own = at.map(|i| (&e.tails[i], &e.texts[i]));
            } else if m > e.before && m < all {
                // остальные касты того, кого сменили
                let mut n = e.before;
                let at = (0..e.casts.len()).find(|&i| {
                    let here = n == m;
                    n += e.casts[i] as u8;
                    here
                });
                rest.extend(at.map(|i| (&e.tails[i], &e.texts[i])));
            }
        }
        let end = closed + 1 + self.ahead >= self.n;
        let later: Vec<(&Arc<Code>, &String)> = g.whole.iter().zip(&g.texts).skip(closed + 1).collect();
        type Part<'a> = (&'a Arc<Code>, &'a String);
        let one = |f: &Fight, own: Option<Part>, later: &[Part]| -> Option<f64> {
            let mut b = f.clone();
            for (c, _) in own.into_iter().chain(rest.iter().copied()).chain(later.iter().copied().take(self.ahead)) {
                if !b.extend(c.clone(), self.m.d).ok()? {
                    break;
                }
            }
            if b.sim.dropped > 0 {
                return None;
            }
            let (t, d) = if end {
                self.m.play(&mut b).ok()?;
                if !self.m.value(&b).whole {
                    return None;
                }
                b.sim.result()
            } else {
                if b.sim.rotations.closed.len() + ((b.sim.rotations.seen == (1 << self.names.len()) - 1) as usize) < closed + 1 + self.ahead {
                    return None;
                }
                (b.sim.f, b.sim.combat.total_damage)
            };
            Some(d - self.lam * t as f64 / 60.0)
        };
        let play = |own, later: &[Part]| v.iter().zip(&self.weights).map(|(f, w)| Some(one(f, own, later)? * w)).sum::<Option<f64>>();
        let join = |own: Option<Part>, later: &[Part]| own.into_iter().chain(rest.iter().copied()).chain(later.iter().copied()).map(|x| x.1.as_str()).collect::<Vec<_>>().join("; ");
        // вместе с остатком опорной ротации это готовая ротация
        let mut best = (f64::MIN, None);
        let ways = if full && own.is_some() { vec![own, None] } else { vec![own] };
        for own in ways {
            if let Some(x) = play(own, &later).filter(|x| *x > best.0) {
                best = (x, Some(join(own, &later)));
            }
            if self.repeat && !later.is_empty() {
                let text = format!("{}; {}", acts::text(&self.list, &self.names, circle), join(own, &[]));
                let text = text.trim_end_matches("; ").to_string();
                let same = code(&text);
                let later: Vec<Part> = later.iter().map(|_| (&same, &text)).collect();
                if let Some(x) = play(own, &later).filter(|x| *x > best.0) {
                    best = (x, Some(join(own, &later)));
                }
            }
        }
        best
    }

    fn value(&self, v: &[Fight]) -> f64 {
        let one = |f: &Fight| {
            let mut g = f.clone();
            if self.settle_for > 0 {
                let _ = g.extend(self.settle.clone(), i32::MAX);
            }
            g.sim.combat.total_damage - self.lam * f.sim.f as f64 / 60.0
        };
        v.iter().zip(&self.weights).map(|(f, w)| one(f) * w).sum()
    }

    fn child(&self, x: &Node, a: u8) -> Option<Node> {
        let Act { who, what, .. } = self.list[a as usize];
        let active = x.look.key.0;
        if who == WAIT && x.path.is_empty() {
            return None;
        }
        let who = if who == WAIT { active } else { who };
        if who != active && matches!(what, "dash" | "jump" | "charge" | "walk") {
            return None;
        }
        let step = |f: &Fight| -> Option<Fight> {
            let mut g = f.clone();
            (g.extend(self.acts[a as usize].clone(), self.m.d.min(g.sim.f + LONG)).ok()? && g.sim.dropped == 0).then_some(g)
        };
        let g: Vec<Fight> = x.fights.iter().map(step).collect::<Option<_>>()?;
        // взрыв по готовности может не случиться, но не во всех раскладах сразу
        let idle = g.iter().zip(&x.fights).filter(|(g, f)| g.sim.f == f.sim.f).count();
        let same = |f: &Fight| (f.sim.rotations.closed.len(), f.sim.rotations.seen);
        if idle > 0 && (!what.ends_with('?') || idle == g.len()) || g.iter().any(|f| same(f) != same(&g[0])) {
            return None;
        }
        let series = if what != "attack:1" { 0 } else if who == active { x.look.key.3 % 5 + 1 } else { 1 };
        let look = self.look(&g, series);
        let mut done = if look.key.2 == x.look.key.2 { x.done } else { [0; 4] };
        let cast = self.list[a as usize].counts;
        done[who] += cast as u8;
        let at = self.at(&g) as i32;
        let mark = if cast || who != active { at } else { x.mark };
        let path = [x.path.as_slice(), &[a]].concat();
        let begin = if look.key.2 == x.look.key.2 { x.begin } else { x.path.len() };
        let (value, plan) = match &self.guide {
            Some(guide) => self.rollout(&g, &look, &done, mark, guide, &path[begin..]),
            None => (self.value(&g), None),
        };
        if value == f64::MIN {
            return None;
        }
        Some(Node { look, fights: g, at, path, done, mark, begin, value, plan })
    }

    /// Готовый бой: время в кадрах и урон.
    fn finish(&self, x: &Node, empty: &Arc<Code>) -> Option<(i32, f64)> {
        let k = &x.look.key;
        if k.2 + 1 != self.n || k.1 != (1 << self.names.len()) - 1 {
            return None;
        }
        let one = |f: &Fight| {
            let mut g = f.clone();
            g.extend(empty.clone(), self.m.d).ok()?;
            self.m.play(&mut g).ok()?;
            (self.m.value(&g).whole && g.sim.dropped == 0).then(|| g.sim.result())
        };
        let r: Vec<(i32, f64)> = x.fights.iter().map(one).collect::<Option<_>>()?;
        let sum = |g: fn(&(i32, f64)) -> f64| r.iter().zip(&self.weights).map(|(x, w)| g(x) * w).sum::<f64>();
        Some((sum(|x| x.0 as f64) as i32, sum(|x| x.1)))
    }

    /// Лучшие `width` боёв корзины: сначала обещающие; хуже соседнего на величину отставания — вон.
    fn trim(&self, mut v: Vec<Node>, old: &mut HashMap<Key, Vec<(i32, f64, Look)>>, width: usize, part: usize) -> Vec<Node> {
        v.par_sort_by(|x, y| y.value.total_cmp(&x.value).then(x.path.len().cmp(&y.path.len())));
        let lam = self.lam / 60.0;
        let mut count: HashMap<Key, usize> = HashMap::new();
        let mut same = HashSet::new();
        let mut keep: Vec<Node> = vec![];
        for x in v {
            if keep.len() >= width {
                break;
            }
            if !same.insert((x.at, x.value.to_bits(), x.look.key)) {
                continue;
            }
            let now = x.at;
            let g = old.entry(x.look.key).or_default();
            g.retain(|a| a.0 + self.memory >= now);
            let n = count.entry(x.look.key).or_default();
            if *n >= part || self.memory > 0 && g.iter().any(|a| a.1 - x.value >= lam * Self::lag(&a.2, &x.look)) {
                continue;
            }
            *n += 1;
            g.push((now, x.value, x.look.clone()));
            keep.push(x);
        }
        keep
    }
}

fn main() {
    ananke::init_threads();
    let (mut files, mut out, mut width, mut bin, mut settle, mut secs, mut lam, mut rounds) = (vec![], None, 100usize, 12i32, 600i32, 60.0f64, 0.0f64, 6usize);
    let (mut part, mut memory, mut cap) = (0usize, 150i32, 130i32);
    let (mut repeat, mut all) = (false, false);
    let (mut tail, mut ahead, mut tops) = (false, 1usize, 4usize);
    let (mut energy, mut fixed, mut pick, mut ready, mut rolls) = (None, false, 4usize, false, 64u32);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut val = || args.next().unwrap_or_else(|| panic!("{a} needs a value"));
        match a.as_str() {
            "-o" => out = Some(val()),
            "-width" => width = val().parse().expect("-width"),
            "-part" => part = val().parse().expect("-part"),
            "-energy" => energy = Some(val()),
            "-fixed" => fixed = true,
            "-pick" => pick = val().parse().expect("-pick"),
            "-rolls" => rolls = val().parse().expect("-rolls"),
            "-ready" => ready = true,
            "-tail" => tail = true,
            "-repeat" => repeat = true,
            "-all" => all = true,
            "-tops" => tops = val().parse().expect("-tops"),
            "-ahead" => ahead = val().parse().expect("-ahead"),
            "-memory" => memory = val().parse().expect("-memory"),
            "-cap" => cap = val().parse().expect("-cap"),
            "-bin" => bin = val().parse().expect("-bin"),
            "-settle" => settle = val().parse().expect("-settle"),
            "-lambda" => lam = val().parse().expect("-lambda"),
            "-rot" => rounds = val().parse().expect("-rot"),
            "-s" => secs = val().parse().expect("-s"),
            _ => files.push(a),
        }
    }
    if part == 0 {
        part = width;
    }
    let src = std::fs::read_to_string(&files[0]).expect("read rotation");
    let head: String = src.lines().take_while(|l| !l.starts_with("active")).map(|l| format!("{l}\n")).collect();
    let m = Measure::new(2400 * rounds as i32, rounds as u32).with_energy_arg(energy.as_deref(), fixed, rolls);
    let names: Vec<String> = m.fight(&src).expect("fight").sim.chars.iter().map(|c| c.key.clone()).collect();
    // круги начала: строки файла, если их столько же, иначе то, что программа сыграла
    let lines: Vec<String> = src.lines().skip_while(|l| !l.starts_with("active")).skip(1).map(|l| fold(l.trim()).trim_end_matches(';').to_string()).filter(|l| !l.is_empty()).collect();
    let start = if lines.len() == rounds { lines } else { m.circles(&src).expect("circles") };
    // шаг — только тому, кто шагает уже в этой ротации; по готовности — кому велено или кто уже так делает
    let does = |n: &str, what: &str| start.iter().flat_map(|r| r.split("; ")).any(|e| e.split_once(' ').is_some_and(|(w, l)| w == n && l.split(", ").any(|a| a.split(':').next() == Some(what))));
    let mut list = acts::list_of(&names, ready || start.iter().any(|r| r.contains("burst?")), |n| does(n, "walk"), start.iter().any(|r| r.contains("wait(")));
    for (who, n) in names.iter().enumerate() {
        // все отмены всем: в обычном списке у героя только те, что ему когда-либо пригодились
        for what in ["dash", "jump", "walk", "charge"].into_iter().filter(|_| all) {
            if !list.iter().any(|a| a.who == who && a.what == what) {
                list.push(Act { who, what, counts: false });
            }
        }
        let resets = m.fight(&src).expect("fight").sim.chars[who].weapon.key.starts_with("sacrificialfragments") || m.fight(&src).expect("fight").sim.chars[who].weapon.key.starts_with("sacrificialsword");
        if resets && ready || does(n, "skill?") {
            list.push(Act { who, what: "skill?", counts: true });
        }
    }
    let empty = code("");
    let mut s = Search { m: &m, acts: acts::codes(&list, &names), list, names: names.clone(), settle: code(&format!("wait({settle})")), settle_for: settle, lam, weights: vec![1.0], n: rounds, memory, guide: None, ahead, repeat };
    let clock = Instant::now();
    let mut best: Option<(f64, String, Vec<String>)> = None;
    // DPS программы: среднее по всем раскладам, и каждый отдельно
    let each_in = |m: &Measure, text: &str| -> Option<Vec<f64>> {
        let v = m.roots(&m.fight(text).ok()?);
        let one = |f: &Fight| {
            let mut g = f.clone();
            m.play(&mut g).ok()?;
            let x = m.value(&g);
            x.whole.then_some(x.value)
        };
        v.par_iter().map(one).collect()
    };
    let each = |text: &str| each_in(&m, text);
    // второй отбор: раскладов вчетверо больше, чем видел пучок
    let more = energy.as_ref().map(|e| {
        let (a, k) = e.rsplit_once(',').expect("-energy от,до,k");
        format!("{a},{}", 4 * k.trim().parse::<u32>().expect("-energy"))
    });
    let wide = if m.name().contains("раскладам") { Measure::new(2400 * rounds as i32, rounds as u32).with_energy_arg(more.as_deref(), fixed, 4 * rolls) } else { m.clone() };
    let mean = |v: &Vec<f64>| v.iter().sum::<f64>() / v.len() as f64;
    let file = |first: &str, circles: &[String]| format!("{head}active {first};\n{}", circles.iter().map(|r| unfold(&format!("{r};")) + "\n").collect::<String>());
    let first = src.lines().find_map(|l| l.strip_prefix("active ")).expect("active").trim_end_matches(';').to_string();
    let src = file(&first, &start);
    let mut now = each(&src).expect("the rotation has no value");
    let base = mean(&now);
    println!("{}; начало {base:.0} DPS", m.name());
    if s.lam == 0.0 {
        s.lam = base;
    }
    let mut guide: (String, Vec<String>) = (first, start.clone());
    for turn in 1.. {
        if tail {
            // сроки действий — в самом частом раскладе
            let mut f = m.roots(&m.fight(&format!("{head}active {};\n", guide.0)).expect("fight")).swap_remove(groups(&now, pick).0[0]);
            f.extend(empty.clone(), i32::MAX).expect("start");
            s.guide = s.guide(&f, &guide.1);
            assert!(s.guide.is_some(), "unknown action in the guide");
        }
        // представители раскладов: группы по DPS опорной ротации
        let (chosen, weights) = groups(&now, if tail { pick } else { 1 });
        s.weights = weights;
        let mut bins: BTreeMap<i32, Vec<Node>> = BTreeMap::new();
        for n in &names {
            let all = m.roots(&m.fight(&format!("{head}active {n};\n")).expect("fight"));
            let mut v: Vec<Fight> = chosen.iter().map(|&i| all[i].clone()).collect();
            // до первого действия
            v.iter_mut().for_each(|f| assert!(f.extend(empty.clone(), i32::MAX).expect("start")));
            let at = v[0].sim.f;
            bins.entry(at / bin).or_default().push(Node { look: s.look(&v, 0), value: 0.0, path: vec![], done: [0; 4], mark: at, begin: 0, at, plan: None, fights: v });
        }
        // первым играет тот, кто на поле: имя нужно файлу
        let mut old = HashMap::new();
        let mut played: HashSet<String> = HashSet::new();
        let (mut plays, mut top): (usize, Option<(f64, i32, Vec<u8>)>) = (0, None);
        while let Some((_, v)) = bins.pop_first() {
            if v[0].at > cap * 60 {
                break;
            }
            let v = s.trim(v, &mut old, width, part);
            for (x, e) in v.par_iter().map(|x| (x, s.finish(x, &empty))).collect::<Vec<_>>() {
                let Some((t, d)) = e else { continue };
                let dps = d * 60.0 / t as f64;
                if top.as_ref().is_none_or(|b| dps > b.0) {
                    top = Some((dps, t, x.path.clone()));
                }
            }
            // лучшие корзины вместе с доигрыванием — готовые ротации
            for x in v.iter().filter(|x| x.plan.is_some()).take(tops) {
                played.insert(format!("{}; {}", acts::text(&s.list, &names, &x.path), x.plan.as_ref().unwrap()));
            }
            plays += v.len() * s.acts.len();
            // работа делится по парам «узел, действие»: узлов мало, а доигрывания долгие
            let jobs: Vec<(usize, u8)> = (0..v.len()).flat_map(|i| (0..s.acts.len() as u8).map(move |a| (i, a))).collect();
            let next: Vec<Node> = jobs.par_iter().with_max_len(1).filter_map(|&(i, a)| s.child(&v[i], a)).collect();
            for x in next {
                bins.entry(x.at / bin).or_default().push(x);
            }
        }
        let from = |body: &str| {
            // первое действие — всегда своего героя
            let first = body.split(' ').next().unwrap();
            let c = split(&s.list, &names, body).filter(|c| c.len() == rounds)?;
            Some((file(first, &c), c))
        };
        let score = |text: &str| -> Option<(f64, Vec<f64>)> { each(text).map(|v| (mean(&v), v)) };
        played.extend(top.map(|(_, _, p)| acts::text(&s.list, &names, &p)));
        let played: Vec<String> = played.into_iter().collect();
        // сначала на представителях, лучшие — на всех раскладах
        let short = |body: &String| -> Option<(f64, (String, Vec<String>))> {
            let (text, circles) = from(body)?;
            let all = m.roots(&m.fight(&text).ok()?);
            let mut sum = 0.0;
            for (&i, w) in chosen.iter().zip(&s.weights) {
                let mut g = all[i].clone();
                m.play(&mut g).ok()?;
                let x = m.value(&g);
                if !x.whole {
                    return None;
                }
                sum += x.value * w;
            }
            Some((sum, (text, circles)))
        };
        let mut few: Vec<(f64, (String, Vec<String>))> = played.par_iter().filter_map(short).collect();
        few.sort_by(|a, b| b.0.total_cmp(&a.0));
        few.dedup_by(|a, b| a.0 == b.0);
        few.truncate(if now.len() > 1 { 100 } else { 1 });
        let mut few: Vec<(f64, Vec<f64>, (String, Vec<String>))> = few.into_iter().filter_map(|(_, x)| score(&x.0).map(|(d, t)| (d, t, x))).collect();
        few.sort_by(|a, b| b.0.total_cmp(&a.0));
        few.truncate(if now.len() > 1 { 12 } else { 1 });
        let late = |x: &str| each_in(&wide, x).map_or(f64::MIN, |v| mean(&v));
        let old = late(best.as_ref().map_or(src.as_str(), |b| &b.1));
        let top = few.into_iter().map(|x| (late(&x.2.0), x)).max_by(|a, b| a.0.total_cmp(&b.0)).filter(|x| !tail || x.0 > old).map(|x| x.1);
        let Some((dps, t, (text, circles))) = top else {
            println!("шаг {turn}: лучше не нашлось, {plays} проб, {:.1} с", clock.elapsed().as_secs_f64());
            break;
        };
        println!("шаг {turn}: λ {:.0} → {dps:.0} DPS; {plays} проб, готовых {}, {:.1} с", s.lam, played.len(), clock.elapsed().as_secs_f64());
        let grew = best.as_ref().is_none_or(|b| dps > b.0 * (1.0 + 1e-9));
        if grew {
            best = Some((dps, text, circles));
            now = t;
        }
        if !grew || clock.elapsed().as_secs_f64() > secs {
            break;
        }
        s.lam = dps;
        if tail {
            let b = best.as_ref().unwrap();
            guide = (b.2[0].split(' ').next().unwrap().to_string(), b.2.clone());
        }
    }
    let (Some(o), Some((dps, text, _))) = (out, best) else { return };
    std::fs::write(format!("{o}.txt"), &text).expect("write");
    println!("итог {dps:.1}, в файле {:.1} DPS ({:+.2}% к началу)", mean(&each(&text).expect("value")), (dps / base - 1.0) * 100.0);
}

/// Делит программу на круги: круг кончается сменой после того, как у каждого был каст. Условный каст не в счёт.
fn split(list: &[Act], names: &[String], body: &str) -> Option<Vec<String>> {
    let path = acts::actions(list, names, body.trim().trim_end_matches(';'))?;
    let (mut out, mut seen, mut from, mut active) = (vec![], 0u32, 0, usize::MAX);
    for (i, &a) in path.iter().enumerate() {
        let Act { who, what, counts } = list[a as usize];
        if who == WAIT {
            continue;
        }
        if who != active {
            if seen == (1 << names.len()) - 1 {
                out.push(acts::text(list, names, &path[from..i]));
                (seen, from) = (0, i);
            }
            active = who;
            // Даника, выходя на поле, сама делает навык
            seen |= ((names[who] == "danica") as u32) << who;
        }
        seen |= ((counts && !what.ends_with('?')) as u32) << who;
    }
    out.push(acts::text(list, names, &path[from..]));
    Some(out)
}

/// Группы раскладов по DPS: границы — самые большие скачки. Представитель каждой и её вес.
fn groups(v: &[f64], pick: usize) -> (Vec<usize>, Vec<f64>) {
    let mut order: Vec<usize> = (0..v.len()).collect();
    order.sort_by(|&a, &b| v[b].total_cmp(&v[a]));
    let mut cuts: Vec<usize> = (1..v.len()).filter(|&i| v[order[i - 1]] - v[order[i]] > 1.0).collect();
    cuts.sort_by(|&a, &b| (v[order[b - 1]] - v[order[b]]).total_cmp(&(v[order[a - 1]] - v[order[a]])));
    cuts.truncate(pick.max(1) - 1);
    cuts.extend([0, v.len()]);
    cuts.sort();
    let mut out: Vec<(f64, usize)> = vec![];
    for w in cuts.windows(2) {
        let g = &order[w[0]..w[1]];
        let mean = g.iter().map(|&i| v[i]).sum::<f64>() / g.len() as f64;
        let i = *g.iter().min_by(|&&a, &&b| (v[a] - mean).abs().total_cmp(&(v[b] - mean).abs())).unwrap();
        out.push((g.len() as f64 / v.len() as f64, i));
    }
    // первым — самый частый: по нему узлы и делятся
    out.sort_by(|a, b| b.0.total_cmp(&a.0));
    (out.iter().map(|x| x.1).collect(), out.iter().map(|x| x.0).collect())
}
