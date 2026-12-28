//! Xiao (anemo, spear): in his burst all his attacks are anemo and stronger, he jumps high and plunges, and pays with HP.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, falls, hit, melee_hit, normal_cancel, one_stat, pt, queue_own_hit, set, table};
use super::falls::{Blow, Drop, Fall};
use crate::num::num;
use crate::sim::action::{ActionInfo, Frames, removed_fn};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackInfo, CbFn, Snapshot, cb};
use crate::sim::data::At;
use crate::sim::event::Ev;
use crate::sim::mods::Mod;
use crate::sim::player::{Airborne, XIANYUN_JUMP_KEY};
use crate::sim::tables::{icd, xiao as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Xiao;

#[derive(Clone, Default)]
struct State {
    /// The high jump of the burst.
    high: bool,
    a4: i32,
    /// C6: enemies hit by this plunge.
    struck: i32,
    /// The frame of the last skill that gave particles.
    paid: i32,
}

crate::canon_struct!(State { high, a4, struck } time { paid });

const BURST_KEY: &str = "xiaoburst";
const A1_KEY: &str = "xiao-a1";
const A4_KEY: &str = "xiao-a4";
const C6_KEY: &str = "xiao-c6";
const BURST_START: i32 = 57;
const BURST_DUR: i32 = 900 + BURST_START;

const ATTACK_HITMARKS: [&[i32]; 6] = [&[4, 17], &[15], &[15], &[14, 31], &[16], &[39]];

fn attack_frames() -> [Frames; 6] {
    let f = |hit, all, attack| set(normal_cancel(hit, all), Action::Attack, attack);
    [f(17, 26, 25), f(15, 27, 22), f(15, 38, 26), f(31, 42, 39), f(16, 30, 24), normal_cancel(39, 79)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 70.0;
    ch.normal_hit_num = 6;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.body = super::body("xiao");
    ch.state = Box::new(State { paid: -1, ..State::default() });
    let charges = if ch.cons >= 1 { 3 } else { 2 };
    sim.set_num_charges(c, Action::Skill, charges);
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    let src = a.atk.source_frame;
    if a.target.kind() == TargetKind::Enemy && std::mem::replace(&mut st_of(sim, c).paid, src) != src {
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("xiao", 3.0, Element::Anemo, d);
    }
}

/// A4: every skill strengthens the next ones.
fn a4(sim: &mut Sim, &c: &usize) {
    let going = sim.status_active(c, A4_KEY);
    let s = st_of(sim, c);
    s.a4 = if going { (s.a4 + 1).min(3) } else { 1 };
    let m = Mod::attack(A4_KEY, 420, c, |sim, a, _, &c| {
        (a.info.attack_tag == tag::ELEMENTAL_ART).then(|| one_stat(st::DMGP, sim.kit_state_ref::<State>(c).a4 as f64 * 0.15))
    });
    sim.add_mod(c, m.hitlag());
}

/// C6: a plunge that hits two enemies in the burst lets him use the skill freely for a while.
fn c6(sim: &mut Sim, c: usize) -> Option<CbFn> {
    if sim.chars[c].cons < 6 {
        return None;
    }
    st_of(sim, c).struck = 0;
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || !sim.status_active(c, BURST_KEY) || sim.status_active(c, C6_KEY) {
            return;
        }
        let s = st_of(sim, c);
        s.struck += 1;
        if s.struck == 2 {
            s.struck = 0;
            sim.reset_action_cooldown(c, Action::Skill);
            sim.add_status(c, C6_KEY, 72, true);
        }
    })
}

