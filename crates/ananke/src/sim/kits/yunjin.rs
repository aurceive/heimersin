//! Yun Jin (geo, spear): her banner adds a share of her defence to thirty normal hits of every character.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, queue_own_hit, set, table};
use crate::num::num;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::react::MAX_CHARS;
use crate::sim::shield::{Shield, ShieldType};
use crate::sim::tables::{icd, yunjin as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Yunjin;

/// Hits of the banner left to every character.
#[derive(Clone, Default)]
struct State {
    hits: [i32; MAX_CHARS],
}

crate::canon_struct!(State { hits });

const BANNER_KEY: &str = "yunjin-q";
const C2_KEY: &str = "yunjin-c2";
const C6_KEY: &str = "yunjin-c6";
const PARTICLE_ICD_KEY: &str = "yunjin-particle-icd";
const BANNER_DUR: i32 = 720;

const ATTACK_HITMARKS: [&[i32]; 5] = [&[15], &[13], &[8, 23], &[11, 23], &[15]];

fn attack_frames() -> [Frames; 5] {
    let f = |hit, all, attack| set(normal_cancel(hit, all), Action::Attack, attack);
    [f(15, 25, 20), f(13, 29, 22), f(23, 32, 31), f(23, 46, 45), normal_cancel(15, 67)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 5;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("yunjin");
    ch.state = Box::new(State::default());
    Ok(())
}

/// A4: the banner adds more with every element in the party.
fn a4(sim: &Sim, c: usize) -> f64 {
    if sim.chars[c].ascension < 4 {
        return 0.0;
    }
    let mut kinds: Vec<Element> = sim.chars.iter().map(|x| x.element).collect();
    kinds.sort_by_key(|&e| e as u8);
    kinds.dedup();
    [0.0, 0.025, 0.05, 0.075, 0.115][kinds.len()]
}

fn on_hit(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Hit { atk, .. } = a else { return };
    let who = atk.info.actor;
    if atk.info.attack_tag != tag::NORMAL || !sim.status_active(who, BANNER_KEY) || sim.kit_state_ref::<State>(c).hits[who] == 0 {
        return;
    }
    let share = t::BURST_BUFF[sim.chars[c].talent_burst() as usize] + a4(sim, c);
    atk.info.flat_dmg += sim.char_total_def(c, false) * share;
    sim.kit_state::<State>(c).hits[who] -= 1;
}

fn banner(sim: &mut Sim, &c: &usize) {
    let mut ai = hit(c, "Cliffbreaker's Banner", tag::ELEMENTAL_BURST, Element::Geo, t::BURST_DMG[sim.chars[c].talent_burst() as usize]);
    ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = 200.0;
    ai.durability = 50.0;
    let ap = sim.circle_on_player(None, 6.0);
    sim.queue_attack(ai, ap, 0, 0, vec![]);
    sim.kit_state::<State>(c).hits = [30; MAX_CHARS];
    for i in 0..sim.chars.len() {
        sim.add_status(i, BANNER_KEY, BANNER_DUR, true);
        if sim.chars[c].cons >= 2 {
            let m = Mod::attack(C2_KEY, BANNER_DUR, (), |_, a, _, _| (a.info.attack_tag == tag::NORMAL).then(|| one_stat(st::DMGP, 0.15)));
            sim.add_mod(i, m.hitlag());
        }
        if sim.chars[c].cons >= 6 {
            let m = Mod::stat(C6_KEY, BANNER_DUR, Some(st::ATKSPD), (c, i), |sim, &(c, i)| {
                (sim.kit_state_ref::<State>(c).hits[i] > 0).then(|| one_stat(st::ATKSPD, 0.12))
            });
            sim.add_mod(i, m.hitlag());
        }
    }
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &(c, n): &(usize, i32)) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 18, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("yunjin", n as f64, Element::Geo, d);
    }
}

