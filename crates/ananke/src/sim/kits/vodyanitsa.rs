//! Vodyanitsa (hydro, catalyst): her song heals the active character, strikes with a horn and lowers hydro and cryo
//! resistance. Under it stellar vortices turn into wandering ones, and hits of the party with hydro, cryo or stellar
//! swirl take her max HP as extra damage while she has stacks for them. No plunging attacks: gcsim has none.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, abil_info_offset, attack_info_windup, hit, normal_cancel, one_stat, set, table};
use crate::num::{Num, num};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackEvent, AttackInfo, CbFn, GadgetTyp, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, vodyanitsa as t};
use crate::sim::types::{Action, AnimState, Element, Params, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Vodyanitsa;

#[derive(Clone, Default)]
struct State {
    skill_src: i32,
    /// Until when the last blast of a wandering vortex counts as a vortex on the field.
    wandering: i32,
    /// Stacks of A4 for the active character and for the others.
    lead: i32,
    chorus: i32,
    /// Who has put A4 into the shared reaction that is about to land.
    lead_in: bool,
    chorus_in: bool,
    /// Stacks of C4.
    c4: i32,
}

crate::canon_struct!(State { lead, chorus, lead_in, chorus_in, c4 } time { skill_src, wandering });

const SKILL_KEY: &str = "vodyanitsa-skill";
const PARTICLE_ICD_KEY: &str = "vodyanitsa-particle-icd";
const A1_KEY: &str = "vodyanitsa-a1";
const A4_KEY: &str = "vodyanitsa-a4";
const C2_KEY: &str = "vodyanitsa-c2";
const C6_KEY: &str = "vodyanitsa-c6";

/// How much longer the Radiance of stellar swirl lasts, a flag of the reaction itself.
const BONUS_DUR_KEY: &str = "stellar-swirl-bonus-dur";

const SKILL_DUR: i32 = 1042;
const ATTACK_HITMARKS: [i32; 4] = [13, 13, 23, 34];
const CHARGE_HITMARK: i32 = 37;

fn attack_frames() -> [Frames; 4] {
    use Action::*;
    [
        set(set(normal_cancel(13, 26), Attack, 20), Walk, 24),
        set(set(normal_cancel(13, 34), Attack, 30), Charge, 28),
        set(set(normal_cancel(23, 48), Attack, 37), Charge, 36),
        set(set(normal_cancel(34, 105), Attack, 67), Walk, 99),
    ]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 4;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.body = super::body("vodyanitsa");
    ch.state = Box::new(State { skill_src: -1, wandering: -1, ..State::default() });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn song_dur(sim: &Sim, c: usize) -> i32 {
    SKILL_DUR + if sim.chars[c].cons >= 2 { 9 * 60 } else { 0 }
}

// --- the song ---

fn particle_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 12, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("vodyanitsa", 1.0, Element::Hydro, d);
    })
}

fn shred_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        let TargetRef::Enemy(e) = a.target else { return };
        let by = -t::SKILL_SHRED[sim.chars[c].talent_skill() as usize];
        sim.enemy_add_resist_mod(e, "vodyanitsa-skill-hydro", 360, true, Element::Hydro, by);
        sim.enemy_add_resist_mod(e, "vodyanitsa-skill-cryo", 360, true, Element::Cryo, by);
    })
}

fn skill_hit(sim: &mut Sim, c: usize, abil: &str, mult: &[f64]) -> AttackInfo {
    let mut ai = hit(c, abil, tag::ELEMENTAL_ART, Element::Hydro, mult[sim.chars[c].talent_skill() as usize]);
    ai.icd_tag = icd::TAG_ELEMENTAL_ART;
    ai.use_hp = true;
    ai
}

fn singing(sim: &Sim, c: usize, src: i32) -> bool {
    sim.status_active(c, SKILL_KEY) && state(sim, c).skill_src == src
}

fn horn(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    if !singing(sim, c, src) {
        return;
    }
    let ai = skill_hit(sim, c, "Horn of Spring's Call", t::SKILL_DOT);
    let ap = sim.combat.circle_on_target(sim.primary(), None, 3.0);
    sim.queue_attack(ai, ap, 0, 0, vec![particle_cb(c), shred_cb(c)]);
    c2(sim, c);
    sim.add_task((c, At(src)), horn, 176);
}

