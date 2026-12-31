//! След боя: те же события и поля, что у `gcsimref trace`, для сверки с gcsim. Строка — объект
//! JSON с ключами по алфавиту, числа — точные биты f64 в шестнадцатеричном виде.

use crate::num::{Real, num};
use serde_json::{Map, Value, json};
use std::collections::HashMap;

use super::event::{Args, Ev, REACTION_EVENTS};
use super::mods::Kind;
use super::types::{Action, Element, Failure, Stats, TargetRef, st};
use super::Sim;
use crate::gcsl::names::hex;

#[derive(Clone, Default)]
pub struct Trace {
    pub lines: Vec<String>,
    /// Что от какого действия пошло ([`Sim::attach_causes`]).
    pub causes: Option<Causes>,
    /// What each modifier gave to the stats a character had when a snapshot was taken, by character and frame ([`Sim::attach_ledger`]).
    /// A hit keeps the stats of its snapshot, so what acts when it lands may be something else.
    snaps: Option<HashMap<(usize, i32), Map<String, Value>>>,
    /// Which action renewed each status last: by its key, whose it is and the action.
    renewed: HashMap<String, Vec<(Option<usize>, u32)>>,
    /// Frames without a press since the last one, by reason, and frames of pauses written in the program.
    idle: Vec<(&'static str, i32)>,
    pause: i32,
    /// The next action was already asked for while the animation of the last one did not allow it. Some animations end at once when a kit says so,
    /// and then their length says nothing about the time lost.
    locked: bool,
    /// Why the last press was not possible.
    failure: Option<Failure>,
    /// The time lost before the press that begins now.
    lost: Vec<(&'static str, i32)>,
    /// The gives, as in `snaps`, for what is added to the attack itself: character, name of the attack, target, gives. It is written down when the attack lands,
    /// for the hit changes what these bonuses look at, and taken when its damage is told.
    lands: Vec<(usize, String, TargetRef, Map<String, Value>)>,
}

/// The stats a modifier can give, by the names of the ledger.
const NAMES: [(usize, &str); 17] = [
    (st::ATK, "atk"), (st::ATKP, "atkp"), (st::HP, "hp"), (st::HPP, "hpp"), (st::DEF, "def"), (st::DEFP, "defp"),
    (st::EM, "em"), (st::CR, "cr"), (st::CD, "cd"), (st::PYROP, "pyrop"), (st::HYDROP, "hydrop"), (st::CRYOP, "cryop"),
    (st::ELECTROP, "electrop"), (st::ANEMOP, "anemop"), (st::GEOP, "geop"), (st::DENDROP, "dendrop"), (st::PHYP, "phyp"),
];

fn gives(v: &Stats) -> Option<Value> {
    let o: Map<String, Value> = NAMES.iter().chain(&[(st::DMGP, "dmgp")]).filter(|(k, _)| v[*k] != 0.0).map(|(k, n)| (n.to_string(), json!(v[*k]))).collect();
    (!o.is_empty()).then_some(Value::Object(o))
}

/// Действия боя и модификаторы, которые от них пошли: линии для программы `align`.
#[derive(Default, Clone, Debug)]
pub struct Causes {
    pub acts: Vec<Act>,
    pub sets: Vec<ModSet>,
    /// Энергия: кадр, герой, сколько пришло (потолок не учтён), частицей ли и от какого действия. Меньше нуля — потрачена:
    /// столько нужно было взрыву.
    pub energy: Vec<(i32, usize, f64, bool, u32)>,
}

/// Выполненное действие: его номер — причина всего, что из него выросло.
#[derive(Clone, Debug)]
pub struct Act {
    pub cause: u32,
    pub f: i32,
    pub char: usize,
    pub action: super::types::Action,
    /// Действие вместе с параметрами, как в программе.
    pub text: String,
    /// На кого смена.
    pub to: usize,
}

/// Модификатор поставлен или обновлён.
#[derive(Clone, Debug)]
pub struct ModSet {
    pub f: i32,
    /// На ком: герой или враг (`None`).
    pub on: Option<usize>,
    pub key: String,
    pub dur: i32,
    pub cause: u32,
}

fn ele(e: Element) -> &'static str {
    if e == Element::None { "none" } else { e.name() }
}

impl Sim {
    fn trace_emit(&mut self, kind: &str, mut fields: Map<String, Value>) {
        fields.insert("f".into(), json!(self.f));
        fields.insert("ev".into(), json!(kind));
        let line = Value::Object(fields).to_string();
        if let Some(t) = self.trace.as_mut() {
            t.lines.push(line);
        }
    }
    fn target_key(&self, t: TargetRef) -> i32 {
        self.combat.key_of(t)
    }

