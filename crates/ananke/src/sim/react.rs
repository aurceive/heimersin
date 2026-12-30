//! Auras on the targets and reactions: applying and decay of auras, vaporize, melt, overload, electro-charged and
//! Lunar-Charged, freeze and shatter, superconduct, Stellar-Conduct with the Polestar Field, swirl, quicken with
//! aggravate and spread, burning. Bloom and its cores are in bloom.rs. There are no geo reactions yet: a geo hit fails.

use crate::num::{Num, Real, num, pick_lt};
use super::data::At;
use super::combat::{AttackEvent, AttackInfo, AttackPattern, Gadget, GadgetTyp, Pos, Snapshot};
use super::event::{Args, Ev};
use super::mods::Mod;
use super::types::{
    AURA_MODS, AuraMod, Durability, Element, StrikeType, TargetKind, TargetRef, ZERO_DUR, st, tag, zero_stats,
};
use super::Sim;
use crate::sim::tables::icd;

pub const MAX_CHARS: usize = 4;

pub const STELLAR_SWIRL_ENABLE_KEY: &str = "stellar-swirl-enabled";
/// Статус отряда после звёздного рассеивания.
pub const STELLAR_SWIRL_KEY: &str = "stellar-swirl";
pub const STELLAR_CONDUCT_ENABLE_KEY: &str = "stellar-conduct-enabled";
pub const SUPERCONDUCT_SHRED_KEY: &str = "superconduct-phys-shred";
pub const POLESTAR_FIELD_KEY: &str = "polestar-field";
pub const STELLAR_CONDUCT_SHRED_KEY: &str = "polestar-field-phys-shred";
pub const POLESTAR_FIELD_BONUS_STACKS_KEY: &str = "polestar-field-bonus-stacks";
pub const POLESTAR_FIELD_STACKS_KEY: &str = "polestar-field-stacks";
pub const STELLAR_SWIRL_BONUS_MULT_KEY: &str = "stellar-swirl-bonus-mult";
pub const LUNAR_CHARGE_ENABLE_KEY: &str = "lunarcharge-enabled";
/// Облако лунного заряда (общий статус).
pub const LC_KEY: &str = "lunarcharged-cloud";
/// Шанс лишнего удара лунного заряда.
pub const LUNAR_EXTRA_KEY: &str = "lunarcrystallize-bonus-hit-chance";
const LC_ICD_KEY: &str = "lunarcharged-cloud-icd";
const LC_SHARE: [f64; MAX_CHARS] = [0.6, 0.3, 0.05, 0.05];
const SSW_CONTRIBUTION_KEY: &str = "stellar-swirl-contribution-";
const SSW_OWNER_KEY: &str = "stellar-swirl-owner";
const SSW_STACK_KEY: &str = "stellar-swirl-stacks";
const SSW_MAX_STACKS: f64 = 6.0;
const SSW_DURATION: i32 = 181;
const SSW_MULT: [f64; 7] = [0.0, 2.0, 2.0, 3.0, 3.0, 3.0, 3.0];
const SSW_RADIUS: [f64; 7] = [0.0, 6.0, 6.0, 8.0, 8.0, 8.0, 8.0];
/// После взрыва вихря следующий прыжок — высокий, из него возможна только атака в падении.
pub const SSW_AIRBORNE_KEY: &str = "ssw-airborne-buff";
const SSC_RECORD_KEY: &str = "polestar-field-recorded";
const SSC_STACK_ICD_KEY: &str = "polestar-field-icd";
const SSC_FIELD_DUR: i32 = 6 * 60;
const SSC_STACK_ICD_DUR: i32 = 6;
const SSC_MAX_STACKS: f64 = 12.0;
const SSC_THINK_INTERVAL: i32 = 4 * 60;
const SSC_BUFF_DUR: i32 = SSC_THINK_INTERVAL + 1;

pub const STELLARCONDUCT_MULT: [f64; 13] = [1.0, 1.45, 1.5, 1.55, 1.6, 1.65, 1.7, 1.75, 1.8, 1.85, 1.9, 1.95, 2.0];
const STELLAR_CONDUCT_BUFF: [f64; 13] = [0.2, 0.29, 0.3, 0.31, 0.32, 0.33, 0.34, 0.35, 0.36, 0.37, 0.38, 0.39, 0.4];

/// The tick of burning, in the enemy's frames; the least decay of its fuel.
const BURNING_TICK: i32 = 15;
const FUEL_DECAY_MIN: Durability = 10.0 / 60.0;

const FRZ_DELTA: Durability = 2.5 / (60.0 * 60.0);
const FRZ_DECAY_CAP: Durability = 10.0 / 60.0;

#[derive(Clone)]
pub struct Reactable {
    pub durability: [[Durability; MAX_CHARS]; AURA_MODS],
    pub decay_rate: [Durability; AURA_MODS],
    pub freeze_resist: f64,
    ec_tick_src: i32,
    /// Attack of the next electro-charged ticks: the last one who triggered it.
    ec_atk: Option<(AttackInfo, Snapshot)>,
    burning_tick_src: i32,
    /// Attack of the next burning ticks: the last pyro or dendro hit sets it.
    burning_atk: Option<(AttackInfo, Snapshot)>,
    superconduct_gcd: i32,
    overload_gcd: i32,
    shatter_gcd: i32,
    /// Рассеивание: электро, пиро, гидро, крио.
    swirl_gcd: [i32; 4],
    pub(super) crystallize_gcd: i32,
    /// Кто последним вызвал лунный заряд.
    lc_owner: usize,
}

impl Reactable {
    pub fn new() -> Reactable {
        let mut r = Reactable {
            durability: [[0.0; MAX_CHARS]; AURA_MODS],
            decay_rate: [0.0; AURA_MODS],
            freeze_resist: 0.0,
            ec_tick_src: -1,
            ec_atk: None,
            burning_tick_src: -1,
            burning_atk: None,
            superconduct_gcd: -1,
            overload_gcd: -1,
            shatter_gcd: -1,
            swirl_gcd: [-1; 4],
            crystallize_gcd: -1,
            lc_owner: 0,
        };
        r.decay_rate[AuraMod::Frozen as usize] = FRZ_DECAY_CAP;
        r
    }
    pub fn any(&self) -> bool {
        self.durability.iter().flatten().any(|&d| d > ZERO_DUR)
    }
    pub fn aura_dur(&self, m: AuraMod) -> Durability {
        self.durability[m as usize].iter().copied().fold(f64::NEG_INFINITY, f64::max)
    }
    pub fn aura_contains(&self, e: Element) -> bool {
        if e == Element::None {
            return false;
        }
        for m in AuraMod::ALL {
            if m.element() == e && self.aura_dur(m) > ZERO_DUR {
                return true;
            }
        }
        e == Element::Cryo && self.aura_dur(AuraMod::Frozen) > ZERO_DUR
    }
}

impl Default for Reactable {
    fn default() -> Self {
        Reactable::new()
    }
}

fn aura_of(e: Element) -> Option<AuraMod> {
    Some(match e {
        Element::Pyro => AuraMod::Pyro,
        Element::Electro => AuraMod::Electro,
        Element::Hydro => AuraMod::Hydro,
        Element::Cryo => AuraMod::Cryo,
        Element::Dendro => AuraMod::Dendro,
        _ => return None,
    })
}

/// Рассеивание по стихиям: аура, событие, метки, имя.
const SWIRLS: [(AuraMod, Element, Ev, u8, u16, &str); 5] = [
    (AuraMod::Electro, Element::Electro, Ev::SwirlElectro, tag::SWIRL_ELECTRO, icd::TAG_SWIRL_ELECTRO, "swirl-electro"),
    (AuraMod::Pyro, Element::Pyro, Ev::SwirlPyro, tag::SWIRL_PYRO, icd::TAG_SWIRL_PYRO, "swirl-pyro"),
    (AuraMod::Hydro, Element::Hydro, Ev::SwirlHydro, tag::SWIRL_HYDRO, icd::TAG_SWIRL_HYDRO, "swirl-hydro"),
    (AuraMod::Cryo, Element::Cryo, Ev::SwirlCryo, tag::SWIRL_CRYO, icd::TAG_SWIRL_CRYO, "swirl-cryo"),
    // the ice is swirled as cryo
    (AuraMod::Frozen, Element::Cryo, Ev::SwirlCryo, tag::SWIRL_CRYO, icd::TAG_SWIRL_CRYO, "swirl-cryo"),
];

