//! Qiqi (cryo, sword): the herald of her skill circles the active hero, hits and heals; her talismans heal whoever hits
//! the enemy. After her revelation (`revelation=0` turns it off) the herald strikes with the active hero and gives
//! particles, and Stellar reactions grow. No plunging attacks: gcsim has them only with Xianyun.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, queue_own_hit, set, table};
use crate::num::{Num, num};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackInfo, CbFn, Pos, Snapshot, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev, REACTION_EVENTS};
use crate::sim::mods::{Kind, Mod, amount_fn};
use crate::sim::react::{POLESTAR_FIELD_KEY, STELLAR_SWIRL_KEY};
use crate::sim::tables::{icd, qiqi as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag, total_atk};
use crate::sim::{Sim, SimResult};

pub struct Qiqi;

#[derive(Clone, Default)]
struct State {
    revelation: bool,
    /// The last skill, and what its healing counts by: her attack and her healing bonus.
    cast: i32,
    atk: Num,
    heal: Num,
    /// C6: hits left to strengthen.
    c6: i32,
}

crate::canon_struct!(State { revelation, atk, heal, c6 } time { cast });

const HERALD_KEY: &str = "qiqi-e";
const COORD_ICD_KEY: &str = "qiqi-e-icd";
const PARTICLE_ICD_KEY: &str = "qiqi-particle-icd";
const TALISMAN_KEY: &str = "qiqi-talisman";
const TALISMAN_ICD_KEY: &str = "qiqi-talisman-icd";
const A4_ICD_KEY: &str = "qiqi-a4-icd";
const C1_ICD_KEY: &str = "qiqi-c1-icd";
const C6_KEY: &str = "qiqi-c6";
const HEAL_EVERY: i32 = 270;

const ATTACK_HITMARKS: [&[i32]; 5] = [&[11], &[10], &[9, 20], &[8, 18], &[16]];

fn attack_frames() -> [Frames; 5] {
    let f = |hit, all, a, n| set(normal_cancel(hit, all), a, n);
    [
        f(11, 21, Action::Attack, 14),
        f(10, 22, Action::Attack, 21),
        normal_cancel(20, 33),
        f(18, 28, Action::Charge, 26),
        normal_cancel(16, 53),
    ]
}

pub fn new(sim: &mut Sim, c: usize, p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 80.0;
    ch.normal_hit_num = 5;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("qiqi");
    let revelation = p.get("revelation").copied().unwrap_or(1) > 0;
    ch.state = Box::new(State { revelation, ..State::default() });
    Ok(())
}

fn revelation(sim: &Sim, c: usize) -> bool {
    sim.kit_state_ref::<State>(c).revelation
}

/// The radiance that her revelation answers to: Stellar-Conduct first.
#[derive(Clone, Copy, PartialEq)]
enum Radiance {
    None,
    Conduct,
    Swirl,
}

fn radiance(sim: &Sim, c: usize) -> Radiance {
    match () {
        _ if !revelation(sim, c) => Radiance::None,
        _ if sim.status_active(c, POLESTAR_FIELD_KEY) => Radiance::Conduct,
        _ if sim.status_active(c, STELLAR_SWIRL_KEY) => Radiance::Swirl,
        _ => Radiance::None,
    }
}

// --- the herald ---

fn herald(c: usize, abil: &'static str, mult: f64) -> AttackInfo {
    let mut ai = hit(c, abil, tag::ELEMENTAL_ART, Element::Cryo, mult);
    ai.icd_tag = icd::TAG_QIQI_ELEMENTAL_ART;
    ai.hitlag_factor = 0.05;
    ai.hitlag_halt_frames = 0.05 * 60.0;
    ai.can_be_defense_halted = true;
    ai
}

/// What every hit of the herald after the first one does.
fn herald_cbs(sim: &Sim, c: usize) -> Vec<Option<CbFn>> {
    let given = |on: bool, f: Option<CbFn>| f.filter(|_| on);
    let (c1, rev) = (sim.chars[c].cons >= 1, revelation(sim, c));
    vec![given(rev, cb(c, particles)), given(c1, cb(c, c1_talisman)), given(c1 && rev, cb(c, c1_radiance))]
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 360, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("qiqi", 2.0, Element::Cryo, d);
    }
}

fn c1_talisman(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if matches!(a.target, TargetRef::Enemy(e) if has_talisman(sim, e)) {
        sim.add_energy(c, "qiqi-c1", 2.0);
    }
}

fn c1_radiance(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && radiance(sim, c) != Radiance::None && !sim.status_active(c, C1_ICD_KEY) {
        sim.add_status(c, C1_ICD_KEY, 360, true);
        sim.add_energy(c, "qiqi-c1", 6.0);
    }
}

