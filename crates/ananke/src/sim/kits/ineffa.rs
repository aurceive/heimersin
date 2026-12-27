//! Инеффа (электро, копьё): навык со щитом и «Биргиттой», которая бьёт раз в две секунды и под облаком
//! лунного заряда — ещё раз им; взрыв вызывает её заново. Созвездия не сделаны.

use crate::num::{lit, num};
use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, normal_cancel, pt, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, CbFn, cb};
use crate::sim::data::At;
use crate::sim::mods::{Kind, Mod, stat_fn};
use crate::sim::react::LC_KEY;
use crate::sim::shield::{Shield, ShieldType};
use crate::sim::tables::{icd, ineffa as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag, total_atk, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Ineffa;

#[derive(Clone, Default)]
struct State {
    birgitta_src: i32,
}

crate::canon_struct!(State {} time { birgitta_src });

const PARTICLE_ICD_KEY: &str = "ineffa-particle-icd";
const BIRGITTA_KEY: &str = "birgitta";
const A4_KEY: &str = "ineffa-a4";
const SKILL_HITMARK: i32 = 26;
const BURST_HITMARK: i32 = 111;
const CHARGE_HITMARK: i32 = 23;
const ATTACK_HITMARKS: [&[i32]; 4] = [&[9], &[17], &[10, 21], &[27]];
const ATTACK_HALT: [&[f64]; 4] = [&[0.06], &[0.06], &[0.0, 0.06], &[0.1]];
const ATTACK_OFFSET: [&[f64]; 4] = [&[0.3], &[0.5], &[0.2, -0.2], &[0.5]];

fn attack_frames() -> [Frames; 4] {
    let f = |hit, all, attack, charge| set(set(normal_cancel(hit, all), Action::Attack, attack), Action::Charge, charge);
    [f(9, 35, 12, 27), f(17, 46, 19, 39), f(21, 48, 33, 39), set(normal_cancel(27, 55), Action::Attack, 52)]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    if ch.cons > 0 {
        return Err("ineffa c1+ is not implemented yet".into());
    }
    ch.energy_max = 60.0;
    ch.normal_hit_num = 4;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.moonsign = 1;
    ch.body = super::body("ineffa");
    ch.state = Box::new(State::default());
    Ok(())
}

fn info(c: usize, abil: &str, attack_tag: u8, mult: f64) -> AttackInfo {
    AttackInfo {
        actor: c,
        abil: abil.into(),
        attack_tag,
        icd_tag: icd::TAG_NONE,
        icd_group: icd::GROUP_DEFAULT,
        strike_type: StrikeType::Default,
        element: Element::Electro,
        durability: 25.0,
        mult: num(mult),
        ..Default::default()
    }
}

fn particle_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 18, true);
        if sim.roll("ineffa-particle", 0.66) {
            let d = sim.chars[c].particle_delay;
            sim.queue_particle("ineffa", 1.0, Element::Electro, d);
        }
    })
}

fn summon(sim: &mut Sim, c: usize) {
    let src = sim.f;
    sim.kit_state::<State>(c).birgitta_src = src;
    sim.add_status(c, BIRGITTA_KEY, 20 * 60, false);
    sim.add_task((c, At(src)), |sim, &(c, At(src))| discharge(sim, c, src), 42);
}

fn discharge(sim: &mut Sim, c: usize, src: i32) {
    if sim.kit_state_ref::<State>(c).birgitta_src != src || !sim.status_active(c, BIRGITTA_KEY) {
        return;
    }
    let ai = info(c, "Birgitta", tag::ELEMENTAL_ART, t::SKILL_DOT[sim.chars[c].talent_skill() as usize]);
    let ap = sim.combat.circle_on_target(sim.primary(), None, 4.0);
    sim.queue_attack(ai, ap, 0, 0, vec![particle_cb(c)]);
    if sim.chars[c].ascension >= 1 && sim.status_duration(LC_KEY) > 0 {
        sim.add_task(
            c,
            |sim, &c| {
                let mut ai = info(c, "Birgitta (A1)", tag::DIRECT_LUNAR_CHARGED, 0.65);
                ai.durability = 0.0;
                ai.ignore_def_percent = 1.0;
                let ap = sim.combat.circle_on_target(sim.primary(), None, 4.0);
                sim.queue_attack(ai, ap, 0, 0, vec![]);
            },
            38,
        );
    }
    sim.add_task((c, At(src)), |sim, &(c, At(src))| discharge(sim, c, src), 119);
}

