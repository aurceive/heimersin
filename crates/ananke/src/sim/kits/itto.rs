//! Arataki Itto (geo, claymore): attacks and the bull Ushi bring stacks of Superlative Superstrength, and his charged
//! attacks spend them in a row of slashes. In the burst he hits with geo, and his attack grows with his defence.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, atk_spd_adjust, attack_info, falls, hit, melee_hit, normal_cancel, one_stat, pt, set, table};
use crate::num::Real;
use crate::sim::action::{ActionInfo, Frames, removed_fn};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, Snapshot, cb};
use crate::sim::data::At;
use crate::sim::character::Value;
use crate::sim::event::{Args, Ev};
use crate::sim::geo::{Construct, ConstructTyp};
use crate::sim::geom::Point;
use crate::sim::mods::{Kind, Mod, stat_fn};
use crate::sim::tables::{icd, itto as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Itto;

/// What his charged attack is now.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
enum Slash {
    #[default]
    None,
    /// Without stacks.
    Saichi,
    Left,
    Right,
    /// The last stack.
    Final,
}

use Slash::{Final, Left, Right, Saichi};

#[derive(Clone, Default)]
struct State {
    slash: Slash,
    /// The place in the series of attacks that a dash and the skill keep.
    series: i64,
    /// A1: slashes in a row.
    fast: i32,
    spent: i32,
    /// C6: the next slash costs nothing. Decided at the slash before it.
    free: Option<bool>,
    /// C4 waits for the end of the burst.
    c4: bool,
    cast: i32,
}

crate::canon_enum!(Slash);
crate::canon_struct!(State { slash, series, fast, spent, free, c4 } time { cast });

const STACKS: &str = "strStack";
const BURST_KEY: &str = "itto-q";
const BURST_SPEED_KEY: &str = "itto-q-atkspd";
const BURST_LEN: i32 = 795;
const ATTACK_HITMARKS: [i32; 4] = [23, 25, 16, 48];

/// The next charged attack comes sooner with a stack.
fn attack_frames(stacks: bool) -> [Frames; 4] {
    use Action::*;
    let all = |own: [(i32, i32, Action, i32); 4]| own.map(|(h, n, a, m)| set(normal_cancel(h, n), a, m));
    if stacks {
        all([(23, 33, Charge, 23), (25, 36, Charge, 27), (16, 43, Charge, 21), (48, 83, Charge, 52)])
    } else {
        all([(23, 41, Attack, 33), (25, 51, Attack, 36), (16, 57, Attack, 43), (48, 83, Attack, 83)])
    }
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 70.0;
    ch.normal_hit_num = 4;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("aratakiitto");
    ch.state = Box::new(State { cast: -1, ..State::default() });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn raging(sim: &Sim, c: usize) -> bool {
    sim.status_active(c, BURST_KEY)
}

fn stacks(sim: &Sim, c: usize) -> i64 {
    sim.chars[c].tag(STACKS)
}

fn add_stacks(sim: &mut Sim, c: usize, n: i64) {
    let old = stacks(sim, c);
    let now = (old + n).clamp(0, 5);
    if now < old {
        st_of(sim, c).spent += 1;
    }
    sim.chars[c].set_tag(STACKS, now);
}

fn later(sim: &mut Sim, c: usize, delay: i32) {
    sim.add_task(c, |sim, &c| add_stacks(sim, c, 1), delay);
}

/// Ushi goes away and leaves a stack.
pub fn ushi_left(sim: &mut Sim) {
    for c in 0..sim.chars.len() {
        if sim.chars[c].key == "aratakiitto" {
            add_stacks(sim, c, 1);
        }
    }
}

// --- the slashes ---

fn next_slash(sim: &Sim, c: usize) -> Slash {
    let s = sim.kit_state_ref::<State>(c);
    match (stacks(sim, c), s.slash) {
        (1, _) if s.free != Some(true) => Final,
        (_, Left) => Right,
        (_, Right) => Left,
        (0, _) => Saichi,
        _ => Left,
    }
}

/// Frames that the slash saves after what he did before.
fn windup(sim: &Sim, c: usize, before: Slash, now: Slash) -> i32 {
    match (sim.current_state(), now, before) {
        (AnimState::NormalAttack, Saichi, _) => match sim.chars[c].normal_counter {
            1 => 14,
            2 | 3 => 21,
            _ => 0,
        },
        (AnimState::NormalAttack, Left | Final, _) => 10,
        (AnimState::ChargeAttack, Saichi, Final) => 14,
        (AnimState::ChargeAttack, Left | Final, Saichi | Final) => 17,
        (AnimState::ChargeAttack, Left, Right) => 28,
        (AnimState::ChargeAttack, Final, Left | Right) => 25,
        (AnimState::Skill, Saichi, _) => 14,
        (AnimState::Skill, Left | Final, _) => 17,
        _ => 0,
    }
}

fn slash_frames(s: Slash) -> (i32, Frames) {
    use Action::*;
    match s {
        Left => (51, table(104, &[(Charge, 57), (Skill, 51), (Burst, 51), (Dash, 51), (Jump, 51), (Swap, 51)])),
        Right => (24, table(77, &[(Charge, 29), (Skill, 24), (Burst, 24), (Dash, 24), (Jump, 24), (Swap, 24)])),
        Final => (71, table(109, &[(Skill, 76), (Burst, 76), (Dash, 71), (Jump, 71), (Swap, 76)])),
        _ => (89, table(131, &[(Dash, 89), (Jump, 89), (Swap, 130)])),
    }
}

fn stop_slashes(s: &mut State) {
    s.slash = Slash::None;
    s.fast = 0;
    s.spent = 0;
}

/// C4: when the burst is over, the party is stronger for ten seconds.
fn c4(sim: &mut Sim, c: usize) {
    if !std::mem::take(&mut st_of(sim, c).c4) {
        return;
    }
    let mut m = one_stat(st::ATKP, 0.2);
    m[st::DEFP] = 0.2.into();
    for i in 0..sim.chars.len() {
        sim.add_mod(i, Mod::stat_const("itto-c4", 600, None, m.clone()).hitlag());
    }
}

impl Kit for Itto {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension >= 1 {
            let m = Mod::stat("itto-a1", -1, Some(st::ATKSPD), c, |sim, &c| {
                let n = sim.kit_state_ref::<State>(c).fast;
                (n > 0 && sim.current_state() == AnimState::ChargeAttack).then(|| one_stat(st::ATKSPD, 0.1 * f64::from(n)))
            });
            sim.add_mod(c, m);
        }
        sim.subscribe(Ev::CharacterSwap, "itto-exit", c, |sim, a, &c| {
            if matches!(a, Args::Swap { prev, .. } if *prev == c) && raging(sim, c) {
                sim.delete_mod(c, BURST_KEY);
                sim.delete_mod(c, BURST_SPEED_KEY);
                c4(sim, c);
            }
        });
        sim.subscribe(Ev::ActionExec, "itto-ca-counter-reset", c, |sim, a, &c| {
            if !matches!(a, Args::Action { action: Action::Charge, .. }) {
                stop_slashes(st_of(sim, c));
            }
        });
        if sim.chars[c].cons >= 6 {
            sim.add_mod(c, Mod::attack("itto-c6", -1, (), |_, atk, _, _| (atk.info.attack_tag == tag::EXTRA).then(|| one_stat(st::CD, 0.7))));
        }
        Ok(())
    }

    /// Nothing overrides the geo of his burst.
    fn snapshot(&self, sim: &mut Sim, c: usize, ai: &mut AttackInfo) -> Snapshot {
        let s = sim.default_snapshot(c, ai);
        if matches!(ai.attack_tag, tag::NORMAL | tag::EXTRA | tag::PLUNGE) && raging(sim, c) {
            ai.element = Element::Geo;
        }
        s
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        // a dash and the skill do not break the series
        if matches!(sim.current_state(), AnimState::Dash | AnimState::Skill) {
            sim.chars[c].normal_counter = sim.kit_state_ref::<State>(c).series;
        }
        let n = sim.chars[c].normal_counter as usize;
        let mut ai = melee_hit(c, n, StrikeType::Blunt, t::ATTACK[n][sim.chars[c].talent_attack() as usize], [0.08, 0.08, 0.1, 0.1][n]);
        ai.poise_dmg = [82.9, 77.9, 98.3, 124.5][n];
        let big = raging(sim, c);
        let ap = match (n, big) {
            (3, false) => sim.combat.box_on_target(PLAYER, Some(pt(0.0, -1.5)), 3.2, 6.0),
            (3, true) => sim.combat.box_on_target(PLAYER, Some(pt(0.0, -1.7)), 3.8, 8.0),
            (2, false) => sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.85)), 2.5),
            _ => sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.8)), if big { 3.5 } else { 2.5 }),
        };
        sim.queue_attack(ai, ap, ATTACK_HITMARKS[n], ATTACK_HITMARKS[n], vec![]);
        // the stacks come at once: how soon he can slash depends on them
        let gain = match n {
            1 => 1,
            3 => 2,
            _ => i64::from(big),
        };
        add_stacks(sim, c, gain);
        let f = attack_frames(stacks(sim, c) > 0);
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n]);
        sim.chars[c].advance_normal_index();
        st_of(sim, c).series = sim.chars[c].normal_counter;
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let c6 = sim.chars[c].cons >= 6;
        if c6 && st_of(sim, c).free.is_none() {
            let free = sim.roll("itto-c6", 0.5);
            st_of(sim, c).free = Some(free);
        }
        let before = st_of(sim, c).slash;
        let now = next_slash(sim, c);
        let first = matches!(before, Slash::None | Saichi | Final);
        let s = st_of(sim, c);
        s.slash = now;
        if first {
            s.fast = 0;
            s.spent = 0;
        }
        let spent = s.spent;
        let windup = windup(sim, c, before, now);
        let l = sim.chars[c].talent_attack() as usize;
        let (abil, mult, poise, halt) = match (now, spent) {
            (Left | Right, 0) => ("Arataki Kesagiri Combo Slash", t::AK_COMBO[l], 143.4, 0.07),
            (Left | Right, 1) => ("Arataki Kesagiri Combo Slash", t::AK_COMBO[l], 81.7, 0.05),
            (Left | Right, _) => ("Arataki Kesagiri Combo Slash", t::AK_COMBO[l], 81.7, 0.03),
            (Final, _) => ("Arataki Kesagiri Final Slash", t::AK_FINAL[l], 143.4, 0.1),
            _ => ("Saichimonji Slash", t::SAICHI_SLASH[l], 120.0, 0.1),
        };
        let mut ai = hit(c, abil, tag::EXTRA, Element::Physical, mult);
        ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = poise;
        ai.hitlag_halt_frames = halt * 60.0;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        if now != Saichi && sim.chars[c].ascension >= 4 {
            ai.flat_dmg = sim.char_total_def(c, false) * 0.35;
        }
        let ap = match (now, raging(sim, c)) {
            (Left | Right, false) => sim.combat.box_on_target(PLAYER, Some(pt(0.0, -2.0)), 3.8, 5.5),
            (Left | Right, true) => sim.combat.box_on_target(PLAYER, Some(pt(0.0, -2.5)), 5.0, 7.0),
            (Final, false) => sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.6)), 3.5),
            (Final, true) => sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.8)), 4.3),
            (_, big) => sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.0)), if big { 4.0 } else { 3.0 }),
        };
        let (hitmark, f) = slash_frames(now);
        sim.queue_attack(ai, ap, 0, hitmark - windup, vec![]);
        if st_of(sim, c).free != Some(true) {
            add_stacks(sim, c, -1);
        }
        if sim.chars[c].ascension >= 1 {
            let s = st_of(sim, c);
            match now {
                Left | Right => s.fast = (s.fast + 1).min(3),
                Saichi => s.fast = 0,
                _ => {}
            }
        }
        if c6 {
            let free = sim.roll("itto-c6", 0.5);
            st_of(sim, c).free = Some(free);
        }
        let spd = sim.char_stat(c, st::ATKSPD).pin();
        let mut r = ActionInfo::new(
            (c, f, spd, windup),
            |sim, a, &(c, f, spd, windup)| {
                let mut n = f[a as usize];
                if a == Action::Charge && next_slash(sim, c) == Final {
                    // the last slash comes three frames later than another one would
                    match sim.kit_state_ref::<State>(c).slash {
                        Left => n = 60,
                        Right => n = 32,
                        _ => {}
                    }
                }
                atk_spd_adjust(n - windup, spd)
            },
            f[Action::Invalid as usize] - windup,
            hitmark - windup,
            AnimState::ChargeAttack,
        );
        r.on_removed = Some(removed_fn(c, |sim, next, &c| {
            if next != AnimState::ChargeAttack {
                stop_slashes(st_of(sim, c));
            }
        }));
        r.segmented = !first;
        Ok(r)
    }

    /// In the burst the blow is wider.
    fn fall(&self, sim: &mut Sim, c: usize, p: &Params, high: bool) -> KResult<ActionInfo> {
        let mut fall = falls::of("aratakiitto").unwrap();
        if sim.status_active(c, BURST_KEY) {
            (fall.low.blow.poise, fall.low.blow.radius) = (150.0, 4.0);
            (fall.high.blow.poise, fall.high.blow.radius) = (200.0, 6.0);
        }
        let level = sim.chars[c].talent_attack() as usize;
        Ok(falls::land(sim, c, p, high, &fall, level, |_, _| vec![]))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        const RELEASE: i32 = 14;
        forget_series(sim, c);
        let get = |k, d| p.get(k).copied().unwrap_or(d) as i32;
        let hitmark = RELEASE + get("travel", 4);
        let mut ai = hit(c, "Masatsu Zetsugi: Akaushi Burst!", tag::ELEMENTAL_ART, Element::Geo, t::SKILL[sim.chars[c].talent_skill() as usize]);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 250.0;
        ai.hitlag_halt_frames = 0.02 * 60.0;
        ai.hitlag_factor = 0.01;
        ai.is_deployable = true;
        let d = (c, At(sim.f), get("ushihit", 0).clamp(0, 3), sim.combat.pos_of(sim.primary()), sim.combat.player.direction);
        let ushi = cb(d, |sim, _, &(c, At(from), hits, pos, dir): &(usize, At, i32, Point, Point)| {
            if std::mem::replace(&mut sim.ext::<Bull>(c).thrown, from) == from {
                return;
            }
            let f = sim.f;
            sim.add_construct(Construct { typ: ConstructTyp::Itto, src: f, expires: f + 360, pos, dir }, true);
            // enemies that hit Ushi bring stacks, one in two seconds
            let mut least = 0;
            for i in 0..hits {
                let end = (6 - 2 * (hits - 1 - i)) * 60;
                let at = least + sim.roll_intn((end - least) as usize) as i32;
                later(sim, c, at);
                least = at + 120;
            }
        });
        let particles = cb(c, |sim, a, &c| {
            const ICD: &str = "itto-particle-icd";
            if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, ICD) {
                sim.add_status(c, ICD, 12, true);
                let n = if sim.roll("itto-particle", 0.5) { 4.0 } else { 3.0 };
                let d = sim.chars[c].particle_delay;
                sim.queue_particle("aratakiitto", n, Element::Geo, d);
            }
        });
        // Ushi always hits somebody
        later(sim, c, hitmark);
        let ap = sim.combat.circle_on_target(sim.primary(), None, 3.5);
        sim.queue_attack(ai, ap, RELEASE, hitmark, vec![ushi, particles]);
        sim.set_cd_with_delay(c, Skill, 600, RELEASE);
        Ok(abil_info(table(42, &[(Charge, 28), (Skill, 28), (Dash, 28), (Jump, 28), (Swap, 41)]), 28, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        // the burst right after the first attack: its stack comes before the defence is counted
        if p.get("prestack").is_some_and(|&x| x != 0) && sim.current_state() == AnimState::NormalAttack && sim.chars[c].normal_counter == 1 {
            add_stacks(sim, c, 1);
        }
        let atk = sim.char_total_def(c, true) * t::DEFCONV[sim.chars[c].talent_burst() as usize];
        let kind = Kind::Stat { stat: Some(st::ATK), extra: true, amount: stat_fn(one_stat(st::ATK, atk), |_, m| Some(m.clone())) };
        sim.add_mod(c, Mod::new(BURST_KEY, BURST_LEN, kind).hitlag());
        let speed = |sim: &Sim, _: &()| (sim.current_state() == AnimState::NormalAttack).then(|| one_stat(st::ATKSPD, 0.1));
        sim.add_mod(c, Mod::stat(BURST_SPEED_KEY, BURST_LEN, Some(st::ATKSPD), (), speed).hitlag());
        let cons = sim.chars[c].cons;
        if cons >= 1 {
            let c1 = |sim: &mut Sim, &c: &usize| {
                add_stacks(sim, c, 2);
                for i in [60, 90, 120] {
                    sim.queue_char_task(c, c, |sim, &c| add_stacks(sim, c, 1), i);
                }
            };
            sim.add_task(c, c1, 75);
        }
        if cons >= 2 {
            let c2 = |sim: &mut Sim, &c: &usize| {
                let n = sim.chars.iter().filter(|x| x.element == Element::Geo).count().min(3) as i32;
                sim.add_energy(c, "itto-c2", 6.0 * f64::from(n));
                sim.reduce_action_cooldown(c, Burst, 90 * n);
            };
            sim.add_task(c, c2, 9);
        }
        let now = sim.f;
        st_of(sim, c).cast = now;
        if cons >= 4 {
            st_of(sim, c).c4 = true;
            let end = |sim: &mut Sim, &(c, At(cast)): &(usize, At)| {
                if st_of(sim, c).cast == cast {
                    c4(sim, c);
                }
            };
            sim.queue_char_task(c, (c, At(now)), end, BURST_LEN);
        }
        sim.set_cd(c, Burst, 1080);
        sim.consume_energy(c, 1);
        Ok(abil_info(table(91, &[(Dash, 84), (Jump, 85), (Swap, 90)]), 84, AnimState::Burst))
    }

    fn dash(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        forget_series(sim, c);
        Ok(sim.default_dash(c, p))
    }

    fn action_stam(&self, sim: &Sim, c: usize, a: Action, _p: &Params) -> f64 {
        match a {
            Action::Charge if stacks(sim, c) > 0 => 0.0,
            Action::Charge => 20.0,
            _ => sim.default_action_stam(c, a),
        }
    }

    fn next_queue_item_is_valid(&self, sim: &Sim, c: usize, _k: usize, a: Action, _p: &Params) -> KResult<()> {
        if a == Action::Charge {
            let after_attack = sim.player.last_action.typ == Action::Attack;
            if after_attack && sim.chars[sim.player.active].normal_counter == 0 && stacks(sim, c) == 0 {
                return Err("need to use attack right before charge".into());
            }
            if sim.kit_state_ref::<State>(c).slash == Saichi && next_slash(sim, c) == Saichi {
                return Err("Saichi Slash into Saichi Slash is invalid".into());
            }
        }
        sim.default_next_queue_item_is_valid(c, a)
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        let s = sim.kit_state_ref::<State>(c);
        let number = |s: Slash| Value::Int(s as i64 - 1);
        match fields.iter().map(String::as_str).collect::<Vec<_>>()[..] {
            ["will-c6-proc"] => Ok(Value::Int(i64::from(s.free == Some(true)))),
            ["slash-type", "idle"] => Ok(number(Slash::None)),
            ["slash-type", "saichi"] => Ok(number(Saichi)),
            ["slash-type", "left"] => Ok(number(Left)),
            ["slash-type", "right"] => Ok(number(Right)),
            ["slash-type", "final"] => Ok(number(Final)),
            ["slash", "current"] => Ok(number(s.slash)),
            ["slash", "next"] => Ok(number(next_slash(sim, c))),
            _ => Err(format!("invalid character condition: .aratakiitto.{}", fields.join("."))),
        }
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 27 } else { 0 }
    }
}

/// Only an attack or the skill right before this action lets the series go on.
fn forget_series(sim: &mut Sim, c: usize) {
    if !matches!(sim.player.last_action.typ, Action::Attack | Action::Skill) {
        st_of(sim, c).series = 0;
    }
}

/// The throw whose Ushi already stands.
#[derive(Clone)]
struct Bull {
    thrown: i32,
}

impl Default for Bull {
    fn default() -> Self {
        Bull { thrown: -1 }
    }
}

crate::canon_struct!(Bull {} time { thrown });
