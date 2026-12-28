//! Kinich (dendro, claymore): under his skill he circles the enemy on a rope; loop shots gather points of nightsoul, and
//! twenty of them are spent on the Scalespiker Cannon.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, abil_info_offset, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, set, table};
use crate::num::{Num, num};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackCb, AttackInfo, CbFn, Pos, Snapshot, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, kinich as t};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Kinich;

#[derive(Clone, Default)]
struct State {
    /// The blessing and the burst that run now, by the frame they began (−1 — none).
    blessing: i32,
    ajaw: i32,
    /// Where he is on the circle, in degrees, and the blind spot of the enemy.
    angle: f64,
    spot: Option<f64>,
    /// The blessing has yet to give particles, and C2 has yet to widen a cannon.
    particles: bool,
    c2_waits: bool,
    a4: i32,
}

crate::canon_struct!(State { angle, spot, particles, c2_waits, a4 } time { blessing, ajaw });

const DESOLATION_KEY: &str = "desolation";
const A1_ICD_KEY: &str = "a1-icd";
const A4_KEY: &str = "hunters-experience";
const BURST_KEY: &str = "ajaw";
const C4_ICD_KEY: &str = "kinich-c4-icd-key";

const MAX_POINTS: f64 = 20.0;
/// Degrees of one loop shot, degrees per frame, and half of the blind spot.
const STEP: f64 = 70.0;
const SPEED: f64 = 70.0 / 40.0;
const SPOT_HALF: f64 = 35.0;
const SHOT_HITMARKS: [[i32; 2]; 2] = [[30, 38], [31, 38]];
const SHOT_CANCELS: [i32; 2] = [26, 21];
const CHARGE_HITMARKS: [i32; 3] = [71, 95, 119];

fn attack_frames() -> [Frames; 3] {
    let f = |hit, all, attack| set(normal_cancel(hit, all), Action::Attack, attack);
    [f(21, 47, 30), f(22, 48, 41), f(44, 79, 75)]
}

