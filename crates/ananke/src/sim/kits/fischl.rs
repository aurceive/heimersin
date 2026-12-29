//! Fischl (electro, bow): Oz shoots from off the field and answers the active character's electro reactions.
//! A1 (a charged shot through Oz) is not in gcsim.

use std::collections::BTreeMap;

use super::watcher::{Watcher, watch};
use super::{PLAYER, abil_info, attack_info, hit, normal_cancel, one_stat, pt, table};
use crate::sim::action::{ActionInfo, Frames, removed_fn};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackInfo, AttackPattern, CbFn, Pos, Snapshot, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::geom::{self, Point};
use crate::sim::mods::Mod;
use crate::sim::tables::{fischl as t, icd};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, StrikeType, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Fischl;

#[derive(Clone, Default)]
struct State {
    /// Oz is out or on the way.
    oz: bool,
    oz_pos: Point,
    oz_hit: Option<(AttackInfo, Snapshot)>,
    travel: i32,
    oz_src: i32,
    tick_src: i32,
    burst_src: i32,
}

crate::canon_struct!(State { oz, oz_pos, oz_hit, travel } time { oz_src, tick_src, burst_src });

const OZ_KEY: &str = "oz-active";
const RECAST_KEY: &str = "fischl-skill-recast-cd";
const PARTICLE_ICD_KEY: &str = "fischl-particle-icd";
const A4_ICD_KEY: &str = "fischl-a4-icd";
const HEX_ATK_KEY: &str = "fischl-hexerei-atkp";
const HEX_EM_KEY: &str = "fischl-hexerei-em";
const C6_HEX_KEY: &str = "fischl-c6-hexerei";
const OZ_SPAWN: i32 = 18;
const RECAST_CD: i32 = 92;
const ATTACK_HITMARKS: [i32; 5] = [15, 11, 24, 26, 21];

static C6: Watcher = Watcher { status: OZ_KEY, icd: None, delay: "yelan-n0", every: 60, on_active: true, fire: c6_wave };

fn attack_frames() -> [Frames; 5] {
    [normal_cancel(15, 25), normal_cancel(11, 22), normal_cancel(24, 38), normal_cancel(26, 32), normal_cancel(21, 67)]
}

pub fn new(sim: &mut Sim, c: usize, p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 5;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("fischl");
    ch.is_hexerei = super::hexerei(p);
    let travel = p.get("oz_travel").copied().unwrap_or(10) as i32;
    ch.state = Box::new(State { travel, oz_src: -1, tick_src: -1, burst_src: -1, ..Default::default() });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn oz_info(c: usize, abil: String, attack_tag: u8, icd_tag: u16, mult: f64) -> AttackInfo {
    let mut ai = hit(c, abil, attack_tag, Element::Electro, mult);
    ai.icd_tag = icd_tag;
    ai.icd_group = icd::GROUP_FISCHL;
    ai.strike_type = StrikeType::Pierce;
    ai
}

/// An arrow's line at the main target.
fn arrow(sim: &Sim, from: Pos, y: f64) -> AttackPattern {
    sim.combat.box_hit(from, sim.primary(), Some(pt(0.0, y)), 0.1, 1.0)
}

fn particle_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 6, true);
        if sim.roll("fischl-particle", 0.67) {
            let d = sim.chars[c].particle_delay;
            sim.queue_particle("fischl", 1.0, Element::Electro, d);
        }
    })
}

fn spawn_oz(sim: &mut Sim, c: usize, from: &str, first_tick: i32) {
    let f = sim.f;
    let dur = if sim.chars[c].cons == 6 { 720 } else { 600 };
    let lvl = sim.chars[c].talent_skill() as usize;
    let mut ai = oz_info(c, format!("Oz ({from})"), tag::ELEMENTAL_ART, icd::TAG_ELEMENTAL_ART, t::BIRD_ATK[lvl]);
    let snap = sim.snapshot(c, &mut ai);
    let pos = geom::offset_point(sim.combat.player.pos(), pt(0.0, 1.5), sim.combat.player.direction);
    let s = st_of(sim, c);
    s.oz = true;
    s.oz_src = f;
    s.tick_src = f;
    s.oz_pos = pos;
    s.oz_hit = Some((ai, snap));
    sim.add_status(c, OZ_KEY, dur, false);
    let leave = |sim: &mut Sim, &(c, src): &(usize, At)| {
        let s = st_of(sim, c);
        if s.oz_src == src.0 {
            s.oz = false;
        }
    };
    sim.add_task((c, At(f)), leave, dur);
    sim.add_task((c, At(f)), |sim, &(c, src)| oz_tick(sim, c, src.0), first_tick);
}

