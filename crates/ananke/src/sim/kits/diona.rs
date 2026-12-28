//! Diona (cryo, bow): her paws bring a shield, her field heals the hero in it and gives them mastery. After the
//! revelation the paws also fly out when the team swirls cryo or superconducts.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, normal_cancel, one_stat, pt, table};
use crate::num::{Num, num};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackInfo, AttackPattern, Pos, Snapshot, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::{Kind, Mod, amount_fn};
use crate::sim::react::{POLESTAR_FIELD_KEY, STELLAR_SWIRL_KEY};
use crate::sim::shield::{Shield, ShieldType};
use crate::sim::tables::{diona as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Diona;

#[derive(Clone, Default)]
struct State {
    revelation: bool,
    /// The paws of the last skill that have yet to bring a piece of the shield and a particle.
    shields: [bool; 5],
    particles: [bool; 5],
    /// How long a paw flies.
    travel: i32,
    field: Option<AttackPattern>,
}

crate::canon_struct!(State { revelation, shields, particles, travel, field });

const FIELD_KEY: &str = "diona-q";
const REVELATION_KEY: &str = "diona-revelation-skill";
const REVELATION_ICD_KEY: &str = "diona-revelation-icd";
const A1_KEY: &str = "diona-a1";
const C6_DUR: i32 = 120;
const BURST_START: i32 = 58;

const ATTACK_HITMARKS: [i32; 5] = [19, 11, 21, 10, 38];

fn attack_frames() -> [Frames; 5] {
    [normal_cancel(19, 30), normal_cancel(11, 21), normal_cancel(21, 44), normal_cancel(10, 21), normal_cancel(38, 73)]
}

pub fn new(sim: &mut Sim, c: usize, p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 80.0;
    ch.normal_hit_num = 5;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("diona");
    ch.state = Box::new(State { revelation: p.get("revelation").copied().unwrap_or(1) > 0, ..State::default() });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn travel(p: &Params) -> i32 {
    p.get("travel").copied().unwrap_or(10) as i32
}

fn in_field(sim: &Sim, c: usize) -> bool {
    sim.kit_state_ref::<State>(c).field.as_ref().is_some_and(|a| sim.combat.player.will_land(a))
}

// --- the paws ---

fn paw(sim: &Sim, c: usize, abil: &str) -> (AttackInfo, AttackPattern) {
    let mut ai = hit(c, abil, tag::ELEMENTAL_ART, Element::Cryo, t::PAW[sim.chars[c].talent_skill() as usize]);
    ai.icd_tag = icd::TAG_ELEMENTAL_ART;
    ai.strike_type = StrikeType::Pierce;
    (ai, sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.5))
}

/// The first paw brings the shield and the others make it longer.
fn shield(sim: &mut Sim, _: &AttackCb<'_>, &(c, i, hp, At(src)): &(usize, usize, Num, At)) {
    if !std::mem::take(&mut st_of(sim, c).shields[i]) {
        return;
    }
    let (f, dur) = (sim.f, (t::PAW_DUR[sim.chars[c].talent_skill() as usize] * 60.0) as i32);
    let mut s = match sim.shields.list.iter().find(|s| s.typ == ShieldType::DionaSkill) {
        // the first paw of another skill renews the shield and counts twice, as in gcsim
        Some(old) if old.src != src => Shield { hp, src, expires: old.expires + 2 * dur, ..old.clone() },
        Some(old) => Shield { expires: old.expires + dur, ..old.clone() },
        None => Shield { owner: c, target: -1, typ: ShieldType::DionaSkill, name: "Icy Paws (Shield)", src, ele: Element::Cryo, hp, em_bonus: num(0.0), expires: f + dur },
    };
    s.expires = s.expires.min(f + 5 * dur);
    if sim.chars[c].ascension >= 1 {
        let all = &mut sim.player.stam_mods;
        all.retain(|m| m.0 != A1_KEY);
        all.push((A1_KEY.into(), s.expires, -0.1));
    }
    sim.add_shield(s);
}

fn particle(sim: &mut Sim, a: &AttackCb<'_>, &(c, i): &(usize, usize)) {
    if a.target.kind() == TargetKind::Enemy && std::mem::take(&mut st_of(sim, c).particles[i]) && sim.roll("diona-particles", 0.8) {
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("diona", 1.0, Element::Cryo, d);
    }
}

/// Reactions with cryo call three paws that bring neither a shield nor particles.
fn on_cryo(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    if !matches!(a, Args::Hit { target: TargetRef::Enemy(_), .. }) || !sim.status_active(c, REVELATION_KEY) || sim.status_active(c, REVELATION_ICD_KEY) {
        return;
    }
    sim.add_status(c, REVELATION_ICD_KEY, 210, true);
    let (ai, ap) = paw(sim, c, "Icy Paw (Revelation)");
    let travel = st_of(sim, c).travel;
    for i in 0..3 {
        sim.queue_attack(ai.clone(), ap.clone(), 0, travel + i, vec![]);
    }
}

// --- the field ---

fn field_tick(sim: &mut Sim, (c, ai, snap, ap, heal): &(usize, AttackInfo, Snapshot, AttackPattern, Num)) {
    sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap.clone(), 0, vec![]);
    if in_field(sim, *c) {
        sim.heal_with(*c, sim.player.active, *heal, snap.stats[st::HEAL]);
    }
}

