//! Traveler (hydro, sword): the held skill shoots dewdrops and spends HP on them, its last blow grows with what was spent.
//! `skill[hold=1]` lasts to the end, `skill[hold_ticks=N]` shoots N times; `dash[pickup_droplets=N]` takes droplets.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, abil_info_offset, hit, pt, table, traveler};
use crate::num::{Num, num};
use crate::sim::action::{ActionInfo, removed_fn};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackInfo, AttackPattern, Gadget, GadgetTyp, Pos, cb};
use crate::sim::geom;
use crate::sim::shield::{Shield, ShieldType};
use crate::sim::tables::{icd, luminehydro as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, tag};
use crate::sim::{Sim, SimResult};

pub struct LumineHydro;

#[derive(Clone, Default)]
struct State {
    /// A4: the damage that the last blow of the skill gets for the HP spent.
    surge: Num,
    /// A1: the droplets that this skill can still leave.
    droplets: i32,
}

crate::canon_struct!(State { surge, droplets });

const PARTICLE_ICD_KEY: &str = "travelerhydro-particle-icd";
const THORN_ICD_KEY: &str = "travelerhydro-spiritbreath-icd";
const DRAIN_ICD_KEY: &str = "travelerhydro-losing-hp-icd";
const A1_ICD_KEY: &str = "sourcewater-droplet-icd";
const C4_ICD_KEY: &str = "travelerhydro-c4-icd";
const MOST_DEWDROPS: i64 = 22;

pub fn new(sim: &mut Sim, c: usize, p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 80.0;
    ch.normal_hit_num = 5;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.body = super::body("luminehydro");
    ch.state = Box::new(State::default());
    traveler::story(sim, c, p);
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

// --- the skill ---

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 18, true);
        let n = if sim.roll("luminehydro-particles", 0.33) { 4.0 } else { 3.0 };
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("luminehydro", n, Element::Hydro, d);
    }
}

/// The blow at the end of the skill and, once in nine seconds, the thorn after it.
fn surge(sim: &mut Sim, c: usize, at: i32, thorn_at: i32) {
    let l = sim.chars[c].talent_skill() as usize;
    let ai = hit(c, "Torrent Surge", tag::ELEMENTAL_ART, Element::Hydro, t::SKILL_PRESS[l]);
    let ap = sim.box_on_player(None, 1.2, 15.0);
    // A4 pays for the HP that this very skill spends, so the bonus is known only at the end of it
    st_of(sim, c).surge = num(0.0);
    let blow = |sim: &mut Sim, (c, ai, ap): &(usize, AttackInfo, AttackPattern)| {
        let mut ai = ai.clone();
        ai.flat_dmg = st_of(sim, *c).surge;
        sim.queue_attack(ai, ap.clone(), 0, 0, vec![cb(*c, particles)]);
    };
    sim.add_task((c, ai, ap.clone()), blow, at);
    if !sim.status_active(c, THORN_ICD_KEY) {
        let mut ai = hit(c, "Spiritbreath Thorn", tag::ELEMENTAL_ART, Element::Hydro, t::SPIRITBREATH_THORN[l]);
        ai.strike_type = StrikeType::Pierce;
        ai.durability = 0.0;
        ai.can_be_defense_halted = true;
        sim.queue_attack(ai, ap, thorn_at, thorn_at, vec![]);
        sim.add_status(c, THORN_ICD_KEY, 540, true);
    }
}

fn dewdrop(sim: &mut Sim, &c: &usize) {
    let l = sim.chars[c].talent_skill() as usize;
    let mut ai = hit(c, "Dewdrop (Hold)", tag::ELEMENTAL_ART_HOLD, Element::Hydro, t::SKILL_DEWDROP[l]);
    ai.icd_tag = icd::TAG_TRAVELER_DEWDROP;
    ai.icd_group = icd::GROUP_TRAVELER_DEWDROP;
    ai.strike_type = StrikeType::Slash;
    if !sim.status_active(c, DRAIN_ICD_KEY) && sim.hp_above(c, 0.5) {
        ai.flat_dmg = sim.char_max_hp(c) * t::DEWDROP_BONUS[l];
        let share = sim.hp_ratio(c) * 0.04;
        let spent = share * sim.char_max_hp(c);
        sim.drain(c, share);
        if sim.chars[c].ascension >= 4 {
            let s = st_of(sim, c);
            s.surge = (s.surge + spent * 0.45).min(5000.0);
        }
        sim.add_status(c, DRAIN_ICD_KEY, 54, true);
    }
    let ap = sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -0.4)), 0.3, 1.3);
    let a1 = if sim.chars[c].ascension >= 1 { cb(c, leave_droplet) } else { None };
    let c4 = if sim.chars[c].cons >= 4 {
        cb(c, |sim, a, &c| {
            if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, C4_ICD_KEY) {
                aegis(sim, c);
                sim.add_status(c, C4_ICD_KEY, 120, true);
            }
        })
    } else {
        None
    };
    sim.queue_attack(ai, ap, 0, 1, vec![a1, c4]);
}