/// The high jump of his burst, of Xianyun, or of both; the numbers of the first two are measured apart.
fn plunge(sim: &mut Sim, c: usize, p: &Params, high: bool) -> KResult<ActionInfo> {
    use Action::*;
    let lent = std::mem::replace(&mut sim.player.airborne, Airborne::Grounded) == Airborne::Xianyun;
    if sim.current_state() != AnimState::Jump {
        return Err("only plunge after using jump".into());
    }
    let own = std::mem::take(&mut st_of(sim, c).high);
    if !own && !lent {
        return Err(format!("{} can only be used while airborne", falls::name(high)));
    }
    let blow = |abil, strike, poise, radius, mult| Blow { abil, element: Element::Physical, strike, poise, up: 0.0, radius, mult };
    let (low, tall) = if own { ((150.0, 4.0), (225.0, 6.0)) } else { ((100.0, 3.0), (150.0, 5.0)) };
    let low = blow("Low Plunge", StrikeType::Blunt, low.0, low.1, t::LOW_PLUNGE);
    let tall = blow("High Plunge", StrikeType::Blunt, tall.0, tall.1, t::HIGH_PLUNGE);
    let (touch_at, low, high_drop) = match (own, lent) {
        (true, true) => (
            40,
            Drop { blow: low, at: 46, end: 73, next: 58, frames: &[(Attack, 59), (Skill, 58), (Burst, 58), (Dash, 59), (Jump, 60), (Swap, 62)] },
            Drop { blow: tall, at: 47, end: 75, next: 61, frames: &[(Attack, 61), (Skill, 62), (Burst, 62), (Dash, 62), (Jump, 62), (Swap, 64)] },
        ),
        (false, _) => (
            39,
            Drop { blow: low, at: 45, end: 73, next: 58, frames: &[(Attack, 59), (Skill, 58), (Burst, 58), (Dash, 58), (Jump, 58), (Swap, 62)] },
            Drop { blow: tall, at: 46, end: 75, next: 60, frames: &[(Attack, 60), (Skill, 60), (Burst, 61), (Dash, 62), (Jump, 60), (Swap, 63)] },
        ),
        // gcsim lands both at the same frame
        (true, false) => (
            38,
            Drop { blow: low, at: 46, end: 62, next: 59, frames: &[(Attack, 60), (Skill, 59), (Dash, 60), (Jump, 61)] },
            Drop { blow: tall, at: 46, end: 66, next: 61, frames: &[(Attack, 61), (Jump, 65), (Swap, 64)] },
        ),
    };
    let fall = Fall { own_element: false, defence: false, touch: blow("Plunge Collision", StrikeType::Slash, 0.0, 1.0, t::PLUNGE), touch_at, low, high: high_drop };
    let level = sim.chars[c].talent_attack() as usize;
    Ok(falls::land(sim, c, p, high, &fall, level, |sim, ai| vec![if ai.durability > 0.0 { c6(sim, c) } else { None }]))
}

