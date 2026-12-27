//! Сандроне (крио): заряженная атака-луч, пока копится расшифровка; навык её тратит; взрыв — залп и луч.
//! Decoding is kept in tenths, as in gcsim.

use crate::num::{Num, num};
use std::collections::BTreeMap;

use super::{abil_info, attack_info, normal_cancel, pt, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::{Kind, Mod, stat_fn};
use crate::sim::react::{POLESTAR_FIELD_KEY, STELLAR_CONDUCT_ENABLE_KEY, STELLAR_SWIRL_ENABLE_KEY, STELLAR_SWIRL_KEY};
use crate::sim::tables::{icd, sandrone as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag, total_atk, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Sandrone;

/// Что делает машина: ничего, копит, перегрузка в луче, перегрузка без луча.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Fagio {
    #[default]
    Idle,
    Decoding,
    OverdriveCharge,
    OverdriveIdle,
}

#[derive(Clone, Default)]
struct State {
    /// In tenths: 1000 is full.
    decode: i32,
    tick: usize,
    ca_length: i32,
    /// The attack ends after `beams` beams, not after a given number of frames.
    to_beams: bool,
    beams: i32,
    fagio: Fagio,
    /// Decoding lost since the last stack of tactics, in tenths.
    decreased: i32,
    tactics: i32,
    c2: i32,
    c6: i32,
    ca_src: i32,
    reduce_src: i32,
}

crate::canon_enum!(Fagio);
crate::canon_struct!(State { decode, tick, ca_length, to_beams, beams, fagio, decreased, tactics, c2, c6 } time { ca_src, reduce_src });

#[derive(Clone, Copy, PartialEq)]
enum Radiance {
    None,
    Conduct,
    Swirl,
}

const MAX_DECODE: i32 = 1000;
/// Decoding gained by an attack of so many beams.
const DECODE_FOR_BEAMS: [i32; 7] = [0, 128, 458, 788, 1118, 1448, 1778];
const C2_CD: [f64; 4] = [0.4, 0.6, 0.8, 1.0];
const C4_ICD_KEY: &str = "sandrone-c4-icd";
/// The game says "above 50"; gcsim compares tenths with 50, that is, asks for more than 5 (registry, Г16).
const A1_DECODE: i32 = 500;
const PARTICLE_ICD_KEY: &str = "sandrone-particle-icd";
const BONUS_KEY: &str = "sandrone-stellar-bonus";
const A4_KEY: &str = "sandrone-a4";
const FIRST_TICK: i32 = 18;
const OVERDRIVE_FIRST_TICK: i32 = 21;
const SWEEP_RATE: [i32; 24] = [24, 18, 25, 15, 18, 24, 18, 18, 22, 18, 18, 24, 18, 18, 24, 18, 18, 24, 18, 18, 24, 18, 18, 24];
const ATTACK_HITMARKS: [i32; 3] = [24, 25, 49];
const ATTACK_POISE: [f64; 3] = [102.0, 89.9, 137.5];
const ATTACK_HALT: [f64; 3] = [0.1, 0.1, 0.12];
const BURST_HITMARKS: [i32; 3] = [123, 123 + 12, 123 + 24];
const RAY_HITMARK: i32 = 123 + 24 + 30;

fn attack_frames() -> [Frames; 3] {
    let mk = |h, n, a, w| set(set(normal_cancel(h, n), Action::Attack, a), Action::Walk, w);
    [mk(24, 53, 30, 38), mk(25, 46, 31, 46), mk(49, 87, 69, 79)]
}

fn charge_end() -> Frames {
    use Action::*;
    table(20, &[(Attack, 2), (Charge, 28), (Skill, 0), (Burst, 0), (Dash, 0), (Jump, 0), (Walk, 16), (Swap, 1)])
}

fn skill_frames() -> Frames {
    use Action::*;
    table(46, &[(Attack, 10), (Burst, 6), (Dash, 26), (Swap, 27)])
}

fn burst_frames() -> Frames {
    use Action::*;
    table(128, &[(Attack, 101), (Skill, 100), (Dash, 103), (Jump, 103), (Walk, 105), (Swap, 102)])
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 3;
    ch.burst_con = 5;
    ch.normal_con = 3;
    ch.body = super::body("sandrone");
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn radiance(sim: &Sim, c: usize) -> Radiance {
    if sim.status_active(c, POLESTAR_FIELD_KEY) {
        Radiance::Conduct
    } else if sim.status_active(c, STELLAR_SWIRL_KEY) {
        Radiance::Swirl
    } else {
        Radiance::None
    }
}

/// Звёздный вид удара: множители для проводимости и рассеивания.
fn to_stellar(sim: &Sim, c: usize, ai: &mut AttackInfo, conduct: f64, swirl: f64) -> bool {
    let (text, tag, mult) = match radiance(sim, c) {
        Radiance::None => return false,
        Radiance::Conduct => (" (Stellar-Conduct)", tag::DIRECT_STELLAR_CONDUCT, conduct),
        Radiance::Swirl => (" (Stellar-Swirl)", tag::DIRECT_STELLAR_SWIRL, swirl),
    };
    ai.abil += text;
    ai.attack_tag = tag;
    ai.durability = 0.0;
    ai.mult = num(mult);
    ai.ignore_def_percent = 1.0;
    true
}

fn particle_cb(c: usize) -> Option<crate::sim::combat::CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 150, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("sandrone", 1.0, Element::Cryo, d);
    })
}

