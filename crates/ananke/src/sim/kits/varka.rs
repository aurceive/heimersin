//! Варка (анемо, двуручный меч): «Буря и натиск» — обычные и заряженные атаки двумя стихиями, особый
//! навык с двумя зарядами вместо навыка, стаки от рассеивания.

use crate::num::{Num, num};
use std::collections::BTreeMap;

use super::{PLAYER, abil_info, abil_info_offset, attack_info_windup, normal_cancel, one_stat, pt, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, AttackPattern, CbFn, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, varka as t};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, StrikeType, TargetKind, st, tag, total_atk, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Varka;

#[derive(Clone)]
struct State {
    /// Стихия, в которую переходят атаки: первая из пиро, гидро, электро, крио в отряде.
    ele: Element,
    cd_stacks: i32,
    a1_buff: Num,
    a1_mult: f64,
    a4_stacks: i64,
    /// C1: the next special skill or Azure Devour deals twice the damage.
    c1_extra: bool,
}

crate::canon_struct!(State { ele, cd_stacks, a1_buff, a1_mult, a4_stacks, c1_extra });

const SKILL_KEY: &str = "sturm-und-drang";
const PARTICLE_ICD_KEY: &str = "varka-particle-icd";
const A4_KEY: &str = "varka-a4-stacks";
const A4_ICD_KEY: &str = "varka-a4-icd";
/// C6: for three seconds after a special skill an Azure Devour costs nothing, and the other way round.
const C6_DEVOUR_KEY: &str = "varka-c6-free-charge";
const C6_SKILL_KEY: &str = "varka-c6-free-skill";
const C6_DUR: i32 = 3 * 60;
const SKILL_HITMARK: i32 = 40;
const FOUR_WINDS_CD: i32 = 11 * 60;
const FOUR_WINDS_HITMARK: [i32; 2] = [34, 43];
const FOUR_WINDS_HALT: [f64; 2] = [0.09, 0.0];
const FOUR_WINDS_POISE: [f64; 2] = [65.0, 35.0];
const ATTACK_HITMARKS: [&[i32]; 5] = [&[19], &[18, 28], &[27, 43], &[19, 24], &[44, 45]];
const ATTACK_POISE: [&[f64]; 5] = [&[87.5334], &[32.0776, 59.5728], &[43.3742, 80.5521], &[74.1236, 39.9127], &[93.2701, 50.2223]];
const ATTACK_HALT: [&[f64]; 5] = [&[0.03], &[0.0, 0.06], &[0.0, 0.06], &[0.0, 0.09], &[0.0, 0.1]];
const ATTACK_OFFSET: [&[f64]; 5] = [&[-0.5], &[0.5, 0.5], &[1.0, 1.5], &[1.2, 1.2], &[0.6, 0.6]];
const ATTACK_RADIUS: [f64; 5] = [0.0, 2.5, 3.0, 2.8, 2.8];
const CHARGE_HITMARK: i32 = 41;
const CHARGE_POISE: [f64; 2] = [78.0, 42.0];
const DEVOUR_HITMARKS: [i32; 4] = [40, 40, 60, 60];
const DEVOUR_POISE: [f64; 4] = [39.0, 21.0, 39.0, 21.0];
const BURST_HITMARK: [i32; 2] = [112, 131];
const BURST_POISE: [f64; 2] = [130.0, 70.0];

fn attack_frames() -> [Frames; 5] {
    let f = |hit, walk, attack, charge| set(set(normal_cancel(hit, walk), Action::Attack, attack), Action::Charge, charge);
    [f(19, 46, 23, 22), f(28, 46, 29, 30), f(43, 60, 55, 48), f(24, 47, 40, 28), f(45, 82, 73, 48)]
}

fn skill_frames() -> Frames {
    use Action::*;
    table(55, &[(Attack, 49), (Charge, 49), (Burst, 44), (Skill, 44), (Dash, 46), (Jump, 43), (Swap, 49)])
}

fn special_frames() -> Frames {
    use Action::*;
    table(68, &[(Attack, 55), (Charge, 64), (Skill, 56), (Burst, 55), (Dash, 56), (Jump, 55), (Walk, 65)])
}

