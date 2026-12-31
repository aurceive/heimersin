//! Действия, из которых поиск собирает ротацию: список героя, запись строкой и обратно.

use std::sync::Arc;

use ananke::sim::eval::{Code, compile};
use ananke::sim::kits::falls;
use super::ready::{soft, unfold};
use ananke::gcsl;

/// Действие: кто (место в отряде, [`WAIT`] — ожидание), чем и входит ли в признак.
#[derive(Clone, Copy, Debug)]
pub struct Act {
    pub who: usize,
    pub what: &'static str,
    pub counts: bool,
}
pub const WAIT: usize = 9;

/// Лучи Сандроне: по одному, два… шесть ударов, короткий и до конца.
pub const BEAMS: [&str; 8] = [
    "charge[frames=1]",
    "charge[frames=61]",
    "charge[frames=121]",
    "charge[frames=181]",
    "charge[frames=241]",
    "charge[frames=301]",
    "charge[frames=361]",
    "charge",
];

/// Xianyun: one, two or three leaps and the plunge out of them.
const LEAPS: [&str; 3] = ["skill, high_plunge", "skill, skill, high_plunge", "skill, skill, skill, high_plunge"];

/// The plunge out of the high jump that Xianyun gives to the party for some time after her burst.
const DROP: &str = "jump, high_plunge";

/// Linnea: five presses in a row call the great crush, fewer of them bring nothing.
pub const CRUSH: &str = "skill, skill, skill, skill, skill";

/// Рывок, прыжок, шаг и заряженная — только у того, кто уже на поле.
pub fn stays(what: &str) -> bool {
    what.starts_with("jump,") || matches!(what.split('[').next(), Some("dash" | "jump" | "walk" | "charge" | "high_plunge"))
}

