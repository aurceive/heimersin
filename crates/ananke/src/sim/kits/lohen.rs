//! Lohen (cryo, polearm): thirteen seconds of Masterstroke after the skill. In it his attacks are cryo and gather Joy, a
//! hundred of which pays for Etched Into Bone and Soul, and the damage of the others gathers Will to Win, which makes it
//! and the burst stronger.
//!
//! gcsim does not have him. Multipliers are the game's, frames, hitlag and the counts of Joy and Will come from Stellar
//! Optimizer. Radii are estimates. Will depends on the damage of each hit, crits included, so its whole distribution is
//! kept while crits are not rolled. C6 always gives its two more uses. No plunging attacks.

use std::collections::BTreeMap;

use super::{abil_info, attack_info, hexerei, hit, normal_cancel, one_stat, pt, set, table};
use crate::num::Real;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackCb, AttackInfo, CbFn, GROUP_LOHEN, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, lohen as t};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Lohen;

#[derive(Clone, Default)]
struct State {
    joy: i32,
    /// Etched Into Bone and Soul used in this Masterstroke.
    used: i32,
    /// Will to Win and its probability.
    will: Vec<(i32, f64)>,
    /// The Hexerei bonus: the frame each one came at and its probability.
    rites: Vec<(At, f64)>,
    /// C6: the next Etched Into Bone and Soul makes Masterstroke longer.
    longer: bool,
    /// The burst that goes on was used in Masterstroke, for C6.
    burst_in: bool,
}

crate::canon_struct!(State { joy, used, will, rites, longer, burst_in });

const MASTER_KEY: &str = "lohen-masterstroke";
const PARTICLE_ICD_KEY: &str = "lohen-particle-icd";
const JOY_ICD_KEY: &str = "lohen-joy-icd";
const SPIRITS_ICD_KEY: &str = "lohen-high-spirits-icd";
/// Raises the level of the skill by one, see [`crate::sim::character::Char::talent_skill`].
const SPIRITS_TAG: &str = "lohen-high-spirits";
const A4_KEY: &str = "lohen-a4";
const BLADE_KEY: &str = "lohen-c2-evilsbane";
const BLADE_ICD_KEY: &str = "lohen-c2-icd";
const C4_KEY: &str = "lohen-c4";
const C6_ICD_KEY: &str = "lohen-c6-icd";
const ETCHED: &str = "Etched Into Bone and Soul";
const BURST: &str = "Manifest Judgment";

const MASTER_DUR: i32 = 799;
const JOY: i32 = 17;
const MOST_JOY: i32 = 100;

const HITMARKS: [&[i32]; 5] = [&[8], &[16], &[13, 24, 35], &[10], &[18, 38]];
const HITLAG: [&[f64]; 5] = [&[0.0], &[5.0], &[0.0, 0.0, 2.0], &[0.0], &[2.0, 6.0]];

fn attack_frames() -> [Frames; 5] {
    use Action::*;
    [(8, 26, 12, 12), (16, 39, 23, 18), (35, 55, 37, 36), (10, 46, 30, 16), (38, 73, 69, 73)]
        .map(|(h, len, attack, charge)| set(set(normal_cancel(h, len), Attack, attack), Charge, charge))
}

pub fn new(sim: &mut Sim, c: usize, p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 5;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.is_hexerei = hexerei(p);
    ch.body = super::body("lohen");
    ch.state = Box::new(State { will: vec![(0, 1.0)], ..State::default() });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn master(sim: &Sim, c: usize) -> bool {
    sim.status_active(c, MASTER_KEY)
}

fn most_uses(sim: &Sim, c: usize) -> i32 {
    if sim.chars[c].cons >= 6 { 5 } else { 3 }
}

fn most_will(sim: &Sim, c: usize) -> i32 {
    if sim.chars[c].cons >= 1 { 300 } else { 100 }
}

fn leave(sim: &mut Sim, c: usize) {
    sim.delete_mod(c, MASTER_KEY);
    sim.delete_mod(c, BLADE_KEY);
    let s = st_of(sim, c);
    (s.joy, s.longer, s.will) = (0, false, vec![(0, 1.0)]);
}

// --- Joy and Will to Win ---

/// Joy, particles and C2 for a hit of a normal or charged attack in Masterstroke.
fn master_hit(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() != TargetKind::Enemy || !master(sim, c) {
        return;
    }
    if !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 120, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("lohen", 1.0, Element::Cryo, d);
    }
    if !sim.status_active(c, JOY_ICD_KEY) && state(sim, c).used < most_uses(sim, c) {
        sim.add_status(c, JOY_ICD_KEY, 6, false);
        let s = st_of(sim, c);
        s.joy = (s.joy + JOY).min(MOST_JOY);
    }
    if sim.status_active(c, BLADE_KEY) {
        sim.delete_mod(c, BLADE_KEY);
        let ai = hit(c, "Evilsbane Blade (C2)", tag::NONE, Element::Cryo, 5.0);
        let ap = sim.combat.circle_on_target(sim.primary(), None, 3.0);
        sim.queue_attack(ai, ap, 5, 5, vec![]);
        for i in (0..sim.chars.len()).filter(|&i| i != c) {
            sim.add_mod(i, Mod::stat_const("lohen-c2", 480, Some(st::EM), one_stat(st::EM, 200.0)).hitlag());
        }
    }
}

