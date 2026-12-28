//! What the Travelers of every element have in common: rewards for the story and the sword. Lumine only: the element
//! matters for a squad, and which of the twins it is does not.

use std::collections::BTreeMap;

use super::{abil_info, attack_info, hit, melee_hit, normal_cancel, pt, set, table};
use crate::num::num;
use crate::sim::Sim;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::combat::{AttackInfo, AttackPattern};
use crate::sim::mods::Mod;
use crate::sim::tables::icd;
use crate::sim::types::{Action, AnimState, Element, StrikeType, st, tag, zero_stats};

const ATTACK_HITMARKS: [i32; 5] = [16, 10, 19, 23, 14];
const CHARGE_HITMARKS: [i32; 2] = [14, 25];

fn attack_frames() -> [Frames; 5] {
    let f = |hit, all, a| set(normal_cancel(hit, all), Action::Attack, a);
    [f(16, 32, 24), f(10, 23, 21), f(19, 39, 27), f(23, 45, 38), normal_cancel(14, 64)]
}

/// The rewards for story quests, all of them by default.
pub fn story(sim: &mut Sim, c: usize, p: &BTreeMap<String, i64>) {
    let done = |key: &str| p.get(key).copied().unwrap_or(1) == 1;
    let mut m = zero_stats();
    if done("base_atk_buff") {
        m[st::BASE_ATK] += 3.0;
    }
    if done("skirk_story_buff") {
        m[st::BASE_ATK] += 7.0;
        m[st::EM] += 15.0;
        m[st::BASE_HP] += 50.0;
    }
    if done("true_moon_story_buff") {
        m[st::EM] += 60.0;
        m[st::CR] = num(0.1);
        for s in [st::CD, st::ER, st::HPP, st::ATKP, st::DEFP] {
            m[s] = num(0.2);
        }
    }
    sim.add_mod(c, Mod::stat_const("traveler-story-quest-buffs", -1, None, m));
}

/// A normal attack with this multiplier by the count and the level; `change` makes it elemental.
pub fn attack(sim: &mut Sim, c: usize, mult: &[&[f64]], change: impl Fn(&mut AttackInfo)) -> ActionInfo {
    let n = sim.chars[c].normal_counter as usize;
    let mut ai = melee_hit(c, n, StrikeType::Slash, mult[n][sim.chars[c].talent_attack() as usize], [0.03, 0.03, 0.06, 0.06, 0.1][n]);
    change(&mut ai);
    let off = Some(pt(0.0, [1.0, 0.0, 0.7, 0.7, 1.0][n]));
    let ap: AttackPattern = if n == 1 { sim.box_on_player(off, 1.4, 2.2) } else { sim.circle_on_player(off, [1.6, 1.4, 1.5, 1.5, 1.6][n]) };
    let h = ATTACK_HITMARKS[n];
    sim.queue_attack(ai, ap, h, h, vec![]);
    let f = attack_frames();
    let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
    sim.chars[c].advance_normal_index();
    r
}

pub fn charge(sim: &mut Sim, c: usize, mult: &[&[f64]], change: impl Fn(&mut AttackInfo)) -> ActionInfo {
    for (i, h) in CHARGE_HITMARKS.into_iter().enumerate() {
        let mut ai = hit(c, format!("Charge {i}"), tag::EXTRA, Element::Physical, mult[i][sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        ai.strike_type = StrikeType::Slash;
        change(&mut ai);
        let ap = sim.circle_on_player(None, 2.2);
        sim.queue_attack(ai, ap, h, h, vec![]);
    }
    use Action::*;
    abil_info(table(58, &[(Skill, 34), (Burst, 35), (Dash, 25), (Jump, 25), (Swap, 25)]), 25, AnimState::ChargeAttack)
}
