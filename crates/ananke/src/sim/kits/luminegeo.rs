//! Traveler (geo, sword): the skill drops a meteorite, the burst raises four walls around the character. No plunging
//! attacks: gcsim has none.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, hit, one_stat, pt, table, traveler};
use crate::sim::action::ActionInfo;
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, Pos, cb};
use crate::sim::data::At;
use crate::sim::geo::{Construct, ConstructTyp};
use crate::sim::geom::{Point, degrees_to_dir, offset_point};
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, luminegeo as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct LumineGeo;

#[derive(Clone, Default)]
struct State {
    /// The skill whose particles have already come.
    paid: i32,
    /// C4: the burst that gives energy and the enemies it has hit.
    burst: i32,
    hit: Vec<usize>,
}

crate::canon_struct!(State { hit } time { paid, burst });

/// How far the walls stand from the character.
const WALLS: [(f64, (f64, f64)); 4] = [(22.5, (2.75, 6.67)), (112.5, (2.75, -6.67)), (202.5, (-2.75, -6.67)), (292.5, (-2.75, 6.67))];

pub fn new(sim: &mut Sim, c: usize, p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 5;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("luminegeo");
    ch.state = Box::new(State { paid: -1, burst: -1, hit: vec![] });
    traveler::story(sim, c, p);
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn meteorite(sim: &Sim, c: usize, abil: &str) -> AttackInfo {
    let mut ai = hit(c, abil, tag::ELEMENTAL_ART, Element::Geo, t::SKILL[sim.chars[c].talent_skill() as usize]);
    ai.icd_tag = icd::TAG_ELEMENTAL_ART;
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = 133.2;
    ai.durability = 50.0;
    ai.hitlag_factor = 0.05;
    ai.hitlag_halt_frames = 0.05 * 60.0;
    ai.can_be_defense_halted = true;
    ai.is_deployable = true;
    ai
}

/// C2: the meteorite blows up when it goes.
pub fn stone_broke(sim: &mut Sim, at: Point) {
    let Some(c) = sim.char_index("luminegeo") else { return };
    if sim.chars[c].cons >= 2 {
        let ai = meteorite(sim, c, "Rockcore Meltdown");
        let ap = sim.combat.circle_on_target(Pos::Point(at), None, 3.0);
        sim.queue_attack(ai, ap, 0, 0, vec![]);
    }
}

/// C1: crit rate inside the walls, once a second; `at` — where the burst was cast, `left` — how many times more.
fn c1(sim: &mut Sim, &(at, left): &(Point, i32)) {
    if left == 0 || sim.count_constructs(ConstructTyp::TravelerWall) == 0 {
        return;
    }
    let area = sim.combat.circle_on_target(Pos::Point(at), None, 7.0);
    if sim.combat.player.within(&area) {
        let who = sim.player.active;
        sim.add_mod(who, Mod::stat_const("geo-traveler-c1", 120, Some(st::CR), one_stat(st::CR, 0.1)).hitlag());
    }
    sim.add_task((at, left - 1), c1, 60);
}

fn raise_walls(sim: &mut Sim, &(c, walls): &(usize, usize)) {
    let (cons, src) = (sim.chars[c].cons, sim.f);
    let (at, dir) = (sim.combat.player.pos(), sim.combat.player.direction);
    let secs = if cons >= 6 { 20 } else { 15 };
    if cons >= 1 {
        sim.add_task((at, secs), c1, 60);
    }
    for &(angle, (x, y)) in &WALLS[..walls] {
        let pos = offset_point(at, pt(x, y), dir);
        let dir = degrees_to_dir(angle).rotate(dir);
        sim.add_construct(Construct { typ: ConstructTyp::TravelerWall, src, expires: src + secs * 60, pos, dir }, false);
    }
}

impl Kit for LumineGeo {
    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let last = sim.chars[c].normal_counter == 4;
        let r = traveler::attack(sim, c, t::ATTACK, |_| {});
        if last && sim.chars[c].ascension >= 4 {
            let mut ai = hit(c, "Frenzied Rockslide (A4)", tag::NORMAL, Element::Geo, 0.6);
            ai.strike_type = StrikeType::Blunt;
            ai.poise_dmg = 13.5;
            let slide = |sim: &mut Sim, ai: &AttackInfo| {
                let ap = sim.circle_on_player(Some(pt(0.0, 1.2)), 2.4);
                sim.queue_attack(ai.clone(), ap, 0, 0, vec![]);
            };
            sim.queue_char_task(c, ai, slide, 20);
        }
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        Ok(traveler::charge(sim, c, t::CHARGE[1], |_| {}))
    }

    /// `short_hold=1` strikes sooner, `no_meteorite=1` leaves no meteorite behind.
    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        let on = |k| p.get(k).copied().unwrap_or(0) > 0;
        let (h, cd_start, queue, f) = if on("short_hold") {
            (29, 25, 31, table(54, &[(Dash, 31), (Jump, 32), (Swap, 40)]))
        } else {
            (62, 23, 23, table(80, &[(Attack, 79), (Dash, 23), (Jump, 24), (Swap, 65)]))
        };
        let (at, dir) = (sim.combat.pos_of(sim.primary()), sim.combat.player.direction);
        let ap = sim.combat.circle_on_target(Pos::Point(at), None, 3.0);
        let particles = cb((c, At(sim.f)), |sim, a, &(c, At(cast))| {
            if a.target.kind() == TargetKind::Enemy && std::mem::replace(&mut st_of(sim, c).paid, cast) != cast {
                let n = if sim.roll("luminegeo-particle", 0.33) { 4.0 } else { 3.0 };
                let d = sim.chars[c].particle_delay;
                sim.queue_particle("luminegeo", n, Element::Geo, d);
            }
        });
        let ai = meteorite(sim, c, "Starfell Sword");
        sim.queue_attack(ai, ap, 24, h, vec![particles]);
        if !on("no_meteorite") {
            let stand = |sim: &mut Sim, &(c, at, dir): &(usize, Point, Point)| {
                let src = sim.f;
                let expires = src + if sim.chars[c].cons >= 6 { 2400 } else { 1800 };
                sim.add_construct(Construct { typ: ConstructTyp::TravelerStone, src, expires, pos: at, dir }, false);
            };
            sim.add_task((c, at, dir), stand, h);
        }
        let cd = if sim.chars[c].ascension >= 1 { 360 } else { 480 };
        sim.set_cd_with_delay(c, Skill, cd, cd_start);
        Ok(abil_info(f, queue, AnimState::Skill))
    }

    /// `hits` — how many of the four shockwaves reach the enemies, `construct_limit` — how many of the four walls rise.
    fn burst(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        const START: i32 = 35;
        let get = |k| p.get(k).copied().unwrap_or(4) as i32;
        let cast = sim.f;
        let mut ai = hit(c, "Wake of Earth", tag::ELEMENTAL_BURST, Element::Geo, t::BURST[sim.chars[c].talent_burst() as usize]);
        ai.icd_tag = icd::TAG_TRAVELER_WAKE_OF_EARTH;
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 100.0;
        ai.durability = 50.0;
        let snap = sim.snapshot(c, &mut ai);
        let s = st_of(sim, c);
        (s.burst, s.hit) = (cast, vec![]);
        let ap = sim.combat.circle_on_target(Pos::Point(sim.combat.pos_of(PLAYER)), None, 6.0);
        for i in 0..get("hits") {
            // C4: energy for every enemy hit, five of them at most
            let c4 = if sim.chars[c].cons >= 4 {
                cb((c, At(cast)), |sim, a, &(c, At(cast))| {
                    let TargetRef::Enemy(e) = a.target else { return };
                    let s = st_of(sim, c);
                    if s.burst == cast && s.hit.len() < 5 && !s.hit.contains(&e) {
                        s.hit.push(e);
                        sim.add_energy(c, "geo-traveler-c4", 5.0);
                    }
                })
            } else {
                None
            };
            sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap.clone(), 51 + (i + 1) * 15, vec![c4]);
        }
        sim.add_task((c, get("construct_limit").clamp(0, 4) as usize), raise_walls, START);
        sim.set_cd_with_delay(c, Burst, 900, START);
        sim.consume_energy(c, 37);
        Ok(abil_info(table(64, &[(Attack, 62), (Dash, 42), (Jump, 42), (Swap, 49)]), 42, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 7 } else { 0 }
    }
}