fn hit(c: usize, abil: &str, attack_tag: u8, icd_tag: u16, icd_group: u16, mult: f64) -> AttackInfo {
    AttackInfo {
        actor: c,
        abil: abil.into(),
        attack_tag,
        icd_tag,
        icd_group,
        strike_type: StrikeType::Default,
        element: Element::Cryo,
        durability: 25.0,
        mult: num(mult),
        ..Default::default()
    }
}

/// Идёт ли ещё тот же луч в том же состоянии.
fn alive(sim: &Sim, c: usize, src: i32, fagio: Fagio) -> bool {
    let s = state(sim, c);
    s.ca_src == src && s.fagio == fagio
}

/// The first shot of a charged attack; it gives the frame that names this attack.
fn start_ca(sim: &mut Sim, c: usize) -> i32 {
    let src = sim.f;
    let s = st_of(sim, c);
    (s.ca_src, s.reduce_src) = (src, -1);
    src
}

/// The attack ends on the next frame, so that the next action does not start on the frame of a hit.
fn exit_ca(sim: &mut Sim, c: usize) {
    sim.add_task(c, |sim, &c| {
            let src = sim.f;
            let s = st_of(sim, c);
            s.fagio = match s.fagio {
                Fagio::Decoding => Fagio::Idle,
                Fagio::OverdriveCharge => Fagio::OverdriveIdle,
                x => x,
            };
            s.ca_length = 0;
            s.ca_src = -1;
            s.reduce_src = src;
            sim.add_task((c, At(src)), |sim, &(c, At(src))| reduce_ticker(sim, c, src), 30);
        },
        1,
    );
}

fn sweep_ticker(sim: &mut Sim, c: usize, src: i32) {
    if !alive(sim, c, src, Fagio::Decoding) || state(sim, c).ca_length + src < sim.f {
        return;
    }
    let lvl = sim.chars[c].talent_attack() as usize;
    let ai = hit(c, "Sweeping Fire", tag::EXTRA, icd::TAG_SANDRONE_EXTRA_ATTACK_SWEEPING_FIRE, icd::GROUP_SANDRONE_SWEEPING_FIRE, t::CHARGE_SWEEP[lvl]);
    let ap = sim.box_on_player(Some(pt(0.0, -7.5)), 3.0, 15.0);
    sim.queue_attack(ai, ap, 0, 0, vec![]);
    let s = st_of(sim, c);
    let delay = SWEEP_RATE[s.tick];
    s.tick = (s.tick + 1) % SWEEP_RATE.len();
    sim.add_task((c, At(src)), |sim, &(c, At(src))| sweep_ticker(sim, c, src), delay);
}

fn overdrive_ticker(sim: &mut Sim, c: usize, src: i32) {
    if !alive(sim, c, src, Fagio::OverdriveCharge) || state(sim, c).ca_length + src < sim.f {
        return;
    }
    let lvl = sim.chars[c].talent_attack() as usize;
    let ai = hit(c, "Power Overdrive", tag::EXTRA, icd::TAG_SANDRONE_EXTRA_ATTACK_SWEEPING_FIRE, icd::GROUP_SANDRONE_SWEEPING_FIRE, t::CHARGE_OVERDRIVE[lvl]);
    let ap = sim.box_on_player(Some(pt(0.0, -7.5)), 3.0, 15.0);
    sim.queue_attack(ai, ap, 0, 10, vec![]);
    sim.add_task((c, At(src)), |sim, &(c, At(src))| overdrive_ticker(sim, c, src), 24);
}

