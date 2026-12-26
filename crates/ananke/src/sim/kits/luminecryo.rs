//! Путешественница (крио, меч): звезда навыка бьёт кристаллами и копит иней, взрыв его тратит; на трёх ледяных
//! точках заряженная атака — звёздная. Атаки в падении не перенесены.

use crate::num::num;
use std::collections::BTreeMap;

use super::{abil_info, attack_info, normal_cancel, pt, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::{Kind, Mod, stat_fn};
use crate::sim::react::{POLESTAR_FIELD_KEY, STELLAR_CONDUCT_ENABLE_KEY, STELLAR_SWIRL_ENABLE_KEY, STELLAR_SWIRL_KEY};
use crate::sim::tables::{icd, luminecryo as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag, total_atk, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct LumineCryo;

#[derive(Clone, Default)]
struct State {
    frostglow: i32,
    travel: i32,
    moon: i32,
    skill_src: i32,
}

crate::canon_struct!(State { frostglow, travel, moon } time { skill_src });

#[derive(Clone, Copy, PartialEq)]
enum Radiance {
    None,
    Conduct,
    Swirl,
}

const MAX_FROSTGLOW: i32 = 8;
const SKILL_KEY: &str = "travelercryo-e";
const SKILL_ICD_KEY: &str = "travelercryo-e-icd";
const PARTICLE_ICD_KEY: &str = "travelercryo-particle-icd";
const MOON_CA_ICD_KEY: &str = "travelercryo-special-ca-icd";
const MOON_ICD_KEY: &str = "travelercryo-truemoon-icd";
const BONUS_KEY: &str = "travelercryo-stellar-bonus";
const A4_KEY: &str = "travelercryo-a4";
const C1_KEY: &str = "travelercryo-c1";
const C1_ICD_KEY: &str = "travelercryo-c1-icd";
const C2_KEY: &str = "travelercryo-c2";
const C2_UP_KEY: &str = "travelercryo-upgrade-c2";
const C6_KEY: &str = "travelercryo-c6";
const ATTACK_HITMARKS: [i32; 5] = [16, 10, 19, 23, 14];
const ATTACK_HALT: [f64; 5] = [0.03, 0.03, 0.06, 0.06, 0.10];
const ATTACK_RADIUS: [f64; 5] = [1.6, 1.4, 1.5, 1.5, 1.6];
const ATTACK_OFFSETS: [f64; 5] = [1.0, 0.0, 0.7, 0.7, 1.0];
const CHARGE_HITMARKS: [i32; 2] = [14, 25];
const BURST_TICKS: [i32; 5] = [0, 33, 33 + 2 + 3, 33 + 2, 33 + 2 + 3 + 4];

fn attack_frames() -> [Frames; 5] {
    let mk = |h, n, a| set(normal_cancel(h, n), Action::Attack, a);
    [mk(16, 32, 24), mk(10, 23, 21), mk(19, 39, 27), mk(23, 45, 38), normal_cancel(14, 64)]
}

fn charge_frames() -> Frames {
    use Action::*;
    table(58, &[(Skill, 34), (Burst, 35), (Dash, 25), (Jump, 25), (Swap, 25)])
}

fn skill_frames() -> Frames {
    use Action::*;
    table(66, &[(Attack, 32), (Skill, 33), (Burst, 33), (Dash, 33), (Jump, 33), (Swap, 32)])
}

fn burst_frames() -> Frames {
    use Action::*;
    table(75, &[(Skill, 74), (Jump, 74), (Swap, 73)])
}

pub fn new(sim: &mut Sim, c: usize, p: &BTreeMap<String, i64>) -> SimResult<()> {
    if let Some(k) = p.keys().find(|k| k.as_str() != "start_energy") {
        return Err(format!("luminecryo: parameter {k} is not implemented yet"));
    }
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 5;
    ch.skill_con = 5;
    ch.burst_con = 3;
    ch.body = super::body("luminecryo");
    ch.state = Box::new(State::default());
    // награды за задания: по умолчанию все
    let mut m = zero_stats();
    m[st::BASE_ATK] = num(10.0);
    m[st::EM] = num(15.0 + 60.0);
    m[st::BASE_HP] = num(50.0);
    m[st::CR] = num(0.1);
    m[st::CD] = num(0.2);
    m[st::ER] = num(0.2);
    m[st::HPP] = num(0.2);
    m[st::ATKP] = num(0.2);
    m[st::DEFP] = num(0.2);
    sim.add_mod(c, Mod::stat_const("traveler-story-quest-buffs", -1, None, m));
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn radiance(sim: &Sim, c: usize) -> Radiance {
    if sim.status_active(c, POLESTAR_FIELD_KEY) {
        Radiance::Conduct
    } else if sim.status_active(c, STELLAR_SWIRL_KEY) {
        Radiance::Swirl
    } else {
        Radiance::None
    }
}

/// Звёздный вид удара; `false` — отблеска нет.
fn to_stellar(sim: &Sim, c: usize, ai: &mut AttackInfo) -> bool {
    let (text, tag) = match radiance(sim, c) {
        Radiance::None => return false,
        Radiance::Conduct => (" (Stellar-Conduct)", tag::DIRECT_STELLAR_CONDUCT),
        Radiance::Swirl => (" (Stellar Swirl)", tag::DIRECT_STELLAR_SWIRL),
    };
    ai.abil += text;
    ai.attack_tag = tag;
    ai.durability = 0.0;
    ai.ignore_def_percent = 1.0;
    true
}

fn hit(c: usize, abil: &str, attack_tag: u8, icd_tag: u16, element: Element, mult: f64) -> AttackInfo {
    AttackInfo {
        actor: c,
        abil: abil.into(),
        attack_tag,
        icd_tag,
        icd_group: icd::GROUP_DEFAULT,
        strike_type: StrikeType::Default,
        element,
        durability: 25.0,
        mult: num(mult),
        ..Default::default()
    }
}

fn a1_convert(sim: &Sim, c: usize, ai: &mut AttackInfo) {
    if sim.chars[c].ascension >= 1 && radiance(sim, c) == Radiance::Conduct && sim.status_active(c, SKILL_KEY) {
        ai.element = Element::Cryo;
        ai.ignore_infusion = true;
        ai.mult += 0.8;
    }
}

fn particle_cb(c: usize) -> Option<crate::sim::combat::CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 18, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("luminecryo", 3.0, Element::Cryo, d);
    })
}