impl Sim {
    pub(super) fn rx(&mut self, t: TargetRef) -> &mut Reactable {
        match t {
            TargetRef::Enemy(i) => &mut self.combat.enemies[i].aura,
            TargetRef::Player => &mut self.combat.player_aura,
            TargetRef::Gadget(k) => self.combat.gadget_mut(k).and_then(|g| g.aura.as_deref_mut()).expect("gadget aura"),
        }
    }
    fn rx_ref(&self, t: TargetRef) -> &Reactable {
        match t {
            TargetRef::Enemy(i) => &self.combat.enemies[i].aura,
            TargetRef::Player => &self.combat.player_aura,
            TargetRef::Gadget(k) => self.combat.gadget(k).and_then(|g| g.aura.as_deref()).expect("gadget aura"),
        }
    }
    pub fn aura_contains(&self, t: TargetRef, e: Element) -> bool {
        self.rx_ref(t).aura_contains(e)
    }
    pub fn aura_dur(&self, t: TargetRef, m: AuraMod) -> Durability {
        self.rx_ref(t).aura_dur(m)
    }

    /// The enemy burns now.
    pub fn burning(&self, e: usize) -> bool {
        [AuraMod::BurningFuel, AuraMod::Burning].into_iter().all(|m| self.aura_dur(TargetRef::Enemy(e), m) > ZERO_DUR)
    }

    pub fn set_aura_durability(&mut self, t: TargetRef, m: AuraMod, dur: Durability, src: usize) {
        self.rx(t).durability[m as usize][src] = dur;
        self.emit(Ev::AuraDurabilityAdded, &mut Args::AuraAdded { target: t, aura: m, dur });
    }
    fn add_durability(&mut self, t: TargetRef, m: AuraMod, amt: Durability, src: usize) {
        self.rx(t).durability[m as usize][src] += amt;
        self.emit(Ev::AuraDurabilityAdded, &mut Args::AuraAdded { target: t, aura: m, dur: amt });
    }
    pub(super) fn reduce_mod(&mut self, t: TargetRef, m: AuraMod, amt: Durability) {
        let r = self.rx(t);
        for d in r.durability[m as usize].iter_mut() {
            *d -= amt.min(*d);
        }
        if r.aura_dur(m) <= ZERO_DUR {
            self.emit(Ev::AuraDurabilityDepleted, &mut Args::AuraDepleted { target: t, aura: m, as_element: false });
        }
    }
    pub(super) fn reduce(&mut self, t: TargetRef, e: Element, dur: Durability, factor: Durability) -> Durability {
        let m = dur * factor;
        let mut reduced: Durability = 0.0;
        for i in AuraMod::ALL {
            if i.element() != e {
                continue;
            }
            let have = self.rx(t).aura_dur(i);
            if have < ZERO_DUR {
                continue;
            }
            let red = m.min(have);
            self.reduce_mod(t, i, red);
            if red > reduced {
                reduced = red;
            }
        }
        reduced / factor
    }
    fn remove_mod(&mut self, t: TargetRef, m: AuraMod) {
        let r = self.rx(t);
        r.durability[m as usize] = [0.0; MAX_CHARS];
        r.decay_rate[m as usize] = 0.0;
        self.emit(Ev::AuraDurabilityDepleted, &mut Args::AuraDepleted { target: t, aura: m, as_element: false });
    }
    fn deplete(&mut self, t: TargetRef, m: AuraMod) {
        if self.rx(t).aura_dur(m) <= ZERO_DUR {
            self.rx(t).decay_rate[m as usize] = 0.0;
            self.emit(Ev::AuraDurabilityDepleted, &mut Args::AuraDepleted { target: t, aura: m, as_element: true });
        }
    }

    pub(super) fn react_tick(&mut self, t: TargetRef) {
        for i in AuraMod::ALL[..AuraMod::SpecialDecayDelim as usize].iter().copied() {
            let rate = self.rx(t).decay_rate[i as usize];
            if rate == 0.0 {
                continue;
            }
            if self.rx(t).aura_dur(i) > ZERO_DUR {
                self.reduce_mod(t, i, rate);
                self.deplete(t, i);
            }
        }
        if self.rx(t).burning_tick_src > -1 && self.aura_dur(t, AuraMod::BurningFuel) < ZERO_DUR {
            // the fuel is out: the fire dies and takes all dendro with it
            self.rx(t).burning_tick_src = -1;
            for m in [AuraMod::Burning, AuraMod::Dendro, AuraMod::Quicken] {
                self.remove_mod(t, m);
            }
        }
        for i in [AuraMod::Dendro, AuraMod::Quicken] {
            if self.aura_dur(t, i) < ZERO_DUR {
                continue;
            }
            // while something burns, dendro goes at the pace of the fuel
            let r = self.rx_ref(t);
            let own = r.decay_rate[i as usize];
            let rate = match r.decay_rate[AuraMod::BurningFuel as usize] {
                _ if r.aura_dur(AuraMod::BurningFuel) <= ZERO_DUR => own,
                fuel if i == AuraMod::Dendro => fuel.max(own * 2.0),
                fuel => fuel,
            };
            self.reduce_mod(t, i, rate);
            self.deplete(t, i);
        }
        let r = self.rx(t);
        if r.aura_dur(AuraMod::Frozen) > ZERO_DUR {
            // decay speeds up while frozen: d(t) = d0 - k t - 1.25 t^2
            r.decay_rate[AuraMod::Frozen as usize] += FRZ_DELTA;
            let rate = r.decay_rate[AuraMod::Frozen as usize] / (1.0 - r.freeze_resist);
            self.reduce_mod(t, AuraMod::Frozen, rate);
            self.check_freeze(t);
        } else if r.decay_rate[AuraMod::Frozen as usize] > FRZ_DECAY_CAP {
            let d = &mut r.decay_rate[AuraMod::Frozen as usize];
            *d -= FRZ_DELTA * 2.0;
            if *d < FRZ_DECAY_CAP {
                *d = FRZ_DECAY_CAP;
            }
        }
        if self.rx(t).ec_tick_src > -1 && !self.has_ec(t) {
            self.rx(t).ec_tick_src = -1;
        }
    }

    /// Puts an element on the player for `f` frames.
    pub fn self_infusion(&mut self, e: Element, dur: Durability, f: i32) {
        let (t, src) = (TargetRef::Player, self.player.active);
        let m = aura_of(e).expect("an element with an aura");
        let have = self.aura_dur(t, m);
        // a refill keeps the decay rate
        if have < dur {
            self.set_aura_durability(t, m, dur, src);
        }
        if have <= ZERO_DUR {
            self.rx(t).decay_rate[m as usize] = dur / f as f64;
        }
    }

    pub fn attach_or_refill(&mut self, t: TargetRef, a: &AttackEvent) -> bool {
        if a.info.durability < ZERO_DUR || a.reacted {
            return false;
        }
        let Some(m) = aura_of(a.info.element) else { return false };
        let dur = a.info.durability;
        let amt = 0.8 * dur;
        let length = 6.0 * dur + 420.0;
        let src = a.info.actor;
        if m == AuraMod::Pyro {
            self.attach_refresh(t, m, amt, length, src);
            return true;
        }
        // наложение: прибавка до нового значения, срок распада не меняется
        if self.rx(t).aura_dur(m) > ZERO_DUR {
            let add = (amt - self.rx(t).durability[m as usize][src]).max(0.0);
            if add > 0.0 {
                self.add_durability(t, m, add, src);
            }
        } else {
            self.set_aura_durability(t, m, amt, src);
            if length > ZERO_DUR {
                self.rx(t).decay_rate[m as usize] = amt / length;
            }
        }
        true
    }

