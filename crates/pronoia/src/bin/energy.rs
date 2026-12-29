//! Энергия ротации: в каких кругах герой делает взрыв и сколько ВЭ ему на это дать.
//!
//! `energy ротация.txt -o out [-energy от,до,k] [-check k] [-keep n] [-starts n]`
//!
//! Порядок людей: ротация без оглядки на энергию, потом энергия, потом остальные статы. Ротация — конфиг,
//! где после `active` каждая строка — один круг; взрывы стоят там, где их хотелось бы. У каждого
//! героя перебираются все наборы кругов со взрывом (2⁶) вместе с ВЭ: 0–10 свободных роллов, пески ВЭ
//! и 0–8 роллов с ними. Роллы на ВЭ уходят из худших статов ([`Art::with_er`]). Взрыв, на который не
//! хватило энергии, бой ждёт, и это само снижает DPS, поэтому отдельного порога ВЭ не нужно. Ещё один
//! выбор — взрыв по готовности во всех кругах: он нужен, когда энергия случайна.
//!
//! Все варианты героя играются на четверти раскладов, лучшая двадцатая часть — на всех.
//!
//! Герои подбираются по одному, пока DPS растёт, с нескольких начал: все взрывы, ни одного, через
//! круг, у каждого героя в отдельности (`-starts` — сколько первых из них, обычно 3). Доказательства нет. Лучшие `-keep` разных ответов — `out1.txt`, …;
//! остальные статы после этого — дело `artsearch`.
//!
//! Без взрыва пустой выход превращается в одну обычную атаку (Данике хватает и её: навык она делает при
//! выходе), а печати Анастасии без взрыва снимать нечего — эти навыки тоже уходят.

use std::time::Instant;

use pronoia::search::measure::{FAILED, Measure, SEARCH_SEED};
use pronoia::search::ready::{fold, unfold};
use pronoia::build::{Art, TeamConfig};
use rayon::prelude::*;

/// Что решено для героя: круги со взрывом (биты), роллы ВЭ и пески ВЭ.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Pick {
    bursts: u32,
    /// Взрыв по готовности.
    ready: bool,
    er: u8,
    sands: bool,
}

/// Имя героя в программе; в артефактах конфига он может быть записан иначе.
fn same(a: &str, b: &str) -> bool {
    let full = |x: &str| match x {
        "tsaritsa" => "anastasya".to_string(),
        "yae" => "yaemiko".to_string(),
        x => x.to_string(),
    };
    full(a) == full(b)
}

/// Круг `k` без взрывов тех, кому они в нём не положены.
fn round(line: &str, k: usize, names: &[String], picks: &[Pick]) -> String {
    let mut out = String::new();
    for cmd in line.split(';').map(str::trim).filter(|c| !c.is_empty()) {
        let Some((who, acts)) = cmd.split_once(' ') else {
            out += &format!("{cmd}; ");
            continue;
        };
        let pick = names.iter().position(|n| same(n, who)).map(|i| picks[i]);
        let on = pick.is_none_or(|p| p.bursts >> k & 1 == 1);
        let mut v: Vec<&str> = acts.split(',').map(str::trim).collect();
        if pick.is_some_and(|p| p.ready) {
            v.iter_mut().filter(|a| **a == "burst").for_each(|a| *a = "burst?");
        }
        if !on {
            v.retain(|a| *a != "burst" && *a != "burst?" && !a.starts_with("skill[unseal"));
        }
        if v.is_empty() {
            v.push("attack:1");
        }
        out += &format!("{who} {}; ", v.join(", "));
    }
    unfold(out.trim_end())
}

struct Task {
    team: TeamConfig,
    arts: Vec<Art>,
    names: Vec<String>,
    /// Конфиг до кругов и сами круги.
    lines: Vec<String>,
    m: Measure,
}

impl Task {
    fn text(&self, p: &[Pick]) -> String {
        let arts: Vec<Art> = self.arts.iter().zip(p).map(|(a, p)| a.with_er(p.er, p.sands)).collect();
        let body: String = self.lines.iter().enumerate().map(|(k, l)| round(l, k, &self.names, p) + "\n").collect();
        self.team.text(&arts) + &body
    }

    fn score(&self, p: &[Pick]) -> f64 {
        self.score_on(&self.m, p)
    }

    fn score_on(&self, m: &Measure, p: &[Pick]) -> f64 {
        m.fight(&self.text(p)).map_or(FAILED, |f| m.score(f))
    }

    /// Круги, где у героя в ротации вообще есть взрыв.
    fn wanted(&self, i: usize) -> u32 {
        let has = |l: &String| l.split(';').filter_map(|c| c.trim().split_once(' ')).any(|(w, a)| same(&self.names[i], w) && a.split(',').any(|x| x.trim().trim_end_matches('?') == "burst"));
        self.lines.iter().enumerate().filter(|x| has(x.1)).map(|x| 1 << x.0).sum()
    }

