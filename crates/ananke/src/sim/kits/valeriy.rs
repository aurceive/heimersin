//! Валерий (электро, меч): навык со щитом копит порыв, особая заряженная атака его тратит и усиливает электро-
//! удары того, кто на поле; взрыв — электро-удары вокруг. Созвездия — все; щит с2 урона не меняет и не сделан.

use crate::num::{lit, num};
use std::collections::BTreeMap;

use super::{abil, abil_info, attack_info, normal_cancel, pt, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::react::POLESTAR_FIELD_KEY;
use crate::sim::shield::{Shield, ShieldType};
use crate::sim::tables::{icd, valeriy as t};
use crate::sim::mods::Mod;
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Valeriy;

#[derive(Clone, Default)]
struct State {
    momentum: f64,
    stacks: i32,
    a1: f64,
    a4: f64,
    burst_src: i32,
    /// С1: первый навык боя уже был.
    c1_used: bool,
}

crate::canon_struct!(State { momentum, stacks, a1, a4, c1_used } time { burst_src });

const MAX_MOMENTUM: f64 = 100.0;
const NEED_MOMENTUM: f64 = 40.0;
const A1_LIMIT: f64 = 80.0;
const CA_BUFF_KEY: &str = "valeriy-ca-buff";
const PARTICLE_ICD_KEY: &str = "valeriy-particle-icd";
const BURST_KEY: &str = "valeriy-burst";
const C1_ICD_KEY: &str = "valeriy-c1-icd";
const C6_KEY: &str = "valeriy-c6";
const ATTACK_HITMARKS: [i32; 3] = [13, 6, 33];
const ATTACK_HALT: [f64; 3] = [0.03, 0.03, 0.1];
const ATTACK_RADIUS: [f64; 3] = [1.7, 1.5, 1.8];
const ATTACK_OFFSETS: [f64; 3] = [0.8, 1.2, 0.5];
const CHARGE_HITMARK: i32 = 39;
const SPECIAL_HITMARK: i32 = 46;
const BURST_HITMARK: i32 = 47;
/// Промежутки между тремя ударами взрыва и до следующей тройки, с.
const BURST_TICKS: [[f64; 3]; 6] = [[0.46, 0.51, 0.2], [0.66, 0.46, 0.2], [0.48, 0.69, 0.2], [0.61, 0.61, 0.2], [0.36, 0.91, 0.2], [0.71, 0.61, 0.2]];
const BURST_TICK_DELAY: f64 = 0.15;

fn attack_frames() -> [Frames; 3] {
    let mk = |h, n, a, c| set(set(normal_cancel(h, n), Action::Attack, a), Action::Charge, c);
    [mk(13, 31, 16, 15), mk(6, 27, 20, 17), mk(33, 62, 43, 40)]
}

fn special_frames() -> Frames {
    use Action::*;
    table(69, &[(Skill, 68), (Dash, 68), (Jump, 68), (Walk, 68), (Swap, 67)])
}

fn skill_frames() -> Frames {
    use Action::*;
    table(33, &[(Burst, 32), (Dash, 32), (Walk, 32), (Swap, 31)])
}

fn burst_frames() -> Frames {
    use Action::*;
    table(58, &[(Attack, 56), (Walk, 57), (Swap, 56)])
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 3;
    ch.normal_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("valeriy");
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn hit(c: usize, abil: &str, attack_tag: u8, icd_tag: u16, element: Element, mult: f64) -> AttackInfo {
    AttackInfo {
        actor: c,
        abil: abil.into(),
        attack_tag,
        icd_tag,
        icd_group: icd::GROUP_DEFAULT,
        strike_type: StrikeType::Default,
        element,
        durability: 25.0,
        mult: num(mult),
        ..Default::default()
    }
}

/// Сколько порыва прибавилось на самом деле. С4: на 30 % больше, предел выше.
fn add_momentum(sim: &mut Sim, c: usize, amount: f64) -> f64 {
    let c4 = sim.chars[c].cons >= 4;
    let amount = amount * (1.0 + if c4 { 0.3 } else { 0.0 });
    let s = st_of(sim, c);
    let was = s.momentum;
    s.momentum = (was + amount).min(MAX_MOMENTUM + if c4 { 30.0 } else { 0.0 });
    s.momentum - was
}

fn particle_cb(c: usize) -> Option<crate::sim::combat::CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 18, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("valeriy", 3.0, Element::Electro, d);
    })
}