fn beam_ticker(sim: &mut Sim, c: usize, src: i32) {
    if !alive(sim, c, src, Fagio::Decoding) || state(sim, c).ca_length + src < sim.f {
        return;
    }
    let lvl = sim.chars[c].talent_attack() as usize;
    let mut ai = hit(c, "Condensed Beam", tag::EXTRA, icd::TAG_SANDRONE_EXTRA_ATTACK_LASER, icd::GROUP_DEFAULT, t::CHARGE_BEAM[lvl]);
    ai.additional_tags = vec![tag::SANDRONE_BEAM];
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = 45.0;
    to_stellar(sim, c, &mut ai, t::CHARGE_BEAM_S_S_C[lvl], t::CHARGE_BEAM_S_SW[lvl]);
    let ap = sim.box_on_player(Some(pt(0.0, -7.5)), 3.0, 15.0);
    let cons = sim.chars[c].cons;
    let s = st_of(sim, c);
    // the stacks come before the beam hits
    if cons >= 2 {
        s.c2 = (s.c2 + 1).min(3);
    }
    s.c6 += 1;
    if cons >= 6 && s.c6 >= 3 {
        cluster_beam(sim, c);
    }
    sim.queue_attack(ai, ap, 0, 0, vec![particle_cb(c)]);
    add_decode(sim, c, 170);
    let s = st_of(sim, c);
    if s.fagio != Fagio::Decoding {
        return;
    }
    s.beams -= 1;
    if s.beams <= 0 {
        return exit_ca(sim, c);
    }
    sim.add_task((c, At(src)), |sim, &(c, At(src))| beam_ticker(sim, c, src), 60);
}

/// C6: one more hit with every beam from the third on.
fn cluster_beam(sim: &mut Sim, c: usize) {
    let mut ai = hit(c, "Condensed Cluster Beam (C6)", tag::EXTRA, icd::TAG_SANDRONE_EXTRA_ATTACK_LASER, icd::GROUP_DEFAULT, 1.0);
    ai.additional_tags = vec![tag::SANDRONE_BEAM];
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = if to_stellar(sim, c, &mut ai, 0.8, 1.2) { 45.0 } else { 30.0 };
    let ap = sim.box_on_player(Some(pt(0.0, -7.5)), 3.0, 15.0);
    sim.queue_attack(ai, ap, 3, 3, vec![]);
}

/// Расшифровка убывает: 2,5 за полсекунды, вне поля — втрое быстрее.
fn reduce_ticker(sim: &mut Sim, c: usize, src: i32) {
    let s = state(sim, c);
    if s.reduce_src != src || !matches!(s.fagio, Fagio::Idle | Fagio::OverdriveIdle) {
        return;
    }
    let amt = if sim.player.active != c { 75 } else { 25 };
    reduce_decode(sim, c, amt);
    if state(sim, c).decode > 0 {
        sim.add_task((c, At(src)), |sim, &(c, At(src))| reduce_ticker(sim, c, src), 30);
    }
}

fn gain_ticker(sim: &mut Sim, c: usize, src: i32) {
    if !alive(sim, c, src, Fagio::Decoding) {
        return;
    }
    add_decode(sim, c, 32);
    let f = sim.f;
    let s = st_of(sim, c);
    if s.fagio != Fagio::Decoding {
        return;
    }
    let delay = 12;
    if s.to_beams {
        s.ca_length = f - s.ca_src + delay;
    }
    sim.add_task((c, At(src)), |sim, &(c, At(src))| gain_ticker(sim, c, src), delay);
}

/// C1: decoding grows at half the rate.
fn slower(sim: &Sim, c: usize) -> i32 {
    if sim.chars[c].cons >= 1 { 2 } else { 1 }
}

fn add_decode(sim: &mut Sim, c: usize, amt: i32) {
    let amt = amt / slower(sim, c);
    let s = st_of(sim, c);
    s.decode += amt;
    if s.decode < MAX_DECODE {
        return;
    }
    s.decode = MAX_DECODE;
    sim.add_task(c, |sim, &c| {
            let s = st_of(sim, c);
            if s.decode < MAX_DECODE {
                return;
            }
            if s.fagio == Fagio::Decoding {
                s.fagio = Fagio::OverdriveCharge;
                if s.to_beams {
                    exit_ca(sim, c);
                } else {
                    sim.add_task(c, |sim, &c| {
                            let src = state(sim, c).ca_src;
                            overdrive_ticker(sim, c, src);
                        },
                        OVERDRIVE_FIRST_TICK,
                    );
                }
            }
            let s = st_of(sim, c);
            if s.fagio == Fagio::Idle {
                s.fagio = Fagio::OverdriveIdle;
            }
        },
        19,
    );
}