    fn climb(&self, mut p: Vec<Pick>) -> (f64, Vec<Pick>) {
        let few = Measure { rolls: self.m.rolls[..self.m.rolls.len().div_ceil(4)].to_vec(), ..self.m.clone() };
        let mut best = self.score(&p);
        let mut idle = 0;
        for i in (0..p.len()).cycle() {
            let want = self.wanted(i);
            let masks = (0..=want).filter(|b| b & !want == 0);
            let er = (0..=10).map(|e| (e, false)).chain((0..=8).map(|e| (e, true)));
            let er: Vec<(u8, bool)> = er.collect();
            let all: Vec<Pick> = masks.flat_map(|bursts| er.iter().flat_map(move |&(er, sands)| [false, true].map(|ready| Pick { bursts, ready, er, sands }))).filter(|x| !x.ready || x.bursts == want).collect();
            let with = |m: &Measure, x: Pick| {
                let mut q = p.clone();
                q[i] = x;
                (self.score_on(m, &q), x)
            };
            let mut first: Vec<(f64, Pick)> = all.into_par_iter().map(|x| with(&few, x)).collect();
            first.sort_by(|a, b| b.0.total_cmp(&a.0));
            let n = if few.rolls.len() == self.m.rolls.len() { 1 } else { 20.max(first.len() / 20) };
            let r = first[..n.min(first.len())].par_iter().map(|x| with(&self.m, x.1));
            let r = r.max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
            if r.0 > best * (1.0 + 1e-9) || best == FAILED && r.0 > FAILED {
                (best, p[i]) = r;
                idle = 1;
            } else {
                idle += 1;
            }
            if idle >= p.len() {
                break;
            }
        }
        (best, p)
    }

    fn show(&self, p: &[Pick]) -> String {
        let one = |(n, p): (&String, &Pick)| {
            let b: String = (0..self.lines.len()).map(|k| if p.bursts >> k & 1 == 0 { '·' } else if p.ready { '?' } else { 'В' }).collect();
            format!("{n} {b} ВЭ {}{}", if p.sands { "пески+" } else { "" }, p.er)
        };
        self.names.iter().zip(p).map(one).collect::<Vec<_>>().join("  ")
    }
}

fn main() {
    ananke::init_threads();
    let (mut files, mut out, mut energy, mut check, mut keep) = (vec![], None, (480i64, 720i64, 4u32), 300u32, 3usize);
    let mut count = 3usize;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut val = || args.next().unwrap_or_else(|| panic!("{a} needs a value"));
        match a.as_str() {
            "-o" => out = Some(val()),
            "-energy" => {
                let v: Vec<i64> = val().split(',').map(|x| x.parse().expect("-energy")).collect();
                energy = (v[0], v[1], v[2] as u32);
            }
            "-check" => check = val().parse().expect("-check"),
            "-starts" => count = val().parse().expect("-starts"),
            "-keep" => keep = val().parse().expect("-keep"),
            _ => files.push(a),
        }
    }
    let out = out.expect("-o");
    let src = std::fs::read_to_string(&files[0]).expect("read rotation");
    let at = src.lines().position(|l| l.starts_with("active")).expect("active");
    let head: String = src.lines().take(at + 1).map(|l| format!("{l}\n")).collect();
    let lines: Vec<String> = src.lines().skip(at + 1).map(|l| fold(l.trim())).filter(|l| !l.is_empty()).collect();
    assert!(lines.len() <= 8 && !lines.iter().any(|l| l.contains('{')), "one line — one round, no conditions");
    let (team, arts) = TeamConfig::parse(&head).expect("builds");
    let names: Vec<String> = team.at.iter().map(|x| x.0.clone()).collect();
    let m = Measure::new(2400 * lines.len() as i32, lines.len() as u32).energy(energy.0, energy.1, energy.2, SEARCH_SEED);
    let t = Task { team, arts, names, lines, m };
    let clock = Instant::now();
    let n = t.names.len();
    let full: Vec<Pick> = (0..n).map(|i| Pick { bursts: t.wanted(i), ready: false, er: 6, sands: true }).collect();
    let set = |f: &dyn Fn(usize) -> u32| -> Vec<Pick> { (0..n).map(|i| Pick { bursts: full[i].bursts & f(i), ready: false, er: 4, sands: false }).collect() };
    let mut starts = vec![full.clone(), set(&|_| 0), set(&|_| 0b101010), set(&|_| 0b010100)];
    starts.extend((0..n).map(|i| set(&move |j| if i == j { !1 } else { 0 })));
    let mut found: Vec<(f64, Vec<Pick>)> = vec![];
    for (k, s) in starts.into_iter().take(count).enumerate() {
        let r = t.climb(s);
        println!("начало {}: {:.0}  {}  ({:.0} с)", k + 1, r.0, t.show(&r.1), clock.elapsed().as_secs_f64());
        if !found.iter().any(|x| x.1 == r.1) {
            found.push(r);
        }
    }
    found.retain(|x| x.0 > FAILED);
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    let c = t.m.check(check);
    for (k, (v, p)) in found.iter().take(keep).enumerate() {
        let s = c.stats(&c.fight(&t.text(p)).expect("fight"));
        println!("{out}{}: {v:.0}; {check} других раскладов {:.0} ± {:.0}, все круги в {}", k + 1, s.mean, s.se, s.whole);
        std::fs::write(format!("{out}{}.txt", k + 1), t.text(p)).expect("write");
    }
}
