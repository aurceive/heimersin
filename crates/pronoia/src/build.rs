//! Сборка артефактов персонажа по KQMS и её запись строками `add stats` конфига.

use ananke::sim::types::st;

use crate::kqms::{CIRCLET, FIXED, FLOWER, FREE, GOBLET, PLUME, SANDS, SUBS, main_value, sub};

/// Основные статы песков, кубка и короны (номера в [`SANDS`], [`GOBLET`], [`CIRCLET`]) и
/// свободные роллы по сабстатам [`SUBS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Art {
    pub sands: u8,
    pub goblet: u8,
    pub circlet: u8,
    pub free: [u8; 10],
}

impl Art {
    pub fn mains(&self) -> [&'static str; 5] {
        [FLOWER.0, PLUME.0, SANDS[self.sands as usize], GOBLET[self.goblet as usize], CIRCLET[self.circlet as usize]]
    }

    /// Сколько свободных роллов можно в сабстат `i`: по 2 на предмет, где он не основной.
    pub fn cap(&self, i: usize) -> u8 {
        let k = SUBS[i].0;
        2 * self.mains().iter().filter(|&&m| m != k).count() as u8
    }

    pub fn valid(&self) -> bool {
        self.free.iter().map(|&x| x as u32).sum::<u32>() == FREE as u32 && (0..10).all(|i| self.free[i] <= self.cap(i))
    }

    /// Строки `add stats`: основные статы и сабстаты.
    pub fn lines(&self, name: &str) -> (String, String) {
        let m = self.mains();
        let main = format!(
            "{name} add stats {}={} {}={} {}={} {}={} {}={};",
            m[0],
            FLOWER.1,
            m[1],
            PLUME.1,
            m[2],
            main_value(m[2]),
            m[3],
            main_value(m[3]),
            m[4],
            main_value(m[4])
        );
        let subs: Vec<String> = SUBS.iter().enumerate().map(|(i, (k, r))| format!("{k}={r}*{}", FIXED + self.free[i])).collect();
        (main, format!("{name} add stats {};", subs.join(" ")))
    }

    /// Разбор пары строк `add stats` (основные статы, потом сабстаты), как в конфигах user.
    pub fn parse(main: &str, subs: &str) -> Result<Art, String> {
        let toks = |l: &str| -> Vec<(String, f64)> {
            let body = l.split("add stats").nth(1).unwrap_or("").split(['#', ';']).next().unwrap_or("");
            body.split_whitespace()
                .filter_map(|t| {
                    let (k, v) = t.split_once('=')?;
                    let (a, n) = v.split_once('*').map_or((v, 1.0), |(a, n)| (a, n.parse().unwrap()));
                    Some((k.to_string(), a.parse::<f64>().ok()? * n))
                })
                .collect()
        };
        let m = toks(main);
        if m.len() != 5 || m[0].0 != FLOWER.0 || m[1].0 != PLUME.0 {
            return Err(format!("main stats: {main}"));
        }
        let pos = |list: &[&str], k: &str| list.iter().position(|&x| x == k).map(|x| x as u8).ok_or(format!("main stat {k}"));
        let mut a = Art { sands: pos(&SANDS, &m[2].0)?, goblet: pos(&GOBLET, &m[3].0)?, circlet: pos(&CIRCLET, &m[4].0)?, free: [0; 10] };
        let mut n = [0f64; 10];
        for (k, v) in toks(subs) {
            let i = sub(&k).ok_or(format!("substat {k}"))?;
            n[i] += v / SUBS[i].1;
        }
        for i in 0..10 {
            let r = n[i].round();
            if (n[i] - r).abs() > 1e-6 || r < FIXED as f64 {
                return Err(format!("substat {}: {} rolls", SUBS[i].0, n[i]));
            }
            a.free[i] = r as u8 - FIXED;
        }
        if !a.valid() {
            return Err(format!("not a KQMS build: {a:?}"));
        }
        Ok(a)
    }

