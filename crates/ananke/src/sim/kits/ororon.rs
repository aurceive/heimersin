//! Ororon (electro, bow): after his skill the Hydro and Electro damage of the others gives him points of nightsoul,
//! and their Electro-Charged reactions and nightsoul-aligned hits spend these points on Hypersense, a strike at up to
//! four enemies.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, normal_cancel, one_stat, pt, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackPattern, CbFn, Pos, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::geom::Point;
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, ororon as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Ororon;

#[derive(Clone, Default)]
struct State {
    /// The skill has yet to bring particles.
    particles: bool,
    /// Hits that gave points after the last skill, and hits that gave energy.
    gained: i32,
    restored: i32,
    /// The burst that runs now, by the frame it began (−1 — none), and where it is.
    burst: i32,
    area: Option<AttackPattern>,
    /// C2: hits of the burst. C6: the frames when the stacks were gained (−1 — none).
    c2: i32,
    c6: [i32; 3],
}

crate::canon_struct!(State { particles, gained, restored, area, c2 } time { burst, c6 });

const A1_KEY: &str = "ororon-a1";
const A1_GAIN_ICD_KEY: &str = "ororon-a1-gain-icd";
const A1_DAMAGE_ICD_KEY: &str = "ororon-a1-dmg-icd";
const A4_KEY: &str = "ororon-a4";
const A4_ICD_KEY: &str = "ororon-a4-icd";
const BURST_KEY: &str = "supersonic-oculus";
const C1_KEY: &str = "ororon-c1";
const HYPERSENSE: &str = "Hypersense";

const MAX_POINTS: f64 = 80.0;
const ATTACK_HITMARKS: [i32; 3] = [12, 10, 20];
const SKILL_HITMARK: i32 = 31;
const BURST_HITMARK: i32 = 36;