fn shot_frames(n: usize) -> Frames {
    use Action::*;
    let v: [&[(Action, i32)]; 2] = [
        &[(Attack, 40), (Skill, 33), (Burst, 35), (Dash, 26), (Jump, 32), (Walk, 50)],
        &[(Attack, 40), (Skill, 33), (Burst, 32), (Dash, 21), (Jump, 34), (Walk, 51)],
    ];
    table(53, v[n])
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 70.0;
    ch.normal_hit_num = 3;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("kinich");
    ch.state = Box::new(State { blessing: -1, ajaw: -1, ..Default::default() });
    Ok(())
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

// --- the circle ---

fn around(a: f64) -> f64 {
    a.rem_euclid(360.0)
}

/// The same angle from −180 to 180.
fn turn(a: f64) -> f64 {
    around(a + 180.0) - 180.0
}

/// The edge of the blind spot the next loop shot in this direction (1 or −1) goes over.
fn crosses(s: &State, dir: f64) -> Option<f64> {
    let spot = s.spot?;
    let (from, to) = (around(s.angle), around(s.angle + dir * STEP));
    let (near, far) = (around(spot - dir * SPOT_HALF), around(spot + dir * SPOT_HALF));
    let (low, high) = if dir < 0.0 { (to, from) } else { (from, to) };
    let inside = |a: f64| if low < high { a >= low && a <= high } else { a >= low || a <= high };
    [near, far].into_iter().find(|&a| inside(a))
}

fn new_spot(sim: &mut Sim, &c: &usize) {
    let side = sim.roll_intn(2) as f64 * 2.0 - 1.0;
    let s = st_of(sim, c);
    s.spot = Some(around(s.angle + side * 90.0));
}

// --- the blessing ---

fn enter(sim: &mut Sim, &c: &usize) {
    let src = sim.f;
    let s = st_of(sim, c);
    (s.blessing, s.particles, s.c2_waits) = (src, true, true);
    sim.enter_blessing(c, 0.0, 610);
    sim.set_cd(c, Action::Skill, 18 * 60);
    sim.add_task((c, At(src)), points_with_time, 30);
    sim.add_task(c, new_spot, 21);
}

fn exit(sim: &mut Sim, c: usize) {
    sim.clear_nightsoul(c);
    sim.exit_blessing(c);
    let s = st_of(sim, c);
    (s.blessing, s.spot) = (-1, None);
    sim.chars[c].reset_normal_counter();
    for e in 0..sim.combat.enemies.len() {
        sim.enemy_delete_status(e, DESOLATION_KEY);
    }
}

fn points_with_time(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    if state(sim, c).blessing == src {
        sim.change_nightsoul(c, 1.0, MAX_POINTS);
        sim.add_task((c, At(src)), points_with_time, 30);
    }
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && std::mem::take(&mut st_of(sim, c).particles) {
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("kinich", 5.0, Element::Dendro, d);
    }
}

// --- passives and constellations ---

/// A1 marks those he hits: burning and burgeon on them then give points.
fn a1_mark(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    let TargetRef::Enemy(e) = a.target else { return };
    if sim.chars[c].ascension >= 1 && sim.blessed(c) {
        sim.enemy_add_status(e, DESOLATION_KEY, 720, true);
    }
}

fn a4_bonus(sim: &mut Sim, c: usize) -> Num {
    if sim.chars[c].ascension < 4 {
        return num(0.0);
    }
    let stacks = std::mem::take(&mut st_of(sim, c).a4);
    sim.delete_mod(c, A4_KEY);
    sim.char_total_atk(c) * 3.2 * stacks as f64
}

fn c2_shred(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    let TargetRef::Enemy(e) = a.target else { return };
    if sim.chars[c].cons >= 2 && a.damage != 0.0 {
        sim.enemy_add_resist_mod(e, "kinich-c2", 360, true, Element::Dendro, -0.3);
    }
}

fn c4(sim: &mut Sim, &c: &usize) {
    if sim.chars[c].cons < 4 || sim.status_active(c, C4_ICD_KEY) {
        return;
    }
    sim.add_status(c, C4_ICD_KEY, 168, true);
    sim.add_energy(c, "kinich-c4", 5.0);
    let m = Mod::attack("kinich-c4-dmgp", -1, (), |_, a, _, _| (a.info.attack_tag == tag::ELEMENTAL_BURST).then(|| one_stat(st::DMGP, 0.7)));
    sim.add_mod(c, m);
}

fn hit_cbs(c: usize) -> Vec<Option<CbFn>> {
    vec![cb(c, a1_mark), cb(c, c2_shred)]
}

// --- under the skill ---

/// `direction`: 1 or −1, −1 without it as in gcsim. 0 is ours: towards the blind spot, as a player would go.
fn loop_shot(sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
    let n = sim.chars[c].normal_counter as usize;
    let mut ai = hit(c, format!("Loop Shot {n}"), tag::ELEMENTAL_ART, Element::Dendro, t::LOOP_SHOT[sim.chars[c].talent_skill() as usize]);
    ai.additional_tags = vec![tag::NIGHTSOUL];
    ai.icd_tag = icd::TAG_KINICH_LOOP_SHOT;
    ai.icd_group = icd::GROUP_KINICH_LOOP_SHOT;
    ai.ignore_infusion = true;
    sim.change_nightsoul(c, 3.0, MAX_POINTS);
    let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.5);
    for h in SHOT_HITMARKS[n] {
        sim.queue_attack(ai.clone(), ap.clone(), h, h, hit_cbs(c));
    }
    sim.add_task(c, c4, SHOT_HITMARKS[n][0]);

    let s = state(sim, c);
    let dir = match p.get("direction").copied().unwrap_or(-1) {
        x @ (1 | -1) => x as f64,
        0 => s.spot.map_or(-1.0, |spot| if turn(spot - s.angle) > 0.0 { 1.0 } else { -1.0 }),
        x => return Err(format!("kinich: wrong value of direction: {x}, should be 1 or -1")),
    };
    if let Some(edge) = crosses(s, dir) {
        let after = (turn(edge - s.angle).abs() / SPEED) as i32;
        let found = |sim: &mut Sim, &c: &usize| {
            sim.change_nightsoul(c, 4.0, MAX_POINTS);
            st_of(sim, c).spot = None;
        };
        sim.queue_char_task(c, c, found, after);
    }
    let go = |sim: &mut Sim, &(c, dir): &(usize, f64)| {
        let s = st_of(sim, c);
        s.angle = around(s.angle + dir * STEP);
    };
    sim.queue_char_task(c, (c, dir), go, SHOT_CANCELS[n]);
    // loop shots have a count of their own, but any other action resets both
    sim.chars[c].normal_counter = 1 - n as i64;
    Ok(abil_info(shot_frames(n), SHOT_CANCELS[n], AnimState::NormalAttack))
}

