//! Lyney (pyro, bow): he pays with his HP for prop arrows. Each leaves a hat that strikes when its time is up, and the
//! skill blows all hats up at once.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, normal_cancel, one_stat, pt, set, table};
use crate::num::Num;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackCb, AttackInfo, AttackPattern, CbFn, Gadget, GadgetTyp, Pos, Snapshot, cb, gadget_fn};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::geom::Point;
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, lyney as t};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Lyney;

#[derive(Clone)]
struct State {
    /// Prop Surplus.
    stacks: i32,
    /// Frames from the end of a hat to its strike.
    travel: i32,
    /// The hats end by the skill now.
    blowing: bool,
    /// Hats are told apart by turns, because A1 pays once for each; when each kind was last paid.
    odd: bool,
    focus: i32,
    paid: [i32; 2],
    c2_src: i32,
}

crate::canon_struct!(State { stacks, travel, blowing, odd, focus } time { paid, c2_src });

const BURST_KEY: &str = "lyney-q";
const MARK_KEY: &str = "lyney-q-mark";
const THORN_ICD_KEY: &str = "lyney-aligned-icd";
const PARTICLE_ICD_KEY: &str = "lyney-particle-icd";
const C1_ICD_KEY: &str = "lyney-c1-icd";
const FIREWORK: &str = "Wondrous Trick: Miracle Parade (Explosive Firework)";

const ATTACK_HITMARKS: [&[i32]; 4] = [&[17], &[12], &[20, 29], &[29]];
const PROP_RELEASE: i32 = 103;
const BURST_DUR: i32 = 182;

fn attack_frames() -> [Frames; 4] {
    use Action::*;
    [
        set(set(normal_cancel(17, 32), Attack, 22), Aim, 22),
        set(set(normal_cancel(12, 34), Attack, 24), Walk, 31),
        set(set(normal_cancel(29, 86), Attack, 39), Aim, 81),
        set(normal_cancel(29, 66), Attack, 59),
    ]
}

pub fn new(sim: &mut Sim, c: usize, p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 4;
    ch.normal_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("lyney");
    let travel = p.get("pyrotechnic_travel").copied().unwrap_or(36) as i32;
    ch.state = Box::new(State { stacks: 0, travel, blowing: false, odd: false, focus: 0, paid: [-1; 2], c2_src: -1 });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn arrow(sim: &Sim) -> AttackPattern {
    sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -0.5)), 0.1, 1.0)
}

fn aimed_hit(c: usize, abil: &str, ele: Element, mult: f64, p: &Params) -> AttackInfo {
    let mut ai = hit(c, abil, tag::EXTRA, ele, mult);
    ai.strike_type = StrikeType::Pierce;
    ai.hit_weak_point = p.get("weakspot") == Some(&1);
    ai.hitlag_halt_frames = 7.2;
    ai.hitlag_factor = 0.01;
    ai.hitlag_on_headshot_only = true;
    ai.is_deployable = true;
    ai
}

/// C4: his charged attacks lower pyro resistance.
fn c4(sim: &Sim, c: usize) -> Option<CbFn> {
    if sim.chars[c].cons < 4 {
        return None;
    }
    cb((), |sim, a, _| {
        if let TargetRef::Enemy(e) = a.target {
            sim.enemy_add_resist_mod(e, "lyney-c4", 360, true, Element::Pyro, -0.2);
        }
    })
}

fn add_stack(sim: &mut Sim, c: usize) {
    let s = st_of(sim, c);
    s.stacks = (s.stacks + 1).min(5);
}

// --- prop arrows ---

fn prop_arrow(sim: &mut Sim, (c, ai, travel, c6_travel): &(usize, AttackInfo, i32, i32)) {
    let (c, travel) = (*c, *travel);
    if sim.chars[c].cons >= 6 {
        let mult = t::PROP_PYROTECHNIC[sim.chars[c].talent_attack() as usize] * 0.8;
        let mut ai = hit(c, "Pyrotechnic Strike: Reprised (C6)", tag::EXTRA, Element::Pyro, mult);
        ai.icd_tag = icd::TAG_LYNEY_END_BOOM;
        ai.icd_group = icd::GROUP_LYNEY_EXTRA;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 1.0);
        let c4 = c4(sim, c);
        sim.queue_attack(ai, ap, 0, *c6_travel, vec![c4]);
    }
    let (ap, c4) = (arrow(sim), c4(sim, c));
    sim.queue_attack(ai.clone(), ap, 0, travel, vec![c4]);
    let paid = pay(sim, c);
    let at = sim.combat.base(sim.combat.primary_target()).expect("a primary target").pos();
    sim.queue_char_task(c, (c, at, paid), prop_lands, travel);
}

