//! Dori (electro, claymore): the lamp of her burst heals the active hero and gives them energy.
//! Plunging attacks are not here: in gcsim she only plunges with the help of Xianyun.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, queue_own_hit, table};
use crate::num::{Num, Real, num};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackInfo, AttackPattern, CbFn, Pos, Snapshot, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::mods::{Kind, Mod, amount_fn};
use crate::sim::react::MAX_CHARS;
use crate::sim::tables::{dori as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Dori;

#[derive(Clone, Default)]
struct State {
    /// The skills that have already sent their rounds and given the energy of A4.
    sold: i32,
    a4_paid: i32,
    /// From when the lamp of this burst can put electro on each hero again.
    charge_ready: [i32; MAX_CHARS],
}

crate::canon_struct!(State {} time { sold, a4_paid } until { charge_ready });

const C6_KEY: &str = "dori-c6";
const C6_ICD_KEY: &str = "dori-c6-heal-icd";
const A1_KEY: &str = "dori-a1";
const PARTICLE_ICD_KEY: &str = "dori-particle-icd";
const LAMP_EVERY: i32 = 180;

const ATTACK_HITMARKS: [&[i32]; 3] = [&[27], &[19, 33], &[60]];

fn attack_frames() -> [Frames; 3] {
    [normal_cancel(27, 44), normal_cancel(33, 46), normal_cancel(60, 108)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 80.0;
    ch.normal_hit_num = 3;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("dori");
    ch.state = Box::new(State { sold: -1, a4_paid: -1, ..State::default() });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

// --- the skill ---

/// Two more rounds, three with C1, fly to the enemy after the first hit.
fn after_sales(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    let src = a.atk.source_frame;
    if std::mem::replace(&mut st_of(sim, c).sold, src) == src {
        return;
    }
    let mut ai = hit(c, "After-Sales Service Round", tag::ELEMENTAL_ART, Element::Electro, t::SKILL_AFTER[sim.chars[c].talent_skill() as usize]);
    ai.icd_tag = icd::TAG_ELEMENTAL_ART;
    let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 1.0);
    for &h in &[46, 59, 59][..if sim.chars[c].cons >= 1 { 3 } else { 2 }] {
        sim.queue_attack(ai.clone(), ap.clone(), 0, h, vec![]);
    }
}

/// A4: the skill gives her five energy for every 100 % of energy recharge, fifteen at most.
fn a4(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    let src = a.atk.source_frame;
    if a.target.kind() == TargetKind::Enemy && std::mem::replace(&mut st_of(sim, c).a4_paid, src) != src {
        let e = (a.atk.snapshot.stats[st::ER].pin() * 5.0).min(15.0);
        sim.add_energy(c, "dori-a4", e);
    }
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 90, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("dori", 2.0, Element::Electro, d);
    }
}

/// C6: for three seconds after the skill her attacks are electro and heal the party.
fn c6(sim: &Sim, c: usize) -> Option<CbFn> {
    if sim.chars[c].cons < 6 || !infused(sim, c) {
        return None;
    }
    cb(c, |sim, a, &c| {
        if a.target.kind() == TargetKind::Enemy && sim.player.active == c && infused(sim, c) && !sim.status_active(c, C6_ICD_KEY) {
            sim.add_status(c, C6_ICD_KEY, 6, true);
            let amount = sim.char_max_hp(c) * 0.04;
            sim.heal_all(c, amount);
        }
    })
}

fn infused(sim: &Sim, c: usize) -> bool {
    sim.player.infusion[c].as_ref().is_some_and(|i| i.key == C6_KEY && i.expiry >= sim.f as f64)
}

/// A1: electro reactions of the active hero make the skill ready a second sooner, once in three seconds.
fn a1(sim: &mut Sim, a: &mut Args<'_>, &(c, gadgets): &(usize, bool)) {
    let Args::Hit { target, atk } = a else { return };
    if atk.info.actor == sim.player.active && (gadgets || matches!(target, TargetRef::Enemy(_))) && !sim.status_active(c, A1_KEY) {
        sim.add_status(c, A1_KEY, 180, true);
        sim.reduce_action_cooldown(c, Action::Skill, 60);
    }
}

// --- the lamp ---

/// The cord between the lamp and the hero hits, and from time to time puts electro on the hero.
fn cord(sim: &mut Sim, (c, ai, snap, area): &(usize, AttackInfo, Snapshot, AttackPattern)) {
    if !sim.combat.player.within(area) {
        return;
    }
    let (me, lamp) = (sim.combat.player.pos(), area.shape.pos());
    let dist = me.sub(lamp).mag2().sqrt();
    let ap = sim.combat.box_hit(PLAYER, Pos::Point(lamp), Some(pt(0.0, -dist)), 1.0, dist);
    sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap, 0, vec![]);
    let who = sim.player.active;
    // it counts as damage to the hero, but takes nothing
    sim.drain_by_damage(who, num(0.0));
    let f = sim.f;
    if st_of(sim, *c).charge_ready[who] <= f {
        let dur = if sim.combat.player_aura.any() { 25.0 } else { 20.0 };
        sim.self_infusion(Element::Electro, dur, 570);
        st_of(sim, *c).charge_ready[who] = f + LAMP_EVERY + 1;
    }
    if sim.chars[*c].cons >= 4 {
        if sim.chars[who].hp_ratio < 0.5 {
            sim.add_mod(who, Mod::new("dori-c4-healbonus", 48, Kind::HealBonus(amount_fn((), |_, _| num(0.5)))).hitlag());
        }
        let half = sim.chars[who].energy_max * 0.5;
        if sim.energy_below(who, half) {
            sim.add_mod(who, Mod::stat_const("dori-c4-er-bonus", 48, Some(st::ER), one_stat(st::ER, 0.3)).hitlag());
        }
    }
}