fn cannon(sim: &mut Sim, c: usize, p: &Params) -> ActionInfo {
    let get = |k: &str, d: i64| p.get(k).copied().unwrap_or(d) as i32;
    let hold = get("hold", 0).clamp(0, 181);
    let (travel, c6_travel) = (get("travel", 12), get("c6_travel", 50));
    let (release, spot_after, wait) = if hold > 0 { (17, 30, hold - 1) } else { (35, 5, 0) };

    let mut ai = hit(c, "Scalespiker Cannon", tag::ELEMENTAL_ART, Element::Dendro, t::SCALESPIKER_CANNON[sim.chars[c].talent_skill() as usize]);
    ai.additional_tags = vec![tag::NIGHTSOUL, tag::KINICH_CANNON];
    ai.icd_tag = icd::TAG_KINICH_SCALESPIKER_CANNON;
    ai.icd_group = icd::GROUP_KINICH_SCALESPIKER_CANNON;
    ai.flat_dmg = a4_bonus(sim, c);
    let target = sim.primary();
    let shoot = |sim: &mut Sim, (c, ai, target, spot_after, travel, c6_travel): &(usize, AttackInfo, Pos, i32, i32, i32)| {
        let (c, mut ai) = (*c, ai.clone());
        let points = sim.nightsoul(c);
        sim.change_nightsoul(c, -points, MAX_POINTS);
        let snap = sim.snapshot(c, &mut ai);
        sim.add_task(c, new_spot, *spot_after);
        sim.add_task((c, ai, snap, *target, *c6_travel), cannon_lands, *travel);
    };
    sim.queue_char_task(c, (c, ai, target, spot_after, travel, c6_travel), shoot, release + wait + 1);
    use Action::*;
    let f = table(65, &[(Attack, 24), (Burst, 24), (Dash, 32), (Jump, 32), (Walk, 36)]);
    // gcsim gives 100 frames, not 65, to the actions without a number of their own
    let f = [Skill, Charge, LowPlunge, HighPlunge, Aim, Invalid].into_iter().fold(f, |f, a| set(f, a, 100));
    abil_info_offset(f, 24, release + wait, AnimState::Skill)
}

type Cannon = (usize, AttackInfo, Snapshot, Pos, i32);

fn cannon_lands(sim: &mut Sim, (c, ai, snap, target, c6_travel): &Cannon) {
    let (c, mut snap, mut r) = (*c, snap.clone(), 3.0);
    if sim.chars[c].cons >= 2 && std::mem::take(&mut st_of(sim, c).c2_waits) {
        r = 5.0;
        snap.stats[st::DMGP] += 1.0;
    }
    let ap = sim.combat.circle_on_target(*target, None, r);
    let cbs = || std::iter::once(cb(c, particles)).chain(hit_cbs(c)).collect();
    sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap.clone(), 0, cbs());
    c4(sim, &c);
    if sim.chars[c].cons < 6 {
        return;
    }
    // C6: one more shot, at another enemy nearby if there is one
    let mut ai = ai.clone();
    ai.abil = "Scalespiker Cannon (C6)".into();
    ai.mult = num(7.0);
    let others: Vec<TargetRef> = sim.combat.enemies_within(&ap).into_iter().map(TargetRef::Enemy).filter(|e| !matches!(target, Pos::Target(t) if t == e)).collect();
    let next = match others.len() {
        0 => *target,
        1 => Pos::Target(others[0]),
        n => Pos::Target(others[sim.roll_intn(n)]),
    };
    let ap = sim.combat.circle_on_target(next, None, r);
    sim.queue_attack_with_snap(ai, snap, ap, *c6_travel, cbs());
}

