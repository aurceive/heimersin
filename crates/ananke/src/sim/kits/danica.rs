//! Даника (электро, двуручный меч): навык с защитой и боем горничной, координированные удары,
//! вход с навыком при смене, взрыв с прибавкой к атаке отряда в поле Полярной звезды.

use crate::num::{lit, num};
use std::collections::BTreeMap;

use super::{abil, abil_info, attack_info, normal_cancel, pt, set};
use crate::sim::data::At;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, Pos, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::mods::{Kind, Mod, stat_fn};
use crate::sim::react::{POLESTAR_FIELD_KEY, STELLAR_CONDUCT_ENABLE_KEY};
use crate::sim::shield::{Shield, ShieldType};
use crate::sim::tables::{danica as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag, total_atk, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Danica;

#[derive(Clone, Default)]
struct State {
    will: f64,
    skill_src: i32,
    do_entry_skill: bool,
}

crate::canon_struct!(State { will, do_entry_skill } time { skill_src });

const SKILL_HITMARK: i32 = 22;
const SKILL_ENTRY_HITMARK: i32 = 42;
const SKILL_KEY: &str = "danica-skill";
const SKILL_ICD_KEY: &str = "danica-skill-icd";
const SKILL_EXCITE_ICD_KEY: &str = "danica-skill-excite-icd";
const PARTICLE_ICD_KEY: &str = "danica-particle-icd";
const MAID_DEFEND_KEY: &str = "danica-maid-defend";
const MAID_COMBAT_KEY: &str = "danica-maid-combat";
const ENTRY_SKILL_CD_KEY: &str = "danica-entry-skill-cd";
const WILL_MAX: f64 = 100.0;
const STELLAR_TEXT: &str = " (Stellar-Conduct)";
const STELLAR_BONUS_KEY: &str = "danica-stellar-bonus";
const A1_KEY: &str = "danica-a1";
const A4_KEY: &str = "danica-a4";
const C1_ICD_KEY: &str = "danica-c1-icd";
const BURST_KEY: &str = "danica-burst";
const BURST_BUFF_KEY: &str = "danica-burst-buff";
const BURST_HITMARKS: [i32; 5] = [102, 102 + 11, 102 + 11 + 14, 102 + 11 + 14 + 15, 102 + 11 + 14 + 15 + 26];
const BURST_DURA: [f64; 5] = [25.0, 0.0, 25.0, 0.0, 25.0];
const BURST_HIT_HALT: [f64; 5] = [0.03, 0.02, 0.02, 0.03, 0.06];
const BUFF_DELAY: i32 = 106;
const ATTACK_HITMARKS: [i32; 4] = [27, 24, 19, 41];
const ATTACK_POISE: [f64; 4] = [105.8, 98.1, 115.34, 151.68];
const ATTACK_HALT: [f64; 4] = [0.10, 0.10, 0.09, 0.15];
const ATTACK_OFFSETS: [f64; 4] = [1.0, 1.0, 1.0, -1.0];
const NORMAL_HIT_NUM: i64 = 4;

fn skill_frames() -> Frames {
    let f = abil(44);
    let f = set(f, Action::Burst, 34);
    let f = set(f, Action::Dash, 34);
    set(f, Action::Jump, 34)
}

fn attack_frames() -> [Frames; 4] {
    let mk = |h, n, a, c| set(set(normal_cancel(h, n), Action::Attack, a), Action::Charge, c);
    [mk(27, 54, 38, 41), mk(24, 66, 46, 48), mk(19, 72, 31, 40), mk(41, 112, 106, 109)]
}

fn burst_frames() -> Frames {
    abil(100)
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = NORMAL_HIT_NUM;
    ch.skill_con = 5;
    ch.burst_con = 3;
    ch.body = super::body("danica");
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn radiance(sim: &Sim, c: usize) -> bool {
    sim.status_active(c, POLESTAR_FIELD_KEY)
}

fn to_stellar(sim: &Sim, c: usize, ai: &mut AttackInfo, mult: f64) {
    if radiance(sim, c) {
        ai.abil += STELLAR_TEXT;
        ai.attack_tag = tag::DIRECT_STELLAR_CONDUCT;
        ai.durability = 0.0;
        ai.mult = num(mult);
        ai.ignore_def_percent = 1.0;
    }
}

fn maid_combat(sim: &Sim, c: usize) -> bool {
    !sim.status_active(c, MAID_DEFEND_KEY) && sim.status_active(c, MAID_COMBAT_KEY)
}

fn particle_cb(c: usize) -> Option<crate::sim::combat::CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy {
            return;
        }
        if sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 14 * 60, false);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("danica", 5.0, Element::Electro, d);
    })
}