fn attack_frames() -> [Frames; 3] {
    let f = |n: usize, all, attack| set(normal_cancel(ATTACK_HITMARKS[n], all), Action::Attack, attack);
    [set(f(0, 32, 24), Action::Aim, 19), set(f(1, 53, 27), Action::Aim, 19), set(f(2, 70, 70), Action::Walk, 61)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 3;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("ororon");
    ch.state = Box::new(State { burst: -1, c6: [-1; 3], ..Default::default() });
    Ok(())
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

// --- A1: Hypersense ---

/// Someone reacted or hit with nightsoul-aligned damage.
fn answer(sim: &mut Sim, c: usize, at: Point) {
    if sim.nightsoul(c) < 10.0 || sim.status_active(c, A1_DAMAGE_ICD_KEY) {
        return;
    }
    sim.add_status(c, A1_DAMAGE_ICD_KEY, 108, true);
    if !sim.blessed(c) {
        let points = sim.nightsoul(c);
        sim.enter_blessing(c, points, -1);
        sim.queue_char_task(c, c, |sim, &c| sim.exit_blessing(c), 360);
    }
    sim.change_nightsoul(c, -10.0, MAX_POINTS);
    hypersense(sim, c, HYPERSENSE, 1.6, at);
}

fn on_reaction(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    if let Args::Hit { target: TargetRef::Enemy(_), atk } = a {
        let at = atk.pattern.shape.pos();
        answer(sim, c, at);
    }
}

fn hypersense(sim: &mut Sim, c: usize, abil: &str, mult: f64, at: Point) {
    let mut ai = hit(c, abil, tag::NONE, Element::Electro, mult);
    ai.additional_tags = vec![tag::NIGHTSOUL];
    ai.hitlag_factor = 0.01;
    ai.can_be_defense_halted = true;
    let near = sim.combat.circle_on_target(Pos::Point(at), None, 15.0);
    for e in sim.combat.enemies_within(&near).into_iter().take(4) {
        let at = sim.combat.enemies[e].base.pos();
        let ap = sim.combat.box_on_target(Pos::Point(at), None, 0.2, 0.2);
        sim.queue_attack(ai.clone(), ap, 12, 12, vec![]);
    }
    if sim.chars[c].cons >= 6 {
        c6_stack(sim, c);
    }
}

/// C6: a stack takes a free place or the place of the oldest one.
fn c6_stack(sim: &mut Sim, c: usize) {
    let f = sim.f;
    let stacks = &mut st_of(sim, c).c6;
    let i = (0..3).min_by_key(|&i| stacks[i]).expect("three places");
    stacks[i] = f;
    let wear_off = |sim: &mut Sim, &(c, i, At(src)): &(usize, usize, At)| {
        let s = st_of(sim, c);
        if s.c6[i] == src {
            s.c6[i] = -1;
        }
    };
    sim.queue_char_task(c, (c, i, At(f)), wear_off, 540);
    for i in 0..sim.chars.len() {
        let m = Mod::stat("ororon-c6", 540, None, (c, i), |sim, &(c, i)| {
            let n = state(sim, c).c6.iter().filter(|&&f| f >= 0).count();
            (sim.player.active == i).then(|| one_stat(st::ATKP, 0.1 * n as f64))
        });
        sim.add_mod(i, m.hitlag());
    }
}

// --- the burst ---

/// C2: every enemy the burst hits adds to the bonus.
fn c2_cb(sim: &Sim, c: usize) -> Option<CbFn> {
    if sim.chars[c].cons < 2 {
        return None;
    }
    cb(c, |sim, a, &c| {
        if a.target.kind() == TargetKind::Enemy {
            st_of(sim, c).c2 += 1;
        }
    })
}

fn queue_wave(sim: &mut Sim, c: usize, src: i32) {
    let every = if sim.chars[c].cons >= 4 { 45 } else { 60 };
    sim.add_task((c, At(src)), wave, every);
}

fn wave(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    if state(sim, c).burst != src || !sim.status_active(c, BURST_KEY) {
        return;
    }
    let mut ai = hit(c, "Soundwave Collision DMG", tag::ELEMENTAL_BURST, Element::Electro, t::SOUNDWAVE[sim.chars[c].talent_burst() as usize]);
    ai.additional_tags = vec![tag::NIGHTSOUL];
    ai.icd_tag = icd::TAG_ORORON_ELMENTAL_BURST;
    ai.icd_group = icd::GROUP_ORORON_ELEMENTAL_BURST;
    ai.hitlag_factor = 0.02;
    let area = state(sim, c).area.clone().expect("the burst has a place");
    let cbs = vec![c2_cb(sim, c)];
    sim.queue_attack(ai, area, 0, 0, cbs);
    queue_wave(sim, c, src);
}

impl Kit for Ororon {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        let (asc, cons) = (sim.chars[c].ascension, sim.chars[c].cons);
        if asc >= 1 {
            sim.subscribe(Ev::NightsoulBurst, "ororon-a1-ns-burst", c, |sim, _, &c| {
                sim.change_nightsoul(c, 40.0, MAX_POINTS);
            });
            sim.subscribe(Ev::EnemyHit, "ororon-a1-electro-hydro", c, |sim, a, &c| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.actor == c || !matches!(atk.info.element, Element::Hydro | Element::Electro) {
                    return;
                }
                if !sim.status_active(c, A1_KEY) || sim.status_active(c, A1_GAIN_ICD_KEY) {
                    return;
                }
                sim.add_status(c, A1_GAIN_ICD_KEY, 18, true);
                sim.change_nightsoul(c, 5.0, MAX_POINTS);
                let s = st_of(sim, c);
                s.gained += 1;
                if s.gained >= 10 {
                    sim.delete_mod(c, A1_KEY);
                }
            });
            sim.subscribe(Ev::ElectroCharged, "ororon-a1-ec", c, on_reaction);
            sim.subscribe(Ev::LunarCharged, "ororon-a1-lc", c, on_reaction);
            sim.subscribe(Ev::EnemyDamage, "ororon-a1-ns", c, |sim, a, &c| {
                let Args::Damage { atk, .. } = a else { return };
                if atk.info.actor != c && atk.info.additional_tags.contains(&tag::NIGHTSOUL) {
                    let at = atk.pattern.shape.pos();
                    answer(sim, c, at);
                }
            });
        }
        if asc >= 4 {
            sim.subscribe(Ev::EnemyHit, A4_KEY, c, |sim, a, &c| {
                let Args::Hit { atk, .. } = a else { return };
                let active = sim.player.active;
                if atk.info.actor != active || !matches!(atk.info.attack_tag, tag::NORMAL | tag::EXTRA | tag::PLUNGE) {
                    return;
                }
                if !sim.status_active(c, A4_KEY) || sim.status_active(c, A4_ICD_KEY) {
                    return;
                }
                sim.add_status(c, A4_ICD_KEY, 60, true);
                sim.add_energy(active, A4_KEY, 3.0);
                if active != c {
                    sim.add_energy(c, A4_KEY, 3.0);
                }
                let s = st_of(sim, c);
                s.restored += 1;
                if s.restored >= 3 {
                    sim.delete_mod(c, A4_KEY);
                }
            });
        }
        if cons >= 1 {
            let m = Mod::attack(C1_KEY, -1, (), |sim, ae, target, _| {
                let TargetRef::Enemy(e) = target else { return None };
                (ae.info.abil == HYPERSENSE && sim.combat.enemies[e].status_active(C1_KEY, sim.f)).then(|| one_stat(st::DMGP, 0.5))
            });
            sim.add_mod(c, m);
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let h = ATTACK_HITMARKS[n];
        let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Physical, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        ai.strike_type = StrikeType::Pierce;
        let ap = sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -0.5)), 0.1, 1.0);
        sim.queue_attack(ai, ap, h, h + p.get("travel").copied().unwrap_or(10) as i32, vec![]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn aimed(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let get = |k, d| p.get(k).copied().unwrap_or(d);
        let lvl = sim.chars[c].talent_attack() as usize;
        let (mut ai, h, len) = match get("hold", 1) {
            0 => (hit(c, "Aimed Shot", tag::EXTRA, Element::Physical, t::AIM[lvl]), 15, 23),
            1 => (hit(c, "Fully-Charged Aimed Shot", tag::EXTRA, Element::Electro, t::FULLAIM[lvl]), 84, 85),
            h => return Err(format!("invalid hold param supplied, got {h}")),
        };
        ai.strike_type = StrikeType::Pierce;
        ai.hit_weak_point = get("weakspot", 0) == 1;
        ai.hitlag_halt_frames = 7.2;
        ai.hitlag_factor = 0.01;
        ai.hitlag_on_headshot_only = true;
        ai.is_deployable = true;
        let ap = sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -0.5)), 0.1, 1.0);
        sim.queue_attack(ai, ap, h, h + get("travel", 10) as i32, vec![]);
        Ok(abil_info(table(len, &[(Action::Dash, h), (Action::Jump, h)]), h, AnimState::Aim))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let travel = p.get("travel").copied().unwrap_or(10) as i32;
        let mut ai = hit(c, "Spirit Orb DMG", tag::ELEMENTAL_ART, Element::Electro, t::SPIRIT_ORB[sim.chars[c].talent_skill() as usize]);
        ai.additional_tags = vec![tag::NIGHTSOUL];
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        ai.hitlag_factor = 0.05;
        st_of(sim, c).particles = true;
        let (asc, cons) = (sim.chars[c].ascension, sim.chars[c].cons);
        let first = sim.combat.primary_target();
        let others = (0..sim.combat.enemies.len()).map(TargetRef::Enemy).filter(|&e| e != first);
        let targets: Vec<TargetRef> = std::iter::once(first).chain(others).take(if cons >= 1 { 5 } else { 3 }).collect();
        for (i, e) in targets.into_iter().enumerate() {
            let landed = cb(c, |sim, a, &c| {
                let TargetRef::Enemy(e) = a.target else { return };
                if std::mem::take(&mut st_of(sim, c).particles) {
                    let d = sim.chars[c].particle_delay;
                    sim.queue_particle("ororon", 3.0, Element::Electro, d);
                }
                if sim.chars[c].ascension >= 4 {
                    sim.add_status(c, A4_KEY, 900, true);
                    st_of(sim, c).restored = 0;
                }
                if sim.chars[c].ascension >= 1 && sim.chars[c].cons >= 1 {
                    sim.enemy_add_status(e, C1_KEY, 720, true);
                }
            });
            let ap = sim.combat.circle_on_target(Pos::Target(e), None, 0.6);
            sim.queue_attack(ai.clone(), ap, SKILL_HITMARK, SKILL_HITMARK + travel * (i as i32 + 1), vec![landed]);
        }
        sim.set_cd_with_delay(c, Action::Skill, 900, 14);
        if asc >= 1 {
            sim.add_status(c, A1_KEY, 900, true);
            st_of(sim, c).gained = 0;
        }
        use Action::*;
        let f = table(31, &[(Attack, 30), (Charge, 30), (Burst, 30), (Jump, 30), (Walk, 30), (Swap, 29)]);
        Ok(abil_info(f, 29, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Ritual DMG", tag::ELEMENTAL_BURST, Element::Electro, t::BURST[sim.chars[c].talent_burst() as usize]);
        ai.additional_tags = vec![tag::NIGHTSOUL];
        ai.hitlag_factor = 0.05;
        let area = sim.circle_on_player(Some(pt(0.0, 2.3)), 6.5);
        let cbs = vec![c2_cb(sim, c)];
        sim.queue_attack(ai, area.clone(), BURST_HITMARK, BURST_HITMARK, cbs);
        let (asc, cons, src) = (sim.chars[c].ascension, sim.chars[c].cons, sim.f);
        if cons >= 4 {
            sim.queue_char_task(c, c, |sim, &c| sim.add_energy(c, "ororon-c4", 8.0), BURST_HITMARK);
        }
        let s = st_of(sim, c);
        (s.burst, s.area) = (src, Some(area));
        sim.add_status(c, BURST_KEY, 540, false);
        queue_wave(sim, c, src);
        if cons >= 2 {
            st_of(sim, c).c2 = 1;
            let m = Mod::stat("ororon-c2", 540, Some(st::ELECTROP), c, |sim, &c| {
                Some(one_stat(st::ELECTROP, (0.08 * state(sim, c).c2 as f64).min(0.32)))
            });
            sim.add_mod(c, m.hitlag());
        }
        if cons >= 6 && asc >= 1 {
            let at = sim.combat.pos_of(sim.primary());
            hypersense(sim, c, "Hypersense (C6)", 3.2, at);
        }
        sim.set_cd(c, Action::Burst, 900);
        sim.consume_energy(c, 22);
        use Action::*;
        Ok(abil_info(table(62, &[(Dash, 59), (Jump, 60), (Swap, 61)]), 59, AnimState::Burst))
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        match fields[0].as_str() {
            "nightsoul" => sim.nightsoul_condition(c, fields),
            _ => Err(format!("invalid character condition: .{}.{}", sim.chars[c].key, fields.join("."))),
        }
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 14 } else { 0 }
    }
}