    /// Подписывает след на события боя (после подготовки боя, как `gcsimref`).
    pub fn attach_trace(&mut self) {
        self.trace = Some(Trace::default());
        let k = "gcsimref";
        self.subscribe(Ev::ActionExec, k, (), |sim, a, _| {
            let Args::Action { char, action, params } = a else { return };
            let p = if params.is_empty() { Value::Null } else { json!(params) };
            let m = json!({"char": sim.chars[*char].key, "action": action.name(), "params": p});
            sim.trace_emit("action", m.as_object().unwrap().clone());
        });
        self.subscribe(Ev::EnemyDamage, k, (), |sim, a, _| {
            let Args::Damage { target, atk, amount } = a else { return };
            let i = &atk.info;
            let mut m = json!({
                "target": sim.target_key(*target), "char": sim.chars[i.actor].key, "abil": i.abil,
                "tag": i.attack_tag, "ele": ele(i.element), "dur": hex(i.durability), "dmg": hex(amount.val()),
                "amp": i.amp_type, "amp_mult": hex(i.amp_mult), "cat": i.catalyzed_type,
            });
            if !sim.flags.mean_crit {
                m["crit"] = json!(sim.hit_crit());
            }
            sim.trace_emit("damage", m.as_object().unwrap().clone());
        });
        self.subscribe(Ev::EnergyChange, k, (), |sim, a, _| {
            let Args::Energy { char, pre, change, src, particle } = a else { return };
            let m = json!({
                "char": sim.chars[*char].key, "pre": hex(*pre), "change": hex(*change), "src": src,
                "particle": particle,
            });
            sim.trace_emit("energy", m.as_object().unwrap().clone());
        });
        for ev in [Ev::PlayerHpDrain, Ev::Heal] {
            self.subscribe(ev, k, (), |sim, a, _| {
                let c = match a {
                    Args::Drain { char, .. } => *char,
                    Args::Heal { to, gained, .. } if gained.val() > super::health::ROUNDING => *to,
                    _ => return,
                };
                let m = json!({"char": sim.chars[c].key, "ratio": hex(sim.hp_ratio(c).val())});
                sim.trace_emit("hp", m.as_object().unwrap().clone());
            });
        }
        self.subscribe(Ev::ParticleReceived, k, (), |sim, a, _| {
            let Args::Particle(p) = a else { return };
            let m = json!({"src": p.source, "num": hex(p.num), "ele": ele(p.ele)});
            sim.trace_emit("particle", m.as_object().unwrap().clone());
        });
        self.subscribe(Ev::EnergyBurst, k, (), |sim, a, _| {
            let Args::EnergyBurst { char, pre, cost } = a else { return };
            let m = json!({"char": sim.chars[*char].key, "pre": hex(*pre), "cost": hex(*cost)});
            sim.trace_emit("burst", m.as_object().unwrap().clone());
        });
        self.subscribe(Ev::CharacterSwap, k, (), |sim, a, _| {
            let Args::Swap { prev, next } = a else { return };
            let m = json!({"from": sim.chars[*prev].key, "to": sim.chars[*next].key});
            sim.trace_emit("swap", m.as_object().unwrap().clone());
        });
        self.subscribe(Ev::AuraDurabilityAdded, k, (), |sim, a, _| {
            let Args::AuraAdded { target, aura, dur } = a else { return };
            let m = json!({"target": sim.target_key(*target), "mod": aura.name(), "dur": hex(*dur)});
            sim.trace_emit("aura", m.as_object().unwrap().clone());
        });
        self.subscribe(Ev::AuraDurabilityDepleted, k, (), |sim, a, _| {
            let Args::AuraDepleted { target, aura, as_element } = a else { return };
            let m = if *as_element {
                // номер ключа как стихия gcsim
                const ELE: [&str; 11] = ["none", "pyro", "hydro", "dendro", "electro", "cryo", "anemo", "geo", "physical", "frozen", "quicken"];
                let n = *aura as usize;
                let e = ELE.get(n).map(|s| s.to_string()).unwrap_or_else(|| format!("Element({n})"));
                json!({"target": sim.target_key(*target), "ele": e})
            } else {
                json!({"target": sim.target_key(*target), "mod": aura.name()})
            };
            sim.trace_emit("aura_gone", m.as_object().unwrap().clone());
        });
        for (e, name) in REACTION_EVENTS {
            self.subscribe(e, k, name, |sim, a, &name| {
                let mut m = Map::new();
                match a {
                    Args::Hit { target, atk } => {
                        m.insert("target".into(), json!(sim.target_key(*target)));
                        m.insert("char".into(), json!(sim.chars[atk.info.actor].key));
                        m.insert("abil".into(), json!(atk.info.abil));
                    }
                    Args::Target(t) => {
                        m.insert("target".into(), json!(sim.target_key(*t)));
                    }
                    _ => {}
                }
                m.insert("name".into(), json!(name));
                sim.trace_emit("reaction", m);
            });
        }
    }

