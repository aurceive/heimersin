//! Sethos (electro, bow): a long aimed shot goes through the enemies, and his energy makes the wait for it shorter.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, abil_info_offset, attack_info, hit, normal_cancel, one_stat, pt, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackInfo, AttackPattern, CbFn, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, sethos as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Sethos;

#[derive(Clone, Default)]
struct State {
    /// The skill that has already given its energy.
    refunded: i32,
    /// A4: shots made since it became ready.
    a4: i32,
    /// C4: the enemies hit by this attack.
    c4_src: i32,
    c4_hits: i32,
    /// A4 and C6: the last shot that counted.
    a4_paid: i32,
}

crate::canon_struct!(State { a4, c4_hits } time { refunded, c4_src, a4_paid });

const BURST_KEY: &str = "sethos-burst";
const PIERCE: &str = "Shadowpiercing Shot";
const PARTICLE_ICD_KEY: &str = "sethos-particle-icd";
const A4_KEY: &str = "sethos-a4";
const A4_ICD_KEY: &str = "sethos-a4-icd";
const C2_KEYS: [&str; 3] = ["sethos-c2-consuming", "sethos-c2-regaining", "sethos-c2-burst"];
const C6_ICD_KEY: &str = "sethos-c6-icd";
const SKILL_ENERGY: f64 = 12.0;

const ATTACK_HITMARKS: [&[i32]; 3] = [&[10], &[12, 15], &[39]];
const AIM_HITMARKS: [i32; 3] = [16, 74, 368];

fn attack_frames() -> [Frames; 3] {
    use Action::*;
    [
        set(set(normal_cancel(10, 19), Attack, 17), Aim, 15),
        set(set(normal_cancel(15, 35), Attack, 32), Aim, 28),
        set(normal_cancel(39, 69), Attack, 63),
    ]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 3;
    ch.burst_con = 5;
    ch.normal_con = 3;
    ch.body = super::body("sethos");
    ch.state = Box::new(State { refunded: -1, c4_src: -1, a4_paid: -1, ..State::default() });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn c2(sim: &mut Sim, c: usize, key: &str) {
    if sim.chars[c].cons >= 2 {
        sim.add_status(c, key, 600, true);
    }
}

/// The line of a shot that goes through every enemy: from him 15 m past the first.
fn line(sim: &Sim) -> AttackPattern {
    let primary = sim.primary();
    let dist = sim.combat.player.pos().sub(sim.combat.pos_of(primary)).mag2().sqrt();
    sim.combat.box_hit(PLAYER, primary, Some(pt(0.0, -dist)), 0.1, 15.0)
}

/// C4: an attack that hits two enemies gives mastery to the party.
fn c4(sim: &Sim, c: usize) -> Option<CbFn> {
    if sim.chars[c].cons < 4 {
        return None;
    }
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy {
            return;
        }
        let src = a.atk.source_frame;
        let s = st_of(sim, c);
        if s.c4_src != src {
            (s.c4_src, s.c4_hits) = (src, 0);
        }
        s.c4_hits = (s.c4_hits + 1).min(3);
        if s.c4_hits == 2 {
            for i in 0..sim.chars.len() {
                sim.add_mod(i, Mod::stat_const("sethos-c4", 600, Some(st::EM), one_stat(st::EM, 80.0)).hitlag());
            }
        }
    })
}

/// A4 is ready: the next piercing shots, four within five seconds, take more of his mastery.
fn a4_ready(sim: &mut Sim, &c: &usize) {
    sim.add_status(c, A4_KEY, -1, true);
    st_of(sim, c).a4 = 0;
}

