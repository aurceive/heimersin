//! Круги ротации из отдельных действий и ожиданий, без готовых кусочков.
//!
//! `rounds ротация.txt -o out [-fixed | -energy от,до,k [-pick n]] [-width n] [-inserts n] [-nowait]
//!  [-places 1,2,…] [-s секунд] [-keep n] [-ready] [-more ротация.txt]…`
//!
//! Ротация — конфиг, где после `active` каждая строка — один круг (так пишет `space -beam`); если строк
//! не столько, сколько кругов (`-rot`, 6), программа разворачивается в круги по тому, что она сыграла. Круги
//! ищутся по одному, остальные стоят на месте; найденный лучше — сразу в ротацию.
//!
//! **Узел** — бой, где сыграно начало прежнего круга с правками, и место в прежнем круге, до которого
//! дошли. Из узла следующее действие прежнего круга можно сыграть, пропустить или заменить любым из
//! списка героя ([`moves`]), а перед ним — вставить до `-inserts` действий. **Оценка** — настоящий бой: остаток
//! прежнего круга и ещё один прежний круг, S = урон − λ·время, λ — DPS ротации (docs/
//! rotation-space.md). На каждом месте остаётся `-width` узлов, от одного признака — не больше
//! четверти. **Признак** — кто на поле, что потрачено и какая атака в серии. Правок в круге может быть
//! сколько угодно, поэтому это не подъём по одной замене. Доказательства нет.
//!
//! Со случайной энергией у каждого места бой идёт не на всех `k` раскладах, а на `-pick` (5)
//! представителях: расклады делятся на группы по DPS нынешней ротации, вес представителя — доля его
//! группы. Обычно это один типичный расклад и несколько неудачных. Лучшие круги проверяются на всех.
//!
//! Начала — все разные круги ротации, каждое на каждом месте. `-more` — ещё и круги другой ротации того же
//! отряда (ключ можно повторять): так от разных поисков берётся лучшее.
//!
//! `-ready` — в списке ещё и взрыв по готовности (`burst?`, [`pronoia::search::ready`]): нужен, когда энергия случайна и
//! её впритык. Без ключа он есть, если есть в начальной ротации.
//!
//! `out.txt` — ротация; `out.pool` — лучшие круги каждого места, до `-keep`, строками файла
//! пространства (`p<место>n<номер>`).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;

use pronoia::search::acts::{self, Act, WAIT, actions, code};
use ananke::sim::eval::{Code, Fight};
use pronoia::search::measure::Measure;
use pronoia::search::ready::{fold, unfold};
use rayon::prelude::*;

/// Дольше этого готовности действия не ждут, кадров.
const LONG: i32 = 200;

type Fights = Vec<Fight>;

/// Узел: бой, сыгранные действия и оценка.
#[derive(Clone)]
struct Node {
    fights: Fights,
    path: Vec<u8>,
    value: f64,
}

struct Search<'a> {
    m: &'a Measure,
    acts: Vec<Arc<Code>>,
    list: Arc<Vec<Act>>,
    names: Vec<String>,
    width: usize,
    inserts: usize,
    lam: f64,
    /// Веса раскладов у боёв узла.
    weights: Vec<f64>,
}

/// Место круга в ротации: бой до него, что играть после и сколько кругов должно быть закрыто.
struct Place {
    start: Fights,
    rest: Vec<Arc<Code>>,
    end: bool,
    closed: usize,
}

/// Признак: счёт потраченного по 2 бита, атака в серии, кто на поле.
fn key(list: &[Act], path: &[u8]) -> u64 {
    let (mut used, mut series, mut active) = (0u64, 0u64, WAIT);
    // место действия среди тех, что входят в признак
    let slot = |a: u8| list[..a as usize].iter().filter(|x| x.counts).count();
    for &a in path {
        let x = &list[a as usize];
        if x.counts {
            let k = 2 * slot(a);
            if (used >> k) & 3 < 3 {
                used += 1 << k;
            }
        }
        series = if x.what != "attack:1" { 0 } else if x.who == active { (series + 1).min(7) } else { 1 };
        if x.who != WAIT {
            active = x.who;
        }
    }
    used | series << 56 | (active as u64) << 60
}

