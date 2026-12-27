//! Алёша (электро, древковое): навык и последний удар серии метят врага, следующий меткий удар меняет метку на усиление
//! того, кто на поле, — атака, а в поле звезды и звёздная проводимость. Взрыв — удары вокруг раз в две секунды.
//! Удары Тугарина лечат активного героя (а1) и того, у кого меньше всего здоровья (с4).

use crate::num::num;
use std::collections::BTreeMap;

use super::{abil, abil_info, attack_info, normal_cancel, pt, set, table};
use crate::sim::action::Frames;
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, AttackPattern, CbFn, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::react::POLESTAR_FIELD_KEY;
use crate::sim::tables::{alyosha as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag, zero_stats};
use crate::sim::{Sim, SimResult, action::ActionInfo};

pub struct Alyosha;

#[derive(Clone, Default)]
struct State {
    stacks: i32,
    burst_src: i32,
}

crate::canon_struct!(State { stacks } time { burst_src });

const PARTICLE_ICD_KEY: &str = "alyosha-particle-icd";
const MARK_KEY: &str = "alyosha-hunters-mark";
const BUFF_KEY: &str = "alyosha-hunters-precision";
const BURST_KEY: &str = "alyosha-burst";
const C1_ICD_KEY: &str = "alyosha-c1-icd";

const ATTACK_HITMARKS: [&[i32]; 4] = [&[13], &[14], &[17, 32], &[17]];
const ATTACK_HALT: [&[f64]; 4] = [&[3.6], &[3.6], &[0.0, 0.0], &[0.0]];
const ATTACK_DEF: [&[bool]; 4] = [&[true], &[true], &[false, false], &[false]];
const MARK_DUR: i32 = 902;
const CHARGE_HITMARK: i32 = 24;

fn attack_frames() -> [Frames; 4] {
    use Action::*;
    [
        set(set(normal_cancel(13, 34), Attack, 18), Charge, 24),
        set(set(normal_cancel(14, 38), Attack, 23), Charge, 26),
        set(set(normal_cancel(32, 65), Attack, 53), Charge, 54),
        set(normal_cancel(17, 62), Attack, 56),
    ]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 70.0;
    ch.normal_hit_num = 4;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("alyosha");
    ch.state = Box::new(State::default());
    Ok(())
}

fn stacks(sim: &Sim, c: usize) -> i32 {
    sim.kit_state_ref::<State>(c).stacks
}

fn electro(c: usize, abil: &str, attack_tag: u8, icd_tag: u16, icd_group: u16, mult: f64) -> AttackInfo {
    AttackInfo { actor: c, abil: abil.into(), attack_tag, icd_tag, icd_group, element: Element::Electro, durability: 25.0, mult: num(mult), ..Default::default() }
}

fn particle_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 60, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("alyosha", 5.0, Element::Electro, d);
    })
}

/// Метка на враге превращается в усиление; без метки `apply` её ставит. И то и другое — через 6 кадров после удара.
fn mark_cb(c: usize, apply: bool) -> Option<CbFn> {
    cb((c, apply), |sim, a, &(c, apply)| {
        let TargetRef::Enemy(e) = a.target else { return };
        sim.add_task((c, apply, e), |sim, &(c, apply, e)| mark(sim, c, apply, e), 6);
    })
}

fn mark(sim: &mut Sim, c: usize, apply: bool, e: usize) {
    if sim.combat.enemies[e].status_active(MARK_KEY, sim.f) {
        sim.enemy_delete_status(e, MARK_KEY);
        let kept = if sim.status_active(c, BUFF_KEY) { stacks(sim, c) } else { 0 };
        let max = if sim.chars[c].cons >= 6 { 2 } else { 1 };
        sim.kit_state::<State>(c).stacks = (kept + 1).min(max);
        sim.add_status(c, BUFF_KEY, MARK_DUR, true);
    } else if apply {
        sim.enemy_add_status(e, MARK_KEY, MARK_DUR, true);
    }
}

fn tugarin_heals(sim: &mut Sim, c: usize) {
    if sim.chars[c].ascension >= 1 {
        let hp = sim.char_total_atk(c) * 1.2;
        sim.heal(c, sim.player.active, hp);
    }
    if sim.chars[c].cons >= 4 {
        let mut to = c;
        for i in 0..sim.chars.len() {
            if sim.hp_ratio(i) < sim.hp_ratio(to) {
                to = i;
            }
        }
        let hp = sim.char_total_atk(c) * 0.6;
        sim.heal(c, to, hp);
    }
}