fn verse(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    if !singing(sim, c, src) {
        return;
    }
    let l = sim.chars[c].talent_skill() as usize;
    let amount = sim.char_max_hp(c) * t::SKILL_HEAL_RATIO[l] + t::SKILL_HEAL_FLAT[l];
    let more = c4(sim, c);
    let bonus = sim.char_stat(c, st::HEAL) + more;
    sim.heal_with(c, sim.player.active, amount, bonus);
    c1(sim, c);
    sim.add_task((c, At(src)), verse, 88);
}

// --- A1: wandering vortices ---

fn vortex(sim: &mut Sim, key: i32) {
    if let Some(g) = sim.combat.gadget_mut(key) {
        g.typ = GadgetTyp::WanderingVortex;
    }
    shred_anemo(sim);
}

fn shred_anemo(sim: &mut Sim) {
    let near = sim.circle_on_player(None, 5.0);
    for e in 0..sim.combat.enemies.len() {
        if sim.combat.enemies[e].base.within(&near) {
            sim.enemy_add_resist_mod(e, A1_KEY, 360, true, Element::Anemo, -0.35);
        }
    }
}

/// A wandering vortex is on the field or has gone off a short time ago.
fn wandering(sim: &Sim, c: usize) -> bool {
    sim.f < state(sim, c).wandering || sim.combat.gadgets.iter().flatten().any(|g| g.typ == GadgetTyp::WanderingVortex)
}

// --- A4: extra damage for stacks ---

fn stacks(sim: &mut Sim, c: usize, who: usize) -> &mut i32 {
    let active = who == sim.player.active;
    let s = st_of(sim, c);
    if active { &mut s.lead } else { &mut s.chorus }
}

/// `per` for each thousand of max HP above forty.
fn from_hp(sim: &Sim, c: usize, per: f64, most: f64) -> Num {
    ((sim.char_max_hp(c) - 40000.0) * per / 1000.0).min(most).max(0.0)
}

/// A share of a character in stellar swirl; the stack goes when the reaction lands.
fn a4_share(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Hit { atk, .. } = a else { return };
    let who = atk.info.actor;
    if atk.info.attack_tag != tag::REACTION_STELLAR_SWIRL || !sim.status_active(c, A4_KEY) || *stacks(sim, c, who) == 0 || !wandering(sim, c) {
        return;
    }
    atk.info.flat_dmg += from_hp(sim, c, 260.0, 6500.0);
    let active = who == sim.player.active;
    let s = st_of(sim, c);
    if active {
        s.lead_in = true;
    } else {
        s.chorus_in = true;
    }
}

fn a4_hit(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Hit { atk, .. } = a else { return };
    if !sim.status_active(c, A4_KEY) {
        return;
    }
    let more = match atk.info.attack_tag {
        tag::REACTION_STELLAR_SWIRL => {
            if wandering(sim, c) {
                // however many of them are off the field, only one stack goes
                let s = st_of(sim, c);
                s.lead = (s.lead - i32::from(std::mem::take(&mut s.lead_in))).max(0);
                s.chorus = (s.chorus - i32::from(std::mem::take(&mut s.chorus_in))).max(0);
            }
            return;
        }
        tag::DIRECT_STELLAR_SWIRL if wandering(sim, c) => (260.0, 6500.0),
        tag::NORMAL | tag::EXTRA | tag::PLUNGE | tag::ELEMENTAL_ART | tag::ELEMENTAL_ART_HOLD | tag::ELEMENTAL_BURST
            if matches!(atk.info.element, Element::Cryo | Element::Hydro) && !wandering(sim, c) =>
        {
            (140.0, 3500.0)
        }
        _ => return,
    };
    let n = stacks(sim, c, atk.info.actor);
    if *n > 0 {
        *n -= 1;
        atk.info.flat_dmg += from_hp(sim, c, more.0, more.1);
    }
}

// --- constellations ---

/// C1: every healing gives attack to the party.
fn c1(sim: &mut Sim, c: usize) {
    if sim.chars[c].cons < 1 {
        return;
    }
    for i in 0..sim.chars.len() {
        let m = Mod::stat("vodyanitsa-c1", 300, Some(st::ATK), c, |sim, &c| Some(one_stat(st::ATK, sim.char_max_hp(c) * 0.008)));
        sim.add_mod(i, m.hitlag());
    }
}

