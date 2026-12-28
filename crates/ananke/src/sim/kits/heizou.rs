//! Shikanoin Heizou (anemo, catalyst): swirls and a held skill gather Declension for one strong blow; the burst makes
//! the elements on the enemies explode. No plunging attacks: gcsim has them only with Xianyun.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, abil_info_offset, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, set, table};
use crate::num::num;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackInfo, Pos, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::tables::shikanoinheizou as t;
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Heizou;

#[derive(Clone, Default)]
struct State {
    /// Declension, up to 4.
    stacks: i32,
    /// Enemies whose element this burst has taken.
    irises: i32,
    /// Explosions of this burst that have already given energy (C4).
    paid: i32,
}

crate::canon_struct!(State { stacks, irises, paid });

const ATTACK_HITMARKS: [&[i32]; 5] = [&[12], &[13], &[21], &[13, 19, 27], &[31]];

fn attack_frames() -> [Frames; 5] {
    let f = |hit, all, attack| set(normal_cancel(hit, all), Action::Attack, attack);
    [f(12, 21, 20), f(13, 21, 17), f(21, 46, 45), f(27, 38, 36), normal_cancel(31, 66)]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 40.0;
    ch.normal_hit_num = 5;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("shikanoinheizou");
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn add_stack(sim: &mut Sim, &c: &usize) {
    let s = st_of(sim, c);
    s.stacks = (s.stacks + 1).min(4);
}

/// The blow with all the Declension gathered by this moment.
fn strike(sim: &mut Sim, &c: &usize) {
    let l = sim.chars[c].talent_skill() as usize;
    let n = st_of(sim, c).stacks;
    let full = n == 4;
    let abil = if full { "Heartstopper Strike (Max Stacks)" } else { "Heartstopper Strike" };
    let mut ai = hit(c, abil, tag::ELEMENTAL_ART, Element::Anemo, t::SKILL[l] + n as f64 * t::DEC_BONUS[l]);
    if full {
        ai.mult += num(t::CONVIC_BONUS[l]);
    }
    ai.durability = 50.0;
    ai.hitlag_factor = 0.01;
    ai.hitlag_halt_frames = if full { 0.12 } else { 0.09 } * 60.0;
    let mut snap = sim.snapshot(c, &mut ai);
    if sim.chars[c].cons >= 6 {
        snap.stats[st::CR] += 0.04 * n as f64;
        snap.stats[st::CD] += if full { 0.32 } else { 0.0 };
    }
    let grow = if full { 1.0 } else { 0.0 };
    let ap = sim.box_on_player(Some(pt(0.0, if n == 0 { -0.4 } else { -0.3 })), 3.0 + grow, 5.0 + grow);
    let landed = cb((c, n), |sim, a, &(c, n)| {
        const ICD: &str = "heizou-particle-icd";
        st_of(sim, c).stacks = 0;
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, ICD) {
            return;
        }
        // once for a blow
        sim.add_status(c, ICD, 12, true);
        if sim.chars[c].ascension >= 4 {
            for i in (0..sim.chars.len()).filter(|&i| i != c) {
                sim.add_mod(i, Mod::stat_const("heizou-a4", 600, Some(st::EM), one_stat(st::EM, 80.0)).hitlag());
            }
        }
        let extra = n == 4 || n >= 2 && sim.roll("heizou-particle", 0.5);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("shikanoinheizou", if extra { 3.0 } else { 2.0 }, Element::Anemo, d);
    });
    sim.queue_attack_with_snap(ai, snap, ap, 2, vec![landed]);
    sim.set_cd(c, Action::Skill, 600);
}