/// Поле бьёт там, где стоял враг при взрыве; Тугарин — того, кто сейчас ближе. С2 ставит метку ударом поля.
fn burst_ticker(sim: &mut Sim, (c, src, field): &(usize, At, AttackPattern)) {
    let c = *c;
    if sim.kit_state_ref::<State>(c).burst_src != src.0 || !sim.status_active(c, BURST_KEY) {
        return;
    }
    let burst = |abil, mult| electro(c, abil, tag::ELEMENTAL_BURST, icd::TAG_ELEMENTAL_BURST, icd::GROUP_ALYOSHA_BURST, mult);
    let lvl = sim.chars[c].talent_burst() as usize;
    sim.queue_attack(burst("Fulgurite Hunting Field", t::BURST[lvl]), field.clone(), 0, 0, vec![]);
    if let (true, TargetRef::Enemy(e)) = (sim.chars[c].cons >= 2, sim.combat.primary_target()) {
        sim.enemy_add_status(e, MARK_KEY, MARK_DUR, true);
    }
    let dog = burst("Tugarin", t::BURST_TICK[lvl]);
    let bite = |sim: &mut Sim, (c, dog): &(usize, AttackInfo)| {
        let ap = sim.combat.circle_on_target(sim.primary(), None, 1.0);
        sim.queue_attack(dog.clone(), ap, 0, 0, vec![mark_cb(*c, false)]);
        tugarin_heals(sim, *c);
    };
    sim.add_task((c, dog), bite, 39);
    sim.add_task((c, *src, field.clone()), burst_ticker, 118);
}

