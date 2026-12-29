//! Kachina (geo, polearm): Turbo Twirly slams the ground by itself, or carries her and slams with her normal attacks.
//!
//! gcsim does not have her. Multipliers are the game's, from Stellar Optimizer; the points, the pace of the slams and the
//! particles are measured by KQM; the frames of the skill and the burst are the estimates of Stellar Optimizer, the
//! frames of the spear are Yaoyao's, who moves in the same way. Radii are estimates.
//! `skill[hold=1]` calls Turbo Twirly and rides it at once; with it on the field `skill` mounts and dismounts.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackCb, Pos, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::geo::{Construct, ConstructTyp};
use crate::sim::geom::{self, Point};
use crate::sim::mods::Mod;
use crate::sim::shield::ShieldType;
use crate::sim::tables::{icd, kachina as t};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, StrikeType, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Kachina;

#[derive(Clone, Default)]
struct State {
    /// The frame Turbo Twirly was called at, −1 without it.
    twirly: i32,
    riding: bool,
    /// Since when it slams by itself or carries her: slams of an earlier time mean nothing.
    since: i32,
    /// Where the Turbo Drill Field is.
    field: Point,
}

crate::canon_struct!(State { riding, field } time { twirly, since });

const PARTICLE_ICD_KEY: &str = "kachina-particle-icd";
const FIELD_KEY: &str = "kachina-field";
const C1_ICD_KEY: &str = "kachina-c1-icd";
const C6_ICD_KEY: &str = "kachina-c6-icd";
const MAX_POINTS: f64 = 60.0;
const SLAM_COST: f64 = 10.0;
/// Points a second while she rides.
const RIDE_COST: f64 = 0.923;
const SLAM_EVERY: i32 = 120;
const FIELD_LASTS: i32 = 720;
const FIELD_RADIUS: f64 = 7.0;

const ATTACK_HITMARKS: [&[i32]; 4] = [&[13], &[11, 22], &[18], &[21]];

fn attack_frames() -> [Frames; 4] {
    let f = |hit, all, a, ch| set(set(normal_cancel(hit, all), Action::Attack, a), Action::Charge, ch);
    [f(13, 28, 22, 22), f(22, 40, 31, 34), f(18, 42, 33, 33), normal_cancel(21, 59)]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 70.0;
    ch.normal_hit_num = 4;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("kachina");
    ch.state = Box::new(State { twirly: -1, ..State::default() });
    Ok(())
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

// --- Turbo Twirly ---

fn out(sim: &Sim, c: usize) -> bool {
    state(sim, c).twirly >= 0
}

fn gain(sim: &mut Sim, c: usize, points: f64) {
    let have = sim.nightsoul(c);
    if !sim.blessed(c) {
        sim.enter_blessing(c, have, -1);
    }
    sim.change_nightsoul(c, points, MAX_POINTS);
}

/// The points are over, or Turbo Twirly is broken.
fn end(sim: &mut Sim, c: usize) {
    let src = std::mem::replace(&mut st_of(sim, c).twirly, -1);
    st_of(sim, c).riding = false;
    sim.exit_blessing(c);
    sim.clear_nightsoul(c);
    sim.destroy_construct(src);
}

fn spend(sim: &mut Sim, c: usize, points: f64) {
    sim.change_nightsoul(c, -points, MAX_POINTS);
    if sim.nightsoul(c) < 0.001 {
        end(sim, c);
    }
}

fn call(sim: &mut Sim, c: usize, ride: bool) {
    let old = state(sim, c).twirly;
    sim.destroy_construct(old);
    let src = sim.f;
    st_of(sim, c).twirly = src;
    let p = &sim.combat.player;
    let (pos, dir) = (geom::offset_point(p.pos(), pt(0.0, 1.0), p.direction), p.direction);
    // it leaves with the points, never by the time
    sim.add_construct(Construct { typ: ConstructTyp::Kachina, src, expires: src + 120 * 60, pos, dir }, true);
    if ride {
        mount(sim, c);
    } else {
        dismount(sim, c);
    }
}

fn mount(sim: &mut Sim, c: usize) {
    let now = sim.f;
    let s = st_of(sim, c);
    (s.riding, s.since) = (true, now);
    sim.queue_char_task(c, (c, At(now)), ride, 6);
}

fn dismount(sim: &mut Sim, c: usize) {
    let now = sim.f;
    let s = st_of(sim, c);
    (s.riding, s.since) = (false, now);
    sim.add_task((c, At(now)), slams, SLAM_EVERY);
}

fn goes_on(sim: &mut Sim, c: usize, since: i32) -> bool {
    let s = state(sim, c);
    if s.twirly < 0 || s.since != since {
        return false;
    }
    // a fourth construct of the party has broken it
    let whole = sim.has_construct(s.twirly);
    if !whole {
        end(sim, c);
    }
    whole
}

fn ride(sim: &mut Sim, &(c, At(since)): &(usize, At)) {
    if goes_on(sim, c, since) {
        sim.queue_char_task(c, (c, At(since)), ride, 6);
        spend(sim, c, RIDE_COST / 10.0);
    }
}

fn slams(sim: &mut Sim, &(c, At(since)): &(usize, At)) {
    if goes_on(sim, c, since) {
        slam(sim, c, false, 12);
        sim.add_task((c, At(since)), slams, SLAM_EVERY);
        spend(sim, c, SLAM_COST);
    }
}

fn slam(sim: &mut Sim, c: usize, mounted: bool, delay: i32) {
    let (abil, row) = if mounted { ("Turbo Twirly (Mounted)", 0) } else { ("Turbo Twirly (Independent)", 1) };
    let mut ai = hit(c, abil, tag::ELEMENTAL_ART, Element::Geo, t::SKILL[row][sim.chars[c].talent_skill() as usize]);
    ai.icd_tag = icd::TAG_ELEMENTAL_ART;
    ai.strike_type = StrikeType::Blunt;
    ai.use_def = true;
    ai.additional_tags = vec![tag::NIGHTSOUL];
    if sim.chars[c].ascension >= 4 {
        ai.flat_dmg = sim.char_total_def(c, false) * 0.2;
    }
    // the drill field makes the slams wider
    let r = if sim.status_duration(FIELD_KEY) > 0 { 5.0 } else { 3.5 };
    let at = if mounted { PLAYER } else { sim.primary() };
    let ap = sim.combat.circle_on_target(at, None, r);
    sim.queue_attack(ai, ap, delay, delay, vec![cb(c, particles)]);
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
        return;
    }
    sim.add_status(c, PARTICLE_ICD_KEY, 12, false);
    if sim.roll("kachina-particle", 0.67) {
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("kachina", 1.0, Element::Geo, d);
    }
}