/// Ajaw breathes six times.
fn breath(sim: &mut Sim, &(c, At(src), step): &(usize, At, i32)) {
    if state(sim, c).ajaw != src || !sim.status_active(c, BURST_KEY) {
        return;
    }
    if step == 7 {
        sim.delete_mod(c, BURST_KEY);
        return;
    }
    let mut ai = burst_hit(sim, c, "Hail to the Almighty Dragonlord (Dragon Breath DMG)", t::DRAGON_BREATH);
    ai.hitlag_factor = 0.05;
    ai.is_deployable = true;
    let ap = sim.combat.box_hit(sim.primary(), sim.primary(), None, 1.0, 10.0);
    sim.queue_attack(ai, ap, 0, 0, vec![]);
    let next = [145, 150][sim.roll_intn(2)];
    sim.add_task((c, At(src), step + 1), breath, next);
}

fn burst_hit(sim: &Sim, c: usize, abil: &str, mult: &[f64]) -> AttackInfo {
    let mut ai = hit(c, abil, tag::ELEMENTAL_BURST, Element::Dendro, mult[sim.chars[c].talent_burst() as usize]);
    ai.additional_tags = vec![tag::NIGHTSOUL];
    ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
    ai
}

impl Kit for Kinich {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension >= 1 {
            sim.subscribe(Ev::EnemyDamage, "kinich-a1", c, |sim, a, &c| {
                let Args::Damage { target: TargetRef::Enemy(e), atk, .. } = a else { return };
                if matches!(atk.info.attack_tag, tag::BURNING | tag::BURGEON)
                    && sim.combat.enemies[*e].status_active(DESOLATION_KEY, sim.f)
                    && !sim.status_active(c, A1_ICD_KEY)
                {
                    sim.change_nightsoul(c, 7.0, MAX_POINTS);
                    sim.add_status(c, A1_ICD_KEY, 48, false);
                }
            });
        }
        if sim.chars[c].ascension >= 4 {
            sim.subscribe(Ev::NightsoulBurst, "kinich-a4", c, |sim, _, &c| {
                sim.add_status(c, A4_KEY, 900, true);
                let s = st_of(sim, c);
                s.a4 = (s.a4 + 1).min(2);
            });
        }
        if sim.chars[c].cons >= 1 {
            let m = Mod::attack("kinich-c1", -1, (), |_, a, _, _| a.info.additional_tags.contains(&tag::KINICH_CANNON).then(|| one_stat(st::CD, 1.0)));
            sim.add_mod(c, m);
        }
        c4(sim, &c);
        sim.subscribe(Ev::CharacterSwap, "kinich-exit", c, |sim, _, &c| {
            if sim.blessed(c) {
                exit(sim, c);
            }
        });
        Ok(())
    }

    /// Under the skill it is ready again as soon as there are points for the cannon; gcsim stops with an error without them.
    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if a == Action::Skill && sim.blessed(c) {
            return if sim.nightsoul(c) == MAX_POINTS { (true, Failure::None) } else { (false, Failure::SkillCd) };
        }
        sim.default_action_ready(c, a, p)
    }

    fn next_queue_item_is_valid(&self, sim: &Sim, c: usize, _k: usize, a: Action, _p: &Params) -> KResult<()> {
        if sim.blessed(c) && matches!(a, Action::Charge | Action::LowPlunge | Action::HighPlunge) {
            return Err("need to use attack right before charge".into());
        }
        sim.default_next_queue_item_is_valid(c, a)
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if sim.blessed(c) {
            return loop_shot(sim, c, p);
        }
        let n = sim.chars[c].normal_counter as usize;
        // hitmark, hitlag, poise, offset, box
        let (h, halt, poise, y, (w, l)) = [(21, 0.06, 131.0, -0.7, (3.0, 3.0)), (22, 0.09, 117.0, -1.0, (2.0, 3.9)), (44, 0.12, 160.0, 0.0, (2.2, 4.3))][n];
        let mut ai = melee_hit(c, n, StrikeType::Blunt, t::ATTACK[n][sim.chars[c].talent_attack() as usize], halt);
        ai.poise_dmg = poise;
        let ap = sim.box_on_player(Some(pt(0.0, y)), w, l);
        sim.queue_attack(ai, ap, h, h, vec![]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        for (i, h) in CHARGE_HITMARKS.into_iter().enumerate() {
            let mut ai = hit(c, format!("Charge {i}"), tag::EXTRA, Element::Physical, t::CHARGE[sim.chars[c].talent_attack() as usize]);
            ai.icd_tag = icd::TAG_NORMAL_ATTACK;
            ai.strike_type = StrikeType::Blunt;
            ai.poise_dmg = 40.0;
            ai.hitlag_factor = 0.01;
            ai.hitlag_halt_frames = 0.6;
            let ap = sim.box_on_player(Some(pt(0.0, 0.45)), 3.0, 5.0);
            sim.queue_attack(ai, ap, h, h, vec![]);
        }
        use Action::*;
        let h = CHARGE_HITMARKS[0];
        Ok(abil_info(table(87, &[(Dash, h), (Jump, h), (Swap, h)]), h, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if sim.blessed(c) {
            return Ok(cannon(sim, c, p));
        }
        let hold = p.get("hold").copied().unwrap_or(0).clamp(0, 301) as i32;
        let wait = (hold - 1).max(0);
        sim.add_task(c, enter, 9 + wait);
        use Action::*;
        Ok(abil_info_offset(table(42, &[(Attack, 29), (Burst, 27), (Walk, 41)]), 27, wait, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let src = sim.f;
        st_of(sim, c).ajaw = src;
        sim.add_status(c, BURST_KEY, 15 * 60 + 161, false);
        let left = sim.blessing_left(c);
        if sim.blessed(c) && left > 0 {
            sim.set_blessing_time(c, left + 102);
        }
        let ai = burst_hit(sim, c, "Hail to the Almighty Dragonlord (Skill DMG)", t::BURST);
        let ap = sim.combat.circle_on_target(sim.primary(), None, 4.0);
        sim.queue_attack(ai, ap, 161, 161, vec![]);
        sim.add_task((c, At(src), 1), breath, 253);
        sim.consume_energy(c, 5);
        sim.set_cd_with_delay(c, Action::Burst, 18 * 60, 1);
        use Action::*;
        Ok(abil_info(table(126, &[(Attack, 125), (Dash, 124)]), 124, AnimState::Burst))
    }

    fn blessing_ends(&self, sim: &mut Sim, c: usize) {
        exit(sim, c);
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        match fields[0].as_str() {
            "nightsoul" => sim.nightsoul_condition(c, fields),
            "blind_spot" => {
                let s = state(sim, c);
                Ok(s.spot.map_or(Value::Int(0), |spot| Value::Float(turn(spot - s.angle).signum())))
            }
            _ => Err(format!("invalid character condition: .{}.{}", sim.chars[c].key, fields.join("."))),
        }
    }

    fn animation_start_delay(&self, sim: &Sim, c: usize, k: &str) -> i32 {
        if sim.blessed(c) {
            return SHOT_CANCELS[0];
        }
        if k == "xingqiu-n0" { 17 } else { 18 }
    }
}