/// The damage of a teammate gives Will, once in six frames from each: by how it compares with his base attack.
fn gather(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Damage { target: TargetRef::Enemy(_), atk, .. } = a else { return };
    let who = atk.info.actor;
    if who == c || !master(sim, c) {
        return;
    }
    let icd = format!("lohen-will-icd-{who}");
    if sim.status_active(c, &icd) {
        return;
    }
    sim.add_status(c, &icd, 6, false);
    let base = sim.char_stat(c, st::BASE_ATK).pin();
    let (k, most) = (if sim.chars[c].cons >= 1 { 5 } else { 1 }, most_will(sim, c));
    let a1 = sim.chars[c].ascension >= 1;
    let outcomes: Vec<(i32, f64)> = sim
        .hit_outcomes()
        .iter()
        .map(|(d, p)| {
            let d = d.pin();
            (k * (if d >= 10.0 * base { 20 } else { 1 } + if a1 && d >= 30.0 * base { 60 } else { 0 }), p.pin())
        })
        .collect();
    let mut next: BTreeMap<i32, f64> = BTreeMap::new();
    for &(will, p) in &state(sim, c).will {
        for &(more, q) in outcomes.iter().filter(|x| x.1 > 0.0) {
            *next.entry((will + more).min(most)).or_insert(0.0) += p * q;
        }
    }
    st_of(sim, c).will = next.into_iter().collect();
}

/// Takes the Will for Etched Into Bone and Soul or for the burst; the multiplier it gives and whether Joy is full again.
fn consume(sim: &mut Sim, c: usize, burst: bool) -> (f64, bool) {
    if !master(sim, c) {
        return (1.0, false);
    }
    let cons = sim.chars[c].cons;
    let most = most_will(sim, c);
    if burst && cons >= 4 {
        st_of(sim, c).will = vec![(most, 1.0)];
    }
    let will = &state(sim, c).will;
    let mean: f64 = will.iter().map(|&(w, p)| f64::from(w) * p).sum();
    let half: f64 = will.iter().filter(|x| x.0 >= most / 2).map(|x| x.1).sum();
    if half > 0.0 && sim.chars[c].is_hexerei && sim.hexerei_count() >= 2 {
        let now = At(sim.f);
        st_of(sim, c).rites.push((now, half));
        sim.queue_char_task(c, (c, now), |sim, &(c, At(src))| st_of(sim, c).rites.retain(|x| x.0.0 != src), 360);
    }
    let mut full = false;
    if cons >= 6 && !sim.status_active(c, C6_ICD_KEY) {
        sim.add_status(c, C6_ICD_KEY, 420, true);
        if state(sim, c).used + i32::from(!burst) < most_uses(sim, c) {
            let s = st_of(sim, c);
            (s.joy, s.longer, full) = (MOST_JOY, true, true);
        }
    } else {
        st_of(sim, c).will = vec![(0, 1.0)];
    }
    if cons >= 2 && !sim.status_active(c, BLADE_ICD_KEY) {
        sim.add_status(c, BLADE_ICD_KEY, 240, true);
        sim.add_status(c, BLADE_KEY, 240, true);
    }
    (1.0 + mean * if burst { t::BURST[1][0] } else { t::SKILL[17][0] }, full)
}

