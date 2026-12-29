//! Illuga (geo, polearm): his skill and burst raise the crit of the party's geo damage. Under the burst a song adds
//! his mastery to the geo hits of the active character; every hit spends a quill, and constructs bring more of them.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, queue_own_hit, set, table};
use crate::num::num;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::cb;
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, illuga as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag, total_def, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Illuga;

#[derive(Clone, Default)]
struct State {
    /// Hits the song still helps.
    quills: i32,
    /// Quills constructs can still bring to this song.
    quills_to_come: i32,
    c2_quills: i32,
    c4_src: i32,
}

crate::canon_struct!(State { quills, quills_to_come, c2_quills } time { c4_src });

const BURST_KEY: &str = "haunted-night-oriole-song";
const A1_KEY: &str = "illuga-a1-crit";
const A1_EM_KEY: &str = "illuga-a1-em";
const C1_ICD_KEY: &str = "illuga-c1-icd";
const PARTICLE_ICD_KEY: &str = "illuga-particle-icd";

const QUILLS: i32 = 21;
const CONSTRUCT_QUILLS: i32 = 5;
const CONSTRUCT_REACH: f64 = 30.0;
const C2_QUILLS: i32 = 7;
const A4_GEO: [f64; 4] = [0.0, 0.07, 0.14, 0.24];
const A4_LUNAR: [f64; 4] = [0.0, 0.48, 0.96, 1.6];

/// The last hit of every attack; the third one has two.
const ATTACK_HITMARKS: [i32; 4] = [13, 16, 32, 43];

fn attack_frames() -> [Frames; 4] {
    use Action::*;
    [
        set(set(normal_cancel(13, 30), Attack, 14), Charge, 21),
        set(set(normal_cancel(16, 33), Attack, 21), Charge, 21),
        set(set(normal_cancel(32, 57), Attack, 45), Charge, 52),
        set(normal_cancel(43, 80), Attack, 66),
    ]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 4;
    ch.skill_con = 5;
    ch.burst_con = 3;
    ch.moonsign = 1;
    ch.body = super::body("illuga");
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

/// Crit rate, crit damage and mastery of his oath.
fn a1_buff(sim: &Sim, c: usize) -> (f64, f64, f64) {
    if sim.chars[c].cons >= 6 { (0.1, 0.3, 80.0) } else { (0.05, 0.1, 50.0) }
}

fn a1(sim: &mut Sim, c: usize) {
    if sim.chars[c].ascension < 1 {
        return;
    }
    let (cr, cd, em) = a1_buff(sim, c);
    let gleam = sim.moonsign_level() >= 2;
    for i in (0..sim.chars.len()).filter(|&i| i != c) {
        let crit = Mod::attack(A1_KEY, 20 * 60, (cr, cd), |_, atk, _, &(cr, cd)| {
            (atk.info.element == Element::Geo).then(|| {
                let mut m = zero_stats();
                (m[st::CR], m[st::CD]) = (num(cr), num(cd));
                m
            })
        });
        sim.add_mod(i, crit.hitlag());
        if gleam {
            sim.add_mod(i, Mod::stat_const(A1_EM_KEY, 20 * 60, None, one_stat(st::EM, em)).hitlag());
        }
    }
}

fn a4_count(sim: &Sim, c: usize) -> usize {
    if sim.chars[c].ascension < 4 {
        return 0;
    }
    sim.chars.iter().filter(|x| matches!(x.element, Element::Geo | Element::Hydro)).count().min(3)
}

fn skill_hit(sim: &mut Sim, c: usize, hold: bool) {
    let lvl = sim.chars[c].talent_skill() as usize;
    let (name, em, def, poise, len) = if hold {
        ("Dawnbearing Songbird (Hold)", t::SKILL_HOLD_E_M[lvl], t::SKILL_HOLD_DEF[lvl], 100.0, 35.0)
    } else {
        ("Dawnbearing Songbird (Tap)", t::SKILL_TAP_E_M[lvl], t::SKILL_TAP_DEF[lvl], 75.0, 12.0)
    };
    let mut ai = hit(c, name, tag::ELEMENTAL_ART, Element::Geo, 0.0);
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = poise;
    let snap = sim.snapshot(c, &mut ai);
    ai.flat_dmg = em * snap.stats[st::EM] + def * total_def(&snap.stats);
    let particle = cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 30, true);
        let n = if sim.roll("illuga-particle", 0.5) { 5.0 } else { 4.0 };
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("illuga", n, Element::Geo, d);
    });
    let ap = sim.combat.box_on_target(sim.primary(), Some(pt(0.0, -0.3)), 2.0, len);
    sim.queue_attack_with_snap(ai, snap, ap, 0, vec![particle]);
}