fn charge_frames() -> Frames {
    use Action::*;
    table(67, &[(Attack, 58), (Skill, 59), (Burst, 58), (Dash, 41), (Jump, 41), (Swap, 49), (Walk, 49)])
}

fn devour_frames() -> Frames {
    use Action::*;
    table(75, &[(Attack, 64), (Charge, 74), (Skill, 66), (Burst, 65), (Dash, 60), (Jump, 60), (Swap, 60)])
}

fn burst_frames() -> Frames {
    use Action::*;
    table(152, &[(Attack, 137), (Skill, 138), (Dash, 138), (Jump, 137), (Walk, 140), (Swap, 136)])
}

pub fn new(sim: &mut Sim, c: usize, p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 5;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("varka");
    ch.is_hexerei = super::hexerei(p);
    ch.state = Box::new(State { ele: Element::Physical, cd_stacks: 0, a1_buff: num(0.0), a1_mult: 1.0, a4_stacks: 0, c1_extra: false });
    sim.set_num_charges(c, Action::SpecialSkill, 2);
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn converts(sim: &Sim, c: usize) -> bool {
    state(sim, c).ele != Element::Physical
}

/// Навык сейчас — «Восхождение четырёх ветров».
fn special(sim: &Sim, c: usize) -> bool {
    sim.status_active(c, SKILL_KEY) && converts(sim, c)
}

fn a1_mult(sim: &Sim, c: usize) -> f64 {
    if sim.chars[c].ascension < 1 { 1.0 } else { state(sim, c).a1_mult }
}

/// C1: the first special skill or Azure Devour after the skill deals twice the damage.
fn c1_mult(sim: &mut Sim, c: usize) -> f64 {
    if std::mem::take(&mut st_of(sim, c).c1_extra) { 2.0 } else { 1.0 }
}

/// C2: a special skill or Azure Devour comes with one more strike.
fn c2_strike(sim: &mut Sim, c: usize) {
    if sim.chars[c].cons < 2 {
        return;
    }
    let mut ai = blunt(c, "Varka C2", tag::NONE, 20.0, Element::Anemo);
    ai.durability = 0.0;
    ai.mult = num(8.0);
    let ap = sim.combat.circle_on_target(PLAYER, None, 7.0);
    sim.queue_attack(ai, ap, 10, 10, vec![]);
}

/// C4: a swirl by Varka gives the party Anemo DMG and DMG of the swirled element.
fn c4_init(sim: &mut Sim, c: usize) {
    for (ev, ele) in [
        (Ev::SwirlPyro, Element::Pyro),
        (Ev::SwirlHydro, Element::Hydro),
        (Ev::SwirlElectro, Element::Electro),
        (Ev::SwirlCryo, Element::Cryo),
        (Ev::StellarSwirl, Element::Cryo),
    ] {
        sim.subscribe(ev, "varka-c4", (c, ele), |sim, a, &(c, ele)| {
            let Args::Hit { target, atk } = a else { return };
            if target.kind() != TargetKind::Enemy || atk.info.actor != c {
                return;
            }
            for e in [Element::Anemo, ele] {
                let stat = e.dmg_stat().unwrap();
                for i in 0..sim.chars.len() {
                    sim.add_mod(i, Mod::stat_const(&format!("varka-c4-{}", e.name()), 10 * 60, Some(stat), one_stat(stat, 0.2)).hitlag());
                }
            }
        });
    }
}

/// The next Azure Devour (or special skill) is the free one of C6.
fn c6_free(sim: &Sim, c: usize, key: &str) -> bool {
    sim.chars[c].cons >= 6 && sim.status_active(c, key)
}

fn can_devour(sim: &Sim, c: usize) -> bool {
    special(sim, c) && (sim.raw_charges(c, Action::SpecialSkill) > 0 || c6_free(sim, c, C6_DEVOUR_KEY))
}

fn a1_update(sim: &mut Sim, c: usize) {
    let atk = total_atk(&sim.select_stat(c, true, &[st::BASE_ATK, st::ATKP, st::ATK]));
    st_of(sim, c).a1_buff = (atk * 0.1 / 1000.0).min(0.25);
    sim.queue_char_task(c, c, |sim, &c| a1_update(sim, c), 60);
}

fn particle_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 18, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("varka", 6.0, Element::Anemo, d);
    })
}

