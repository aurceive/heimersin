//! Albedo (geo, sword): his flower lies on the ground and blossoms once in two seconds when anyone hits an enemy
//! in its area; the burst adds seven blossoms around it.

use std::collections::BTreeMap;
use std::f64::consts::PI;

use super::{PLAYER, abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, set, table};
use crate::num::{Num, lit};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, AttackPattern, Pos, Snapshot, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::geo::{Construct, ConstructTyp};
use crate::sim::geom::{self, Point};
use crate::sim::mods::Mod;
use crate::sim::shield::ShieldType;
use crate::sim::tables::{albedo as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Albedo;

#[derive(Clone)]
struct State {
    /// Where the flower lies, its area and the attack of its blossoms.
    flower: Option<(Point, AttackPattern, AttackInfo, Snapshot)>,
    /// Stats at the last skill: the blossoms of the burst take them.
    snap: Option<Snapshot>,
    c2_stacks: i32,
}

crate::canon_struct!(State { flower, snap, c2_stacks });

const ICD_KEY: &str = "albedo-skill-icd";
const PARTICLE_ICD_KEY: &str = "albedo-particle-icd";
const C2_KEY: &str = "albedo-c2";
const INITIAL: &str = "Abiogenesis: Solar Isotoma (Initial)";
const FLOWER_LIFE: i32 = 1800;
const FLOWER_R: f64 = 10.0;
const SKILL_HITMARK: i32 = 25;
const BURST_HITMARK: i32 = 75;
const BLOSSOMS: usize = 7;
const BLOSSOM_R: f64 = 3.0;
/// A blossom without an enemy of its own falls between these distances from the flower.
const BLOSSOM_FALL: (f64, f64) = (0.5, 9.5);
const ATTACK_HITMARKS: [i32; 5] = [12, 11, 17, 17, 27];
const ATTACK_HALT: [f64; 5] = [0.03, 0.03, 0.06, 0.09, 0.12];

fn attack_frames() -> [Frames; 5] {
    use Action::*;
    [
        set(normal_cancel(12, 23), Attack, 14),
        set(normal_cancel(11, 22), Charge, 21),
        set(normal_cancel(17, 41), Attack, 32),
        set(normal_cancel(17, 36), Attack, 34),
        normal_cancel(27, 62),
    ]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 40.0;
    ch.normal_hit_num = 5;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("albedo");
    ch.state = Box::new(State { flower: None, snap: None, c2_stacks: 0 });
    Ok(())
}

fn flower_is_on(sim: &Sim) -> bool {
    sim.count_constructs(ConstructTyp::Albedo) > 0
}

fn blossom(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Damage { target, atk, amount, .. } = a else { return };
    if !flower_is_on(sim) || sim.status_active(c, ICD_KEY) || atk.info.abil == INITIAL || *amount == 0.0 {
        return;
    }
    let Some((_, area, ai, snap)) = sim.kit_state_ref::<State>(c).flower.clone() else { return };
    if !sim.combat.base(*target).is_some_and(|b| b.within(&area)) {
        return;
    }
    sim.add_status(c, ICD_KEY, 120, false);
    let particle = cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 60, false);
        if sim.roll("albedo-particle", 0.67) {
            let d = sim.chars[c].particle_delay;
            sim.queue_particle("albedo", 1.0, Element::Geo, d);
        }
    });
    let ap = sim.combat.circle_on_target(Pos::Target(*target), None, 3.4);
    sim.queue_attack_with_snap(ai, snap, ap, 1, vec![particle]);
    if sim.chars[c].cons >= 1 {
        sim.add_energy(c, "albedo-c1", 1.2);
    }
    if sim.chars[c].cons >= 2 {
        let have = if sim.status_active(c, C2_KEY) { sim.kit_state::<State>(c).c2_stacks } else { 0 };
        sim.add_status(c, C2_KEY, 1800, true);
        sim.kit_state::<State>(c).c2_stacks = (have + 1).min(4);
    }
}

/// C4: the plunges of the active character near the flower are stronger.
fn c4(sim: &mut Sim, c: usize, src: i32) {
    if !sim.has_construct(src) || !flower_is_on(sim) {
        return;
    }
    if sim.kit_state_ref::<State>(c).flower.as_ref().is_some_and(|(_, area, ..)| sim.combat.player.within(area)) {
        let m = Mod::attack("albedo-c4", 60, (), |_, a, _, _| (a.info.attack_tag == tag::PLUNGE).then(|| one_stat(st::DMGP, 0.3)));
        sim.add_mod(sim.player.active, m.hitlag());
    }
    sim.add_task((c, At(src)), |sim, &(c, At(src))| c4(sim, c, src), 18);
}

