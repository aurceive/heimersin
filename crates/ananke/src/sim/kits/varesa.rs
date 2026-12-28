//! Varesa (electro, catalyst): she fights with plunging attacks from her charged attack. Skills and plunges fill her
//! points of nightsoul; with all of them she is in Fiery Passion, and the plunge there opens Apex Drive, the time for
//! a cheap burst.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, abil_info_offset, add_stack, falls, hit, normal_cancel, one_stat, pt, set, stacks, table};
use crate::num::{Num, num};
use crate::sim::action::{ActionInfo, Frames, removed_fn};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackInfo, CbFn, cb};
use crate::sim::event::Ev;
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, varesa as t};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, StrikeType, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Varesa;

#[derive(Clone, Default)]
struct State {
    /// The skill has yet to bring particles.
    particles: bool,
    /// Fiery Passion gives one skill for free.
    free_skill: bool,
    /// Fiery Passion ends with this plunge.
    ends: bool,
    /// The last burst was the cheap one, and its animation is not over.
    short_burst: bool,
    /// ATK that A1 counts from, taken ten times a second.
    a1_atk: Num,
    /// The plunge has yet to give energy (C2).
    c2: bool,
}

crate::canon_struct!(State { particles, free_skill, ends, short_burst, a1_atk, c2 });

const FOLLOW_KEY: &str = "follow-up";
const APEX_KEY: &str = "apex-drive";
const A1_KEY: &str = "rainbow-crash";
const A4_KEY: &str = "varesa-a4";
const C4_KEY: &str = "diligent-refinement";
const KABLAM: &str = "Volcano Kablam";

const MAX_POINTS: f64 = 40.0;
const KABLAM_COST: f64 = 30.0;
const CHARGE_HITMARK: i32 = 69;
const PLUNGE_HITMARK: i32 = 37;
const FIERY_PLUNGE_HITMARK: i32 = 41;
const BURST_HITMARK: i32 = 88;
const KABLAM_HITMARK: i32 = 42;