/// C2 is for the active character, with C6 for everyone.
fn c2_for(sim: &Sim, c: usize, who: usize) -> bool {
    sim.chars[c].cons >= 6 || who == sim.player.active
}

/// C2: after a strike of the horn the crits of the party are better.
fn c2(sim: &mut Sim, c: usize) {
    if sim.chars[c].cons < 2 {
        return;
    }
    for i in 0..sim.chars.len() {
        let m = Mod::attack(C2_KEY, 300, c, |sim, atk, _, &c| {
            if !c2_for(sim, c, atk.info.actor) {
                None
            } else if wandering(sim, c) {
                (atk.info.attack_tag == tag::DIRECT_STELLAR_SWIRL).then(|| one_stat(st::CD, 0.6))
            } else {
                matches!(atk.info.element, Element::Cryo | Element::Hydro).then(|| one_stat(st::CD, 0.5))
            }
        });
        sim.add_mod(i, m);
    }
}

fn c2_share(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Hit { atk, .. } = a else { return };
    let who = atk.info.actor;
    if atk.info.attack_tag == tag::REACTION_STELLAR_SWIRL && c2_for(sim, c, who) && sim.status_active(who, C2_KEY) && wandering(sim, c) {
        atk.snapshot.stats[st::CD] += 0.6;
    }
}

/// C4: a healthy character gives her max HP, a hurt one is healed better by the returned bonus.
fn c4(sim: &mut Sim, c: usize) -> f64 {
    if sim.chars[c].cons < 4 {
        return 0.0;
    }
    if sim.hp_ratio(sim.player.active) < 0.4 {
        return 0.5;
    }
    st_of(sim, c).c4 += 1;
    sim.queue_char_task(c, c, |sim, &c| st_of(sim, c).c4 -= 1, 360);
    let m = Mod::stat("vodyanitsa-c4", 360, Some(st::HPP), c, |sim, &c| Some(one_stat(st::HPP, f64::from(state(sim, c).c4.min(3)) * 0.2)));
    sim.add_mod(c, m.hitlag());
    0.0
}

fn c6_elevate(sim: &mut Sim, c: usize, atk: &mut AttackEvent, kind: u8) {
    if atk.info.attack_tag == kind && sim.status_active(c, SKILL_KEY) {
        atk.info.elevation += 0.25;
    }
}