fn heals_on(sim: &Sim, c: usize, cast: i32) -> bool {
    sim.status_active(c, HERALD_KEY) && sim.kit_state_ref::<State>(c).cast == cast
}

fn heal_active(sim: &mut Sim, c: usize) {
    let l = sim.chars[c].talent_skill() as usize;
    let s = sim.kit_state_ref::<State>(c);
    let (amount, bonus) = (s.atk * t::SKILL_HEAL_CONT_PER[l] + t::SKILL_HEAL_CONT_FLAT[l], s.heal);
    let who = sim.player.active;
    sim.heal_with(c, who, amount, bonus);
}

fn heal_tick(sim: &mut Sim, &(c, At(cast)): &(usize, At)) {
    if heals_on(sim, c, cast) {
        heal_active(sim, c);
        sim.add_task((c, At(cast)), heal_tick, HEAL_EVERY);
    }
}

/// The herald circles around: hits come after 60 and 135 frames in turn.
fn circle(sim: &mut Sim, (c, At(cast), long, ai, snap): &(usize, At, bool, AttackInfo, Snapshot)) {
    let c = *c;
    if !heals_on(sim, c, *cast) {
        return;
    }
    let ap = sim.circle_on_player(None, 2.5);
    let cbs = herald_cbs(sim, c);
    sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap, 0, cbs);
    sim.add_task((c, At(*cast), !long, ai.clone(), snap.clone()), circle, if *long { 135 } else { 60 });
}

fn appear(sim: &mut Sim, &(c, At(cast)): &(usize, At)) {
    let l = sim.chars[c].talent_skill() as usize;
    let mut ai = herald(c, "Herald of Frost: Initial Damage", t::SKILL_INITIAL_DMG[l]);
    let snap = sim.snapshot(c, &mut ai);
    let s = sim.kit_state::<State>(c);
    (s.atk, s.heal) = (total_atk(&snap.stats), snap.stats[st::HEAL]);
    heal_active(sim, c);
    sim.add_task((c, At(cast)), heal_tick, HEAL_EVERY);
    let mut tick = ai.clone();
    tick.abil = "Herald of Frost: Skill Damage".into();
    tick.mult = num(t::SKILL_DMG_CONT[l]);
    tick.is_deployable = true;
    let tick_snap = sim.snapshot(c, &mut tick);
    sim.add_task((c, At(cast), true, tick, tick_snap), circle, 64);
    let ap = sim.circle_on_player(None, 2.5);
    sim.queue_attack_with_snap(ai, snap, ap, 0, vec![]);
}

/// Her own attacks heal the party while the herald is there.
fn heal_by_hit(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && sim.status_active(c, HERALD_KEY) {
        let l = sim.chars[c].talent_skill() as usize;
        let s = sim.kit_state_ref::<State>(c);
        let (amount, bonus) = (s.atk * t::SKILL_HEAL_ON_HIT_PER[l] + t::SKILL_HEAL_ON_HIT_FLAT[l], s.heal);
        sim.heal_all_with(c, amount, bonus);
    }
}

/// With the revelation the herald strikes the enemy that the active hero hits.
fn strike_together(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Hit { target: TargetRef::Enemy(e), atk } = a else { return };
    let who = sim.player.active;
    if atk.info.actor != who
        || matches!(atk.info.attack_tag, tag::EC | tag::BURNING | tag::SWIRL_HYDRO)
        || !sim.status_active(c, HERALD_KEY)
        || sim.status_active(who, COORD_ICD_KEY)
    {
        return;
    }
    sim.add_status(who, COORD_ICD_KEY, 132, true);
    let mut ai = herald(c, "Herald of Frost: Coordinated Attack", t::SKILL_COORD[sim.chars[c].talent_skill() as usize]);
    ai.is_deployable = true;
    let ap = sim.combat.circle_on_target(Pos::Target(TargetRef::Enemy(*e)), None, 2.0);
    let cbs = herald_cbs(sim, c);
    sim.queue_attack(ai, ap, 1, 1, cbs);
}

// --- talismans ---

fn has_talisman(sim: &Sim, e: usize) -> bool {
    sim.combat.enemies[e].status_active(TALISMAN_KEY, sim.f)
}

