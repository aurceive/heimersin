//! Условия теоретических отрядов (docs/decisions.md, docs/v1.md): одни для всех и проверяются программой.

use std::collections::BTreeMap;

use ananke::gcsl;
use pronoia::gear;
use pronoia::search::polish::even;
use serde::{Deserialize, Serialize};

use crate::catalog::{CATALOG, character_name, team_key};
use crate::model::{Model, ROUNDS, TOP};

/// Стандартные пятизвёздочные: базовая линия с2.
const STANDARD: [&str; 8] = ["jean", "diluc", "mona", "keqing", "qiqi", "tighnari", "dehya", "yumemizukimizuki"];
/// The event "To Temper Thyself and Journey Far" («Долгий путь совершенства»): C1. Its ranking of the cycle of 2 November 2026 is these
/// 26 and the eight standard ones (docs/decisions.md).
const EVENT: [&str; 26] = [
    "klee", "albedo", "nilou", "baizhu", "hutao", "yaemiko", "xiao", "kamisatoayaka", "shenhe", "ganyu", "wanderer", "cyno", "aratakiitto",
    "sangonomiyakokomi", "kamisatoayato", "yoimiya", "tartaglia", "eula", "lyney", "wriothesley", "navia", "xianyun", "chiori", "sigewinne",
    "clorinde", "emilie",
];

/// Созвездие героя на базовой линии.
pub fn baseline(key: &str) -> i64 {
    let four = CATALOG.characters.get(key).is_some_and(|h| h.rarity == 4);
    if four || team_key(key) != key || key.starts_with("traveler") {
        6
    } else if STANDARD.contains(&key) {
        2
    } else {
        EVENT.contains(&key) as i64
    }
}

/// Уровень отряда: у кого созвездие не как на базовой линии. Пусто — базовая линия.
pub type Level = BTreeMap<String, i64>;

pub fn level(m: &Model) -> Level {
    m.characters.iter().filter(|h| h.cons != baseline(&h.key)).map(|h| (team_key(&h.key), h.cons)).collect()
}

/// Энергия: обычная (полная на старте, частица врага раз в 480–720 кадров) или без неё.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Energy {
    Usual,
    None,
}

impl Energy {
    pub fn of(m: &Model) -> Energy {
        if m.dry { Energy::None } else { Energy::Usual }
    }
}

/// Что в отряде не по условиям; пусто — всё соблюдено. Созвездия не проверяются: другие — это другой [`Level`].
pub fn problems(m: &Model) -> Vec<String> {
    let mut out = vec![];
    if m.characters.is_empty() || m.characters.len() > 4 {
        out.push(format!("в отряде {} персонажей, а должно быть от одного до четырёх", m.characters.len()));
    }
    if m.hp {
        out.push("здоровье врага убывает, а в базе оно всегда полное".into());
    }
    for h in &m.characters {
        let who = character_name(&h.key);
        if h.talents != [10; 3] {
            out.push(format!("{who}: таланты {}/{}/{}, а должны быть 10/10/10", h.talents[0], h.talents[1], h.talents[2]));
        }
        if !(0..=6).contains(&h.cons) {
            out.push(format!("{who}: созвездия с{} не бывает", h.cons));
        }
        if !h.off.is_empty() {
            out.push(format!("{who}: выключены усиления ({}), а в базе они у всех", h.off.join(", ")));
        }
        let name = CATALOG.weapons.get(&h.weapon).map_or(h.weapon.as_str(), |w| w.name.as_str());
        match gear::WEAPONS.iter().find(|w| w.0 == h.weapon) {
            Some(w) => {
                if h.refine != w.1 {
                    out.push(format!("{who}: «{name}» R{}, а доступно R{}", h.refine, w.1));
                }
                let n = m.characters.iter().filter(|x| x.weapon == h.weapon).count();
                if w.2 && n > 1 && m.characters.iter().find(|x| x.weapon == h.weapon).is_some_and(|x| x.key == h.key) {
                    out.push(format!("«{name}» одно на отряд, а надето у {n} персонажей"));
                }
            }
            None if CATALOG.weapons.get(&h.weapon).is_some_and(|w| w.rarity == 5) => out.push(format!("{who}: пятизвёздочное «{name}» недоступно")),
            None => out.push(format!("{who}: для «{name}» ещё не записано, доступно ли оно")),
        }
        // стаки «Меча драконьей кости» набраны, остальное оружие — без особых условий
        let usual = if h.weapon == "serpentspine" { h.params.get("stacks") == Some(&5) && h.params.len() == 1 } else { h.params.is_empty() };
        if !usual {
            out.push(format!("{who}: у «{name}» особые условия {:?}", h.params));
        }
        let mut sets: Vec<i64> = h.sets.iter().map(|s| s.count).collect();
        sets.sort();
        if !matches!(sets[..], [4] | [2, 2] | [2] | []) {
            out.push(format!("{who}: наборы {sets:?}, а бывает 4 предмета, 2 + 2, 2 или ничего"));
        }
        if h.level != TOP {
            out.push(format!("{who}: уровень {}, а должен быть 90", h.level[0]));
        }
        if h.arm != TOP {
            out.push(format!("{who}: уровень оружия {}, а должен быть 90", h.arm[0]));
        }
        if h.own.is_some() {
            out.push(format!("{who}: артефакты записаны не по KQMS"));
        }
        let n: u32 = h.free.iter().map(|&x| x as u32).sum();
        if n != 20 {
            out.push(format!("{who}: свободных бросков {n}, а должно быть 20"));
        }
    }
    if m.rounds.len() != ROUNDS || m.rounds.iter().any(|c| c.trim().is_empty()) {
        out.push(format!("в ротации должно быть ровно {ROUNDS} кругов"));
    } else if !even(&m.rounds) {
        out.push("круги со второго по шестой должны быть одинаковыми: отличаться может только первый".into());
    }
    out
}

