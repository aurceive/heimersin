//! Xilonen (geo, sword): on her roller blades she spends nightsoul points; her three samplers take the elements of
//! the party and lower the resistance of enemies to them.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, falls, hit, melee_hit, normal_cancel, one_stat, pt, set, table};
use crate::sim::action::{ActionInfo, Frames, removed_fn};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackInfo, CbFn, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::player::MAX_STAM;
use crate::sim::tables::{icd, xilonen as t};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, StrikeType, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Xilonen;

#[derive(Clone, Default)]
struct State {
    /// The blessing that runs now, by the frame it began; −1 without one.
    blessing: i32,
    /// The last turning on of all samplers and of C2.
    samplers: i32,
    c2: i32,
    /// When stamina was last used before the blessing: it doesn't come back during it.
    stam_use: i32,
}

crate::canon_struct!(State {} time { blessing, samplers, c2, stam_use });

const RECAST_KEY: &str = "xilonen-e-recast-cd";
const PARTICLE_ICD_KEY: &str = "xilonen-particle-icd";
const SAMPLERS_KEY: &str = "xilonen-samplers-activated";
const A1_ICD_KEY: &str = "xilonen-a1-icd";
const A4_ICD_KEY: &str = "xilonen-a4-icd";
const C2_KEY: &str = "xilonen-c2";
const C2_BUFF_KEY: &str = "xilonen-c2-buff";
const C4_KEY: &str = "xilonen-c4";
const C6_KEY: &str = "xilonen-c6";
const C6_ICD_KEY: &str = "xilonen-c6-icd";
const MAX_POINTS: f64 = 90.0;
const NORMALS: i64 = 3;
const ROLLER_NORMALS: i64 = 4;
const SAMPLER_EVERY: i32 = 18;
const C6_LIFE: i32 = 5 * 60;

/// Hitmark, offset, radius and fan of every normal hit.
type Swing = (i32, f64, f64, f64);
const SWINGS: [&[Swing]; 3] = [&[(18, 1.0, 2.1, 360.0)], &[(16, -0.5, 2.5, 150.0), (32, -0.5, 2.7, 150.0)], &[(22, -0.5, 3.2, 160.0)]];
const HALT: [f64; 3] = [0.03, 0.03, 0.06];
const ROLLER_HITMARKS: [i32; 4] = [17, 17, 22, 32];
const ROLLER_HALT: [f64; 4] = [0.03, 0.03, 0.03, 0.06];
const ROLLER_POISE: [f64; 4] = [52.8, 51.9, 62.1, 81.1];
const CHARGE_HITMARK: i32 = 23;
const SKILL_HITMARK: i32 = 6;
const BURST_HITMARKS: [i32; 3] = [96, 128, 164];
const HEAL_HITMARKS: [i32; 8] = [185, 274, 362, 450, 539, 627, 716, 805];

fn attack_frames() -> [Frames; 3] {
    let f = |hit, all, attack| set(normal_cancel(hit, all), Action::Attack, attack);
    [set(f(18, 34, 20), Action::Charge, 26), set(f(32, 57, 46), Action::Charge, 39), f(22, 70, 57)]
}

fn roller_frames() -> [Frames; 4] {
    let f = |hit, all, attack| set(normal_cancel(hit, all), Action::Attack, attack);
    [f(17, 44, 20), f(17, 48, 28), f(22, 50, 30), f(32, 69, 68)]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = NORMALS;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("xilonen");
    ch.state = Box::new(State { blessing: -1, ..Default::default() });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn converts(ele: Element) -> bool {
    matches!(ele, Element::Pyro | Element::Hydro | Element::Cryo | Element::Electro)
}

/// How many samplers have taken an element of the party.
fn converted(sim: &Sim, c: usize) -> usize {
    (0..sim.chars.len()).filter(|&i| i != c && converts(sim.chars[i].element)).count()
}

/// On the blades: with points, or without spending them under C6.
fn rolls(sim: &Sim, c: usize) -> bool {
    sim.nightsoul(c) >= 0.001 || sim.status_active(c, C6_KEY)
}

fn enter(sim: &mut Sim, c: usize) {
    let src = sim.f;
    st_of(sim, c).blessing = src;
    sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| burn(sim, c, src), 6);
    let ch = &mut sim.chars[c];
    (ch.normal_hit_num, ch.normal_counter) = (ROLLER_NORMALS, 0);
    let dur = if ch.cons >= 1 { 783 } else { 540 };
    sim.enter_blessing(c, 45.0, dur);
    st_of(sim, c).stam_use = sim.player.last_stam_use;
    sim.player.last_stam_use = i32::MAX;
    if sim.chars[c].cons < 2 {
        geo_sampler(sim, c, src);
    }
}

