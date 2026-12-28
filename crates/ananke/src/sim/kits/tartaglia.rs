//! Tartaglia (hydro, bow): fights with blades while Foul Legacy lasts; Riptide marks the enemies, and his attacks burst
//! it. What happens when a marked enemy dies (Riptide Burst, C2) is left out: enemies have no health here.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, arrow, attack_info, hit, melee_hit, normal_cancel, pt, queue_own_hit, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{CbFn, Pos, cb};
use crate::sim::data::At;
use crate::sim::event::Ev;
use crate::sim::tables::{icd, tartaglia as t};
use crate::sim::task::task;
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, tag};
use crate::sim::{Sim, SimResult};

pub struct Tartaglia;

#[derive(Clone, Default)]
struct State {
    /// C6: the burst with blades resets the skill once he has the bow again.
    reset: bool,
    /// When he took the blades.
    since: i32,
    /// C4: when each enemy was marked.
    marked: Vec<At>,
}

crate::canon_struct!(State { reset, marked } time { since });

/// Foul Legacy: Raging Tide lasts.
pub const BLADES_KEY: &str = "tartagliamelee";
const RIPTIDE_KEY: &str = "riptide";
const SLASH_ICD: &str = "riptide-slash-icd";

const ATTACK_HITMARKS: [i32; 6] = [17, 8, 15, 19, 11, 14];
const BLADE_HITMARKS: [&[i32]; 6] = [&[8], &[6], &[16], &[7], &[7], &[4, 20]];

fn attack_frames() -> [Frames; 6] {
    [normal_cancel(17, 26), normal_cancel(8, 27), normal_cancel(15, 33), normal_cancel(19, 32), normal_cancel(11, 33), normal_cancel(14, 66)]
}

fn blade_frames() -> [Frames; 6] {
    [(8, 23, 10), (6, 23, 11), (16, 37, 32), (7, 37, 33), (7, 23, 22), (20, 65, 65)].map(|(h, len, next)| set(normal_cancel(h, len), Action::Attack, next))
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 6;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("tartaglia");
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn blades(sim: &Sim, c: usize) -> bool {
    sim.status_active(c, BLADES_KEY)
}

fn riptide_on(sim: &Sim, e: usize) -> bool {
    sim.combat.enemies[e].status_active(RIPTIDE_KEY, sim.f)
}

// --- Riptide ---

fn mark(sim: &mut Sim, c: usize, e: usize) {
    if sim.chars[c].cons >= 4 && !riptide_on(sim, e) {
        let now = At(sim.f);
        let marked = &mut st_of(sim, c).marked;
        if marked.len() <= e {
            marked.resize(e + 1, At(-1));
        }
        marked[e] = now;
        sim.queue_enemy_task(e, task((c, e, now), c4), 234);
    }
    let dur = if sim.chars[c].ascension >= 1 { 1080 } else { 600 };
    sim.enemy_add_status(e, RIPTIDE_KEY, dur, true);
}

/// C4: the mark bursts by itself.
fn c4(sim: &mut Sim, &(c, e, at): &(usize, usize, At)) {
    if sim.kit_state_ref::<State>(c).marked[e] != at || !riptide_on(sim, e) {
        return;
    }
    if blades(sim, c) { slash(sim, c, e) } else { flash(sim, c, e) }
    sim.queue_enemy_task(e, task((c, e, at), c4), 234);
}

fn particle_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        const ICD: &str = "tartaglia-particle-icd";
        if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, ICD) {
            sim.add_status(c, ICD, 180, true);
            let d = sim.chars[c].particle_delay;
            sim.queue_particle("tartaglia", 1.0, Element::Hydro, d);
        }
    })
}

/// The aimed shot bursts the mark.
fn flash(sim: &mut Sim, c: usize, e: usize) {
    let mut ai = hit(c, "Riptide Flash", tag::NORMAL, Element::Hydro, t::RT_FLASH[sim.chars[c].talent_attack() as usize]);
    ai.icd_tag = icd::TAG_TARTAGLIA_RIPTIDE_FLASH;
    ai.strike_type = StrikeType::Slash;
    let ap = sim.combat.circle_on_target(Pos::Target(TargetRef::Enemy(e)), None, 3.0);
    for _ in 0..3 {
        sim.queue_attack(ai.clone(), ap.clone(), 1, 1, vec![particle_cb(c)]);
    }
}