/// C4: a shield of a tenth of max HP, new or restored.
fn aegis(sim: &mut Sim, c: usize) {
    let hp = sim.char_max_hp(c) * 0.1;
    if let Some(s) = sim.shields.list.iter_mut().find(|s| s.typ == ShieldType::TravelerHydroC4) {
        s.hp = hp;
        return;
    }
    let src = sim.f;
    sim.add_shield(Shield {
        owner: c,
        target: c as i32,
        typ: ShieldType::TravelerHydroC4,
        name: "Traveler (Hydro) C4",
        src,
        ele: Element::Hydro,
        hp,
        em_bonus: num(0.0),
        expires: src + 900,
    });
}

// --- droplets ---

fn leave_droplet(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() != TargetKind::Enemy || st_of(sim, c).droplets == 0 || sim.status_active(c, A1_ICD_KEY) {
        return;
    }
    st_of(sim, c).droplets -= 1;
    // a random place around this one in gcsim
    let p = &sim.combat.player;
    let mut g = Gadget::new(sim, geom::offset_point(p.pos(), pt(0.0, 3.5), p.direction), 1.0, GadgetTyp::SourcewaterDroplet);
    g.duration = 878;
    sim.add_gadget(g);
    sim.add_status(c, A1_ICD_KEY, 60, true);
}

fn pick_up(sim: &mut Sim, c: usize, most: usize) {
    let all = sim.combat.gadgets.iter().flatten().filter(|g| g.typ == GadgetTyp::SourcewaterDroplet);
    let keys: Vec<i32> = all.take(most).map(|g| g.base.key).collect();
    for key in keys {
        sim.kill_gadget(key);
        let amount = sim.char_max_hp(c) * 0.07;
        sim.heal(c, c, amount);
        if sim.chars[c].cons >= 1 {
            sim.add_energy(c, "travelerhydro-c1", 2.0);
        }
        if sim.chars[c].cons >= 6 {
            let mut low = c;
            for i in 0..sim.chars.len() {
                if sim.hp_ratio(i) < sim.hp_ratio(low) {
                    low = i;
                }
            }
            let amount = sim.char_max_hp(low) * 0.06;
            sim.heal(c, low, amount);
        }
    }
}

impl Kit for LumineHydro {
    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        Ok(traveler::attack(sim, c, t::ATTACK, |_| ()))
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        Ok(traveler::charge(sim, c, t::CHARGE[1], |_| ()))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        let get = |k: &str, d| p.get(k).copied().unwrap_or(d);
        let n = if get("hold", 0) == 1 { MOST_DEWDROPS } else { get("hold_ticks", 0).clamp(0, MOST_DEWDROPS) } as i32;
        let mut r = if n == 0 {
            surge(sim, c, 26, 70);
            sim.set_cd_with_delay(c, Skill, 600, 24);
            abil_info(table(44, &[(Attack, 43), (Dash, 41), (Jump, 40), (Swap, 43)]), 40, AnimState::Skill)
        } else {
            st_of(sim, c).droplets = 4;
            let more = 15 * (n - 1);
            for i in 0..n {
                sim.queue_char_task(c, c, dewdrop, 54 + 15 * i + get("travel", 6) as i32);
            }
            surge(sim, c, 57 + more, 103 + more);
            sim.set_cd_with_delay(c, Skill, 600, 56 + more);
            let f = table(89, &[(Attack, 81), (Skill, 81), (Burst, 81), (Dash, 74), (Jump, 73), (Walk, 80)]);
            abil_info_offset(f, 73, more, AnimState::Skill)
        };
        if sim.chars[c].cons >= 4 {
            aegis(sim, c);
            r.on_removed = Some(removed_fn((), |sim, _, _| {
                let ends = sim.f + 1;
                if let Some(s) = sim.shields.list.iter_mut().find(|s| s.typ == ShieldType::TravelerHydroC4) {
                    s.expires = ends;
                }
            }));
        }
        Ok(r)
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Rising Waters", tag::ELEMENTAL_BURST, Element::Hydro, t::BURST_DOT[sim.chars[c].talent_burst() as usize]);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        ai.icd_group = icd::GROUP_TRAVELER_BURST;
        let snap = sim.snapshot(c, &mut ai);
        let (hits, speed) = if sim.chars[c].cons >= 2 { (14, 1.05) } else { (8, 1.5) };
        let p = &sim.combat.player;
        let (from, dir) = (p.pos(), p.direction);
        let from = pt(from.x + 0.5, from.y + 0.5);
        for i in 0..hits {
            // the bubble goes away from the player and hits what it touches
            let at = geom::offset_point(from, pt(0.0, speed * i as f64), dir);
            let ap = sim.combat.circle_on_target(Pos::Point(at), None, 0.15);
            sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap, 36 + 30 * i, vec![]);
        }
        sim.set_cd(c, Action::Burst, 1200);
        sim.consume_energy(c, 6);
        use Action::*;
        Ok(abil_info(table(78, &[(Attack, 77), (Skill, 77), (Dash, 77), (Jump, 77), (Swap, 76)]), 76, AnimState::Burst))
    }

    fn dash(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if sim.chars[c].ascension >= 1 {
            pick_up(sim, c, p.get("pickup_droplets").copied().unwrap_or(0).max(0) as usize);
        }
        Ok(sim.default_dash(c, p))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 7 } else { 0 }
    }
}
