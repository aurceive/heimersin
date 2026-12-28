//! Общие перечисления боя. Числовые значения меток атак совпадают с gcsim, потому что метка
//! пишется в след боя для сверки.

use crate::num::{Num, lit};
use crate::stats::{FULL_STATS, FullStat};

/// Статы в бою: раскладка [`crate::stats::FullStats`].
pub type Stats = [Num; FULL_STATS];

/// Индексы статов в [`Stats`].
pub mod st {
    pub const DEFP: usize = 0;
    pub const DEF: usize = 1;
    pub const HP: usize = 2;
    pub const HPP: usize = 3;
    pub const ATK: usize = 4;
    pub const ATKP: usize = 5;
    pub const ER: usize = 6;
    pub const EM: usize = 7;
    pub const CR: usize = 8;
    pub const CD: usize = 9;
    pub const HEAL: usize = 10;
    pub const PYROP: usize = 11;
    pub const HYDROP: usize = 12;
    pub const CRYOP: usize = 13;
    pub const ELECTROP: usize = 14;
    pub const ANEMOP: usize = 15;
    pub const GEOP: usize = 16;
    pub const PHYP: usize = 17;
    pub const DENDROP: usize = 18;
    pub const ATKSPD: usize = 19;
    pub const DMGP: usize = 20;
    pub const NONE: usize = 21;
    pub const BASE_HP: usize = 22;
    pub const BASE_ATK: usize = 23;
    pub const BASE_DEF: usize = 24;
}

const _: () = assert!(FullStat::BASE_DEF.0 as usize == st::BASE_DEF);

pub fn zero_stats() -> Stats {
    [lit(0.0); FULL_STATS]
}

pub fn total_atk(s: &Stats) -> Num {
    s[st::BASE_ATK] * (1.0 + s[st::ATKP]) + s[st::ATK]
}
pub fn max_hp(s: &Stats) -> Num {
    s[st::BASE_HP] * (1.0 + s[st::HPP]) + s[st::HP]
}
pub fn total_def(s: &Stats) -> Num {
    s[st::BASE_DEF] * (1.0 + s[st::DEFP]) + s[st::DEF]
}

/// Стихия в бою (с «заморозкой» и «катализом», как в gcsim).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Element {
    None,
    Pyro,
    Hydro,
    Dendro,
    Electro,
    Cryo,
    Anemo,
    Geo,
    Physical,
    Frozen,
    Quicken,
}

impl Element {
    pub fn name(self) -> &'static str {
        match self {
            Element::None => "",
            Element::Pyro => "pyro",
            Element::Hydro => "hydro",
            Element::Dendro => "dendro",
            Element::Electro => "electro",
            Element::Cryo => "cryo",
            Element::Anemo => "anemo",
            Element::Geo => "geo",
            Element::Physical => "physical",
            Element::Frozen => "frozen",
            Element::Quicken => "quicken",
        }
    }
    pub fn from_gcsl(e: crate::gcsl::names::Element) -> Element {
        use crate::gcsl::names::Element as G;
        match e {
            G::None => Element::None,
            G::Pyro => Element::Pyro,
            G::Hydro => Element::Hydro,
            G::Dendro => Element::Dendro,
            G::Electro => Element::Electro,
            G::Cryo => Element::Cryo,
            G::Anemo => Element::Anemo,
            G::Geo => Element::Geo,
            G::Physical => Element::Physical,
        }
    }
    /// Стат бонуса урона стихии.
    pub fn dmg_stat(self) -> Option<usize> {
        Some(match self {
            Element::Anemo => st::ANEMOP,
            Element::Cryo => st::CRYOP,
            Element::Electro => st::ELECTROP,
            Element::Geo => st::GEOP,
            Element::Hydro => st::HYDROP,
            Element::Pyro => st::PYROP,
            Element::Dendro => st::DENDROP,
            Element::Physical => st::PHYP,
            _ => return None,
        })
    }
}

/// Действие игрока; номера — как в gcsim (индексы таблиц перезарядки).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Action {
    Invalid,
    Skill,
    Burst,
    Attack,
    Charge,
    HighPlunge,
    LowPlunge,
    Aim,
    Dash,
    Jump,
    Swap,
    Walk,
    Wait,
    Delay,
    SpecialSkill,
}

pub const END_ACTION: usize = 15;