/// Попадание обычной атаки сокращает перезарядку особого навыка: раз на атаку (номер — кадр и удар).
fn reduce_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || state(sim, c).cd_stacks >= 15 || !sim.status_active(c, SKILL_KEY) {
            return;
        }
        if sim.combat.enemies.len() > 1 {
            unimplemented!("varka normal attack on several enemies");
        }
        st_of(sim, c).cd_stacks += 1;
        let amt = if sim.chars[c].is_hexerei && sim.hexerei_count() >= 2 { 60 } else { 30 };
        sim.reduce_action_cooldown(c, Action::SpecialSkill, amt);
    })
}

fn attack_shape(sim: &Sim, n: usize, i: usize) -> AttackPattern {
    let off = Some(pt(0.0, ATTACK_OFFSET[n][i]));
    if n == 0 { sim.combat.box_on_target(PLAYER, off, 2.0, 3.2) } else { sim.combat.circle_on_target(PLAYER, off, ATTACK_RADIUS[n]) }
}

fn blunt(c: usize, abil: &str, attack_tag: u8, poise: f64, element: Element) -> AttackInfo {
    AttackInfo {
        actor: c,
        abil: abil.into(),
        attack_tag,
        icd_tag: icd::TAG_NONE,
        icd_group: icd::GROUP_DEFAULT,
        strike_type: StrikeType::Blunt,
        poise_dmg: poise,
        element,
        durability: 25.0,
        ..Default::default()
    }
}

fn charge_windup(sim: &Sim) -> i32 {
    if matches!(sim.current_state(), AnimState::NormalAttack | AnimState::ChargeAttack) { 0 } else { 14 }
}

impl Varka {
    fn four_winds(&self, sim: &mut Sim, c: usize) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_skill() as usize;
        let ele = [state(sim, c).ele, Element::Anemo];
        let c1 = c1_mult(sim, c);
        for i in 0..2 {
            let mut ai = blunt(c, "Four Winds' Ascension", tag::ELEMENTAL_ART, FOUR_WINDS_POISE[i], ele[i]);
            ai.mult = num(t::SKILL_ASCENSION[i][lvl] * a1_mult(sim, c) * c1);
            ai.additional_tags = vec![tag::VARKA_SPECIAL];
            ai.hitlag_halt_frames = FOUR_WINDS_HALT[i] * 60.0;
            ai.hitlag_factor = 0.01;
            ai.can_be_defense_halted = i == 0;
            let ap = sim.combat.circle_on_target(PLAYER, None, 6.5);
            sim.queue_attack(ai, ap, FOUR_WINDS_HITMARK[i], FOUR_WINDS_HITMARK[i], vec![]);
        }
        if c6_free(sim, c, C6_SKILL_KEY) {
            sim.delete_mod(c, C6_SKILL_KEY);
        } else {
            sim.queue_char_task(
                c,
                c,
                |sim, &c| {
                    sim.set_cd(c, Action::SpecialSkill, FOUR_WINDS_CD);
                    if sim.chars[c].cons >= 6 {
                        sim.add_status(c, C6_DEVOUR_KEY, C6_DUR, true);
                    }
                },
                39,
            );
        }
        c2_strike(sim, c);
        let f = special_frames();
        Ok(abil_info(f, f[Action::Burst as usize], AnimState::Skill))
    }

    fn azure_devour(&self, sim: &mut Sim, c: usize) -> KResult<ActionInfo> {
        let windup = charge_windup(sim);
        let lvl = sim.chars[c].talent_skill() as usize;
        let own = state(sim, c).ele;
        let c1 = c1_mult(sim, c);
        for i in 0..4 {
            let wind = i % 2 == 1;
            let mut ai = blunt(c, "Azure Devour", tag::EXTRA, DEVOUR_POISE[i], if wind { Element::Anemo } else { own });
            ai.icd_tag = if wind { icd::TAG_VARKA_EXTRA_ATTACK_WIND } else { icd::TAG_VARKA_EXTRA_ATTACK_ELEM };
            ai.ignore_infusion = true;
            ai.mult = num(t::SKILL_AZURE_DEVOUR[i][lvl] * a1_mult(sim, c) * c1);
            ai.hitlag_halt_frames = if wind { 0.09 * 60.0 } else { 0.0 };
            ai.hitlag_factor = 0.01;
            ai.can_be_defense_halted = wind;
            let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 1.0)), 3.0);
            sim.queue_attack(ai, ap, DEVOUR_HITMARKS[i], DEVOUR_HITMARKS[i], vec![]);
        }
        if c6_free(sim, c, C6_DEVOUR_KEY) {
            sim.delete_mod(c, C6_DEVOUR_KEY);
        } else {
            sim.set_cd(c, Action::SpecialSkill, FOUR_WINDS_CD);
            if sim.chars[c].cons >= 6 {
                sim.add_status(c, C6_SKILL_KEY, C6_DUR, true);
            }
        }
        c2_strike(sim, c);
        Ok(abil_info_offset(devour_frames(), DEVOUR_HITMARKS[3], windup, AnimState::ChargeAttack))
    }

    fn skill_attack(&self, sim: &mut Sim, c: usize) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let lvl = sim.chars[c].talent_skill() as usize;
        let own = state(sim, c).ele;
        let ele = [own, Element::Anemo];
        let own_tag = if own == Element::Physical { icd::TAG_NORMAL_ATTACK } else { icd::TAG_VARKA_NORMAL_ATTACK_ELEM };
        let tags = [own_tag, icd::TAG_VARKA_NORMAL_ATTACK_WIND];
        let offset = if n == 1 || n == 2 { 1 } else { 0 };
        use AnimState::*;
        let windup = if matches!(sim.current_state(), Idle | Swap | Jump | Dash | Walk) { 5 } else { 0 };
        for (i, &hit) in ATTACK_HITMARKS[n].iter().enumerate() {
            let k = (i + offset) % 2;
            let mut ai = blunt(c, &format!("Sturm und Drang Normal {n}"), tag::NORMAL, ATTACK_POISE[n][i], ele[k]);
            ai.icd_tag = tags[k];
            ai.ignore_infusion = ele[k] != Element::Physical;
            ai.mult = num(t::SKILL_ATTACK[n][i][lvl] * a1_mult(sim, c));
            ai.hitlag_factor = 0.01;
            ai.hitlag_halt_frames = ATTACK_HALT[n][i] * 60.0;
            ai.can_be_defense_halted = n == 0 || i == 1;
            let ap = attack_shape(sim, n, i);
            sim.queue_attack(ai, ap, hit + windup, hit + windup, vec![reduce_cb(c)]);
        }
        let info = attack_info_windup(sim, c, &attack_frames(), *ATTACK_HITMARKS[n].last().unwrap(), windup);
        sim.chars[c].advance_normal_index();
        Ok(info)
    }
}

