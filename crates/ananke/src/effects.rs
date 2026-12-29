//! Библиотека эффектов: баффы, дебаффы и статусы отряда как данные того же уровня, что
//! характеристики и кадры (`data/effects/*.toml`).
//!
//! Запись — эффект: откуда он, что его включает, при каких условиях, кому и что даёт, на сколько,
//! как обновляется, и откуда это известно (код, текст игры, замер в игре, gcsim, данные игры).
//! Сюда же — то, чего не видно из кода: общие бюджеты (крит. урон a1 Анастасии делят все без
//! печати), исключающие выборы (любовь или честь), роли героев.
//!
//! Способности и требования: герой (`capability`) и его удары (`apply` — нанесения стихий)
//! дают способности (`enable:stellar_conduct`, `apply:cryo`, `apply:electro:offfield`, ...), эффект
//! требует их (`requires`) и сам может дать новую (`provides`, например `field:polestar`). По
//! составу отряда отсюда видно, какие эффекты ему доступны вообще ([`resolve`]).
//!
//! Проверяемые боем поля — ключ модификатора в ananke (`id`), кому он достаётся (`target`), срок
//! (`duration`), величины (`give`) и нанесения стихий; сверку делает программа `effects`.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

/// Файл библиотеки: эффекты, исключающие выборы, роли.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    #[serde(default)]
    pub effect: Vec<Effect>,
    #[serde(default)]
    pub exclusive: BTreeMap<String, Exclusive>,
    #[serde(default)]
    pub role: BTreeMap<String, Vec<String>>,
    /// Словарь действий героя для генератора кусочков: действия gcsim без имени героя
    /// (`attack:3`, `skill[hold=1]`, `burst`, `dash`); `$other` — номер другого героя в конфиге
    /// (с 1), разворачивается во все.
    #[serde(default)]
    pub actions: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub capability: Vec<Capability>,
    #[serde(default)]
    pub apply: Vec<Apply>,
}

/// Способность героя, которая не сводится к нанесению стихии: например, `enable:stellar_conduct`
/// — сверхпроводимость в отряде становится звёздной проводимостью.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Capability {
    pub char: String,
    pub provides: Vec<String>,
    /// Чем: талант, пассив.
    pub via: String,
    pub evidence: Evidence,
}

/// Нанесение стихии ударом героя: способность `abil`, стихия, сила; `offfield` — бывает, пока
/// герой не на поле (тотемы, двойник). Даёт способности `apply:<стихия>` и
/// `apply:<стихия>:<onfield|offfield>`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Apply {
    pub char: String,
    pub abil: String,
    pub element: String,
    pub durability: f64,
    pub offfield: bool,
    #[serde(default)]
    pub onfield: bool,
    pub evidence: Evidence,
    #[serde(default)]
    pub note: Option<String>,
}