impl Action {
    pub const ALL: [Action; END_ACTION] = [
        Action::Invalid,
        Action::Skill,
        Action::Burst,
        Action::Attack,
        Action::Charge,
        Action::HighPlunge,
        Action::LowPlunge,
        Action::Aim,
        Action::Dash,
        Action::Jump,
        Action::Swap,
        Action::Walk,
        Action::Wait,
        Action::Delay,
        Action::SpecialSkill,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Action::Invalid => "invalid",
            Action::Skill => "skill",
            Action::Burst => "burst",
            Action::Attack => "attack",
            Action::Charge => "charge",
            Action::HighPlunge => "high_plunge",
            Action::LowPlunge => "low_plunge",
            Action::Aim => "aim",
            Action::Dash => "dash",
            Action::Jump => "jump",
            Action::Swap => "swap",
            Action::Walk => "walk",
            Action::Wait => "wait",
            Action::Delay => "delay",
            Action::SpecialSkill => "special_skill",
        }
    }
    pub fn from_gcsl(a: crate::gcsl::names::Action) -> Action {
        use crate::gcsl::names::Action as G;
        match a {
            G::Skill => Action::Skill,
            G::Burst => Action::Burst,
            G::Attack => Action::Attack,
            G::Charge => Action::Charge,
            G::HighPlunge => Action::HighPlunge,
            G::LowPlunge => Action::LowPlunge,
            G::Aim => Action::Aim,
            G::Dash => Action::Dash,
            G::Jump => Action::Jump,
            G::Walk => Action::Walk,
            G::Swap => Action::Swap,
        }
    }
}

/// Состояние анимации игрока.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnimState {
    Idle,
    NormalAttack,
    ChargeAttack,
    PlungeAttack,
    Skill,
    Burst,
    Aim,
    Dash,
    Jump,
    Walk,
    Swap,
}

/// Причина, по которой действие не готово.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    None,
    SwapCd,
    SkillCd,
    BurstCd,
    InsufficientEnergy,
    InsufficientStamina,
    CharacterDeceased,
    DashCd,
}

/// Метки атак; значения — как в gcsim.
pub mod tag {
    pub const NONE: u8 = 0;
    pub const NORMAL: u8 = 1;
    pub const EXTRA: u8 = 2;
    pub const PLUNGE: u8 = 3;
    pub const ELEMENTAL_ART: u8 = 4;
    pub const ELEMENTAL_ART_HOLD: u8 = 5;
    pub const ELEMENTAL_BURST: u8 = 6;
    pub const RELIC_SKILL: u8 = 7;
    pub const WEAPON_SKILL: u8 = 8;
    pub const MONA_BUBBLE_BREAK: u8 = 9;
    pub const NIGHTSOUL: u8 = 10;
    pub const KINICH_CANNON: u8 = 11;
    pub const VARKA_SPECIAL: u8 = 12;
    pub const SANDRONE_BEAM: u8 = 13;
    pub const VALERIY_SPECIAL: u8 = 14;
    pub const NONE_STAT: u8 = 15;
    pub const OVERLOAD: u8 = 16;
    pub const SUPERCONDUCT: u8 = 17;
    pub const EC: u8 = 18;
    pub const SHATTER: u8 = 19;
    pub const SWIRL_PYRO: u8 = 20;
    pub const SWIRL_HYDRO: u8 = 21;
    pub const SWIRL_CRYO: u8 = 22;
    pub const SWIRL_ELECTRO: u8 = 23;
    pub const BURNING: u8 = 24;
    pub const BLOOM: u8 = 25;
    pub const BOUNTIFUL_CORE: u8 = 26;
    pub const BURGEON: u8 = 27;
    pub const HYPERBLOOM: u8 = 28;
    pub const REACTION_LUNAR_CHARGE: u8 = 29;
    pub const REACTION_LUNAR_CRYSTALLIZE: u8 = 30;
    pub const DIRECT_LUNAR_CHARGED: u8 = 31;
    pub const DIRECT_LUNAR_BLOOM: u8 = 32;
    pub const DIRECT_LUNAR_CRYSTALLIZE: u8 = 33;
    pub const REACTION_STELLAR_SWIRL: u8 = 34;
    pub const DIRECT_STELLAR_CONDUCT: u8 = 35;
    pub const DIRECT_STELLAR_SWIRL: u8 = 36;
    /// Additional tags: Wriothesley's fifth punch and his Luster as Stellar-Conduct.
    pub const WRIO_SSC_N5: u8 = 37;
    pub const WRIO_SSC_CA: u8 = 38;

