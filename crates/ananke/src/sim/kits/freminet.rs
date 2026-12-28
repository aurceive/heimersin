//! Freminet (cryo, claymore): after the skill his normal attacks bring frost to Pers; the more of it, the more of the
//! final blow is physical. No charged and plunging attacks: gcsim has only a plunge with Xianyun.

use std::collections::BTreeMap;

use super::{abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{CbFn, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::tables::{freminet as t, icd};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, StrikeType, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Freminet;

#[derive(Clone, Default)]
struct State {
    /// Level of Pers, up to 4.
    frost: usize,
    c4: i32,
    c6: i32,
}

crate::canon_struct!(State { frost, c4, c6 });

const PERS_KEY: &str = "freminet-pers-time";
const BURST_KEY: &str = "freminet-stalking";
const PRESSURE: &str = "Pressurized Floe: Shattering Pressure";

const ATTACK_HITMARKS: [i32; 4] = [26, 23, 31, 42];

fn attack_frames() -> [Frames; 4] {
    use Action::*;
    [
        set(normal_cancel(26, 47), Attack, 32),
        set(normal_cancel(23, 49), Attack, 33),
        set(normal_cancel(31, 65), Attack, 59),
        set(normal_cancel(42, 86), Walk, 68),
    ]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 4;
    ch.normal_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("freminet");
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn particles(c: usize, icd: &'static str) -> Option<CbFn> {
    cb((c, icd), |sim, a, &(c, icd)| {
        if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, icd) {
            sim.add_status(c, icd, 18, true);
            let n = if sim.status_active(c, BURST_KEY) { 1.0 } else { 2.0 };
            let d = sim.chars[c].particle_delay;
            sim.queue_particle("freminet", n, Element::Cryo, d);
        }
    })
}

/// Shattering Pressure: cryo damage, physical damage or both, by the level of Pers.
fn shatter(sim: &mut Sim, c: usize) -> ActionInfo {
    let n = std::mem::take(&mut st_of(sim, c).frost);
    let l = sim.chars[c].talent_skill() as usize;
    let h = if n == 4 { 37 } else { 42 };
    let near = sim.circle_on_player(Some(pt(0.0, 2.0)), 2.5);
    if n < 4 {
        let mut ai = hit(c, format!("{PRESSURE} (Cryo Lvl {n})"), tag::ELEMENTAL_ART, Element::Cryo, t::SKILL_PRESSURE_CRYO[n][l]);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = if n > 0 { 70.0 } else { 150.0 };
        ai.hitlag_factor = 0.01;
        ai.hitlag_halt_frames = 6.0;
        sim.queue_attack(ai, near.clone(), 0, h, vec![]);
    }
    if n > 0 {
        let mut ai = hit(c, format!("{PRESSURE} (Physical Lvl {n})"), tag::ELEMENTAL_ART, Element::Physical, t::SKILL_PRESSURE_PHYS[n - 1][l]);
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = if n < 4 { 70.0 } else { 150.0 };
        if n == 4 {
            ai.hitlag_factor = 0.01;
            ai.hitlag_halt_frames = 0.09 * 60.0;
            let ap = sim.box_on_player(Some(pt(0.5, 0.5)), 3.0, 7.0);
            sim.queue_attack(ai, ap, 0, h, vec![particles(c, "freminet-particle-icd-lv4")]);
        } else {
            sim.queue_attack(ai, near, 0, h, vec![]);
        }
    }
    if sim.chars[c].ascension >= 1 && n < 4 {
        sim.reduce_action_cooldown(c, Action::Skill, 60);
    }
    if sim.chars[c].cons >= 2 {
        sim.add_energy(c, "freminet-c2", if n == 4 { 3.0 } else { 2.0 });
    }
    sim.delete_mod(c, PERS_KEY);
    use Action::*;
    let f = if n == 4 {
        table(59, &[(Attack, 53), (Skill, 42), (Burst, 42), (Dash, 43), (Jump, 41), (Swap, 51)])
    } else {
        table(55, &[(Attack, 53), (Skill, 47), (Burst, 47), (Dash, 47), (Jump, 47), (Swap, 51)])
    };
    abil_info(f, f[Jump as usize], AnimState::Skill)
}

/// C4 and C6: his own freezing, shattering and superconduct.
fn cold(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    const ICD: &str = "freminet-c4-c6-icd";
    const C4: &str = "freminet-c4";
    const C6: &str = "freminet-c6";
    let Args::Hit { target, atk } = a else { return };
    if target.kind() != TargetKind::Enemy || atk.info.actor != c || sim.status_active(c, ICD) {
        return;
    }
    sim.add_status(c, ICD, 18, true);
    let n = if sim.status_active(c, C4) { (st_of(sim, c).c4 + 1).min(2) } else { 1 };
    st_of(sim, c).c4 = n;
    sim.add_mod(c, Mod::stat_const(C4, 360, Some(st::ATKP), one_stat(st::ATKP, 0.09 * n as f64)).hitlag());
    if sim.chars[c].cons >= 6 {
        let n = if sim.status_active(c, C6) { (st_of(sim, c).c6 + 1).min(3) } else { 1 };
        st_of(sim, c).c6 = n;
        sim.add_mod(c, Mod::stat_const(C6, 360, Some(st::CD), one_stat(st::CD, 0.12 * n as f64)).hitlag());
    }
}

impl Kit for Freminet {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::CharacterSwap, "freminet-exit", c, |sim, a, &c| {
            if matches!(a, Args::Swap { prev, .. } if *prev == c) {
                sim.delete_mod(c, BURST_KEY);
            }
        });
        if sim.chars[c].ascension >= 4 {
            sim.subscribe(Ev::Shatter, "freminet-a4", c, |sim, a, &c| {
                if matches!(a, Args::Hit { target, atk } if target.kind() == TargetKind::Enemy && atk.info.actor == c) {
                    let m = Mod::attack("freminet-a4-buff", 300, (), |_, a, _, _| a.info.abil.starts_with(PRESSURE).then(|| one_stat(st::DMGP, 0.4)));
                    sim.add_mod(c, m.hitlag());
                }
            });
        }
        if sim.chars[c].cons >= 1 {
            sim.add_mod(c, Mod::attack("freminet-c1", -1, (), |_, a, _, _| a.info.abil.starts_with(PRESSURE).then(|| one_stat(st::CR, 0.15))));
        }
        if sim.chars[c].cons >= 4 {
            for ev in [Ev::Shatter, Ev::Frozen, Ev::Superconduct, Ev::StellarConduct] {
                sim.subscribe(ev, "freminet-c4-c6", c, cold);
            }
        }
        Ok(())
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if a == Action::Skill && sim.status_active(c, PERS_KEY) {
            return (true, Failure::None);
        }
        sim.default_action_ready(c, a, p)
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let pers = sim.status_active(c, PERS_KEY);
        if pers && st_of(sim, c).frost == 4 {
            sim.chars[c].normal_counter = 0;
            return Ok(shatter(sim, c));
        }
        let n = sim.chars[c].normal_counter as usize;
        let mut ai = melee_hit(c, n, StrikeType::Blunt, t::ATTACK[n][sim.chars[c].talent_attack() as usize], [0.06, 0.06, 0.06, 0.09][n]);
        ai.poise_dmg = [112.6437, 107.8804, 136.267, 165.5529][n];
        let ap = match n {
            2 => sim.box_on_player(Some(pt(0.0, -0.5)), 2.0, 3.0),
            _ => sim.circle_on_player(Some(pt(0.0, 0.5)), [2.2, 2.2, 0.0, 2.4][n]),
        };
        let h = ATTACK_HITMARKS[n];
        sim.queue_attack(ai, ap.clone(), h, h, vec![]);
        if pers {
            let k = if sim.status_active(c, BURST_KEY) { 2 } else { 1 };
            let mut ai = hit(c, "Pressurized Floe: Pers Time Frost", tag::ELEMENTAL_ART, Element::Cryo, t::SKILL_ADD_N_A[sim.chars[c].talent_skill() as usize] * k as f64);
            ai.icd_tag = icd::TAG_ELEMENTAL_ART;
            ai.strike_type = StrikeType::Blunt;
            ai.poise_dmg = 25.0;
            let h = h + [10, 9, 10, 10][n];
            sim.queue_attack(ai, ap, h, h, vec![]);
            let s = st_of(sim, c);
            s.frost = (s.frost + k).min(4);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if sim.status_active(c, PERS_KEY) {
            return Ok(shatter(sim, c));
        }
        st_of(sim, c).frost = 0;
        sim.add_status(c, PERS_KEY, 600, true);
        let l = sim.chars[c].talent_skill() as usize;
        let mut ai = hit(c, "Pressurized Floe: Upward Thrust", tag::ELEMENTAL_ART, Element::Cryo, t::SKILL_THRUST[l]);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 75.0;
        ai.hitlag_factor = 0.01;
        ai.hitlag_halt_frames = 0.08 * 60.0;
        let ap = sim.circle_on_player(Some(pt(0.0, 2.0)), 2.5);
        sim.queue_attack(ai, ap.clone(), 0, 29, vec![particles(c, "freminet-particle-icd-thrust")]);
        const ICD: &str = "freminet-aligned-icd";
        if !sim.status_active(c, ICD) {
            sim.add_status(c, ICD, 540, true);
            let mut ai = hit(c, "Pressurized Floe: Spiritbreath Thorn", tag::ELEMENTAL_ART, Element::Cryo, t::SKILL_BREATH[l]);
            ai.durability = 0.0;
            sim.queue_attack(ai, ap, 62, 62, vec![]);
        }
        let cd = if sim.status_active(c, BURST_KEY) { 180 } else { 600 };
        sim.set_cd_with_delay(c, Action::Skill, cd, 35);
        use Action::*;
        Ok(abil_info(table(46, &[(Attack, 42), (Skill, 31), (Burst, 42), (Dash, 32), (Jump, 31)]), 31, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.add_status(c, BURST_KEY, 600, true);
        sim.reset_action_cooldown(c, Action::Skill);
        let mut ai = hit(c, "Shadowhunter's Ambush", tag::ELEMENTAL_BURST, Element::Cryo, t::BURST[sim.chars[c].talent_burst() as usize]);
        ai.strike_type = StrikeType::Blunt;
        let ap = sim.circle_on_player(None, 5.0);
        sim.queue_attack(ai, ap, 44, 44, vec![]);
        sim.set_cd(c, Action::Burst, 900);
        sim.consume_energy(c, 4);
        use Action::*;
        Ok(abil_info(table(65, &[(Attack, 52), (Skill, 52), (Dash, 53), (Jump, 52), (Swap, 51)]), 51, AnimState::Burst))
    }
}