fn cryo_reaction(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Hit { atk, .. } = a else { return };
    let who = atk.info.actor;
    if who != c && master(sim, c) {
        for i in [c, who] {
            sim.add_mod(i, Mod::stat_const(A4_KEY, 480, Some(st::ATKP), one_stat(st::ATKP, 0.15)).hitlag());
        }
    }
}

/// High Spirits: his skill is a level higher, for longer if somebody's talent is as good.
fn high_spirits(sim: &mut Sim, c: usize) {
    if sim.status_active(c, SPIRITS_ICD_KEY) {
        return;
    }
    sim.add_status(c, SPIRITS_ICD_KEY, 1080, true);
    let own = sim.chars[c].talent_skill();
    let rival = |x: &crate::sim::character::Char| x.talent_attack().max(x.talent_skill()).max(x.talent_burst()) >= own;
    let long = (0..sim.chars.len()).any(|i| i != c && rival(&sim.chars[i]));
    sim.chars[c].set_tag(SPIRITS_TAG, 1);
    sim.queue_char_task(c, c, |sim, &c| sim.chars[c].set_tag(SPIRITS_TAG, 0), if long { 900 } else { 540 });
}

fn attack_hit(sim: &Sim, c: usize, abil: String, kind: u8, i: usize) -> (AttackInfo, Option<CbFn>) {
    let on = master(sim, c);
    let mult = if on { t::SKILL[i][sim.chars[c].talent_skill() as usize] } else { t::AUTO[i][sim.chars[c].talent_attack() as usize] };
    let mut ai = hit(c, if on { format!("{abil} (Masterstroke)") } else { abil }, kind, if on { Element::Cryo } else { Element::Physical }, mult);
    ai.icd_tag = icd::TAG_NORMAL_ATTACK;
    ai.icd_group = GROUP_LOHEN;
    ai.ignore_infusion = on;
    (ai, if on { cb(c, master_hit) } else { None })
}

/// The blows of Etched Into Bone and Soul or of the burst; the first one takes the Will, and they all have the stats of
/// that moment.
fn resource_attack(sim: &mut Sim, c: usize, burst: bool) {
    let first = if burst { 101 } else { 28 };
    sim.add_task(
        (c, burst),
        |sim, &(c, burst)| {
            let on = master(sim, c);
            let (k, full) = consume(sim, c, burst);
            let mut ai = if burst {
                hit(c, BURST, tag::ELEMENTAL_BURST, Element::Cryo, t::BURST[0][sim.chars[c].talent_burst() as usize])
            } else {
                hit(c, ETCHED, tag::ELEMENTAL_ART, Element::Cryo, t::SKILL[16][sim.chars[c].talent_skill() as usize])
            };
            ai.icd_tag = if burst { icd::TAG_ELEMENTAL_BURST } else { icd::TAG_ELEMENTAL_ART };
            ai.mult = ai.mult * k;
            if burst {
                st_of(sim, c).burst_in = on;
                if sim.status_active(c, C4_KEY) {
                    sim.delete_mod(c, C4_KEY);
                    sim.add_energy(c, C4_KEY, 15.0);
                }
            } else {
                let s = st_of(sim, c);
                s.used += 1;
                if !full {
                    s.joy = 0;
                }
            }
            let ap = sim.box_on_player(None, 4.0, 8.0);
            let delays: &[i32] = if burst { &[1, 25, 31, 37, 43, 67] } else { &[1, 8, 18, 25] };
            for &d in delays {
                sim.queue_attack(ai.clone(), ap.clone(), 0, d, vec![]);
            }
        },
        first - 1,
    );
}

