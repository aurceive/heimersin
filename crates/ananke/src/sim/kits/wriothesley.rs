//! Wriothesley (cryo, catalyst): his punches cost HP in the Chilling Penalty, and the charged attack below 60% HP gives it back.
//! In a Polestar Field the third and fifth punches and that charged attack are Stellar-Conduct.

use std::collections::BTreeMap;

use super::{abil_info, attack_info, hit, normal_cancel, one_stat, pt, set, table};
use crate::num::num;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackCb, AttackInfo, AttackPattern, CbFn, Snapshot, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::react::POLESTAR_FIELD_KEY;
use crate::sim::tables::{icd, wriothesley as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Wriothesley;

#[derive(Clone, Default)]
struct State {
    revelation: bool,
    /// The place in the series of punches, kept through a dash and the skill.
    place: i64,
    /// An enhanced charged attack has not hit yet.
    rebuke: bool,
    /// Stacks of the Prosecution Edict.
    edict: i32,
    /// C1: the fifth punch has given a Gracious Rebuke.
    given: bool,
    /// C1 has already made this Chilling Penalty longer.
    longer: bool,
}

crate::canon_struct!(State { revelation, place, rebuke, edict, given, longer });

const SKILL_KEY: &str = "wriothesley-e";
const DRAIN_ICD_KEY: &str = "wriothesley-lose-hp-icd";
const PARTICLE_ICD_KEY: &str = "wriothesley-particle-icd";
const ARKHE_ICD_KEY: &str = "wriothesley-ousia-icd";
const REBUKE_ICD_KEY: &str = "wriothesley-rebuke-icd";
const LUSTER_ICD_KEY: &str = "wriothesley-a1-stellar-icd";
const C1_LUSTER_KEY: &str = "wriothesley-c1-revelation-ca";
const C1_PUNCH_KEY: &str = "wriothesley-c1-revelation-n5";
const C4_KEY: &str = "wriothesley-c4-spd";

const STELLAR: &str = " (Stellar-Conduct)";
const CHARGE_HITMARK: i32 = 19;

fn attack_frames() -> [Frames; 5] {
    use Action::*;
    let f = |hit, all, attack, charge| set(set(normal_cancel(hit, all), Attack, attack), Charge, charge);
    let last = set(set(normal_cancel(39, 59), Charge, 39), Walk, 57);
    [f(12, 27, 14, 23), f(10, 25, 13, 20), f(18, 41, 24, 19), f(35, 56, 41, 41), last]
}

fn charge_frames() -> Frames {
    use Action::*;
    table(52, &[(Dash, CHARGE_HITMARK), (Jump, CHARGE_HITMARK), (Walk, 51), (Swap, 49)])
}

pub fn new(sim: &mut Sim, c: usize, p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 5;
    ch.normal_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("wriothesley");
    let revelation = p.get("revelation").copied().unwrap_or(1) > 0;
    ch.state = Box::new(State { revelation, ..State::default() });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

/// The Radiance: Stellar-Conduct, which changes his talents.
fn radiance(sim: &Sim, c: usize) -> bool {
    state(sim, c).revelation && sim.status_active(c, POLESTAR_FIELD_KEY)
}

fn penalty(sim: &Sim, c: usize) -> bool {
    sim.status_active(c, SKILL_KEY)
}

/// A Gracious Rebuke makes the next charged attack stronger.
fn rebuke_ready(sim: &Sim, c: usize) -> bool {
    let ch = &sim.chars[c];
    let low = || sim.hp_ratio(c) < 0.6 && !sim.status_active(c, REBUKE_ICD_KEY);
    ch.ascension >= 1 && (ch.cons >= 1 && state(sim, c).given || low())
}

fn luster_ready(sim: &Sim, c: usize) -> bool {
    sim.chars[c].ascension >= 1 && radiance(sim, c) && sim.hp_ratio(c) < 0.6
}

/// C2 of the revelation asks for five stacks of the Edict.
fn c2_full(sim: &Sim, c: usize) -> bool {
    let (ch, s) = (&sim.chars[c], state(sim, c));
    ch.cons >= 2 && ch.ascension >= 4 && s.revelation && s.edict >= 5 && penalty(sim, c)
}

fn cryo_hit(c: usize, abil: impl Into<String>, attack_tag: u8, mult: f64) -> AttackInfo {
    hit(c, abil, attack_tag, Element::Cryo, mult)
}

// --- what the hits do ---

/// The callback of a hit for enemies only.
macro_rules! on_enemy {
    ($c:expr, $f:ident) => {
        cb($c, |sim, a: &AttackCb<'_>, &c: &usize| {
            if a.target.kind() == TargetKind::Enemy {
                $f(sim, c);
            }
        })
    };
}

fn particles(sim: &mut Sim, c: usize) {
    if !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 120, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("wriothesley", 1.0, Element::Cryo, d);
    }
}