fn exit(sim: &mut Sim, c: usize) {
    if !sim.blessed(c) {
        return;
    }
    sim.exit_blessing(c);
    sim.clear_nightsoul(c);
    st_of(sim, c).blessing = -1;
    sim.set_cd(c, Action::Skill, 7 * 60);
    let ch = &mut sim.chars[c];
    (ch.normal_hit_num, ch.normal_counter) = (NORMALS, 0);
    sim.player.last_stam_use = st_of(sim, c).stam_use;
    sim.delete_mod(c, C6_KEY);
}

/// Five points a second.
fn burn(sim: &mut Sim, c: usize, src: i32) {
    if st_of(sim, c).blessing != src {
        return;
    }
    spend(sim, c, 0.5);
    sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| burn(sim, c, src), 6);
}

fn spend(sim: &mut Sim, c: usize, points: f64) {
    if sim.status_active(c, C6_KEY) {
        return;
    }
    let mul = if sim.chars[c].cons >= 1 { 0.7 } else { 1.0 };
    sim.change_nightsoul(c, -(points * mul), MAX_POINTS);
    // an attack that has begun is finished on the blades
    if !HOLDS.contains(&sim.current_state()) && sim.nightsoul(c) < 0.001 {
        exit(sim, c);
    }
}

const HOLDS: [AnimState; 2] = [AnimState::NormalAttack, AnimState::PlungeAttack];

fn shred(sim: &mut Sim, c: usize, eles: &[Element]) {
    let ap = sim.combat.circle_on_target(PLAYER, None, 10.0);
    let by = -t::SKILL_SHRED[sim.chars[c].talent_skill() as usize];
    for e in sim.combat.enemies_within(&ap) {
        for &ele in eles {
            sim.enemy_add_resist_mod(e, &format!("xilonen-e-shred-{}", ele.name()), 60, true, ele, by);
        }
    }
}

/// The samplers that stay geo work during the blessing, and always with C2.
fn geo_sampler(sim: &mut Sim, c: usize, src: i32) {
    if converted(sim, c) >= 3 {
        return;
    }
    if sim.chars[c].cons < 2 && (st_of(sim, c).blessing != src || !sim.blessed(c) || sim.status_active(c, SAMPLERS_KEY)) {
        return;
    }
    shred(sim, c, &[Element::Geo]);
    sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| geo_sampler(sim, c, src), SAMPLER_EVERY);
}

fn samplers(sim: &mut Sim, c: usize, src: i32) {
    if st_of(sim, c).samplers != src || !sim.status_active(c, SAMPLERS_KEY) {
        return;
    }
    let others: Vec<Element> = (0..sim.chars.len()).filter(|&i| i != c).map(|i| sim.chars[i].element).collect();
    let mut eles: Vec<Element> = others.iter().copied().filter(|&e| converts(e)).collect();
    if (others.len() < 3 || eles.len() < others.len()) && sim.chars[c].cons < 2 {
        eles.push(Element::Geo);
    }
    shred(sim, c, &eles);
    // on the time of whoever is on the field
    let active = sim.player.active;
    sim.queue_char_task(active, (c, At(src)), |sim, &(c, At(src))| samplers(sim, c, src), SAMPLER_EVERY);
}