/// Hitmark, the first cancel and the frames of a normal attack.
fn normal(n: usize, fiery: bool) -> (i32, i32, Frames) {
    use Action::*;
    let f = |hit, all, v: &[(Action, i32)]| v.iter().fold(normal_cancel(hit, all), |t, &(a, n)| set(t, a, n));
    match (fiery, n) {
        (false, 0) => (23, 23, f(23, 49, &[(Attack, 33), (Charge, 23)])),
        (false, 1) => (7, 7, f(7, 30, &[(Charge, 17), (Walk, 28)])),
        (false, _) => (33, 32, f(33, 59, &[(Attack, 45), (Charge, 32)])),
        (true, 0) => (17, 17, f(17, 39, &[(Attack, 29), (Charge, 31)])),
        (true, 1) => (29, 25, f(29, 47, &[(Attack, 39), (Charge, 25)])),
        (true, _) => (37, 37, f(37, 63, &[(Charge, 37)])),
    }
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 70.0;
    ch.normal_hit_num = 3;
    ch.burst_con = 3;
    ch.normal_con = 5;
    ch.body = super::body("varesa");
    ch.state = Box::new(State::default());
    sim.set_num_charges(c, Action::Skill, 2);
    Ok(())
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

// --- Fiery Passion ---

fn calm_down(sim: &mut Sim, c: usize) {
    st_of(sim, c).free_skill = false;
    sim.exit_blessing(c);
}

/// The plunge from Fiery Passion is over: only the cheap burst goes on with it.
fn plunge_over(sim: &mut Sim, c: usize, next: AnimState) {
    if next != AnimState::Burst && std::mem::take(&mut st_of(sim, c).ends) {
        calm_down(sim, c);
    }
}

fn gain_from_plunge(sim: &mut Sim, &c: &usize) {
    sim.change_nightsoul(c, 25.0, MAX_POINTS);
    let points = sim.nightsoul(c);
    if !sim.blessed(c) && points == MAX_POINTS {
        sim.enter_blessing(c, points, 900);
        st_of(sim, c).free_skill = true;
    }
}

/// The blow of a plunge, `h` frames after it began, with all that it gives and ends.
fn strike(sim: &mut Sim, c: usize, p: &Params, high: bool, h: i32, mut r: ActionInfo) -> ActionInfo {
    let lvl = sim.chars[c].talent_attack() as usize;
    let cons = sim.chars[c].cons;
    if p.get("collision").is_some_and(|&x| x > 0) {
        let mut ai = hit(c, "Plunge Collision", tag::PLUNGE, Element::Electro, t::COLLISION[lvl]);
        ai.durability = 0.0;
        ai.hitlag_factor = 0.02;
        let ap = sim.circle_on_player(None, 1.0);
        sim.queue_attack(ai, ap, PLUNGE_HITMARK - 6, PLUNGE_HITMARK - 6, vec![]);
    }
    let fiery = sim.blessed(c);
    let (abil, mult) = match (fiery, high) {
        (true, true) => ("Fiery Passion High Plunge", t::FIERY_HIGH_PLUNGE[lvl]),
        (true, false) => ("Fiery Passion Low Plunge", t::FIERY_LOW_PLUNGE[lvl]),
        (false, true) => ("High Plunge", t::HIGH_PLUNGE[lvl]),
        (false, false) => ("Low Plunge", t::LOW_PLUNGE[lvl]),
    };
    let mut ai = fight(c, abil, tag::PLUNGE, mult);
    ai.icd_tag = icd::TAG_NONE;
    ai.hitlag_factor = 0.1;
    ai.flat_dmg = a1_bonus(sim, c);
    if cons >= 4 && sim.status_active(c, C4_KEY) {
        ai.flat_dmg += (sim.char_total_atk(c) * 5.0).min(20000.0);
    }
    st_of(sim, c).ends = fiery;
    if fiery {
        let spend = |sim: &mut Sim, &c: &usize| {
            let all = sim.nightsoul(c);
            sim.change_nightsoul(c, -all, MAX_POINTS);
        };
        sim.queue_char_task(c, c, spend, 2);
    } else {
        sim.queue_char_task(c, c, gain_from_plunge, h);
    }
    if fiery || cons >= 2 {
        sim.add_status(c, APEX_KEY, 140, true);
        if cons >= 6 {
            sim.add_energy(c, "varesa-c6", 30.0);
        }
    }
    st_of(sim, c).c2 = cons >= 2;
    let landed = cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy {
            return;
        }
        if std::mem::take(&mut st_of(sim, c).c2) {
            sim.add_energy(c, "varesa-c2", 11.5);
        }
        if sim.chars[c].cons >= 4 {
            sim.delete_mod(c, C4_KEY);
        }
    });
    let ap = sim.circle_on_player(Some(pt(0.0, 1.0)), if high { 5.0 } else { 3.0 });
    let a1 = a1_cb(sim, c);
    sim.queue_attack(ai, ap, h, h, vec![a1, landed]);
    r.on_removed = Some(removed_fn(c, |sim, next, &c| plunge_over(sim, c, next)));
    r
}

// --- passives and constellations ---

fn watch_atk(sim: &mut Sim, &c: &usize) {
    st_of(sim, c).a1_atk = sim.char_total_atk(c);
    sim.queue_char_task(c, c, watch_atk, 6);
}

fn a1(sim: &mut Sim, c: usize) {
    if sim.chars[c].ascension >= 1 {
        sim.add_status(c, A1_KEY, 300, true);
    }
}

fn a1_bonus(sim: &Sim, c: usize) -> Num {
    if sim.chars[c].ascension < 1 || !sim.status_active(c, A1_KEY) {
        return num(0.0);
    }
    state(sim, c).a1_atk * if sim.chars[c].cons >= 1 || sim.blessed(c) { 1.8 } else { 0.5 }
}

fn a1_cb(sim: &Sim, c: usize) -> Option<CbFn> {
    if sim.chars[c].ascension < 1 {
        return None;
    }
    cb(c, |sim, a, &c| {
        if a.target.kind() == TargetKind::Enemy {
            sim.delete_mod(c, A1_KEY);
        }
    })
}

fn fight(c: usize, abil: impl Into<String>, attack_tag: u8, mult: f64) -> AttackInfo {
    let mut ai = hit(c, abil, attack_tag, Element::Electro, mult);
    ai.additional_tags = vec![tag::NIGHTSOUL];
    ai.icd_tag = icd::TAG_VARESA_COMBAT_CYCLE;
    ai
}

