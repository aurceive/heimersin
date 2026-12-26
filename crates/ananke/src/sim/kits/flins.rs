//! Флинс (электро, копьё): навык включает электро-атаки и «Северную грозу», после неё взрыв — дешёвая
//! «Громовая симфония» лунным зарядом. Созвездия — до третьего.

use crate::num::num;
use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, normal_cancel, pt, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, AttackPattern, CbFn, Pos, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::mods::{Kind, Mod, stat_fn};
use crate::sim::react::{LC_KEY, LUNAR_CHARGE_ENABLE_KEY};
use crate::sim::tables::{flins as t, icd};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, StrikeType, TargetKind, TargetRef, st, tag, total_atk, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Flins;

const C1_KEY: &str = "flins-c1";
const C2_KEY: &str = "flins-c2";
const C2_DELAY: i32 = 20;
const SKILL_KEY: &str = "manifest-flame";
const PARTICLE_ICD_KEY: &str = "flins-particle-icd";
const STORM_CD_KEY: &str = "spearstorm-cd";
const SYMPHONY_KEY: &str = "thunderous-symphony";
const SKILL_HITMARK: i32 = 19;
const STORM_HITMARK: i32 = 23;
const CHARGE_HITMARK: i32 = 28;
const BURST_HITMARK: i32 = 93;
const BURST_MID: [i32; 4] = [17, 26, 35, 44];
const BURST_FINAL: i32 = 71;
const ATTACK_HITMARKS: [&[i32]; 5] = [&[11], &[11], &[16], &[20, 29], &[29]];
const ATTACK_HALT: [f64; 5] = [0.02, 0.02, 0.03, 0.0, 0.06];

fn attack_frames() -> [Frames; 5] {
    let f = |hit, all, attack, charge| set(set(normal_cancel(hit, all), Action::Attack, attack), Action::Charge, charge);
    [
        f(11, 31, 14, 25),
        f(11, 31, 16, 27),
        f(16, 45, 23, 25),
        set(normal_cancel(29, 67), Action::Attack, 40),
        set(normal_cancel(29, 68), Action::Walk, 58),
    ]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    if ch.cons > 3 {
        return Err("flins c4+ is not implemented yet".into());
    }
    ch.energy_max = 80.0;
    ch.normal_hit_num = 5;
    ch.skill_con = 5;
    ch.burst_con = 3;
    ch.moonsign = 1;
    ch.body = super::body("flins");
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

/// Прямой удар лунным зарядом: без ауры и мимо защиты.
fn lunar(c: usize, abil: &str, mult: f64) -> AttackInfo {
    AttackInfo { durability: 0.0, ignore_def_percent: 1.0, ..info(c, abil, tag::DIRECT_LUNAR_CHARGED, mult) }
}

fn particle_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 120, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("flins", 1.0, Element::Electro, d);
    })
}

/// C2: the first normal attack to hit within 6 s of the spearstorm adds a Lunar-Charged strike.
fn c2_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || !sim.status_active(c, C2_KEY) {
            return;
        }
        sim.delete_mod(c, C2_KEY);
        let ap = sim.combat.circle_on_target(Pos::Target(a.target), None, 2.5);
        sim.queue_attack(lunar(c, "The Devil's Wall (C2)", 0.5), ap, C2_DELAY, C2_DELAY, vec![]);
    })
}

/// Прибавка к базовому урону лунного заряда от атаки героя: у Флинса и Инеффы одинаковая.
pub(super) fn lunar_charge_bonus(sim: &mut Sim, c: usize, key: &str) {
    sim.custom.insert(LUNAR_CHARGE_ENABLE_KEY.into(), 1.0);
    for (ev, key, want) in [
        (Ev::EnemyHit, key.to_string(), tag::DIRECT_LUNAR_CHARGED),
        (Ev::SpecialReactionAttack, format!("{key}-lc-atk"), tag::REACTION_LUNAR_CHARGE),
    ] {
        sim.subscribe(ev, &key, (c, want), |sim, a, &(c, want)| {
            let Args::Hit { atk, .. } = a else { return };
            if atk.info.attack_tag == want {
                atk.info.base_dmg_bonus += (sim.char_total_atk(c) / 100.0 * 0.007).min(0.14);
            }
        });
    }
}

fn attack_shape(sim: &Sim, n: usize) -> AttackPattern {
    match n {
        0 => sim.combat.box_on_target(PLAYER, Some(pt(0.0, -0.5)), 1.3, 3.2),
        1 => sim.combat.box_on_target(PLAYER, Some(pt(0.3, -1.6)), 2.0, 3.8),
        _ => sim.combat.circle_on_target(PLAYER, Some(pt(0.0, [0.8, 1.2, 0.6][n - 2])), 2.8),
    }
}