impl Kit for Varka {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        let ele = [Element::Pyro, Element::Hydro, Element::Electro, Element::Cryo]
            .into_iter()
            .find(|e| sim.chars.iter().any(|x| x.element == *e))
            .unwrap_or(Element::Physical);
        st_of(sim, c).ele = ele;
        sim.subscribe(Ev::CharacterSwap, "varka-exit", c, |sim, a, &c| {
            let Args::Swap { prev, .. } = a else { return };
            if *prev == c && sim.status_active(c, SKILL_KEY) {
                sim.delete_mod(c, SKILL_KEY);
            }
        });
        // a1: анемо и своя стихия от атаки, множитель навыка — от состава отряда
        if sim.chars[c].ascension >= 1 {
            for (key, stat) in [("anemo", st::ANEMOP), (ele.name(), ele.dmg_stat().unwrap())] {
                let m = Mod::stat(&format!("varka-a1-{key}"), -1, Some(stat), (c, stat), |sim, &(c, stat)| {
                    let mut m = zero_stats();
                    m[stat] = state(sim, c).a1_buff;
                    Some(m)
                });
                sim.add_mod(c, m);
            }
            a1_update(sim, c);
            let two = |e: Element| sim.chars.iter().filter(|x| x.element == e).count() >= 2;
            let phec = [Element::Pyro, Element::Hydro, Element::Electro, Element::Cryo].into_iter().any(two);
            let mult = match (two(Element::Anemo), phec) {
                (true, true) => 2.2,
                (false, false) => 1.0,
                _ => 1.4,
            };
            st_of(sim, c).a1_mult = mult;
        }
        // a4: рассеивание любым героем (у каждого раз в секунду) — стак урона атак
        for (ev, key) in [
            (Ev::SwirlPyro, "varka-a4-pyro"),
            (Ev::SwirlHydro, "varka-a4-hydro"),
            (Ev::SwirlElectro, "varka-a4-electro"),
            (Ev::SwirlCryo, "varka-a4-cryo"),
            (Ev::StellarSwirl, "varka-a4-cryo"),
        ] {
            sim.subscribe(ev, key, c, |sim, a, &c| {
                let Args::Hit { target, atk } = a else { return };
                let who = atk.info.actor;
                if target.kind() != TargetKind::Enemy || sim.status_active(who, A4_ICD_KEY) {
                    return;
                }
                sim.add_status(who, A4_ICD_KEY, 60, true);
                let on = sim.status_active(c, A4_KEY);
                let s = st_of(sim, c);
                s.a4_stacks = if on { (s.a4_stacks + 1).min(4) } else { 1 };
                sim.add_status(c, A4_KEY, 8 * 60, true);
            });
        }
        let m = Mod::attack("varka-a4", -1, c, |sim, atk, _, &c| {
            let i = &atk.info;
            let ok = matches!(i.attack_tag, tag::NORMAL | tag::EXTRA) || i.additional_tags.contains(&tag::VARKA_SPECIAL);
            if !ok || !sim.status_active(c, A4_KEY) {
                return None;
            }
            let mut m = zero_stats();
            m[st::DMGP] = num(state(sim, c).a4_stacks as f64 * 0.075);
            Some(m)
        });
        sim.add_mod(c, m);
        if sim.chars[c].cons >= 4 {
            c4_init(sim, c);
        }
        if sim.chars[c].cons >= 6 {
            // gcsim keeps this after the stacks are gone; the text ties it to them (ported.md, Г111)
            let m = Mod::stat("varka-c6-cdmg", -1, Some(st::ANEMOP), c, |sim, &c| {
                sim.status_active(c, A4_KEY).then(|| one_stat(st::CD, state(sim, c).a4_stacks as f64 * 0.2))
            });
            sim.add_mod(c, m);
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if sim.status_active(c, SKILL_KEY) {
            return self.skill_attack(sim, c);
        }
        let n = sim.chars[c].normal_counter as usize;
        let lvl = sim.chars[c].talent_attack() as usize;
        use AnimState::*;
        let windup = if matches!(sim.current_state(), Idle | Swap | Jump | Dash) { 5 } else { 0 };
        for (i, &hit) in ATTACK_HITMARKS[n].iter().enumerate() {
            let mut ai = blunt(c, &format!("Normal {n}"), tag::NORMAL, ATTACK_POISE[n][i], Element::Physical);
            ai.icd_tag = icd::TAG_NORMAL_ATTACK;
            ai.mult = num(t::ATTACK[n][i][lvl]);
            ai.hitlag_factor = 0.01;
            ai.hitlag_halt_frames = ATTACK_HALT[n][i] * 60.0;
            ai.can_be_defense_halted = n == 0 || i == 1;
            let ap = attack_shape(sim, n, i);
            sim.queue_char_task(c, (ai, ap), |sim, (ai, ap)| sim.queue_attack(ai.clone(), ap.clone(), 0, 0, vec![]), windup + hit);
        }
        let info = attack_info_windup(sim, c, &attack_frames(), *ATTACK_HITMARKS[n].last().unwrap(), windup);
        sim.chars[c].advance_normal_index();
        Ok(info)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let on = sim.status_active(c, SKILL_KEY);
        if can_devour(sim, c) {
            return self.azure_devour(sim, c);
        }
        let windup = charge_windup(sim);
        let own = state(sim, c).ele;
        for i in 0..2 {
            let (abil, ele, icd_tag, mult) = if on {
                let lvl = sim.chars[c].talent_skill() as usize;
                let own_tag = if own == Element::Physical { icd::TAG_EXTRA_ATTACK } else { icd::TAG_VARKA_EXTRA_ATTACK_ELEM };
                let tags = [own_tag, icd::TAG_VARKA_EXTRA_ATTACK_WIND];
                ("Sturm und Drang Charge", [own, Element::Anemo][i], tags[i], t::SKILL_CHARGE[i][lvl] * a1_mult(sim, c))
            } else {
                let lvl = sim.chars[c].talent_attack() as usize;
                ("Charge", Element::Physical, icd::TAG_NORMAL_ATTACK, t::CHARGE[i][lvl])
            };
            let mut ai = blunt(c, abil, tag::EXTRA, CHARGE_POISE[i], ele);
            ai.icd_tag = icd_tag;
            ai.ignore_infusion = on && ele != Element::Physical;
            ai.mult = num(mult);
            ai.hitlag_halt_frames = if i == 1 { 0.09 * 60.0 } else { 0.0 };
            ai.hitlag_factor = 0.01;
            ai.can_be_defense_halted = i == 1;
            let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 1.0)), 2.5);
            sim.queue_attack(ai, ap, CHARGE_HITMARK, CHARGE_HITMARK, vec![]);
        }
        Ok(abil_info_offset(charge_frames(), CHARGE_HITMARK, windup, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if special(sim, c) {
            return self.four_winds(sim, c);
        }
        let lvl = sim.chars[c].talent_skill() as usize;
        let mut ai = blunt(c, "Windbound Execution", tag::ELEMENTAL_ART, 100.0, Element::Anemo);
        ai.mult = num(t::SKILL_INITIAL[lvl]);
        ai.hitlag_halt_frames = 0.09 * 60.0;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        let ap = sim.combat.circle_on_target(PLAYER, None, 5.0);
        sim.queue_attack(ai, ap, SKILL_HITMARK, SKILL_HITMARK, vec![particle_cb(c)]);
        sim.queue_char_task(
            c,
            c,
            |sim, &c| {
                sim.add_status(c, SKILL_KEY, 12 * 60, true);
                if converts(sim, c) {
                    st_of(sim, c).cd_stacks = 0;
                    // готовые заряды сгорают, идущая перезарядка начинается заново
                    sim.discard_action_cooldown(c, Action::SpecialSkill, FOUR_WINDS_CD);
                    for _ in 0..sim.raw_charges(c, Action::SpecialSkill) {
                        sim.set_cd(c, Action::SpecialSkill, FOUR_WINDS_CD);
                    }
                    if sim.chars[c].cons >= 1 {
                        st_of(sim, c).c1_extra = true;
                        sim.reset_action_cooldown(c, Action::SpecialSkill);
                    }
                }
            },
            SKILL_HITMARK - 1,
        );
        sim.set_cd_with_delay(c, Action::Skill, 16 * 60, 39);
        let f = skill_frames();
        Ok(abil_info(f, f[Action::Jump as usize], AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_burst() as usize;
        let own = if converts(sim, c) { state(sim, c).ele } else { Element::Anemo };
        for i in 0..2 {
            let mut ai = blunt(c, "Northwind Avatar", tag::ELEMENTAL_BURST, BURST_POISE[i], [own, Element::Anemo][i]);
            ai.mult = num(t::BURST[i][lvl]);
            let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 2.0)), 7.0);
            sim.queue_attack(ai, ap, BURST_HITMARK[i], BURST_HITMARK[i], vec![]);
        }
        sim.extend_status(c, SKILL_KEY, 138);
        sim.set_cd(c, Action::Burst, 15 * 60);
        sim.consume_energy(c, 4);
        let f = burst_frames();
        Ok(abil_info(f, f[Action::Swap as usize], AnimState::Burst))
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if a == Action::Skill && special(sim, c) {
            let ok = sim.raw_charges(c, Action::SpecialSkill) > 0 || c6_free(sim, c, C6_SKILL_KEY);
            return (ok, if ok { Failure::None } else { Failure::SkillCd });
        }
        sim.default_action_ready(c, a, p)
    }

    fn action_stam(&self, sim: &Sim, c: usize, a: Action, _p: &Params) -> f64 {
        if a == Action::Charge {
            return if can_devour(sim, c) { 0.0 } else { 50.0 };
        }
        sim.default_action_stam(c, a)
    }

    fn cd_action(&self, sim: &Sim, c: usize, a: Action) -> Action {
        // сброс и сокращение извне у gcsim трогают и обычный навык; в отряде Варки таких эффектов нет
        if a == Action::Skill && special(sim, c) { Action::SpecialSkill } else { a }
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" => 21,
            "yelan-n0" => 4,
            _ => 0,
        }
    }
}