fn reduce_decode(sim: &mut Sim, c: usize, amt: i32) {
    let a1 = sim.chars[c].ascension >= 1;
    let s = st_of(sim, c);
    if s.decode <= 0 {
        return;
    }
    let start = s.decode;
    s.decode -= amt;
    if s.decode < 500 {
        s.fagio = Fagio::Idle;
    }
    s.decode = s.decode.max(0);
    if a1 {
        s.decreased += start - s.decode;
        s.tactics = (s.tactics + s.decreased / 100).min(10);
        s.decreased %= 100;
    }
}

/// A1: the ray takes all stacks of tactics.
fn a1_ray(sim: &mut Sim, c: usize) -> f64 {
    if sim.chars[c].ascension < 1 || radiance(sim, c) == Radiance::None {
        return 1.0;
    }
    1.0 + std::mem::take(&mut st_of(sim, c).tactics) as f64 * 0.1
}

/// C4: a shot after stellar damage of her own, once every 4 s.
fn c4_init(sim: &mut Sim, c: usize) {
    sim.subscribe(Ev::EnemyDamage, "sandrone-c4", c, |sim, a, &c| {
        let Args::Damage { target, atk, .. } = a else { return };
        if atk.info.actor != c {
            return;
        }
        let (mult, kind) = match atk.info.attack_tag {
            tag::DIRECT_STELLAR_CONDUCT => (1.25, tag::DIRECT_STELLAR_CONDUCT),
            tag::DIRECT_STELLAR_SWIRL | tag::REACTION_STELLAR_SWIRL => (1.875, tag::DIRECT_STELLAR_SWIRL),
            _ => return,
        };
        if sim.status_active(c, C4_ICD_KEY) {
            return;
        }
        sim.add_status(c, C4_ICD_KEY, 4 * 60, true);
        let ai = AttackInfo { durability: 0.0, ignore_def_percent: 1.0, ..hit(c, "Prismatic Resonance Cannon (C4)", kind, icd::TAG_NONE, icd::GROUP_DEFAULT, mult) };
        let ap = sim.combat.single_target(sim.combat.key_of(*target));
        sim.queue_attack(ai, ap, 15, 15, vec![]);
    });
}

fn cons_init(sim: &mut Sim, c: usize) {
    let cons = sim.chars[c].cons;
    if cons >= 1 {
        for i in 0..sim.chars.len() {
            sim.add_mod(i, Mod::react("sandrone-c1", -1, c, |sim, ai, &c| {
                if tag::is_stellar(ai.attack_tag) && state(sim, c).fagio == Fagio::Decoding { num(0.3) } else { num(0.0) }
            }));
        }
    }
    if cons >= 2 {
        sim.add_mod(c, Mod::attack("sandrone-c2", -1, c, |sim, atk, _, &c| {
            if !atk.info.additional_tags.contains(&tag::SANDRONE_BEAM) || radiance(sim, c) == Radiance::None {
                return None;
            }
            let mut m = zero_stats();
            m[st::CD] = num(C2_CD[state(sim, c).c2 as usize]);
            Some(m)
        }));
    }
    if cons >= 4 {
        c4_init(sim, c);
    }
    if cons >= 6 {
        sim.subscribe(Ev::ApplyAttack, "sandrone-c6", c, |sim, a, &c| {
            let Args::Attack(atk) = a else { return };
            if tag::is_stellar_direct(atk.info.attack_tag) && atk.info.actor == c && radiance(sim, c) != Radiance::None {
                atk.info.elevation += 0.2;
            }
        });
        sim.subscribe(Ev::SpecialReactionAttack, "sandrone-c6-stellar-atk", c, |sim, a, &c| {
            let Args::Hit { atk, .. } = a else { return };
            if tag::is_stellar_react(atk.info.attack_tag) && atk.info.actor == c && radiance(sim, c) != Radiance::None {
                atk.info.elevation += 0.2;
            }
        });
    }
}

fn stellar_bonus(sim: &mut Sim, c: usize) -> Num {
    (sim.char_total_atk(c) / 100.0 * 0.007).min(0.14)
}