    /// Pyro and quicken: a new value replaces the old one, unless it is smaller, and the decay starts anew.
    fn attach_refresh(&mut self, t: TargetRef, m: AuraMod, amt: Durability, length: Durability, src: usize) {
        if amt < self.rx(t).aura_dur(m) {
            return;
        }
        self.set_aura_durability(t, m, amt, src);
        if amt >= self.rx(t).aura_dur(m) {
            self.rx(t).decay_rate[m as usize] = amt / length;
        }
    }

    /// Реакции удара со стихией по цели с аурой.
    pub fn react(&mut self, t: TargetRef, a: &mut AttackEvent) {
        self.emit(Ev::ElementApplied, &mut Args::Hit { target: t, atk: a });
        self.react_quietly(t, a);
    }

    /// The same, but nobody is told that an element was applied: in gcsim the gadgets of characters do not count.
    pub(super) fn react_quietly(&mut self, t: TargetRef, a: &mut AttackEvent) {
        match a.info.element {
            Element::Electro => {
                self.try_catalyze(t, a);
                self.try_overload(t, a);
                self.try_electro_charged(t, a);
                self.try_frozen_superconduct(t, a);
                self.try_superconduct(t, a);
                self.try_quicken(t, a);
            }
            Element::Cryo => {
                self.try_superconduct(t, a);
                self.try_melt(t, a);
                self.try_freeze(t, a);
            }
            Element::Pyro => {
                self.try_overload(t, a);
                self.try_vaporize(t, a);
                self.try_melt(t, a);
                self.try_burning(t, a);
            }
            Element::Anemo => {
                self.try_swirl(t, a, 0);
                self.try_swirl(t, a, 1);
                self.try_swirl(t, a, 2);
                self.try_swirl(t, a, 3);
                self.try_swirl(t, a, 4);
            }
            Element::Hydro => {
                self.try_vaporize(t, a);
                self.try_freeze(t, a);
                self.try_bloom(t, a);
                self.try_electro_charged(t, a);
            }
            Element::Dendro => {
                self.try_catalyze(t, a);
                self.try_quicken(t, a);
                self.try_burning(t, a);
                self.try_bloom(t, a);
            }
            Element::Geo => self.try_crystallize(t, a),
            _ => {}
        }
    }

    /// A hit of the party on a gadget of a character that reacts as an enemy does. Of what is put on it, only cryo stays.
    pub(super) fn hit_reacting_gadget(&mut self, key: i32, atk: &mut AttackEvent) {
        let me = TargetRef::Gadget(key);
        self.emit(Ev::GadgetHit, &mut Args::Hit { target: me, atk });
        self.try_shatter(me, atk);
        if atk.info.durability <= 0.0 {
            return;
        }
        atk.info.durability *= self.will_apply_ele(me, atk.info.icd_tag, atk.info.icd_group, atk.info.actor);
        if atk.info.durability > 0.0 && atk.info.element != Element::Physical {
            self.react_quietly(me, atk);
        }
        if atk.info.element == Element::Cryo && atk.info.durability >= ZERO_DUR && !atk.reacted {
            let hold = |sim: &mut Sim, (me, atk): &(TargetRef, AttackEvent)| {
                if sim.combat.base(*me).is_some() {
                    sim.attach_or_refill(*me, atk);
                }
            };
            self.add_task((me, atk.clone()), hold, 0);
        }
    }

    /// Aggravate or spread: a hit on quicken gets flat damage from the mastery the character has now.
    fn try_catalyze(&mut self, t: TargetRef, a: &mut AttackEvent) {
        if a.info.durability < ZERO_DUR || self.aura_dur(t, AuraMod::Quicken) < ZERO_DUR {
            return;
        }
        let electro = a.info.element == Element::Electro;
        let (ev, name, mult) = if electro { (Ev::Aggravate, "aggravate", 1.15) } else { (Ev::Spread, "spread", 1.25) };
        self.emit(ev, &mut Args::Hit { target: t, atk: a });
        a.info.catalyzed = true;
        a.info.catalyzed_type = name;
        let em = self.char_stat(a.info.actor, st::EM);
        let bonus = 1.0 + (5.0 * em) / (1200.0 + em) + self.react_bonus(a.info.actor, &a.info);
        a.info.flat_dmg += mult * bonus * self.level_base(a.info.actor);
    }

    fn try_quicken(&mut self, t: TargetRef, a: &mut AttackEvent) {
        let other = if a.info.element == Element::Electro { AuraMod::Dendro } else { AuraMod::Electro };
        let dur = a.info.durability;
        if dur < ZERO_DUR || self.aura_dur(t, other) < ZERO_DUR {
            return;
        }
        let used = self.reduce(t, other.element(), dur, 1.0);
        Self::spend(a, used);
        self.emit(Ev::Quicken, &mut Args::Hit { target: t, atk: a });
        self.attach_refresh(t, AuraMod::Quicken, used, 12.0 * used + 360.0, a.info.actor);
        if self.aura_dur(t, AuraMod::Hydro) >= ZERO_DUR {
            self.add_task((t, a.clone()), |sim, (t, a)| sim.quicken_bloom(*t, &mut a.clone()), 0);
        }
    }

    /// Pyro and dendro light the target; while it burns, their hits only renew the fire.
    fn try_burning(&mut self, t: TargetRef, a: &mut AttackEvent) {
        if a.info.durability < ZERO_DUR {
            return;
        }
        let dendro = a.info.element == Element::Dendro;
        let (quicken, mut fuel) = (self.aura_dur(t, AuraMod::Quicken), self.aura_dur(t, AuraMod::Dendro));
        if dendro {
            if !self.has_fire(t) {
                return;
            }
            fuel = fuel.max(a.info.durability * 0.8);
        } else if fuel < ZERO_DUR && quicken < ZERO_DUR {
            return;
        }
        let src = a.info.actor;
        if self.aura_dur(t, AuraMod::BurningFuel) >= ZERO_DUR {
            if dendro {
                self.attach_fuel(t, a.info.durability, 0.8, src);
            }
            self.set_burning_atk(t, src);
            return;
        }
        self.attach_fuel(t, fuel.max(quicken), 1.0, src);
        self.remove_mod(t, AuraMod::Burning);
        self.set_aura_durability(t, AuraMod::Burning, 50.0, src);
        self.emit(Ev::Burning, &mut Args::Hit { target: t, atk: a });
        self.set_burning_atk(t, src);
        if let (-1, TargetRef::Enemy(i)) = (self.rx(t).burning_tick_src, t) {
            self.rx(t).burning_tick_src = self.f;
            self.queue_burning_tick(i, self.f, 1);
        }
    }

    fn attach_fuel(&mut self, t: TargetRef, dur: Durability, mult: f64, src: usize) {
        self.remove_mod(t, AuraMod::BurningFuel);
        self.set_aura_durability(t, AuraMod::BurningFuel, mult * dur, src);
        self.rx(t).decay_rate[AuraMod::BurningFuel as usize] = (mult * dur / (6.0 * dur + 420.0)).max(FUEL_DECAY_MIN);
    }

    fn set_burning_atk(&mut self, t: TargetRef, actor: usize) {
        let mut ai = AttackInfo {
            attack_tag: tag::BURNING,
            icd_tag: icd::TAG_BURNING_DAMAGE,
            icd_group: icd::GROUP_BURNING,
            element: Element::Pyro,
            durability: 25.0,
            ..self.reaction_info(t, actor, "burning")
        };
        let em = self.char_stat(actor, st::EM);
        let (flat, snap) = self.calc_reaction_dmg(actor, &ai, em);
        ai.flat_dmg = 0.25 * flat;
        self.rx(t).burning_atk = Some((ai, snap));
        self.note_renewed(None, "burning");
    }

    fn queue_burning_tick(&mut self, i: usize, src: i32, n: i32) {
        self.queue_enemy_task(i, super::task::task((i, At(src), n), |sim, &(i, At(src), n)| sim.burning_tick(i, src, n)), BURNING_TICK);
    }