/// C6: mastery for a healthy hero in the field and better healing for a hurt one; in Radiance also stronger reactions.
fn c6_tick(sim: &mut Sim, &c: &usize) {
    if !in_field(sim, c) {
        return;
    }
    let active = sim.player.active;
    let gift = if sim.chars[active].hp_ratio > 0.5 {
        Mod::stat_const("diona-c6", C6_DUR, Some(st::EM), one_stat(st::EM, 200.0))
    } else {
        Mod::new("diona-c6-healbonus", C6_DUR, Kind::HealBonus(amount_fn((), |_, _| num(0.3))))
    };
    sim.add_mod(active, gift.hitlag());
    if !st_of(sim, c).revelation {
        return;
    }
    let radiance = if sim.status_active(c, POLESTAR_FIELD_KEY) {
        Mod::react("diona-revelation-c6-ssc", C6_DUR, (), |_, ai, _| num(if matches!(ai.attack_tag, tag::DIRECT_STELLAR_CONDUCT | tag::SUPERCONDUCT) { 0.4 } else { 0.0 }))
    } else if sim.status_active(c, STELLAR_SWIRL_KEY) {
        Mod::react("diona-revelation-c6-ssw", C6_DUR, (), |_, ai, _| {
            num(if matches!(ai.attack_tag, tag::DIRECT_STELLAR_SWIRL | tag::REACTION_STELLAR_SWIRL | tag::SWIRL_CRYO) { 0.4 } else { 0.0 })
        })
    } else {
        return;
    };
    sim.add_mod(active, radiance.hitlag());
}