impl Apply {
    pub fn provides(&self) -> Vec<String> {
        let mut v = vec![format!("apply:{}", self.element)];
        if self.offfield {
            v.push(format!("apply:{}:offfield", self.element));
        }
        if self.onfield {
            v.push(format!("apply:{}:onfield", self.element));
        }
        v
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Effect {
    /// Ключ модификатора или статуса в ananke; эффект без модификатора — со знаком `~`.
    pub id: String,
    pub name: String,
    /// Откуда: `char:<герой>:<талант>`, `set:<сет>:<число>`, `weapon:<оружие>`, `team:<что>`.
    pub source: String,
    /// Чей это эффект: герой, а у сетов и оружия — носитель (по умолчанию из `source`); `team` —
    /// эффект отряда (поле, реакции, резонанс).
    #[serde(default)]
    pub owner: Option<String>,
    pub trigger: Trigger,
    /// Кому: `owner`, `team`, `others`, `unsealed`, `enemy`, `field`, `active`.
    pub target: String,
    /// Что даёт: стат → число или формула (`"0.12 + 0.12*k/(4-k)"`); у бонуса реакций — `filter`.
    #[serde(default)]
    pub give: BTreeMap<String, toml::Value>,
    /// К каким ударам: `stellar`, `stellar_conduct`, `elemental_art`, `superconduct`, ...
    #[serde(default)]
    pub filter: Option<String>,
    /// Кадров; −1 — пока действует источник или навсегда.
    pub duration: i32,
    /// `reset` — срок заново, `extend` — продлевается, `stack` — стаки, `none` — не обновляется.
    #[serde(default = "reset")]
    pub refresh: String,
    #[serde(default)]
    pub icd: Option<i32>,
    #[serde(default)]
    pub hitlag: bool,
    /// Условия действия: `enemy_aura:cryo`, `in_field`, `dance`, `not_unsealed_within:480`, ...
    #[serde(default)]
    pub condition: Vec<String>,
    /// Общий бюджет нескольких получателей: в каждый момент их доли в сумме ≤ total.
    #[serde(default)]
    pub budget: Option<Budget>,
    /// Без этих способностей эффект невозможен (все нужны сразу; `a|b` — любая из двух).
    #[serde(default)]
    pub requires: Vec<String>,
    /// Способности, которые эффект даёт, если возможен (например, открытое поле — `field:polestar`).
    #[serde(default)]
    pub provides: Vec<String>,
    pub evidence: Evidence,
    #[serde(default)]
    pub note: Option<String>,
}

fn reset() -> String {
    "reset".into()
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trigger {
    /// Событие: `always`, `skill`, `skill_hold`, `burst`, `skill_hit`, `stellar_reaction`,
    /// `superconduct`, `reaction`, `field_refresh`, `swap_in`, ...
    pub on: String,
    /// Чьё событие: `owner`, `any`.
    #[serde(default = "owner")]
    pub by: String,
}

fn owner() -> String {
    "owner".into()
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Budget {
    pub name: String,
    pub total: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exclusive {
    /// Когда выбирают: например, `on_burst`.
    pub when: String,
    /// Варианты: ключи эффектов или действий.
    pub options: Vec<String>,
    #[serde(default)]
    pub note: Option<String>,
}

/// Откуда известно: `code` (реализация ananke), `game_text`, `in_game` (замер), `gcsim`,
/// `datamine`; версия игры и пояснение.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    pub kind: String,
    #[serde(default)]
    pub patch: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

/// Библиотека из всех `*.toml` каталога.
pub fn load_dir(dir: &Path) -> Result<File, String> {
    let mut all = File::default();
    let mut names: Vec<_> = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?.flatten().map(|e| e.path()).collect();
    names.sort();
    for p in names.into_iter().filter(|p| p.extension().is_some_and(|x| x == "toml")) {
        let text = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        let f: File = toml::from_str(&text).map_err(|e| format!("{}: {e}", p.display()))?;
        all.effect.extend(f.effect);
        all.exclusive.extend(f.exclusive);
        all.role.extend(f.role);
        all.capability.extend(f.capability);
        all.actions.extend(f.actions);
        all.apply.extend(f.apply);
    }
    let mut seen = std::collections::BTreeSet::new();
    for e in &all.effect {
        if !seen.insert((e.id.clone(), e.owner.clone().unwrap_or_default())) {
            return Err(format!("effect {} is listed twice", e.id));
        }
    }
    Ok(all)
}

impl Effect {
    /// Чей эффект: `owner`, а без него — герой из `source`.
    pub fn owner_key(&self) -> String {
        self.owner.clone().unwrap_or_else(|| self.source.split(':').nth(1).unwrap_or("").to_string())
    }
}

/// Что доступно отряду: способности и эффекты; у недоступных — недостающие требования.
#[derive(Debug, Default)]
pub struct TeamEffects {
    pub caps: std::collections::BTreeSet<String>,
    /// Кто что даёт: способность → герои или эффекты.
    pub by: BTreeMap<String, std::collections::BTreeSet<String>>,
    pub available: Vec<String>,
    pub unavailable: Vec<(String, Vec<String>)>,
}

/// Доступность эффектов отряду из `chars` (ключ героя, стихия). Способности — от героев
/// (`capability`, `apply`), резонанс (`resonance:<стихия>` — два героя одной стихии в отряде из
/// четырёх) и от доступных эффектов (`provides`), до неподвижной точки. Эффект доступен, если его
/// хозяин в отряде и есть все требуемые способности.
pub fn resolve(lib: &File, chars: &[(String, String)]) -> TeamEffects {
    let mut sq = TeamEffects::default();
    // `team` — эффекты отряда (поле, реакции, резонанс): хозяин всегда в отряде
    let inside = |c: &str| c == "team" || chars.iter().any(|x| x.0 == c);
    let add = |sq: &mut TeamEffects, cap: String, who: String| {
        sq.caps.insert(cap.clone());
        sq.by.entry(cap).or_default().insert(who);
    };
    for c in lib.capability.iter().filter(|c| inside(&c.char)) {
        for p in &c.provides {
            add(&mut sq, p.clone(), c.char.clone());
        }
    }
    for a in lib.apply.iter().filter(|a| inside(&a.char)) {
        for p in a.provides() {
            add(&mut sq, p, a.char.clone());
        }
    }
    if chars.len() >= 4 {
        let mut n: BTreeMap<&str, usize> = BTreeMap::new();
        for (_, e) in chars {
            *n.entry(e.as_str()).or_default() += 1;
        }
        for (e, k) in n {
            if k >= 2 {
                add(&mut sq, format!("resonance:{e}"), "team".into());
            }
        }
    }
    let met = |caps: &std::collections::BTreeSet<String>, r: &str| r.split('|').any(|x| caps.contains(x));
    let mut done = std::collections::BTreeSet::new();
    loop {
        let mut grew = false;
        for (i, e) in lib.effect.iter().enumerate() {
            if done.contains(&i) || !inside(&e.owner_key()) || !e.requires.iter().all(|r| met(&sq.caps, r)) {
                continue;
            }
            done.insert(i);
            for p in &e.provides {
                add(&mut sq, p.clone(), e.id.clone());
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
    for (i, e) in lib.effect.iter().enumerate() {
        if !inside(&e.owner_key()) {
            continue;
        }
        if done.contains(&i) {
            sq.available.push(e.id.clone());
        } else {
            let miss = e.requires.iter().filter(|r| !met(&sq.caps, r)).cloned().collect();
            sq.unavailable.push((e.id.clone(), miss));
        }
    }
    sq
}