    /// Сборка с `k` свободными роллами ВЭ и песками ВЭ, если `sands` (иначе пески ВЭ меняются на
    /// атаку): лишние роллы — в крит. шанс, крит. урон, атаку; недостающие — оттуда же в обратном порядке.
    pub fn with_er(&self, k: u8, sands: bool) -> Art {
        let i = |s: &str| sub(s).expect("substat");
        let (er, order) = (i("er"), ["cr", "cd", "atk%", "atk", "em", "hp%", "hp", "def%", "def"].map(i));
        let mut b = *self;
        if sands != (SANDS[b.sands as usize] == "er") {
            b.sands = SANDS.iter().position(|s| *s == if sands { "er" } else { "atk%" }).expect("sands") as u8;
        }
        b.free[er] = 0;
        // при смене песков предел мог уменьшиться
        (0..10).for_each(|j| b.free[j] = b.free[j].min(b.cap(j)));
        b.free[er] = k;
        let sum = |b: &Art| b.free.iter().sum::<u8>();
        while sum(&b) > FREE {
            let j = *order.iter().rev().find(|&&j| b.free[j] > 0).expect("rolls");
            b.free[j] -= 1;
        }
        while sum(&b) < FREE {
            let j = *order.iter().find(|&&j| b.free[j] < b.cap(j)).expect("room");
            b.free[j] += 1;
        }
        b
    }

    /// Случайная сборка по KQMS: основные статы и свободные роллы наугад.
    pub fn random(seed: u64) -> Art {
        let mut x = seed;
        let mut next = |n: usize| {
            x = ananke::sim::data::mix(x.wrapping_add(0x9E37_79B9_7F4A_7C15));
            (x % n as u64) as usize
        };
        let mut a = Art { sands: next(SANDS.len()) as u8, goblet: next(GOBLET.len()) as u8, circlet: next(CIRCLET.len()) as u8, free: [0; 10] };
        let mut left = FREE;
        while left > 0 {
            let i = next(10);
            if a.free[i] < a.cap(i) {
                a.free[i] += 1;
                left -= 1;
            }
        }
        a
    }

    /// Ходы от сборки: свободный ролл из одного сабстата в другой; смена основного стата (лишние роллы, если их
    /// больше предела, — в один сабстат, все варианты).
    pub fn moves(&self) -> Vec<Art> {
        let a = self;
        let mut out = Vec::new();
        for i in 0..10 {
            for j in 0..10 {
                if i != j && a.free[i] > 0 && a.free[j] < a.cap(j) {
                    let mut b = *a;
                    b.free[i] -= 1;
                    b.free[j] += 1;
                    out.push(b);
                }
            }
        }
        let mut mains = Vec::new();
        for s in 0..SANDS.len() as u8 {
            mains.push(Art { sands: s, ..*a });
        }
        for g in 0..GOBLET.len() as u8 {
            mains.push(Art { goblet: g, ..*a });
        }
        for c in 0..CIRCLET.len() as u8 {
            mains.push(Art { circlet: c, ..*a });
        }
        for m in mains {
            if m == *a {
                continue;
            }
            if m.valid() {
                out.push(m);
                continue;
            }
            // лишние роллы — в один сабстат, где есть место
            let mut base = m;
            let mut extra = 0;
            for i in 0..10 {
                let c = base.cap(i);
                if base.free[i] > c {
                    extra += base.free[i] - c;
                    base.free[i] = c;
                }
            }
            for j in 0..10 {
                let mut b = base;
                if b.free[j] + extra <= b.cap(j) {
                    b.free[j] += extra;
                    out.push(b);
                }
            }
        }
        out
    }