fn start_samplers(sim: &mut Sim, c: usize) {
    let src = sim.f;
    st_of(sim, c).samplers = src;
    samplers(sim, c, src);
}

/// A hit on the blades brings points when two samplers have an element; a full tank turns all of them on.
fn a1_hit(sim: &mut Sim, c: usize) {
    if sim.chars[c].ascension < 1 || converted(sim, c) < 2 || sim.nightsoul(c) < 0.001 || sim.status_active(c, A1_ICD_KEY) {
        return;
    }
    sim.add_status(c, A1_ICD_KEY, 6, true);
    sim.change_nightsoul(c, 35.0, MAX_POINTS);
    if sim.nightsoul(c) < MAX_POINTS {
        return;
    }
    if sim.chars[c].ascension >= 4 && !sim.status_active(c, A4_ICD_KEY) {
        sim.add_status(c, A4_ICD_KEY, 14 * 60, true);
        sim.emit(Ev::NightsoulBurst, &mut Args::None);
    }
    sim.change_nightsoul(c, -MAX_POINTS, MAX_POINTS);
    sim.add_status(c, SAMPLERS_KEY, 15 * 60, false);
    if sim.chars[c].cons >= 2 {
        sim.add_status(c, C2_KEY, 15 * 60, true);
    }
    start_samplers(sim, c);
    c2_activate(sim, c);
}

fn a1_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, _, &c| a1_hit(sim, c))
}

fn c2_activate(sim: &mut Sim, c: usize) {
    if sim.chars[c].cons < 2 {
        return;
    }
    let src = sim.f;
    st_of(sim, c).c2 = src;
    for i in 0..sim.chars.len() {
        match sim.chars[i].element {
            Element::Pyro | Element::Hydro | Element::Cryo => {
                sim.queue_char_task(c, (c, i, At(src)), |sim, &(c, i, At(src))| c2_buff(sim, c, i, src), SAMPLER_EVERY);
            }
            Element::Electro => {
                sim.add_energy(i, C2_KEY, 25.0);
                sim.reduce_action_cooldown(i, Action::Burst, 360);
            }
            _ => {}
        }
    }
}

fn c2_buff(sim: &mut Sim, c: usize, i: usize, src: i32) {
    if st_of(sim, c).c2 != src || !sim.status_active(c, C2_KEY) {
        return;
    }
    let m = match sim.chars[i].element {
        Element::Pyro => one_stat(st::ATKP, 0.45),
        Element::Hydro => one_stat(st::HPP, 0.45),
        _ => one_stat(st::CD, 0.6),
    };
    sim.add_mod(i, Mod::stat_const(C2_BUFF_KEY, 60, None, m).hitlag());
    sim.queue_char_task(c, (c, i, At(src)), |sim, &(c, i, At(src))| c2_buff(sim, c, i, src), SAMPLER_EVERY);
}

/// C6: five more seconds of the blessing, in which points are not spent, and healing.
fn c6(sim: &mut Sim, _: &mut Args<'_>, &c: &usize) {
    if sim.player.active != c || !sim.blessed(c) || sim.status_active(c, C6_ICD_KEY) {
        return;
    }
    sim.add_status(c, C6_ICD_KEY, 15 * 60, true);
    sim.add_status(c, C6_KEY, C6_LIFE, true);
    let left = sim.blessing_left(c);
    sim.set_blessing_time(c, left + C6_LIFE);
    for i in 1..=3 {
        let heal = |sim: &mut Sim, &c: &usize| {
            if sim.status_active(c, C6_KEY) {
                let amount = sim.char_total_def(c, false) * 1.2;
                sim.heal_all(c, amount);
            }
        };
        sim.add_task(c, heal, i * 90);
    }
}

fn soul_hit(c: usize, abil: impl Into<String>, attack_tag: u8, mult: f64) -> AttackInfo {
    let mut ai = hit(c, abil, attack_tag, Element::Geo, mult);
    ai.additional_tags = vec![tag::NIGHTSOUL];
    ai.use_def = true;
    ai
}