impl Kit for Lohen {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::EnemyDamage, "lohen-will", c, gather);
        sim.subscribe(Ev::CharacterSwap, "lohen-leaves", c, |sim, a, &c| {
            if matches!(a, Args::Swap { prev, .. } if *prev == c) {
                leave(sim, c);
            }
        });
        if sim.chars[c].ascension >= 4 {
            use Ev::*;
            for ev in [SwirlCryo, CrystallizeCryo, Superconduct, Frozen, Melt, StellarSwirl, StellarConduct] {
                sim.subscribe(ev, A4_KEY, c, cryo_reaction);
            }
        }
        if sim.chars[c].is_hexerei {
            let m = Mod::attack("lohen-hexerei", -1, c, |sim, atk, _, &c| {
                let rites = &state(sim, c).rites;
                (!rites.is_empty() && matches!(atk.info.attack_tag, tag::NORMAL | tag::EXTRA))
                    .then(|| one_stat(st::DMGP, 0.4 * (1.0 - rites.iter().map(|x| 1.0 - x.1).product::<f64>())))
            });
            sim.add_mod(c, m);
        }
        if sim.chars[c].cons >= 6 {
            let m = Mod::attack("lohen-c6", -1, c, |sim, atk, _, &c| {
                (atk.info.abil == ETCHED || atk.info.abil == BURST && state(sim, c).burst_in).then(|| one_stat(st::CD, 1.75))
            });
            sim.add_mod(c, m);
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        for (j, (&h, &lag)) in HITMARKS[n].iter().zip(HITLAG[n]).enumerate() {
            let (mut ai, cb) = attack_hit(sim, c, format!("Normal {n}"), tag::NORMAL, if n == 4 { 4 + j } else { n });
            ai.hitlag_halt_frames = lag;
            let blow = |sim: &mut Sim, (ai, cb): &(AttackInfo, Option<CbFn>)| {
                let ap = sim.circle_on_player(Some(pt(0.0, 1.5)), 2.5);
                sim.queue_attack(ai.clone(), ap, 0, 0, vec![cb.clone()]);
            };
            sim.queue_char_task(c, (ai, cb), blow, h);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], HITMARKS[n][HITMARKS[n].len() - 1]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        for (h, lag) in [(18, 0.0), (26, 2.0)] {
            let (mut ai, cb) = attack_hit(sim, c, "Charge Attack".into(), tag::EXTRA, 6);
            ai.hitlag_halt_frames = lag;
            let ap = sim.box_on_player(None, 2.0, 5.0);
            sim.queue_attack(ai, ap, h, h, vec![cb]);
        }
        Ok(abil_info(table(40, &[(Attack, 32), (Skill, 27), (Burst, 27), (Dash, 26), (Jump, 26), (Swap, 30)]), 26, AnimState::ChargeAttack))
    }

    /// Masterstroke, or Etched Into Bone and Soul in it.
    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        if master(sim, c) {
            if std::mem::take(&mut st_of(sim, c).longer) {
                sim.extend_status(c, MASTER_KEY, 75);
            }
            resource_attack(sim, c, false);
            return Ok(abil_info(table(80, &[(Attack, 78), (Dash, 79), (Jump, 79), (Swap, 79)]), 78, AnimState::Skill));
        }
        leave(sim, c);
        st_of(sim, c).used = 0;
        sim.add_status(c, MASTER_KEY, MASTER_DUR, true);
        high_spirits(sim, c);
        if sim.chars[c].cons >= 4 {
            if sim.chars[c].energy < sim.chars[c].energy_max {
                sim.add_energy(c, C4_KEY, 15.0);
            } else {
                sim.add_status(c, C4_KEY, 900, true);
            }
        }
        sim.set_cd_with_delay(c, Skill, 1080, 19);
        Ok(abil_info(table(24, &[(Attack, 20), (Skill, 22), (Burst, 22), (Jump, 23), (Swap, 21)]), 20, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        if master(sim, c) {
            sim.extend_status(c, MASTER_KEY, 99);
        }
        resource_attack(sim, c, true);
        sim.set_cd(c, Burst, 900);
        sim.consume_energy(c, 7);
        Ok(abil_info(table(130, &[(Attack, 129), (Skill, 129), (Swap, 129)]), 129, AnimState::Burst))
    }

    fn action_stam(&self, sim: &Sim, c: usize, a: Action, _p: &Params) -> f64 {
        if a == Action::Charge && master(sim, c) { 10.0 } else { sim.default_action_stam(c, a) }
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if a == Action::Skill && master(sim, c) {
            let ready = state(sim, c).joy >= MOST_JOY && state(sim, c).used < most_uses(sim, c);
            return (ready, if ready { Failure::None } else { Failure::SkillCd });
        }
        sim.default_action_ready(c, a, p)
    }

    /// `.lohen.joy`, and `.lohen.will` — Will to Win on average.
    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        let s = state(sim, c);
        match fields[0].as_str() {
            "joy" => Ok(Value::Int(i64::from(s.joy))),
            "will" => Ok(Value::Float(s.will.iter().map(|&(w, p)| f64::from(w) * p).sum())),
            _ => Err(format!("invalid character condition: .lohen.{}", fields.join("."))),
        }
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 16 } else { 0 }
    }
}
