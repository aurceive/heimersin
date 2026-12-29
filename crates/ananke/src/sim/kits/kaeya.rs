//! Kaeya (cryo, sword): icicles circle the active character. Enemies here never die and
//! nobody attacks the characters, so C2 and C4 (a shield below 20% HP) are left out.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, CbFn, Snapshot, cb, cb_fn};
use crate::sim::data::At;
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, kaeya as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag, total_atk};
use crate::sim::{Sim, SimResult};

pub struct Kaeya;

#[derive(Clone, Default)]
struct State {
    /// When the burst was cast: the icicles of an older one stop.
    burst_src: i32,
    /// Extra particles of A4 dropped by the skill cast then.
    extra: i32,
    extra_src: i32,
}

crate::canon_struct!(State { extra } time { burst_src, extra_src });

const BURST_KEY: &str = "kaeya-q";
const BURST_HITMARK: i32 = 53;
const PARTICLE_ICD_KEY: &str = "kaeya-particle-icd";
const ATTACK_HITMARKS: [i32; 5] = [14, 9, 14, 23, 30];
const ATTACK_HALT: [f64; 5] = [0.03, 0.03, 0.06, 0.06, 0.1];

fn attack_frames() -> [Frames; 5] {
    let f = |hit, all, attack| set(normal_cancel(hit, all), Action::Attack, attack);
    [f(14, 30, 21), f(9, 25, 21), f(14, 47, 39), f(23, 46, 38), normal_cancel(30, 64)]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 5;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("kaeya");
    ch.state = Box::new(State { burst_src: -1, extra_src: -1, ..Default::default() });
    Ok(())
}

fn particle_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 18, true);
        let n = if sim.roll("kaeya-particle", 0.67) { 3.0 } else { 2.0 };
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("kaeya", n, Element::Cryo, d);
    })
}

/// A4: up to two more particles from the enemies the skill leaves frozen.
fn frozen_cb(sim: &mut Sim, c: usize) -> Option<CbFn> {
    if sim.chars[c].ascension < 4 {
        return None;
    }
    cb((c, At(sim.f)), |sim, a, &(c, src)| {
        if a.target.kind() != TargetKind::Enemy || !sim.aura_contains(a.target, Element::Frozen) {
            return;
        }
        let s = sim.kit_state::<State>(c);
        if s.extra_src != src.0 {
            (s.extra_src, s.extra) = (src.0, 0);
        }
        if s.extra == 2 {
            return;
        }
        s.extra += 1;
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("kaeya", 1.0, Element::Cryo, d);
    })
}

/// An icicle comes round to the enemy every two seconds.
fn icicle(sim: &mut Sim, (c, src, ai, snap): &(usize, At, AttackInfo, Snapshot)) {
    if sim.status_duration(BURST_KEY) == 0 || sim.kit_state_ref::<State>(*c).burst_src != src.0 {
        return;
    }
    let ap = sim.combat.circle_on_target(PLAYER, None, 4.0);
    sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap, 0, vec![]);
    sim.add_task((*c, *src, ai.clone(), snap.clone()), icicle, 120);
}

impl Kit for Kaeya {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.player.dash_stam_mods.retain(|m| m.0 != "utility-dash");
        sim.player.dash_stam_mods.push(("utility-dash".into(), -1, -0.2));
        if sim.chars[c].cons >= 1 {
            let c1 = Mod::attack("kaeya-c1", -1, (), |sim, atk, target, _| {
                let cold = target.kind() == TargetKind::Enemy && (sim.aura_contains(target, Element::Cryo) || sim.aura_contains(target, Element::Frozen));
                (cold && matches!(atk.info.attack_tag, tag::NORMAL | tag::EXTRA)).then(|| one_stat(st::CR, 0.15))
            });
            sim.add_mod(c, c1);
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let lvl = sim.chars[c].talent_attack() as usize;
        let ai = melee_hit(c, n, StrikeType::Slash, t::AUTO[n][lvl], ATTACK_HALT[n]);
        let at = Some(pt(0.0, [0.8, 1.2, -0.2, 0.3, 0.5][n]));
        let ap = match n {
            2 => sim.combat.box_on_target(PLAYER, at, 1.0, 2.6),
            3 => sim.combat.box_on_target(PLAYER, at, 1.0, 3.5),
            _ => sim.combat.circle_on_target(PLAYER, at, [1.7, 1.5, 0.0, 0.0, 1.8][n]),
        };
        let hitmark = ATTACK_HITMARKS[n];
        sim.queue_attack(ai, ap, hitmark, hitmark, vec![]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], hitmark);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_attack() as usize;
        for (i, y) in [1.0, 1.3].into_iter().enumerate() {
            let mut ai = hit(c, format!("Charge {i}"), tag::EXTRA, Element::Physical, t::CHARGE[i][lvl]);
            ai.icd_tag = icd::TAG_NORMAL_ATTACK;
            ai.strike_type = StrikeType::Slash;
            let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, y)), 2.2);
            sim.queue_attack(ai, ap, 16, 16, vec![]);
        }
        use Action::*;
        Ok(abil_info(table(55, &[(Skill, 37), (Burst, 36), (Dash, 25), (Jump, 24), (Swap, 34)]), 24, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Frostgnaw", tag::ELEMENTAL_ART, Element::Cryo, t::SKILL[sim.chars[c].talent_skill() as usize]);
        ai.durability = 50.0;
        let ap = sim.combat.box_on_target(PLAYER, Some(pt(0.0, -0.2)), 4.0, 8.0);
        let extra = frozen_cb(sim, c);
        // A1
        let heal = (sim.chars[c].ascension >= 1).then(|| {
            cb_fn(c, |sim, a, &c| {
                if a.target.kind() == TargetKind::Enemy {
                    let hp = total_atk(&a.atk.snapshot.stats) * 0.15;
                    sim.heal(c, sim.player.active, hp);
                }
            })
        });
        sim.queue_attack(ai, ap, 0, 28, vec![heal, particle_cb(c), extra]);
        sim.set_cd_with_delay(c, Action::Skill, 360, 25);
        use Action::*;
        Ok(abil_info(table(53, &[(Burst, 52), (Dash, 25), (Jump, 26), (Swap, 49)]), 25, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Glacial Waltz", tag::ELEMENTAL_BURST, Element::Cryo, t::BURST[sim.chars[c].talent_burst() as usize]);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        let snap = sim.snapshot(c, &mut ai);
        sim.add_global_status(BURST_KEY, 480 + BURST_HITMARK + 1);
        let src = sim.f;
        sim.kit_state::<State>(c).burst_src = src;
        let count = if sim.chars[c].cons >= 6 { 4 } else { 3 };
        for i in 0..count {
            sim.add_task((c, At(src), ai.clone(), snap.clone()), icicle, BURST_HITMARK + 120 / count * i);
        }
        sim.consume_energy(c, 51);
        if sim.chars[c].cons >= 6 {
            sim.add_task(c, |sim, &c| sim.add_energy(c, "kaeya-c6", 15.0), 52);
        }
        sim.set_cd_with_delay(c, Action::Burst, 900, 48);
        use Action::*;
        Ok(abil_info(table(78, &[(Attack, 77), (Dash, 62), (Jump, 61), (Swap, 77)]), 61, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 6 } else { 0 }
    }
}