fn sing(sim: &mut Sim, c: usize) {
    let lvl = sim.chars[c].talent_burst() as usize;
    let mut ai = hit(c, "Shadowless Reflection", tag::ELEMENTAL_BURST, Element::Geo, 0.0);
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = 150.0;
    let snap = sim.snapshot(c, &mut ai);
    ai.flat_dmg = t::BURST_E_M[lvl] * snap.stats[st::EM] + t::BURST_DEF[lvl] * total_def(&snap.stats);
    sim.add_status(c, BURST_KEY, 20 * 60, true);
    let me = sim.combat.player.pos();
    let near = sim.constructs.iter().filter(|x| x.pos.dist(me) <= CONSTRUCT_REACH).count().min(3) as i32;
    let src = sim.f;
    let s = st_of(sim, c);
    s.c2_quills = 0;
    s.quills = QUILLS + CONSTRUCT_QUILLS * near;
    s.quills_to_come = CONSTRUCT_QUILLS * (3 - near);
    let ap = sim.combat.circle_on_target(PLAYER, None, 6.5);
    sim.queue_attack_with_snap(ai, snap, ap, 0, vec![]);
    if sim.chars[c].cons >= 4 {
        st_of(sim, c).c4_src = src;
        c4(sim, c, src);
    }
}

/// C4: more defense for the active character while the song lasts.
fn c4(sim: &mut Sim, c: usize, src: i32) {
    if st_of(sim, c).c4_src != src || !sim.status_active(c, BURST_KEY) {
        return;
    }
    sim.add_mod(sim.player.active, Mod::stat_const("illuga-c4", 66, None, one_stat(st::DEF, 200.0)).hitlag());
    sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| c4(sim, c, src), 60);
}

/// C2: every seventh quill brings his bird back.
fn c2(sim: &mut Sim, c: usize) {
    let s = st_of(sim, c);
    s.c2_quills += 1;
    if s.c2_quills < C2_QUILLS {
        return;
    }
    s.c2_quills = 0;
    let mut ai = hit(c, "Aedon C2 Hit", tag::ELEMENTAL_BURST, Element::Geo, 0.0);
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = 75.0;
    ai.flat_dmg = 4.0 * sim.char_stat(c, st::EM) + 2.0 * sim.char_total_def(c, false);
    let ap = sim.combat.single_target(sim.combat.key_of(sim.combat.primary_target()));
    sim.queue_attack(ai, ap, 50, 50, vec![]);
}

fn song(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Hit { atk, .. } = a else { return };
    if atk.info.element != Element::Geo || atk.info.actor != sim.player.active || !sim.status_active(c, BURST_KEY) || st_of(sim, c).quills <= 0 {
        return;
    }
    let (lvl, characters) = (sim.chars[c].talent_burst() as usize, a4_count(sim, c));
    let k = match atk.info.attack_tag {
        tag::ELEMENTAL_BURST | tag::ELEMENTAL_ART | tag::ELEMENTAL_ART_HOLD | tag::NORMAL | tag::EXTRA | tag::PLUNGE => t::BURST_BUFF_GEO[lvl] + A4_GEO[characters],
        tag::DIRECT_LUNAR_CRYSTALLIZE => t::BURST_BUFF_LCR[lvl] + A4_LUNAR[characters],
        _ => return,
    };
    atk.info.flat_dmg += k * sim.char_stat(c, st::EM);
    st_of(sim, c).quills -= 1;
    if sim.chars[c].cons >= 2 {
        c2(sim, c);
    }
    if st_of(sim, c).quills <= 0 {
        sim.delete_mod(c, BURST_KEY);
    }
}

