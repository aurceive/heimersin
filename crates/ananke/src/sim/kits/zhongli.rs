//! Zhongli (geo, polearm): his stele strikes every two seconds, alone and through the other constructs around it;
//! his shield lowers every resistance of the enemies near the active character.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, melee_hit, normal_cancel, pt, set, table};
use crate::num::{Num, lit};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, CbFn, Pos, Snapshot, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::geo::{Construct, ConstructTyp};
use crate::sim::geom;
use crate::sim::shield::{Shield, ShieldType};
use crate::sim::tables::{icd, zhongli as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, tag};
use crate::sim::{Sim, SimResult};

pub struct Zhongli;

#[derive(Clone)]
struct State {
    /// The attack of the steles: a new one renews it for all.
    stele: Option<(AttackInfo, Snapshot)>,
    /// Stacks of A1.
    fortify: i32,
}

crate::canon_struct!(State { stele, fortify });

const PARTICLE_ICD_KEY: &str = "zhongli-particle-icd";
const A1_KEY: &str = "zhongli-a1";
const STELE_LIFE: i64 = 1860;
const STELE_TICK: i32 = 120;
/// How far a stele resonates, and the side of the square it strikes.
const STELE_REACH: f64 = 8.0;
const SHIELD_LIFE: i32 = 1200;
const ATTACK_CANCEL: [i32; 6] = [11, 9, 8, 16, 4, 29];
const ATTACK_HITMARKS: [&[i32]; 6] = [&[11], &[9], &[8], &[16], &[11, 18, 23, 29], &[29]];
const SHRED: [(Element, &str); 8] = [
    (Element::Pyro, "zhongli-pyro"),
    (Element::Hydro, "zhongli-hydro"),
    (Element::Cryo, "zhongli-cryo"),
    (Element::Electro, "zhongli-electro"),
    (Element::Geo, "zhongli-geo"),
    (Element::Anemo, "zhongli-anemo"),
    (Element::Physical, "zhongli-physical"),
    (Element::Dendro, "zhongli-dendro"),
];

fn attack_frames() -> [Frames; 6] {
    use Action::*;
    let f = |n: usize, all, v: &[(Action, i32)]| v.iter().fold(normal_cancel(ATTACK_CANCEL[n], all), |t, &(a, n)| set(t, a, n));
    [
        f(0, 30, &[(Attack, 18)]),
        f(1, 30, &[(Attack, 13)]),
        f(2, 28, &[(Attack, 19)]),
        f(3, 34, &[(Charge, 33)]),
        f(4, 31, &[(Attack, 27), (Skill, 5), (Burst, 5), (Dash, 5), (Jump, 5)]),
        f(5, 54, &[]),
    ]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 40.0;
    ch.normal_hit_num = 6;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.body = super::body("zhongli");
    ch.state = Box::new(State { stele: None, fortify: 0 });
    Ok(())
}

/// A4: `share` of his HP added to the damage.
fn a4(sim: &Sim, c: usize, share: f64) -> Num {
    if sim.chars[c].ascension >= 4 { sim.char_max_hp(c) * share } else { lit(0.0) }
}

fn particle_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 90, true);
        if sim.roll("zhongli-particle", 0.5) {
            let d = sim.chars[c].particle_delay;
            sim.queue_particle("zhongli", 1.0, Element::Geo, d);
        }
    })
}

fn max_steles(sim: &Sim, c: usize) -> usize {
    1 + (sim.chars[c].cons >= 1) as usize
}