/// Every two seconds the lamp heals and gives energy; with C2 it also sends a round.
fn serve(sim: &mut Sim, (c, bonus, area, travel): &(usize, Num, AttackPattern, i32)) {
    let c = *c;
    if !sim.combat.player.within(area) {
        return;
    }
    if sim.chars[c].cons >= 2 {
        let mut ai = hit(c, "Special Franchise (C2)", tag::NONE, Element::Electro, 0.5);
        ai.icd_tag = icd::TAG_DORI_C2;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 1.0);
        sim.queue_attack(ai, ap, 0, *travel, vec![]);
    }
    let l = sim.chars[c].talent_burst() as usize;
    let amount = sim.char_max_hp(c) * t::BURSTHEALPP[l] + t::BURSTHEALFLAT[l];
    let who = sim.player.active;
    sim.heal_with(c, who, amount, *bonus);
    sim.add_energy(who, "Alcazarzaray's Exactitude: Energy Regen", t::BURSTENERGY[l]);
}

impl Kit for Dori {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension >= 1 {
            for ev in [
                Ev::Overload, Ev::ElectroCharged, Ev::LunarCharged, Ev::Superconduct, Ev::StellarConduct, Ev::Quicken, Ev::Aggravate,
                Ev::Hyperbloom, Ev::CrystallizeElectro, Ev::SwirlElectro,
            ] {
                sim.subscribe(ev, A1_KEY, (c, ev == Ev::Hyperbloom), a1);
            }
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let c6 = c6(sim, c);
        let ap = sim.circle_on_player(Some(pt(0.0, if n == 2 { 1.0 } else { 0.5 })), 2.0);
        for (i, &h) in ATTACK_HITMARKS[n].iter().enumerate() {
            let mut ai = melee_hit(c, n, StrikeType::Blunt, t::AUTO[n][i][sim.chars[c].talent_attack() as usize], [0.1, 0.0, 0.08][n]);
            ai.poise_dmg = [95.22, 46.5175, 127.42][n];
            ai.can_be_defense_halted = n != 1;
            queue_own_hit(sim, c, ai, ap.clone(), h, vec![c6.clone()]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n][ATTACK_HITMARKS[n].len() - 1]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        const RELEASE: i32 = 16;
        let mut ai = hit(c, "Troubleshooter Shot", tag::ELEMENTAL_ART, Element::Electro, t::SKILL[sim.chars[c].talent_skill() as usize]);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        if sim.chars[c].cons >= 6 {
            sim.infuse_weapon(c, C6_KEY, Element::Electro, 228, &[tag::NORMAL, tag::EXTRA, tag::PLUNGE]);
        }
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 1.0);
        let a4 = if sim.chars[c].ascension >= 4 { cb(c, a4) } else { None };
        let at = RELEASE + p.get("travel").copied().unwrap_or(10) as i32;
        sim.queue_attack(ai, ap, 0, at, vec![cb(c, after_sales), a4, cb(c, particles)]);
        sim.set_cd_with_delay(c, Action::Skill, 540, RELEASE);
        Ok(abil_info(table(44, &[(Action::Dash, 43), (Action::Swap, 43)]), 43, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Alcazarzaray's Exactitude: Connector DMG", tag::ELEMENTAL_BURST, Element::Electro, t::BURST[sim.chars[c].talent_burst() as usize]);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        ai.icd_group = icd::GROUP_DORI_BURST;
        let snap = sim.snapshot(c, &mut ai);
        let area = sim.circle_on_player(Some(pt(0.0, 5.0)), 10.0);
        let bonus = snap.stats[st::HEAL];
        st_of(sim, c).charge_ready = Default::default();
        for i in 0..32 {
            sim.add_task((c, ai.clone(), snap.clone(), area.clone()), cord, 24 * i + 28);
        }
        let travel = p.get("c2_travel").copied().unwrap_or(10) as i32;
        for i in 0..6 {
            sim.add_task((c, bonus, area.clone(), travel), serve, 120 * i + 11);
        }
        sim.consume_energy(c, 4);
        sim.set_cd_with_delay(c, Action::Burst, 1200, 1);
        use Action::*;
        Ok(abil_info(table(58, &[(Attack, 57), (Skill, 57), (Jump, 57), (Swap, 56)]), 56, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 29 } else { 0 }
    }
}
