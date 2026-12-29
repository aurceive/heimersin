//! Plunging attacks after the high jump that Xianyun gives to everyone. In gcsim the characters differ only by numbers
//! (tables/falls.rs); what a character does differently is in `Kit::fall`.

use super::{abil_info, hit, pt, table};
use crate::sim::Sim;
use crate::sim::action::ActionInfo;
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, CbFn};
use crate::sim::player::Airborne;
use crate::sim::tables::falls::FALLS;
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, tag};

/// One hit: a circle around the character, `up` metres ahead.
#[derive(Clone, Copy)]
pub struct Blow {
    pub abil: &'static str,
    pub element: Element,
    pub strike: StrikeType,
    pub poise: f64,
    pub up: f64,
    pub radius: f64,
    pub mult: &'static [f64],
}

/// The landing: when it hits, how long it lasts and when the next action can begin.
#[derive(Clone, Copy)]
pub struct Drop {
    pub blow: Blow,
    pub at: i32,
    pub end: i32,
    pub next: i32,
    pub frames: &'static [(Action, i32)],
}

#[derive(Clone, Copy)]
pub struct Fall {
    /// No infusion changes the element.
    pub own_element: bool,
    pub defence: bool,
    /// The hit on the way down, `collision=1`.
    pub touch: Blow,
    pub touch_at: i32,
    pub low: Drop,
    pub high: Drop,
}

pub fn of(key: &str) -> Option<Fall> {
    FALLS.iter().find(|f| f.0 == key).map(|f| f.1)
}

/// The plunge of a character who is in the air after the jump of Xianyun; anyone else is told why it is impossible.
pub fn plunge<K: Kit + ?Sized>(kit: &K, sim: &mut Sim, c: usize, p: &Params, high: bool) -> KResult<ActionInfo> {
    let key = &sim.chars[c].key;
    if of(key).is_none() && key != "varesa" && key != "xiao" {
        return Err(format!("{key}: action {} not implemented", name(high)));
    }
    if sim.player.airborne != Airborne::Xianyun {
        return Err(format!("{} can only be used while airborne", name(high)));
    }
    kit.fall(sim, c, p, high)
}

pub fn name(high: bool) -> &'static str {
    if high { "high_plunge" } else { "low_plunge" }
}

/// The plunge of a character without anything of their own.
pub fn plain(sim: &mut Sim, c: usize, p: &Params, high: bool) -> KResult<ActionInfo> {
    with(sim, c, p, high, |_, _| None)
}

/// The usual numbers of the character; `each` changes a hit and gives what to do when it lands.
pub fn with(sim: &mut Sim, c: usize, p: &Params, high: bool, each: impl Fn(&mut Sim, &mut AttackInfo) -> Option<CbFn>) -> KResult<ActionInfo> {
    let Some(fall) = of(&sim.chars[c].key) else {
        return Err(format!("{}: action {} not implemented", sim.chars[c].key, name(high)));
    };
    let level = sim.chars[c].talent_attack() as usize;
    Ok(land(sim, c, p, high, &fall, level, |sim, ai| vec![each(sim, ai)]))
}

/// `level` is of the talent that the multipliers grow with. The hit on the way down has no durability.
pub fn land(sim: &mut Sim, c: usize, p: &Params, high: bool, fall: &Fall, level: usize, each: impl Fn(&mut Sim, &mut AttackInfo) -> Vec<Option<CbFn>>) -> ActionInfo {
    let drop = if high { &fall.high } else { &fall.low };
    let blow = |sim: &mut Sim, b: &Blow, at: i32, durability: f64| {
        let mut ai = hit(c, b.abil, tag::PLUNGE, b.element, b.mult[level]);
        ai.strike_type = b.strike;
        ai.poise_dmg = b.poise;
        ai.durability = durability;
        ai.ignore_infusion = fall.own_element;
        ai.use_def = fall.defence;
        let cbs = each(sim, &mut ai);
        let ap = sim.circle_on_player(Some(pt(0.0, b.up)), b.radius);
        sim.queue_attack(ai, ap, at, at, cbs);
    };
    if p.get("collision").is_some_and(|&x| x > 0) {
        blow(sim, &fall.touch, fall.touch_at, 0.0);
    }
    blow(sim, &drop.blow, drop.at, 25.0);
    abil_info(table(drop.end, drop.frames), drop.next, AnimState::PlungeAttack)
}