/// The blades burst the mark.
fn slash(sim: &mut Sim, c: usize, e: usize) {
    let mut ai = hit(c, "Riptide Slash", tag::ELEMENTAL_ART, Element::Hydro, t::RT_SLASH[sim.chars[c].talent_skill() as usize]);
    ai.strike_type = StrikeType::Slash;
    let ap = sim.combat.circle_on_target(Pos::Target(TargetRef::Enemy(e)), None, 3.0);
    sim.queue_attack(ai, ap, 1, 1, vec![particle_cb(c)]);
}

/// A4: critical hits of the blades mark enemies.
fn mark_cb(sim: &Sim, c: usize) -> Option<CbFn> {
    if sim.chars[c].ascension < 4 {
        return None;
    }
    cb(c, |sim, a, &c| {
        if let TargetRef::Enemy(e) = a.target
            && sim.crit_proc("tartaglia-a4", 1.0)
        {
            mark(sim, c, e);
        }
    })
}

fn slash_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        let TargetRef::Enemy(e) = a.target else { return };
        if blades(sim, c) && riptide_on(sim, e) && !sim.combat.enemies[e].status_active(SLASH_ICD, sim.f) {
            sim.enemy_add_status(e, SLASH_ICD, 90, true);
            slash(sim, c, e);
        }
    })
}

/// The aimed shot: bursts the mark first, then marks the enemy.
fn aimed_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        const ICD: &str = "riptide-flash-icd";
        let TargetRef::Enemy(e) = a.target else { return };
        let ele = a.atk.info.element;
        if ele == Element::Hydro && riptide_on(sim, e) && !sim.combat.enemies[e].status_active(ICD, sim.f) {
            sim.enemy_add_status(e, ICD, 42, true);
            flash(sim, c, e);
        }
        if ele == Element::Hydro || blades(sim, c) && ele == Element::Physical {
            mark(sim, c, e);
        }
    })
}

/// The burst with blades takes the mark off.
fn blast_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        let TargetRef::Enemy(e) = a.target else { return };
        if !riptide_on(sim, e) || sim.combat.enemies[e].status_active(SLASH_ICD, sim.f) {
            return;
        }
        let mut ai = hit(c, "Riptide Blast", tag::ELEMENTAL_BURST, Element::Hydro, t::RT_BLAST[sim.chars[c].talent_burst() as usize]);
        ai.durability = 50.0;
        let ap = sim.combat.circle_on_target(Pos::Target(TargetRef::Enemy(e)), None, 5.0);
        sim.queue_attack(ai, ap, 1, 1, vec![]);
        sim.enemy_delete_status(e, RIPTIDE_KEY);
    })
}

/// Back to the bow: the longer he fought with the blades, the longer the cooldown.
fn put_away(sim: &mut Sim, c: usize, delay: i32) {
    let s = st_of(sim, c);
    let reset = std::mem::take(&mut s.reset);
    let since = s.since;
    let held = sim.f - since;
    let cd = match held {
        ..120 => 420,
        120..240 => 480,
        240..300 => 540,
        300..480 => 300 + held,
        480..1800 => 360 + held,
        _ => 2700,
    };
    if reset {
        sim.reset_action_cooldown(c, Action::Skill);
    } else {
        // C1: a fifth less
        let cd = if sim.chars[c].cons >= 1 { cd * 4 / 5 } else { cd };
        sim.set_cd_with_delay(c, Action::Skill, cd, delay);
    }
    sim.delete_mod(c, BLADES_KEY);
}

fn blade_attack(sim: &mut Sim, c: usize) -> ActionInfo {
    const HALT: [&[f64]; 6] = [&[0.03], &[0.03], &[0.06], &[0.06], &[0.06], &[0.03, 0.12]];
    const REACH: [&[(f64, f64)]; 6] = [&[(0.8, 1.8)], &[(0.8, 1.8)], &[(0.6, 2.0)], &[(0.9, 2.0)], &[(0.6, 2.2)], &[(0.3, 2.0), (1.5, 2.2)]];
    const FAN: [f64; 6] = [300.0, 270.0, 300.0, 300.0, 360.0, 360.0];
    let n = sim.chars[c].normal_counter as usize;
    for (i, &h) in BLADE_HITMARKS[n].iter().enumerate() {
        let stab = n == 5 && i == 0;
        let strike = if stab { StrikeType::Spear } else { StrikeType::Slash };
        let mut ai = melee_hit(c, n, strike, t::ATTACK_E[n][i][sim.chars[c].talent_skill() as usize], HALT[n][i]);
        ai.element = Element::Hydro;
        let (y, r) = REACH[n][i];
        let ap = if stab {
            sim.combat.box_on_target(PLAYER, Some(pt(0.0, y)), r, 3.2)
        } else {
            sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, y)), r, FAN[n])
        };
        // the hit that marks an enemy can burst the mark
        let cbs = vec![mark_cb(sim, c), slash_cb(c)];
        queue_own_hit(sim, c, ai, ap, h, cbs);
    }
    let f = blade_frames();
    let last = *BLADE_HITMARKS[n].last().expect("a hit");
    attack_info(sim, c, &f, f[n][Action::Invalid as usize], last)
}