    fn burning_tick(&mut self, i: usize, src: i32, n: i32) {
        let t = TargetRef::Enemy(i);
        if self.rx(t).burning_tick_src != src || self.aura_dur(t, AuraMod::BurningFuel) < ZERO_DUR || self.aura_dur(t, AuraMod::Burning) < ZERO_DUR {
            return;
        }
        self.lives_by(None, "burning");
        // the ninth tick never comes, in the game as well
        if n != 9 {
            let (ai, snap) = self.rx(t).burning_atk.clone().expect("the attack is set together with the fire");
            let p = self.combat.circle_on_target(Pos::Target(t), None, 1.0);
            self.queue_reaction_with_self_hit(ai, snap, p, 1.0);
        }
        self.queue_burning_tick(i, src, n + 1);
    }

    /// The fire was put out by a reaction with its pyro: no more ticks and no fuel.
    pub(super) fn check_burning(&mut self, t: TargetRef) {
        if self.aura_dur(t, AuraMod::Burning) < ZERO_DUR && self.aura_dur(t, AuraMod::BurningFuel) > ZERO_DUR {
            self.rx(t).burning_tick_src = -1;
            self.remove_mod(t, AuraMod::BurningFuel);
        }
    }

    /// The hit of a dendro reaction on the enemies and its `share` on the character in the same area.
    pub(super) fn queue_reaction_with_self_hit(&mut self, ai: AttackInfo, snap: Snapshot, p: AttackPattern, share: f64) {
        self.queue_attack_with_snap(ai.clone(), snap.clone(), p.clone(), 0, vec![]);
        let abil = format!("{} (self damage)", ai.abil).into();
        let own = AttackInfo { flat_dmg: share * ai.flat_dmg, abil, ..ai };
        self.queue_attack_with_snap(own, snap, AttackPattern { skip: [true, false, true], ..p }, 0, vec![]);
    }

    /// Pyro on the target, burning included.
    fn has_fire(&self, t: TargetRef) -> bool {
        self.aura_dur(t, AuraMod::Pyro) >= ZERO_DUR || self.aura_dur(t, AuraMod::Burning) >= ZERO_DUR
    }

    fn has_ec(&self, t: TargetRef) -> bool {
        self.aura_dur(t, AuraMod::Electro) >= ZERO_DUR && self.aura_dur(t, AuraMod::Hydro) >= ZERO_DUR
    }

    /// Marks the hit as reacted and takes the used part of its gauge.
    pub(super) fn spend(a: &mut AttackEvent, used: Durability) {
        a.info.durability = (a.info.durability - used).max(0.0);
        a.reacted = true;
    }

    fn try_vaporize(&mut self, t: TargetRef, a: &mut AttackEvent) -> bool {
        let dur = a.info.durability;
        let pyro = a.info.element == Element::Pyro;
        let aura = if pyro { AuraMod::Hydro } else { AuraMod::Pyro };
        if dur < ZERO_DUR || if pyro { self.aura_dur(t, aura) < ZERO_DUR } else { !self.has_fire(t) } {
            return false;
        }
        // the game rejects this side of the reaction while the target is frozen
        if pyro && self.aura_dur(t, AuraMod::Frozen) > ZERO_DUR {
            return false;
        }
        let (factor, mult) = if pyro { (0.5, 1.5) } else { (2.0, 2.0) };
        let used = self.reduce(t, aura.element(), dur, factor);
        a.info.amp_mult = mult;
        self.check_burning(t);
        Self::spend(a, used);
        a.info.amped = true;
        a.info.amp_type = "vaporize";
        self.emit(Ev::Vaporize, &mut Args::Hit { target: t, atk: a });
        true
    }

    fn try_melt(&mut self, t: TargetRef, a: &mut AttackEvent) -> bool {
        let dur = a.info.durability;
        if dur < ZERO_DUR {
            return false;
        }
        let used = if a.info.element == Element::Pyro {
            if self.aura_dur(t, AuraMod::Cryo) < ZERO_DUR && self.aura_dur(t, AuraMod::Frozen) < ZERO_DUR {
                return false;
            }
            a.info.amp_mult = 2.0;
            let cryo = self.reduce(t, Element::Cryo, dur, 2.0);
            self.reduce(t, Element::Frozen, dur, 2.0).max(cryo)
        } else {
            if !self.has_fire(t) {
                return false;
            }
            self.reduce(t, Element::Pyro, dur, 0.5);
            self.check_burning(t);
            a.info.amp_mult = 1.5;
            // gcsim does not take the gauge of a cryo hit here; nothing reads it afterwards
            0.0
        };
        Self::spend(a, used);
        a.info.amped = true;
        a.info.amp_type = "melt";
        self.emit(Ev::Melt, &mut Args::Hit { target: t, atk: a });
        true
    }

    fn try_overload(&mut self, t: TargetRef, a: &mut AttackEvent) -> bool {
        let dur = a.info.durability;
        let electro = a.info.element == Element::Electro;
        if dur < ZERO_DUR || !if electro { self.has_fire(t) } else { self.aura_dur(t, AuraMod::Electro) >= ZERO_DUR } {
            return false;
        }
        let used = self.reduce(t, if electro { Element::Pyro } else { Element::Electro }, dur, 1.0);
        if electro {
            self.check_burning(t);
        }
        Self::spend(a, used);
        self.emit(Ev::Overload, &mut Args::Hit { target: t, atk: a });
        let gcd = self.rx(t).overload_gcd;
        if gcd != -1 && self.f < gcd {
            return true;
        }
        self.rx(t).overload_gcd = self.f + 6;
        let mut ai = AttackInfo {
            attack_tag: tag::OVERLOAD,
            icd_tag: icd::TAG_OVERLOAD_DAMAGE,
            icd_group: icd::GROUP_REACTION_B,
            strike_type: StrikeType::Blunt,
            poise_dmg: 90.0,
            element: Element::Pyro,
            ..self.reaction_info(t, a.info.actor, "overload")
        };
        let em = self.char_stat(ai.actor, st::EM);
        let (flat, snap) = self.calc_reaction_dmg(ai.actor, &ai, em);
        ai.flat_dmg = 2.75 * flat;
        let p = self.combat.circle_on_target(Pos::Target(t), None, 3.0);
        self.queue_attack_with_snap(ai, snap, p, 1, vec![]);
        true
    }

    pub(super) fn reaction_info(&self, t: TargetRef, actor: usize, abil: &str) -> AttackInfo {
        AttackInfo { actor, damage_src: self.combat.key_of(t), abil: abil.into(), ignore_def_percent: 1.0, ..Default::default() }
    }

    /// Hydro and electro live together on the target: electro-charged ticks once a second, or, with a
    /// Moonsign character in the party, the Lunar-Charged cloud.
    fn try_electro_charged(&mut self, t: TargetRef, a: &mut AttackEvent) -> bool {
        if self.custom.contains_key(LUNAR_CHARGE_ENABLE_KEY) {
            return self.try_lunar_charged(t, a);
        }
        let other = if a.info.element == Element::Hydro { AuraMod::Electro } else { AuraMod::Hydro };
        if a.info.durability < ZERO_DUR || self.aura_dur(t, AuraMod::Frozen) > ZERO_DUR || self.aura_dur(t, other) < ZERO_DUR {
            return false;
        }
        self.attach_or_refill(t, a);
        a.reacted = true;
        self.emit(Ev::ElectroCharged, &mut Args::Hit { target: t, atk: a });
        let mut ai = AttackInfo {
            attack_tag: tag::EC,
            icd_tag: icd::TAG_EC_DAMAGE,
            icd_group: icd::GROUP_REACTION_B,
            element: Element::Electro,
            ..self.reaction_info(t, a.info.actor, "electrocharged")
        };
        let em = self.char_stat(ai.actor, st::EM);
        let (flat, snap) = self.calc_reaction_dmg(ai.actor, &ai, em);
        ai.flat_dmg = 2.0 * flat;
        self.rx(t).ec_atk = Some((ai, snap));
        self.note_renewed(None, "ec");
        if self.rx(t).ec_tick_src != -1 {
            return true;
        }
        let f = self.f;
        self.rx(t).ec_tick_src = f;
        self.ec_hit(t, 10);
        self.add_task((t, At(f)), |sim, &(t, src)| sim.ec_tick(t, src.0), 70);
        let key = self.ec_key(t);
        self.subscribe(Ev::EnemyDamage, &key, t, |sim, args, &t| {
            let Args::Damage { target, atk, amount } = args else { return };
            // a tick wiped out by its own ICD does not reduce the auras
            if *target != t || atk.info.attack_tag != tag::EC || amount.val() == 0.0 {
                return;
            }
            if !sim.has_ec(t) {
                let key = sim.ec_key(t);
                sim.unsubscribe(Ev::EnemyDamage, &key);
                return;
            }
            sim.add_task(
                t,
                |sim, &t| {
                    sim.reduce_mod(t, AuraMod::Electro, 10.0);
                    sim.reduce_mod(t, AuraMod::Hydro, 10.0);
                    sim.check_ec(t);
                },
                6,
            );
        });
        true
    }