/// C1: getting on and off gathers the shards of crystallize around.
fn gather(sim: &mut Sim, c: usize) {
    if sim.chars[c].cons >= 1 {
        while sim.pick_up_shard(None) {}
    }
}

fn c1(sim: &mut Sim, c: usize) {
    if !sim.status_active(c, C1_ICD_KEY) {
        sim.add_status(c, C1_ICD_KEY, 300, false);
        sim.add_energy(c, "kachina-c1", 3.0);
    }
}

/// C6: the shield of the active character is gone, or another one has taken its place.
fn c6(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Shield(s) = a else { return };
    if (s.target != -1 && s.target != sim.player.active as i32) || sim.status_active(c, C6_ICD_KEY) {
        return;
    }
    sim.add_status(c, C6_ICD_KEY, 300, false);
    let mut ai = hit(c, "This Time, I've Gotta Win", tag::NONE, Element::Geo, 2.0);
    ai.use_def = true;
    let ap = sim.combat.circle_on_target(PLAYER, None, 5.0);
    sim.queue_attack(ai, ap, 1, 1, vec![]);
}

/// C4: 8 % DEF for one enemy in the field, 4 % more for each of the next three.
fn c4(sim: &mut Sim, c: usize) {
    for i in 0..sim.chars.len() {
        let m = Mod::stat("kachina-c4", FIELD_LASTS, Some(st::DEFP), (c, i), |sim, &(c, i)| {
            let area = sim.combat.circle_on_target(Pos::Point(state(sim, c).field), None, FIELD_RADIUS);
            let n = sim.combat.enemies_within(&area).len().min(4);
            (n > 0 && sim.player.active == i && sim.combat.player.within(&area)).then(|| one_stat(st::DEFP, 0.04 + 0.04 * n as f64))
        });
        sim.add_mod(i, m);
    }
}

fn riding(sim: &Sim, c: usize) -> bool {
    out(sim, c) && state(sim, c).riding
}

