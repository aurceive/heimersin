//! События боя и подписки. Подписчики вызываются в порядке подписки; повторная подписка с тем
//! же ключом заменяет обработчик на его месте; отписка оставляет пустое место. Во время рассылки
//! видны замены и отписки, но не новые подписчики — как в gcsim.


use super::combat::{AttackEvent, Particle};
use super::types::{Action, AnimState, AuraMod, Failure, Params, TargetRef};
use super::Sim;
use super::combat::AttackPattern;

/// Событие; порядок — как в gcsim.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ev {
    EnemyHit,
    PlayerHit,
    GadgetHit,
    EnemyDamage,
    GadgetDamage,
    ApplyAttack,
    ElementApplied,
    AuraDurabilityAdded,
    AuraDurabilityDepleted,
    // реакции: тот же порядок, что в gcsim
    Overload,
    Superconduct,
    Melt,
    Vaporize,
    Frozen,
    ElectroCharged,
    SwirlHydro,
    SwirlCryo,
    SwirlElectro,
    SwirlPyro,
    CrystallizeHydro,
    CrystallizeCryo,
    CrystallizeElectro,
    CrystallizePyro,
    Aggravate,
    Spread,
    Quicken,
    Bloom,
    Hyperbloom,
    Burgeon,
    Burning,
    LunarCharged,
    LunarBloom,
    LunarCrystallize,
    StellarConduct,
    StellarSwirl,
    Shatter,
    DendroCore,
    StamUse,
    Shielded,
    ShieldBreak,
    ConstructSpawned,
    CharacterSwap,
    ParticleReceived,
    EnergyChange,
    EnergyBurst,
    TargetDied,
    TargetMoved,
    CharacterHurt,
    HpDebt,
    Heal,
    PlayerPreHpDrain,
    PlayerHpDrain,
    NightsoulBurst,
    NightsoulGenerate,
    NightsoulConsume,
    Movement,
    ActionFailed,
    ActionExec,
    Skill,
    Burst,
    Attack,
    ChargeAttack,
    Plunge,
    AimShoot,
    Dash,
    SpecialReactionAttack,
    MoondriftHarmony,
    StellarVortexDetonate,
    Initialize,
    StateChange,
    EnemyAdded,
    Tick,
    SimEndedSuccessfully,
}

pub const EVENTS: usize = Ev::SimEndedSuccessfully as usize + 1;

/// Реакции по порядку событий (для следа боя).
pub const REACTION_EVENTS: [(Ev, &str); 27] = [
    (Ev::Overload, "overload"),
    (Ev::Superconduct, "superconduct"),
    (Ev::Melt, "melt"),
    (Ev::Vaporize, "vaporize"),
    (Ev::Frozen, "frozen"),
    (Ev::ElectroCharged, "electrocharged"),
    (Ev::SwirlHydro, "swirl-hydro"),
    (Ev::SwirlCryo, "swirl-cryo"),
    (Ev::SwirlElectro, "swirl-electro"),
    (Ev::SwirlPyro, "swirl-pyro"),
    (Ev::CrystallizeHydro, "crystallize-hydro"),
    (Ev::CrystallizeCryo, "crystallize-cryo"),
    (Ev::CrystallizeElectro, "crystallize-electro"),
    (Ev::CrystallizePyro, "crystallize-pyro"),
    (Ev::Aggravate, "aggravate"),
    (Ev::Spread, "spread"),
    (Ev::Quicken, "quicken"),
    (Ev::Bloom, "bloom"),
    (Ev::Hyperbloom, "hyperbloom"),
    (Ev::Burgeon, "burgeon"),
    (Ev::Burning, "burning"),
    (Ev::LunarCharged, "lunarcharged"),
    (Ev::LunarBloom, "lunarbloom"),
    (Ev::LunarCrystallize, "lunarcrystallize"),
    (Ev::StellarConduct, "stellarconduct"),
    (Ev::StellarSwirl, "stellarswirl"),
    (Ev::Shatter, "shatter"),
];

