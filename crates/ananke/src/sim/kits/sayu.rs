//! Sayu (anemo, claymore): she rolls as a wheel and kicks at the end; the daruma of her burst hits the enemies or heals
//! the active character. Charged and plunging attacks are not here, as in gcsim.

use std::collections::BTreeMap;

use super::{abil_info, abil_info_offset, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, queue_own_hit, table};
use crate::num::{Num, num};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackEvent, AttackPattern, Pos, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, sayu as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag, total_atk};
use crate::sim::{Sim, SimResult};

pub struct Sayu;

#[derive(Clone, Default)]
struct State {
    /// The element the wheel has taken in, and until when it counts.
    taken: Option<Element>,
    until: i32,
    /// C2: how many times the roll has made the kick stronger.
    c2: i32,
}

crate::canon_struct!(State { taken, c2 } time {} until { until });

const KICK_ICD_KEY: &str = "sayu-kick-particle-icd";
const ROLL_ICD_KEY: &str = "sayu-roll-particle-icd";
const A1_ICD_KEY: &str = "sayu-a1-icd";
const SWIRLS: [Ev; 5] = [Ev::SwirlCryo, Ev::StellarSwirl, Ev::SwirlElectro, Ev::SwirlHydro, Ev::SwirlPyro];

const ATTACK_HITMARKS: [&[i32]; 4] = [&[23], &[29], &[14, 26], &[35]];