impl Kit for Kachina {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension >= 1 {
            sim.subscribe(Ev::NightsoulBurst, "kachina-a1", c, |sim, _, &c| {
                sim.add_mod(c, Mod::stat_const("kachina-a1", 720, Some(st::GEOP), one_stat(st::GEOP, 0.2)).hitlag());
            });
        }
        // Turbo Twirly goes on by itself when she leaves
        sim.subscribe(Ev::CharacterSwap, "kachina-exit", c, |sim, a, &c| {
            if matches!(a, Args::Swap { prev, .. } if *prev == c) && riding(sim, c) {
                dismount(sim, c);
            }
        });
        if sim.chars[c].cons >= 1 {
            sim.subscribe(Ev::Shielded, "kachina-c1", c, |sim, a, &c| {
                if matches!(a, Args::Shield(s) if s.typ == ShieldType::Crystallize) {
                    c1(sim, c);
                }
            });
            sim.subscribe(Ev::LunarCrystallize, "kachina-c1", c, |sim, _, &c| c1(sim, c));
        }
        if sim.chars[c].cons >= 6 {
            sim.subscribe(Ev::ShieldBreak, "kachina-c6", c, c6);
            sim.subscribe(Ev::ShieldReplaced, "kachina-c6", c, c6);
        }
        Ok(())
    }

    fn blessing_ends(&self, sim: &mut Sim, c: usize) {
        end(sim, c);
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        match fields[0].as_str() {
            "twirly" => Ok(Value::Bool(out(sim, c))),
            "riding" => Ok(Value::Bool(riding(sim, c))),
            _ => sim.nightsoul_condition(c, fields),
        }
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if a == Action::Skill && out(sim, c) { (true, Failure::None) } else { sim.default_action_ready(c, a, p) }
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if riding(sim, c) {
            slam(sim, c, true, 26);
            spend(sim, c, SLAM_COST);
            return Ok(abil_info(table(30, &[(Action::Skill, 26), (Action::Burst, 26), (Action::Swap, 26)]), 26, AnimState::NormalAttack));
        }
        let n = sim.chars[c].normal_counter as usize;
        for (i, &h) in ATTACK_HITMARKS[n].iter().enumerate() {
            let row = [0, 1, 3, 4][n] + i;
            let mut ai = melee_hit(c, n, StrikeType::Slash, t::AUTO[row][sim.chars[c].talent_attack() as usize], [0.06, 0.06, 0.0, 0.01][n]);
            ai.can_be_defense_halted = n != 2;
            let ap = sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, 0.5)), 2.0, 270.0);
            sim.queue_attack(ai, ap, h, h, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n][ATTACK_HITMARKS[n].len() - 1]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if riding(sim, c) {
            return Err("kachina: no charged attack on Turbo Twirly".into());
        }
        let mut ai = hit(c, "Charge", tag::EXTRA, Element::Physical, t::AUTO[5][sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_EXTRA_ATTACK;
        ai.icd_group = icd::GROUP_POLE_EXTRA_ATTACK;
        ai.strike_type = StrikeType::Spear;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        ai.is_deployable = true;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.8);
        sim.queue_attack(ai, ap, 24, 24, vec![]);
        use Action::*;
        Ok(abil_info(table(55, &[(Attack, 49), (Skill, 49), (Burst, 50), (Dash, 24), (Jump, 24), (Swap, 49)]), 24, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        if out(sim, c) {
            gather(sim, c);
            if !riding(sim, c) {
                mount(sim, c);
                return Ok(abil_info(table(25, &[(Attack, 22), (Swap, 22)]), 22, AnimState::Skill));
            }
            dismount(sim, c);
            spend(sim, c, 2.0);
            return Ok(abil_info(table(20, &[(Attack, 18), (Swap, 18)]), 18, AnimState::Skill));
        }
        let hold = p.get("hold").is_some_and(|&x| x > 0);
        gain(sim, c, MAX_POINTS);
        let at = if hold { 30 } else { 20 };
        sim.queue_char_task(c, (c, hold), |sim, &(c, hold)| call(sim, c, hold), at);
        sim.set_cd_with_delay(c, Skill, 1200, at);
        Ok(if hold {
            abil_info(table(45, &[(Attack, 40), (Burst, 40), (Swap, 40)]), 40, AnimState::Skill)
        } else {
            abil_info(table(32, &[(Attack, 28), (Burst, 28), (Dash, 24), (Swap, 26)]), 24, AnimState::Skill)
        })
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        const HIT: i32 = 55;
        let mut ai = hit(c, "Time to Get Serious!", tag::ELEMENTAL_BURST, Element::Geo, t::BURST[0][sim.chars[c].talent_burst() as usize]);
        ai.strike_type = StrikeType::Blunt;
        ai.use_def = true;
        let ap = sim.combat.circle_on_target(PLAYER, None, FIELD_RADIUS);
        sim.queue_attack(ai, ap, HIT, HIT, vec![]);
        if riding(sim, c) {
            dismount(sim, c);
        }
        let field = |sim: &mut Sim, &c: &usize| {
            st_of(sim, c).field = sim.combat.player.pos();
            sim.add_global_status(FIELD_KEY, FIELD_LASTS);
            let cons = sim.chars[c].cons;
            if cons >= 4 {
                c4(sim, c);
            }
            if cons >= 2 {
                gain(sim, c, 20.0);
                if !out(sim, c) {
                    call(sim, c, false);
                }
            }
        };
        sim.add_task(c, field, HIT);
        sim.set_cd(c, Action::Burst, 1080);
        sim.consume_energy(c, 5);
        use Action::*;
        Ok(abil_info(table(95, &[(Attack, 92), (Skill, 92), (Swap, 90)]), 90, AnimState::Burst))
    }
}