fn pay_hp(sim: &mut Sim, c: usize) {
    if !sim.status_active(c, DRAIN_ICD_KEY) {
        sim.add_status(c, DRAIN_ICD_KEY, 6, true);
        sim.drain(c, 0.045);
    }
}

fn heal(sim: &mut Sim, c: usize, share: f64) {
    let hp = sim.char_max_hp(c);
    sim.heal(c, c, hp * share);
}

fn rebuke_hits(sim: &mut Sim, c: usize) {
    if !std::mem::take(&mut st_of(sim, c).rebuke) {
        return;
    }
    let cons = sim.chars[c].cons;
    sim.add_status(c, REBUKE_ICD_KEY, if cons >= 1 { 150 } else { 300 }, true);
    longer_penalty(sim, c);
    heal(sim, c, if cons >= 4 { 0.5 } else { 0.3 });
}

fn luster_heals(sim: &mut Sim, c: usize) {
    if !sim.status_active(c, LUSTER_ICD_KEY) {
        sim.add_status(c, LUSTER_ICD_KEY, 120, true);
        heal(sim, c, 0.3);
    }
}

// --- constellations ---

fn longer_penalty(sim: &mut Sim, c: usize) {
    if sim.chars[c].cons >= 1 && penalty(sim, c) && !std::mem::replace(&mut st_of(sim, c).longer, true) {
        sim.extend_status(c, SKILL_KEY, 240);
    }
}

/// C1 of the revelation: this hit strengthens the next one of the other kind, which uses the bonus up.
fn c1_pair(sim: &mut Sim, c: usize, used: &'static str, given: &'static str) {
    sim.add_task((c, used), |sim, &(c, used)| sim.delete_mod(c, used), 0);
    let m = Mod::react(given, 300, given, |_, ai, &given| {
        let mine = if given == C1_PUNCH_KEY { tag::WRIO_SSC_N5 } else { tag::WRIO_SSC_CA };
        num(if ai.additional_tags.contains(&mine) { 0.5 } else { 0.0 })
    });
    sim.add_mod(c, m.hitlag());
}

fn c1_fifth(sim: &mut Sim, c: usize) {
    if sim.chars[c].cons < 1 || !penalty(sim, c) || sim.status_active(c, REBUKE_ICD_KEY) {
        return;
    }
    st_of(sim, c).given = true;
}

fn c1_stellar_fifth(sim: &mut Sim, c: usize) {
    if sim.chars[c].cons >= 1 {
        c1_pair(sim, c, C1_PUNCH_KEY, C1_LUSTER_KEY);
    }
}

fn c1_luster(sim: &mut Sim, c: usize) {
    if sim.chars[c].cons >= 1 {
        c1_pair(sim, c, C1_LUSTER_KEY, C1_PUNCH_KEY);
        longer_penalty(sim, c);
    }
}

/// C4: too much healing makes attacks faster.
fn c4(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Heal { to, healed, gained, .. } = *a else { return };
    if to != c || healed <= gained || radiance(sim, c) {
        return;
    }
    for i in 0..sim.chars.len() {
        sim.delete_mod(i, C4_KEY);
    }
    if sim.player.active == c {
        sim.add_mod(c, Mod::stat_const(C4_KEY, 240, Some(st::ATKSPD), one_stat(st::ATKSPD, 0.2)).hitlag());
    } else {
        for i in 0..sim.chars.len() {
            sim.add_mod(i, Mod::stat_const(C4_KEY, 360, Some(st::ATKSPD), one_stat(st::ATKSPD, 0.1)).hitlag());
        }
    }
}

fn c6_crit(sim: &Sim, c: usize, snap: &mut Snapshot) {
    if sim.chars[c].cons >= 6 {
        snap.stats[st::CR] += 0.1;
        snap.stats[st::CD] += 0.8;
    }
}