/// C6: the active character under a crystallize shield near the flower deals more damage.
fn c6(sim: &mut Sim, c: usize, src: i32) {
    if !sim.has_construct(src) || !flower_is_on(sim) {
        return;
    }
    let near = sim.kit_state_ref::<State>(c).flower.as_ref().is_some_and(|(_, area, ..)| sim.combat.player.within(area));
    if near && sim.has_shield(ShieldType::Crystallize) {
        let m = Mod::stat_const("albedo-c6", 60, Some(st::DMGP), one_stat(st::DMGP, 0.17));
        sim.add_mod(sim.player.active, m);
    }
    sim.add_task((c, At(src)), |sim, &(c, At(src))| c6(sim, c, src), 18);
}

/// The share of the ring where blossoms fall that is within `reach` of a point `d` away from its center.
fn fall_share(d: f64, reach: f64) -> f64 {
    let (hole, r) = BLOSSOM_FALL;
    let common = if d + reach <= r {
        PI * reach * reach
    } else if d + r <= reach {
        PI * r * r
    } else if d >= r + reach {
        0.0
    } else {
        let part = |a: f64, b: f64| {
            let x = (d * d + a * a - b * b) / (2.0 * d);
            a * a * (x / a).acos() - x * (a * a - x * x).sqrt()
        };
        part(r, reach) + part(reach, r)
    };
    let common = if d + hole <= reach { common - PI * hole * hole } else { common };
    common / (PI * (r * r - hole * hole))
}

/// The blossoms of the burst: one for every enemy near the flower, the rest fall anywhere around it.
fn blossoms(sim: &mut Sim, c: usize, ai: &AttackInfo) {
    let s = sim.kit_state_ref::<State>(c);
    let (Some((center, area, ..)), Some(snap)) = (s.flower.clone(), s.snap.clone()) else { return };
    let near = sim.combat.enemies_within(&area);
    let mut own = vec![0; near.len()];
    for (i, &e) in near.iter().enumerate() {
        let j = sim.roll_intn(i + 1);
        own[i] = own[j];
        own[j] = e;
    }
    for k in 0..BLOSSOMS {
        let delay = 70 + 5 * k as i32;
        let at = match (own.get(k), sim.flags.fixed_rand) {
            (Some(&e), _) => sim.combat.enemies[e].base.pos(),
            // with a constant dice gcsim always draws the same point
            (None, Some(x)) => {
                let v = 2.0 * x - 1.0;
                let dir = if v == 0.0 { pt(0.0, 1.0) } else { pt(v, v).normalize() };
                let (a, b) = BLOSSOM_FALL;
                let r = (a * a + x * (b * b - a * a)).sqrt();
                center.add(pt(dir.x * r, dir.y * r))
            }
            // no point is drawn: every enemy is reached with the chance that a random point gives
            (None, None) => {
                for e in 0..sim.combat.enemies.len() {
                    let b = &sim.combat.enemies[e].base;
                    let (key, p) = (b.key, fall_share(b.pos().dist(center), BLOSSOM_R + b.hitbox.r));
                    if sim.roll("albedo-blossom", p) {
                        let ap = sim.combat.single_target(key);
                        sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap, delay, vec![]);
                    }
                }
                continue;
            }
        };
        let ap = sim.combat.circle_on_target(Pos::Point(at), None, BLOSSOM_R);
        sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap, delay, vec![]);
    }
}

/// C2: every stack adds 30 % of his defense to the burst.
fn c2_damage(sim: &Sim, c: usize, stacks: i32) -> Num {
    if stacks > 0 { sim.char_total_def(c, false) * (stacks as f64 * 0.3) } else { lit(0.0) }
}