fn symphony(sim: &mut Sim, c: usize) -> KResult<ActionInfo> {
    let lvl = sim.chars[c].talent_burst() as usize;
    let mut ai = lunar(c, "Thunderous Symphony", t::SYMPHONY[lvl]);
    let ap = sim.combat.circle_on_target(PLAYER, None, 7.0);
    sim.queue_attack(ai.clone(), ap.clone(), 44, 44, vec![]);
    if sim.moonsign_level() >= 2 && sim.status_duration(LC_KEY) > 0 {
        ai.mult = num(t::SYMPHONY_EXTRA[lvl]);
        sim.queue_attack(ai, ap, 44, 62, vec![]);
    }
    sim.consume_energy_partial(c, 3, 30.0);
    sim.delete_mod(c, SYMPHONY_KEY);
    use Action::*;
    let f = table(81, &[(Attack, 53), (Skill, 53), (Dash, 51), (Jump, 50), (Walk, 58)]);
    Ok(abil_info(f, 50, AnimState::Burst))
}

fn spearstorm(sim: &mut Sim, c: usize) -> KResult<ActionInfo> {
    let ai = info(c, "Northland Spearstorm", tag::ELEMENTAL_ART, t::SKILL_DMG[sim.chars[c].talent_skill() as usize]);
    let ap = sim.combat.box_on_target(PLAYER, None, 4.0, 6.0);
    sim.queue_attack(ai, ap, STORM_HITMARK, STORM_HITMARK, vec![]);
    sim.add_status(c, STORM_CD_KEY, if sim.chars[c].cons >= 1 { 4 } else { 6 } * 60, false);
    if sim.chars[c].cons >= 2 {
        sim.add_status(c, C2_KEY, 6 * 60, true);
    }
    sim.add_status(c, SYMPHONY_KEY, 6 * 60, true);
    use Action::*;
    let f = table(42, &[(Attack, 28), (Burst, 28), (Dash, 26), (Jump, 26), (Walk, 32)]);
    Ok(abil_info(f, 26, AnimState::Skill))
}