/// He gives up to a fifth of his HP for a stack, but never goes below 60 %.
fn pay(sim: &mut Sim, c: usize) -> bool {
    if !sim.hp_above(c, 0.6) {
        return false;
    }
    let price = (sim.hp_ratio(c) - 0.6).min(0.2);
    sim.drain(c, price);
    add_stack(sim, c);
    true
}

fn prop_lands(sim: &mut Sim, &(c, at, paid): &(usize, Point, bool)) {
    let extra = sim.chars[c].cons >= 1 && !sim.status_active(c, C1_ICD_KEY);
    if extra {
        add_stack(sim, c);
        sim.add_status(c, C1_ICD_KEY, 900, true);
    }
    for _ in 0..1 + extra as usize {
        put_hat(sim, c, at, paid, 238);
    }
    if !sim.status_active(c, THORN_ICD_KEY) {
        sim.add_status(c, THORN_ICD_KEY, 360, true);
        let mut ai = hit(c, "Spiritbreath Thorn (lyney)", tag::EXTRA, Element::Pyro, t::PROP_ALIGNED[sim.chars[c].talent_attack() as usize]);
        ai.strike_type = StrikeType::Pierce;
        ai.durability = 0.0;
        let ap = sim.combat.circle_on_target(Pos::Point(at), None, 2.0);
        let c4 = c4(sim, c);
        sim.queue_attack(ai, ap, 42, 42, vec![c4]);
    }
}

// --- hats ---

fn hats(sim: &Sim) -> Vec<i32> {
    sim.combat.gadgets.iter().flatten().filter(|g| g.typ == GadgetTyp::GrinMalkinHat).map(|g| g.base.key).collect()
}

/// A new hat takes the place of the oldest if there is no room; `paid` — with HP, so that A1 works.
fn put_hat(sim: &mut Sim, c: usize, at: Point, paid: bool, dur: i32) {
    let old = hats(sim);
    if old.len() == if sim.chars[c].cons >= 1 { 2 } else { 1 } {
        sim.kill_gadget(old[0]);
    }
    let a1 = paid && sim.chars[c].ascension >= 1;
    let mult = t::PROP_PYROTECHNIC[sim.chars[c].talent_attack() as usize] + if a1 { 0.8 } else { 0.0 };
    let mut ai = hit(c, "Pyrotechnic Strike", tag::EXTRA, Element::Pyro, mult);
    ai.icd_tag = icd::TAG_LYNEY_END_BOOM;
    ai.icd_group = icd::GROUP_LYNEY_EXTRA;
    let snap = sim.snapshot(c, &mut ai);
    let s = st_of(sim, c);
    s.odd = !s.odd;
    let data = (c, ai, snap, at, a1.then_some(s.odd as usize));
    let mut g = Gadget::new(sim, at, 1.0, GadgetTyp::GrinMalkinHat);
    g.duration = dur;
    g.on_expiry = Some(gadget_fn(data.clone(), hat_ends));
    g.on_kill = Some(gadget_fn(data, hat_ends));
    sim.add_gadget(g);
}

fn hat_ends(sim: &mut Sim, _key: i32, (c, ai, snap, at, a1): &(usize, AttackInfo, Snapshot, Point, Option<usize>)) {
    let c = *c;
    let (mut ai, mut snap) = (ai.clone(), snap.clone());
    snap.source_frame = sim.f;
    let (ap, delay) = if st_of(sim, c).blowing {
        ai.icd_tag = icd::TAG_LYNEY_END_BOOM_ENHANCED;
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 90.0;
        (sim.combat.circle_on_target(Pos::Point(*at), None, 3.5), 13)
    } else {
        (sim.combat.circle_hit(PLAYER, sim.primary(), None, 1.0), st_of(sim, c).travel)
    };
    let energy = a1.and_then(|which| cb((c, which), refund));
    let c4 = c4(sim, c);
    sim.queue_attack_with_snap(ai, snap, ap, delay, vec![energy, c4]);
}