    fn ec_key(&self, t: TargetRef) -> String {
        format!("ec-{}", self.combat.key_of(t))
    }

    fn ec_hit(&mut self, t: TargetRef, delay: i32) {
        let Some((ai, snap)) = self.rx(t).ec_atk.clone() else { return };
        let p = self.combat.single_target(self.combat.key_of(t));
        self.queue_attack_with_snap(ai, snap, p, delay, vec![]);
    }

    fn ec_tick(&mut self, t: TargetRef, src: i32) {
        if self.rx(t).ec_tick_src != src || !self.has_ec(t) {
            return;
        }
        self.lives_by(None, "ec");
        self.ec_hit(t, 0);
        self.add_task((t, At(src)), |sim, &(t, src)| sim.ec_tick(t, src.0), 60);
    }

    pub(super) fn check_ec(&mut self, t: TargetRef) {
        if !self.has_ec(t) {
            self.rx(t).ec_tick_src = -1;
            let key = self.ec_key(t);
            self.unsubscribe(Ev::EnemyDamage, &key);
        }
    }

    fn try_freeze(&mut self, t: TargetRef, a: &mut AttackEvent) -> bool {
        let dur = a.info.durability;
        let cryo = a.info.element == Element::Cryo;
        let aura = if cryo { AuraMod::Hydro } else { AuraMod::Cryo };
        let have = self.aura_dur(t, aura);
        if dur < ZERO_DUR || have < ZERO_DUR {
            return false;
        }
        // the frozen aura belongs to those who brought cryo
        let old = self.rx(t).durability[AuraMod::Cryo as usize];
        let who: [bool; MAX_CHARS] = std::array::from_fn(|c| if cryo { c == a.info.actor } else { old[c] > ZERO_DUR });
        let used = have.min(dur);
        if self.rx(t).freeze_resist < 1.0 {
            self.attach_frozen(t, 2.0 * used, who);
        }
        self.reduce_mod(t, aura, used);
        // gcsim leaves the gauge of a cryo hit as it is; nothing reads it afterwards
        Self::spend(a, if cryo { 0.0 } else { used });
        self.emit(Ev::Frozen, &mut Args::Hit { target: t, atk: a });
        true
    }

    /// Adds up to `amt` of the frozen aura; its decay rate stays as it is.
    fn attach_frozen(&mut self, t: TargetRef, amt: Durability, who: [bool; MAX_CHARS]) {
        let m = AuraMod::Frozen;
        let fresh = self.aura_dur(t, m) <= ZERO_DUR;
        for c in (0..MAX_CHARS).filter(|&c| who[c]) {
            if fresh {
                self.set_aura_durability(t, m, amt, c);
            } else {
                let add = amt - self.rx(t).durability[m as usize][c];
                if add > 0.0 {
                    self.add_durability(t, m, add, c);
                }
            }
        }
    }

    /// Blunt hits wear the ice down, blunt and geo hits shatter it.
    pub(super) fn try_shatter(&mut self, t: TargetRef, a: &mut AttackEvent) {
        let blunt = a.info.strike_type == StrikeType::Blunt;
        if self.aura_dur(t, AuraMod::Frozen) >= ZERO_DUR && blunt {
            self.reduce_mod(t, AuraMod::Frozen, 0.15 * a.info.poise_dmg);
            self.check_freeze(t);
        }
        if self.aura_dur(t, AuraMod::Frozen) < ZERO_DUR || !blunt && a.info.element != Element::Geo {
            return;
        }
        self.reduce_mod(t, AuraMod::Frozen, 200.0);
        self.check_freeze(t);
        self.emit(Ev::Shatter, &mut Args::Hit { target: t, atk: a });
        let gcd = self.rx(t).shatter_gcd;
        if gcd != -1 && self.f < gcd {
            return;
        }
        self.rx(t).shatter_gcd = self.f + 12;
        let mut ai = AttackInfo {
            attack_tag: tag::SHATTER,
            icd_tag: icd::TAG_SHATTER,
            icd_group: icd::GROUP_REACTION_A,
            element: Element::Physical,
            ..self.reaction_info(t, a.info.actor, "shatter")
        };
        let em = self.char_stat(ai.actor, st::EM);
        let (flat, snap) = self.calc_reaction_dmg(ai.actor, &ai, em);
        ai.flat_dmg = 3.0 * flat;
        let p = self.combat.single_target(self.combat.key_of(t));
        self.queue_attack_with_snap(ai, snap, p, 0, vec![]);
    }

    /// The ice is gone: an empty hit tells the kits about it, as in gcsim.
    pub(super) fn check_freeze(&mut self, t: TargetRef) {
        if self.aura_dur(t, AuraMod::Frozen) > ZERO_DUR {
            return;
        }
        self.emit(Ev::AuraDurabilityDepleted, &mut Args::AuraDepleted { target: t, aura: AuraMod::Frozen, as_element: true });
        let ai = AttackInfo { source_is_sim: true, ignore_def_percent: 0.0, ..self.reaction_info(t, 0, "Freeze Broken") };
        let p = self.combat.single_target(self.combat.key_of(t));
        self.queue_attack(ai, p, -1, 0, vec![]);
    }

    /// Рассеивание стихии `k` (порядок — как в `swirl_gcd`): удар по самой цели и, через 4 кадра,
    /// по остальным вокруг неё.
    fn try_swirl(&mut self, t: TargetRef, a: &mut AttackEvent, k: usize) -> bool {
        let (m, ele, ev, ..) = SWIRLS[k];
        if ele == Element::Cryo && self.custom.contains_key(STELLAR_SWIRL_ENABLE_KEY) {
            return self.try_stellar_swirl(t, a, m);
        }
        let src = a.info.durability;
        if src < ZERO_DUR || self.aura_dur(t, m) < ZERO_DUR {
            return false;
        }
        let used = self.reduce(t, m.element(), src, 0.5);
        let dur = if used < src { 1.25 * (0.5 * used - 1.0) + 25.0 } else { 1.25 * (src - 1.0) + 25.0 };
        a.info.durability -= used;
        a.reacted = true;
        if m == AuraMod::Pyro {
            self.check_burning(t);
        }
        self.emit(ev, &mut Args::Hit { target: t, atk: a });
        let gcd = self.rx(t).swirl_gcd[k.min(3)];
        if gcd == -1 || self.f >= gcd {
            self.queue_swirl(t, a.info.actor, k, dur);
        }
        // рядом с электро бывает гидро: остаток удара рассеивает и его
        if ele == Element::Electro && a.info.durability > ZERO_DUR && self.aura_dur(t, AuraMod::Hydro) > ZERO_DUR {
            self.try_swirl(t, a, 2);
            self.check_ec(t);
        }
        if m == AuraMod::Frozen {
            self.check_freeze(t);
        }
        true
    }

    fn queue_swirl(&mut self, t: TargetRef, actor: usize, k: usize, dur: Durability) {
        let (_, ele, _, attack_tag, icd_tag, name) = SWIRLS[k];
        self.rx(t).swirl_gcd[k.min(3)] = self.f + 6;
        let key = self.combat.key_of(t);
        let mut ai = AttackInfo {
            actor,
            damage_src: key,
            abil: name.into(),
            attack_tag,
            icd_tag,
            icd_group: icd::GROUP_REACTION_A,
            strike_type: StrikeType::Default,
            element: ele,
            ignore_def_percent: 1.0,
            ..Default::default()
        };
        let em = self.char_stat(actor, st::EM);
        let (flat, snap) = self.calc_reaction_dmg(actor, &ai, em);
        ai.flat_dmg = num(0.6 * flat);
        let own = self.combat.single_target(key);
        self.queue_attack_with_snap(ai.clone(), snap.clone(), own, 1, vec![]);
        if ele == Element::Hydro {
            ai.flat_dmg = num(0.0);
        }
        ai.durability = dur;
        ai.abil += " (aoe)";
        let mut p = self.combat.circle_on_target(Pos::Target(t), None, 5.0);
        p.ignored = vec![key];
        self.queue_attack_with_snap(ai, snap, p, 5, vec![]);
    }

