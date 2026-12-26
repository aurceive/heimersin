//! Сандроне (крио): заряженная атака-луч, пока копится расшифровка; навык её тратит; взрыв — залп и луч.
//! Созвездия не перенесены.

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
    decode: f64,
    tick: usize,
    ca_length: i32,
    to_max: bool,
    fagio: Fagio,
    decreased: f64,
    tactics: i32,
    ca_src: i32,
    reduce_src: i32,
}

crate::canon_enum!(Fagio);
crate::canon_struct!(State { decode, tick, ca_length, to_max, fagio, decreased, tactics } time { ca_src, reduce_src });

#[derive(Clone, Copy, PartialEq)]
enum Radiance {
    None,
    Conduct,
    Swirl,
}

const MAX_DECODE: f64 = 100.0;
const PARTICLE_ICD_KEY: &str = "sandrone-particle-icd";
const BONUS_KEY: &str = "sandrone-stellar-bonus";
const A4_KEY: &str = "sandrone-a4";
const FIRST_TICK: i32 = 18;
const OVERDRIVE_FIRST_TICK: i32 = 21;
const SWEEP_RATE: [i32; 24] = [24, 18, 25, 15, 18, 24, 18, 18, 22, 18, 18, 24, 18, 18, 24, 18, 18, 24, 18, 18, 24, 18, 18, 24];
const ATTACK_HITMARKS: [i32; 3] = [24, 25, 49];
const ATTACK_POISE: [f64; 3] = [93.33, 92.72, 143.17];
const ATTACK_HALT: [f64; 3] = [0.09, 0.10, 0.12];
const BURST_HITMARKS: [i32; 3] = [123, 123 + 12, 123 + 24];
const RAY_HITMARK: i32 = 123 + 24 + 30;

fn attack_frames() -> [Frames; 3] {
    let mk = |h, n, a| set(set(normal_cancel(h, n), Action::Attack, a), Action::Charge, h);
    [mk(24, 38, 30), mk(25, 46, 31), mk(49, 79, 69)]
}

fn charge_end() -> Frames {
    use Action::*;
    table(20, &[(Attack, 2), (Charge, 28), (Skill, 0), (Burst, 0), (Dash, 0), (Jump, 0), (Swap, 1)])
}

fn skill_frames() -> Frames {
    use Action::*;
    table(600, &[(Attack, 10), (Charge, 46), (Skill, 46), (Burst, 6), (Dash, 26), (Swap, 28)])
}