/// Whoever hits an enemy with a talisman is healed, once in a second for each enemy.
fn talisman_heals(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Damage { target: TargetRef::Enemy(e), atk, .. } = a else { return };
    if !has_talisman(sim, *e) || sim.combat.enemies[*e].status_active(TALISMAN_ICD_KEY, sim.f) {
        return;
    }
    let l = sim.chars[c].talent_burst() as usize;
    let amount = sim.char_total_atk(c) * t::BURST_HEAL_PER[l] + t::BURST_HEAL_FLAT[l];
    sim.heal(c, atk.info.actor, amount);
    sim.enemy_add_status(*e, TALISMAN_ICD_KEY, 61, false);
    if sim.chars[c].cons >= 4 && revelation(sim, c) {
        let mut low = c;
        for i in 0..sim.chars.len() {
            if sim.hp_ratio(i) < sim.hp_ratio(low) {
                low = i;
            }
        }
        let amount = sim.char_total_atk(c) * 1.8;
        sim.heal(c, low, amount);
    }
}

/// A4: her attacks put a talisman at times; in radiance always and twice as often.
fn a4(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Hit { target: TargetRef::Enemy(e), atk } = a else { return };
    if atk.info.actor != c || !matches!(atk.info.attack_tag, tag::NORMAL | tag::EXTRA) || sim.status_active(c, A4_ICD_KEY) {
        return;
    }
    let (chance, cd) = if radiance(sim, c) == Radiance::None { (0.5, 1800) } else { (1.0, 900) };
    if sim.roll("qiqi-a4", chance) && !sim.combat.enemies[*e].status_active(TALISMAN_KEY, sim.f + 360) {
        sim.enemy_add_status(*e, TALISMAN_KEY, 360, true);
        sim.add_status(c, A4_ICD_KEY, cd, true);
    }
}