/// The burst during Apex Drive.
fn kablam(sim: &mut Sim, c: usize) -> ActionInfo {
    if sim.chars[c].cons >= 1 {
        a1(sim, c);
    }
    let mut ai = fight(c, KABLAM, tag::PLUNGE, t::KABLAM[sim.chars[c].talent_burst() as usize]);
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = 75.0;
    ai.hitlag_factor = 0.1;
    ai.flat_dmg = a1_bonus(sim, c);
    let land = |sim: &mut Sim, (c, ai): &(usize, AttackInfo)| {
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), Some(pt(0.0, 1.0)), 7.5);
        let a1 = a1_cb(sim, *c);
        sim.queue_attack(ai.clone(), ap, 0, 0, vec![a1]);
        sim.delete_mod(*c, APEX_KEY);
    };
    sim.add_task((c, ai), land, KABLAM_HITMARK);
    sim.consume_energy_partial(c, 0, KABLAM_COST);
    st_of(sim, c).short_burst = true;
    use Action::*;
    let f = table(47, &[(Attack, 46), (Skill, 45), (Dash, 43), (Swap, 42)]);
    let mut r = abil_info(f, 42, AnimState::PlungeAttack);
    r.on_removed = Some(removed_fn(c, |sim, next, &c| {
        plunge_over(sim, c, next);
        st_of(sim, c).short_burst = false;
    }));
    r
}