impl Kit for Sandrone {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension >= 4 {
            let amount = stat_fn(c, |sim, &c| {
                let mut m = zero_stats();
                m[st::EM] = (total_atk(&sim.select_stat(c, true, &[st::BASE_ATK, st::ATKP, st::ATK])) * 0.08).min(160.0);
                Some(m)
            });
            sim.add_mod(c, Mod::new(A4_KEY, -1, Kind::Stat { stat: Some(st::EM), extra: true, amount }));
        }
        sim.custom.insert(STELLAR_CONDUCT_ENABLE_KEY.into(), 1.0);
        sim.custom.insert(STELLAR_SWIRL_ENABLE_KEY.into(), 1.0);
        sim.subscribe(Ev::EnemyHit, BONUS_KEY, c, |sim, a, &c| {
            let Args::Hit { atk, .. } = a else { return };
            if tag::is_stellar_direct(atk.info.attack_tag) {
                atk.info.base_dmg_bonus += stellar_bonus(sim, c);
            }
        });
        sim.subscribe(Ev::SpecialReactionAttack, &format!("{BONUS_KEY}-reaction"), c, |sim, a, &c| {
            let Args::Hit { atk, .. } = a else { return };
            if tag::is_stellar_react(atk.info.attack_tag) {
                atk.info.base_dmg_bonus += stellar_bonus(sim, c);
            }
        });
        cons_init(sim, c);
        Ok(())
    }

    fn next_queue_item_is_valid(&self, sim: &Sim, c: usize, _k: usize, a: Action, _p: &Params) -> KResult<()> {
        if matches!(a, Action::Jump | Action::Walk) && sim.current_state() == AnimState::Skill {
            return Err("sandrone cannot jump or walk during her skill".into());
        }
        sim.default_next_queue_item_is_valid(c, a)
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let lvl = sim.chars[c].talent_attack() as usize;
        let ai = AttackInfo {
            strike_type: StrikeType::Blunt,
            poise_dmg: ATTACK_POISE[n],
            element: Element::Physical,
            hitlag_factor: 0.01,
            hitlag_halt_frames: ATTACK_HALT[n] * 60.0,
            can_be_defense_halted: true,
            ..hit(c, &format!("Normal {n}"), tag::NORMAL, icd::TAG_NORMAL_ATTACK, icd::GROUP_DEFAULT, t::ATTACK[n][lvl])
        };
        let ap = match n {
            0 => sim.box_on_player(Some(pt(0.0, 0.5)), 4.3, 2.5),
            1 => sim.circle_on_player(Some(pt(0.0, 0.15)), 2.7),
            _ => sim.circle_on_player(Some(pt(0.0, 2.0)), 2.5),
        };
        sim.queue_attack(ai, ap, ATTACK_HITMARKS[n], ATTACK_HITMARKS[n], vec![]);
        let fr = attack_frames();
        let info = attack_info(sim, c, &fr, fr[n][Action::Invalid as usize], ATTACK_HITMARKS[n]);
        sim.chars[c].advance_normal_index();
        Ok(info)
    }

    fn charge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let windup = if matches!(sim.current_state(), AnimState::Idle | AnimState::Jump | AnimState::Dash | AnimState::Swap) { 25 } else { 0 };
        let (frames, beams) = (p.get("frames").copied(), p.get("beams").copied());
        if frames.is_some() && beams.is_some() {
            return Err("sandrone's charge takes either 'beams' or 'frames'".into());
        }
        let max = if sim.chars[c].cons >= 1 { 6 } else { 3 };
        let beams = beams.unwrap_or(max);
        if frames.is_none() {
            if !(0..=max).contains(&beams) {
                return Err(format!("sandrone cannot fire {beams} beams, at most {max}").into());
            }
            let most = MAX_DECODE - DECODE_FOR_BEAMS[beams as usize] / slower(sim, c);
            if state(sim, c).decode > most {
                return Err(format!("sandrone's decoding is too high for {beams} beams").into());
            }
        }
        let s = st_of(sim, c);
        s.tick = 0;
        s.to_beams = frames.is_none();
        s.ca_length = frames.unwrap_or(0) as i32;
        s.beams = if frames.is_some() { i32::MAX } else { beams as i32 };
        (s.c2, s.c6) = (0, 0);
        if let Some(n) = frames {
            sim.add_task(c, |sim, &c| exit_ca(sim, c), windup + FIRST_TICK + n as i32);
        }
        if state(sim, c).fagio == Fagio::OverdriveIdle {
            st_of(sim, c).fagio = Fagio::OverdriveCharge;
            sim.add_task(c, |sim, &c| {
                    let src = start_ca(sim, c);
                    overdrive_ticker(sim, c, src);
                },
                windup + OVERDRIVE_FIRST_TICK,
            );
        } else {
            st_of(sim, c).fagio = Fagio::Decoding;
            sim.add_task(c, |sim, &c| {
                    let src = start_ca(sim, c);
                    gain_ticker(sim, c, src);
                    sweep_ticker(sim, c, src);
                    sim.add_task((c, At(src)), |sim, &(c, At(src))| beam_ticker(sim, c, src), 60);
                },
                windup + FIRST_TICK,
            );
        }
        // длина луча меняется, пока он идёт
        let end = |sim: &Sim, a: Action, &(c, windup): &(usize, i32)| windup + FIRST_TICK + state(sim, c).ca_length + charge_end()[a as usize] + 1;
        Ok(ActionInfo::new((c, windup), end, i32::MAX, windup + FIRST_TICK + charge_end()[Action::Dash as usize], AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let travel = p.get("travel").copied().unwrap_or(10) as i32;
        // A1 looks at the decoding before the skill lowers it
        let strong = sim.chars[c].ascension >= 1 && state(sim, c).decode > A1_DECODE && radiance(sim, c) != Radiance::None;
        sim.queue_char_task(c, (c, travel, strong), |sim, &(c, travel, strong)| {
                let lvl = sim.chars[c].talent_skill() as usize;
                let mut ai = hit(c, "Prism Shot", tag::ELEMENTAL_ART, icd::TAG_NONE, icd::GROUP_DEFAULT, t::SKILL[lvl]);
                let ap = sim.combat.circle_on_target(sim.primary(), None, 0.5);
                sim.queue_attack(ai.clone(), ap.clone(), 5, 5 + travel, vec![particle_cb(c)]);
                to_stellar(sim, c, &mut ai, t::SKILL_S_S_C[lvl], t::SKILL_S_SW[lvl]);
                if strong {
                    ai.mult *= 4.0;
                }
                sim.queue_attack(ai, ap, 5, 5 + travel, vec![particle_cb(c)]);
            },
            19,
        );
        reduce_decode(sim, c, 700);
        for i in 1..=3 {
            sim.queue_char_task(c, c, |sim, &c| {
                    if sim.current_state() == AnimState::Skill {
                        reduce_decode(sim, c, 100);
                    }
                },
                6 * i,
            );
        }
        sim.set_cd(c, Action::Skill, 4 * 60);
        let fr = skill_frames();
        Ok(abil_info(fr, fr[Action::Burst as usize], AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_burst() as usize;
        let ai = hit(c, "Bombardment", tag::ELEMENTAL_BURST, icd::TAG_ELEMENTAL_BURST, icd::GROUP_DEFAULT, t::BURST[lvl]);
        let ap = sim.combat.circle_on_target(sim.primary(), None, 7.3);
        for delay in BURST_HITMARKS {
            sim.queue_char_task(c, (ai.clone(), ap.clone()), |sim, (ai, ap)| sim.queue_attack(ai.clone(), ap.clone(), 0, 0, vec![]), delay);
        }
        sim.queue_char_task(c, c, |sim, &c| {
                let lvl = sim.chars[c].talent_burst() as usize;
                let mut ai = hit(c, "Convective Inhibition Ray", tag::ELEMENTAL_BURST, icd::TAG_ELEMENTAL_BURST, icd::GROUP_DEFAULT, t::BURST_RAY[lvl]);
                ai.strike_type = StrikeType::Blunt;
                let k = a1_ray(sim, c);
                ai.poise_dmg = if to_stellar(sim, c, &mut ai, t::BURST_RAY_S_S_C[lvl] * k, t::BURST_RAY_S_SW[lvl] * k) { 100.0 } else { 70.0 };
                let ap = sim.combat.circle_on_target(sim.primary(), None, 7.5);
                sim.queue_attack(ai, ap, 0, 0, vec![]);
            },
            RAY_HITMARK,
        );
        sim.consume_energy(c, 7);
        sim.set_cd_with_delay(c, Action::Burst, 15 * 60, 0);
        let fr = burst_frames();
        Ok(abil_info(fr, fr[Action::Skill as usize], AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" => 24,
            "yelan-n0" => 17,
            _ => 0,
        }
    }
}