impl Kit for Xiao {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::CharacterSwap, "xiao-exit", c, |sim, _, &c| {
            sim.delete_mod(c, BURST_KEY);
            sim.delete_mod(c, A1_KEY);
        });
        if sim.chars[c].cons >= 2 {
            sim.add_mod(c, Mod::stat("xiao-c2", -1, Some(st::ER), c, |sim, &c| (sim.player.active != c).then(|| one_stat(st::ER, 0.25))));
        }
        if sim.chars[c].cons >= 4 {
            sim.add_mod(c, Mod::stat("xiao-c4", -1, Some(st::DEFP), c, |sim, &c| (sim.chars[c].hp_ratio <= 0.5).then(|| one_stat(st::DEFP, 1.0))));
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let more = if sim.status_active(c, BURST_KEY) { 0.2 } else { 0.0 };
        for (i, &h) in ATTACK_HITMARKS[n].iter().enumerate() {
            let fan = |sim: &Sim, x, y, r, angle| sim.combat.circle_on_target_fan(PLAYER, Some(pt(x, y)), r + more, angle);
            let (ap, halt) = match (n, i) {
                (0, 0) => (fan(sim, 0.0, -0.1, 1.8, 150.0), 0.0),
                (0, _) => (sim.box_on_player(Some(pt(0.0, 0.0)), 1.4 + more, if more > 0.0 { 3.0 } else { 2.7 }), 0.01),
                (1, _) => (fan(sim, 0.0, 1.0, 1.6, 300.0), 0.01),
                (2, _) => (fan(sim, 0.0, 1.1, 1.6, 300.0), 0.01),
                (3, 0) => (fan(sim, -0.1, 0.9, 1.6, 320.0), 0.02),
                (3, _) => (fan(sim, 0.0, 0.8, 1.8, 320.0), 0.02),
                (4, _) => (sim.box_on_player(Some(pt(0.0, 0.0)), 1.5 + more, 3.0 + more), 0.02),
                _ => (sim.circle_on_player(Some(pt(0.0, 1.1)), if more > 0.0 { 2.4 } else { 2.0 }), 0.04),
            };
            let strike = if matches!((n, i), (0, 1) | (4, _)) { StrikeType::Spear } else { StrikeType::Slash };
            let mut ai = melee_hit(c, n, strike, t::ATTACK[n][i][sim.chars[c].talent_attack() as usize], halt);
            ai.can_be_defense_halted = !matches!((n, i), (0 | 3, 0));
            queue_own_hit(sim, c, ai, ap, h, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n][ATTACK_HITMARKS[n].len() - 1]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        const HITMARK: i32 = 16;
        let mut ai = hit(c, "Charge", tag::EXTRA, Element::Physical, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_EXTRA_ATTACK;
        ai.strike_type = StrikeType::Slash;
        ai.hitlag_factor = 0.01;
        ai.hitlag_halt_frames = 1.2;
        ai.can_be_defense_halted = true;
        let r = if sim.status_active(c, BURST_KEY) { 3.2 } else { 3.0 };
        let ap = sim.combat.circle_on_target_fan(PLAYER, None, r, 200.0);
        sim.queue_attack(ai, ap, HITMARK, HITMARK, vec![]);
        use Action::*;
        Ok(abil_info(table(45, &[(Skill, 38), (Burst, 37), (Dash, HITMARK), (Jump, HITMARK), (Swap, 43)]), HITMARK, AnimState::ChargeAttack))
    }

    fn jump(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        st_of(sim, c).high = sim.status_active(c, BURST_KEY);
        if !st_of(sim, c).high || sim.status_active(c, XIANYUN_JUMP_KEY) {
            return sim.default_jump(c, p);
        }
        use Action::*;
        let mut r = abil_info(table(58, &[(HighPlunge, 6), (LowPlunge, 5)]), 5, AnimState::Jump);
        r.on_removed = Some(removed_fn(c, |sim, next, &c| {
            if next != AnimState::Jump {
                st_of(sim, c).high = false;
            }
        }));
        Ok(r)
    }

    fn low_plunge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        plunge(sim, c, p, false)
    }

    fn high_plunge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        plunge(sim, c, p, true)
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Lemniscatic Wind Cycling", tag::ELEMENTAL_ART, Element::Anemo, t::SKILL[sim.chars[c].talent_skill() as usize]);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        ai.icd_group = icd::GROUP_XIAO_DASH;
        ai.strike_type = StrikeType::Slash;
        // no particles in the burst
        let energy = if sim.status_active(c, BURST_KEY) { None } else { cb(c, particles) };
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.8);
        sim.queue_attack(ai, ap, 0, 4, vec![energy]);
        if sim.chars[c].ascension >= 4 {
            sim.add_task(c, a4, 15);
        }
        if !sim.status_active(c, C6_KEY) {
            sim.set_cd(c, Action::Skill, 600);
        }
        use Action::*;
        Ok(abil_info(table(37, &[(Attack, 24), (Skill, 24), (Burst, 24), (Dash, 35), (Swap, 35)]), 24, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.add_status(c, BURST_KEY, BURST_DUR, true);
        if sim.chars[c].ascension >= 1 {
            let m = Mod::stat(A1_KEY, BURST_DUR, Some(st::DMGP), At(sim.f), |sim, &At(from)| {
                Some(one_stat(st::DMGP, (1 + (sim.f - from) / 180).min(5) as f64 * 0.05))
            });
            sim.add_mod(c, m.hitlag());
        }
        let pay = |sim: &mut Sim, &c: &usize| {
            if sim.status_active(c, BURST_KEY) {
                let share = sim.chars[c].hp_ratio * t::BURST_DRAIN[sim.chars[c].talent_burst() as usize];
                sim.drain(c, share);
            }
        };
        for f in (BURST_START + 60..BURST_DUR).step_by(60) {
            sim.add_task(c, pay, f);
        }
        sim.set_cd_with_delay(c, Action::Burst, 1080, 29);
        sim.consume_energy(c, 36);
        use Action::*;
        Ok(abil_info(table(82, &[(Dash, 59), (Jump, 60), (Swap, 66)]), 59, AnimState::Burst))
    }

    fn snapshot(&self, sim: &mut Sim, c: usize, ai: &mut AttackInfo) -> Snapshot {
        let mut s = sim.default_snapshot(c, ai);
        if matches!(ai.attack_tag, tag::NORMAL | tag::EXTRA | tag::PLUNGE) && sim.status_active(c, BURST_KEY) {
            if ai.abil == "Normal 0" {
                ai.hitlag_halt_frames = 0.6;
            }
            if ai.attack_tag == tag::EXTRA {
                ai.icd_tag = icd::TAG_NORMAL_ATTACK;
                ai.hitlag_halt_frames = 2.4;
            }
            ai.element = Element::Anemo;
            s.stats[st::DMGP] += num(t::BURST_BONUS[sim.chars[c].talent_burst() as usize]);
        }
        s
    }
}