/// С6: особая заряженная и удары взрыва метят врага.
fn c6_cb(sim: &Sim, c: usize) -> Option<crate::sim::combat::CbFn> {
    if sim.chars[c].cons < 6 {
        return None;
    }
    cb((), |sim, a, _| {
        if let TargetRef::Enemy(e) = a.target {
            sim.enemy_add_status(e, C6_KEY, 7 * 60, true);
        }
    })
}

fn burst_alive(sim: &Sim, c: usize, src: i32) -> bool {
    state(sim, c).burst_src == src && sim.status_active(c, BURST_KEY)
}

fn burst_ticker(sim: &mut Sim, c: usize, src: i32) {
    if !burst_alive(sim, c, src) {
        return;
    }
    let d = BURST_TICKS[sim.roll_int(6)];
    for x in [0.0, d[0], d[0] + d[1]] {
        sim.add_task((c, At(src)), |sim, &(c, At(src))| {
                if !burst_alive(sim, c, src) {
                    return;
                }
                let lvl = sim.chars[c].talent_burst() as usize;
                let mut ai = hit(c, "Burst (Tick)", tag::ELEMENTAL_BURST, icd::TAG_ELEMENTAL_BURST, Element::Electro, t::BURST_DOT[lvl]);
                ai.icd_group = icd::GROUP_VALERIY_BURST;
                ai.additional_tags = vec![tag::VALERIY_SPECIAL];
                let ap = sim.circle_on_player(None, 5.0);
                let mark = c6_cb(sim, c);
                sim.queue_attack(ai, ap, 0, 0, vec![mark]);
            },
            ((x + BURST_TICK_DELAY) * 60.0 + 0.5) as i32,
        );
    }
    let next = ((d[0] + d[1] + d[2]) * 60.0 + 0.5) as i32;
    sim.add_task((c, At(src)), |sim, &(c, At(src))| burst_ticker(sim, c, src), next);
}