impl Kit for Diona {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        let revelation = st_of(sim, c).revelation;
        if revelation {
            for ev in [Ev::StellarSwirl, Ev::SwirlCryo, Ev::Superconduct, Ev::StellarConduct] {
                sim.subscribe(ev, "diona-revelation", c, on_cryo);
            }
        }
        if sim.chars[c].ascension >= 1 {
            sim.subscribe(Ev::ShieldBreak, A1_KEY, (), |sim, a, _| {
                if matches!(a, Args::Shield(s) if s.typ == ShieldType::DionaSkill) {
                    sim.player.stam_mods.retain(|m| m.0 != A1_KEY);
                }
            });
        }
        if sim.chars[c].cons >= 2 {
            sim.add_mod(c, Mod::attack("diona-c2", -1, (), |_, a, _, _| (a.info.attack_tag == tag::ELEMENTAL_ART).then(|| one_stat(st::DMGP, 0.15))));
        }
        if sim.chars[c].cons >= 6 && revelation {
            sim.add_mod(c, Mod::stat_const("diona-c6-revelation", -1, Some(st::HPP), one_stat(st::HPP, 0.25)));
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let h = ATTACK_HITMARKS[n];
        let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Physical, t::AUTO[n][sim.chars[c].talent_attack() as usize]);
        ai.strike_type = StrikeType::Pierce;
        let ap = sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -0.5)), 0.1, 1.0);
        sim.queue_attack(ai, ap, h, h + travel(p), vec![]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn aimed(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_attack() as usize;
        // C4: twice as fast in her field
        let quick = sim.chars[c].cons >= 4 && sim.status_active(c, FIELD_KEY) && in_field(sim, c);
        let (abil, ele, mult, h, len) = match p.get("hold").copied().unwrap_or(1) {
            0 => ("Aimed Shot", Element::Physical, t::AIM[lvl], 15, 23),
            1 if quick => ("Fully-Charged Aimed Shot (C4)", Element::Cryo, t::FULLAIM[lvl], 50, 58),
            1 => ("Fully-Charged Aimed Shot", Element::Cryo, t::FULLAIM[lvl], 86, 94),
            h => return Err(format!("invalid hold param supplied, got {h}")),
        };
        let mut ai = hit(c, abil, tag::EXTRA, ele, mult);
        ai.icd_tag = icd::TAG_EXTRA_ATTACK;
        ai.strike_type = StrikeType::Pierce;
        ai.hit_weak_point = p.get("weakspot") == Some(&1);
        ai.hitlag_halt_frames = 7.2;
        ai.hitlag_factor = 0.01;
        ai.hitlag_on_headshot_only = true;
        ai.is_deployable = true;
        let ap = sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -0.5)), 0.1, 1.0);
        sim.queue_attack(ai, ap, h, h + travel(p), vec![]);
        Ok(abil_info(table(len, &[(Action::Dash, h), (Action::Jump, h)]), h, AnimState::Aim))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let hold = p.get("hold") == Some(&1);
        let (release, paws, bonus, cd) = if hold { (29, 5, 1.75, 900) } else { (5, 2, 1.0, 360) };
        let l = sim.chars[c].talent_skill() as usize;
        let c2 = if sim.chars[c].cons >= 2 { 1.15 } else { 1.0 };
        let hp = (sim.char_max_hp(c) * t::PAW_SHIELD_PER[l] + t::PAW_SHIELD_FLAT[l]) * bonus * c2;
        let (src, travel) = (sim.f, travel(p));
        let s = st_of(sim, c);
        (s.travel, s.shields, s.particles) = (travel, [true; 5], [true; 5]);
        let (ai, ap) = paw(sim, c, "Icy Paw");
        for i in 0..paws {
            let at = travel + release - 5 + i as i32;
            sim.queue_attack(ai.clone(), ap.clone(), 0, at, vec![cb((c, i, hp, At(src)), shield), cb((c, i), particle)]);
        }
        let released = |sim: &mut Sim, &(c, cd): &(usize, i32)| {
            sim.set_cd(c, Action::Skill, cd);
            if st_of(sim, c).revelation {
                sim.add_status(c, REVELATION_KEY, 1200, true);
            }
        };
        sim.queue_char_task(c, (c, cd), released, release);
        use Action::*;
        Ok(if hold {
            abil_info(table(49, &[(Attack, 36), (Burst, 37), (Dash, 31), (Jump, 31), (Swap, 29)]), 29, AnimState::Skill)
        } else {
            abil_info(table(34, &[(Attack, 33), (Burst, 33), (Dash, 11), (Jump, 11), (Swap, 16)]), 11, AnimState::Skill)
        })
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let l = sim.chars[c].talent_burst() as usize;
        let mut ai = hit(c, "Signature Mix (Initial)", tag::ELEMENTAL_BURST, Element::Cryo, t::BURST[l]);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 3.0);
        sim.queue_attack(ai.clone(), ap, 0, BURST_START, vec![]);
        ai.abil = "Signature Mix (Tick)".into();
        ai.mult = num(t::BURST_DOT[l]);
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 6.5);
        let snap = sim.snapshot(c, &mut ai);
        let heal = sim.char_max_hp(c) * t::BURST_HEAL_PER[l] + t::BURST_HEAL_FLAT[l];
        let field = sim.combat.circle_on_target(Pos::Point(ap.shape.pos()), None, 7.0);
        st_of(sim, c).field = Some(field);
        sim.add_status(c, FIELD_KEY, 750 + BURST_START, false);
        for i in 1..=6 {
            sim.add_task((c, ai.clone(), snap.clone(), ap.clone(), heal), field_tick, BURST_START + 120 * i);
        }
        if sim.chars[c].cons >= 6 {
            for i in (30..=750).step_by(30) {
                sim.add_task(c, c6_tick, BURST_START + i);
            }
        }
        if sim.chars[c].cons >= 1 {
            sim.add_task(c, |sim, &c| sim.add_energy(c, "diona-c1", 15.0), BURST_START + 750);
        }
        sim.set_cd_with_delay(c, Action::Burst, 1200, 41);
        sim.consume_energy(c, 43);
        use Action::*;
        Ok(abil_info(table(64, &[(Dash, 43), (Jump, 44), (Swap, 41)]), 41, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 9 } else { 0 }
    }
}