    /// Статы от артефактов: номер стата в ананке и сколько он прибавляет.
    pub fn stats(&self) -> [f64; ananke::stats::FULL_STATS] {
        let at = |k: &str| match k {
            "hp" => st::HP,
            "hp%" => st::HPP,
            "atk" => st::ATK,
            "atk%" => st::ATKP,
            "def" => st::DEF,
            "def%" => st::DEFP,
            "em" => st::EM,
            "er" => st::ER,
            "cr" => st::CR,
            "cd" => st::CD,
            "heal" => st::HEAL,
            "pyro%" => st::PYROP,
            "hydro%" => st::HYDROP,
            "cryo%" => st::CRYOP,
            "electro%" => st::ELECTROP,
            "anemo%" => st::ANEMOP,
            "geo%" => st::GEOP,
            "phys%" => st::PHYP,
            "dendro%" => st::DENDROP,
            _ => panic!("not a stat: {k}"),
        };
        let mut v = [0.0; ananke::stats::FULL_STATS];
        let m = self.mains();
        v[at(m[0])] += FLOWER.1;
        v[at(m[1])] += PLUME.1;
        for k in &m[2..] {
            v[at(k)] += main_value(k);
        }
        for (i, (k, r)) in SUBS.iter().enumerate() {
            v[at(k)] += r * (FIXED + self.free[i]) as f64;
        }
        v
    }

    /// Короткая запись: основные статы и свободные роллы.
    pub fn show(&self) -> String {
        let m = self.mains();
        let f: Vec<String> = (0..10).filter(|&i| self.free[i] > 0).map(|i| format!("{}+{}", SUBS[i].0, self.free[i])).collect();
        format!("{}/{}/{} {}", m[2], m[3], m[4], f.join(" "))
    }
}

/// Конфиг с артефактами отряда: на месте строк `add stats` каждого героя — его сборка.
pub struct TeamConfig {
    /// Строки конфига.
    pub lines: Vec<String>,
    /// У каждого героя: имя в конфиге и номера строк основных статов и сабстатов.
    pub at: Vec<(String, usize, usize)>,
    /// Characters whose stats are not a KQMS build, with the reason: their lines stay as written, and their [`Art`] is a
    /// mere placeholder.
    pub fixed: Vec<Option<String>>,
}

impl TeamConfig {
    /// Every character must have a KQMS build.
    pub fn parse(src: &str) -> Result<(TeamConfig, Vec<Art>), String> {
        let (team, arts) = TeamConfig::mixed(src);
        match team.fixed.iter().flatten().next() {
            Some(e) => Err(e.clone()),
            None => Ok((team, arts)),
        }
    }

    /// Characters may also have any other stats, such as those of real artifacts.
    pub fn mixed(src: &str) -> (TeamConfig, Vec<Art>) {
        let lines: Vec<String> = src.lines().map(String::from).collect();
        let mut of: Vec<(String, Vec<usize>)> = Vec::new();
        for (i, l) in lines.iter().map(|l| l.trim()).enumerate() {
            if let Some((name, _)) = l.split_once(" add stats ").filter(|_| !l.starts_with(['#', '/'])) {
                match of.iter_mut().find(|x| x.0 == name) {
                    Some(x) => x.1.push(i),
                    None => of.push((name.to_string(), vec![i])),
                }
            }
        }
        let (mut at, mut arts, mut fixed) = (vec![], vec![], vec![]);
        for (name, v) in of {
            let art = match v[..] {
                [i, j] => Art::parse(lines[i].trim(), lines[j].trim()),
                _ => Err(format!("{name}: {} lines of stats instead of two", v.len())),
            };
            at.push((name, v[0], v[v.len() - 1]));
            fixed.push(art.as_ref().err().cloned());
            arts.push(art.unwrap_or(Art { sands: 0, goblet: 0, circlet: 0, free: [FREE / 10; 10] }));
        }
        (TeamConfig { lines, at, fixed }, arts)
    }

    pub fn text(&self, arts: &[Art]) -> String {
        let mut l = self.lines.clone();
        for (((name, a, b), art), _) in self.at.iter().zip(arts).zip(&self.fixed).filter(|x| x.1.is_none()) {
            let (m, s) = art.lines(name);
            l[*a] = m;
            l[*b] = s;
        }
        l.join("\n") + "\n"
    }
}
