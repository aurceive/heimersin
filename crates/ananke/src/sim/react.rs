//! Ауры на целях и реакции. Сделаны те, что встречаются у отряда этапа 1 (крио и электро):
//! нанесение и распад аур, сверхпроводник и звёздная проводимость с полем Полярной звезды.
//! Реакции с другими аурами пока не нужны: их проверки падают, если такая аура появилась.

use super::combat::{AttackEvent, AttackInfo, Gadget, GadgetTyp, Pos, Snapshot};
use super::event::{Args, Ev};
use super::mods::Mod;
use super::types::{
    AURA_MODS, AuraMod, Durability, Element, StrikeType, TargetKind, TargetRef, ZERO_DUR, st, tag, zero_stats,
};
use super::Sim;
use crate::sim::tables::icd;

pub const MAX_CHARS: usize = 4;

pub const STELLAR_CONDUCT_ENABLE_KEY: &str = "stellar-conduct-enabled";
pub const SUPERCONDUCT_SHRED_KEY: &str = "superconduct-phys-shred";
pub const POLESTAR_FIELD_KEY: &str = "polestar-field";
pub const STELLAR_CONDUCT_SHRED_KEY: &str = "polestar-field-phys-shred";
pub const POLESTAR_FIELD_BONUS_STACKS_KEY: &str = "polestar-field-bonus-stacks";
pub const POLESTAR_FIELD_STACKS_KEY: &str = "polestar-field-stacks";
pub const STELLAR_SWIRL_BONUS_MULT_KEY: &str = "stellar-swirl-bonus-mult";
const SSC_RECORD_KEY: &str = "polestar-field-recorded";
const SSC_STACK_ICD_KEY: &str = "polestar-field-icd";
const SSC_FIELD_DUR: i32 = 6 * 60;
const SSC_STACK_ICD_DUR: i32 = 6;
const SSC_MAX_STACKS: f64 = 12.0;
const SSC_THINK_INTERVAL: i32 = 4 * 60;
const SSC_BUFF_DUR: i32 = SSC_THINK_INTERVAL + 1;

pub const STELLARCONDUCT_MULT: [f64; 13] = [1.0, 1.45, 1.5, 1.55, 1.6, 1.65, 1.7, 1.75, 1.8, 1.85, 1.9, 1.95, 2.0];
const STELLAR_CONDUCT_BUFF: [f64; 13] = [0.2, 0.29, 0.3, 0.31, 0.32, 0.33, 0.34, 0.35, 0.36, 0.37, 0.38, 0.39, 0.4];

const FRZ_DELTA: Durability = 2.5 / (60.0 * 60.0);
const FRZ_DECAY_CAP: Durability = 10.0 / 60.0;

#[derive(Clone)]
pub struct Reactable {
    pub durability: [[Durability; MAX_CHARS]; AURA_MODS],
    pub decay_rate: [Durability; AURA_MODS],
    pub freeze_resist: f64,
    ec_tick_src: i32,
    burning_tick_src: i32,
    superconduct_gcd: i32,
}