impl Kit for Albedo {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::EnemyDamage, "albedo-skill", c, blossom);
        if sim.flags.damage_mode && sim.chars[c].ascension >= 1 {
            let m = Mod::attack("albedo-a1", -1, (), |sim, atk, t, _| {
                let TargetRef::Enemy(i) = t else { return None };
                let e = &sim.combat.enemies[i];
                (atk.info.attack_tag == tag::ELEMENTAL_ART && atk.info.abil != INITIAL && e.hp / e.max_hp < 0.5)
                    .then(|| one_stat(st::DMGP, 0.25))
            });
            sim.add_mod(c, m);
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let ai = melee_hit(c, n, StrikeType::Slash, t::ATTACK[n][sim.chars[c].talent_attack() as usize], ATTACK_HALT[n]);
        let ap = match n {
            0 => sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.8)), 1.6),
            1 => sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, 0.1)), 2.0, 180.0),
            2 => sim.combat.box_on_target(PLAYER, Some(pt(0.0, -0.2)), 3.0, 2.6),
            3 => sim.combat.box_on_target(PLAYER, Some(pt(0.0, 0.1)), 1.5, 3.7),
            _ => sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.8)), 2.0),
        };
        sim.queue_attack(ai, ap, ATTACK_HITMARKS[n], ATTACK_HITMARKS[n], vec![]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_attack() as usize;
        for (i, mult) in t::CHARGE.iter().enumerate() {
            // the tag of a normal attack, as in gcsim
            let mut ai = hit(c, format!("Charge {i}"), tag::NORMAL, Element::Physical, mult[lvl]);
            ai.icd_tag = icd::TAG_NORMAL_ATTACK;
            ai.strike_type = StrikeType::Slash;
            let ap = sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, 0.3)), 2.2, 270.0);
            sim.queue_attack(ai, ap, 20, 20, vec![]);
        }
        use Action::*;
        let f = table(56, &[(Skill, 34), (Burst, 34), (Dash, 20), (Jump, 20), (Swap, 33)]);
        Ok(abil_info(f, 20, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_skill() as usize;
        let mut ai = hit(c, INITIAL, tag::ELEMENTAL_ART, Element::Geo, t::SKILL[lvl]);
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 50.0;
        let snap = sim.snapshot(c, &mut ai);
        let dir = sim.combat.player.direction;
        let pos = geom::offset_point(sim.combat.player.pos(), pt(0.0, 3.0), dir);
        let ap = sim.combat.circle_on_target(Pos::Point(pos), None, 5.0);
        sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap, SKILL_HITMARK, vec![]);
        ai.abil = "Abiogenesis: Solar Isotoma (Tick)".into();
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        ai.mult = lit(t::SKILL_TICK[lvl]);
        ai.use_def = true;
        let tick = sim.snapshot(c, &mut ai);
        let area = sim.combat.circle_on_target(Pos::Point(pos), None, FLOWER_R);
        let s = sim.kit_state::<State>(c);
        s.snap = Some(snap);
        s.flower = Some((pos, area, ai, tick));
        sim.add_task(
            (c, pos, dir),
            |sim, &(c, pos, dir)| {
                let src = sim.f;
                sim.add_construct(Construct { typ: ConstructTyp::Albedo, src, expires: src + FLOWER_LIFE, pos, dir }, true);
                sim.delete_mod(c, ICD_KEY);
                if sim.chars[c].cons >= 4 {
                    sim.add_task((c, At(src)), |sim, &(c, At(src))| c4(sim, c, src), 18);
                }
                if sim.chars[c].cons >= 6 {
                    sim.add_task((c, At(src)), |sim, &(c, At(src))| c6(sim, c, src), 18);
                }
            },
            SKILL_HITMARK,
        );
        sim.set_cd_with_delay(c, Action::Skill, 240, 23);
        use Action::*;
        Ok(abil_info(table(33, &[(Attack, 32), (Dash, 29), (Jump, 28), (Swap, 31)]), SKILL_HITMARK, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Rite of Progeniture: Tectonic Tide", tag::ELEMENTAL_BURST, Element::Geo, t::BURST[sim.chars[c].talent_burst() as usize]);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 100.0;
        let mut stacks = 0;
        if sim.chars[c].cons >= 2 && sim.status_active(c, C2_KEY) {
            stacks = std::mem::take(&mut sim.kit_state::<State>(c).c2_stacks);
        }
        ai.flat_dmg = c2_damage(sim, c, stacks);
        let ap = sim.combat.circle_on_target_fan(PLAYER, None, 8.0, 120.0);
        sim.queue_attack(ai.clone(), ap, BURST_HITMARK, BURST_HITMARK, vec![]);
        sim.add_task(
            (c, stacks, ai),
            |sim, (c, stacks, ai)| {
                let (c, mut ai) = (*c, ai.clone());
                if sim.chars[c].ascension >= 4 {
                    for i in 0..sim.chars.len() {
                        sim.add_mod(i, Mod::stat_const("albedo-a4", 600, Some(st::EM), one_stat(st::EM, 125.0)).hitlag());
                    }
                }
                if !flower_is_on(sim) {
                    return;
                }
                ai.abil = "Rite of Progeniture: Tectonic Tide (Blossom)".into();
                ai.poise_dmg = 30.0;
                ai.mult = lit(t::BURST_PER_BLOOM[sim.chars[c].talent_burst() as usize]);
                ai.flat_dmg = c2_damage(sim, c, *stacks);
                blossoms(sim, c, &ai);
            },
            BURST_HITMARK,
        );
        sim.set_cd_with_delay(c, Action::Burst, 720, 74);
        sim.consume_energy(c, 77);
        use Action::*;
        Ok(abil_info(table(96, &[(Dash, 95), (Jump, 94), (Swap, 93)]), 93, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 9 } else { 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The share of the ring by its formula and by a fine grid.
    #[test]
    fn share_of_the_ring() {
        for (d, reach) in [(0.6, 5.0), (3.0, 1.0), (5.0, 5.0), (8.0, 4.5), (15.0, 5.0)] {
            let (mut all, mut near) = (0.0, 0.0);
            for i in -500..500 {
                for j in -500..500 {
                    let (x, y) = (0.02 * i as f64 + 0.01, 0.02 * j as f64 + 0.01);
                    let r = x.hypot(y);
                    if (BLOSSOM_FALL.0..=BLOSSOM_FALL.1).contains(&r) {
                        all += 1.0;
                        near += ((x - d).hypot(y) <= reach) as i32 as f64;
                    }
                }
            }
            let p = fall_share(d, reach);
            // the hole in the middle is counted roughly when the reach cuts it
            assert!((p - near / all).abs() < 0.003, "{d} {reach}: {p} {}", near / all);
        }
    }
}