    /// Записывать, от какого действия пошёл каждый модификатор.
    pub fn attach_causes(&mut self) {
        self.trace.get_or_insert_with(Trace::default).causes = Some(Causes::default());
    }
    pub(super) fn note_set(&mut self, on: Option<usize>, key: &str, dur: i32) {
        self.note_renewed(on, key);
        let (f, cause) = (self.f, self.end.cause.act);
        if let Some(c) = self.trace.as_mut().and_then(|t| t.causes.as_mut()) {
            c.sets.push(ModSet { f, on, key: key.to_string(), dur, cause });
        }
    }
    /// The next press waits one more frame: for `why`, or for what refused it.
    pub(super) fn note_idle(&mut self, why: Option<&'static str>) {
        let locked = why.is_none() && self.run_first().is_none_or(|a| self.is_animation_locked(a));
        let Some(t) = self.trace.as_mut().filter(|t| t.snaps.is_some()) else { return };
        if locked {
            t.locked = true;
            return;
        }
        let why = why.unwrap_or(match t.failure {
            Some(Failure::SkillCd) => "skill",
            Some(Failure::BurstCd) => "burst",
            Some(Failure::InsufficientEnergy) => "energy",
            Some(Failure::InsufficientStamina) => "stamina",
            Some(Failure::DashCd) => "dash",
            Some(Failure::SwapCd) => "swap",
            // the kit itself refused: a stance goes on, or something is not there yet
            Some(Failure::None | Failure::CharacterDeceased) => "state",
            None => "unknown",
        });
        match t.idle.iter_mut().find(|x| x.0 == why) {
            Some(x) => x.1 += 1,
            None => t.idle.push((why, 1)),
        }
    }
    pub(super) fn note_pause(&mut self, frames: i32) {
        if let Some(t) = self.trace.as_mut().filter(|t| t.snaps.is_some()) {
            t.pause += frames;
        }
    }
    /// The action is pressed now: the time since the last one allowed it, by reason. A pause in the program is lost only as far as the
    /// animation of the last action was over by then.
    pub(super) fn note_lost(&mut self, next: Action) {
        let free = if self.trace.as_ref().is_some_and(|t| t.snaps.is_some()) { self.free_for(next) } else { return };
        let Some(t) = self.trace.as_mut() else { return };
        let mut out = std::mem::take(&mut t.idle);
        let free = if std::mem::take(&mut t.locked) { 0 } else { free };
        let left = (free - out.iter().map(|x| x.1).sum::<i32>()).max(0);
        let pause = std::mem::take(&mut t.pause).min(left);
        out.extend([("pause", pause), ("unknown", left - pause)].into_iter().filter(|x| x.1 > 0));
        t.lost = out;
    }
    /// The effect behind this status was called or renewed by what runs now.
    pub(super) fn note_renewed(&mut self, on: Option<usize>, key: &str) {
        let by = self.end.cause.by;
        if let Some(r) = self.trace.as_mut().filter(|t| t.snaps.is_some()).map(|t| &mut t.renewed) {
            match r.get_mut(key) {
                Some(v) => match v.iter_mut().find(|x| x.0 == on) {
                    Some(x) => x.1 = by,
                    None => v.push((on, by)),
                },
                None => {
                    r.insert(key.to_string(), vec![(on, by)]);
                }
            }
        }
    }
    /// The task that runs now repeats itself while the status lasts, and a new cast only prolongs the status: what the task does from
    /// here on is explained by the last action that did so. `on` is the character with the status, `None` for the enemies and the field.
    pub fn lives_by(&mut self, on: Option<usize>, key: &str) {
        let by = self.trace.as_ref().and_then(|t| t.renewed.get(key)).and_then(|v| v.iter().find(|x| x.0 == on));
        if let Some(&(_, by)) = by {
            self.end.cause.by = by;
        }
    }
    pub(super) fn note_energy(&mut self, c: usize, e: f64, particle: bool) {
        let (f, cause) = (self.f, self.end.cause.act);
        if let Some(x) = self.trace.as_mut().and_then(|t| t.causes.as_mut()) {
            x.energy.push((f, c, e, particle, cause));
        }
    }
    pub(super) fn note_act(&mut self, action: super::types::Action, p: &super::types::Params, char: usize, to: usize) {
        let (f, cause) = (self.f, self.end.cause.act);
        if let Some(c) = self.trace.as_mut().and_then(|t| t.causes.as_mut()) {
            let mut text = action.name().to_string();
            if !p.is_empty() {
                text += &format!("[{}]", p.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(","));
            }
            c.acts.push(Act { cause, f, char, action, text, to });
        }
    }