/// C6 of the revelation: an icicle after the fifth punch and after Luster.
fn c6_icicle(sim: &mut Sim, c: usize, name: &str, (mut ai, snap, ap): (AttackInfo, Snapshot, AttackPattern), cbs: Vec<Option<CbFn>>) {
    if sim.chars[c].cons >= 6 {
        ai.abil = format!("{name} (C6){STELLAR}");
        ai.mult *= 0.2;
        ai.is_deployable = true;
        sim.queue_attack_with_snap(ai, snap, ap, 0, cbs);
    }
}

// --- attacks ---

fn punch(sim: &mut Sim, &(c, n, i): &(usize, usize, usize)) {
    let enhanced = penalty(sim, c) && sim.hp_ratio(c) > 0.5;
    let stellar = enhanced && radiance(sim, c);
    let mut ai = cryo_hit(c, format!("Normal {}", n + 1), tag::NORMAL, t::ATTACK[n][i][sim.chars[c].talent_attack() as usize]);
    ai.icd_tag = icd::TAG_NORMAL_ATTACK;
    (ai.hitlag_factor, ai.hitlag_halt_frames) = match n {
        2 => (0.01, 0.03 * 60.0),
        4 => (0.01, 0.06 * 60.0),
        _ => (0.0, 0.0),
    };
    ai.can_be_defense_halted = true;
    let mut cbs = vec![];
    if enhanced {
        ai.abil += " (Enhanced)";
        ai.mult *= t::SKILL[sim.chars[c].talent_skill() as usize];
        if c2_full(sim, c) && !radiance(sim, c) {
            ai.mult *= 1.25;
        }
        cbs = vec![on_enemy!(c, particles), on_enemy!(c, pay_hp)];
    }
    let direct = stellar && (n == 2 || n == 4);
    if direct {
        ai.abil += STELLAR;
        ai.attack_tag = tag::DIRECT_STELLAR_CONDUCT;
        ai.ignore_def_percent = 1.0;
        ai.durability = 0.0;
        ai.mult *= if n == 2 { 0.6 } else { 0.8 };
        if n == 4 {
            ai.additional_tags = vec![tag::WRIO_SSC_N5];
        }
        if c2_full(sim, c) {
            ai.mult *= 1.5;
        }
    }
    if n == 4 {
        cbs.insert(0, if stellar { on_enemy!(c, c1_stellar_fifth) } else { on_enemy!(c, c1_fifth) });
    }
    let (w, h) = [(2.0, 3.0), (2.0, 3.0), (2.5, 3.0), (2.0, 3.0), (3.0, 3.0)][n];
    let ap = if enhanced {
        sim.box_on_player(Some(pt(0.0, 0.0)), [2.4, 2.4, 2.8, 2.4, 3.4][n], 3.4)
    } else {
        sim.box_on_player(Some(pt(0.0, -0.2)), w, h)
    };
    let mut snap = sim.snapshot(c, &mut ai);
    if stellar {
        c6_crit(sim, c, &mut snap);
    }
    sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap.clone(), 0, cbs);
    if n == 4 && direct {
        c6_icicle(sim, c, "Normal 5 (Enhanced)", (ai, snap, ap), vec![on_enemy!(c, particles)]);
    }
}

/// The charged attack in the Radiance: Stellar-Conduct.
fn luster(sim: &mut Sim, c: usize) {
    let mult = t::CHARGE[sim.chars[c].talent_attack() as usize] * if c2_full(sim, c) { 1.5 } else { 1.0 };
    let mut ai = cryo_hit(c, format!("Luster: Vaulting Fist{STELLAR}"), tag::DIRECT_STELLAR_CONDUCT, mult);
    ai.additional_tags = vec![tag::WRIO_SSC_CA];
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = 110.0;
    ai.durability = 0.0;
    ai.ignore_def_percent = 1.0;
    ai.hitlag_factor = 0.01;
    ai.hitlag_halt_frames = 0.12 * 60.0;
    let mut snap = sim.snapshot(c, &mut ai);
    c6_crit(sim, c, &mut snap);
    let ap = sim.box_on_player(Some(pt(0.0, -0.8)), 4.0, 5.0);
    let lands = |sim: &mut Sim, (c, ai, snap, ap): &(usize, AttackInfo, Snapshot, AttackPattern)| {
        let c = *c;
        sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap.clone(), 0, vec![on_enemy!(c, luster_heals), on_enemy!(c, c1_luster)]);
        c6_icicle(sim, c, "Luster: Vaulting Fist", (ai.clone(), snap.clone(), ap.clone()), vec![]);
    };
    sim.queue_char_task(c, (c, ai, snap, ap), lands, CHARGE_HITMARK);
}

