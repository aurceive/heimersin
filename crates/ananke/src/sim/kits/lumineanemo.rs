//! Traveler (anemo, sword): the held skill is a whirl of up to six cuts and a storm, the burst a tornado of nine hits;
//! both take up the first element that they touch. The healing for a kill (A4) is left out: nobody dies here. No
//! plunging attacks: gcsim has none.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, hit, one_stat, pt, table, traveler};
use crate::sim::action::ActionInfo;
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, AttackPattern, CbFn, Snapshot, cb};
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, lumineanemo as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct LumineAnemo;

#[derive(Clone, Default)]
struct State {
    /// What the whirl and the tornado have taken up.
    whirl: Option<Element>,
    tornado: Option<Element>,
}

crate::canon_struct!(State { whirl, tornado });

pub fn new(sim: &mut Sim, c: usize, p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 5;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("lumineanemo");
    ch.state = Box::new(State::default());
    traveler::story(sim, c, p);
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

/// Looks for an element every 18 frames, `left` times at most.
fn absorb(sim: &mut Sim, (c, area, tornado, left): &(usize, AttackPattern, bool, i32)) {
    if *left == 0 {
        return;
    }
    let found = sim.absorb_check_in(area, [Element::Cryo, Element::Pyro, Element::Hydro, Element::Electro]);
    let s = st_of(sim, *c);
    *(if *tornado { &mut s.tornado } else { &mut s.whirl }) = found;
    if found.is_none() {
        sim.add_task((*c, area.clone(), *tornado, left - 1), absorb, 18);
    }
}

// --- the held skill ---

fn storm_area(sim: &Sim) -> AttackPattern {
    sim.combat.circle_on_target_fan(PLAYER, None, 6.0, 100.0)
}

fn cut_area(sim: &Sim, r: f64) -> AttackPattern {
    sim.circle_on_player(Some(pt(0.0, 1.2)), r)
}

/// The hit of the element in the whirl, if there is one; `r` — the radius of a cut, zero for the storm.
fn absorbed(sim: &mut Sim, (ai, r): &(AttackInfo, f64)) {
    let Some(ele) = st_of(sim, ai.actor).whirl else { return };
    let icd_tag = match ele {
        Element::Cryo => icd::TAG_ELEMENTAL_ART_CRYO,
        Element::Pyro => icd::TAG_ELEMENTAL_ART_PYRO,
        Element::Electro => icd::TAG_ELEMENTAL_ART_ELECTRO,
        _ => icd::TAG_ELEMENTAL_ART_HYDRO,
    };
    let ap = if *r > 0.0 { cut_area(sim, *r) } else { storm_area(sim) };
    sim.queue_attack(AttackInfo { element: ele, icd_tag, ..ai.clone() }, ap, 0, 0, vec![]);
}

fn storm(c: usize, abil: &str, mult: f64) -> AttackInfo {
    let mut ai = hit(c, abil, tag::ELEMENTAL_ART, Element::Anemo, mult);
    ai.icd_tag = icd::TAG_ELEMENTAL_ART;
    ai
}

fn particle_cb(c: usize, held: bool) -> Option<CbFn> {
    cb((c, held), |sim, a, &(c, held)| {
        let icd = if held { "traveleranemo-hold-particle-icd" } else { "traveleranemo-press-particle-icd" };
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, icd) {
            return;
        }
        sim.add_status(c, icd, 36, true);
        let n = match held {
            false => 2.0,
            true if sim.roll("lumineanemo-particle", 0.33) => 4.0,
            true => 3.0,
        };
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("lumineanemo", n, Element::Anemo, d);
    })
}

fn whirl(sim: &mut Sim, c: usize, cuts: i32) -> ActionInfo {
    use Action::*;
    const FIRST: i32 = 31;
    st_of(sim, c).whirl = None;
    let l = sim.chars[c].talent_skill() as usize;
    let mut h = FIRST;
    for i in 0..cuts {
        // two cuts, and then it is at its strongest
        let (name, mult, mult_absorbed, r) = if i < 2 {
            ("Initial", t::SKILL_INITIAL_CUTTING[l], t::SKILL_INITIAL_CUTTING_ABSORB[l], 1.7)
        } else {
            ("Max", t::SKILL_MAX_CUTTING[l], t::SKILL_MAX_CUTTING_ABSORB[l], 3.6)
        };
        let mut ai = hit(c, format!("Palm Vortex {name} Cutting (Hold)"), tag::ELEMENTAL_ART_HOLD, Element::Anemo, mult);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        ai.strike_type = StrikeType::Slash;
        let ap = cut_area(sim, 1.7);
        sim.queue_attack(ai, ap, h, h, vec![]);
        let more = hit(c, format!("Palm Vortex {name} Cutting Absorbed (Hold)"), tag::ELEMENTAL_ART_HOLD, Element::None, mult_absorbed);
        sim.add_task((more, r), absorbed, h);
        h += if i == 1 { 20 } else { 15 };
    }
    let end = h - 10;
    let (name, mult, mult_absorbed, cd) = if cuts >= 2 {
        ("Max", t::SKILL_MAX_STORM[l], t::SKILL_MAX_STORM_ABSORB[l], 480)
    } else {
        ("Initial", t::SKILL_INITIAL_STORM[l], t::SKILL_INITIAL_STORM_ABSORB[l], 300)
    };
    sim.set_cd_with_delay(c, Skill, cd, end - 5);
    let ai = storm(c, &format!("Palm Vortex {name} Storm (Hold)"), mult);
    let ap = storm_area(sim);
    sim.queue_attack(ai, ap, end, end, vec![particle_cb(c, cuts >= 2)]);
    let more = hit(c, format!("Palm Vortex {name} Storm Absorbed (Hold)"), tag::ELEMENTAL_ART, Element::None, mult_absorbed);
    sim.add_task((more, 0.0), absorbed, end);
    let area = cut_area(sim, 3.0);
    sim.add_task((c, area, false, end / 18), absorb, FIRST + 1);
    abil_info(table(end + 30, &[(Attack, end + 29), (Dash, end), (Jump, end), (Swap, end + 29)]), end, AnimState::Skill)
}