    /// Бухгалтерия урона: у каждого удара — множители формулы урона (для модели ресурсов).
    /// Строки `hit` в том же следе.
    pub fn attach_ledger(&mut self) {
        if self.trace.is_none() {
            self.trace = Some(Trace::default());
        }
        if let Some(t) = self.trace.as_mut() {
            t.snaps = Some(HashMap::new());
        }
        // the number of the action, to which `cause` of a hit refers
        self.subscribe(Ev::ActionExec, "ledger", (), |sim, _, _| {
            let lost: Map<String, Value> = sim.trace.as_mut().map(|t| std::mem::take(&mut t.lost)).unwrap_or_default().into_iter().map(|(k, n)| (k.into(), json!(n))).collect();
            let m = json!({"cause": sim.end.cause.by, "place": sim.end.place.0, "lost": lost});
            sim.trace_emit("press", m.as_object().unwrap().clone());
        });
        self.subscribe(Ev::ActionFailed, "ledger", (), |sim, a, _| {
            if let (Args::ActionFailed { failure, .. }, Some(t)) = (a, sim.trace.as_mut()) {
                t.failure = Some(*failure);
            }
        });
        self.subscribe(Ev::EnemyDamage, "ledger", (), |sim, a, _| {
            let Args::Damage { target, atk, amount } = a else { return };
            let TargetRef::Enemy(e) = *target else { return };
            let i = &atk.info;
            let s = &atk.snapshot.stats;
            let elep = i.element.dmg_stat().map(|k| s[k]).unwrap_or(num(0.0));
            let (defmod, resmod) = sim.def_res_mods(e, atk);
            let stacks = sim.chars[i.actor].tag(super::react::POLESTAR_FIELD_STACKS_KEY);
            // what each modifier gave: to the stats, as they were at the snapshot, to this attack, and to its reaction
            let taken = sim.trace.as_ref().and_then(|t| t.snaps.as_ref()?.get(&(i.actor, atk.snapshot.source_frame)).cloned());
            let mut parts = taken.unwrap_or_else(|| sim.stat_parts(i.actor));
            if let Some(t) = sim.trace.as_mut() {
                if let Some(n) = t.lands.iter().position(|x| x.0 == i.actor && x.1 == i.abil && x.2 == *target) {
                    parts.extend(t.lands.remove(n).3);
                }
            }
            for md in sim.chars[i.actor].mods.iter().filter(|m| m.active(sim.f)) {
                if let Kind::ReactBonus(amount) = &md.kind {
                    let r = amount.call(sim, i);
                    if r != 0.0 {
                        parts.insert(md.key.to_string(), json!({"rb": r}));
                    }
                }
            }
            // what lowers the enemy's resistance to this element, and its defense
            let mut shred = Map::new();
            for md in sim.combat.enemies[e].mods.iter().filter(|m| m.expiry() > sim.f) {
                match md.kind {
                    Kind::Resist { ele, value } if ele == i.element => shred.insert(md.key.to_string(), json!({"res": -value})),
                    Kind::Def { value } => shred.insert(md.key.to_string(), json!({"edef": -value})),
                    _ => None,
                };
            }
            // бонус реакций — сумма вкладов (без вызова react_bonus, который чистит модификаторы)
            let rb: f64 = parts.values().filter_map(|v| v.get("rb").and_then(|x| x.as_f64())).sum();
            let m = json!({
                "char": sim.chars[i.actor].key, "abil": i.abil, "tag": i.attack_tag, "ele": ele(i.element),
                "durability": i.durability,
                "direct": super::types::tag::is_direct(i.attack_tag),
                "reaction": super::types::tag::is_reaction(i.attack_tag),
                "mult": i.mult, "base": Sim::base_value(atk), "bdb": i.base_dmg_bonus, "flat": i.flat_dmg,
                "elep": elep, "dmgp": s[st::DMGP], "cr": s[st::CR], "cd": s[st::CD], "em": s[st::EM],
                "def": defmod, "res": resmod, "stacks": stacks, "elev": i.elevation, "dmg": *amount,
                "active": sim.player.active, "rb": rb, "parts": parts, "shred": shred,
                "of": if i.use_hp { "hp" } else if i.use_def { "def" } else if i.use_em { "em" } else { "atk" },
                "amp": i.amp_type, "cat": i.catalyzed_type,
                "cause": sim.end.cause.by, "snap": atk.snapshot.source_frame, "amped": i.amped,
                "batk": s[st::BASE_ATK], "atkp": s[st::ATKP], "atkf": s[st::ATK],
                "mods": sim.chars[i.actor].mods.iter().filter(|m| m.active(sim.f)).map(|m| m.key).collect::<Vec<_>>(),
                "emods": sim.combat.enemies[e].mods.iter().filter(|m| m.active(sim.f)).map(|m| m.key).collect::<Vec<_>>(),
            });
            sim.trace_emit("hit", m.as_object().unwrap().clone());
        });
    }