fn attack_frames() -> [Frames; 4] {
    [normal_cancel(23, 36), normal_cancel(29, 48), normal_cancel(26, 52), normal_cancel(35, 71)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 80.0;
    ch.normal_hit_num = 4;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("sayu");
    ch.state = Box::new(State { until: -1, ..State::default() });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

/// A1: her swirl on the field heals the party; C4: and gives her energy.
fn a1(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let hers = matches!(a, Args::Hit { target: TargetRef::Enemy(_), atk } if atk.info.actor == c);
    if !hers || sim.player.active != c || sim.status_active(c, A1_ICD_KEY) {
        return;
    }
    sim.add_status(c, A1_ICD_KEY, 120, true);
    if sim.chars[c].cons >= 4 {
        sim.add_energy(c, "sayu-c4", 1.2);
    }
    let amount = sim.char_stat(c, st::EM) * 1.2 + 300.0;
    sim.heal_all(c, amount);
}

// --- the wheel ---

/// Particles: two for a kick and one for a roll, each with a pause of its own.
fn particles(sim: &mut Sim, a: &AttackCb<'_>, &(c, kick): &(usize, bool)) {
    let (key, dur, n) = if kick { (KICK_ICD_KEY, 30, 2.0) } else { (ROLL_ICD_KEY, 180, 1.0) };
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, key) {
        sim.add_status(c, key, dur, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle(if kick { "sayu-kick" } else { "sayu-roll" }, n, Element::Anemo, d);
    }
}

/// The hits of the wheel and the kick carry the element that it has taken in.
fn mixed(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Hit { target: TargetRef::Enemy(e), atk } = a else { return };
    let kick = match atk.info.attack_tag {
        tag::ELEMENTAL_ART => true,
        tag::ELEMENTAL_ART_HOLD => false,
        _ => return,
    };
    let (now, s) = (sim.f, st_of(sim, c));
    let Some(ele) = s.taken.filter(|_| now <= s.until) else { return };
    if atk.info.actor != c || atk.info.element != Element::Anemo {
        return;
    }
    let l = sim.chars[c].talent_skill() as usize;
    let mut ai = if kick {
        hit(c, "Fuufuu Whirlwind Elemental (Elemental Kick Hold)", tag::ELEMENTAL_ART, ele, t::SKILL_ABSORB_END[l])
    } else {
        hit(c, "Fuufuu Windwheel Elemental (Elemental DoT Hold)", tag::ELEMENTAL_ART_HOLD, ele, t::SKILL_ABSORB[l])
    };
    if !kick {
        ai.icd_tag = match ele {
            Element::Pyro => icd::TAG_ELEMENTAL_ART_PYRO,
            Element::Hydro => icd::TAG_ELEMENTAL_ART_HYDRO,
            Element::Electro => icd::TAG_ELEMENTAL_ART_ELECTRO,
            _ => icd::TAG_ELEMENTAL_ART_CRYO,
        };
    }
    let ap = sim.combat.single_target(sim.combat.enemies[*e].base.key);
    sim.queue_attack(ai, ap, 1, 1, vec![]);
}

fn take_in(sim: &mut Sim, (c, area, left): &(usize, AttackPattern, i32)) {
    if *left == 0 {
        return;
    }
    let found = sim.absorb_check(area);
    st_of(sim, *c).taken = found;
    if found.is_none() {
        sim.add_task((*c, area.clone(), left - 1), take_in, 12);
    }
}

fn kick(sim: &mut Sim, c: usize, abil: &'static str, mult: f64, r: f64, at: i32) {
    let mut ai = hit(c, abil, tag::ELEMENTAL_ART, Element::Anemo, mult);
    ai.hitlag_halt_frames = 0.02 * 60.0;
    ai.hitlag_factor = 0.05;
    let ap = sim.circle_on_player(Some(pt(0.0, 0.5)), r);
    sim.queue_attack(ai, ap, 0, at, vec![cb((c, true), particles)]);
}

/// The wheel rolls: a hit every half a second and the kick at `kick_at`.
fn roll(sim: &mut Sim, c: usize, hits: i32, looks: i32, kick_at: i32) {
    let l = sim.chars[c].talent_skill() as usize;
    let until = sim.f + kick_at;
    *st_of(sim, c) = State { taken: None, until, c2: 0 };
    let near = sim.circle_on_player(None, 1.2);
    let mut ai = hit(c, "Fuufuu Windwheel (DoT Hold)", tag::ELEMENTAL_ART_HOLD, Element::Anemo, t::SKILL_PRESS[l]);
    ai.icd_tag = icd::TAG_ELEMENTAL_ART_ANEMO;
    ai.hitlag_halt_frames = 0.01 * 60.0;
    ai.hitlag_factor = 0.05;
    ai.is_deployable = true;
    let snapshot = sim.snapshot(c, &mut ai);
    let ae = AttackEvent {
        info: ai,
        pattern: near.clone(),
        snapshot,
        source_frame: sim.f,
        callbacks: cb((c, false), particles).into_iter().collect(),
        reacted: false,
    };
    sim.add_task((c, near, looks), take_in, 30);
    for i in 0..hits {
        let roll = |sim: &mut Sim, (c, ae): &(usize, AttackEvent)| {
            let mut ae = ae.clone();
            ae.pattern = sim.circle_on_player(None, 3.0);
            sim.queue_attack_event(ae, 0);
            let s = st_of(sim, *c);
            s.c2 = (s.c2 + 1).min(20);
        };
        sim.add_task((c, ae.clone()), roll, 18 + 30 * i);
    }
    kick(sim, c, "Fuufuu Whirlwind (Kick Hold)", t::SKILL_HOLD_END[l], 3.0, kick_at);
}

// --- the daruma ---

fn daruma(sim: &mut Sim, (c, ae, area, amount, bonus): &(usize, AttackEvent, AttackPattern, Num, Num)) {
    let c = *c;
    let (who, both) = (sim.player.active, sim.chars[c].cons >= 1);
    let heals = sim.combat.player.within(area) && (both || !sim.hp_above(who, 0.7));
    if let Some(e) = sim.combat.closest_enemy_within(area).filter(|_| both || !heals) {
        let mut ae = ae.clone();
        let r = if sim.chars[c].ascension >= 4 { 3.5 } else { 1.0 };
        ae.pattern = sim.combat.circle_on_target(Pos::Target(TargetRef::Enemy(e)), None, r);
        sim.queue_attack_event(ae, 0);
    }
    if heals {
        sim.heal_with(c, who, *amount, *bonus);
    }
}

impl Kit for Sayu {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension >= 1 {
            for ev in SWIRLS {
                sim.subscribe(ev, "sayu-a1", c, a1);
            }
        }
        sim.subscribe(Ev::EnemyHit, "sayu-absorb-check", c, mixed);
        if sim.chars[c].cons >= 2 {
            let m = Mod::attack("sayu-c2", -1, c, |sim, a, _, &c| {
                (a.info.attack_tag == tag::ELEMENTAL_ART).then(|| one_stat(st::DMGP, 0.033 * sim.kit_state_ref::<State>(c).c2 as f64))
            });
            sim.add_mod(c, m);
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        for (i, &h) in ATTACK_HITMARKS[n].iter().enumerate() {
            let halt = match (n, i) {
                (0 | 1, _) => 0.1,
                (2, 0) => 0.0,
                _ => 0.08,
            };
            let mut ai = melee_hit(c, n, StrikeType::Blunt, t::ATTACK[n][i][sim.chars[c].talent_attack() as usize], halt);
            ai.poise_dmg = [80.5, 79.35, 48.3, 109.71][n];
            ai.can_be_defense_halted = halt > 0.0;
            let ap = match (n, i) {
                (0, _) => sim.box_on_player(Some(pt(0.0, -0.7)), 2.5, 3.2),
                (2, 0) => sim.box_on_player(Some(pt(0.0, -1.0)), 2.5, 3.5),
                (3, _) => sim.box_on_player(Some(pt(0.0, -2.0)), 2.8, 4.5),
                _ => sim.circle_on_player(Some(pt(0.0, 0.5)), 2.0),
            };
            queue_own_hit(sim, c, ai, ap, h, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n][ATTACK_HITMARKS[n].len() - 1]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    /// A press, `short_hold=1` for the shortest roll, or `hold` for that many frames of it, 600 at most.
    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        let l = sim.chars[c].talent_skill() as usize;
        if p.get("short_hold").is_some_and(|&x| x != 0) {
            roll(sim, c, 1, 1, 48);
            sim.set_cd_with_delay(c, Skill, 372, 30);
            return Ok(abil_info(table(89, &[(Swap, 87)]), 87, AnimState::Skill));
        }
        let hold = p.get("hold").copied().unwrap_or(0).clamp(0, 600) as i32;
        if hold > 0 {
            roll(sim, c, hold / 30 + 1, hold / 12, 67 + hold);
            sim.set_cd_with_delay(c, Skill, 360 + hold / 2, 50 + hold);
            return Ok(abil_info_offset(table(109, &[(Dash, 108), (Jump, 108), (Swap, 106)]), 106, hold, AnimState::Skill));
        }
        st_of(sim, c).c2 = 1;
        let mut ai = hit(c, "Fuufuu Windwheel (DoT Press)", tag::ELEMENTAL_ART_HOLD, Element::Anemo, t::SKILL_PRESS[l]);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART_ANEMO;
        let ap = sim.circle_on_player(None, 3.0);
        sim.queue_attack(ai, ap, 0, 7, vec![]);
        kick(sim, c, "Fuufuu Whirlwind (Kick Press)", t::SKILL_PRESS_END[l], 2.5, 25);
        sim.set_cd_with_delay(c, Skill, 360, 14);
        Ok(abil_info(table(45, &[(Attack, 44), (Burst, 43), (Dash, 44), (Swap, 42)]), 42, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let l = sim.chars[c].talent_burst() as usize;
        let mut ai = hit(c, "Yoohoo Art: Mujina Flurry", tag::ELEMENTAL_BURST, Element::Anemo, t::BURST[l]);
        ai.hitlag_factor = 0.05;
        ai.hitlag_halt_frames = 0.02 * 60.0;
        let snap = sim.snapshot(c, &mut ai);
        let area = sim.circle_on_player(Some(pt(0.0, 1.5)), 10.0);
        let ap = sim.combat.circle_on_target(Pos::Point(area.shape.pos()), None, 4.5);
        let amount = total_atk(&snap.stats) * t::INIT_HEAL_P_P[l] + t::INIT_HEAL_FLAT[l];
        let bonus = snap.stats[st::HEAL];
        sim.queue_attack_with_snap(ai, snap, ap.clone(), 12, vec![]);
        sim.heal_all_with(c, amount, bonus);

        let mut ai = hit(c, "Muji-Muji Daruma", tag::ELEMENTAL_BURST, Element::Anemo, t::BURST_SKILL[l]);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        let snapshot = sim.snapshot(c, &mut ai);
        let (atk, em, bonus) = (total_atk(&snapshot.stats), snapshot.stats[st::EM], snapshot.stats[st::HEAL]);
        let mut amount = atk * t::BURST_HEAL_P_P[l] + t::BURST_HEAL_FLAT[l];
        if sim.chars[c].cons >= 6 {
            ai.flat_dmg += atk * (em * 0.002).min(num(4.0));
            amount += (em * 3.0).min(num(6000.0));
        }
        let ae = AttackEvent { info: ai, pattern: ap, snapshot, source_frame: sim.f, callbacks: vec![], reacted: false };
        let begin = |sim: &mut Sim, d: &(usize, AttackEvent, AttackPattern, Num, Num)| {
            for i in 0..6 {
                sim.add_task(d.clone(), daruma, 125 + 90 * i);
            }
        };
        sim.queue_char_task(c, (c, ae, area, amount, bonus), begin, 20);
        sim.set_cd(c, Action::Burst, 1200);
        sim.consume_energy(c, 7);
        use Action::*;
        Ok(abil_info(table(65, &[(Dash, 64), (Swap, 64)]), 64, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 24 } else { 0 }
    }
}