impl Search<'_> {
    fn damage(&self, v: &Fights) -> (f64, f64) {
        let sum = |f: fn(&Fight) -> f64| v.iter().zip(&self.weights).map(|(x, w)| f(x) * w).sum::<f64>();
        (sum(|f| f.sim.combat.total_damage), sum(|f| f.sim.f as f64 / 60.0))
    }

    fn extend(&self, v: &Fights, code: &Arc<Code>, long: i32) -> Option<Fights> {
        v.iter()
            .map(|f| {
                let mut g = f.clone();
                g.extend(code.clone(), self.m.d.min(f.sim.f.saturating_add(long))).ok()?.then_some(g)
            })
            .collect()
    }

    /// Урон и время боя после прежних кругов `rest`; у последнего — конец боя. `None` — бой что-то
    /// пропустил как невозможное: в игре и gcsim такой ротации нет.
    fn finish(&self, v: &Fights, rest: &[Arc<Code>], end: bool, closed: usize) -> Option<(f64, f64)> {
        let mut g = v.clone();
        for c in rest {
            g = self.extend(&g, c, i32::MAX)?;
        }
        if !end {
            // круги должны закрыться по одному
            return g.iter().all(|f| f.sim.dropped == 0 && f.sim.rotations.closed.len() == closed + rest.len()).then(|| self.damage(&g));
        }
        let mut s = (0.0, 0.0);
        for (f, w) in g.iter_mut().zip(&self.weights) {
            self.m.play(f).ok()?;
            if !self.m.value(f).whole || f.sim.dropped > 0 {
                return None;
            }
            let (t, d) = f.sim.result();
            s = (s.0 + d * w, s.1 + t as f64 / 60.0 * w);
        }
        Some(s)
    }

    /// Узел после действия `a`; дальше — остаток круга `tail`.
    fn child(&self, x: &Node, a: u8, tail: &Arc<Code>, p: &Place) -> Option<Node> {
        let Act { who, what, .. } = self.list[a as usize];
        let active = x.fights[0].sim.player.active;
        if who != active && matches!(what, "dash" | "jump" | "charge" | "walk") || x.path.is_empty() && who == WAIT {
            return None;
        }
        let g = self.extend(&x.fights, &self.acts[a as usize], LONG)?;
        // круг начинается сменой; невозможное действие бой пропускает, и время не идёт
        // а взрыв по готовности может не случиться, но не во всех раскладах сразу
        let idle = g.iter().zip(&x.fights).filter(|(g, f)| g.sim.f == f.sim.f).count();
        if g.iter().any(|g| g.sim.rotations.closed.len() != p.closed) || idle > 0 && (!what.ends_with('?') || idle == g.len()) {
            return None;
        }
        let (d, t) = self.finish(&self.extend(&g, tail, i32::MAX)?, &p.rest, p.end, p.closed)?;
        Some(Node { fights: g, path: [x.path.as_slice(), &[a]].concat(), value: d - self.lam * t })
    }

    fn trim(&self, v: &mut Vec<Node>) {
        // один бой с двумя записями — один узел
        let id = |x: &Node| (x.fights[0].sim.f, x.fights[0].sim.combat.total_damage.to_bits(), x.value.to_bits(), key(&self.list, &x.path));
        let mut seen = HashSet::new();
        v.sort_by(|x, y| y.value.total_cmp(&x.value).then(x.path.len().cmp(&y.path.len())));
        v.retain(|x| seen.insert(id(x)));
        let mut per: HashMap<u64, usize> = HashMap::new();
        v.retain(|x| {
            let n = per.entry(key(&self.list, &x.path)).or_default();
            *n += 1;
            *n <= self.width.div_ceil(4)
        });
        v.truncate(self.width);
    }

    /// Правки круга `old`: лучшие круги и число сыгранных проб.
    fn edit(&self, old: &[u8], p: &Place) -> (Vec<(f64, Vec<u8>)>, usize) {
        let tails: Vec<Arc<Code>> = (0..=old.len()).map(|i| code(&acts::text(&self.list, &self.names, &old[i..]))).collect();
        let value = |g: Option<Fights>| g.and_then(|g| self.finish(&g, &p.rest, p.end, p.closed)).map(|(d, t)| d - self.lam * t);
        let Some(v) = value(self.extend(&p.start, &tails[0], i32::MAX)) else { return (vec![], 1) };
        let mut beam = vec![Node { fights: p.start.clone(), path: vec![], value: v }];
        let mut all: Vec<(f64, Vec<u8>)> = vec![];
        let mut plays = 0;
        let acts = 0..self.acts.len() as u8;
        for i in 0..=old.len() {
            // вставки перед местом i
            let mut fresh = beam.clone();
            for _ in 0..self.inserts {
                plays += fresh.len() * self.acts.len();
                fresh = fresh.par_iter().flat_map_iter(|x| acts.clone().filter_map(|a| self.child(x, a, &tails[i], p))).collect();
                self.trim(&mut fresh);
                beam.extend(fresh.iter().cloned());
            }
            self.trim(&mut beam);
            // узел — это ещё и готовый круг: правки и остаток прежнего
            all.extend(beam.iter().map(|x| (x.value, [x.path.as_slice(), &old[i..]].concat())));
            if i == old.len() {
                break;
            }
            plays += beam.len() * (self.acts.len() + 1);
            let mut next: Vec<Node> = beam.par_iter().flat_map_iter(|x| acts.clone().filter_map(|a| self.child(x, a, &tails[i + 1], p))).collect();
            next.par_extend(beam.par_iter().filter_map(|x| {
                let value = value(self.extend(&x.fights, &tails[i + 1], i32::MAX))?;
                Some(Node { value, ..x.clone() })
            }));
            self.trim(&mut next);
            beam = next;
        }
        all.sort_by(|x, y| y.0.total_cmp(&x.0));
        let mut seen = HashSet::new();
        all.retain(|x| seen.insert(x.1.clone()));
        (all, plays)
    }
}