fn roller_attack(sim: &mut Sim, c: usize) -> ActionInfo {
    let n = sim.chars[c].normal_counter as usize;
    let mut ai = soul_hit(c, format!("Blade Roller {n}"), tag::NORMAL, t::ATTACK_E[n][sim.chars[c].talent_attack() as usize]);
    ai.icd_tag = icd::TAG_XILONEN_SKATE;
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = ROLLER_POISE[n];
    ai.hitlag_halt_frames = ROLLER_HALT[n] * 60.0;
    ai.hitlag_factor = 0.01;
    ai.can_be_defense_halted = n == 0;
    ai.ignore_infusion = true;
    let ap = match n {
        0 => sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, 0.7)), 2.7, 270.0),
        1 => sim.box_on_player(Some(pt(0.0, -0.5)), 5.0, 3.7),
        2 => sim.box_on_player(Some(pt(0.0, -0.5)), 3.5, 4.5),
        _ => sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, 0.6)), 3.5, 270.0),
    };
    let h = ROLLER_HITMARKS[n];
    sim.queue_attack(ai, ap, h, h, vec![a1_cb(c)]);
    let f = roller_frames();
    let mut r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
    r.on_removed = Some(removed_fn(c, |sim, _, &c| {
        if !rolls(sim, c) {
            exit(sim, c);
        }
    }));
    sim.chars[c].advance_normal_index();
    r
}