fn weapon_cb(c: usize) -> Option<crate::sim::combat::CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy
            || radiance(sim, c) != Radiance::Conduct
            || !sim.status_active(c, SKILL_KEY)
            || sim.status_active(c, SKILL_ICD_KEY)
        {
            return;
        }
        sim.add_status(c, SKILL_ICD_KEY, 12, true);
        crystals(sim, c, &[3]);
    })
}

fn crystals(sim: &mut Sim, c: usize, delays: &[i32]) {
    let lvl = sim.chars[c].talent_skill() as usize;
    let mut ai = hit(c, "Frostpierce Star", tag::ELEMENTAL_ART, icd::TAG_TRAVELER_CRYO_ICICLE, Element::Cryo, t::CRYSTAL[lvl]);
    ai.icd_group = icd::GROUP_TRAVELER_CRYO_ICICLE;
    let travel = state(sim, c).travel;
    for &d in delays {
        let ap = sim.combat.circle_on_target(sim.primary(), None, 1.2);
        let stack = cb(c, |sim, a, &c| {
            if a.target.kind() == TargetKind::Enemy {
                let s = st_of(sim, c);
                s.frostglow = (s.frostglow + 1).min(MAX_FROSTGLOW);
            }
        });
        let c2 = cb(c, |sim, a, &c| {
            if sim.chars[c].cons < 2 || a.target.kind() != TargetKind::Enemy {
                return;
            }
            let on = sim.player.active;
            let m = Mod::stat(C2_KEY, 5 * 60, Some(st::EM), on, |sim, &on| {
                let mut m = zero_stats();
                m[st::EM] = if sim.status_active(on, C2_UP_KEY) { num(120.0) } else { num(60.0) };
                Some(m)
            });
            sim.add_mod(on, m.hitlag());
        });
        sim.queue_attack(ai.clone(), ap, d, d + travel, vec![stack, c2]);
    }
}

fn skill_ticker(sim: &mut Sim, c: usize, src: i32) {
    if state(sim, c).skill_src != src || !sim.status_active(c, SKILL_KEY) {
        return;
    }
    if radiance(sim, c) != Radiance::Conduct {
        crystals(sim, c, &[0, 13]);
    }
    sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| skill_ticker(sim, c, src), 163 + 13);
}

/// Звёздная заряженная атака: три ледяные точки, звезда на поле, раз в 15 с.
fn moon_charge(sim: &mut Sim, c: usize) -> bool {
    if state(sim, c).moon < 3 || !sim.status_active(c, SKILL_KEY) || sim.status_active(c, MOON_CA_ICD_KEY) {
        return false;
    }
    sim.add_status(c, MOON_CA_ICD_KEY, 15 * 60 + CHARGE_HITMARKS[0], true);
    let s = st_of(sim, c);
    s.moon = 0;
    s.frostglow = (s.frostglow + 2).min(MAX_FROSTGLOW);
    true
}