fn a1_ticker(sim: &mut Sim, c: usize, src: i32) {
    if st_of(sim, c).skill_src != src {
        return;
    }
    if !sim.status_active(c, SKILL_KEY) {
        return;
    }
    let ap = sim.circle_on_player(None, 9.0);
    for e in sim.combat.enemies_within(&ap) {
        let mut val = 0.15;
        if radiance(sim, c) {
            val = 0.3;
            sim.enemy_add_resist_mod(e, &format!("{A1_KEY}-cryo"), 90, true, Element::Cryo, -val);
        }
        sim.enemy_add_resist_mod(e, &format!("{A1_KEY}-electro"), 90, true, Element::Electro, -val);
    }
    sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| a1_ticker(sim, c, src), 60);
}

fn entry_skill(sim: &mut Sim, c: usize) -> ActionInfo {
    st_of(sim, c).will = 0.0;
    sim.add_status(c, MAID_DEFEND_KEY, 25 * 60, true);
    sim.add_status(c, SKILL_KEY, 25 * 60, true);
    // щит
    let lvl = sim.chars[c].talent_skill();
    let hp = sim.char_total_atk(c) * t::SKILL_SHIELD_ATK[lvl as usize] + t::SKILL_SHIELD_FLAT[lvl as usize];
    let f = sim.f;
    sim.add_shield(Shield {
        owner: c,
        target: -1,
        typ: ShieldType::DanicaSkill,
        name: "Danica Skill",
        src: f,
        ele: Element::Electro,
        // щит урона не меняет
        hp,
        em_bonus: lit(0.0),
        expires: f + 25 * 60,
    });
    st_of(sim, c).do_entry_skill = false;
    sim.add_status(c, ENTRY_SKILL_CD_KEY, 16 * 60, false);
    if sim.chars[c].ascension >= 4 {
        let mut buff = zero_stats();
        buff[st::ATKP] = num(0.2);
        sim.add_mod(c, Mod::stat_const(A4_KEY, 25 * 60, Some(st::ATKP), buff).hitlag());
    }
    if sim.chars[c].cons >= 1 && !sim.status_active(c, C1_ICD_KEY) {
        sim.add_status(c, C1_ICD_KEY, 14 * 60, true);
        sim.add_energy(c, "danica-c1", 20.0);
    }
    sim.queue_char_task(c, c, |sim, &c| {
            let lvl = sim.chars[c].talent_skill();
            let ai = AttackInfo {
                actor: c,
                abil: "Skill Entry".into(),
                attack_tag: tag::DIRECT_STELLAR_CONDUCT,
                strike_type: StrikeType::Default,
                element: Element::Electro,
                mult: num(t::SKILL_PROTECT[lvl as usize]),
                ignore_def_percent: 1.0,
                ..Default::default()
            };
            let ap = sim.circle_on_player(None, 2.0);
            sim.queue_attack(ai, ap, 0, 0, vec![particle_cb(c)]);
        },
        SKILL_ENTRY_HITMARK,
    );
    let fr = abil(60);
    abil_info(fr, fr[Action::Dash as usize], AnimState::Skill)
}