impl Kit for Vodyanitsa {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        let (asc, cons) = (sim.chars[c].ascension, sim.chars[c].cons);
        if asc >= 1 {
            sim.subscribe(Ev::StellarVortex, A1_KEY, c, |sim, a, &c| {
                if let Args::Gadget(key) = *a {
                    if sim.status_active(c, SKILL_KEY) {
                        vortex(sim, key);
                    }
                }
            });
            sim.subscribe(Ev::StellarVortexDetonate, "vodyanitsa-ssw", c, |sim, a, &c| {
                let Args::Vortex { gadget, .. } = *a else { return };
                if sim.combat.gadget(gadget).is_some_and(|g| g.typ == GadgetTyp::WanderingVortex) {
                    st_of(sim, c).wandering = sim.f + 300;
                    shred_anemo(sim);
                }
            });
        }
        if asc >= 4 {
            sim.subscribe(Ev::SpecialReactionAttack, A4_KEY, c, a4_share);
            sim.subscribe(Ev::EnemyHit, A4_KEY, c, a4_hit);
        }
        if cons >= 2 {
            sim.subscribe(Ev::SpecialReactionAttack, C2_KEY, c, c2_share);
        }
        if cons >= 6 {
            sim.subscribe(Ev::ApplyAttack, C6_KEY, c, |sim, a, &c| {
                if let Args::Attack(atk) = a {
                    c6_elevate(sim, c, atk, tag::DIRECT_STELLAR_SWIRL);
                }
            });
            sim.subscribe(Ev::SpecialReactionAttack, C6_KEY, c, |sim, a, &c| {
                if let Args::Hit { atk, .. } = a {
                    c6_elevate(sim, c, atk, tag::REACTION_STELLAR_SWIRL);
                }
            });
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let windup = match sim.current_state() {
            _ if n > 0 => 0,
            AnimState::ChargeAttack | AnimState::NormalAttack | AnimState::Skill => 9,
            AnimState::Burst => 2,
            _ => 0,
        };
        let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Hydro, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        let ap = if n == 3 { sim.combat.box_hit(PLAYER, sim.primary(), None, 2.0, 10.0) } else { sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.7) };
        let h = ATTACK_HITMARKS[n];
        sim.queue_attack(ai, ap, h + windup, h + windup + p.get("travel").copied().unwrap_or(10) as i32, vec![]);
        let r = attack_info_windup(sim, c, &attack_frames(), h, windup);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        let windup = match sim.current_state() {
            AnimState::Idle | AnimState::Burst => 15,
            AnimState::Skill => 17,
            AnimState::ChargeAttack => 32,
            _ => 0,
        };
        let ai = hit(c, "Charge Attack", tag::EXTRA, Element::Hydro, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        let ap = sim.combat.circle_on_target(sim.primary(), None, 2.0);
        let h = CHARGE_HITMARK + windup;
        sim.queue_attack(ai, ap, h, h + p.get("travel").copied().unwrap_or(10) as i32, vec![]);
        let f = table(60, &[(Charge, 46), (Skill, 41), (Burst, 39), (Dash, 37), (Jump, 37), (Walk, 53), (Swap, 45)]);
        Ok(abil_info_offset(f, CHARGE_HITMARK, windup, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        let ai = skill_hit(sim, c, "Rechitativ: Sonorous Dawn", t::SKILL);
        let ap = sim.circle_on_player(None, 5.5);
        sim.queue_attack(ai, ap, 34, 34, vec![particle_cb(c), shred_cb(c)]);
        let src = sim.f;
        st_of(sim, c).skill_src = src;
        sim.add_task((c, At(src)), verse, 139);
        sim.add_task((c, At(src)), horn, 34 + 190);
        let dur = song_dur(sim, c);
        sim.add_status(c, SKILL_KEY, dur, false);
        sim.set_cd(c, Skill, 960);
        if sim.chars[c].ascension >= 1 {
            let old: Vec<i32> = sim.combat.gadgets.iter().flatten().filter(|g| g.typ == GadgetTyp::StellarVortex).map(|g| g.base.key).collect();
            for key in old {
                vortex(sim, key);
            }
            sim.custom.insert(BONUS_DUR_KEY.into(), 240.0);
            sim.add_task(
                (c, At(src)),
                |sim, &(c, At(src))| {
                    if state(sim, c).skill_src == src {
                        sim.custom.insert(BONUS_DUR_KEY.into(), 0.0);
                    }
                },
                dur,
            );
        }
        if sim.chars[c].ascension >= 4 {
            let s = st_of(sim, c);
            (s.lead, s.chorus) = (25, 10);
            sim.add_status(c, A4_KEY, 1800, true);
        }
        if sim.chars[c].cons >= 6 {
            let mut stats = one_stat(st::CRYOP, 0.6);
            stats[st::HYDROP] = num(0.6);
            for i in 0..sim.chars.len() {
                sim.add_mod(i, Mod::stat_const(C6_KEY, dur, None, stats));
            }
        }
        Ok(abil_info(table(59, &[(Attack, 57), (Charge, 57), (Skill, 58), (Burst, 58), (Dash, 57), (Walk, 57), (Swap, 57)]), 34, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        let l = sim.chars[c].talent_burst() as usize;
        let mult = t::BURST[l] + if sim.status_active(c, SKILL_KEY) { t::BURST_BONUS[l] } else { 0.0 };
        let mut ai = hit(c, "Sink With Thee", tag::ELEMENTAL_BURST, Element::Hydro, mult);
        ai.durability = 50.0;
        ai.use_hp = true;
        let ap = sim.circle_on_player(None, 5.0);
        sim.queue_attack(ai, ap, 95, 95, vec![]);
        sim.consume_energy(c, 8);
        sim.set_cd(c, Burst, 900);
        Ok(abil_info(table(102, &[(Attack, 101), (Charge, 99), (Dash, 101), (Jump, 101), (Walk, 100), (Swap, 99)]), 99, AnimState::Burst))
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        let on = sim.status_active(c, A4_KEY);
        let s = state(sim, c);
        let n = match fields[0].as_str() {
            "lead-vocal" => s.lead,
            "chorus" => s.chorus,
            _ => return Err(format!("invalid character condition: .vodyanitsa.{}", fields.join("."))),
        };
        Ok(Value::Int(if on { i64::from(n) } else { 0 }))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" | "yelan-n0" => 5,
            _ => 0,
        }
    }
}