fn refund(sim: &mut Sim, a: &AttackCb<'_>, &(c, which): &(usize, usize)) {
    let f = sim.f;
    if a.target.kind() == TargetKind::Enemy && std::mem::replace(&mut st_of(sim, c).paid[which], f) != f {
        sim.add_energy(c, "lyney-a1", 3.0);
    }
}

// --- the skill and the burst ---

fn bewilder(sim: &mut Sim, (c, ai, ap, heal, bonus): &(usize, AttackInfo, AttackPattern, Num, Num)) {
    let c = *c;
    sim.queue_attack(ai.clone(), ap.clone(), 0, 0, vec![cb(c, particles)]);
    st_of(sim, c).blowing = true;
    for h in hats(sim) {
        sim.kill_gadget(h);
    }
    st_of(sim, c).blowing = false;
    sim.heal_with(c, c, *heal, *bonus);
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 18, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("lyney", 5.0, Element::Pyro, d);
    }
}

/// The cat hits every enemy it comes near once.
fn parade(sim: &mut Sim, &c: &usize) {
    if !sim.status_active(c, BURST_KEY) {
        return;
    }
    let ai = hit(c, "Wondrous Trick: Miracle Parade", tag::ELEMENTAL_BURST, Element::Pyro, t::BURST[sim.chars[c].talent_burst() as usize]);
    let near = sim.circle_on_player(None, 4.0);
    for e in sim.combat.enemies_within(&near) {
        if !sim.combat.enemies[e].status_active(MARK_KEY, sim.f) {
            let ap = sim.combat.single_target(sim.combat.enemies[e].base.key);
            sim.queue_attack(ai.clone(), ap, 0, 0, vec![]);
            let left = sim.mod_duration(c, BURST_KEY);
            sim.enemy_add_status(e, MARK_KEY, left, true);
        }
    }
    sim.queue_char_task(c, c, parade, 9);
}

fn firework(sim: &mut Sim, c: usize) {
    if !sim.status_active(c, BURST_KEY) {
        return;
    }
    sim.delete_mod(c, BURST_KEY);
    for e in 0..sim.combat.enemies.len() {
        sim.enemy_delete_status(e, MARK_KEY);
    }
    let ai = hit(c, FIREWORK, tag::ELEMENTAL_BURST, Element::Pyro, t::EXPLOSIVE_FIREWORK[sim.chars[c].talent_burst() as usize]);
    let ap = sim.circle_on_player(None, 6.0);
    sim.queue_attack(ai, ap, 6, 6, vec![]);
    let at = sim.combat.player.pos();
    put_hat(sim, c, at, false, 245);
    add_stack(sim, c);
}

/// C2: critical damage grows every two seconds on the field.
fn focus(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    if st_of(sim, c).c2_src == src && sim.player.active == c && st_of(sim, c).focus < 3 {
        st_of(sim, c).focus += 1;
        sim.queue_char_task(c, (c, At(src)), focus, 120);
    }
}