/// Действия героя. Новому герою — своя строка; без неё — общий набор.
pub fn moves(key: &str) -> Vec<(&'static str, bool)> {
    let mut v = vec![("attack:1", false), ("dash", false), ("jump", false), ("skill", true), ("burst", true)];
    match key {
        // чужая печать — номером владельца; свой номер убирает [`list_of`]
        "anastasya" => {
            v.extend([("skill[hold=1]", true), ("skill[unseal=1]", true), ("skill[unseal=2]", true), ("skill[unseal=3]", true), ("skill[unseal=4]", true)]);
        }
        "danica" => v = vec![("skill", true), ("burst", true), ("attack:1", false)],
        // луч: длина в кадрах, удар раз в секунду; без длины — пока не кончится расшифровка
        "sandrone" => v.extend(BEAMS.map(|b| (b, false))),
        "mitya" => v.extend([("skill[hold=1]", true), ("skill[recast=1]", false), ("charge", false)]),
        "faruzan" | "yelan" | "ororon" | "ganyu" | "kujousara" | "tighnari" | "chasca" | "jahoda" | "collei" | "lyney" | "gorou" => v.push(("aim", false)),
        // the piercing shot, or a short one that takes half as much energy
        "sethos" => v.extend([("aim", false), ("aim[hold=1]", false)]),
        // the charged skill gives a third particle
        "candace" => v.extend([("skill[hold=1]", true), ("charge", false)]),
        "lisa" => v.extend([("skill[hold=1]", true), ("charge", false)]),
        // gcsim has no charged attack of hers
        "dehya" => {}
        // the skill is only a leap, the hit is the plunge from it; gcsim has no charged attack of his
        "gaming" => {
            v.retain(|a| a.0 != "skill");
            v.push(("skill, low_plunge", true));
        }
        // a longer roll takes the field for too long; no charged attack in gcsim either
        "sayu" => v.push(("skill[short_hold=1]", true)),
        // a shot at the bunny blows it up three times as strong
        "amber" => v.extend([("aim", false), ("aim[bunny=1]", false)]),
        // gcsim has no charged attacks of theirs
        "kaveh" | "diluc" | "xinyan" | "freminet" => {}
        // a longer ride takes the field for too long
        "kirara" => v.extend([("skill[short_hold=1]", true), ("charge", false)]),
        // the held skill turns sigils or Grimheart into something better; no charged attack in gcsim
        "razor" | "eula" => v.push(("skill[hold=1]", true)),
        "yunjin" => v.extend([("skill[hold=1]", true), ("skill[hold=2]", true), ("charge", false)]),
        // a held photo marks for twelve seconds instead of six
        "charlotte" => v.extend([("skill[hold=1]", true), ("charge", false)]),
        // the held skill lifts him, and the only way down is the plunge
        "venti" => v.extend([("skill[hold=1], high_plunge", true), ("aim", false)]),
        // arrows with the bow, charged attacks with the blades
        "tartaglia" => v.extend([("aim", false), ("charge", false)]),
        // two paws, or five of a stronger shield
        "diona" => v.extend([("skill[hold=1]", true), ("aim", false)]),
        // the early charge only takes the debt, and a dash must follow it
        "arlecchino" => v.extend([("charge", false), (EARLY_CHARGE, false)]),
        // hers is the choice between the rings and the bike, and how long the charged attack on it lasts
        "mavuika" => v.extend([("skill[hold=1]", true), ("skill[recast=1]", false), ("charge", false), ("charge[final=1]", false), (CUT_DASH, false)]),
        // on the rope he goes towards the blind spot; there is nothing else to choose
        "kinich" => v = vec![("attack[direction=0]", false), ("dash", false), ("jump", false), ("skill", true), ("burst", true)],
        // she plunges only from the charged attack
        "varesa" => v.push(("charge, high_plunge", false)),
        // on the board momentum comes with movement, once in 42 frames: 43 frames of walking are two touches and 85 are three
        "mualani" => v.extend([("walk[f=43]", false), ("walk[f=85]", false), ("charge", false)]),
        // the held skill ends in the air, and the plunge from there is his cheapest way to a mirror
        "alhaitham" => v.extend([("skill[hold=1], low_plunge", true), ("charge", false)]),
        // she lands with a blow after the held skill; the second press of the skill gives the field to the next character
        "chiori" => v.extend([("skill[hold=1], low_plunge", true), ("charge", false)]),
        // a full charge, or one with three kindling arrows
        "yoimiya" => v.extend([("aim", false), ("aim[hold=4]", false)]),
        // a long shot pulls the shards of crystallize to her
        // the held skill leaves droplets, a dash takes them
        "luminehydro" => v.extend([("skill[hold=1]", true), ("dash[pickup_droplets=4]", false), ("charge", false)]),
        "luminepyro" => v.extend([("skill[hold=1]", true), ("charge", false)]),
        "lumineanemo" => v.extend([("skill[hold=1]", true), ("charge", false)]),
        // three blades leave the most amulets for the others to pick up
        "lumineelectro" => v.extend([("skill[hits=3]", true), ("charge", false)]),
        "luminegeo" => v.extend([("skill[short_hold=1]", true), ("charge", false)]),
        // the longest hold makes the bubble bigger and stronger; a dash takes the droplets it leaves
        "sigewinne" => v.extend([("skill[hold=1]", true), ("skill[hold=2]", true), ("dash[pickup_droplets=2]", false), ("aim", false)]),
        "navia" => v.push(("skill[hold=1]", false)),
        "linnea" => v.push((CRUSH, true)),
        "kachina" | "alyosha" | "zhongli" | "lauma" | "illuga" | "skirk" | "chevreuse" | "shenhe" | "lynette" | "mika" | "shikanoinheizou" => v.extend([("skill[hold=1]", true), ("charge", false)]),
        // held without dew, she slithers until there is some
        "nefer" => v.extend([("charge", false), ("charge[hold=150]", false)]),
        // held in the air, the skill lands with a plunge
        "ifa" => v.extend([("charge", false), ("skill[hold=1]", false)]),
        "varka" => v.extend([("charge", false), ("walk", false)]),
        // the plunge is only possible right after the skill, and nothing else is until then
        "kaedeharakazuha" => v.extend([("skill[hold=1]", true), ("high_plunge", false), ("charge", false)]),
        // two seconds of her dash leave a phantom; there is no jump out of it
        "mona" => {
            v.retain(|a| a.0 != "jump");
            v.extend([("charge", false), ("dash[f=101]", false)]);
        }
        // he only plunges from the high jump of his burst
        "xiao" => v.extend([("jump, high_plunge", false), ("charge", false)]),
        // one, two or three leaps, always ended by the plunge
        "xianyun" => {
            v.retain(|a| a.0 != "skill");
            v.extend(LEAPS.map(|l| (l, true)));
            v.push(("charge", false));
        }
        // recasting the skill moves Oz
        "fischl" => v.extend([("skill[recast=1]", false), ("aim", false)]),
        _ => v.push(("charge", false)),
    }
    v
}