fn oz_tick(sim: &mut Sim, c: usize, src: i32) {
    if st_of(sim, c).tick_src != src || !sim.status_active(c, OZ_KEY) {
        return;
    }
    let s = sim.kit_state_ref::<State>(c);
    let (pos, travel, (ai, snap)) = (s.oz_pos, s.travel, s.oz_hit.clone().expect("oz"));
    let ap = arrow(sim, Pos::Point(pos), -0.5);
    sim.queue_attack_with_snap(ai, snap, ap, travel, vec![particle_cb(c)]);
    sim.add_task((c, At(src)), |sim, &(c, src)| oz_tick(sim, c, src.0), 59);
}

fn recast(sim: &mut Sim, c: usize) -> ActionInfo {
    sim.add_status(c, RECAST_KEY, RECAST_CD, false);
    let again = |sim: &mut Sim, &c: &usize| {
        let f = sim.f;
        st_of(sim, c).tick_src = f;
        sim.add_task((c, At(f)), |sim, &(c, src)| oz_tick(sim, c, src.0), 60);
        if let Some((mut ai, _)) = st_of(sim, c).oz_hit.clone() {
            let snap = sim.snapshot(c, &mut ai);
            st_of(sim, c).oz_hit = Some((ai, snap));
        }
    };
    sim.add_task(c, again, 2);
    use Action::*;
    abil_info(table(37, &[(Attack, 36), (Burst, 35), (Dash, 4), (Jump, 5)]), 4, AnimState::Skill)
}

/// Oz of the burst comes at its end or right after a swap, whichever is first.
fn burst_oz(sim: &mut Sim, c: usize, src: i32, spawn: i32, first_tick: i32) {
    if st_of(sim, c).burst_src != src {
        return;
    }
    st_of(sim, c).burst_src = -1;
    if spawn > 0 {
        sim.add_task((c, first_tick), |sim, &(c, first)| spawn_oz(sim, c, "Burst", first), spawn);
    } else {
        spawn_oz(sim, c, "Burst", first_tick);
    }
    if sim.chars[c].cons >= 4 {
        let heal = |sim: &mut Sim, &c: &usize| {
            let hp = sim.char_max_hp(c) * 0.2;
            sim.heal(c, c, hp);
        };
        sim.add_task(c, heal, spawn + 1);
    }
}

fn hexed(sim: &Sim, c: usize) -> bool {
    sim.chars[c].is_hexerei && sim.hexerei_count() >= 2
}

fn c6_wave(sim: &mut Sim, c: usize) {
    let ai = oz_info(c, "Evernight Raven (C6)".into(), tag::ELEMENTAL_ART, icd::TAG_ELEMENTAL_ART, 0.3);
    let s = sim.kit_state_ref::<State>(c);
    let (travel, snap) = (s.travel, s.oz_hit.clone().expect("oz").1);
    let ap = arrow(sim, PLAYER, -1.0);
    sim.queue_attack_with_snap(ai, snap, ap, travel, vec![]);
    if hexed(sim, c) {
        sim.add_status(c, C6_HEX_KEY, 600, true);
    }
}

/// Bonus of the witches' circle; C6 doubles it for a while.
fn hex_bonus(sim: &Sim, c: usize, stat: usize) -> f64 {
    let base = if stat == st::EM { 90.0 } else { 0.225 };
    if sim.chars[c].cons >= 6 && sim.status_active(c, C6_HEX_KEY) { base * 2.0 } else { base }
}