impl Kit for Lyney {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension >= 4 {
            let pyro = sim.chars.iter().filter(|x| x.element == Element::Pyro).count();
            let dmg = (0.6 + (pyro - 1) as f64 * 0.2).min(1.0);
            sim.add_mod(c, Mod::attack("lyney-a4", -1, dmg, |sim, _, t, &dmg| sim.aura_contains(t, Element::Pyro).then(|| one_stat(st::DMGP, dmg))));
        }
        if sim.chars[c].cons >= 2 {
            sim.subscribe(Ev::CharacterSwap, "lyney-c2-swap", c, |sim, a, &c| {
                let Args::Swap { prev, next } = *a else { return };
                let f = sim.f;
                if prev == c {
                    let s = st_of(sim, c);
                    (s.c2_src, s.focus) = (-1, 0);
                } else if next == c {
                    st_of(sim, c).c2_src = f;
                    sim.queue_char_task(c, (c, At(f)), focus, 120);
                }
            });
            sim.add_mod(c, Mod::stat("lyney-c2", -1, Some(st::CD), c, |sim, &c| Some(one_stat(st::CD, sim.kit_state_ref::<State>(c).focus as f64 * 0.2))));
        }
        Ok(())
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if a == Action::Skill && sim.status_active(c, BURST_KEY) {
            return (true, Failure::None);
        }
        sim.default_action_ready(c, a, p)
    }

    fn next_queue_item_is_valid(&self, sim: &Sim, c: usize, _k: usize, a: Action, _p: &Params) -> KResult<()> {
        if a == Action::Aim && sim.player.last_action.typ == Action::Attack && sim.chars[sim.player.active].normal_counter == 0 {
            return Err("cannot use aim after n4".into());
        }
        sim.default_next_queue_item_is_valid(c, a)
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        match fields[0].as_str() {
            "propSurplusStacks" => Ok(Value::Int(sim.kit_state_ref::<State>(c).stacks as i64)),
            f => Err(format!("invalid character condition: .lyney.{f}")),
        }
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let travel = p.get("travel").copied().unwrap_or(10) as i32;
        let ap = arrow(sim);
        for (i, &h) in ATTACK_HITMARKS[n].iter().enumerate() {
            let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Physical, t::ATTACK[n][i][sim.chars[c].talent_attack() as usize]);
            ai.strike_type = StrikeType::Pierce;
            sim.queue_attack(ai, ap.clone(), h, h + travel, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n][ATTACK_HITMARKS[n].len() - 1]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn aimed(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_attack() as usize;
        let get = |k, d| p.get(k).copied().unwrap_or(d) as i32;
        let travel = get("travel", 10);
        let frames = |all, h| table(all, &[(Action::Dash, h), (Action::Jump, h)]);
        let (ai, h, len) = match get("hold", 2) {
            0 => (aimed_hit(c, "Aimed Shot", Element::Physical, t::AIM[lvl], p), 15, 23),
            1 => (aimed_hit(c, "Fully-Charged Aimed Shot", Element::Pyro, t::FULLAIM[lvl], p), 72, 80),
            2 => {
                let ai = aimed_hit(c, "Fully-Charged Aimed Shot (Prop Arrow)", Element::Pyro, t::PROP[lvl], p);
                sim.queue_char_task(c, (c, ai, travel, get("c6_travel", 10)), prop_arrow, PROP_RELEASE);
                return Ok(abil_info(frames(111, PROP_RELEASE), PROP_RELEASE, AnimState::Aim));
            }
            h => return Err(format!("invalid hold param supplied, got {h}")),
        };
        let (ap, c4) = (arrow(sim), c4(sim, c));
        sim.queue_attack(ai, ap, h, h + travel, vec![c4]);
        Ok(abil_info(frames(len, h), h, AnimState::Aim))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        if sim.status_active(c, BURST_KEY) {
            firework(sim, c);
            return Ok(abil_info(table(39, &[(Attack, 14), (Aim, 14), (Skill, 14), (Dash, 8), (Jump, 7), (Swap, 28)]), 7, AnimState::Skill));
        }
        let lvl = sim.chars[c].talent_skill() as usize;
        let stacks = std::mem::take(&mut st_of(sim, c).stacks) as f64;
        let ai = hit(c, "Bewildering Lights", tag::ELEMENTAL_ART, Element::Pyro, t::SKILL[lvl] + t::SKILL_BONUS[lvl] * stacks);
        let heal = sim.char_max_hp(c) * (0.2 * stacks);
        let bonus = sim.char_stat(c, st::HEAL);
        let ap = sim.circle_on_player(Some(pt(0.0, 5.5)), 5.5);
        sim.queue_char_task(c, (c, ai, ap, heal, bonus), bewilder, 18);
        sim.set_cd_with_delay(c, Skill, 900, 15);
        Ok(abil_info(table(42, &[(Dash, 43), (Swap, 41)]), 41, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let start = |sim: &mut Sim, &c: &usize| {
            sim.add_status(c, BURST_KEY, BURST_DUR, true);
            sim.queue_char_task(c, c, parade, 12);
            sim.queue_char_task(c, c, |sim, &c| firework(sim, c), BURST_DUR);
        };
        sim.queue_char_task(c, c, start, 100);
        sim.set_cd(c, Action::Burst, 900);
        sim.consume_energy(c, 8);
        use Action::*;
        Ok(abil_info(table(321, &[(Attack, 297), (Aim, 297), (Skill, 101), (Dash, 287), (Jump, 285), (Swap, 283)]), 101, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" => 12,
            "yelan-n0" => 5,
            _ => 0,
        }
    }
}