impl Kit for Valeriy {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        // после особой заряженной: 15 электро-ударов того, кто на поле, сильнее; в поле звезды — только звёздные
        sim.subscribe(Ev::EnemyHit, "valeriy-charge", c, |sim, a, &c| {
            let Args::Hit { atk, .. } = a else { return };
            if atk.info.element != Element::Electro || state(sim, c).stacks <= 0 || atk.info.actor != sim.player.active || !sim.status_active(c, CA_BUFF_KEY) {
                return;
            }
            let lvl = sim.chars[c].talent_attack() as usize;
            let a4 = if sim.chars[c].ascension >= 4 { state(sim, c).a4 } else { 0.0 };
            let tag = atk.info.attack_tag;
            let scaling = if sim.status_active(c, POLESTAR_FIELD_KEY) {
                if tag != tag::DIRECT_STELLAR_CONDUCT {
                    return;
                }
                t::SSC[lvl] + 0.009 * a4
            } else {
                if !matches!(tag, tag::ELEMENTAL_BURST | tag::ELEMENTAL_ART | tag::ELEMENTAL_ART_HOLD | tag::NORMAL | tag::EXTRA | tag::PLUNGE) {
                    return;
                }
                t::ELECTRO[lvl] + 0.003 * a4
            };
            atk.info.flat_dmg += scaling * sim.char_total_atk(c);
            st_of(sim, c).stacks -= 1;
        });
        if sim.chars[c].ascension >= 1 {
            sim.subscribe(Ev::EnemyHit, "valeriy-a1", c, |sim, a, &c| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.actor != sim.player.active || atk.info.element != Element::Electro {
                    return;
                }
                if !sim.status_active(c, BURST_KEY) || state(sim, c).a1 >= A1_LIMIT * (1.0 + if sim.chars[c].cons >= 4 { 0.3 } else { 0.0 }) {
                    return;
                }
                let got = add_momentum(sim, c, 5.0);
                st_of(sim, c).a1 += got;
            });
        }
        if sim.chars[c].cons >= 6 {
            // удары его особой атаки и взрыва вдвое сильнее; помеченных электро бьёт с большим шансом крита
            sim.add_mod(c, Mod::attack("valeriy-c6-self", -1, (), |_, atk, _, _| {
                atk.info.additional_tags.contains(&tag::VALERIY_SPECIAL).then(|| {
                    let mut m = zero_stats();
                    m[st::DMGP] = num(1.0);
                    m
                })
            }));
            for i in 0..sim.chars.len() {
                sim.add_mod(i, Mod::attack(C6_KEY, -1, (), |sim, atk, t, _| {
                    let TargetRef::Enemy(e) = t else { return None };
                    if atk.info.element != Element::Electro || !sim.combat.enemies[e].status_active(C6_KEY, sim.f) {
                        return None;
                    }
                    let mut m = zero_stats();
                    m[st::CR] = num(0.1);
                    m[st::CD] = num(if atk.info.attack_tag == tag::DIRECT_STELLAR_CONDUCT { 0.4 } else { 0.0 });
                    Some(m)
                }));
            }
        }
        Ok(())
    }

    fn next_queue_item_is_valid(&self, sim: &Sim, c: usize, _k: usize, a: Action, _p: &Params) -> KResult<()> {
        if a == Action::Charge && state(sim, c).momentum >= NEED_MOMENTUM {
            return Ok(());
        }
        sim.default_next_queue_item_is_valid(c, a)
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let lvl = sim.chars[c].talent_attack() as usize;
        let ai = AttackInfo {
            strike_type: StrikeType::Slash,
            hitlag_factor: 0.01,
            hitlag_halt_frames: ATTACK_HALT[n] * 60.0,
            can_be_defense_halted: true,
            ..hit(c, &format!("Normal {n}"), tag::NORMAL, icd::TAG_NORMAL_ATTACK, Element::Physical, t::ATTACK[n][lvl])
        };
        let ap = sim.circle_on_player(Some(pt(0.0, ATTACK_OFFSETS[n])), ATTACK_RADIUS[n]);
        sim.queue_attack(ai, ap, ATTACK_HITMARKS[n], ATTACK_HITMARKS[n], vec![]);
        let fr = attack_frames();
        let info = attack_info(sim, c, &fr, fr[n][Action::Invalid as usize], ATTACK_HITMARKS[n]);
        sim.chars[c].advance_normal_index();
        Ok(info)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_attack() as usize;
        if state(sim, c).momentum < NEED_MOMENTUM {
            let mut ai = hit(c, "Charge", tag::EXTRA, icd::TAG_EXTRA_ATTACK, Element::Physical, t::CHARGE[lvl]);
            ai.strike_type = StrikeType::Slash;
            let ap = sim.circle_on_player(Some(pt(0.0, 1.0)), 2.2);
            sim.queue_attack(ai, ap, CHARGE_HITMARK, CHARGE_HITMARK, vec![]);
            let fr = abil(50);
            return Ok(abil_info(fr, fr[Action::Swap as usize], AnimState::ChargeAttack));
        }
        sim.queue_char_task(c, c, |sim, &c| {
                let lvl = sim.chars[c].talent_attack() as usize;
                let mut ai = hit(c, "Special Charge", tag::EXTRA, icd::TAG_NONE, Element::Electro, t::SPECIAL_CHARGE[lvl]);
                ai.strike_type = StrikeType::Pierce;
                ai.additional_tags = vec![tag::VALERIY_SPECIAL];
                let ap = sim.box_on_player(Some(pt(0.0, -0.1)), 5.0, 8.0);
                let mark = c6_cb(sim, c);
                sim.queue_attack(ai, ap, 0, 0, vec![mark]);
                st_of(sim, c).stacks = 15;
                sim.add_status(c, CA_BUFF_KEY, 18 * 60, true);
                let spent = state(sim, c).momentum;
                st_of(sim, c).a4 = spent;
                if sim.chars[c].cons >= 1 && !sim.status_active(c, C1_ICD_KEY) {
                    sim.add_status(c, C1_ICD_KEY, 15 * 60, true);
                    sim.add_energy(c, "valeriy-c1", (6.0 + (spent - 40.0) / 10.0 * 1.5).min(15.0));
                }
                st_of(sim, c).momentum = 0.0;
            },
            SPECIAL_HITMARK,
        );
        let fr = special_frames();
        Ok(abil_info(fr, fr[Action::Swap as usize], AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.queue_char_task(c, c, |sim, &c| {
                let first = sim.chars[c].cons >= 1 && !std::mem::replace(&mut st_of(sim, c).c1_used, true);
                add_momentum(sim, c, 40.0 * (1.0 + if first { 0.5 } else { 0.0 }));
                let lvl = sim.chars[c].talent_skill() as usize;
                let hp = t::SKILL_SHIELD_ATK[lvl] * sim.char_total_atk(c) + t::SKILL_SHIELD_FLAT[lvl];
                let f = sim.f;
                sim.add_shield(Shield {
                    owner: c,
                    target: -1,
                    typ: ShieldType::ValeriySkill,
                    name: "Valeriy Skill",
                    src: f,
                    ele: Element::Electro,
                    // щит урона не меняет
                    hp,
                    em_bonus: lit(0.0),
                    expires: f + 18 * 60,
                });
            },
            29,
        );
        sim.queue_char_task(c, c, |sim, &c| {
                let lvl = sim.chars[c].talent_skill() as usize;
                let ai = hit(c, "Skill", tag::ELEMENTAL_ART, icd::TAG_NONE, Element::Electro, t::SKILL[lvl]);
                let ap = sim.circle_on_player(None, 5.0);
                sim.queue_attack(ai, ap, 0, 0, vec![particle_cb(c)]);
                if sim.chars[c].cons >= 2 {
                    let mut m = zero_stats();
                    m[st::EM] = num(100.0);
                    for i in 0..sim.chars.len() {
                        sim.add_mod(i, Mod::stat_const("valeriy-c2", 15 * 60, Some(st::EM), m).hitlag());
                    }
                }
            },
            27,
        );
        sim.set_cd_with_delay(c, Action::Skill, 10 * 60, 25);
        let fr = skill_frames();
        Ok(abil_info(fr, fr[Action::Swap as usize], AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.queue_char_task(c, c, |sim, &c| {
                let lvl = sim.chars[c].talent_burst() as usize;
                let ai = hit(c, "Burst", tag::ELEMENTAL_BURST, icd::TAG_NONE, Element::Electro, t::BURST[lvl]);
                let ap = sim.circle_on_player(None, 5.0);
                sim.queue_attack(ai, ap, 0, 0, vec![]);
                sim.add_status(c, BURST_KEY, 12 * 60, true);
                let src = sim.f;
                st_of(sim, c).burst_src = src;
                burst_ticker(sim, c, src);
                if sim.chars[c].ascension >= 1 {
                    st_of(sim, c).a1 = 0.0;
                }
            },
            BURST_HITMARK,
        );
        sim.set_cd(c, Action::Burst, 15 * 60);
        sim.consume_energy(c, 7);
        let fr = burst_frames();
        Ok(abil_info(fr, fr[Action::Swap as usize], AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 17 } else { 0 }
    }
}