    /// Лунный заряд: гидро и электро на цели живут вместе, над полем висит облако и раз в 2 с бьёт.
    fn try_lunar_charged(&mut self, t: TargetRef, a: &mut AttackEvent) -> bool {
        let other = if a.info.element == Element::Hydro { AuraMod::Electro } else { AuraMod::Hydro };
        if a.info.durability < ZERO_DUR || self.aura_dur(t, AuraMod::Frozen) > ZERO_DUR || self.aura_dur(t, other) < ZERO_DUR {
            return false;
        }
        self.attach_or_refill(t, a);
        a.reacted = true;
        self.emit(Ev::LunarCharged, &mut Args::Hit { target: t, atk: a });
        self.rx(t).lc_owner = a.info.actor;
        if self.status_duration(LC_KEY) == 0 {
            let f = self.f;
            self.vars.insert("lunarcharged-cloud-last", f as f64);
            self.add_task(At(f), |sim, src| sim.lc_tick(src.0), 9);
        }
        self.add_global_status(LC_KEY, 330);
        true
    }

    fn lc_tick(&mut self, src: i32) {
        if self.vars.get("lunarcharged-cloud-last").copied() != Some(src as f64) || self.status_duration(LC_KEY) == 0 {
            return;
        }
        self.lives_by(None, LC_KEY);
        let area = self.combat.circle_on_target(Pos::Target(TargetRef::Player), None, 8.0);
        for e in self.combat.enemies_within(&area) {
            let t = TargetRef::Enemy(e);
            if self.combat.enemies[e].status_active(LC_ICD_KEY, self.f)
                || self.aura_dur(t, AuraMod::Electro) <= ZERO_DUR
                || self.aura_dur(t, AuraMod::Hydro) <= ZERO_DUR
            {
                continue;
            }
            self.enemy_add_status(e, LC_ICD_KEY, 120, true);
            let r = self.rx(t);
            let who: [bool; MAX_CHARS] = std::array::from_fn(|c| {
                r.durability[AuraMod::Hydro as usize][c] > ZERO_DUR || r.durability[AuraMod::Electro as usize][c] > ZERO_DUR
            });
            self.lc_attack(t, who, true);
            if let Some(&p) = self.custom.get(LUNAR_EXTRA_KEY) {
                if self.roll("lunar-charged-extra", p) {
                    self.add_task((t, who), |sim, &(t, who)| sim.lc_attack(t, who, false), 36);
                }
            }
        }
        self.add_task(At(src), |sim, src| sim.lc_tick(src.0), 6);
    }

    /// Удар облака: у каждого, чья аура на цели, — свой вклад с критом, и вклады идут по убыванию с
    /// долями [`LC_SHARE`]. При среднем крите — точное ожидание по всем исходам критов.
    fn lc_attack(&mut self, t: TargetRef, who: [bool; MAX_CHARS], consume: bool) {
        let key = self.combat.key_of(t);
        let p = self.combat.single_target(key);
        let mut ai = AttackInfo {
            damage_src: key,
            abil: "lunarcharged".into(),
            attack_tag: tag::REACTION_LUNAR_CHARGE,
            icd_tag: icd::TAG_NONE,
            icd_group: icd::GROUP_DEFAULT,
            strike_type: StrikeType::Default,
            element: Element::Electro,
            ignore_def_percent: 1.0,
            ..Default::default()
        };
        let parts = self.shared_snaps(&ai, who);
        let Some((flat, snap)) = self.shared_dmg(t, &ai, &p, parts, 3.0, 1.0) else { return };
        ai.flat_dmg = num(flat);
        ai.actor = self.rx(t).lc_owner;
        let cb = consume.then(|| {
            super::combat::cb_fn(t, |sim, _, &t| {
                sim.reduce_mod(t, AuraMod::Electro, 10.0);
                sim.reduce_mod(t, AuraMod::Hydro, 10.0);
            })
        });
        self.queue_attack_with_snap(ai, snap, p, 0, vec![cb]);
    }

    /// Stats of the characters a shared reaction comes from, as they are now.
    pub(super) fn shared_snaps(&mut self, ai: &AttackInfo, who: [bool; MAX_CHARS]) -> Vec<(usize, Snapshot)> {
        let mut ai = ai.clone();
        let mut out = vec![];
        for c in (0..self.chars.len()).filter(|&c| who[c]) {
            ai.actor = c;
            out.push((c, self.snapshot(c, &mut ai)));
        }
        out
    }

    /// Урон реакции от нескольких героев: у каждого свой вклад с критом, вклады идут по убыванию с долями
    /// [`LC_SHARE`]. `k` — множитель реакции, `mult` — множитель удара. При среднем крите — точное ожидание по
    /// всем исходам критов. `None` — вклада нет ни у кого.
    pub(super) fn shared_dmg(
        &mut self,
        t: TargetRef,
        ai: &AttackInfo,
        p: &AttackPattern,
        who: Vec<(usize, Snapshot)>,
        k: f64,
        mult: f64,
    ) -> Option<(Num, Snapshot)> {
        let mut ai = ai.clone();
        // урон без крита, шанс и урон крита
        let mut parts: Vec<(Num, Num, Num)> = vec![];
        for (c, snapshot) in who {
            ai.actor = c;
            let mut ae = AttackEvent {
                info: ai.clone(),
                pattern: p.clone(),
                snapshot,
                source_frame: self.f,
                callbacks: vec![],
                reacted: false,
            };
            self.emit(Ev::SpecialReactionAttack, &mut Args::Hit { target: t, atk: &mut ae });
            let s = ae.snapshot.stats;
            let em = s[st::EM];
            let react = self.react_bonus(c, &ae.info);
            let base = self.level_base(c);
            let dmg = (k * (1.0 + (6.0 * em) / (2000.0 + em) + react) * base * (1.0 + ae.info.base_dmg_bonus) + ae.info.flat_dmg)
                * (1.0 + ae.info.elevation);
            let dmg = mult * dmg;
            parts.push((dmg, s[st::CR], s[st::CD]));
        }
        if parts.is_empty() {
            return None;
        }
        // урон и был ли крит у главного вклада
        let total = |crits: &dyn Fn(usize) -> bool| {
            let mut v: Vec<(Num, Num)> = parts.iter().enumerate().map(|(i, x)| if crits(i) { (x.0 * (1.0 + x.2), num(1.0)) } else { (x.0, num(0.0)) }).collect();
            // по убыванию, соседними обменами: в журнале порядок вкладов — часть формулы, а не охрана
            for end in (1..v.len()).rev() {
                for i in 0..end {
                    let (a, b) = (v[i], v[i + 1]);
                    v[i] = (pick_lt(a.0, b.0, b.0, a.0), pick_lt(a.0, b.0, b.1, a.1));
                    v[i + 1] = (pick_lt(a.0, b.0, a.0, b.0), pick_lt(a.0, b.0, a.1, b.1));
                }
            }
            (v.iter().zip(LC_SHARE).fold(num(0.0), |s, (d, k)| s + d.0 * k), v[0].1)
        };
        let (flat, crit) = match self.flags.fixed_rand {
            Some(x) => total(&|i| x <= parts[i].1),
            None if self.flags.mean_crit => (0..1u32 << parts.len()).fold((num(0.0), num(0.0)), |s, m| {
                let on = |i: usize| m >> i & 1 == 1;
                let w: Num = parts.iter().enumerate().map(|(i, x)| if on(i) { x.1.clamp(0.0, 1.0) } else { 1.0 - x.1.clamp(0.0, 1.0) }).product();
                // нулевой вес ничего не меняет, но при другой сборке он не нулевой
                if cfg!(feature = "journal") || w > 0.0 {
                    let (d, c) = total(&on);
                    (s.0 + w * d, s.1 + w * c)
                } else {
                    s
                }
            }),
            None => unimplemented!("shared reactions with rolled crits"),
        };
        // сам удар — крит, если крит был у главного вклада: урон это не меняет, но «Фавоний» срабатывает
        let mut snap = Snapshot::default();
        snap.stats[st::CR] = num(crit);
        Some((flat, snap))
    }

