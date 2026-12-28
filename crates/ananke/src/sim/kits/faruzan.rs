//! Фарузан (анемо, лук): взрыв даёт отряду анемо-урон и снижает сопротивление анемо; полный выстрел после навыка
//! и шестое созвездие ставят вихрь.

use crate::num::num;
use std::collections::BTreeMap;

use super::{PLAYER, abil, abil_info, attack_info, normal_cancel, pt, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackInfo, Pos, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::geom::Point;
use crate::sim::mods::Mod;
use crate::sim::tables::{faruzan as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Faruzan;

pub(super) const VORTEX_ABIL: &str = "Pressurized Collapse";

#[derive(Clone, Default)]
struct State {
    hurricanes: i32,
    burst_src: i32,
    /// C4: the attack that gives energy now, and how many enemies it has hit.
    paid_src: i32,
    paid: i32,
}

crate::canon_struct!(State { hurricanes, paid } time { burst_src, paid_src });

const SKILL_KEY: &str = "faruzan-e";
const PARTICLE_ICD_KEY: &str = "faruzan-particle-icd";
const BUFF_KEY: &str = "faruzan-q-dmg-bonus";
const SHRED_KEY: &str = "faruzan-q-shred";
const A4_ICD_KEY: &str = "faruzan-a4-icd";
const C6_ICD_KEY: &str = "faruzan-c6-icd";
const ATTACK_HITMARKS: [i32; 4] = [14, 10, 24, 29];
const AIM_HITMARKS: [i32; 2] = [15, 86];
const HURRICANE_HITMARK: i32 = 49;

fn attack_frames() -> [Frames; 4] {
    [normal_cancel(14, 26), normal_cancel(10, 21), normal_cancel(24, 39), normal_cancel(29, 86)]
}

fn skill_frames() -> Frames {
    use Action::*;
    table(35, &[(Skill, 34), (Burst, 34), (Dash, 28), (Jump, 27), (Walk, 34), (Swap, 33)])
}

fn burst_frames() -> Frames {
    use Action::*;
    table(71, &[(Attack, 61), (Aim, 61), (Skill, 61), (Dash, 61), (Jump, 63), (Swap, 60)])
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 80.0;
    ch.normal_hit_num = 4;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("faruzan");
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn hit(c: usize, abil: &str, attack_tag: u8, mult: f64) -> AttackInfo {
    AttackInfo {
        actor: c,
        abil: abil.into(),
        attack_tag,
        icd_tag: icd::TAG_NONE,
        icd_group: icd::GROUP_DEFAULT,
        strike_type: StrikeType::Default,
        element: Element::Anemo,
        durability: 25.0,
        mult: num(mult),
        ..Default::default()
    }
}

fn shred(sim: &mut Sim, e: usize) {
    sim.enemy_add_resist_mod(e, SHRED_KEY, 240, true, Element::Anemo, -0.3);
}

fn shred_cb() -> Option<crate::sim::combat::CbFn> {
    cb((), |sim, a, _| {
        if let TargetRef::Enemy(e) = a.target {
            shred(sim, e);
        }
    })
}

/// Вихрь в точке через 33 кадра; статы — на момент появления.
fn collapse(sim: &mut Sim, c: usize, pos: Point) {
    let lvl = sim.chars[c].talent_skill() as usize;
    let mut ai = hit(c, VORTEX_ABIL, tag::ELEMENTAL_ART, t::VORTEX_DMG[lvl]);
    let snap = sim.snapshot(c, &mut ai);
    let ap = sim.combat.circle_on_target(Pos::Point(pos), None, 6.0);
    sim.add_task((c, ai, snap, ap), |sim, (c, ai, snap, ap)| {
            let c = *c;
            let c4 = (sim.chars[c].cons >= 4).then(|| cb(c, |sim, a, &c| {
                let src = a.atk.source_frame;
                let s = st_of(sim, c);
                if std::mem::replace(&mut s.paid_src, src) != src {
                    s.paid = 0;
                }
                s.paid += 1;
                // two for the first enemy and a half for each of the next four
                let n = s.paid;
                if n <= 5 {
                    sim.add_energy(c, "faruzan-c4", if n == 1 { 2.0 } else { 0.5 });
                }
            }));
            let a1 = if sim.chars[c].ascension >= 1 { shred_cb() } else { None };
            let particles = cb(c, |sim, a, &c| {
                if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
                    return;
                }
                sim.add_status(c, PARTICLE_ICD_KEY, 330, true);
                let d = sim.chars[c].particle_delay;
                sim.queue_particle("faruzan", 2.0, Element::Anemo, d);
            });
            sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap.clone(), 0, vec![c4.flatten(), a1, particles]);
        },
        33,
    );
}

fn buff_all(sim: &mut Sim, c: usize) {
    let lvl = sim.chars[c].talent_burst() as usize;
    let mut m = zero_stats();
    m[st::ANEMOP] = num(t::BURST_BUFF[lvl]);
    for i in 0..sim.chars.len() {
        sim.add_mod(i, Mod::stat_const(BUFF_KEY, 240, Some(st::ANEMOP), m).hitlag());
        if sim.chars[c].cons >= 6 {
            let crit = Mod::attack("faruzan-c6", 240, (), |_, atk, _, _| {
                let mut m = zero_stats();
                m[st::CD] = num(0.4);
                (atk.info.element == Element::Anemo).then_some(m)
            });
            sim.add_mod(i, crit.hitlag());
        }
    }
}

impl Kit for Faruzan {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension >= 4 {
            sim.subscribe(Ev::EnemyHit, "faruzan-a4-hook", c, |sim, a, &c| {
                let Args::Hit { atk, .. } = a else { return };
                use tag::*;
                if atk.info.element != Element::Anemo || !matches!(atk.info.attack_tag, NORMAL | EXTRA | PLUNGE | ELEMENTAL_ART | ELEMENTAL_ART_HOLD | ELEMENTAL_BURST) {
                    return;
                }
                if sim.status_active(atk.info.actor, BUFF_KEY) && !sim.status_active(c, A4_ICD_KEY) {
                    atk.info.flat_dmg += 0.32 * sim.char_stat(c, st::BASE_ATK);
                    sim.add_status(c, A4_ICD_KEY, 48, false);
                }
            });
        }
        if sim.chars[c].cons >= 6 {
            sim.subscribe(Ev::SpecialReactionAttack, "faruzan-c6-on-stellar-swirl-anemo", (), |sim, a, _| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.element == Element::Anemo && sim.status_active(atk.info.actor, "faruzan-c6") {
                    atk.snapshot.stats[st::CD] += 0.4;
                }
            });
            sim.subscribe(Ev::EnemyDamage, "faruzan-c6-hook", c, |sim, a, &c| {
                let Args::Damage { target, atk, amount } = a else { return };
                let on = sim.player.active;
                if *amount == 0.0 || atk.info.actor != on || !sim.status_active(on, BUFF_KEY) || sim.status_active(c, C6_ICD_KEY) {
                    return;
                }
                sim.add_status(c, C6_ICD_KEY, 180, false);
                let pos = sim.combat.pos_of(Pos::Target(*target));
                collapse(sim, c, pos);
            });
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let travel = p.get("travel").copied().unwrap_or(10) as i32;
        let n = sim.chars[c].normal_counter as usize;
        let lvl = sim.chars[c].talent_attack() as usize;
        let mut ai = hit(c, &format!("Normal {n}"), tag::NORMAL, t::ATTACK[n][lvl]);
        ai.strike_type = StrikeType::Pierce;
        ai.element = Element::Physical;
        let ap = sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -0.5)), 0.1, 1.0);
        sim.queue_attack(ai, ap, ATTACK_HITMARKS[n], ATTACK_HITMARKS[n] + travel, vec![]);
        let fr = attack_frames();
        let info = attack_info(sim, c, &fr, fr[n][Action::Invalid as usize], ATTACK_HITMARKS[n]);
        sim.chars[c].advance_normal_index();
        Ok(info)
    }

    fn aimed(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let hold = p.get("hold").copied().unwrap_or(1);
        if hold != 0 && hold != 1 {
            return Err(format!("invalid hold param supplied, got {hold}"));
        }
        let travel = p.get("travel").copied().unwrap_or(10) as i32;
        let lvl = sim.chars[c].talent_attack() as usize;
        let gale = sim.status_active(c, SKILL_KEY) && state(sim, c).hurricanes > 0;
        if gale {
            let s = st_of(sim, c);
            s.hurricanes -= 1;
            if s.hurricanes <= 0 {
                sim.delete_mod(c, SKILL_KEY);
            }
        }
        let mut ai = hit(c, "Fully-Charged Aimed Shot", tag::EXTRA, t::FULLAIM[lvl]);
        ai.strike_type = StrikeType::Pierce;
        ai.hit_weak_point = p.get("weakspot").copied().unwrap_or(0) == 1;
        ai.hitlag_halt_frames = 0.12 * 60.0;
        ai.hitlag_on_headshot_only = true;
        ai.is_deployable = true;
        if hold < 1 {
            ai.abil = "Aimed Shot".into();
            ai.element = Element::Physical;
            ai.mult = num(t::AIM[lvl]);
        }
        let (mut hm, mut n) = (AIM_HITMARKS[hold as usize], [26, 96][hold as usize]);
        let mut cbs = vec![];
        if gale && hold == 1 {
            ai.abil += " (Hurricane Arrow)";
            cbs.push(cb(c, |sim, a, &c| {
                let pos = sim.combat.pos_of(Pos::Target(a.target));
                collapse(sim, c, pos);
            }));
            if sim.chars[c].ascension >= 1 {
                (hm, n) = (HURRICANE_HITMARK, 60);
            }
        }
        let ap = sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -0.5)), 0.1, 1.0);
        sim.queue_attack(ai, ap, hm, hm + travel, cbs);
        Ok(abil_info(set(set(abil(n), Action::Dash, hm), Action::Jump, hm), hm, AnimState::Aim))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_skill() as usize;
        let ai = hit(c, "Wind Realm of Nasamjnin", tag::ELEMENTAL_ART, t::SKILL[lvl]);
        let ap = sim.circle_on_player(Some(pt(0.0, 3.0)), 3.0);
        sim.queue_attack(ai, ap, 14, 14, vec![]);
        st_of(sim, c).hurricanes = if sim.chars[c].cons >= 1 { 2 } else { 1 };
        sim.add_task(c, |sim, &c| {
                sim.add_status(c, SKILL_KEY, 1080, true);
                sim.set_cd(c, Action::Skill, 360);
            },
            12,
        );
        let fr = skill_frames();
        Ok(abil_info(fr, fr[Action::Jump as usize], AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_burst() as usize;
        let ai = hit(c, "The Wind's Secret Ways", tag::ELEMENTAL_BURST, t::BURST[lvl]);
        let ap = sim.circle_on_player(Some(pt(0.0, 1.5)), 6.3);
        sim.queue_attack(ai, ap, 54, 54, vec![shred_cb()]);
        let dur = if sim.chars[c].cons >= 2 { 745 + 360 } else { 745 };
        let src = sim.f;
        st_of(sim, c).burst_src = src;
        // многогранник обходит треугольник; игрок в боях стоит лицом вперёд
        let at = sim.combat.player.pos();
        let corners = [pt(at.x + 5.19, at.y + 10.5), pt(at.x - 5.19, at.y + 10.5), pt(at.x, at.y + 1.5)];
        for (k, i) in (137..=dur).step_by(120).enumerate() {
            let ap = sim.combat.circle_on_target(Pos::Point(corners[k % 3]), None, 6.0);
            sim.add_task((c, At(src), ap), |sim, (c, At(src), ap)| {
                    if state(sim, *c).burst_src == *src {
                        for e in sim.combat.enemies_within(ap) {
                            shred(sim, e);
                        }
                    }
                },
                43 + i,
            );
        }
        for i in (0..=dur).step_by(239).chain([dur]) {
            sim.add_task((c, At(src)), |sim, &(c, At(src))| {
                    if state(sim, c).burst_src == src {
                        buff_all(sim, c);
                    }
                },
                43 + i,
            );
        }
        sim.set_cd(c, Action::Burst, 1200);
        sim.consume_energy(c, 3);
        let fr = burst_frames();
        Ok(abil_info(fr, fr[Action::Swap as usize], AnimState::Burst))
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        match fields[0].as_str() {
            "hurricane-count" => Ok(Value::Int(if sim.status_active(c, SKILL_KEY) { state(sim, c).hurricanes as i64 } else { 0 })),
            _ => Err(format!("invalid character condition: .{}.{}", sim.chars[c].key, fields.join("."))),
        }
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 9 } else { 0 }
    }
}