impl Kit for Heizou {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.player.dash_stam_mods.retain(|m| m.0 != "utility-dash");
        sim.player.dash_stam_mods.push(("utility-dash".into(), -1, -0.2));
        if sim.chars[c].ascension >= 1 {
            sim.subscribe(Ev::EnemyDamage, "heizou-a1", c, |sim, a, &c| {
                use tag::*;
                const ICD: &str = "heizou-a1-icd";
                let Args::Damage { atk, .. } = a else { return };
                let swirl = matches!(
                    atk.info.attack_tag,
                    SWIRL_PYRO | SWIRL_HYDRO | SWIRL_ELECTRO | SWIRL_CRYO | DIRECT_STELLAR_SWIRL | REACTION_STELLAR_SWIRL
                );
                if swirl && atk.info.actor == c && sim.player.active == c && !sim.status_active(c, ICD) {
                    sim.add_status(c, ICD, 6, true);
                    add_stack(sim, &c);
                }
            });
        }
        if sim.chars[c].cons >= 1 {
            sim.subscribe(Ev::CharacterSwap, "heizou-c1", c, |sim, a, &c| {
                const ICD: &str = "heizou-c1-icd";
                if matches!(a, Args::Swap { next, .. } if *next == c) && !sim.status_active(c, ICD) {
                    sim.add_mod(c, Mod::stat_const("heizou-c1", 300, Some(st::ATKSPD), one_stat(st::ATKSPD, 0.15)).hitlag());
                    add_stack(sim, &c);
                    sim.add_status(c, ICD, 600, true);
                }
            });
        }
        Ok(())
    }

    fn action_stam(&self, sim: &Sim, c: usize, a: Action, _p: &Params) -> f64 {
        if a == Action::Charge { 25.0 } else { sim.default_action_stam(c, a) }
    }

    fn next_queue_item_is_valid(&self, sim: &Sim, c: usize, _k: usize, a: Action, _p: &Params) -> KResult<()> {
        if a == Action::Charge && sim.chars[c].normal_counter == 0 {
            return Err("need to use attack right before charge".into());
        }
        sim.default_next_queue_item_is_valid(c, a)
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        match fields.first().map(String::as_str) {
            Some("declension") => Ok(Value::Int(sim.kit_state_ref::<State>(c).stacks as i64)),
            _ => Err(format!("invalid character condition: .shikanoinheizou.{}", fields.join("."))),
        }
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let ap = match n {
            2 => sim.circle_on_player(Some(pt(0.0, 1.1)), 2.2),
            4 => sim.circle_on_player(Some(pt(0.0, 1.1)), 2.4),
            _ => sim.box_on_player(Some(pt(0.0, -0.2)), 2.0, 3.0),
        };
        let last = ATTACK_HITMARKS[n].len() - 1;
        for (i, &h) in ATTACK_HITMARKS[n].iter().enumerate() {
            let halt = if i == last { [0.03, 0.03, 0.06, 0.09, 0.12][n] } else { 0.0 };
            let mut ai = melee_hit(c, n, StrikeType::Default, t::ATTACK[n][i][sim.chars[c].talent_attack() as usize], halt);
            ai.element = Element::Anemo;
            ai.can_be_defense_halted = i == last;
            sim.queue_attack(ai, ap.clone(), h, h, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n][last]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Charge Attack", tag::EXTRA, Element::Anemo, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        ai.hitlag_factor = 0.01;
        ai.hitlag_halt_frames = 0.09 * 60.0;
        let ap = sim.box_on_player(Some(pt(0.0, -1.2)), 2.8, 3.6);
        sim.queue_attack(ai, ap, 24, 24, vec![]);
        use Action::*;
        Ok(abil_info(table(46, &[(Attack, 38), (Skill, 38), (Burst, 38), (Dash, 24), (Jump, 24)]), 24, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let hold = match (p.get("hold").copied().unwrap_or(0), 4 - st_of(sim, c).stacks) {
            (0, _) => 0,
            // with all the stacks a held skill is only released later
            (_, 0) => 17,
            (_, n) => {
                for i in 1..=n {
                    sim.add_task(c, add_stack, 45 * i);
                }
                45 * n
            }
        };
        sim.add_task(c, strike, hold + 18);
        use Action::*;
        Ok(abil_info_offset(table(39, &[(Dash, 30), (Jump, 30), (Swap, 30)]), 30, hold, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        const HITMARK: i32 = 34;
        let s = st_of(sim, c);
        (s.irises, s.paid) = (0, 0);
        let l = sim.chars[c].talent_burst() as usize;
        // the elements are looked for before the blow swirls them
        let look = hit(c, "Windmuster Iris (Aura check)", tag::NONE, Element::Physical, 0.0);
        let look = AttackInfo { durability: 0.0, ..look };
        let iris = cb((c, l), |sim, a, &(c, l)| {
            if a.target.kind() != TargetKind::Enemy || st_of(sim, c).irises == 4 {
                return;
            }
            let Some(ele) = [Element::Pyro, Element::Hydro, Element::Electro, Element::Cryo].into_iter().find(|&e| sim.aura_contains(a.target, e)) else { return };
            st_of(sim, c).irises += 1;
            let ai = hit(c, "Windmuster Iris", tag::ELEMENTAL_BURST, ele, t::BURST_IRIS[l]);
            let ap = sim.combat.circle_on_target(Pos::Target(a.target), None, 2.5);
            sim.queue_attack(ai, ap, 0, 40, vec![]);
            if sim.chars[c].cons >= 4 {
                let pay = |sim: &mut Sim, &c: &usize| {
                    let s = st_of(sim, c);
                    s.paid += 1;
                    let e = if s.paid == 1 { 9.0 } else { 1.5 };
                    sim.add_energy(c, "heizou c4", e);
                };
                sim.add_task(c, pay, 40);
            }
        });
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 6.0);
        let mut only_enemies = ap.clone();
        only_enemies.skip[TargetKind::Gadget as usize] = true;
        sim.queue_attack(look, only_enemies, HITMARK, HITMARK, vec![iris]);
        let ai = hit(c, "Fudou Style Vacuum Slugger", tag::ELEMENTAL_BURST, Element::Anemo, t::BURST[l]);
        sim.queue_attack(ai, ap, HITMARK, HITMARK, vec![]);
        sim.set_cd(c, Action::Burst, 720);
        sim.consume_energy(c, 3);
        use Action::*;
        Ok(abil_info(table(72, &[(Attack, 71), (Skill, 71), (Jump, 70), (Swap, 69)]), 69, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 10 } else { 0 }
    }
}