fn main() {
    ananke::init_threads();
    let (mut files, mut out, mut energy, mut fixed) = (vec![], None, None, false);
    let (mut width, mut inserts, mut waits, mut secs, mut keep) = (16usize, 2usize, true, 600.0f64, 40usize);
    let (mut pick, mut rounds, mut ready) = (5usize, 6usize, false);
    let mut places: Vec<usize> = vec![];
    let mut more: Vec<String> = vec![];
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut val = || args.next().unwrap_or_else(|| panic!("{a} needs a value"));
        match a.as_str() {
            "-o" => out = Some(val()),
            "-fixed" => fixed = true,
            "-energy" => energy = Some(val()),
            "-width" => width = val().parse().expect("-width"),
            "-rot" => rounds = val().parse().expect("-rot"),
            "-pick" => pick = val().parse().expect("-pick"),
            "-inserts" => inserts = val().parse().expect("-inserts"),
            "-places" => places = val().split(',').map(|x| x.parse().expect("-places")).collect(),
            "-ready" => ready = true,
            "-more" => more.push(val()),
            "-nowait" => waits = false,
            "-s" => secs = val().parse().expect("-s"),
            "-keep" => keep = val().parse().expect("-keep"),
            _ => files.push(a),
        }
    }
    let out = out.expect("-o");
    let src = std::fs::read_to_string(&files[0]).expect("read rotation");
    let head: String = src.lines().take_while(|l| !l.starts_with("active")).map(|l| format!("{l}\n")).collect();
    let active = src.lines().find(|l| l.starts_with("active")).expect("active").to_string();
    let circles = |src: &str| -> Vec<String> {
        src.lines().skip_while(|l| !l.starts_with("active")).skip(1).map(|l| fold(l.trim()).trim_end_matches(';').to_string()).filter(|l| !l.is_empty()).collect()
    };
    let mut rot = circles(&src);
    let more: Vec<String> = more.iter().flat_map(|p| circles(&std::fs::read_to_string(p).expect("read -more"))).collect();
    let m = |n: usize| Measure::new(2400 * n as i32, n as u32).with_energy_arg(energy.as_deref(), fixed, 64);
    if rot.len() != rounds {
        rot = m(rounds).circles(&src).expect("fight");
        println!("программа развёрнута в круги:");
        rot.iter().for_each(|r| println!("  {r}"));
    }
    let n = rot.len();
    let m = m(n);
    if places.is_empty() {
        places = (1..=n).collect();
    }
    let base = m.roots(&m.fight(&format!("{head}{active}\n")).expect("fight"));
    let names: Vec<String> = base[0].sim.chars.iter().map(|c| c.key.clone()).collect();
    // шаг нужен не всем: он в списке у героя, который шагает уже в начальной ротации
    let walks = |n: &str| rot.iter().chain(&more).flat_map(|r| r.split("; ")).any(|e| e.split_once(' ').is_some_and(|(w, l)| w == n && l.split(", ").any(|a| a == "walk")));
    ready |= rot.iter().chain(&more).any(|r| r.contains('?'));
    let list = acts::list_of(&names, ready, walks, waits);
    assert!(2 * list.iter().filter(|a| a.counts).count() <= 56 && list.len() < 256, "too many actions");
    let acts = acts::codes(&list, &names);
    let list = Arc::new(list);
    let mut s = Search { m: &m, acts, list: list.clone(), names, width, inserts, lam: 0.0, weights: vec![1.0 / base.len() as f64; base.len()] };
    let empty = code("");
    // расклады по DPS ротации: представители и их веса
    let choose = |s: &mut Search, rot: &[String]| -> Fights {
        let all: String = rot.iter().map(|r| format!("{r};")).collect();
        let c = code(all.trim_end_matches(';'));
        let one = |f: &Fight| {
            let mut g = f.clone();
            let _ = g.extend(c.clone(), m.d).and_then(|_| g.extend(empty.clone(), m.d)).and_then(|_| m.play(&mut g));
            m.value(&g).value
        };
        let v: Vec<f64> = base.par_iter().map(one).collect();
        let mut order: Vec<usize> = (0..v.len()).collect();
        order.sort_by(|&a, &b| v[b].total_cmp(&v[a]));
        // границы групп — самые большие скачки DPS
        let mut cuts: Vec<usize> = (1..v.len()).filter(|&i| v[order[i - 1]] - v[order[i]] > 1.0).collect();
        cuts.sort_by(|&a, &b| (v[order[b - 1]] - v[order[b]]).total_cmp(&(v[order[a - 1]] - v[order[a]])));
        cuts.truncate(pick.max(1) - 1);
        cuts.extend([0, v.len()]);
        cuts.sort();
        s.weights.clear();
        let mut out = vec![];
        for w in cuts.windows(2) {
            let g = &order[w[0]..w[1]];
            let mean = g.iter().map(|&i| v[i]).sum::<f64>() / g.len() as f64;
            let i = *g.iter().min_by(|&&a, &&b| (v[a] - mean).abs().total_cmp(&(v[b] - mean).abs())).unwrap();
            s.weights.push(g.len() as f64 / v.len() as f64);
            out.push(base[i].clone());
        }
        out
    };
    let whole = |s: &Search, rot: &[String]| -> Option<f64> {
        let s = &Search { weights: vec![1.0 / base.len() as f64; base.len()], acts: vec![], list: list.clone(), names: vec![], ..*s };
        let mut codes: Vec<_> = rot.iter().map(|r| code(r)).collect();
        let last = codes.pop()?;
        let g = codes.iter().try_fold(base.clone(), |g, c| s.extend(&g, c, i32::MAX))?;
        s.finish(&g, &[last, empty.clone()], true, 0).map(|(d, t)| d / t)
    };
    let t = Instant::now();
    let mut cur = whole(&s, &rot).expect("the rotation has no value");
    println!("{}; начало {cur:.0} DPS", m.name());
    let mut pool: Vec<Vec<String>> = vec![vec![]; n];
    // мест подряд без улучшения: когда столько же, сколько мест, ничего нового не будет
    let mut idle = 0;
    'all: loop {
        for &p in &places {
            s.lam = cur;
            let k = p - 1;
            let few = choose(&mut s, &rot);
            let start = rot[..k].iter().try_fold(few, |g, r| s.extend(&g, &code(r), i32::MAX)).expect("prefix");
            let end = k + 2 >= n;
            let mut rest: Vec<_> = rot.get(k + 1).map(|r| code(r)).into_iter().collect();
            if end {
                rest.push(empty.clone());
            }
            // прежний круг закрывает смена, которая начинает этот
            let closed = start[0].sim.rotations.closed.len() + (start[0].sim.rotations.seen != 0) as usize;
            let place = Place { start, rest, end, closed };
            let mut olds: Vec<Vec<u8>> = vec![];
            for l in std::iter::once(&rot[k]).chain(&rot).chain(&more) {
                let o = actions(&list, &s.names, l).unwrap_or_else(|| panic!("unknown action in: {l}"));
                if !olds.contains(&o) {
                    olds.push(o);
                }
            }
            let mut found: Vec<(f64, Vec<u8>)> = vec![];
            let mut plays = 0;
            for o in &olds {
                let (v, c) = s.edit(o, &place);
                plays += c;
                found.extend(v.into_iter().take(4 * keep));
            }
            found.sort_by(|x, y| y.0.total_cmp(&x.0));
            let mut list: Vec<String> = vec![];
            for (_, n) in &found {
                let x = acts::text(&s.list, &s.names, n);
                if !list.contains(&x) {
                    list.push(x);
                }
            }
            // выигрыш на месте — ещё не выигрыш боя: лучшие проверяются целиком
            let best = list.par_iter().take(if base.len() > 1 { 40 } else { 100 }).filter_map(|x| {
                let mut r = rot.clone();
                r[k] = x.clone();
                Some((whole(&s, &r)?, x.clone()))
            });
            let best = best.max_by(|a, b| a.0.total_cmp(&b.0));
            let mark = if let Some((v, x)) = best.filter(|b| b.0 > cur * (1.0 + 1e-9)) {
                cur = v;
                rot[k] = x;
                idle = 0;
                "лучше"
            } else {
                idle += 1;
                "—"
            };
            println!("  круг {p}: {cur:.0} DPS {mark}; раскладов {}, начал {}, проб {plays}, {:.0} с", s.weights.len(), olds.len(), t.elapsed().as_secs_f64());
            for x in list.into_iter().take(keep) {
                if !pool[k].contains(&x) {
                    pool[k].push(x);
                }
            }
            if idle == places.len() {
                println!("ни один круг больше не улучшается");
                break 'all;
            }
            if t.elapsed().as_secs_f64() > secs {
                println!("время вышло");
                break 'all;
            }
        }
    }
    let body: String = rot.iter().map(|r| unfold(&format!("{r};")) + "\n").collect();
    std::fs::write(format!("{out}.txt"), format!("{head}{active}\n{body}")).expect("write");
    let lines: String = pool.iter().enumerate().flat_map(|(k, v)| v.iter().enumerate().map(move |(i, x)| format!("p{}n{i}: {}\n", k + 1, unfold(&format!("{x};"))))).collect();
    std::fs::write(format!("{out}.pool"), lines).expect("write");
}