impl Kit for Alyosha {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        for i in 0..sim.chars.len() {
            sim.add_mod(i, Mod::stat("alyosha-hunters-precision-atkp", -1, Some(st::ATKP), (c, i), |sim, &(c, i)| {
                if !sim.status_active(c, BUFF_KEY) || sim.player.active != i {
                    return None;
                }
                let mut m = zero_stats();
                m[st::ATKP] = num(t::SKILL_BUFF[sim.chars[c].talent_skill() as usize] * stacks(sim, c) as f64);
                Some(m)
            }));
        }
        if sim.chars[c].ascension >= 4 {
            sim.add_mod(c, Mod::attack("alyosha-a4", -1, c, |sim, atk, _, &c| {
                if !matches!(atk.info.attack_tag, tag::ELEMENTAL_ART | tag::ELEMENTAL_ART_HOLD | tag::ELEMENTAL_BURST) {
                    return None;
                }
                let mut m = zero_stats();
                m[st::DMGP] = (sim.char_stat(c, st::ER) / 0.01 * 0.0035).min(0.7);
                Some(m)
            }));
        }
        for i in 0..sim.chars.len() {
            sim.add_mod(i, Mod::react("alyosha-ssc", -1, (c, i), |sim, ai, &(c, i)| {
                let on = ai.attack_tag == tag::DIRECT_STELLAR_CONDUCT && sim.player.active == i;
                if !on || !sim.status_active(c, POLESTAR_FIELD_KEY) || !sim.status_active(c, BUFF_KEY) {
                    return num(0.0);
                }
                num(0.2 * stacks(sim, c) as f64)
            }));
        }
        if sim.chars[c].cons >= 1 {
            for ev in [
                Ev::Overload, Ev::ElectroCharged, Ev::LunarCharged, Ev::Superconduct, Ev::StellarConduct, Ev::SwirlElectro,
                Ev::CrystallizeElectro, Ev::Hyperbloom, Ev::Quicken, Ev::Aggravate,
            ] {
                sim.subscribe(ev, "alyosha-c1", c, |sim, a, &c| {
                    let Args::Hit { target: TargetRef::Enemy(_), .. } = a else { return };
                    if sim.status_active(c, C1_ICD_KEY) {
                        return;
                    }
                    sim.add_status(c, C1_ICD_KEY, 18 * 60, true);
                    sim.add_energy(c, "alyosha-c1", 15.0);
                });
            }
        }
        if sim.chars[c].cons >= 6 {
            for i in 0..sim.chars.len() {
                sim.add_mod(i, Mod::stat("alyosha-c6-em", -1, Some(st::EM), (c, i), |sim, &(c, i)| {
                    if !sim.status_active(c, BUFF_KEY) || stacks(sim, c) < 2 || sim.player.active != i {
                        return None;
                    }
                    let mut m = zero_stats();
                    m[st::EM] = num(100.0);
                    Some(m)
                }));
            }
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let lvl = sim.chars[c].talent_attack() as usize;
        for (i, &hit) in ATTACK_HITMARKS[n].iter().enumerate() {
            let ai = AttackInfo {
                actor: c,
                abil: format!("Normal {n}"),
                attack_tag: tag::NORMAL,
                icd_tag: icd::TAG_NORMAL_ATTACK,
                icd_group: icd::GROUP_DEFAULT,
                strike_type: if n == 1 || n == 3 || (n, i) == (2, 1) { StrikeType::Spear } else { StrikeType::Slash },
                element: Element::Physical,
                durability: 25.0,
                mult: num(t::ATTACK[n][i][lvl]),
                hitlag_factor: 0.01,
                hitlag_halt_frames: ATTACK_HALT[n][i],
                can_be_defense_halted: ATTACK_DEF[n][i],
                ..Default::default()
            };
            let ap = match n {
                0 => sim.circle_on_player(Some(pt(0.0, 0.6)), 2.0),
                1 => sim.box_on_player(Some(pt(0.2, 0.0)), 2.0, 4.0),
                2 if i == 0 => sim.circle_on_player(Some(pt(0.0, 0.8)), 1.8),
                2 => sim.box_on_player(Some(pt(0.0, -0.5)), 2.0, 4.0),
                _ => sim.box_on_player(Some(pt(0.0, 0.5)), 2.4, 6.0),
            };
            super::queue_own_hit(sim, c, ai, ap, hit, vec![if n == 3 { mark_cb(c, true) } else { None }]);
        }
        let fr = attack_frames();
        let info = attack_info(sim, c, &fr, fr[n][Action::Invalid as usize], *ATTACK_HITMARKS[n].last().unwrap());
        sim.chars[c].advance_normal_index();
        Ok(info)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let ai = AttackInfo {
            actor: c,
            abil: "Charge Attack".into(),
            attack_tag: tag::EXTRA,
            icd_tag: icd::TAG_EXTRA_ATTACK,
            icd_group: icd::GROUP_POLE_EXTRA_ATTACK,
            strike_type: StrikeType::Spear,
            element: Element::Physical,
            durability: 25.0,
            mult: num(t::CHARGE[sim.chars[c].talent_attack() as usize]),
            hitlag_factor: 0.01,
            can_be_defense_halted: true,
            is_deployable: true,
            ..Default::default()
        };
        let ap = sim.combat.circle_hit(super::PLAYER, sim.primary(), None, 0.8);
        sim.queue_attack(ai, ap, 0, CHARGE_HITMARK, vec![]);
        use Action::*;
        let fr = table(63, &[(Skill, 62), (Burst, 62), (Dash, CHARGE_HITMARK), (Jump, CHARGE_HITMARK), (Swap, 61)]);
        Ok(abil_info(fr, CHARGE_HITMARK, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_skill() as usize;
        let hold = p.get("hold").is_some_and(|&h| h > 0);
        let (abil_name, mult, hit, cd) = if hold { ("Skill (Hold)", t::SKILL_HOLD[lvl], 113, 111) } else { ("Skill", t::SKILL_TAP[lvl], 18, 16) };
        let ai = electro(c, abil_name, tag::ELEMENTAL_ART, icd::TAG_NONE, icd::GROUP_DEFAULT, mult);
        let ap = if hold { sim.combat.circle_on_target_fan(super::PLAYER, None, 15.0, 150.0) } else { sim.box_on_player(None, 2.5, 10.0) };
        sim.queue_attack(ai, ap, hit, hit, vec![particle_cb(c), mark_cb(c, true)]);
        sim.set_cd_with_delay(c, Action::Skill, 15 * 60, cd);
        use Action::*;
        Ok(if hold {
            let fr = table(142, &[(Attack, 138), (Burst, 138), (Dash, 138), (Jump, 138), (Swap, 137)]);
            abil_info(fr, 137, AnimState::Skill)
        } else {
            let fr = table(31, &[(Attack, 30), (Burst, 30), (Dash, 30), (Walk, 30), (Swap, 29)]);
            abil_info(fr, 29, AnimState::Skill)
        })
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let src = sim.f;
        sim.kit_state::<State>(c).burst_src = src;
        let field = sim.combat.circle_on_target(sim.primary(), None, 6.0);
        sim.add_task((c, At(src), field), burst_ticker, 79);
        let longer = if sim.chars[c].cons >= 2 { 6 * 60 } else { 0 };
        sim.add_status(c, BURST_KEY, 14 * 60 + longer, true);
        sim.set_cd_with_delay(c, Action::Burst, 18 * 60, 1);
        sim.consume_energy(c, 7);
        use Action::*;
        let fr = set(set(set(set(abil(55), Attack, 54), Skill, 53), Walk, 54), Swap, 52);
        Ok(abil_info(fr, 52, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 14 } else { 0 }
    }
}