    /// What each acting modifier gives to the stats of a character now.
    fn stat_parts(&self, c: usize) -> Map<String, Value> {
        let give = |m: &super::mods::Mod| match &m.kind {
            Kind::Stat { amount, .. } if m.active(self.f) => Some((m.key.to_string(), gives(&amount.call(self)?)?)),
            _ => None,
        };
        self.chars[c].mods.iter().filter_map(give).collect()
    }
    /// A snapshot of a character's stats was taken.
    pub(super) fn note_snapshot(&mut self, c: usize) {
        if self.trace.as_ref().is_some_and(|t| t.snaps.is_some()) {
            let (parts, f) = (self.stat_parts(c), self.f);
            if let Some(x) = self.trace.as_mut().and_then(|t| t.snaps.as_mut()) {
                x.insert((c, f), parts);
            }
        }
    }

    /// An attack lands: before its bonuses are added.
    pub(super) fn note_attack(&mut self, atk: &super::combat::AttackEvent, target: TargetRef) {
        if self.trace.as_ref().is_none_or(|t| t.snaps.is_none()) {
            return;
        }
        let i = &atk.info;
        let give = |m: &super::mods::Mod| match &m.kind {
            Kind::Attack(amount) if m.active(self.f) => Some((m.key.to_string(), gives(&amount.call(self, atk, target)?)?)),
            _ => None,
        };
        let parts = self.chars[i.actor].mods.iter().filter_map(give).collect();
        if let Some(t) = self.trace.as_mut() {
            t.lands.push((i.actor, i.abil.clone(), target, parts));
        }
    }

