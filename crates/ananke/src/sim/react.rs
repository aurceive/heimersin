//! Ауры на целях и реакции. Сделаны те, что встречаются у отряда этапа 1 (крио и электро):
//! нанесение и распад аур, сверхпроводник и звёздная проводимость с полем Полярной звезды; пиро-аура и
//! рассеивание — для отряда Варки; гидро и лунный заряд — для отряда Флинса.
//! Реакции с другими аурами пока не нужны: их проверки падают, если такая аура появилась.

use crate::num::{Num, num, pick_lt};
use super::combat::{AttackEvent, AttackInfo, Gadget, GadgetTyp, Pos, Snapshot};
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
pub const LC_EXTRA_KEY: &str = "lunarcrystallize-bonus-hit-chance";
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
    /// Рассеивание: электро, пиро, гидро, крио.
    swirl_gcd: [i32; 4],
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
            burning_tick_src: -1,
            superconduct_gcd: -1,
            swirl_gcd: [-1; 4],
            lc_owner: 0,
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

/// Рассеивание по стихиям: аура, событие, метки, имя.
const SWIRLS: [(AuraMod, Element, Ev, u8, u16, &str); 4] = [
    (AuraMod::Electro, Element::Electro, Ev::SwirlElectro, tag::SWIRL_ELECTRO, icd::TAG_SWIRL_ELECTRO, "swirl-electro"),
    (AuraMod::Pyro, Element::Pyro, Ev::SwirlPyro, tag::SWIRL_PYRO, icd::TAG_SWIRL_PYRO, "swirl-pyro"),
    (AuraMod::Hydro, Element::Hydro, Ev::SwirlHydro, tag::SWIRL_HYDRO, icd::TAG_SWIRL_HYDRO, "swirl-hydro"),
    (AuraMod::Cryo, Element::Cryo, Ev::SwirlCryo, tag::SWIRL_CRYO, icd::TAG_SWIRL_CRYO, "swirl-cryo"),
];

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
            // пиро: замена, а не прибавка, и срок распада обновляется
            if amt >= self.rx(t).aura_dur(m) {
                self.set_aura_durability(t, m, amt, src);
                if amt >= self.rx(t).aura_dur(m) {
                    self.rx(t).decay_rate[m as usize] = amt / length;
                }
            }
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
                need(self, &[AuraMod::Quicken, AuraMod::Pyro, AuraMod::Dendro]);
                self.try_lunar_charged(t, a);
                self.try_frozen_superconduct(t, a);
                self.try_superconduct(t, a);
            }
            Element::Cryo => {
                self.try_superconduct(t, a);
                need(self, &[AuraMod::Pyro, AuraMod::Hydro, AuraMod::BurningFuel]);
            }
            Element::Pyro => {
                need(
                    self,
                    &[AuraMod::Electro, AuraMod::Hydro, AuraMod::Cryo, AuraMod::Frozen, AuraMod::Dendro, AuraMod::Quicken],
                );
            }
            Element::Anemo => {
                need(self, &[AuraMod::Frozen]);
                self.try_swirl(t, a, 0);
                self.try_swirl(t, a, 1);
                self.try_swirl(t, a, 2);
                self.try_swirl(t, a, 3);
            }
            Element::Hydro => {
                need(self, &[AuraMod::Pyro, AuraMod::Cryo, AuraMod::Frozen, AuraMod::Dendro, AuraMod::Quicken]);
                self.try_lunar_charged(t, a);
            }
            Element::Geo | Element::Dendro => {
                unimplemented!("reactions of {}", a.info.element.name())
            }
            _ => {}
        }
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
        let used = self.reduce(t, ele, src, 0.5);
        let dur = if used < src { 1.25 * (0.5 * used - 1.0) + 25.0 } else { 1.25 * (src - 1.0) + 25.0 };
        a.info.durability -= used;
        a.reacted = true;
        self.emit(ev, &mut Args::Hit { target: t, atk: a });
        let gcd = self.rx(t).swirl_gcd[k];
        if gcd == -1 || self.f >= gcd {
            self.queue_swirl(t, a.info.actor, k, dur);
        }
        // рядом с электро бывает гидро: остаток удара рассеивает и его
        if ele == Element::Electro && a.info.durability > ZERO_DUR && self.aura_dur(t, AuraMod::Hydro) > ZERO_DUR {
            self.try_swirl(t, a, 2);
        }
        true
    }

    fn queue_swirl(&mut self, t: TargetRef, actor: usize, k: usize, dur: Durability) {
        let (_, ele, _, attack_tag, icd_tag, name) = SWIRLS[k];
        self.rx(t).swirl_gcd[k] = self.f + 6;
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
        if !self.custom.contains_key(LUNAR_CHARGE_ENABLE_KEY) {
            unimplemented!("electro-charged");
        }
        self.attach_or_refill(t, a);
        a.reacted = true;
        self.emit(Ev::LunarCharged, &mut Args::Hit { target: t, atk: a });
        self.rx(t).lc_owner = a.info.actor;
        if self.status_duration(LC_KEY) == 0 {
            let f = self.f;
            self.vars.insert("lunarcharged-cloud-last", f as f64);
            self.add_task(super::data::At(f), |sim, src| sim.lc_tick(src.0), 9);
        }
        self.add_global_status(LC_KEY, 330);
        true
    }

    fn lc_tick(&mut self, src: i32) {
        if self.vars.get("lunarcharged-cloud-last").copied() != Some(src as f64) || self.status_duration(LC_KEY) == 0 {
            return;
        }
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
            if let Some(&p) = self.custom.get(LC_EXTRA_KEY) {
                if self.roll("lunar-charged-extra", p) {
                    self.add_task((t, who), |sim, &(t, who)| sim.lc_attack(t, who, false), 36);
                }
            }
        }
        self.add_task(super::data::At(src), |sim, src| sim.lc_tick(src.0), 6);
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
        let Some((flat, snap)) = self.shared_dmg(t, &ai, &p, who, 3.0, 1.0) else { return };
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

    /// Урон реакции от нескольких героев: у каждого свой вклад с критом, вклады идут по убыванию с долями
    /// [`LC_SHARE`]. `k` — множитель реакции, `mult` — множитель удара. При среднем крите — точное ожидание по
    /// всем исходам критов. `None` — вклада нет ни у кого.
    fn shared_dmg(&mut self, t: TargetRef, ai: &AttackInfo, p: &super::combat::AttackPattern, who: [bool; MAX_CHARS], k: f64, mult: f64) -> Option<(Num, Snapshot)> {
        let mut ai = ai.clone();
        // урон без крита, шанс и урон крита
        let mut parts: Vec<(Num, Num, Num)> = vec![];
        for c in (0..self.chars.len()).filter(|&c| who[c]) {
            ai.actor = c;
            let snapshot = self.snapshot(c, &mut ai);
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
            let base = crate::sim::tables::reaction::LVL_BASE[(self.chars[c].level - 1).clamp(0, 99) as usize];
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
        self.queue_stellar_swirl(t, a.info.actor);
        let used = self.reduce(t, Element::Cryo, a.info.durability, 0.5);
        a.info.durability -= used;
        true
    }

    fn queue_stellar_swirl(&mut self, t: TargetRef, actor: usize) {
        for c in 0..self.chars.len() {
            self.add_status(c, STELLAR_SWIRL_KEY, 8 * 60 + self.custom("stellar-swirl-bonus-dur") as i32, false);
        }
        let ai = AttackInfo {
            actor,
            damage_src: self.combat.key_of(t),
            abil: "Stellar Swirl".into(),
            attack_tag: tag::REACTION_STELLAR_SWIRL,
            icd_tag: icd::TAG_SWIRL_CRYO,
            icd_group: icd::GROUP_REACTION_A,
            strike_type: StrikeType::Default,
            element: Element::Anemo,
            ignore_def_percent: 1.0,
            ..Default::default()
        };
        let r = self.rx(t);
        let (cryo, frozen) = (r.durability[AuraMod::Cryo as usize], r.durability[AuraMod::Frozen as usize]);
        let who: [bool; MAX_CHARS] =
            std::array::from_fn(|c| c == actor || cryo[c] > ZERO_DUR || frozen[c] > ZERO_DUR && self.chars[c].element == Element::Cryo);
        let p = self.combat.circle_on_target(Pos::Target(t), None, 5.0);
        self.stellar_swirl_hit(ai, &p, who, 0.75, 3);
        for c in (0..self.chars.len()).filter(|&c| who[c]) {
            self.custom.insert(format!("{SSW_CONTRIBUTION_KEY}{c}"), 1.0);
        }
        self.custom.insert(SSW_OWNER_KEY.into(), actor as f64);
        let stacks = (self.custom(SSW_STACK_KEY) + 1.0).min(SSW_MAX_STACKS);
        self.custom.insert(SSW_STACK_KEY.into(), stacks);
        let old = self.combat.gadgets.iter().flatten().find(|g| g.typ == GadgetTyp::StellarVortex).map(|g| g.base.key);
        let vortex = old.unwrap_or_else(|| {
            let pos = self.combat.player.pos();
            let mut g = Gadget::new(self, pos, 1.0, GadgetTyp::StellarVortex);
            g.duration = SSW_DURATION;
            g.on_kill = Some(super::combat::gadget_fn((), |sim, key, _| sim.vortex_explode(key)));
            g.on_expiry = g.on_kill.clone();
            self.add_gadget(g)
        });
        if stacks >= SSW_MAX_STACKS {
            self.kill_gadget(vortex);
        }
    }

    /// Удар рассеивания или вихря по каждому врагу в области.
    fn stellar_swirl_hit(&mut self, ai: AttackInfo, p: &super::combat::AttackPattern, who: [bool; MAX_CHARS], mult: f64, delay: i32) {
        let mult = mult * (1.0 + self.custom(STELLAR_SWIRL_BONUS_MULT_KEY));
        for e in self.combat.enemies_within(p) {
            let t = TargetRef::Enemy(e);
            let Some((flat, snap)) = self.shared_dmg(t, &ai, p, who, 1.0, mult) else { continue };
            let one = self.combat.single_target(self.combat.key_of(t));
            self.queue_attack_with_snap(AttackInfo { flat_dmg: num(flat), ..ai.clone() }, snap, one, delay, vec![]);
        }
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
        self.emit(Ev::StellarVortexDetonate, &mut Args::Vortex { char: owner, pattern: &p });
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
        atk.flat_dmg = num(1.5 * flat);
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
    fn calc_reaction_dmg(&mut self, c: usize, ai: &AttackInfo, em: Num) -> (Num, Snapshot) {
        let lvl = self.chars[c].level;
        let mut snap = Snapshot { stats: zero_stats(), char_lvl: lvl, source_frame: 0 };
        snap.stats[st::EM] = num(em);
        let base = crate::sim::tables::reaction::LVL_BASE[(lvl - 1).clamp(0, 99) as usize];
        ((1.0 + (16.0 * em) / (2000.0 + em) + self.react_bonus(c, ai)) * base, snap)
    }
}

crate::canon_struct!(Reactable { durability, decay_rate, freeze_resist, lc_owner } time { ec_tick_src, burning_tick_src } until { superconduct_gcd, swirl_gcd });