fn burst_frames() -> Frames {
    use Action::*;
    table(128, &[(Attack, 101), (Skill, 100), (Dash, 103), (Jump, 103), (Walk, 105), (Swap, 102)])
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    if ch.cons > 0 {
        return Err("sandrone c1+ is not implemented yet".into());
    }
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

fn exit_ca(sim: &mut Sim, c: usize) {
    let src = sim.f;
    let s = st_of(sim, c);
    s.fagio = match s.fagio {
        Fagio::Decoding => Fagio::Idle,
        Fagio::OverdriveCharge => Fagio::OverdriveIdle,
        x => x,
    };
    s.ca_src = -1;
    s.reduce_src = src;
    sim.add_task((c, At(src)), |sim, &(c, At(src))| reduce_ticker(sim, c, src), 30);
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
    let ap = sim.combat.circle_on_target(sim.primary(), None, 0.5);
    sim.queue_attack(ai, ap, 0, 10, vec![]);
    // в gcsim дальше ставится обычный обстрел, а он в перегрузке не идёт
    sim.add_task((c, At(src)), |sim, &(c, At(src))| sweep_ticker(sim, c, src), 24);
}

fn beam_ticker(sim: &mut Sim, c: usize, src: i32) {
    if !alive(sim, c, src, Fagio::Decoding) || state(sim, c).ca_length + src < sim.f {
        return;
    }
    let lvl = sim.chars[c].talent_attack() as usize;
    let mut ai = hit(c, "Condensed Beam", tag::EXTRA, icd::TAG_SANDRONE_EXTRA_ATTACK_LASER, icd::GROUP_DEFAULT, t::CHARGE_BEAM[lvl]);
    ai.additional_tags = vec![tag::SANDRONE_BEAM];
    if to_stellar(sim, c, &mut ai, t::CHARGE_BEAM_S_S_C[lvl], t::CHARGE_BEAM_S_SW[lvl]) {
        ai.icd_tag = icd::TAG_NONE;
    }
    let ap = sim.box_on_player(Some(pt(0.0, -7.5)), 3.0, 15.0);
    sim.queue_attack(ai, ap, 0, 0, vec![particle_cb(c)]);
    add_decode(sim, c, 17.0);
    if state(sim, c).fagio != Fagio::Decoding {
        return;
    }
    sim.add_task((c, At(src)), |sim, &(c, At(src))| beam_ticker(sim, c, src), 60);
}

/// Расшифровка убывает: 2,5 за полсекунды, вне поля — втрое быстрее.
fn reduce_ticker(sim: &mut Sim, c: usize, src: i32) {
    let s = state(sim, c);
    if s.reduce_src != src || !matches!(s.fagio, Fagio::Idle | Fagio::OverdriveIdle) {
        return;
    }
    let amt = if sim.player.active != c { 2.5 * 3.0 } else { 2.5 };
    reduce_decode(sim, c, amt);
    sim.add_task((c, At(src)), |sim, &(c, At(src))| reduce_ticker(sim, c, src), 30);
}

fn gain_ticker(sim: &mut Sim, c: usize, src: i32) {
    if !alive(sim, c, src, Fagio::Decoding) {
        return;
    }
    add_decode(sim, c, 3.2);
    let f = sim.f;
    let s = st_of(sim, c);
    if s.fagio != Fagio::Decoding {
        return;
    }
    let delay = 12;
    if s.to_max {
        s.ca_length = f - s.ca_src + delay;
    }
    sim.add_task((c, At(src)), |sim, &(c, At(src))| gain_ticker(sim, c, src), delay);
}

fn add_decode(sim: &mut Sim, c: usize, amt: f64) {
    let s = st_of(sim, c);
    s.decode += amt;
    if s.decode < MAX_DECODE {
        return;
    }
    s.decode = MAX_DECODE;
    sim.add_task(c, |sim, &c| {
            if state(sim, c).fagio == Fagio::Decoding {
                st_of(sim, c).fagio = Fagio::OverdriveCharge;
                if state(sim, c).to_max {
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

fn reduce_decode(sim: &mut Sim, c: usize, amt: f64) {
    let a1 = sim.chars[c].ascension >= 1;
    let s = st_of(sim, c);
    let start = s.decode;
    s.decode -= amt;
    if s.decode < 50.0 {
        s.fagio = Fagio::Idle;
    }
    s.decode = s.decode.max(0.0);
    if a1 {
        s.decreased += start - s.decode;
        s.tactics = (s.tactics + (s.decreased / 10.0) as i32).min(10);
        s.decreased %= 10.0;
    }
}

fn a1_burst(sim: &Sim, c: usize) -> f64 {
    if sim.chars[c].ascension < 1 { 1.0 } else { 1.0 + state(sim, c).tactics as f64 * 0.1 }
}

fn stellar_bonus(sim: &mut Sim, c: usize) -> Num {
    (sim.char_total_atk(c) / 100.0 * 0.0035).min(0.07)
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
        Ok(())
    }

    fn next_queue_item_is_valid(&self, sim: &Sim, c: usize, _k: usize, a: Action, _p: &Params) -> KResult<()> {
        if a == Action::Jump && sim.player.last_action.typ == Action::Skill {
            return Err("cannot jump during skill".into());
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
            0 => sim.circle_on_player(Some(pt(0.0, 0.5)), 2.2),
            1 => sim.box_on_player(Some(pt(0.0, -1.3)), 2.3, 4.3),
            _ => sim.box_on_player(Some(pt(0.0, -0.8)), 3.0, 4.3),
        };
        sim.queue_attack(ai, ap, ATTACK_HITMARKS[n], ATTACK_HITMARKS[n], vec![]);
        let fr = attack_frames();
        let info = attack_info(sim, c, &fr, fr[n][Action::Invalid as usize], ATTACK_HITMARKS[n]);
        sim.chars[c].advance_normal_index();
        Ok(info)
    }

    fn charge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let windup = if matches!(sim.current_state(), AnimState::Idle | AnimState::Jump | AnimState::Dash | AnimState::Swap) { 25 } else { 0 };
        let frames = p.get("frames").copied();
        let s = st_of(sim, c);
        s.tick = 0;
        s.to_max = frames.is_none();
        if let Some(n) = frames {
            s.ca_length = (n as i32).min(735 - 26 - FIRST_TICK);
            let end = windup + FIRST_TICK + s.ca_length;
            sim.add_task(c, |sim, &c| exit_ca(sim, c), end);
        }
        if state(sim, c).fagio == Fagio::OverdriveCharge {
            sim.queue_char_task(c, c, |sim, &c| {
                    let src = sim.f;
                    let s = st_of(sim, c);
                    (s.ca_src, s.reduce_src) = (src, -1);
                    overdrive_ticker(sim, c, src);
                },
                windup + FIRST_TICK,
            );
        } else {
            st_of(sim, c).fagio = Fagio::Decoding;
            sim.queue_char_task(c, c, |sim, &c| {
                    let src = sim.f;
                    let s = st_of(sim, c);
                    (s.ca_src, s.reduce_src) = (src, -1);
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
        sim.queue_char_task(c, (c, travel), |sim, &(c, travel)| {
                let lvl = sim.chars[c].talent_skill() as usize;
                let mut ai = hit(c, "Prism Shot", tag::ELEMENTAL_ART, icd::TAG_NONE, icd::GROUP_DEFAULT, t::SKILL[lvl]);
                let ap = sim.combat.circle_on_target(sim.primary(), None, 0.5);
                sim.queue_attack(ai.clone(), ap.clone(), 5, 5 + travel, vec![particle_cb(c)]);
                to_stellar(sim, c, &mut ai, t::SKILL_S_S_C[lvl], t::SKILL_S_SW[lvl]);
                if sim.chars[c].ascension >= 1 && state(sim, c).decode > 50.0 {
                    ai.mult *= 4.0;
                }
                sim.queue_attack(ai, ap, 5, 5 + travel, vec![particle_cb(c)]);
                reduce_decode(sim, c, 100.0);
            },
            15,
        );
        sim.set_cd(c, Action::Skill, 4 * 60);
        let fr = skill_frames();
        Ok(abil_info(fr, fr[Action::Burst as usize], AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_burst() as usize;
        let ai = hit(c, "Bombardment", tag::ELEMENTAL_BURST, icd::TAG_ELEMENTAL_BURST, icd::GROUP_DEFAULT, t::BURST[lvl]);
        let ap = sim.box_on_player(Some(pt(0.0, -5.0)), 14.0, 12.0);
        for delay in BURST_HITMARKS {
            sim.queue_char_task(c, (ai.clone(), ap.clone()), |sim, (ai, ap)| sim.queue_attack(ai.clone(), ap.clone(), 0, 0, vec![]), delay);
        }
        sim.queue_char_task(c, (c, ap), |sim, (c, ap)| {
                let c = *c;
                // множители луча в gcsim берутся по уровню навыка
                let lvl = sim.chars[c].talent_skill() as usize;
                let mut ai = hit(c, "Convective Inhibition Ray", tag::ELEMENTAL_BURST, icd::TAG_ELEMENTAL_BURST, icd::GROUP_DEFAULT, t::BURST_RAY[lvl]);
                let k = a1_burst(sim, c);
                to_stellar(sim, c, &mut ai, t::BURST_RAY_S_S_C[lvl] * k, t::BURST_RAY_S_SW[lvl] * k);
                sim.queue_attack(ai, ap.clone(), 0, 0, vec![]);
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