/// Arlecchino's charged attack cut short as soon as it has taken the directives.
const EARLY_CHARGE: &str = "charge[early_cancel=1]";

/// Mavuika's dash on the bike cut short by the charged attack that must follow it.
const CUT_DASH: &str = "dash[charge_cancel=1]";

/// What must follow this action at once: Kazuha is in the air after his skill, Arlecchino can only dash after an early charge, and Mavuika who has cut a dash short must charge.
pub fn then(key: &str, what: &str) -> Option<&'static str> {
    match key {
        "kaedeharakazuha" if what.starts_with("skill") => Some("high_plunge"),
        "arlecchino" if what == EARLY_CHARGE => Some("dash"),
        "mavuika" if what == CUT_DASH => Some("charge"),
        _ => None,
    }
}

/// Измерен ли в gcsim шаг после обычной атаки. У этих героев нет (у Анастасии в игре «н1, шаг, н1» — 45–52 кадра, а не
/// 15, реестр А20): стоит то же число, что и до следующей атаки (у
/// Мити в режиме удержания — одно число до любого действия), а шаг ещё и сбрасывает серию — «выстрел, шаг, выстрел» выходит быстрее, чем в игре. Искать с ним нечестно.
pub fn walks(key: &str) -> bool {
    !["anastasya", "faruzan", "mitya", "yelan"].contains(&key)
}

pub fn code(p: &str) -> Arc<Code> {
    let p = unfold(p);
    compile(&gcsl::parse(&if p.is_empty() || p.ends_with([';', '}']) { p.clone() } else { format!("{p};") }).unwrap_or_else(|e| panic!("{p}: {e:?}")).1)
}

/// Действия круга, записанного строкой; `None` — в нём есть то, чего нет в списке.
pub fn actions(list: &[Act], names: &[String], text: &str) -> Option<Vec<u8>> {
    let find = |who: usize, what: &str| list.iter().position(|a| a.who == who && a.what == what).map(|a| a as u8);
    let mut out = vec![];
    for cmd in text.split(';').map(str::trim).filter(|c| !c.is_empty()) {
        if let Some(k) = cmd.strip_prefix("wait(").and_then(|c| c.strip_suffix(')')) {
            let mut k: u32 = k.parse().ok()?;
            for (n, what) in [(20, "wait(20)"), (5, "wait(5)")] {
                out.extend(std::iter::repeat_n(find(WAIT, what)?, (k / n) as usize));
                k %= n;
            }
            if k > 0 {
                return None;
            }
            continue;
        }
        let (who, rest) = cmd.split_once(' ')?;
        let who = match who {
            "tsaritsa" => "anastasya",
            "yae" => "yaemiko",
            x => x,
        };
        let who = names.iter().position(|n| n == who)?;
        let mut rest: Vec<&str> = rest.split(',').map(str::trim).collect();
        while !rest.is_empty() {
            // an action of several commands, like a charged attack that ends in a plunge
            let whole = |a: &Act| {
                let n = a.what.split(", ").count();
                (a.who == who && n > 1 && a.what.split(", ").eq(rest.iter().take(n).copied())).then_some(n)
            };
            if let Some((a, n)) = list.iter().enumerate().find_map(|(i, a)| Some((i as u8, whole(a)?))) {
                out.push(a);
                rest.drain(..n);
                continue;
            }
            let x = rest.remove(0);
            let (what, k) = x.split_once(':').map_or((x, 1), |(w, k)| (w, k.parse().unwrap_or(1)));
            let what = if what == "attack" { "attack:1" } else { what };
            // the search has no action that waits a while: it starts from the one that does not
            let what = match soft(what) {
                Some((w, f)) if f > 0 => &what[..=w.len()],
                _ => what,
            };
            out.extend(std::iter::repeat_n(find(who, what)?, k));
        }
    }
    Some(out)
}