impl Kit for Yunjin {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::EnemyHit, "yunjin-burst", c, on_hit);
        if sim.chars[c].cons >= 4 {
            for ev in [Ev::CrystallizeCryo, Ev::CrystallizeElectro, Ev::CrystallizePyro, Ev::CrystallizeHydro, Ev::LunarCrystallize] {
                sim.subscribe(ev, "yunjin-c4", c, |sim, a, &c| {
                    if matches!(a, Args::Hit { target: TargetRef::Enemy(_), atk } if atk.info.actor == c) {
                        sim.add_mod(c, Mod::stat_const("yunjin-c4", 720, Some(st::DEFP), one_stat(st::DEFP, 0.2)).hitlag());
                    }
                });
            }
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let ap = match n {
            3 => sim.box_on_player(Some(pt(0.0, -1.2)), 2.0, 3.2),
            4 => sim.circle_on_player(Some(pt(0.0, 1.1)), 2.4),
            _ => sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, 0.8)), 2.0, 220.0),
        };
        for (i, &h) in ATTACK_HITMARKS[n].iter().enumerate() {
            let halt = match (n, i) {
                (2 | 3, 0) => 0.0,
                (4, _) => 0.04,
                _ => 0.03,
            };
            let mut ai = melee_hit(c, n, StrikeType::Slash, t::ATTACK[n][i][sim.chars[c].talent_attack() as usize], halt);
            ai.can_be_defense_halted = halt > 0.0 && n != 3;
            queue_own_hit(sim, c, ai, ap.clone(), h, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n][ATTACK_HITMARKS[n].len() - 1]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Charge", tag::EXTRA, Element::Physical, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_EXTRA_ATTACK;
        ai.icd_group = icd::GROUP_POLE_EXTRA_ATTACK;
        ai.strike_type = StrikeType::Spear;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        ai.is_deployable = true;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.8);
        sim.queue_attack(ai, ap, 25, 25, vec![]);
        use Action::*;
        Ok(abil_info(table(59, &[(Skill, 58), (Burst, 58), (Dash, 29), (Jump, 29), (Swap, 57)]), 29, AnimState::ChargeAttack))
    }

    /// `hold` is the level of the charge, 1 or 2; `perfect` is the second level at once, by a counter of an enemy's attack.
    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let held = p.get("hold").copied().unwrap_or(0).clamp(0, 2) as usize;
        let (level, anim) = if p.get("perfect") == Some(&1) { (2, 0) } else { (held, held) };
        let l = sim.chars[c].talent_skill() as usize;
        let abil = ["Opening Flourish (Press)", "Opening Flourish (Level 1)", "Opening Flourish (Level 2)"][level];
        let mut ai = hit(c, abil, tag::ELEMENTAL_ART, Element::Geo, t::SKILL_DMG[level][l]);
        ai.strike_type = StrikeType::Spear;
        ai.durability = if level == 2 { 100.0 } else { 50.0 };
        ai.use_def = true;
        ai.hitlag_factor = 0.01;
        ai.hitlag_halt_frames = [3.6, 5.4, 7.2][level];
        ai.can_be_defense_halted = true;
        let n = match level {
            0 => 2,
            1 if sim.roll("yunjin-particles", 0.5) => 2,
            _ => 3,
        };
        let h = [13, 50, 93][anim];
        let ap = sim.circle_on_player(None, [4.0, 6.0, 8.0][level]);
        sim.queue_attack(ai, ap, h, h, vec![cb((c, n), particles)]);
        let (src, hp) = (sim.f, sim.char_max_hp(c) * t::SKILL_SHIELD_PCT[l] + t::SKILL_SHIELD_FLAT[l]);
        sim.add_shield(Shield {
            owner: c,
            target: c as i32,
            typ: ShieldType::YunjinSkill,
            name: "Opening Flourish (Shield)",
            src,
            ele: Element::Geo,
            hp,
            em_bonus: num(0.0),
            expires: src + h,
        });
        sim.set_cd_with_delay(c, Action::Skill, if sim.chars[c].cons >= 1 { 443 } else { 540 }, [11, 48, 90][anim]);
        use Action::*;
        let f = match anim {
            0 => table(62, &[(Dash, 49), (Jump, 48), (Swap, 59)]),
            1 => table(97, &[(Attack, 96), (Dash, 85), (Jump, 85), (Swap, 95)]),
            _ => table(141, &[(Attack, 140), (Dash, 129), (Jump, 129), (Swap, 138)]),
        };
        Ok(abil_info(f, f[Jump as usize], AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        // the old banner of hers goes at once; the others keep theirs until the new one, as in gcsim
        sim.delete_mod(c, BANNER_KEY);
        for i in 0..sim.chars.len() {
            sim.delete_mod(i, C2_KEY);
            sim.delete_mod(i, C6_KEY);
        }
        sim.queue_char_task(c, c, banner, 35);
        sim.consume_energy(c, 4);
        sim.set_cd(c, Action::Burst, 900);
        use Action::*;
        Ok(abil_info(table(57, &[(Dash, 42), (Jump, 41), (Swap, 55)]), 41, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 12 } else { 0 }
    }
}