impl Kit for Tartaglia {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        // Master of Weaponry: a level of normal attacks for the party
        for ch in &mut sim.chars {
            ch.set_tag("childe-talent-passive", 1);
        }
        sim.subscribe(Ev::CharacterSwap, "tartaglia-exit", c, |sim, _, &c| {
            if blades(sim, c) {
                sim.reset_action_cooldown(c, Action::Skill);
                put_away(sim, c, 0);
            }
        });
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let r = if blades(sim, c) {
            blade_attack(sim, c)
        } else {
            let n = sim.chars[c].normal_counter as usize;
            let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Physical, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
            ai.strike_type = StrikeType::Pierce;
            let h = ATTACK_HITMARKS[n];
            let ap = arrow(sim);
            sim.queue_attack(ai, ap, h, h + p.get("travel").copied().unwrap_or(10) as i32, vec![]);
            let f = attack_frames();
            attack_info(sim, c, &f, f[n][Action::Invalid as usize], h)
        };
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        if !blades(sim, c) {
            return Err("charge called when not in melee stance".into());
        }
        for (i, h) in [14, 27].into_iter().enumerate() {
            let mult = t::E_CHARGE[i][sim.chars[c].talent_skill() as usize];
            let mut ai = hit(c, format!("Charged Attack {i}"), tag::EXTRA, Element::Hydro, mult);
            ai.icd_tag = icd::TAG_EXTRA_ATTACK;
            ai.strike_type = StrikeType::Slash;
            ai.hit_weak_point = p.get("hitweakpoint").copied().unwrap_or(0) != 0;
            let ap = sim.combat.circle_on_target(PLAYER, None, 2.2);
            let cbs = vec![mark_cb(sim, c), slash_cb(c)];
            sim.queue_attack(ai, ap, h, h, cbs);
        }
        Ok(abil_info(table(55, &[(Skill, 29), (Burst, 29), (Dash, 14), (Jump, 15), (Swap, 52)]), 14, AnimState::ChargeAttack))
    }

    fn aimed(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if blades(sim, c) {
            return Err("aim called when not in ranged stance".into());
        }
        let get = |k, d| p.get(k).copied().unwrap_or(d);
        let l = sim.chars[c].talent_attack() as usize;
        let (mut ai, h, len) = match get("hold", 1) {
            0 => (hit(c, "Aimed Shot", tag::EXTRA, Element::Physical, t::AIM[l]), 15, 23),
            1 => (hit(c, "Fully-Charged Aimed Shot", tag::EXTRA, Element::Hydro, t::FULLAIM[l]), 86, 94),
            h => return Err(format!("invalid hold param supplied, got {h}")),
        };
        ai.strike_type = StrikeType::Pierce;
        ai.hit_weak_point = get("weakspot", 0) == 1;
        ai.hitlag_halt_frames = 0.12 * 60.0;
        ai.hitlag_factor = 0.01;
        ai.hitlag_on_headshot_only = true;
        ai.is_deployable = true;
        let ap = arrow(sim);
        sim.queue_attack(ai, ap, h, h + get("travel", 10) as i32, vec![aimed_cb(c), slash_cb(c)]);
        Ok(abil_info(table(len, &[(Action::Dash, h), (Action::Jump, h)]), h, AnimState::Aim))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        let state = sim.current_state();
        let moves = matches!(state, AnimState::Walk | AnimState::Dash);
        let f = if blades(sim, c) {
            put_away(sim, c, if moves { 0 } else { 11 });
            sim.chars[c].reset_normal_counter();
            match state {
                AnimState::Walk => table(24, &[(Attack, 5), (Burst, 5), (Dash, 6), (Jump, 3)]),
                AnimState::Dash => table(23, &[(Attack, 13), (Burst, 16), (Dash, 22), (Jump, 3)]),
                _ => table(18, &[(Attack, 17), (Dash, 17), (Jump, 17), (Swap, 16)]),
            }
        } else {
            let since = sim.f;
            st_of(sim, c).since = since;
            sim.add_status(c, BLADES_KEY, 1800, true);
            let mut ai = hit(c, "Foul Legacy: Raging Tide", tag::ELEMENTAL_ART, Element::Hydro, t::SKILL[sim.chars[c].talent_skill() as usize]);
            ai.strike_type = StrikeType::Blunt;
            ai.poise_dmg = 51.75;
            ai.durability = 50.0;
            let h = if moves { 3 } else { 16 };
            let ap = sim.combat.circle_on_target(PLAYER, None, 3.0);
            sim.queue_attack(ai, ap, h, h, vec![]);
            let over = |sim: &mut Sim, &(c, At(since)): &(usize, At)| {
                if sim.kit_state_ref::<State>(c).since == since && blades(sim, c) {
                    put_away(sim, c, 0);
                    sim.chars[c].reset_normal_counter();
                }
            };
            sim.queue_char_task(c, (c, At(since)), over, 1800);
            sim.set_cd_with_delay(c, Skill, 60, if moves { 0 } else { 14 });
            match state {
                AnimState::Walk => table(24, &[(Attack, 5), (Burst, 4), (Dash, 5), (Jump, 4)]),
                AnimState::Dash => table(24, &[(Attack, 17), (Burst, 17), (Dash, 22), (Jump, 3)]),
                _ => table(39, &[(Attack, 19), (Burst, 19), (Dash, 19), (Jump, 21)]),
            }
        };
        let first = f.into_iter().min().expect("frames");
        Ok(abil_info(f, first, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        let l = sim.chars[c].talent_burst() as usize;
        if blades(sim, c) {
            let mut ai = hit(c, "Melee Stance: Light of Obliteration", tag::ELEMENTAL_BURST, Element::Hydro, t::MELEE_BURST[l]);
            ai.strike_type = StrikeType::Slash;
            ai.durability = 50.0;
            if sim.chars[c].cons >= 6 {
                st_of(sim, c).reset = true;
            }
            let ap = sim.combat.circle_on_target(PLAYER, None, 8.0);
            sim.queue_attack(ai, ap, 69, 69, vec![blast_cb(c)]);
            sim.consume_energy(c, 71);
            sim.set_cd_with_delay(c, Burst, 900, 66);
            return Ok(abil_info(table(103, &[(Attack, 102), (Skill, 102), (Jump, 102), (Swap, 101)]), 101, AnimState::Burst));
        }
        let mut ai = hit(c, "Ranged Stance: Flash of Havoc", tag::ELEMENTAL_BURST, Element::Hydro, t::BURST[l]);
        ai.strike_type = StrikeType::Pierce;
        ai.durability = 50.0;
        sim.add_task(c, |sim, &c| sim.add_energy(c, "tartaglia-ranged-burst-refund", 20.0), 4);
        let marks = cb(c, |sim, a, &c| {
            if let TargetRef::Enemy(e) = a.target {
                mark(sim, c, e);
            }
        });
        let ap = sim.combat.circle_on_target(sim.primary(), None, 6.0);
        sim.queue_attack(ai, ap, 70, 70, vec![marks]);
        sim.consume_energy(c, 3);
        sim.set_cd_with_delay(c, Burst, 900, 0);
        Ok(abil_info(table(55, &[(Attack, 54), (Dash, 54), (Jump, 54), (Swap, 53)]), 53, AnimState::Burst))
    }

    fn dash(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        sim.default_dash(c, p);
        Ok(ActionInfo::from_table(table(19, &[(Action::Skill, 3)]), 19, 3, AnimState::Dash))
    }

    fn walk(&self, _sim: &mut Sim, _c: usize, p: &Params) -> KResult<ActionInfo> {
        let f = p.get("f").copied().unwrap_or(1) as i32;
        // four frames before the skill
        Ok(ActionInfo::new(f, |_, a, &f| if a == Action::Skill { f.max(4) } else { f }, f.max(4), f, AnimState::Walk))
    }

    fn action_stam(&self, sim: &Sim, c: usize, a: Action, _p: &Params) -> f64 {
        if a == Action::Charge { 20.0 } else { sim.default_action_stam(c, a) }
    }

    fn next_queue_item_is_valid(&self, sim: &Sim, c: usize, _k: usize, a: Action, _p: &Params) -> KResult<()> {
        if a == Action::Charge && sim.player.last_action.typ != Action::Attack {
            return Err("need to use attack right before charge".into());
        }
        sim.default_next_queue_item_is_valid(c, a)
    }

    fn animation_start_delay(&self, sim: &Sim, c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" if blades(sim, c) => 12,
            "xingqiu-n0" => 9,
            _ => 0,
        }
    }
}