impl Kit for Wriothesley {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        let (asc, cons) = (sim.chars[c].ascension, sim.chars[c].cons);
        let revelation = state(sim, c).revelation;
        sim.subscribe(Ev::CharacterSwap, "wriothesley-exit", c, |sim, a, &c| {
            if matches!(a, Args::Swap { prev, .. } if *prev == c) {
                sim.delete_mod(c, SKILL_KEY);
            }
        });
        if revelation {
            let m = Mod::react("wriothesley-a1-stellar", -1, (), |_, ai, _| num(if ai.attack_tag == tag::DIRECT_STELLAR_CONDUCT { 0.3 } else { 0.0 }));
            sim.add_mod(c, m);
        }
        if asc >= 4 {
            let gain = |sim: &mut Sim, a: &mut Args<'_>, &c: &usize| {
                let changed = match a {
                    Args::Drain { char, share, .. } => *char == c && **share > 0.0,
                    Args::Heal { to, gained, .. } => *to == c && *gained > 0.0,
                    _ => false,
                };
                if changed && sim.player.active == c && penalty(sim, c) {
                    let s = st_of(sim, c);
                    s.edict = (s.edict + 1).min(5);
                }
            };
            sim.subscribe(Ev::PlayerHpDrain, "wriothesley-a4-drain", c, gain);
            sim.subscribe(Ev::Heal, "wriothesley-a4-heal", c, gain);
            // the Edict belongs to the Chilling Penalty and ends with it
            let m = Mod::stat("wriothesley-a4", -1, Some(st::ATKP), c, |sim, &c| {
                penalty(sim, c).then(|| one_stat(st::ATKP, state(sim, c).edict as f64 * 0.06))
            });
            sim.add_mod(c, m);
        }
        if cons >= 4 {
            sim.subscribe(Ev::Heal, "wriothesley-c4-heal", c, c4);
            for i in 0..if revelation { sim.chars.len() } else { 0 } {
                let m = Mod::stat("wriothesley-c4-spd-revelation", -1, Some(st::ATKSPD), (c, i), |sim, &(c, i)| {
                    let on = !sim.status_active(i, C4_KEY) && radiance(sim, c);
                    on.then(|| one_stat(st::ATKSPD, if i == c { 0.2 } else { 0.1 }))
                });
                sim.add_mod(i, m);
            }
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if matches!(sim.current_state(), AnimState::Dash | AnimState::Skill) {
            sim.chars[c].normal_counter = state(sim, c).place;
        }
        let n = sim.chars[c].normal_counter as usize;
        let hits: &[i32] = [&[12][..], &[10], &[18], &[25, 35], &[39]][n];
        for (i, &h) in hits.iter().enumerate() {
            sim.queue_char_task(c, (c, n, i), punch, h);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], hits[hits.len() - 1]);
        sim.chars[c].advance_normal_index();
        st_of(sim, c).place = sim.chars[c].normal_counter;
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let info = abil_info(charge_frames(), CHARGE_HITMARK, AnimState::ChargeAttack);
        if luster_ready(sim, c) {
            luster(sim, c);
            return Ok(info);
        }
        let mut ai = cryo_hit(c, "Charge Attack", tag::EXTRA, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 110.0;
        ai.hitlag_factor = 0.01;
        ai.hitlag_halt_frames = 0.09 * 60.0;
        let mut snap = sim.snapshot(c, &mut ai);
        let rebuke = rebuke_ready(sim, c);
        let (mut cbs, mut ap) = (vec![], sim.box_on_player(Some(pt(0.0, -1.2)), 2.8, 3.6));
        if rebuke {
            let s = st_of(sim, c);
            s.rebuke = true;
            s.given = false;
            ai.abil = "Rebuke: Vaulting Fist".into();
            ai.hitlag_factor = 0.03;
            ai.hitlag_halt_frames = 0.12 * 60.0;
            snap.stats[st::DMGP] += if sim.chars[c].cons >= 1 { 2.0 } else { 0.5 };
            c6_crit(sim, c, &mut snap);
            cbs = vec![on_enemy!(c, rebuke_hits), on_enemy!(c, particles)];
            ap = sim.box_on_player(Some(pt(0.0, -0.8)), 4.0, 5.0);
        }
        if c2_full(sim, c) && !radiance(sim, c) {
            ai.mult *= 1.3;
        }
        sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap.clone(), CHARGE_HITMARK, cbs.clone());
        if rebuke && sim.chars[c].cons >= 6 {
            ai.abil += " (C6)";
            ai.strike_type = StrikeType::Default;
            ai.poise_dmg = 50.0;
            sim.queue_attack_with_snap(ai, snap, ap, CHARGE_HITMARK, cbs);
        }
        Ok(info)
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        forget_place(sim, c);
        let s = st_of(sim, c);
        s.edict = 0;
        s.longer = false;
        sim.add_status(c, SKILL_KEY, 601, true);
        sim.set_cd_with_delay(c, Action::Skill, 16 * 60, 1);
        use Action::*;
        Ok(abil_info(table(29, &[(Attack, 15), (Burst, 5), (Dash, 21), (Jump, 20), (Swap, 19)]), 5, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_burst() as usize;
        let mut ai = cryo_hit(c, "Darkgold Wolfbite", tag::ELEMENTAL_BURST, t::BURST[lvl]);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        let mut snap = sim.snapshot(c, &mut ai);
        if sim.chars[c].cons >= 2 && sim.chars[c].ascension >= 4 && penalty(sim, c) {
            snap.stats[st::DMGP] += 0.4 * state(sim, c).edict as f64;
        }
        let ap = sim.box_on_player(None, 8.0, 16.0);
        for h in [99, 104, 109, 114, 119] {
            sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap.clone(), h, vec![]);
        }
        let blade = |sim: &mut Sim, (c, snap): &(usize, Snapshot)| {
            let c = *c;
            if sim.status_active(c, ARKHE_ICD_KEY) {
                return;
            }
            sim.add_status(c, ARKHE_ICD_KEY, 600, true);
            let mut ai = cryo_hit(c, "Surging Blade", tag::ELEMENTAL_BURST, t::BURST_OUSIA[sim.chars[c].talent_burst() as usize]);
            ai.durability = 0.0;
            ai.hitlag_factor = 0.01;
            ai.hitlag_halt_frames = 0.03 * 60.0;
            let ap = sim.box_on_player(None, 10.0, 16.0);
            sim.queue_attack_with_snap(ai, snap.clone(), ap, 0, vec![]);
        };
        sim.queue_char_task(c, (c, snap), blade, 160);
        sim.set_cd(c, Action::Burst, 15 * 60);
        sim.consume_energy(c, 5);
        Ok(abil_info(table(133, &[(Action::Swap, 94)]), 94, AnimState::Burst))
    }

    fn dash(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        forget_place(sim, c);
        Ok(sim.default_dash(c, p))
    }

    fn action_stam(&self, sim: &Sim, c: usize, a: Action, _p: &Params) -> f64 {
        if a == Action::Charge && (rebuke_ready(sim, c) || luster_ready(sim, c)) {
            return 0.0;
        }
        sim.default_action_stam(c, a)
    }

    fn next_queue_item_is_valid(&self, sim: &Sim, c: usize, _k: usize, a: Action, _p: &Params) -> KResult<()> {
        if a == Action::Charge && sim.player.last_action.typ != Action::Attack {
            return Err("need to use attack right before charge".into());
        }
        sim.default_next_queue_item_is_valid(c, a)
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        match fields[0].as_str() {
            "gracious-rebuke" => Ok(Value::Bool(rebuke_ready(sim, c))),
            "gracious-rebuke-unveiling" => Ok(Value::Bool(luster_ready(sim, c))),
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

/// Only a dash or the skill after a punch or the skill keeps the place in the series.
fn forget_place(sim: &mut Sim, c: usize) {
    if !matches!(sim.player.last_action.typ, Action::Attack | Action::Skill) {
        st_of(sim, c).place = 0;
    }
}