/// Навык Анастасии, который снимает печать с героя на этом месте отряда.
pub const UNSEAL: [&str; 4] = ["skill[unseal=1]", "skill[unseal=2]", "skill[unseal=3]", "skill[unseal=4]"];

/// Список действий отряда; `more` — добавить к нему (`burst?`, `walk`), если герою нужно.
pub fn list_of(names: &[String], ready: bool, walks: impl Fn(&str) -> bool, waits: bool) -> Vec<Act> {
    let of = |n: &str| {
        let mut v = moves(n);
        v.retain(|a| UNSEAL.iter().position(|u| *u == a.0).is_none_or(|k| k < names.len() && names[k] != n));
        if ready {
            v.push(("burst?", true));
        }
        if walks(n) && !v.iter().any(|a| a.0 == "walk") {
            v.push(("walk", false));
        }
        if names.iter().any(|n| n == "xianyun") && falls::of(n).is_some() && !v.iter().any(|a| a.0 == DROP) {
            v.push((DROP, false));
        }
        v
    };
    let own = names.iter().enumerate().flat_map(|(who, n)| of(n).into_iter().map(move |(what, counts)| Act { who, what, counts }));
    let pause = ["wait(5)", "wait(20)"].map(|what| Act { who: WAIT, what, counts: false });
    own.chain(pause.into_iter().filter(|_| waits)).collect()
}

/// Код каждого действия списка.
pub fn codes(list: &[Act], names: &[String]) -> Vec<Arc<Code>> {
    list.iter().map(|a| code(&if a.who == WAIT { a.what.to_string() } else { format!("{} {}", names[a.who], a.what) })).collect()
}

/// Программа круга: подряд идущие действия одного героя — одной командой, атаки — числом.
pub fn text(list: &[Act], names: &[String], path: &[u8]) -> String {
    let mut out: Vec<(usize, Vec<(&str, u32)>)> = vec![];
    for &a in path {
        let Act { who, what, .. } = list[a as usize];
        if who == WAIT {
            let k: u32 = what[5..what.len() - 1].parse().expect("wait(n)");
            match out.last_mut() {
                Some((WAIT, l)) => l[0].1 += k,
                _ => out.push((WAIT, vec![("wait", k)])),
            }
            continue;
        }
        if out.last().is_none_or(|l| l.0 != who) {
            out.push((who, vec![]));
        }
        let l = &mut out.last_mut().unwrap().1;
        match (what, l.last_mut()) {
            ("attack:1", Some((w, k))) if *w == "attack" => *k += 1,
            ("attack:1", _) => l.push(("attack", 1)),
            _ => l.push((what, 0)),
        }
    }
    let one = |(w, k): &(&str, u32)| if *k > 0 { format!("{w}:{k}") } else { w.to_string() };
    let cmd = |(who, l): &(usize, Vec<(&str, u32)>)| {
        let l = l.iter().map(one).collect::<Vec<_>>().join(", ");
        if *who == WAIT { format!("wait({})", l.trim_start_matches("wait:")) } else { format!("{} {l}", names[*who]) }
    };
    out.iter().map(cmd).collect::<Vec<_>>().join("; ")
}