impl Kit for Qiqi {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        let (asc, cons, rev) = (sim.chars[c].ascension, sim.chars[c].cons, revelation(sim, c));
        if rev {
            sim.subscribe(Ev::EnemyHit, "qiqi-e-hook", c, strike_together);
        }
        sim.subscribe(Ev::EnemyDamage, "talisman-heal-hook", c, talisman_heals);
        if rev {
            for i in 0..sim.chars.len() {
                let m = Mod::react("qiqi-revelation", -1, c, |sim, ai, &c| {
                    let on = match ai.attack_tag {
                        tag::DIRECT_STELLAR_CONDUCT | tag::SUPERCONDUCT => Radiance::Conduct,
                        tag::DIRECT_STELLAR_SWIRL | tag::REACTION_STELLAR_SWIRL | tag::SWIRL_CRYO => Radiance::Swirl,
                        _ => return num(0.0),
                    };
                    num(if sim.status_active(c, HERALD_KEY) && radiance(sim, c) == on { 0.5 } else { 0.0 })
                });
                sim.add_mod(i, m);
            }
        }
        if asc >= 1 {
            for (ev, _) in REACTION_EVENTS {
                sim.subscribe(ev, "qiqi-a1", c, |sim, a, &c| {
                    let active = sim.player.active;
                    if sim.status_active(c, HERALD_KEY) && matches!(a, Args::Hit { atk, .. } if atk.info.actor == active) {
                        let m = Mod::new("qiqi-a1", 480, Kind::HealBonus(amount_fn((), |_, _| num(0.2))));
                        sim.add_mod(active, m.hitlag());
                    }
                });
            }
        }
        if asc >= 4 {
            sim.subscribe(Ev::EnemyHit, "qiqi-a4", c, a4);
        }
        if cons >= 2 {
            let m = Mod::attack("qiqi-c2", -1, (), |sim, a, target, _| {
                let cold = |e| sim.aura_contains(target, e);
                let hers = matches!(a.info.attack_tag, tag::NORMAL | tag::EXTRA) && target.kind() == TargetKind::Enemy;
                (hers && (cold(Element::Cryo) || cold(Element::Frozen))).then(|| one_stat(st::DMGP, 0.15))
            });
            sim.add_mod(c, m);
            if rev {
                let m = Mod::stat("qiqi-c2-radiance", -1, Some(st::ATKP), c, |sim, &c| {
                    (radiance(sim, c) != Radiance::None).then(|| one_stat(st::ATKP, 0.5))
                });
                sim.add_mod(c, m);
            }
        }
        if cons >= 6 && rev {
            sim.subscribe(Ev::EnemyHit, "qiqi-c6-dmg", c, |sim, a, &c| {
                let Args::Hit { atk, .. } = a else { return };
                let who = atk.info.actor;
                let stellar = matches!(atk.info.attack_tag, tag::DIRECT_STELLAR_CONDUCT | tag::DIRECT_STELLAR_SWIRL);
                if stellar && who != c && who == sim.player.active && sim.kit_state_ref::<State>(c).c6 > 0 && sim.status_active(c, C6_KEY) {
                    sim.kit_state::<State>(c).c6 -= 1;
                    atk.info.flat_dmg += sim.char_total_atk(c) * 6.0;
                }
            });
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        for (i, &h) in ATTACK_HITMARKS[n].iter().enumerate() {
            let mult = t::ATTACK[n][i][sim.chars[c].talent_attack() as usize];
            let mut ai = melee_hit(c, n, StrikeType::Slash, mult, if n == 4 { 0.12 } else { 0.03 });
            ai.hitlag_factor = if matches!(n, 2 | 3) { 0.05 } else { 0.01 };
            let ap = match (n, i) {
                (0, _) => sim.circle_on_player(Some(pt(0.0, 0.8)), 1.2),
                (1, _) => sim.box_on_player(Some(pt(0.0, 0.0)), 1.4, 2.2),
                (2, 0) => sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, 1.0)), 1.6, 30.0),
                (4, _) => sim.circle_on_player(Some(pt(0.0, 1.0)), 2.2),
                _ => sim.circle_on_player(Some(pt(0.0, 0.6)), 1.6),
            };
            queue_own_hit(sim, c, ai, ap, h, vec![cb(c, heal_by_hit)]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n][ATTACK_HITMARKS[n].len() - 1]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        for (i, (h, at, r)) in [(15, 0.5, 2.0), (29, 1.0, 2.8)].into_iter().enumerate() {
            let mult = t::CHARGE[i][sim.chars[c].talent_attack() as usize];
            let mut ai = hit(c, format!("Charge {i}"), tag::EXTRA, Element::Physical, mult);
            ai.icd_tag = icd::TAG_NORMAL_ATTACK;
            ai.strike_type = StrikeType::Slash;
            let ap = sim.circle_on_player(Some(pt(0.0, at)), r);
            sim.queue_attack(ai, ap, h, h, vec![cb(c, heal_by_hit)]);
        }
        use Action::*;
        let f = table(76, &[(Skill, 67), (Burst, 67), (Dash, 32), (Jump, 30), (Swap, 29)]);
        Ok(abil_info(f, 29, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.add_status(c, HERALD_KEY, 901, false);
        let now = sim.f;
        sim.kit_state::<State>(c).cast = now;
        sim.add_task((c, At(now)), appear, 32);
        let wait = |sim: &mut Sim, &c: &usize| {
            sim.set_cd(c, Action::Skill, 1800);
            if revelation(sim, c) {
                sim.reduce_action_cooldown(c, Action::Skill, 900);
            }
        };
        sim.queue_char_task(c, c, wait, 3);
        use Action::*;
        Ok(abil_info(table(58, &[(Attack, 57), (Dash, 6), (Jump, 5), (Swap, 57)]), 5, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let l = sim.chars[c].talent_burst() as usize;
        let ap = sim.circle_on_player(None, 7.0);
        let mut put = hit(c, "Fortune-Preserving Talisman (Talisman application)", tag::NONE, Element::Physical, 0.0);
        put.durability = 0.0;
        let talisman = cb((), |sim, a, _| {
            if let TargetRef::Enemy(e) = a.target {
                sim.enemy_add_status(e, TALISMAN_KEY, 900, true);
            }
        });
        sim.queue_attack(put, ap.clone(), 40, 40, vec![talisman]);
        let mut ai = hit(c, "Fortune-Preserving Talisman", tag::ELEMENTAL_BURST, Element::Cryo, t::BURST_DMG[l]);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        ai.durability = 50.0;
        sim.queue_attack(ai.clone(), ap.clone(), 82, 82, vec![]);
        if radiance(sim, c) == Radiance::Conduct {
            ai.abil += " (Stellar-Conduct)";
            ai.mult = num(t::BURST_S_S_C[l]);
            ai.attack_tag = tag::DIRECT_STELLAR_CONDUCT;
            ai.ignore_def_percent = 1.0;
            ai.durability = 0.0;
            ai.icd_tag = icd::TAG_NONE;
            sim.queue_attack(ai, ap, 82, 82, vec![]);
        }
        if sim.chars[c].cons >= 6 && revelation(sim, c) {
            sim.add_status(c, C6_KEY, 720, true);
            sim.kit_state::<State>(c).c6 = 4;
        }
        sim.set_cd(c, Action::Burst, 1200);
        sim.consume_energy(c, 8);
        use Action::*;
        Ok(abil_info(table(115, &[(Attack, 113), (Skill, 113), (Jump, 114), (Swap, 112)]), 112, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 7 } else { 0 }
    }
}