impl Kit for Varesa {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        let (asc, cons) = (sim.chars[c].ascension, sim.chars[c].cons);
        if asc >= 1 {
            sim.queue_char_task(c, c, watch_atk, 6);
        }
        if asc >= 4 {
            sim.add_mod(c, Mod::stat(A4_KEY, -1, None, c, |sim, &c| Some(one_stat(st::ATKP, 0.35 * stacks(sim, c, A4_KEY) as f64))));
            sim.subscribe(Ev::NightsoulBurst, A4_KEY, c, |sim, _, &c| add_stack(sim, c, A4_KEY, 2, 720));
        }
        if cons >= 4 {
            let m = Mod::attack("varesa-c4", -1, c, |sim, ae, _, &c| {
                let burst = ae.info.attack_tag == tag::ELEMENTAL_BURST || ae.info.abil == KABLAM;
                (burst && (sim.blessed(c) || sim.status_active(c, APEX_KEY))).then(|| one_stat(st::DMGP, 1.0))
            });
            sim.add_mod(c, m);
        }
        if cons >= 6 {
            let m = Mod::attack("varesa-c6", -1, (), |_, ae, _, _| {
                let strong = ae.info.attack_tag == tag::ELEMENTAL_BURST || ae.info.attack_tag == tag::PLUNGE && ae.info.durability > 0.0;
                strong.then(|| {
                    let mut m = one_stat(st::CR, 0.1);
                    m[st::CD] = num(1.0);
                    m
                })
            });
            sim.add_mod(c, m);
        }
        Ok(())
    }

    fn action_stam(&self, sim: &Sim, c: usize, a: Action, _p: &Params) -> f64 {
        if a == Action::Charge && sim.status_active(c, FOLLOW_KEY) { 0.0 } else { sim.default_action_stam(c, a) }
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if a == Action::Skill && state(sim, c).free_skill {
            return (true, Failure::None);
        }
        if a == Action::Burst && sim.status_active(c, APEX_KEY) {
            if sim.edist.is_some() {
                unimplemented!("varesa's cheap burst with an energy distribution");
            }
            let ok = sim.flags.ignore_burst_energy || sim.chars[c].energy >= KABLAM_COST;
            return if ok { (true, Failure::None) } else { (false, Failure::InsufficientEnergy) };
        }
        sim.default_action_ready(c, a, p)
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        plunge_over(sim, c, AnimState::NormalAttack);
        if sim.status_active(c, FOLLOW_KEY) {
            return self.charge(sim, c, p);
        }
        let n = sim.chars[c].normal_counter as usize;
        let lvl = sim.chars[c].talent_attack() as usize;
        let (fiery, before, short) = (sim.blessed(c), sim.current_state(), state(sim, c).short_burst);
        let mut ai = if fiery {
            hit(c, format!("Fiery Passion {n}"), tag::NORMAL, Element::Electro, t::FIERY_ATTACK[n][lvl])
        } else {
            hit(c, format!("Normal {n}"), tag::NORMAL, Element::Electro, t::ATTACK[n][lvl])
        };
        ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        ai.can_be_defense_halted = true;
        if fiery || n == 2 {
            ai.hitlag_factor = 0.01;
            ai.hitlag_halt_frames = 1.8;
        }
        let windup = match (fiery, before) {
            (false, _) if n > 0 => 0,
            (false, AnimState::Burst) if short => 4,
            (true, AnimState::NormalAttack) => 0,
            (true, AnimState::Burst) => if short { 0 } else { 4 },
            _ => 6,
        };
        let ap = match (fiery, n) {
            (false, 0) => sim.box_on_player(Some(pt(0.0, -0.2)), 2.5, 2.5),
            (false, 1) => sim.box_on_player(Some(pt(0.0, -0.2)), 2.8, 3.5),
            (false, _) => sim.circle_on_player(Some(pt(0.0, 0.0)), 2.5),
            (true, 0) => sim.circle_on_player(Some(pt(0.0, 1.0)), 2.5),
            (true, 1) => sim.box_on_player(Some(pt(0.0, -0.5)), 4.0, 4.0),
            (true, _) => sim.box_on_player(Some(pt(0.0, -0.5)), 4.0, 4.5),
        };
        let (h, first, f) = normal(n, fiery);
        sim.queue_attack(ai, ap, h - windup, h - windup, vec![]);
        sim.chars[c].advance_normal_index();
        Ok(abil_info_offset(f, first, -windup, AnimState::NormalAttack))
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        plunge_over(sim, c, AnimState::ChargeAttack);
        use Action::*;
        let lvl = sim.chars[c].talent_attack() as usize;
        let (abil, mult, poise, f, skip) = if sim.blessed(c) {
            let f = table(143, &[(Attack, 142), (Skill, 141), (Burst, 141), (Dash, 142), (Walk, 141), (Swap, 138), (HighPlunge, 81)]);
            ("Fiery Passion Charged Attack", t::FIERY_CHARGED[lvl], 120.0, f, 58)
        } else {
            let f = table(143, &[(Attack, 142), (Charge, 141), (Skill, 142), (Walk, 142), (Swap, 139), (HighPlunge, 77)]);
            ("Charged Attack", t::CHARGED[lvl], 80.0, f, 57)
        };
        // right after the skill she is already in the air
        let fast = sim.status_active(c, FOLLOW_KEY);
        let mut ai = fight(c, if fast { format!("{abil} (Follow-Up Strike)") } else { abil.into() }, tag::EXTRA, mult);
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = poise;
        ai.hitlag_factor = 0.01;
        ai.hitlag_halt_frames = 1.8;
        ai.can_be_defense_halted = true;
        let (h, f) = if fast { (11, set(f, HighPlunge, f[HighPlunge as usize] - skip)) } else { (CHARGE_HITMARK, f) };
        if fast {
            sim.delete_mod(c, FOLLOW_KEY);
        }
        let ap = sim.circle_on_player(Some(pt(0.0, 0.7)), 3.5);
        sim.queue_attack(ai, ap, h, h, vec![]);
        Ok(abil_info(f, h, AnimState::ChargeAttack))
    }

    fn high_plunge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if sim.current_state() != AnimState::ChargeAttack {
            return falls::plunge(self, sim, c, p, true);
        }
        use Action::*;
        let fiery = sim.blessed(c);
        let h = if fiery { FIERY_PLUNGE_HITMARK } else { PLUNGE_HITMARK };
        let f = if fiery {
            table(90, &[(Attack, 47), (Charge, 46), (Skill, 47), (Burst, 47), (Dash, 40), (Jump, 79), (Swap, 45)])
        } else {
            table(72, &[(Attack, 40), (Charge, 47), (Skill, 40), (Burst, 40), (Dash, 40), (Jump, 51), (Swap, 37)])
        };
        Ok(strike(sim, c, p, true, h, abil_info(f, 40, AnimState::PlungeAttack)))
    }

    fn fall(&self, sim: &mut Sim, c: usize, p: &Params, high: bool) -> KResult<ActionInfo> {
        use Action::*;
        let (h, f) = match (sim.blessed(c), high) {
            (false, false) => (37, table(75, &[(Attack, 40), (Charge, 39), (Skill, 39), (Burst, 39), (Dash, 37), (Jump, 50), (Swap, 38)])),
            (false, true) => (38, table(77, &[(Attack, 39), (Charge, 40), (Skill, 39), (Burst, 39), (Dash, 38), (Jump, 49), (Swap, 39)])),
            (true, false) => (40, table(91, &[(Attack, 46), (Charge, 45), (Skill, 45), (Burst, 46), (Dash, 40), (Jump, 76), (Swap, 46)])),
            (true, true) => (40, table(91, &[(Attack, 47), (Charge, 47), (Skill, 47), (Burst, 47), (Dash, 40), (Jump, 77), (Swap, 46)])),
        };
        let fiery = sim.blessed(c);
        // without the blessing at the end of it she can walk a little earlier
        let step = |sim: &Sim, a: Action, (f, c, fiery): &(Frames, usize, bool)| if a == Walk && !*fiery && !sim.blessed(*c) { 72 } else { f[a as usize] };
        let r = ActionInfo::new((f, c, fiery), step, f[Invalid as usize], f[Dash as usize], AnimState::PlungeAttack);
        Ok(strike(sim, c, p, high, h, r))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        plunge_over(sim, c, AnimState::Skill);
        use Action::*;
        let lvl = sim.chars[c].talent_skill() as usize;
        let (abil, mult, h, f) = if sim.blessed(c) {
            let f = table(52, &[(Attack, 23), (Charge, 23), (Skill, 22), (Burst, 22), (Dash, 38), (Jump, 39), (Swap, 21)]);
            ("Fiery Passion Rush", t::FIERY_RUSH[lvl], 2, f)
        } else {
            ("Rush", t::RUSH[lvl], 5, table(43, &[(Attack, 22), (Charge, 22), (Burst, 22), (Dash, 37), (Jump, 37), (Swap, 21)]))
        };
        let mut ai = fight(c, abil, tag::ELEMENTAL_ART, mult);
        ai.strike_type = StrikeType::Pierce;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        let particles = if std::mem::take(&mut st_of(sim, c).free_skill) {
            None
        } else {
            st_of(sim, c).particles = true;
            sim.set_cd(c, Skill, 540);
            cb(c, |sim, a, &c| {
                if a.target.kind() == TargetKind::Enemy && std::mem::take(&mut st_of(sim, c).particles) {
                    let n = if sim.roll("varesa-particles", 0.5) { 3.0 } else { 2.0 };
                    let d = sim.chars[c].particle_delay;
                    sim.queue_particle("varesa", n, Element::Electro, d);
                }
            })
        };
        let ap = sim.combat.box_hit(PLAYER, sim.primary(), None, 0.1, 2.0);
        sim.queue_attack(ai, ap, h, h, vec![particles]);
        a1(sim, c);
        let gain = |sim: &mut Sim, &c: &usize| {
            sim.change_nightsoul(c, 20.0, MAX_POINTS);
        };
        sim.queue_char_task(c, c, gain, 5);
        sim.add_status(c, FOLLOW_KEY, 300, true);
        sim.delete_mod(c, APEX_KEY);
        Ok(abil_info(f, 21, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let apex = sim.status_active(c, APEX_KEY);
        if sim.chars[c].cons >= 4 && !apex && !sim.blessed(c) {
            sim.add_status(c, C4_KEY, 900, true);
        }
        if apex {
            return Ok(kablam(sim, c));
        }
        let lvl = sim.chars[c].talent_burst() as usize;
        let (abil, mult, poise) = if sim.blessed(c) {
            ("Fiery Passion Flying Kick", t::FIERY_KICK[lvl], 150.0)
        } else {
            ("Flying Kick", t::KICK[lvl], 100.0)
        };
        let mut ai = hit(c, abil, tag::ELEMENTAL_BURST, Element::Electro, mult);
        ai.additional_tags = vec![tag::NIGHTSOUL];
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = poise;
        ai.hitlag_factor = 0.1;
        let gain = |sim: &mut Sim, c: &usize| {
            sim.change_nightsoul(*c, MAX_POINTS, MAX_POINTS);
            gain_from_plunge(sim, c);
        };
        sim.queue_char_task(c, c, gain, 3);
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), Some(pt(0.0, 1.0)), 7.5);
        sim.queue_attack(ai, ap, BURST_HITMARK, BURST_HITMARK, vec![]);
        sim.consume_energy(c, 9);
        sim.set_cd(c, Action::Burst, 1080);
        use Action::*;
        let f = table(122, &[(Attack, 93), (Skill, 90), (Dash, 93), (Walk, 101), (Swap, 90)]);
        Ok(abil_info(f, 90, AnimState::Burst))
    }

    fn blessing_ends(&self, sim: &mut Sim, c: usize) {
        calm_down(sim, c);
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        match fields[0].as_str() {
            "nightsoul" => sim.nightsoul_condition(c, fields),
            _ => Err(format!("invalid character condition: .{}.{}", sim.chars[c].key, fields.join("."))),
        }
    }

    fn animation_start_delay(&self, sim: &Sim, c: usize, k: &str) -> i32 {
        match (k, sim.blessed(c)) {
            ("xingqiu-n0", true) => 23,
            ("xingqiu-n0", false) => 34,
            ("yelan-n0", true) => 5,
            ("yelan-n0", false) => 4,
            _ => 0,
        }
    }
}