    /// Звёздное рассеивание крио: удар по всем рядом и вихрь, который копит заряды и взрывается.
    fn try_stellar_swirl(&mut self, t: TargetRef, a: &mut AttackEvent, m: AuraMod) -> bool {
        if a.info.durability < ZERO_DUR || self.aura_dur(t, m) < ZERO_DUR {
            return false;
        }
        a.reacted = true;
        self.emit(Ev::StellarSwirl, &mut Args::Hit { target: t, atk: a });
        self.queue_stellar_swirl(t, a.info.actor, m);
        let used = self.reduce(t, m.element(), a.info.durability, 0.5);
        a.info.durability -= used;
        true
    }

    fn queue_stellar_swirl(&mut self, t: TargetRef, actor: usize, m: AuraMod) {
        for c in 0..self.chars.len() {
            let dur = 8 * 60 + self.custom("stellar-swirl-bonus-dur") as i32;
            // a longer status is not cut short
            if self.chars[c].status_duration(STELLAR_SWIRL_KEY, self.f) < dur {
                self.add_status(c, STELLAR_SWIRL_KEY, dur, false);
            }
        }
        let ai = AttackInfo {
            actor,
            damage_src: self.combat.key_of(t),
            abil: "Stellar Swirl".into(),
            attack_tag: tag::REACTION_STELLAR_SWIRL,
            icd_tag: icd::TAG_NONE,
            icd_group: icd::GROUP_DEFAULT,
            strike_type: StrikeType::Default,
            element: Element::Anemo,
            ignore_def_percent: 1.0,
            ..Default::default()
        };
        let aura = self.rx(t).durability[m as usize];
        let who: [bool; MAX_CHARS] = std::array::from_fn(|c| c == actor || aura[c] > ZERO_DUR);
        let p = self.combat.circle_on_target(Pos::Target(t), None, 5.0);
        self.stellar_swirl_hit(ai, &p, who, 0.75, 3);
        for c in (0..self.chars.len()).filter(|&c| who[c]) {
            self.custom.insert(format!("{SSW_CONTRIBUTION_KEY}{c}"), 1.0);
        }
        self.custom.insert(SSW_OWNER_KEY.into(), actor as f64);
        let stacks = (self.custom(SSW_STACK_KEY) + 1.0).min(SSW_MAX_STACKS);
        self.custom.insert(SSW_STACK_KEY.into(), stacks);
        let old = self.combat.gadgets.iter().flatten().find(|g| matches!(g.typ, GadgetTyp::StellarVortex | GadgetTyp::WanderingVortex)).map(|g| g.base.key);
        let vortex = old.unwrap_or_else(|| {
            let pos = self.combat.player.pos();
            let mut g = Gadget::new(self, pos, 1.0, GadgetTyp::StellarVortex);
            g.duration = SSW_DURATION;
            g.on_kill = Some(super::combat::gadget_fn((), |sim, key, _| sim.vortex_explode(key)));
            g.on_expiry = g.on_kill.clone();
            let key = self.add_gadget(g);
            self.emit(Ev::StellarVortex, &mut Args::Gadget(key));
            key
        });
        if stacks >= SSW_MAX_STACKS {
            self.kill_gadget(vortex);
        }
    }

    /// Удар рассеивания или вихря по каждому врагу в области. Статы участников — на момент удара.
    fn stellar_swirl_hit(&mut self, ai: AttackInfo, p: &AttackPattern, who: [bool; MAX_CHARS], mult: f64, delay: i32) {
        let mult = mult * (1.0 + self.custom(STELLAR_SWIRL_BONUS_MULT_KEY));
        for e in 0..self.combat.enemies.len() {
            let t = TargetRef::Enemy(e);
            if !self.combat.enemies[e].base.will_land(p) {
                continue;
            }
            if delay == 0 {
                self.stellar_swirl_land(t, &ai, who, mult);
            } else {
                self.add_task((t, ai.clone(), who, mult), |sim, (t, ai, who, mult)| sim.stellar_swirl_land(*t, ai, *who, *mult), delay);
            }
        }
    }

    fn stellar_swirl_land(&mut self, t: TargetRef, ai: &AttackInfo, who: [bool; MAX_CHARS], mult: f64) {
        let one = self.combat.single_target(self.combat.key_of(t));
        let parts = self.shared_snaps(ai, who);
        let Some((flat, snap)) = self.shared_dmg(t, ai, &one, parts, 1.0, mult) else { return };
        self.queue_attack_with_snap(AttackInfo { flat_dmg: num(flat), ..ai.clone() }, snap, one, 0, vec![]);
    }

    fn vortex_explode(&mut self, key: i32) {
        let who: [bool; MAX_CHARS] = std::array::from_fn(|c| self.custom(&format!("{SSW_CONTRIBUTION_KEY}{c}")) == 1.0);
        for c in 0..self.chars.len() {
            self.custom.insert(format!("{SSW_CONTRIBUTION_KEY}{c}"), 0.0);
        }
        let ai = AttackInfo {
            actor: self.custom(SSW_OWNER_KEY) as usize,
            damage_src: key,
            abil: "Stellar Swirl Detonation".into(),
            attack_tag: tag::REACTION_STELLAR_SWIRL,
            icd_tag: icd::TAG_NONE,
            icd_group: icd::GROUP_DEFAULT,
            strike_type: StrikeType::Default,
            element: Element::Cryo,
            durability: 25.0,
            ignore_def_percent: 1.0,
            ..Default::default()
        };
        let stacks = self.custom(SSW_STACK_KEY) as usize;
        let Some(pos) = self.combat.gadget(key).map(|g| g.base.pos()) else { return };
        let p = self.combat.circle_on_target(Pos::Point(pos), None, SSW_RADIUS[stacks]);
        self.stellar_swirl_hit(ai, &p, who, SSW_MULT[stacks], 0);
        self.custom.insert(SSW_STACK_KEY.into(), 0.0);
        self.add_global_status(SSW_AIRBORNE_KEY, 5 * 60);
        // вихрь подбрасывает того, кто только что прыгнул
        if self.current_state() == super::types::AnimState::Jump && self.f - self.current_state_start() <= 10 && self.combat.player.within(&p) {
            self.player.airborne = super::player::Airborne::StellarSwirl;
        }
        let owner = self.custom(SSW_OWNER_KEY) as usize;
        self.emit(Ev::StellarVortexDetonate, &mut Args::Vortex { char: owner, pattern: &p, gadget: key });
    }

    fn try_superconduct(&mut self, t: TargetRef, a: &mut AttackEvent) -> bool {
        let stellar = self.custom.contains_key(STELLAR_CONDUCT_ENABLE_KEY);
        if a.info.durability < ZERO_DUR {
            return false;
        }
        if self.aura_dur(t, AuraMod::Frozen) >= ZERO_DUR {
            return false;
        }
        let consumed = match a.info.element {
            Element::Electro => {
                if self.aura_dur(t, AuraMod::Cryo) < ZERO_DUR {
                    return false;
                }
                self.reduce(t, Element::Cryo, a.info.durability, 1.0)
            }
            Element::Cryo => {
                if self.aura_dur(t, AuraMod::Electro) < ZERO_DUR {
                    return false;
                }
                self.reduce(t, Element::Electro, a.info.durability, 1.0)
            }
            _ => return false,
        };
        a.info.durability -= consumed;
        a.info.durability = a.info.durability.max(0.0);
        a.reacted = true;
        if stellar {
            self.queue_stellar_conduct(t, a);
        } else {
            self.queue_superconduct(t, a);
        }
        true
    }