impl Kit for Flins {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::CharacterSwap, "flins-exit", c, |sim, a, &c| {
            let Args::Swap { prev, .. } = a else { return };
            if *prev == c && sim.status_active(c, SKILL_KEY) {
                for k in [SKILL_KEY, STORM_CD_KEY, SYMPHONY_KEY] {
                    sim.delete_mod(c, k);
                }
            }
        });
        if sim.chars[c].ascension >= 1 {
            let m = Mod::react("flins-a1", -1, (), |sim, ai, _| {
                let lunar = matches!(ai.attack_tag, tag::DIRECT_LUNAR_CHARGED | tag::REACTION_LUNAR_CHARGE);
                if lunar && sim.moonsign_level() >= 2 { num(0.2) } else { num(0.0) }
            });
            sim.add_mod(c, m);
        }
        if sim.chars[c].ascension >= 4 {
            let amount = stat_fn(c, |sim, &c| {
                let atk = total_atk(&sim.select_stat(c, true, &[st::BASE_ATK, st::ATKP, st::ATK]));
                let mut m = zero_stats();
                m[st::EM] = (atk * 0.08).min(160.0);
                Some(m)
            });
            sim.add_mod(c, Mod::new("flins-a4", -1, Kind::Stat { stat: Some(st::EM), extra: true, amount }));
        }
        lunar_charge_bonus(sim, c, "flins-lc-bonus");
        if sim.chars[c].cons >= 1 {
            // anyone's reaction
            sim.subscribe(Ev::LunarCharged, C1_KEY, c, |sim, a, &c| {
                let Args::Hit { target, .. } = a else { return };
                if target.kind() == TargetKind::Enemy && !sim.status_active(c, C1_KEY) {
                    sim.add_energy(c, C1_KEY, 8.0);
                    sim.add_status(c, C1_KEY, 330, true);
                }
            });
        }
        if sim.chars[c].cons >= 2 && sim.moonsign_level() >= 2 {
            sim.subscribe(Ev::EnemyDamage, "flins-c2-gleam", c, |sim, a, &c| {
                let Args::Damage { target: TargetRef::Enemy(e), atk, .. } = a else { return };
                if atk.info.actor == c && sim.player.active == c && atk.info.element == Element::Electro {
                    sim.enemy_add_resist_mod(*e, "flins-c2-res", 7 * 60, true, Element::Electro, -0.25);
                }
            });
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let on = sim.status_active(c, SKILL_KEY);
        for (i, &hit) in ATTACK_HITMARKS[n].iter().enumerate() {
            let mut ai = if on {
                info(c, &format!("Normal {n} (Skill)"), tag::NORMAL, t::SKILL_ATTACK[n][i][sim.chars[c].talent_skill() as usize])
            } else {
                info(c, &format!("Normal {n}"), tag::NORMAL, t::ATTACK[n][i][sim.chars[c].talent_attack() as usize])
            };
            ai.element = if on { Element::Electro } else { Element::Physical };
            ai.ignore_infusion = on;
            ai.icd_tag = icd::TAG_NORMAL_ATTACK;
            ai.strike_type = if n < 2 { StrikeType::Spear } else { StrikeType::Slash };
            ai.hitlag_factor = 0.01;
            ai.hitlag_halt_frames = ATTACK_HALT[n] * 60.0;
            ai.can_be_defense_halted = n != 3;
            let ap = attack_shape(sim, n);
            sim.queue_char_task(
                c,
                (c, on, ai, ap),
                |sim, (c, on, ai, ap)| {
                    let mut cbs = if *on { vec![particle_cb(*c)] } else { vec![] };
                    if sim.chars[*c].cons >= 2 {
                        cbs.push(c2_cb(*c));
                    }
                    sim.queue_attack(ai.clone(), ap.clone(), 0, 0, cbs);
                },
                hit,
            );
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], *ATTACK_HITMARKS[n].last().unwrap());
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_attack() as usize;
        let on = sim.status_active(c, SKILL_KEY);
        let mut ai = info(c, "Charge", tag::EXTRA, if on { t::SKILL_CHARGE[lvl] } else { t::CHARGE[lvl] });
        ai.icd_group = icd::GROUP_POLE_EXTRA_ATTACK;
        ai.strike_type = StrikeType::Slash;
        ai.element = if on { Element::Electro } else { Element::Physical };
        ai.ignore_infusion = on;
        let ap = sim.combat.box_hit(PLAYER, sim.primary(), None, 4.0, 6.0);
        sim.queue_attack(ai, ap, CHARGE_HITMARK, CHARGE_HITMARK, vec![]);
        use Action::*;
        let h = CHARGE_HITMARK;
        let f = table(60, &[(Skill, h), (Burst, h), (Dash, h), (Jump, h), (Walk, 52), (Swap, 43)]);
        Ok(abil_info(f, h, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if sim.status_active(c, SKILL_KEY) {
            return spearstorm(sim, c);
        }
        let mut ai = info(c, "Arcane Light (0 dmg)", tag::NONE, 0.0);
        ai.durability = 0.0;
        let ap = sim.combat.circle_on_target(PLAYER, None, 3.0);
        sim.queue_attack(ai, ap, SKILL_HITMARK, SKILL_HITMARK, vec![]);
        sim.add_status(c, SKILL_KEY, 10 * 60 + SKILL_HITMARK, true);
        sim.queue_char_task(c, c, |sim, &c| sim.delete_mod(c, STORM_CD_KEY), 10 * 60 + SKILL_HITMARK);
        sim.set_cd_with_delay(c, Action::Skill, 16 * 60, SKILL_HITMARK);
        use Action::*;
        let f = table(44, &[(Attack, 19), (Skill, 22), (Burst, 19), (Dash, 17), (Jump, 18), (Swap, 17)]);
        Ok(abil_info(f, 17, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if sim.status_active(c, SYMPHONY_KEY) {
            return symphony(sim, c);
        }
        sim.queue_char_task(
            c,
            c,
            |sim, &c| {
                let lvl = sim.chars[c].talent_burst() as usize;
                let ap = sim.combat.circle_on_target(PLAYER, None, 7.0);
                sim.queue_attack(info(c, "Cometh the Night (Initial)", tag::ELEMENTAL_BURST, t::BURST_INIT[lvl]), ap.clone(), 0, 0, vec![]);
                let hits = if sim.moonsign_level() >= 2 { 4 } else { 2 };
                for &d in &BURST_MID[..hits] {
                    sim.queue_attack(lunar(c, "Cometh the Night (Mid)", t::BURST_MID[lvl]), ap.clone(), 0, d, vec![]);
                }
                sim.queue_attack(lunar(c, "Cometh the Night (Final)", t::BURST_FINAL[lvl]), ap, 0, BURST_FINAL, vec![]);
            },
            BURST_HITMARK,
        );
        sim.set_cd(c, Action::Burst, 15 * 60);
        sim.consume_energy(c, 4);
        use Action::*;
        let f = table(130, &[(Attack, 102), (Skill, 103), (Dash, 103), (Jump, 103), (Swap, 91)]);
        Ok(abil_info(f, 91, AnimState::Burst))
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if a == Action::Skill && sim.status_active(c, SKILL_KEY) {
            let ok = !sim.status_active(c, STORM_CD_KEY);
            return (ok, if ok { Failure::None } else { Failure::SkillCd });
        }
        if a == Action::Burst && sim.status_active(c, SYMPHONY_KEY) {
            if sim.edist.is_some() {
                unimplemented!("flins symphony with an energy distribution");
            }
            let ok = sim.flags.ignore_burst_energy || sim.chars[c].energy >= 30.0;
            return (ok, if ok { Failure::None } else { Failure::InsufficientEnergy });
        }
        sim.default_action_ready(c, a, p)
    }

    fn next_queue_item_is_valid(&self, sim: &Sim, c: usize, _k: usize, a: Action, _p: &Params) -> KResult<()> {
        if a == Action::Charge && sim.chars[c].normal_counter == 0 {
            return Err("need to use attack right before charge".into());
        }
        Ok(())
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 15 } else { 0 }
    }
}