fn add_stele(sim: &mut Sim, c: usize, dur: i32) {
    let lvl = sim.chars[c].talent_skill() as usize;
    let mut ai = hit(c, "Stone Stele (Initial)", tag::ELEMENTAL_ART, Element::Geo, t::SKILL[lvl]);
    ai.icd_tag = icd::TAG_ELEMENTAL_ART;
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = 200.0;
    ai.durability = 50.0;
    ai.flat_dmg = a4(sim, c, 0.019);
    let dir = sim.combat.player.direction;
    let pos = geom::offset_point(sim.combat.player.pos(), pt(0.0, 3.0), dir);
    let ap = sim.combat.circle_on_target(Pos::Point(pos), None, 2.0);
    sim.queue_attack(ai.clone(), ap, 0, 0, vec![particle_cb(c)]);
    let src = sim.f;
    let full = sim.count_constructs(ConstructTyp::Zhongli) == max_steles(sim, c);
    sim.add_construct(Construct { typ: ConstructTyp::Zhongli, src, expires: src + dur, pos, dir }, full);
    if dur < STELE_TICK {
        return;
    }
    ai.abil = "Stone Stele (Tick)".into();
    ai.poise_dmg = 0.0;
    ai.durability = 25.0;
    ai.mult = lit(t::SKILL_TICK[lvl]);
    let snap = sim.snapshot(c, &mut ai);
    sim.kit_state::<State>(c).stele = Some((ai, snap));
    sim.add_task((c, At(src)), |sim, &(c, At(src))| stele_tick(sim, c, src), STELE_TICK);
}

fn stele_tick(sim: &mut Sim, c: usize, src: i32) {
    // moondrifts can appear in the same frame
    let Some(me) = sim.constructs.iter().find(|x| x.typ == ConstructTyp::Zhongli && x.src == src).cloned() else { return };
    let (ai, snap) = sim.kit_state_ref::<State>(c).stele.clone().expect("set with the stele");
    let others = sim.constructs.iter().filter(|x| x.typ != ConstructTyp::Zhongli && x.pos.sub(me.pos).mag2() <= STELE_REACH * STELE_REACH);
    let from: Vec<_> = std::iter::once(&me).chain(others).map(|x| geom::offset_point(x.pos, pt(0.0, -4.0), x.dir)).collect();
    let particle = particle_cb(c);
    for p in from {
        let ap = sim.combat.box_on_target(Pos::Point(p), None, STELE_REACH, STELE_REACH);
        sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap, 0, vec![particle.clone()]);
    }
    sim.add_task((c, At(src)), |sim, &(c, At(src))| stele_tick(sim, c, src), STELE_TICK);
}

fn add_jade_shield(sim: &mut Sim, c: usize) {
    let lvl = sim.chars[c].talent_skill() as usize;
    let hp = t::SHIELD_BASE[lvl] + t::SHIELD_PER[lvl] * sim.char_max_hp(c);
    let f = sim.f;
    sim.add_shield(Shield {
        owner: c,
        target: -1,
        typ: ShieldType::ZhongliJadeShield,
        name: "Zhongli Skill",
        src: f,
        ele: Element::Geo,
        hp,
        em_bonus: lit(0.0),
        expires: f + SHIELD_LIFE,
    });
    for i in (0..=SHIELD_LIFE).step_by(18) {
        sim.add_task((), |sim, _| shred(sim), i);
    }
}

/// Damage to the shield: A1 makes shields stronger while it holds, C6 turns a part of the damage into healing.
pub(crate) fn shield_hit(sim: &mut Sim, c: usize, damage: Num) {
    if sim.chars[c].cons >= 6 {
        let amount = (0.4 * damage).min(0.08 * sim.char_max_hp(c));
        sim.heal(c, sim.player.active, amount);
    }
    if sim.chars[c].ascension >= 1 {
        let s = sim.kit_state::<State>(c);
        s.fortify = (s.fortify + 1).min(5);
        let bonus = 0.05 * s.fortify as f64;
        sim.add_shield_bonus(A1_KEY, -1, bonus);
    }
}

/// While the shield holds, everything near the active character loses resistance for a second.
fn shred(sim: &mut Sim) {
    if !sim.has_shield(ShieldType::ZhongliJadeShield) {
        return;
    }
    let near = sim.combat.circle_on_target(PLAYER, None, 7.5);
    for e in sim.combat.enemies_within(&near) {
        for (ele, key) in SHRED {
            sim.enemy_add_resist_mod(e, key, 60, true, ele, -0.2);
        }
    }
}