impl Kit for Xilonen {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        let (cons, ascension, many) = (sim.chars[c].cons, sim.chars[c].ascension, converted(sim, c));
        if ascension >= 1 && many >= 2 {
            sim.subscribe(Ev::CharacterSwap, "xilonen-a1-swap", c, |sim, _, &c| {
                if sim.status_active(c, SAMPLERS_KEY) {
                    start_samplers(sim, c);
                }
            });
        } else if ascension >= 1 {
            let m = Mod::attack("xilonen-a1", -1, (), |_, atk, _, _| {
                let rolling = matches!(atk.info.attack_tag, tag::PLUNGE | tag::NORMAL) && atk.info.additional_tags.contains(&tag::NIGHTSOUL);
                rolling.then(|| one_stat(st::DMGP, 0.3))
            });
            sim.add_mod(c, m);
        }
        if ascension >= 4 {
            sim.subscribe(Ev::NightsoulBurst, "xilonen-a4", c, |sim, _, &c| {
                sim.add_mod(c, Mod::stat_const("xilonen-a4", 15 * 60, Some(st::DEFP), one_stat(st::DEFP, 0.2)).hitlag());
            });
        }
        if cons >= 2 && many < 3 {
            geo_sampler(sim, c, -1);
            for i in 0..sim.chars.len() {
                if sim.chars[i].element == Element::Geo {
                    sim.add_mod(i, Mod::attack(C2_BUFF_KEY, -1, (), |_, _, _, _| Some(one_stat(st::DMGP, 0.5))));
                }
            }
        }
        if cons >= 4 {
            sim.subscribe(Ev::EnemyHit, "xilonen-c4-hook", c, |sim, a, &c| {
                let Args::Hit { atk, .. } = a else { return };
                let who = atk.info.actor;
                let left = sim.chars[who].tag(C4_KEY);
                if matches!(atk.info.attack_tag, tag::NORMAL | tag::EXTRA | tag::PLUNGE) && left > 0 && sim.status_active(who, C4_KEY) {
                    sim.chars[who].set_tag(C4_KEY, left - 1);
                    atk.info.flat_dmg += sim.char_total_def(c, false) * 0.65;
                }
            });
        }
        if cons >= 6 {
            for (e, k) in [(Ev::Attack, "attack"), (Ev::Dash, "dash"), (Ev::Plunge, "plunge")] {
                sim.subscribe(e, &format!("xilonen-c6-on-{k}"), c, c6);
            }
            sim.subscribe(Ev::EnemyHit, "xilonen-c6-flat", c, |sim, a, &c| {
                let Args::Hit { atk, .. } = a else { return };
                let own = atk.info.actor == c && matches!(atk.info.attack_tag, tag::NORMAL | tag::PLUNGE);
                if own && atk.info.additional_tags.contains(&tag::NIGHTSOUL) && sim.status_active(c, C6_KEY) {
                    atk.info.flat_dmg += sim.char_total_def(c, false) * 3.0;
                }
            });
        }
        sim.subscribe(Ev::CharacterSwap, "xilonen-exit", c, |sim, a, &c| {
            if matches!(a, Args::Swap { prev, .. } if *prev == c) {
                exit(sim, c);
            }
        });
        Ok(())
    }

    fn next_queue_item_is_valid(&self, sim: &Sim, c: usize, _k: usize, a: Action, _p: &Params) -> KResult<()> {
        if a == Action::Charge && rolls(sim, c) {
            return Err("xilonen cannot charge in nightsoul blessing".into());
        }
        sim.default_next_queue_item_is_valid(c, a)
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if a == Action::Skill && sim.status_active(c, RECAST_KEY) {
            return (false, Failure::None);
        }
        sim.default_action_ready(c, a, p)
    }

    fn action_stam(&self, sim: &Sim, c: usize, a: Action, _p: &Params) -> f64 {
        if rolls(sim, c) { 0.0 } else { sim.default_action_stam(c, a) }
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if rolls(sim, c) {
            return Ok(roller_attack(sim, c));
        }
        exit(sim, c);
        let n = sim.chars[c].normal_counter as usize;
        let lvl = sim.chars[c].talent_attack() as usize;
        for (i, &(h, y, r, fan)) in SWINGS[n].iter().enumerate() {
            let ai = melee_hit(c, n, StrikeType::Slash, t::ATTACK[n][i][lvl], HALT[n]);
            let ap = sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, y)), r, fan);
            sim.queue_attack(ai, ap, h, h, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], SWINGS[n].last().unwrap().0);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Charge", tag::EXTRA, Element::Physical, t::CA[sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 120.0;
        let ap = sim.box_on_player(Some(pt(0.0, -1.8)), 2.0, 4.5);
        sim.queue_attack(ai, ap, CHARGE_HITMARK, CHARGE_HITMARK, vec![]);
        use Action::*;
        Ok(abil_info(table(42, &[(Burst, 40), (Dash, 23), (Jump, 23), (Swap, 27)]), CHARGE_HITMARK, AnimState::ChargeAttack))
    }

    /// On the blades only the high one, and it is geo.
    fn fall(&self, sim: &mut Sim, c: usize, p: &Params, high: bool) -> KResult<ActionInfo> {
        let mut fall = falls::of("xilonen").unwrap();
        let rolling = rolls(sim, c);
        if rolling {
            if !high {
                return Err("xilonen cannot low_plunge while in nightsoul blessing".into());
            }
            use Action::*;
            fall.high = falls::Drop {
                at: 39,
                end: 77,
                next: 39,
                frames: &[(Attack, 55), (Skill, 56), (Burst, 55), (Dash, 39), (Swap, 57), (Walk, 66)],
                ..fall.high
            };
            fall.touch_at = 33;
        }
        let level = sim.chars[c].talent_attack() as usize;
        let r = falls::land(sim, c, p, high, &fall, level, |_, ai| {
            if !rolling {
                return vec![];
            }
            ai.element = Element::Geo;
            ai.ignore_infusion = true;
            ai.additional_tags = vec![tag::NIGHTSOUL];
            vec![a1_cb(c)]
        });
        let spent = |sim: &mut Sim, &c: &usize| {
            if !rolls(sim, c) {
                exit(sim, c);
            }
        };
        sim.add_task(c, spent, if high { fall.high.at } else { fall.low.at });
        Ok(r)
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if sim.blessed(c) {
            exit(sim, c);
            return Ok(ActionInfo::new((), |_, _, _| 1, 1, 1, AnimState::Skill));
        }
        let mut ai = soul_hit(c, "Yohual's Scratch", tag::ELEMENTAL_ART, t::SKILL_D_M_G[sim.chars[c].talent_skill() as usize]);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        ai.strike_type = StrikeType::Pierce;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        ai.is_deployable = true;
        let particles = cb(c, |sim, a, &c| {
            if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
                sim.add_status(c, PARTICLE_ICD_KEY, 30, true);
                let d = sim.chars[c].particle_delay;
                sim.queue_particle("xilonen", 4.0, Element::Geo, d);
            }
        });
        let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 1.0)), 0.8);
        sim.queue_attack(ai, ap, SKILL_HITMARK, SKILL_HITMARK, vec![particles]);
        sim.add_status(c, RECAST_KEY, 60, true);
        // five units of stamina, or up to fifteen when there is less
        let stam = &mut sim.player.stam;
        *stam = if *stam >= 15.0 { (*stam + 5.0).min(MAX_STAM) } else { 15.0 };
        enter(sim, c);
        if sim.chars[c].cons >= 4 {
            for i in 0..sim.chars.len() {
                sim.add_status(i, C4_KEY, 15 * 60, true);
                sim.chars[i].set_tag(C4_KEY, 6);
            }
        }
        use Action::*;
        Ok(abil_info(table(20, &[(Attack, 19), (Dash, 15), (Jump, 15), (Swap, 19)]), 15, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_burst() as usize;
        let heals = converted(sim, c) >= 2;
        for (i, h) in BURST_HITMARKS.into_iter().enumerate().take(if heals { 1 } else { 3 }) {
            let (abil, mult) = if i == 0 { ("Ocelotlicue Point!", t::BURST_D_M_G[lvl]) } else { ("Follow-Up Beat", t::BURST_FOLLOW_D_M_G[lvl]) };
            let mut ai = soul_hit(c, abil, tag::ELEMENTAL_BURST, mult);
            ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
            ai.strike_type = StrikeType::Blunt;
            ai.poise_dmg = 75.0;
            ai.hitlag_factor = 0.05;
            let ap = sim.combat.circle_on_target(PLAYER, None, 7.0);
            sim.queue_attack(ai, ap, h, h, vec![]);
        }
        for h in HEAL_HITMARKS.into_iter().filter(|_| heals) {
            let beat = |sim: &mut Sim, &c: &usize| {
                let lvl = sim.chars[c].talent_burst() as usize;
                let amount = t::BURST_HEAL_BASE[lvl] + sim.char_total_def(c, false) * t::BURST_HEAL_PER[lvl];
                sim.heal(c, sim.player.active, amount);
            };
            sim.add_task(c, beat, h);
        }
        sim.consume_energy(c, 16);
        sim.set_cd(c, Action::Burst, 15 * 60);
        use Action::*;
        let f = table(101, &[(Attack, 95), (Skill, 93), (Dash, 95), (Jump, 94), (Swap, 92)]);
        Ok(abil_info(f, 92, AnimState::Burst))
    }

    fn dash(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if rolls(sim, c) {
            spend(sim, c, 5.0);
        }
        Ok(sim.default_dash(c, p))
    }

    fn jump(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if sim.current_state() == AnimState::Dash && rolls(sim, c) {
            spend(sim, c, 20.0);
        }
        sim.default_jump(c, p)
    }

    fn blessing_holds(&self, s: AnimState) -> bool {
        HOLDS.contains(&s)
    }

    fn blessing_ends(&self, sim: &mut Sim, c: usize) {
        exit(sim, c);
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        match fields[0].as_str() {
            "nightsoul" => sim.nightsoul_condition(c, fields),
            _ => Err(format!("invalid character condition: .{}.{}", sim.chars[c].key, fields.join("."))),
        }
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" => 12,
            "yelan-n0" => 4,
            _ => 0,
        }
    }
}