// --- the burst ---

/// C6: the tornado lowers the resistance to its elements.
fn c6_cb(sim: &Sim, c: usize, ele: Element) -> Option<CbFn> {
    if sim.chars[c].cons < 6 {
        return None;
    }
    cb(ele, |sim, a, &ele| {
        let TargetRef::Enemy(e) = a.target else { return };
        let key = match ele {
            Element::Cryo => "amc-c6-cryo",
            Element::Pyro => "amc-c6-pyro",
            Element::Hydro => "amc-c6-hydro",
            Element::Electro => "amc-c6-electro",
            _ => "amc-c6-anemo",
        };
        sim.enemy_add_resist_mod(e, key, 600, true, ele, -0.2);
    })
}

fn gust_absorbed(sim: &mut Sim, (ai, snap, ap): &(AttackInfo, Snapshot, AttackPattern)) {
    let Some(ele) = st_of(sim, ai.actor).tornado else { return };
    let c6 = c6_cb(sim, ai.actor, ele);
    sim.queue_attack_with_snap(AttackInfo { element: ele, ..ai.clone() }, snap.clone(), ap.clone(), 0, vec![c6]);
}

impl Kit for LumineAnemo {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].cons >= 2 {
            sim.add_mod(c, Mod::stat_const("amc-c2", -1, Some(st::ER), one_stat(st::ER, 0.16)));
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let last = sim.chars[c].normal_counter == 4;
        let r = traveler::attack(sim, c, t::ATTACK, |_| {});
        if last && sim.chars[c].ascension >= 1 {
            let mut ai = hit(c, "Slitting Wind (A1)", tag::NORMAL, Element::Anemo, 0.6);
            ai.strike_type = StrikeType::Slash;
            let blade = |sim: &mut Sim, ai: &AttackInfo| {
                let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 1.0);
                sim.queue_attack(ai.clone(), ap, 0, 0, vec![]);
            };
            sim.queue_char_task(c, ai, blade, 21);
        }
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        Ok(traveler::charge(sim, c, t::CHARGE[1], |_| {}))
    }

    /// `hold=1` holds the skill to its end, `hold_ticks` — for that many cuts of six.
    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        const HITMARK: i32 = 34;
        let get = |k| p.get(k).copied().unwrap_or(0) as i32;
        let cuts = if get("hold_ticks") > 0 { get("hold_ticks").min(6) } else if get("hold") == 1 { 6 } else { 0 };
        if cuts > 0 {
            return Ok(whirl(sim, c, cuts));
        }
        let ai = storm(c, "Palm Vortex (Tap)", t::SKILL_INITIAL_STORM[sim.chars[c].talent_skill() as usize]);
        let ap = storm_area(sim);
        sim.queue_attack(ai, ap, HITMARK, HITMARK, vec![particle_cb(c, false)]);
        sim.set_cd_with_delay(c, Skill, 300, HITMARK - 5);
        Ok(abil_info(table(62, &[(Attack, 61), (Dash, 31), (Jump, 31), (Swap, 60)]), 31, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        const FIRST: i32 = 94;
        st_of(sim, c).tornado = None;
        let l = sim.chars[c].talent_burst() as usize;
        let mut ai = hit(c, "Gust Surge", tag::ELEMENTAL_BURST, Element::Anemo, t::BURST_DOT[l]);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART_ANEMO;
        let ap = sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -1.5)), 3.0, 3.0);
        let snap = sim.snapshot(c, &mut ai);
        let mut more = hit(c, "Gust Surge (Absorbed)", tag::ELEMENTAL_BURST, Element::None, t::BURST_ABSORB_DOT[l]);
        more.durability = 50.0;
        let more_ap = sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -1.0)), 2.5, 2.5);
        let more_snap = sim.snapshot(c, &mut more);
        for i in 0..9 {
            let h = FIRST + 30 * i;
            let c6 = c6_cb(sim, c, Element::Anemo);
            sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap.clone(), h, vec![c6]);
            sim.add_task((more.clone(), more_snap.clone(), more_ap.clone()), gust_absorbed, h);
        }
        let area = sim.box_on_player(Some(pt(0.0, -1.5)), 2.5, 2.5);
        sim.add_task((c, area, true, 18), absorb, 39);
        sim.set_cd(c, Burst, 900);
        sim.consume_energy(c, 3);
        Ok(abil_info(table(105, &[(Skill, 104), (Dash, 90), (Jump, 90), (Swap, 95)]), 90, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 7 } else { 0 }
    }
}