impl Kit for Ineffa {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension >= 4 {
            // a4: мастерство себе и активному герою — от атаки
            for i in 0..sim.chars.len() {
                let amount = stat_fn((c, i), |sim, &(c, i)| {
                    if sim.player.active != i && c != i || !sim.status_active(c, A4_KEY) {
                        return None;
                    }
                    let atk = total_atk(&sim.select_stat(c, true, &[st::BASE_ATK, st::ATKP, st::ATK]));
                    let mut m = zero_stats();
                    m[st::EM] = atk * 0.06;
                    Some(m)
                });
                sim.add_mod(i, Mod::new("ineffa-a4-buff", -1, Kind::Stat { stat: Some(st::EM), extra: true, amount }).hitlag());
            }
        }
        super::flins::lunar_charge_bonus(sim, c, "ineffa-lc-bonus");
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let lvl = sim.chars[c].talent_attack() as usize;
        for (i, &hit) in ATTACK_HITMARKS[n].iter().enumerate() {
            let mut ai = info(c, &format!("Normal {n}"), tag::NORMAL, t::ATTACK[n][i][lvl]);
            ai.element = Element::Physical;
            ai.icd_tag = icd::TAG_NORMAL_ATTACK;
            ai.strike_type = if n == 3 { StrikeType::Spear } else { StrikeType::Slash };
            ai.hitlag_factor = 0.01;
            ai.hitlag_halt_frames = ATTACK_HALT[n][i] * 60.0;
            ai.can_be_defense_halted = !(n == 2 && i == 0);
            let off = Some(pt(0.0, ATTACK_OFFSET[n][i]));
            let ap = match n {
                0 | 1 => sim.combat.circle_on_target(PLAYER, off, 1.6),
                2 => sim.combat.box_on_target(PLAYER, off, 2.8, 2.0),
                _ => sim.combat.box_on_target(PLAYER, off, 2.4, 4.0),
            };
            sim.queue_char_task(c, (ai, ap), |sim, (ai, ap)| sim.queue_attack(ai.clone(), ap.clone(), 0, 0, vec![]), hit);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], *ATTACK_HITMARKS[n].last().unwrap());
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = info(c, "Charge", tag::EXTRA, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        ai.icd_group = icd::GROUP_POLE_EXTRA_ATTACK;
        ai.strike_type = StrikeType::Slash;
        ai.element = Element::Physical;
        // у gcsim задержка здесь записана в секундах, а не в кадрах
        ai.hitlag_halt_frames = 0.06;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.5)), 2.35);
        sim.queue_attack(ai, ap, CHARGE_HITMARK, CHARGE_HITMARK, vec![]);
        use Action::*;
        let h = CHARGE_HITMARK;
        let f = table(60, &[(Attack, 45), (Skill, 45), (Burst, 45), (Dash, h), (Jump, h), (Swap, 43)]);
        Ok(abil_info(f, h, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let ai = info(c, "Cleaning Mode: Carrier Frequency", tag::ELEMENTAL_ART, t::SKILL_INITIAL[sim.chars[c].talent_skill() as usize]);
        let ap = sim.combat.circle_on_target(PLAYER, None, 3.5);
        sim.queue_attack(ai, ap, SKILL_HITMARK, SKILL_HITMARK, vec![]);
        sim.queue_char_task(
            c,
            c,
            |sim, &c| {
                let lvl = sim.chars[c].talent_skill() as usize;
                let hp = t::SHIELD_ATK[lvl] * sim.char_total_atk(c) + t::SHIELD_FLAT[lvl];
                let f = sim.f;
                sim.add_shield(Shield {
                    owner: c,
                    target: -1,
                    typ: ShieldType::IneffaSkill,
                    name: "Optical Flow Shield Barrier",
                    src: f,
                    ele: Element::Electro,
                    // щит урона не меняет
                    hp,
                    em_bonus: lit(0.0),
                    expires: f + 20 * 60,
                });
            },
            4,
        );
        sim.queue_char_task(c, c, |sim, &c| summon(sim, c), SKILL_HITMARK + 42);
        sim.set_cd_with_delay(c, Action::Skill, 16 * 60, 1);
        Ok(abil_info(table(32, &[(Action::Swap, 31)]), 31, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let ai = info(c, "Supreme Instruction: Cyclonic Exterminator", tag::ELEMENTAL_BURST, t::BURST[sim.chars[c].talent_burst() as usize]);
        sim.queue_char_task(
            c,
            ai,
            |sim, ai| {
                let ap = sim.combat.circle_on_target(PLAYER, None, 6.0);
                sim.queue_attack(ai.clone(), ap, 0, 0, vec![]);
            },
            BURST_HITMARK,
        );
        if sim.chars[c].ascension >= 4 {
            sim.add_status(c, A4_KEY, 20 * 60, true);
        }
        sim.set_cd(c, Action::Burst, 15 * 60);
        sim.delete_mod(c, BIRGITTA_KEY);
        sim.queue_char_task(c, c, |sim, &c| summon(sim, c), BURST_HITMARK);
        sim.consume_energy(c, 4);
        use Action::*;
        let f = table(130, &[(Attack, 127), (Skill, 127), (Dash, 105), (Jump, 106), (Swap, 126)]);
        Ok(abil_info(f, 105, AnimState::Burst))
    }

    fn next_queue_item_is_valid(&self, sim: &Sim, c: usize, _k: usize, a: Action, _p: &Params) -> KResult<()> {
        if a == Action::Charge && sim.chars[c].normal_counter == 0 {
            return Err("need to use attack right before charge".into());
        }
        Ok(())
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 12 } else { 0 }
    }
}