impl Reactable {
    pub fn new() -> Reactable {
        let mut r = Reactable {
            durability: [[0.0; MAX_CHARS]; AURA_MODS],
            decay_rate: [0.0; AURA_MODS],
            freeze_resist: 0.0,
            ec_tick_src: -1,
            burning_tick_src: -1,
            superconduct_gcd: -1,
        };
        r.decay_rate[AuraMod::Frozen as usize] = FRZ_DECAY_CAP;
        r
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

impl Sim {
    fn rx(&mut self, t: TargetRef) -> &mut Reactable {
        match t {
            TargetRef::Enemy(i) => &mut self.combat.enemies[i].aura,
            _ => unimplemented!("auras on {t:?}"),
        }
    }
    fn rx_ref(&self, t: TargetRef) -> &Reactable {
        match t {
            TargetRef::Enemy(i) => &self.combat.enemies[i].aura,
            _ => unimplemented!("auras on {t:?}"),
        }
    }
    pub fn aura_contains(&self, t: TargetRef, e: Element) -> bool {
        self.rx_ref(t).aura_contains(e)
    }
    pub fn aura_dur(&self, t: TargetRef, m: AuraMod) -> Durability {
        self.rx_ref(t).aura_dur(m)
    }

    fn set_aura_durability(&mut self, t: TargetRef, m: AuraMod, dur: Durability, src: usize) {
        self.rx(t).durability[m as usize][src] = dur;
        self.emit(Ev::AuraDurabilityAdded, &mut Args::AuraAdded { target: t, aura: m, dur });
    }
    fn add_durability(&mut self, t: TargetRef, m: AuraMod, amt: Durability, src: usize) {
        self.rx(t).durability[m as usize][src] += amt;
        self.emit(Ev::AuraDurabilityAdded, &mut Args::AuraAdded { target: t, aura: m, dur: amt });
    }
    fn reduce_mod(&mut self, t: TargetRef, m: AuraMod, amt: Durability) {
        let r = self.rx(t);
        for d in r.durability[m as usize].iter_mut() {
            *d -= amt.min(*d);
        }
        if r.aura_dur(m) <= ZERO_DUR {
            self.emit(Ev::AuraDurabilityDepleted, &mut Args::AuraDepleted { target: t, aura: m, as_element: false });
        }
    }
    fn reduce(&mut self, t: TargetRef, e: Element, dur: Durability, factor: Durability) -> Durability {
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
        if self.rx(t).burning_tick_src > -1 {
            unimplemented!("burning");
        }
        for i in [AuraMod::Dendro, AuraMod::Quicken] {
            if self.rx(t).aura_dur(i) < ZERO_DUR {
                continue;
            }
            unimplemented!("dendro auras");
        }
        let r = self.rx(t);
        if r.aura_dur(AuraMod::Frozen) > ZERO_DUR {
            unimplemented!("frozen");
        } else if r.decay_rate[AuraMod::Frozen as usize] > FRZ_DECAY_CAP {
            let d = &mut r.decay_rate[AuraMod::Frozen as usize];
            *d -= FRZ_DELTA * 2.0;
            if *d < FRZ_DECAY_CAP {
                *d = FRZ_DECAY_CAP;
            }
        }
        if self.rx(t).ec_tick_src > -1 {
            unimplemented!("electro-charged");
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
            unimplemented!("pyro aura");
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

    /// Реакции удара со стихией по цели с аурой.
    pub fn react(&mut self, t: TargetRef, a: &mut AttackEvent) {
        self.emit(Ev::ElementApplied, &mut Args::Hit { target: t, atk: a });
        let need = |sim: &Sim, auras: &[AuraMod]| {
            for &m in auras {
                if sim.aura_dur(t, m) >= ZERO_DUR {
                    unimplemented!("reaction with {} aura", m.name());
                }
            }
        };
        match a.info.element {
            Element::Electro => {
                need(self, &[AuraMod::Quicken, AuraMod::Pyro, AuraMod::Hydro, AuraMod::Dendro]);
                self.try_frozen_superconduct(t, a);
                self.try_superconduct(t, a);
            }
            Element::Cryo => {
                self.try_superconduct(t, a);
                need(self, &[AuraMod::Pyro, AuraMod::Hydro, AuraMod::BurningFuel]);
            }
            Element::Pyro | Element::Hydro | Element::Anemo | Element::Geo | Element::Dendro => {
                unimplemented!("reactions of {}", a.info.element.name())
            }
            _ => {}
        }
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
        unimplemented!("frozen superconduct")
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
        atk.flat_dmg = 1.5 * flat;
        let p = self.combat.circle_on_target(Pos::Target(t), None, 3.0);
        self.queue_attack_with_snap(atk, snap, p, 1, vec![]);
    }

    fn queue_stellar_conduct(&mut self, t: TargetRef, a: &mut AttackEvent) {
        self.emit(Ev::StellarConduct, &mut Args::Hit { target: t, atk: a });
        let mut nearby = None;
        for g in self.combat.gadgets.iter().flatten() {
            if g.typ != GadgetTyp::PolestarField {
                continue;
            }
            if !self.combat.player.within(g.area.as_ref().unwrap()) {
                continue;
            }
            nearby = Some(g.base.key);
            break;
        }
        match nearby {
            None => self.new_polestar_field(),
            Some(k) => self.combat.gadget_mut(k).unwrap().duration = SSC_FIELD_DUR,
        }
    }

    fn new_polestar_field(&mut self) {
        let pos = self.combat.player.pos();
        let mut g = Gadget::new(self, pos, 1.0, GadgetTyp::PolestarField);
        g.think_interval = SSC_THINK_INTERVAL;
        g.duration = SSC_FIELD_DUR;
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
    fn add_gadget_after(&mut self, g: Gadget, before: impl FnOnce(&mut Sim, &super::combat::AttackPattern)) -> i32 {
        let area = g.area.clone().unwrap();
        before(self, &area);
        self.add_gadget(g)
    }

    fn polestar_refresh(&mut self, key: i32) {
        let Some(area) = self.combat.gadget(key).and_then(|g| g.area.clone()) else { return };
        self.polestar_refresh_area(&area);
    }

    fn polestar_refresh_area(&mut self, area: &super::combat::AttackPattern) {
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
                    s[stat] = buff;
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
    /// Урон трансформирующей реакции от уровня персонажа и мастерства (ещё не сделано).
    fn calc_reaction_dmg(&mut self, _c: usize, _ai: &AttackInfo, _em: f64) -> (f64, Snapshot) {
        unimplemented!("transformative reaction damage")
    }
}

crate::canon_struct!(Reactable { durability, decay_rate, freeze_resist } time { ec_tick_src, burning_tick_src } until { superconduct_gcd });