/// Данные события.
pub enum Args<'a> {
    None,
    /// Удар по цели: попадание, нанесение стихии, реакции, смерть цели.
    Hit { target: TargetRef, atk: &'a mut AttackEvent },
    /// Атака перед применением (OnApplyAttack).
    Attack(&'a mut AttackEvent),
    /// Урон по врагу; при среднем крите — среднее, крит — [`Sim::hit_crit`].
    Damage { target: TargetRef, atk: &'a AttackEvent, amount: f64 },
    AuraAdded { target: TargetRef, aura: AuraMod, dur: f64 },
    /// `as_element`: gcsim шлёт при угасании ключ модификатора, приведённый к `Element` (его номер).
    AuraDepleted { target: TargetRef, aura: AuraMod, as_element: bool },
    Swap { prev: usize, next: usize },
    Particle(&'a Particle),
    Energy { char: usize, pre: f64, change: f64, src: &'a str, particle: bool },
    EnergyBurst { char: usize, pre: f64, cost: f64 },
    Action { char: usize, action: Action, params: &'a Params },
    ActionFailed { char: usize, action: Action, params: &'a Params, failure: Failure },
    StateChange { prev: AnimState, next: AnimState, segmented: bool },
    StamUse(Action),
    Movement(f64),
    Target(TargetRef),
    Vortex { char: usize, pattern: &'a AttackPattern },
    Shield(&'a super::shield::Shield),
}

crate::fn_kind!(
    /// Обработчик события.
    HookObj, Hook, hook, fn(sim: &mut Sim, args: &mut Args<'_>)
);

#[derive(Clone)]
struct Sub {
    key: String,
    f: Option<Hook>,
}

#[derive(Clone)]
pub struct Events {
    subs: Vec<Vec<Sub>>,
}

impl Default for Events {
    fn default() -> Self {
        Events { subs: vec![Vec::new(); EVENTS] }
    }
}

impl Events {
    pub fn subscribe(&mut self, e: Ev, key: &str, f: Hook) {
        let list = &mut self.subs[e as usize];
        // gcsim заменяет последнюю подписку с этим ключом
        if let Some(s) = list.iter_mut().rev().find(|s| s.key == key) {
            s.f = Some(f);
        } else {
            list.push(Sub { key: key.to_string(), f: Some(f) });
        }
    }
    pub fn unsubscribe(&mut self, e: Ev, key: &str) {
        for s in self.subs[e as usize].iter_mut() {
            if s.key == key {
                s.f = None;
            }
        }
    }
    /// Ключи действующих подписок на событие.
    pub fn listeners(&self, e: Ev) -> Vec<&str> {
        self.subs[e as usize].iter().filter(|s| s.f.is_some()).map(|s| s.key.as_str()).collect()
    }
    fn get(&self, e: Ev, i: usize) -> Option<Hook> {
        self.subs[e as usize].get(i).and_then(|s| s.f.clone())
    }
    fn len(&self, e: Ev) -> usize {
        self.subs[e as usize].len()
    }
}

impl Sim {
    /// Подписка: функция без захвата и её данные.
    pub fn subscribe<D: super::data::Data>(&mut self, e: Ev, key: &str, d: D, f: fn(&mut Sim, &mut Args<'_>, &D)) {
        self.events.subscribe(e, key, hook(d, f));
    }
    pub fn subscribe_hook(&mut self, e: Ev, key: &str, h: Hook) {
        self.events.subscribe(e, key, h);
    }
    pub fn unsubscribe(&mut self, e: Ev, key: &str) {
        self.events.unsubscribe(e, key);
    }
    pub fn emit(&mut self, e: Ev, args: &mut Args) {
        let n = self.events.len(e);
        for i in 0..n {
            if let Some(h) = self.events.get(e, i) {
                h.call(self, args);
            }
        }
    }
    pub fn emit0(&mut self, e: Ev) {
        self.emit(e, &mut Args::None);
    }
}

crate::canon_struct!(Sub { key, f });

impl super::data::Canon for Events {
    fn canon(&self, w: &mut super::data::Words) {
        self.subs.canon(w);
    }
}