impl Kit for Zhongli {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::ShieldBreak, A1_KEY, c, |sim, a, &c| {
            if matches!(a, Args::Shield(s) if s.typ == ShieldType::ZhongliJadeShield) {
                sim.kit_state::<State>(c).fortify = 0;
                sim.add_shield_bonus(A1_KEY, -1, 0.0);
            }
        });
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let halt = if n == 4 { 0.0 } else { 0.02 };
        let strike = if n == 1 || n == 4 { StrikeType::Slash } else { StrikeType::Spear };
        let mut ai = melee_hit(c, n, strike, t::ATTACK[n][sim.chars[c].talent_attack() as usize], halt);
        ai.can_be_defense_halted = n != 4;
        ai.flat_dmg = a4(sim, c, 0.0139);
        let ap = match n {
            0 => sim.combat.box_on_target(PLAYER, Some(pt(0.0, 0.0)), 1.5, 3.8),
            1 => sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, 0.8)), 2.0, 180.0),
            2 => sim.combat.box_on_target(PLAYER, Some(pt(0.0, 0.5)), 1.0, 1.5),
            3 => sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 1.8)), 1.7),
            4 => sim.combat.box_on_target(PLAYER, Some(pt(0.0, -1.0)), 1.0, 4.0),
            _ => sim.combat.box_on_target(PLAYER, Some(pt(0.0, 0.2)), 1.0, 4.0),
        };
        for &hitmark in ATTACK_HITMARKS[n] {
            sim.queue_attack(ai.clone(), ap.clone(), hitmark, hitmark, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_CANCEL[n]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Charge", tag::EXTRA, Element::Physical, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_EXTRA_ATTACK;
        ai.icd_group = icd::GROUP_POLE_EXTRA_ATTACK;
        ai.strike_type = StrikeType::Spear;
        ai.flat_dmg = a4(sim, c, 0.0139);
        ai.hitlag_halt_frames = 0.06 * 60.0;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        ai.is_deployable = true;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.8);
        sim.queue_attack(ai, ap, 4, 4, vec![]);
        use Action::*;
        Ok(abil_info(table(47, &[(Skill, 33), (Burst, 33), (Dash, 4), (Jump, 4), (Swap, 31)]), 4, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let get = |k: &str| p.get(k).copied().unwrap_or(0);
        let no_stele = get("hold_nostele") > 0;
        let dur = if no_stele { 1 } else { p.get("duration").copied().unwrap_or(STELE_LIFE).clamp(1, STELE_LIFE) } as i32;
        let stele = |sim: &mut Sim, &(c, dur): &(usize, i32)| add_stele(sim, c, dur);
        use Action::*;
        if get("hold") <= 0 && !no_stele {
            sim.add_task((c, dur), stele, 24);
            sim.set_cd_with_delay(c, Skill, 240, 22);
            return Ok(abil_info(table(38, &[(Attack, 37), (Dash, 23), (Jump, 23), (Swap, 37)]), 23, AnimState::Skill));
        }
        let mut ai = hit(c, "Stone Stele (Hold)", tag::ELEMENTAL_ART, Element::Geo, t::SKILL_HOLD[sim.chars[c].talent_skill() as usize]);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 142.9;
        ai.flat_dmg = a4(sim, c, 0.019);
        let ap = sim.combat.circle_on_target(PLAYER, None, 10.0);
        sim.queue_attack(ai, ap, 0, 48, vec![]);
        if sim.count_constructs(ConstructTyp::Zhongli) < max_steles(sim, c) {
            sim.add_task((c, dur), stele, 48);
        }
        sim.add_task(c, |sim, &c| add_jade_shield(sim, c), 48);
        sim.set_cd_with_delay(c, Skill, 720, 47);
        Ok(abil_info(table(96, &[(Dash, 55), (Jump, 55)]), 55, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Planet Befall", tag::ELEMENTAL_BURST, Element::Geo, t::BURST[sim.chars[c].talent_burst() as usize]);
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 500.0;
        ai.durability = 100.0;
        ai.flat_dmg = a4(sim, c, 0.33);
        let r = if sim.chars[c].cons >= 4 { 9.0 } else { 7.5 };
        let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 5.0)), r);
        sim.queue_attack(ai, ap, 101, 101, vec![]);
        if sim.chars[c].cons >= 2 {
            add_jade_shield(sim, c);
        }
        sim.set_cd(c, Action::Burst, 720);
        sim.consume_energy(c, 7);
        use Action::*;
        Ok(abil_info(table(139, &[(Dash, 123), (Jump, 123), (Swap, 138)]), 123, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 9 } else { 0 }
    }
}