impl Kit for Illuga {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::EnemyHit, "illuga-burst-song", c, song);
        sim.subscribe(Ev::ConstructSpawned, "illuga-burst-gain-quills-on-construct", c, |sim, _, &c| {
            let me = sim.combat.player.pos();
            let near = sim.constructs.last().is_some_and(|x| x.pos.dist(me) <= CONSTRUCT_REACH);
            if near && st_of(sim, c).quills_to_come > 0 && sim.status_active(c, BURST_KEY) {
                let s = st_of(sim, c);
                s.quills_to_come -= CONSTRUCT_QUILLS;
                s.quills += CONSTRUCT_QUILLS;
            }
        });
        if sim.chars[c].ascension >= 1 {
            // gcsim gives it from the start of the fight; here, as the talent says, only while the oath lasts
            sim.subscribe(Ev::SpecialReactionAttack, "illuga-a1-lunarcrystallize", c, |sim, a, &c| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.attack_tag == tag::REACTION_LUNAR_CRYSTALLIZE && sim.status_active(atk.info.actor, A1_KEY) {
                    let (cr, cd, _) = a1_buff(sim, c);
                    atk.snapshot.stats[st::CR] += cr;
                    atk.snapshot.stats[st::CD] += cd;
                }
            });
        }
        if sim.chars[c].cons >= 1 {
            // gcsim forgets crystallize with pyro
            for ev in [Ev::CrystallizeCryo, Ev::CrystallizeElectro, Ev::CrystallizeHydro, Ev::CrystallizePyro, Ev::LunarCrystallize] {
                sim.subscribe(ev, "illuga-c1", c, |sim, a, &c| {
                    let Args::Hit { atk, .. } = a else { return };
                    if atk.info.actor == c && sim.player.active == c && !sim.status_active(c, C1_ICD_KEY) {
                        sim.add_status(c, C1_ICD_KEY, 15 * 60, true);
                        sim.add_energy(c, "illuga-c1-energy", 12.0);
                    }
                });
            }
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let lvl = sim.chars[c].talent_attack() as usize;
        for (i, mult) in t::ATTACK[n].iter().enumerate() {
            let halt = [0.03, 0.03, 0.06, 0.09][n];
            let mut ai = melee_hit(c, n, StrikeType::Slash, mult[lvl], if i == 0 { halt } else { 0.0 });
            ai.can_be_defense_halted = i == 0;
            let ap = match (n, i) {
                (0, _) => sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.5)), 1.5),
                (1, _) => sim.combat.box_on_target(PLAYER, Some(pt(0.0, 0.0)), 1.5, 3.8),
                (2, 0) => sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.3)), 1.7),
                (2, _) => sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.4)), 1.5),
                _ => sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.6)), 2.0),
            };
            let at = if (n, i) == (2, 0) { 20 } else { ATTACK_HITMARKS[n] };
            queue_own_hit(sim, c, ai, ap, at, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        const HIT: i32 = 23;
        let mut ai = hit(c, "Charge", tag::EXTRA, Element::Physical, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        ai.icd_group = icd::GROUP_POLE_EXTRA_ATTACK;
        ai.strike_type = StrikeType::Spear;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.8);
        sim.queue_attack(ai, ap, HIT, HIT, vec![]);
        use Action::*;
        let f = table(66, &[(Attack, 63), (Skill, 64), (Burst, 64), (Dash, HIT), (Jump, HIT), (Swap, 61)]);
        Ok(abil_info(f, HIT, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        let (f, oath) = if p.get("hold").copied().unwrap_or(0) == 1 {
            sim.add_task(c, |sim, &c| skill_hit(sim, c, true), 36);
            (table(58, &[(Attack, 50), (Burst, 50), (Dash, 50), (Jump, 49), (Swap, 49)]), 33)
        } else {
            sim.queue_char_task(c, c, |sim, &c| skill_hit(sim, c, false), 27);
            (table(47, &[(Attack, 38), (Burst, 38), (Dash, 37), (Jump, 39), (Swap, 36)]), 24)
        };
        sim.add_task(c, |sim, &c| a1(sim, c), oath);
        sim.set_cd_with_delay(c, Skill, 15 * 60, oath);
        Ok(abil_info(f, f[Swap as usize], AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.add_task(c, |sim, &c| sing(sim, c), 48);
        a1(sim, c);
        sim.set_cd(c, Action::Burst, 15 * 60);
        sim.consume_energy(c, 6);
        use Action::*;
        let f = table(65, &[(Dash, 64), (Jump, 64), (Walk, 64), (Swap, 62)]);
        Ok(abil_info(f, 62, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 11 } else { 0 }
    }
}