/// То же для конфига gcsim: ещё уровни, враг, энергия и правила боя.
pub fn check(src: &str) -> Result<Model, Vec<String>> {
    let m = Model::parse(src).map_err(|e| vec![e])?;
    let mut out = problems(&m);
    let (cfg, _) = gcsl::parse(src).map_err(|e| vec![e.to_string()])?;
    for c in &cfg.characters {
        let who = character_name(&c.key);
        if c.params.iter().any(|(k, v)| (k.as_str(), *v) != ("start_energy", 0)) || !c.set_params.values().all(|p| p.is_empty()) {
            out.push(format!("{who}: особые параметры в конфиге"));
        }
    }
    let mut plain = m.clone();
    // нужен только общий заголовок, поэтому круги — какие есть
    plain.rounds = vec![format!("{} skill", m.characters[0].key); ROUNDS];
    if let Ok((std, _)) = plain.text().and_then(|t| gcsl::parse(&t).map_err(|e| e.to_string())) {
        // HP врага на урон не влияет, лишь бы он не умер: в стандарте KQM миллиард, у нас сто
        let mine = |c: &gcsl::config::Config| {
            let t: Vec<_> = c.targets.iter().map(|t| gcsl::config::Target { hp: if t.hp >= 999_999_999.0 { 0.0 } else { t.hp }, ..t.clone() }).collect();
            (t, c.player_pos, c.hurt.clone())
        };
        if mine(&cfg) != mine(&std) {
            out.push("враг или его место не стандартные".into());
        }
        let rules = |c: &gcsl::config::Config| (c.settings.hitlag, c.settings.defhalt, c.settings.ignore_burst_energy, c.settings.delays.clone());
        if rules(&cfg) != rules(&std) {
            out.push("правила боя не стандартные: задержка смены 12 кадров, хитлаг включён".into());
        }
        // 480–720 и 600 — одно и то же условие: сроки всё равно разыгрываются в расчёте
        let same = cfg.energy.active && std.energy.active && !cfg.energy.once && cfg.energy.amount == std.energy.amount && matches!((cfg.energy.start, cfg.energy.end), (480, 720) | (600, 601));
        if cfg.energy != std.energy && !same {
            out.push("энергия от врага не стандартная: частица раз в 600 кадров или совсем без энергии".into());
        }
    }
    if out.is_empty() { Ok(m) } else { Err(out) }
}
