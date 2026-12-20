//! Библиотека эффектов: баффы, дебаффы и статусы отряда как данные того же уровня, что
//! характеристики и кадры (`data/effects/*.toml`).
//!
//! Запись — эффект: откуда он, что его включает, при каких условиях, кому и что даёт, на сколько,
//! как обновляется, и откуда это известно (код, текст игры, замер в игре, gcsim, данные игры).
//! Сюда же — то, чего не видно из кода: общие бюджеты (крит. урон a1 Анастасии делят все без
//! печати), исключающие выборы (любовь или честь), роли героев.
//!
//! Проверяемые боем поля — ключ модификатора в ananke (`id`), кому он достаётся (`target`), срок
//! (`duration`) и величины (`give`); сверку делает программа `effects`.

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
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Effect {
    /// Ключ модификатора или статуса в ananke; эффект без модификатора — со знаком `~`.
    pub id: String,
    pub name: String,
    /// Откуда: `char:<герой>:<талант>`, `set:<сет>:<число>`, `weapon:<оружие>`, `squad:<что>`.
    pub source: String,
    /// Чей это эффект: герой, а у сетов и оружия — носитель (по умолчанию из `source`).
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
    }
    let mut seen = std::collections::BTreeSet::new();
    for e in &all.effect {
        if !seen.insert((e.id.clone(), e.owner.clone().unwrap_or_default())) {
            return Err(format!("effect {} is listed twice", e.id));
        }
    }
    Ok(all)
}