/// A piercing shot has hit: A4 counts it, and C6 gives back the energy it took.
fn pierced(sim: &mut Sim, a: &AttackCb<'_>, &(c, energy): &(usize, f64)) {
    let src = a.atk.source_frame;
    if a.target.kind() != TargetKind::Enemy || std::mem::replace(&mut st_of(sim, c).a4_paid, src) == src {
        return;
    }
    if sim.chars[c].ascension >= 4 && sim.status_active(c, A4_KEY) {
        if st_of(sim, c).a4 == 0 {
            sim.add_status(c, A4_KEY, 300, true);
            if !sim.status_active(c, A4_ICD_KEY) {
                sim.add_status(c, A4_ICD_KEY, 900, true);
                sim.queue_char_task(c, c, a4_ready, 900);
            }
        }
        st_of(sim, c).a4 += 1;
        if st_of(sim, c).a4 >= 4 {
            sim.delete_mod(c, A4_KEY);
        }
    }
    if sim.chars[c].cons >= 6 && sim.chars[c].ascension >= 1 && !sim.status_active(c, C6_ICD_KEY) {
        sim.add_status(c, C6_ICD_KEY, 900, true);
        sim.add_energy(c, "sethos-c6", energy);
    }
}

/// A1: the shot takes its energy, half of it when it does not pierce.
fn consume(sim: &mut Sim, c: usize, energy: f64) {
    if sim.chars[c].ascension >= 1 {
        sim.add_energy(c, "sethos-a1", -energy);
        c2(sim, c, C2_KEYS[0]);
    }
}

fn aimed_hit(c: usize, abil: &str, ele: Element, mult: f64, weak: bool) -> AttackInfo {
    let mut ai = hit(c, abil, tag::EXTRA, ele, mult);
    ai.hit_weak_point = weak;
    ai.hitlag_factor = 0.01;
    ai.hitlag_on_headshot_only = true;
    ai.is_deployable = true;
    ai
}

fn release(sim: &mut Sim, &(c, hold, energy, weak, travel): &(usize, usize, f64, bool, i32)) {
    let l = sim.chars[c].talent_attack() as usize;
    if hold == 2 {
        let em = sim.char_stat(c, st::EM);
        let mut ai = aimed_hit(c, PIERCE, Element::Electro, t::SHADOWPIERCE_ATK[l], weak);
        ai.hitlag_halt_frames = if weak { 7.2 } else { 0.0 };
        ai.durability = 50.0;
        ai.flat_dmg = em * t::SHADOWPIERCE_E_M[l];
        if sim.status_active(c, A4_KEY) {
            ai.flat_dmg += em * 7.0;
        }
        let ap = line(sim);
        consume(sim, c, energy);
        let c4 = c4(sim, c);
        sim.queue_attack(ai, ap, 0, travel, vec![cb((c, energy), pierced), c4]);
        return;
    }
    let mut ai = match hold {
        0 => aimed_hit(c, "Aimed Shot", Element::Physical, t::AIM[l], weak),
        _ => aimed_hit(c, "Fully-Charged Aimed Shot", Element::Electro, t::FULLAIM[l], weak),
    };
    ai.strike_type = StrikeType::Pierce;
    ai.hitlag_halt_frames = 7.2;
    let ap = sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -0.5)), 0.1, 1.0);
    sim.queue_attack(ai, ap, 0, travel, vec![]);
    if hold == 1 {
        consume(sim, c, energy * 0.5);
    }
}

fn arrow(sim: &mut Sim, &(c, n, i, travel): &(usize, usize, usize, i32)) {
    let mult = t::ATTACK[n][i][sim.chars[c].talent_attack() as usize];
    if !sim.status_active(c, BURST_KEY) {
        let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Physical, mult);
        ai.strike_type = StrikeType::Pierce;
        let ap = sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -0.5)), 0.1, 1.0);
        sim.queue_attack(ai, ap, 0, travel, vec![]);
        return;
    }
    let mut ai = hit(c, format!("Dusk Bolt {n}"), tag::EXTRA, Element::Electro, mult);
    ai.strike_type = StrikeType::Pierce;
    ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
    ai.flat_dmg = sim.char_stat(c, st::EM) * t::BURST_E_M[sim.chars[c].talent_burst() as usize];
    let (ap, c4) = (line(sim), c4(sim, c));
    sim.queue_attack(ai, ap, 0, travel, vec![c4]);
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 30, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("sethos", 2.0, Element::Electro, d);
    }
}