fn a4_hook(sim: &mut Sim, a: &mut Args<'_>, &(c, on_core): &(usize, bool)) {
    let Args::Hit { target, atk } = a else { return };
    let active = sim.player.active;
    if target.kind() != TargetKind::Enemy && !on_core
        || atk.info.actor != active
        || !sim.status_active(c, OZ_KEY)
        || sim.status_active(active, A4_ICD_KEY)
    {
        return;
    }
    sim.add_status(active, A4_ICD_KEY, 30, true);
    let ai = oz_info(c, "Thundering Retribution (A4)".into(), tag::ELEMENTAL_ART, icd::TAG_NONE, 0.8);
    let snap = sim.kit_state_ref::<State>(c).oz_hit.clone().expect("oz").1;
    let ap = sim.combat.circle_on_target(sim.primary(), None, 0.5);
    sim.queue_attack_with_snap(ai, snap, ap, 4, vec![]);
}

impl Kit for Fischl {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension >= 4 {
            for ev in [
                Ev::Overload, Ev::ElectroCharged, Ev::LunarCharged, Ev::Superconduct, Ev::StellarConduct, Ev::SwirlElectro,
                Ev::CrystallizeElectro, Ev::Quicken, Ev::Aggravate, Ev::Hyperbloom,
            ] {
                sim.subscribe(ev, "fischl-a4", (c, ev == Ev::Hyperbloom), a4_hook);
            }
        }
        if hexed(sim, c) {
            for (stat, key) in [(st::ATKP, HEX_ATK_KEY), (st::EM, HEX_EM_KEY)] {
                for i in (0..sim.chars.len()).filter(|&i| i != c) {
                    sim.add_stat_mod(
                        i,
                        Mod::stat(key, -1, Some(stat), (c, i, stat, key), |sim, &(c, i, stat, key)| {
                            (sim.player.active == i && sim.status_active(c, key)).then(|| one_stat(stat, hex_bonus(sim, c, stat)))
                        }),
                    );
                }
            }
            for (ev, stat, key) in
                [(Ev::Overload, st::ATKP, HEX_ATK_KEY), (Ev::ElectroCharged, st::EM, HEX_EM_KEY), (Ev::LunarCharged, st::EM, HEX_EM_KEY)]
            {
                sim.subscribe(ev, "fischl-hex", (c, stat, key), |sim, a, &(c, stat, key)| {
                    let Args::Hit { target, .. } = a else { return };
                    if target.kind() == TargetKind::Enemy && sim.status_active(c, OZ_KEY) {
                        let m = Mod::stat(key, 600, Some(stat), (c, stat), |sim, &(c, stat)| Some(one_stat(stat, hex_bonus(sim, c, stat))));
                        sim.add_stat_mod(c, m.hitlag());
                    }
                });
            }
        }
        if sim.chars[c].cons >= 6 {
            watch(sim, c, &C6);
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let travel = p.get("travel").copied().unwrap_or(10) as i32;
        let hitmark = ATTACK_HITMARKS[n];
        let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Physical, t::AUTO[n][sim.chars[c].talent_attack() as usize]);
        ai.strike_type = StrikeType::Pierce;
        let ap = arrow(sim, PLAYER, -0.5);
        sim.queue_attack(ai.clone(), ap.clone(), hitmark, hitmark + travel, vec![]);
        if sim.chars[c].cons >= 1 && !sim.status_active(c, OZ_KEY) {
            ai.abil = "Gaze of the Deep (C1)".into();
            ai.mult = crate::num::num(0.22);
            ai.durability = 100.0;
            sim.queue_attack(ai, ap, hitmark, hitmark + travel, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], hitmark);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn aimed(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let get = |k, d| p.get(k).copied().unwrap_or(d);
        let lvl = sim.chars[c].talent_attack() as usize;
        let (mut ai, hitmark, len) = match get("hold", 1) {
            0 => (hit(c, "Aimed Shot", tag::EXTRA, Element::Physical, t::AIM[lvl]), 15, 25),
            1 => (hit(c, "Fully-Charged Aimed Shot", tag::EXTRA, Element::Electro, t::FULLAIM[lvl]), 86, 96),
            h => return Err(format!("invalid hold param supplied, got {h}")),
        };
        ai.strike_type = StrikeType::Pierce;
        ai.hit_weak_point = get("weakspot", 0) == 1;
        ai.hitlag_halt_frames = 7.2;
        ai.hitlag_on_headshot_only = true;
        ai.is_deployable = true;
        let ap = arrow(sim, PLAYER, -0.5);
        sim.queue_attack(ai, ap, hitmark, hitmark + get("travel", 10) as i32, vec![]);
        Ok(abil_info(table(len, &[(Action::Dash, hitmark), (Action::Jump, hitmark)]), hitmark, AnimState::Aim))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if p.get("recast").is_some_and(|&x| x != 0) && st_of(sim, c).oz && !sim.status_active(c, RECAST_KEY) {
            return Ok(recast(sim, c));
        }
        let c2 = sim.chars[c].cons >= 2;
        let mult = t::BIRD_SUM[sim.chars[c].talent_skill() as usize] + if c2 { 2.0 } else { 0.0 };
        let ai = oz_info(c, "Oz (Summon)".into(), tag::ELEMENTAL_ART, icd::TAG_NONE, mult);
        let ap = sim.combat.circle_on_target(sim.primary(), Some(pt(0.0, 1.5)), if c2 { 3.0 } else { 2.0 });
        sim.queue_attack(ai, ap, OZ_SPAWN, 38, vec![]);
        sim.set_cd(c, Action::Skill, 25 * 60 + OZ_SPAWN);
        sim.add_task(c, |sim, &c| sim.add_status(c, RECAST_KEY, RECAST_CD, false), OZ_SPAWN);
        st_of(sim, c).oz = true;
        sim.add_task(c, |sim, &c| spawn_oz(sim, c, "Skill", 64), OZ_SPAWN);
        use Action::*;
        Ok(abil_info(table(43, &[(Dash, 14), (Jump, 16), (Swap, 42)]), 14, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mult = t::BURST[sim.chars[c].talent_burst() as usize];
        let mut ai = oz_info(c, "Midnight Phantasmagoria".into(), tag::ELEMENTAL_BURST, icd::TAG_ELEMENTAL_BURST, mult);
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 150.0;
        let ap = sim.combat.circle_on_target(PLAYER, None, 0.5);
        sim.queue_attack(ai, ap, 18, 18, vec![]);
        if sim.chars[c].cons >= 4 {
            let mut ai = oz_info(c, "Her Pilgrimage of Bleak (C4)".into(), tag::ELEMENTAL_BURST, icd::TAG_ELEMENTAL_BURST, 2.22);
            ai.durability = 50.0;
            let ap = sim.combat.circle_on_target(PLAYER, None, 5.0);
            sim.queue_attack(ai, ap, 8, 8, vec![]);
        }
        sim.consume_energy(c, 6);
        sim.set_cd(c, Action::Burst, 900);
        let f = sim.f;
        let s = st_of(sim, c);
        s.oz = true;
        s.burst_src = f;
        sim.add_task((c, At(f)), |sim, &(c, src)| burst_oz(sim, c, src.0, 0, 69), 113);
        use Action::*;
        let mut r = abil_info(table(148, &[(Dash, 115), (Jump, 115), (Swap, 24)]), 24, AnimState::Burst);
        r.on_removed = Some(removed_fn((c, At(f)), |sim, next, &(c, src)| {
            if next == AnimState::Swap {
                let d = sim.player.swap_delay;
                burst_oz(sim, c, src.0, 1 + d, 63 + d);
            }
        }));
        Ok(r)
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if a == Action::Skill && st_of(sim, c).oz {
            if p.get("recast").is_some_and(|&x| x != 0) {
                let ok = !sim.status_active(c, RECAST_KEY);
                return (ok, Failure::SkillCd);
            }
            return (false, Failure::None);
        }
        sim.default_action_ready(c, a, p)
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        let s = sim.kit_state_ref::<State>(c);
        match fields[0].as_str() {
            "oz" => Ok(Value::Int(s.oz as i64)),
            "oz-source" => Ok(Value::Int(s.oz_src as i64)),
            "oz-duration" => Ok(Value::Int(sim.mod_duration(c, OZ_KEY) as i64)),
            _ => Err(format!("invalid character condition: .{}.{}", sim.chars[c].key, fields.join("."))),
        }
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 9 } else { 0 }
    }
}