    pub fn is_reaction(t: u8) -> bool {
        t >= NONE_STAT
    }
    pub fn is_lunar_react(t: u8) -> bool {
        t == REACTION_LUNAR_CHARGE || t == REACTION_LUNAR_CRYSTALLIZE
    }
    pub fn is_lunar_direct(t: u8) -> bool {
        (DIRECT_LUNAR_CHARGED..=DIRECT_LUNAR_CRYSTALLIZE).contains(&t)
    }
    pub fn is_lunar(t: u8) -> bool {
        is_lunar_react(t) || is_lunar_direct(t)
    }
    pub fn is_stellar_react(t: u8) -> bool {
        t == REACTION_STELLAR_SWIRL
    }
    pub fn is_stellar_direct(t: u8) -> bool {
        t == DIRECT_STELLAR_CONDUCT || t == DIRECT_STELLAR_SWIRL
    }
    pub fn is_stellar(t: u8) -> bool {
        is_stellar_react(t) || is_stellar_direct(t)
    }
    pub fn is_direct(t: u8) -> bool {
        is_lunar_direct(t) || is_stellar_direct(t)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StrikeType {
    #[default]
    Default,
    Pierce,
    Blunt,
    Slash,
    Spear,
}

/// Класс оружия; номера — индексы таблиц энергии от обычных атак.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeaponClass {
    Sword,
    Claymore,
    Spear,
    Bow,
    Catalyst,
}

pub type Durability = f64;
pub const ZERO_DUR: Durability = 0.00000000001;

/// Ключ ауры на цели; порядок — как в gcsim.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuraMod {
    Invalid,
    Electro,
    Pyro,
    Cryo,
    Hydro,
    BurningFuel,
    SpecialDecayDelim,
    Dendro,
    Quicken,
    Frozen,
    Anemo,
    Geo,
    Burning,
}

pub const AURA_MODS: usize = 13;

impl AuraMod {
    pub const ALL: [AuraMod; AURA_MODS] = [
        AuraMod::Invalid,
        AuraMod::Electro,
        AuraMod::Pyro,
        AuraMod::Cryo,
        AuraMod::Hydro,
        AuraMod::BurningFuel,
        AuraMod::SpecialDecayDelim,
        AuraMod::Dendro,
        AuraMod::Quicken,
        AuraMod::Frozen,
        AuraMod::Anemo,
        AuraMod::Geo,
        AuraMod::Burning,
    ];
    pub fn name(self) -> &'static str {
        match self {
            AuraMod::Electro => "electro",
            AuraMod::Pyro => "pyro",
            AuraMod::Cryo => "cryo",
            AuraMod::Hydro => "hydro",
            AuraMod::BurningFuel => "dendro-fuel",
            AuraMod::Dendro => "dendro",
            AuraMod::Quicken => "quicken",
            AuraMod::Frozen => "frozen",
            AuraMod::Anemo => "anemo",
            AuraMod::Geo => "geo",
            AuraMod::Burning => "burning",
            _ => "",
        }
    }
    pub fn element(self) -> Element {
        match self {
            AuraMod::Electro => Element::Electro,
            AuraMod::Pyro => Element::Pyro,
            AuraMod::Cryo => Element::Cryo,
            AuraMod::Hydro => Element::Hydro,
            AuraMod::BurningFuel => Element::Dendro,
            AuraMod::Dendro => Element::Dendro,
            AuraMod::Quicken => Element::Quicken,
            AuraMod::Frozen => Element::Frozen,
            AuraMod::Anemo => Element::Anemo,
            AuraMod::Geo => Element::Geo,
            AuraMod::Burning => Element::Pyro,
            _ => Element::None,
        }
    }
}

/// Что за цель: враг, игрок или гаджет.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetKind {
    Enemy,
    Player,
    Gadget,
}

/// Ссылка на цель внутри боя.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetRef {
    Player,
    Enemy(usize),
    /// Гаджет по ключу цели.
    Gadget(i32),
}

impl TargetRef {
    pub fn kind(self) -> TargetKind {
        match self {
            TargetRef::Player => TargetKind::Player,
            TargetRef::Enemy(_) => TargetKind::Enemy,
            TargetRef::Gadget(_) => TargetKind::Gadget,
        }
    }
}

/// Параметры действия (`skill[hold=1]`), отсортированы по ключу.
pub type Params = std::collections::BTreeMap<String, i64>;

crate::canon_enum!(Element, Action, AnimState, Failure, StrikeType, WeaponClass, AuraMod, TargetKind);

impl crate::sim::data::Canon for TargetRef {
    fn canon(&self, w: &mut crate::sim::data::Words) {
        match *self {
            TargetRef::Player => w.word(0),
            TargetRef::Enemy(i) => {
                w.word(1);
                w.word(i as u64);
            }
            TargetRef::Gadget(k) => {
                w.word(2);
                w.word(k as u64);
            }
        }
    }
}