/// The skill gives energy when it causes a reaction with electro.
fn refund(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Hit { atk, .. } = a else { return };
    let src = atk.source_frame;
    if atk.info.actor == c && atk.info.attack_tag == tag::ELEMENTAL_ART && std::mem::replace(&mut st_of(sim, c).refunded, src) != src {
        sim.add_energy(c, "sethos-skill", SKILL_ENERGY);
        c2(sim, c, C2_KEYS[1]);
    }
}

impl Kit for Sethos {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        for ev in [
            Ev::Overload, Ev::ElectroCharged, Ev::LunarCharged, Ev::Superconduct, Ev::StellarConduct, Ev::SwirlElectro, Ev::Hyperbloom,
            Ev::Quicken, Ev::Aggravate,
        ] {
            sim.subscribe(ev, "sethos-e-refund", c, refund);
        }
        sim.subscribe(Ev::CharacterSwap, "sethos-exit", c, |sim, _, &c| sim.delete_mod(c, BURST_KEY));
        if sim.chars[c].ascension >= 4 {
            a4_ready(sim, &c);
        }
        if sim.chars[c].cons >= 1 {
            let m = Mod::attack("sethos-c1", -1, (), |_, a, _, _| {
                (a.info.attack_tag == tag::EXTRA && a.info.abil == PIERCE).then(|| one_stat(st::CR, 0.15))
            });
            sim.add_mod(c, m);
        }
        if sim.chars[c].cons >= 2 {
            let m = Mod::stat("sethos-c2", -1, Some(st::ELECTROP), c, |sim, &c| {
                let n = C2_KEYS.iter().filter(|k| sim.status_active(c, k)).count().min(2);
                (n > 0).then(|| one_stat(st::ELECTROP, 0.15 * n as f64))
            });
            sim.add_mod(c, m);
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let travel = p.get("travel").copied().unwrap_or(10) as i32;
        for (i, &h) in ATTACK_HITMARKS[n].iter().enumerate() {
            sim.queue_char_task(c, (c, n, i, travel), arrow, h);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n][ATTACK_HITMARKS[n].len() - 1]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn aimed(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if sim.status_active(c, BURST_KEY) {
            return Err("sethos: Cannot aim while in burst".into());
        }
        let hold = match p.get("hold").copied().unwrap_or(2) {
            h @ 0..=2 => h as usize,
            h => return Err(format!("invalid hold param supplied, got {h}")),
        };
        // A1: up to 20 energy makes the shot ready sooner
        let energy = if sim.chars[c].ascension >= 1 { sim.energy_up_to(c, 20.0) } else { 0.0 };
        let h = AIM_HITMARKS[hold];
        let skip = ((0.285 * energy * 60.0) as i32).min(h - AIM_HITMARKS[0]);
        let travel = p.get("travel").copied().unwrap_or(10) as i32;
        sim.queue_char_task(c, (c, hold, energy, p.get("weakspot") == Some(&1), travel), release, h - skip);
        let f = table([26, 83, 379][hold], &[(Action::Dash, h), (Action::Jump, h)]);
        Ok(abil_info_offset(f, h, -skip, AnimState::Aim))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let ai = hit(c, "Ancient Rite: Thunderous Roar of Sand", tag::ELEMENTAL_ART, Element::Electro, t::SKILL[sim.chars[c].talent_skill() as usize]);
        let ap = sim.circle_on_player(None, 4.5);
        sim.queue_attack(ai, ap, 0, 13, vec![cb(c, particles)]);
        sim.set_cd_with_delay(c, Action::Skill, 480, 10);
        use Action::*;
        let f = table(38, &[(Attack, 28), (Skill, 32), (Burst, 28), (Dash, 27), (Jump, 27), (Walk, 25), (Swap, 30)]);
        Ok(abil_info(f, 25, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.add_status(c, BURST_KEY, 480, true);
        c2(sim, c, C2_KEYS[2]);
        sim.set_cd(c, Action::Burst, 900);
        sim.consume_energy(c, 7);
        Ok(abil_info(table(50, &[]), 50, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" => 5,
            "yelan-n0" => 4,
            _ => 0,
        }
    }
}