    /// Нанесения стихий в след: у каждого удара со стихией по врагу — герой, способность, стихия,
    /// сила (0 — ICD не дал нанесения) и был ли герой на поле.
    pub fn attach_applications(&mut self) {
        if self.trace.is_none() {
            self.trace = Some(Trace::default());
        }
        self.subscribe(Ev::ElementApplied, "applications", (), |sim, a, _| {
            let Args::Hit { target, atk } = a else { return };
            if !matches!(*target, TargetRef::Enemy(_)) {
                return;
            }
            let i = &atk.info;
            let m = json!({
                "char": sim.chars[i.actor].key, "abil": i.abil, "ele": ele(i.element), "durability": i.durability,
                "onfield": sim.player.active == i.actor,
            });
            sim.trace_emit("apply", m.as_object().unwrap().clone());
        });
    }

    /// Последняя строка следа: весь урон и длина боя.
    pub fn trace_end(&mut self) {
        let m = json!({"damage": hex(self.combat.total_damage.val()), "duration": self.f});
        self.trace_emit("end", m.as_object().unwrap().clone());
    }
}

/// Бой по тексту конфига в детерминированном режиме т1 (`-meancrit -expectedenergy`) со следом.
/// Возвращает строки следа (при успехе — со строкой конца) и ошибку боя, если она была:
/// след до ошибки сохраняется, как у gcsim.
pub fn trace_config(src: &str) -> (Vec<String>, Result<(), String>) {
    fight_config(src, true)
}

/// То же, где любой бросок умений равен `x`: для сверки с gcsim, собранным с постоянным источником
/// случайности (tests/fight/make.sh).
pub fn trace_config_rand(src: &str, x: f64) -> (Vec<String>, Result<(), String>) {
    trace_config_with(src, super::Flags { mean_crit: true, expected_hit_energy: true, fixed_rand: Some(x), ..super::Flags::default() })
}

/// То же с данными флагами.
pub fn trace_config_with(src: &str, flags: super::Flags) -> (Vec<String>, Result<(), String>) {
    match new_fight_with(src, true, flags) {
        Ok(f) => run_fight(f, true),
        Err(e) => (Vec::new(), Err(e)),
    }
}

/// Бой по тексту конфига в детерминированном режиме т1 (`-meancrit -expectedenergy`), до
/// первого кадра; `trace` — вести след.
pub fn new_fight(src: &str, trace: bool) -> Result<super::eval::Fight, String> {
    new_fight_with(src, trace, super::Flags { mean_crit: true, expected_hit_energy: true, ..super::Flags::default() })
}

/// Бой по тексту конфига с данными флагами (например, без ожидаемой энергии — для обхода всех
/// ветвей).
pub fn new_fight_with(src: &str, trace: bool, flags: super::Flags) -> Result<super::eval::Fight, String> {
    let (cfg, prog) = crate::gcsl::parse(src).map_err(|e| format!("parse: {e}"))?;
    if let Some(e) = cfg.errors.first() {
        return Err(format!("config: {e}"));
    }
    let mut sim = Sim::new(&cfg, flags).map_err(|e| format!("setup: {e}"))?;
    if trace {
        sim.attach_trace();
    }
    Ok(super::eval::Fight::new(sim, &prog))
}

/// Бой по тексту конфига в детерминированном режиме т1; `trace` — вести след. Итоговый урон
/// — `sim.combat.total_damage`; здесь возвращается след (пустой без `trace`) и ошибка боя.
pub fn fight_config(src: &str, trace: bool) -> (Vec<String>, Result<(), String>) {
    match new_fight(src, trace) {
        Ok(f) => run_fight(f, trace),
        Err(e) => (Vec::new(), Err(e)),
    }
}

fn run_fight(mut fight: super::eval::Fight, trace: bool) -> (Vec<String>, Result<(), String>) {
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| fight.run()));
    let sim = &mut fight.sim;
    let res = match res {
        Ok(Ok(())) => {
            if trace {
                sim.trace_end();
            }
            Ok(())
        }
        Ok(Err(e)) => Err(format!("frame {}: {e}", sim.f)),
        Err(p) => {
            let msg = p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()));
            Err(format!("frame {}: panic: {}", sim.f, msg.unwrap_or_default()))
        }
    };
    (sim.trace.take().map(|t| t.lines).unwrap_or_default(), res)
}