    fn try_frozen_superconduct(&mut self, t: TargetRef, a: &mut AttackEvent) -> bool {
        if a.info.durability < ZERO_DUR {
            return false;
        }
        if self.aura_dur(t, AuraMod::Frozen) < ZERO_DUR {
            return false;
        }
        // cryo goes first, then the ice; it is still one reaction
        a.info.durability -= self.reduce(t, Element::Cryo, a.info.durability, 1.0);
        self.reduce(t, Element::Frozen, a.info.durability, 1.0);
        Self::spend(a, a.info.durability);
        if self.custom.contains_key(STELLAR_CONDUCT_ENABLE_KEY) {
            self.queue_stellar_conduct(t, a);
        } else {
            self.queue_superconduct(t, a);
        }
        true
    }

    fn queue_superconduct(&mut self, t: TargetRef, a: &mut AttackEvent) {
        self.emit(Ev::Superconduct, &mut Args::Hit { target: t, atk: a });
        let gcd = self.rx(t).superconduct_gcd;
        if gcd != -1 && self.f < gcd {
            return;
        }
        self.rx(t).superconduct_gcd = self.f + 6;
        let mut atk = AttackInfo {
            actor: a.info.actor,
            damage_src: self.combat.key_of(t),
            abil: "superconduct".into(),
            attack_tag: tag::SUPERCONDUCT,
            icd_tag: icd::TAG_SUPERCONDUCT_DAMAGE,
            icd_group: icd::GROUP_REACTION_A,
            strike_type: StrikeType::Default,
            element: Element::Cryo,
            ignore_def_percent: 1.0,
            ..Default::default()
        };
        let em = self.char_stat(a.info.actor, st::EM);
        let (flat, snap) = self.calc_reaction_dmg(a.info.actor, &atk, em);
        atk.flat_dmg = num(1.5 * flat);
        let p = self.combat.circle_on_target(Pos::Target(t), None, 3.0);
        self.queue_attack_with_snap(atk, snap, p, 1, vec![]);
    }

    fn queue_stellar_conduct(&mut self, t: TargetRef, a: &mut AttackEvent) {
        self.emit(Ev::StellarConduct, &mut Args::Hit { target: t, atk: a });
        self.hold_polestar_field(SSC_FIELD_DUR);
    }

    /// The Polestar Field around the player lasts at least `dur` more frames; without one, a new field appears.
    pub(super) fn hold_polestar_field(&mut self, dur: i32) {
        let player = &self.combat.player;
        let near = self.combat.gadgets.iter().flatten().find(|g| g.typ == GadgetTyp::PolestarField && player.within(g.area.as_ref().unwrap()));
        match near.map(|g| g.base.key) {
            None => self.new_polestar_field(dur),
            Some(k) => {
                let g = self.combat.gadget_mut(k).unwrap();
                g.duration = g.duration.max(dur);
            }
        }
    }

    fn new_polestar_field(&mut self, dur: i32) {
        let pos = self.combat.player.pos();
        let mut g = Gadget::new(self, pos, 1.0, GadgetTyp::PolestarField);
        g.think_interval = SSC_THINK_INTERVAL;
        g.duration = dur;
        g.on_think = Some(super::combat::gadget_fn((), |sim, key, _| sim.polestar_refresh(key)));
        let sub_key = format!("stellarconduct-hook-{{X: {:.6}, Y: {:.6}}}", pos.x, pos.y);
        g.on_kill = Some(super::combat::gadget_fn(sub_key.clone(), |sim, _, k| sim.unsubscribe(Ev::ElementApplied, k)));
        // поле — круг радиуса 15 вокруг гаджета; направление гаджета — вперёд
        g.area = Some(self.combat.circle_hit(Pos::Point(pos), Pos::Point(pos), None, 15.0));
        let area = g.area.clone().unwrap();
        self.subscribe(Ev::ElementApplied, &sub_key, area, |sim, args, area| {
            let Args::Hit { target, atk } = args else { return };
            if target.kind() != TargetKind::Enemy {
                return;
            }
            if !sim.combat.base(*target).unwrap().within(area) {
                return;
            }
            let ai = &atk.info;
            if !matches!(ai.element, Element::Electro | Element::Cryo) {
                return;
            }
            if ai.durability <= ZERO_DUR {
                return;
            }
            let c = ai.actor;
            if sim.chars[c].status_active(SSC_STACK_ICD_KEY, sim.f) {
                return;
            }
            sim.add_status(c, SSC_STACK_ICD_KEY, SSC_STACK_ICD_DUR, true);
            let v = (sim.custom(SSC_RECORD_KEY) + 1.0).min(SSC_MAX_STACKS);
            sim.custom.insert(SSC_RECORD_KEY.into(), v);
        });
        // gcsim обновляет баффы до того, как гаджет получит ключ
        let key = self.add_gadget_after(g, |sim, area| sim.polestar_refresh_area(area));
        let _ = key;
    }

    /// Гаджет добавляется после обновления баффов поля (как в gcsim, где refreshBuffs
    /// вызывается до AddGadget).
    fn add_gadget_after(&mut self, g: Gadget, before: impl FnOnce(&mut Sim, &AttackPattern)) -> i32 {
        let area = g.area.clone().unwrap();
        before(self, &area);
        self.add_gadget(g)
    }

    fn polestar_refresh(&mut self, key: i32) {
        let Some(area) = self.combat.gadget(key).and_then(|g| g.area.clone()) else { return };
        self.polestar_refresh_area(&area);
    }

    fn polestar_refresh_area(&mut self, area: &AttackPattern) {
        let _old = self.custom(POLESTAR_FIELD_STACKS_KEY) as i64;
        let mut new = self.custom(SSC_RECORD_KEY) as i64;
        new += self.custom(POLESTAR_FIELD_BONUS_STACKS_KEY) as i64;
        if new > SSC_MAX_STACKS as i64 {
            new = SSC_MAX_STACKS as i64;
        }
        self.custom.insert(POLESTAR_FIELD_STACKS_KEY.into(), new as f64);
        self.custom.insert(SSC_RECORD_KEY.into(), 0.0);
        for e in self.combat.enemies_within(area) {
            self.enemy_add_resist_mod(e, STELLAR_CONDUCT_SHRED_KEY, SSC_BUFF_DUR, true, Element::Physical, -0.40);
        }
        if !self.combat.player.within(area) {
            return;
        }
        let buff = STELLAR_CONDUCT_BUFF[new as usize];
        for c in 0..self.chars.len() {
            for (suffix, stat) in [("-cryo", st::CRYOP), ("-electro", st::ELECTROP)] {
                let m = Mod::stat(&format!("{POLESTAR_FIELD_KEY}{suffix}"), SSC_BUFF_DUR, Some(stat), (c, stat, buff), |sim, &(c, stat, buff)| {
                    if !sim.chars[c].status_active(POLESTAR_FIELD_KEY, sim.f) {
                        return None;
                    }
                    let mut s = zero_stats();
                    s[stat] = num(buff);
                    Some(s)
                })
                .hitlag();
                self.add_stat_mod(c, m);
            }
            self.add_status(c, POLESTAR_FIELD_KEY, SSC_BUFF_DUR, true);
            self.chars[c].set_tag(POLESTAR_FIELD_STACKS_KEY, new);
        }
    }
}

impl Sim {
    /// Урон трансформирующей реакции от уровня персонажа и мастерства.
    /// Reaction damage of the character's level.
    fn level_base(&self, c: usize) -> f64 {
        crate::sim::tables::reaction::LVL_BASE[(self.chars[c].level - 1).clamp(0, 99) as usize]
    }

    pub(super) fn calc_reaction_dmg(&mut self, c: usize, ai: &AttackInfo, em: Num) -> (Num, Snapshot) {
        let mut snap = Snapshot { stats: zero_stats(), char_lvl: self.chars[c].level, source_frame: 0 };
        snap.stats[st::EM] = num(em);
        let base = self.level_base(c);
        ((1.0 + (16.0 * em) / (2000.0 + em) + self.react_bonus(c, ai)) * base, snap)
    }
}

crate::canon_struct!(Reactable { durability, decay_rate, freeze_resist, lc_owner, ec_atk, burning_atk } time { ec_tick_src, burning_tick_src } until { superconduct_gcd, overload_gcd, shatter_gcd, swirl_gcd, crystallize_gcd });