impl Kit for Danica {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        // звёздная проводимость
        sim.custom.insert(STELLAR_CONDUCT_ENABLE_KEY.into(), 1.0);
        sim.subscribe(Ev::EnemyHit, STELLAR_BONUS_KEY, c, |sim, a, &c| {
            let Args::Hit { atk, .. } = a else { return };
            if atk.info.attack_tag != tag::DIRECT_STELLAR_CONDUCT {
                return;
            }
            let bonus = (sim.char_total_atk(c) / 100.0 * 0.007).min(0.14);
            atk.info.base_dmg_bonus += bonus;
        });
        // навык
        sim.subscribe(Ev::EnemyDamage, SKILL_KEY, c, |sim, a, &c| {
            if sim.player.active == c {
                return;
            }
            let Args::Damage { target, atk, .. } = a else { return };
            let TargetRef::Enemy(e) = *target else { return };
            if sim.player.active != atk.info.actor {
                return;
            }
            if !matches!(atk.info.element, Element::Electro | Element::Cryo) {
                return;
            }
            if !sim.status_active(c, SKILL_KEY) {
                return;
            }
            if !sim.status_active(c, SKILL_EXCITE_ICD_KEY) {
                let s = st_of(sim, c);
                s.will = (s.will + 50.0).min(WILL_MAX);
                sim.add_status(c, SKILL_EXCITE_ICD_KEY, 6, true);
            }
            if sim.status_active(c, SKILL_ICD_KEY) {
                return;
            }
            sim.add_status(c, SKILL_ICD_KEY, 90, true);
            let lvl = sim.chars[c].talent_skill();
            let ai = AttackInfo {
                actor: c,
                abil: "Skill (Coordinated)".into(),
                attack_tag: tag::ELEMENTAL_ART,
                icd_tag: icd::TAG_NONE,
                icd_group: icd::GROUP_DEFAULT,
                strike_type: StrikeType::Default,
                element: Element::Electro,
                durability: 25.0,
                mult: num(t::SKILL_COORD[lvl as usize]),
                ..Default::default()
            };
            let ap = sim.combat.circle_on_target(Pos::Target(TargetRef::Enemy(e)), None, 2.0);
            sim.queue_attack(ai, ap, 5, 5, vec![]);
        });
        sim.subscribe(Ev::CharacterSwap, SKILL_KEY, c, |sim, a, &c| {
            let Args::Swap { next, .. } = a else { return };
            if *next != c {
                return;
            }
            if st_of(sim, c).will < WILL_MAX {
                return;
            }
            if !sim.status_active(c, SKILL_KEY) {
                return;
            }
            if sim.status_active(c, ENTRY_SKILL_CD_KEY) {
                return;
            }
            if maid_combat(sim, c) {
                return;
            }
            st_of(sim, c).do_entry_skill = true;
            let _ = sim.exec(Action::Skill, c, &Params::new());
        });
        // взрыв: прибавка к атаке всем, пока действует бафф
        let lvl = sim.chars[c].talent_burst() as usize;
        let scaling = t::BURST_ATK_BONUS[lvl];
        let max_buff = t::BURST_MAX_ATK_BONUS[lvl];
        let c1 = if sim.chars[c].cons >= 1 { 1.0 } else { 0.0 };
        for i in 0..sim.chars.len() {
            let amount = stat_fn((c, scaling, max_buff, c1), |sim, &(c, scaling, max_buff, c1)| {
                if !sim.status_active(c, BURST_KEY) {
                    return None;
                }
                let total = total_atk(&sim.select_stat(c, true, &[st::BASE_ATK, st::ATKP, st::ATK]));
                let mut m = zero_stats();
                m[st::ATK] = (total * scaling).min(max_buff) * (1.0 + c1);
                Some(m)
            });
            sim.add_mod(i, Mod::new(BURST_BUFF_KEY, -1, Kind::Stat { stat: Some(st::ATK), extra: true, amount }));
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if sim.status_active(c, SKILL_KEY) {
            return Err("danica attack during skill not implemented".into());
        }
        let n = sim.chars[c].normal_counter as usize;
        let lvl = sim.chars[c].talent_attack() as usize;
        let mut ai = AttackInfo {
            actor: c,
            abil: format!("Normal {n}"),
            attack_tag: tag::NORMAL,
            icd_tag: icd::TAG_NORMAL_ATTACK,
            icd_group: icd::GROUP_DEFAULT,
            strike_type: StrikeType::Blunt,
            element: Element::Physical,
            durability: 25.0,
            mult: num(t::ATTACK[n][lvl]),
            hitlag_factor: 0.01,
            hitlag_halt_frames: ATTACK_HALT[n] * 60.0,
            can_be_defense_halted: true,
            ..Default::default()
        };
        ai.poise_dmg = ATTACK_POISE[n];
        sim.queue_char_task(c, (n, ai), |sim, (n, ai)| {
                let n = *n;
                let off = Some(pt(0.0, ATTACK_OFFSETS[n]));
                let ap = if n == 3 { sim.box_on_player(off, 2.0, 3.0) } else { sim.circle_on_player(off, 2.0) };
                sim.queue_attack(ai.clone(), ap, 0, 0, vec![]);
            },
            ATTACK_HITMARKS[n],
        );
        let fr = attack_frames();
        let info = attack_info(sim, c, &fr, fr[n][Action::Invalid as usize], ATTACK_HITMARKS[n]);
        sim.chars[c].advance_normal_index();
        Ok(info)
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if st_of(sim, c).do_entry_skill {
            return Ok(entry_skill(sim, c));
        }
        sim.queue_char_task(c, c, |sim, &c| {
                st_of(sim, c).skill_src = sim.f;
                let lvl = sim.chars[c].talent_skill();
                let ai = AttackInfo {
                    actor: c,
                    abil: "Skill".into(),
                    attack_tag: tag::ELEMENTAL_ART,
                    icd_tag: icd::TAG_ELEMENTAL_ART,
                    icd_group: icd::GROUP_DEFAULT,
                    strike_type: StrikeType::Blunt,
                    poise_dmg: 100.0,
                    element: Element::Electro,
                    durability: 25.0,
                    hitlag_factor: 0.01,
                    hitlag_halt_frames: 2.4,
                    mult: num(t::SKILL[lvl as usize]),
                    can_be_defense_halted: true,
                    ..Default::default()
                };
                let ap = sim.circle_on_player(None, 2.0);
                sim.queue_attack(ai, ap, 0, 0, vec![particle_cb(c)]);
                sim.add_status(c, SKILL_KEY, 25 * 60, true);
                if sim.chars[c].ascension >= 1 {
                    let src = st_of(sim, c).skill_src;
                    a1_ticker(sim, c, src);
                }
            },
            SKILL_HITMARK,
        );
        sim.set_cd_with_delay(c, Action::Skill, 18 * 60, 20);
        let fr = skill_frames();
        Ok(abil_info(fr, fr[Action::Dash as usize], AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        for (i, &delay) in BURST_HITMARKS.iter().enumerate() {
            sim.queue_char_task(c, (c, i), |sim, &(c, i)| {
                    let lvl = sim.chars[c].talent_burst() as usize;
                    let mut ai = AttackInfo {
                        actor: c,
                        abil: "Burst".into(),
                        attack_tag: tag::ELEMENTAL_BURST,
                        icd_tag: icd::TAG_NONE,
                        icd_group: icd::GROUP_DEFAULT,
                        strike_type: StrikeType::Default,
                        element: Element::Electro,
                        durability: BURST_DURA[i],
                        mult: num(t::BURST[i][lvl]),
                        hitlag_factor: 0.01,
                        hitlag_halt_frames: BURST_HIT_HALT[i] * 60.0,
                        is_deployable: true,
                        ..Default::default()
                    };
                    match i {
                        0 => {
                            ai.strike_type = StrikeType::Blunt;
                            ai.poise_dmg = 60.0;
                        }
                        4 => {
                            ai.strike_type = StrikeType::Blunt;
                            ai.poise_dmg = 90.0;
                        }
                        _ => {}
                    }
                    let ap = sim.circle_on_player(None, 2.0);
                    sim.queue_attack(ai.clone(), ap, 0, 0, vec![]);
                    if !radiance(sim, c) {
                        return;
                    }
                    if i == 0 || i == 4 {
                        to_stellar(sim, c, &mut ai, t::BURST1_SSC[lvl]);
                        let ap = sim.circle_on_player(None, 2.0);
                        sim.queue_attack(ai, ap, 1, 1, vec![]);
                    }
                },
                delay,
            );
        }
        sim.queue_char_task(c, c, |sim, &c| {
                if radiance(sim, c) {
                    sim.add_status(c, BURST_KEY, 20 * 60, true);
                }
            },
            BUFF_DELAY,
        );
        sim.set_cd(c, Action::Burst, 18 * 60);
        sim.consume_energy(c, 8);
        let fr = burst_frames();
        Ok(abil_info(fr, fr[Action::Dash as usize], AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" => 24,
            "yelan-n0" => 18,
            _ => 0,
        }
    }
}