impl Kit for LumineCryo {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.custom.insert(STELLAR_CONDUCT_ENABLE_KEY.into(), 1.0);
        sim.custom.insert(STELLAR_SWIRL_ENABLE_KEY.into(), 1.0);
        sim.subscribe(Ev::EnemyHit, BONUS_KEY, c, |sim, a, &c| {
            let Args::Hit { atk, .. } = a else { return };
            if tag::is_stellar_direct(atk.info.attack_tag) {
                atk.info.base_dmg_bonus += (sim.char_total_atk(c) / 100.0 * 0.0035).min(0.07);
            }
        });
        sim.subscribe(Ev::SpecialReactionAttack, &format!("{BONUS_KEY}-reaction"), c, |sim, a, &c| {
            let Args::Hit { atk, .. } = a else { return };
            if tag::is_stellar_react(atk.info.attack_tag) {
                atk.info.base_dmg_bonus += (sim.char_total_atk(c) / 100.0 * 0.0035).min(0.07);
            }
        });
        sim.subscribe(Ev::EnemyDamage, "cryo-mc-truemoon", c, |sim, a, &c| {
            let Args::Damage { target: TargetRef::Enemy(_), atk, .. } = a else { return };
            if !tag::is_stellar(atk.info.attack_tag) || sim.status_active(c, MOON_ICD_KEY) {
                return;
            }
            sim.add_status(c, MOON_ICD_KEY, 120, true);
            let s = st_of(sim, c);
            s.moon = (s.moon + 1).min(3);
        });
        if sim.chars[c].ascension >= 4 {
            let amount = stat_fn(c, |sim, &c| {
                let mut m = zero_stats();
                m[st::EM] = (total_atk(&sim.select_stat(c, true, &[st::BASE_ATK, st::ATKP, st::ATK])) * 0.08).min(160.0);
                Some(m)
            });
            sim.add_mod(c, Mod::new(A4_KEY, -1, Kind::Stat { stat: Some(st::EM), extra: true, amount }));
        }
        if sim.chars[c].cons >= 1 {
            sim.subscribe(Ev::EnemyDamage, C1_KEY, c, |sim, a, &c| {
                let Args::Damage { target: TargetRef::Enemy(_), atk, .. } = a else { return };
                if !tag::is_stellar(atk.info.attack_tag) || atk.info.actor != c || sim.status_active(c, C1_ICD_KEY) {
                    return;
                }
                sim.add_status(c, C1_ICD_KEY, 30, true);
                sim.add_energy(c, C1_KEY, 5.0);
            });
        }
        if sim.chars[c].cons >= 2 {
            for ev in [Ev::StellarConduct, Ev::StellarSwirl] {
                sim.subscribe(ev, C2_KEY, (), |sim, a, _| {
                    let Args::Hit { target: TargetRef::Enemy(_), atk } = a else { return };
                    let who = atk.info.actor;
                    if sim.status_active(who, C2_KEY) {
                        sim.add_status(who, C2_UP_KEY, 5 * 60, true);
                    }
                });
            }
            sim.subscribe(Ev::EnemyDamage, C2_KEY, (), |sim, a, _| {
                let Args::Damage { target: TargetRef::Enemy(_), atk, .. } = a else { return };
                let who = atk.info.actor;
                if tag::is_stellar(atk.info.attack_tag) && sim.status_active(who, C2_KEY) {
                    let d = sim.mod_duration(who, C2_KEY);
                    sim.add_status(who, C2_UP_KEY, d, true);
                }
            });
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let lvl = sim.chars[c].talent_attack() as usize;
        let mut ai = AttackInfo {
            strike_type: StrikeType::Slash,
            hitlag_factor: 0.01,
            hitlag_halt_frames: ATTACK_HALT[n] * 60.0,
            can_be_defense_halted: true,
            ..hit(c, &format!("Normal {n}"), tag::NORMAL, icd::TAG_NORMAL_ATTACK, Element::Physical, t::ATTACK[n][lvl])
        };
        let off = Some(pt(0.0, ATTACK_OFFSETS[n]));
        let ap = if n == 1 { sim.box_on_player(off, 1.4, 2.2) } else { sim.circle_on_player(off, ATTACK_RADIUS[n]) };
        a1_convert(sim, c, &mut ai);
        sim.queue_attack(ai, ap, ATTACK_HITMARKS[n], ATTACK_HITMARKS[n], vec![weapon_cb(c)]);
        let fr = attack_frames();
        let info = attack_info(sim, c, &fr, fr[n][Action::Invalid as usize], ATTACK_HITMARKS[n]);
        sim.chars[c].advance_normal_index();
        Ok(info)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_attack() as usize;
        let moon = moon_charge(sim, c);
        for i in 0..2 {
            let mut ai = hit(c, &format!("Charge {i}"), tag::EXTRA, icd::TAG_NORMAL_ATTACK, Element::Physical, t::CHARGE[1][i][lvl]);
            ai.strike_type = StrikeType::Slash;
            let mut ap = sim.circle_on_player(None, 2.2);
            if moon {
                ai.element = Element::Cryo;
                ai.ignore_infusion = true;
                ai.icd_tag = icd::TAG_TRAVELER_ENHANCED_CA;
                ai.mult += 1.4;
                ai.hitlag_halt_frames = 3.0;
                ai.hitlag_factor = 0.05;
                ai.can_be_defense_halted = true;
                ap = sim.circle_on_player(Some(pt(0.0, 1.0)), 3.2);
                if to_stellar(sim, c, &mut ai) {
                    ai.icd_tag = icd::TAG_NONE;
                }
            } else {
                a1_convert(sim, c, &mut ai);
            }
            sim.queue_attack(ai, ap, CHARGE_HITMARKS[i], CHARGE_HITMARKS[i], vec![weapon_cb(c)]);
        }
        Ok(abil_info(charge_frames(), CHARGE_HITMARKS[1], AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        st_of(sim, c).travel = p.get("travel").copied().unwrap_or(9) as i32;
        let lvl = sim.chars[c].talent_skill() as usize;
        let ai = hit(c, "Ice Fog Piercer", tag::ELEMENTAL_ART, icd::TAG_ELEMENTAL_ART, Element::Cryo, t::SKILL[lvl]);
        let ap = sim.combat.circle_on_target_fan(super::PLAYER, Some(pt(0.0, -0.3)), 8.0, 60.0);
        sim.queue_attack(ai, ap, 19, 19, vec![particle_cb(c)]);
        let src = sim.f;
        st_of(sim, c).skill_src = src;
        sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| skill_ticker(sim, c, src), 178);
        let longer = if sim.chars[c].cons >= 4 { 3 * 60 } else { 0 };
        sim.add_status(c, SKILL_KEY, 19 + 12 * 60 + longer, true);
        sim.set_cd_with_delay(c, Action::Skill, 15 * 60, 17);
        let fr = skill_frames();
        Ok(abil_info(fr, fr[Action::Swap as usize], AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let travel = p.get("travel").copied().unwrap_or(6) as i32;
        sim.queue_char_task(c, (c, travel), |sim, &(c, travel)| {
                let lvl = sim.chars[c].talent_burst() as usize;
                let stacks = state(sim, c).frostglow;
                let k = stacks as f64;
                let mut ai = hit(c, "Frostbound Javelin", tag::ELEMENTAL_BURST, icd::TAG_ELEMENTAL_BURST, Element::Cryo, t::BURST[lvl] + t::FLOW_GLOW_BONUS[lvl] * k);
                let kind = radiance(sim, c);
                to_stellar(sim, c, &mut ai);
                match kind {
                    Radiance::Conduct => ai.mult = num(t::BURST_S_S_C[lvl] + t::FLOW_GLOW_BONUS_S_S_C[lvl] * k),
                    Radiance::Swirl => ai.mult = num(t::BURST_S_SW[lvl] + t::FROST_GLOW_BONUS_S_SW[lvl] * k),
                    Radiance::None => {}
                }
                let hits = if stacks == MAX_FROSTGLOW { 5 } else { 3 };
                for d in &BURST_TICKS[..hits] {
                    let ap = sim.combat.circle_on_target(sim.primary(), Some(pt(0.0, -0.3)), 4.5);
                    sim.queue_attack(ai.clone(), ap, 0, travel + d, vec![]);
                }
                if sim.chars[c].cons >= 6 {
                    for i in (0..sim.chars.len()).filter(|&i| i != c) {
                        let m = Mod::react(C6_KEY, 15 * 60, 0.05 * k, |_, ai, &b| if tag::is_stellar(ai.attack_tag) { num(b) } else { num(0.0) });
                        sim.add_mod(i, m.hitlag());
                    }
                }
                st_of(sim, c).frostglow = 0;
            },
            36,
        );
        sim.set_cd(c, Action::Burst, 15 * 60);
        sim.consume_energy(c, 6);
        let fr = burst_frames();
        Ok(abil_info(fr, fr[Action::Swap as usize], AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 7 } else { 0 }
    }
}
