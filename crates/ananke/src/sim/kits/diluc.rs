//! Diluc (pyro, claymore): three blows of the skill in one cooldown, and a burst that turns his attacks into pyro. C1
//! needs an enemy that loses health and is left out in the standard conditions, where it is always full. No charged attacks, as in gcsim.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, table};
use crate::num::num;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, Pos, Snapshot, cb};
use crate::sim::enemy::Hp;
use crate::sim::event::Ev;
use crate::sim::geom::offset_point;
use crate::sim::mods::Mod;
use crate::sim::tables::{diluc as t, icd};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, StrikeType, TargetKind, TargetRef, st, tag, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Diluc;

#[derive(Clone, Default)]
struct State {
    /// The next of the three blows of the skill.
    blow: i64,
    /// Where the series of normal attacks goes on after the skill (C6).
    next_normal: i64,
    /// C2: stacks for the damage he took.
    hurt: i32,
    /// C6: normal attacks after the last skill, the first two are stronger.
    after_skill: i32,
}

crate::canon_struct!(State { blow, next_normal, hurt, after_skill });

const BURST_KEY: &str = "diluc-q";
const WINDOW_KEY: &str = "diluc-e-window";
const C2_KEY: &str = "diluc-c2";

const ATTACK_HITMARKS: [i32; 4] = [24, 39, 26, 49];

fn attack_frames() -> [Frames; 4] {
    [normal_cancel(24, 32), normal_cancel(39, 46), normal_cancel(26, 34), normal_cancel(49, 99)]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 40.0;
    ch.normal_hit_num = 4;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("diluc");
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

/// The next attack is still one of the two that C6 makes stronger and faster.
fn c6(sim: &Sim, c: usize) -> bool {
    sim.kit_state_ref::<State>(c).after_skill < 2
}

/// The phoenix: a blow, a hit on every step of its way and a blast at the end of it.
fn dawn(sim: &mut Sim, &c: &usize) {
    let l = sim.chars[c].talent_burst() as usize;
    let mut ai = hit(c, "Dawn (Strike)", tag::ELEMENTAL_BURST, Element::Pyro, t::BURST_INITIAL[l]);
    ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
    ai.icd_group = icd::GROUP_DILUC;
    ai.poise_dmg = 100.0;
    ai.durability = 50.0;
    let mut strike = ai.clone();
    strike.strike_type = StrikeType::Blunt;
    strike.hitlag_factor = 0.01;
    strike.hitlag_halt_frames = 0.09 * 60.0;
    strike.can_be_defense_halted = true;
    let ap = sim.box_on_player(Some(pt(0.0, -1.0)), 16.0, 6.0);
    sim.queue_attack(strike, ap, 0, 1, vec![]);
    ai.hitlag_factor = 0.01;
    let (from, way) = (sim.combat.player.pos(), sim.combat.player.direction);
    let at = |y: f64| Pos::Point(offset_point(from, pt(0.0, 1.0 + y), way));
    ai.abil = "Dawn (Tick)".into();
    ai.mult = num(t::BURST_D_O_T[l]);
    for i in 0..8 {
        let ap = sim.combat.box_hit(PLAYER, at(2.8 * i as f64), Some(pt(0.0, -5.0)), 16.0, 8.0);
        sim.queue_attack(ai.clone(), ap, 0, (i + 1) * 12, vec![]);
    }
    ai.abil = "Dawn (Explode)".into();
    ai.mult = num(t::BURST_EXPLODE[l]);
    let ap = sim.combat.box_hit(PLAYER, at(14.0 * 1.7), Some(pt(0.0, -6.0)), 16.0, 10.0);
    sim.queue_attack(ai, ap, 0, 102, vec![]);
}

impl Kit for Diluc {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        // C1: an enemy above half of its HP
        if sim.chars[c].cons >= 1 && sim.flags.enemy_hp != Hp::Full {
            let m = Mod::attack("diluc-c1", -1, (), |sim, _, t, _| {
                matches!(t, TargetRef::Enemy(e) if !sim.enemy_hp_below(e, 0.5)).then(|| one_stat(st::DMGP, 0.15))
            });
            sim.add_mod(c, m);
        }
        if sim.chars[c].cons >= 2 {
            sim.subscribe(Ev::PlayerHit, C2_KEY, c, |sim, _, &c| {
                const ICD: &str = "diluc-c2-icd";
                if sim.player.active != c || sim.status_active(c, ICD) {
                    return;
                }
                sim.add_status(c, ICD, 90, true);
                let n = if sim.status_active(c, C2_KEY) { (st_of(sim, c).hurt + 1).min(3) } else { 1 };
                st_of(sim, c).hurt = n;
                let mut m = zero_stats();
                m[st::ATKP] = num(0.1 * n as f64);
                m[st::ATKSPD] = num(0.05 * n as f64);
                sim.add_mod(c, Mod::stat_const(C2_KEY, 600, None, m).hitlag());
            });
        }
        Ok(())
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if a == Action::Skill && sim.status_active(c, WINDOW_KEY) {
            return (true, Failure::None);
        }
        sim.default_action_ready(c, a, p)
    }

    fn snapshot(&self, sim: &mut Sim, c: usize, ai: &mut AttackInfo) -> Snapshot {
        let snap = sim.default_snapshot(c, ai);
        if matches!(ai.attack_tag, tag::NORMAL | tag::EXTRA | tag::PLUNGE) && sim.status_active(c, BURST_KEY) {
            ai.element = Element::Pyro;
        }
        snap
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let c6 = sim.chars[c].cons >= 6;
        if c6 && sim.current_state() == AnimState::Skill {
            sim.chars[c].normal_counter = st_of(sim, c).next_normal;
        }
        let n = sim.chars[c].normal_counter as usize;
        let mut ai = melee_hit(c, n, StrikeType::Blunt, t::ATTACK[n][sim.chars[c].talent_attack() as usize], [0.1, 0.09, 0.09, 0.12][n]);
        ai.poise_dmg = [108.1, 105.57, 119.03, 161.46][n];
        let ap = match n {
            1 => sim.box_on_player(Some(pt(0.0, -1.0)), 2.0, 3.0),
            3 => sim.box_on_player(Some(pt(0.0, -0.5)), 2.0, 3.0),
            _ => sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, 0.5)), 2.0, 300.0),
        };
        let h = ATTACK_HITMARKS[n];
        sim.queue_attack(ai, ap, h, h, vec![]);
        if c6 {
            sim.add_task(c, |sim, &c| st_of(sim, c).after_skill += 1, h);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
        sim.chars[c].advance_normal_index();
        st_of(sim, c).next_normal = sim.chars[c].normal_counter;
        Ok(r)
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = if sim.status_active(c, WINDOW_KEY) { st_of(sim, c).blow as usize } else { 0 };
        if sim.chars[c].cons >= 6 {
            st_of(sim, c).after_skill = 0;
            let dmg = Mod::attack("diluc-c6-dmg", 360, c, |sim, a, _, &c| (a.info.attack_tag == tag::NORMAL && c6(sim, c)).then(|| one_stat(st::DMGP, 0.3)));
            sim.add_mod(c, dmg.hitlag());
            let speed = Mod::stat("diluc-c6-speed", 360, Some(st::ATKSPD), c, |sim, &c| c6(sim, c).then(|| one_stat(st::ATKSPD, 0.3)));
            sim.add_mod(c, speed.hitlag());
        }
        let mut ai = hit(c, format!("Searing Onslaught {n}"), tag::ELEMENTAL_ART, Element::Pyro, t::SKILL[n][sim.chars[c].talent_skill() as usize]);
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 120.0;
        ai.hitlag_factor = 0.01;
        ai.hitlag_halt_frames = [0.12, 0.12, 0.16][n] * 60.0;
        ai.can_be_defense_halted = true;
        let ap = match n {
            0 => sim.box_on_player(None, 3.0, 3.5),
            1 => sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, 1.2)), 2.2, 300.0),
            _ => sim.box_on_player(Some(pt(0.0, -0.3)), 3.5, 4.0),
        };
        let h = [24, 28, 46][n];
        let particles = cb(c, |sim, a, &c| {
            const ICD: &str = "diluc-particle-icd";
            if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, ICD) {
                sim.add_status(c, ICD, 18, true);
                let n = if sim.roll("diluc-particle", 0.33) { 2.0 } else { 1.0 };
                let d = sim.chars[c].particle_delay;
                sim.queue_particle("diluc", n, Element::Pyro, d);
            }
        });
        sim.queue_attack(ai, ap, h, h, vec![particles]);
        if sim.chars[c].cons >= 4 {
            let c4 = |sim: &mut Sim, &c: &usize| {
                let m = Mod::attack("diluc-c4", 120, (), |_, a, _, _| (a.info.attack_tag == tag::ELEMENTAL_ART).then(|| one_stat(st::DMGP, 0.4)));
                sim.add_mod(c, m.hitlag());
            };
            sim.add_task(c, c4, h + 120);
        }
        sim.add_status(c, WINDOW_KEY, 240, true);
        match n {
            0 => sim.set_cd(c, Action::Skill, 600),
            2 => sim.delete_mod(c, WINDOW_KEY),
            _ => {}
        }
        st_of(sim, c).blow = (n as i64 + 1) % 3;
        use Action::*;
        let f = match n {
            0 => table(32, &[(Skill, 31), (Dash, 24), (Jump, 24), (Swap, 30)]),
            1 => table(38, &[(Skill, 37), (Burst, 37), (Dash, 28), (Jump, 31), (Swap, 36)]),
            _ => table(66, &[(Attack, 58), (Skill, 57), (Burst, 57), (Dash, 47), (Jump, 48)]),
        };
        Ok(abil_info(f, f[Dash as usize], AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let a4 = sim.chars[c].ascension >= 4;
        let dur = if a4 { 720 } else { 480 };
        sim.add_status(c, BURST_KEY, dur, true);
        if a4 {
            sim.add_mod(c, Mod::stat_const("diluc-a4", dur, Some(st::PYROP), one_stat(st::PYROP, 0.2)).hitlag());
        }
        sim.add_task(c, dawn, 100);
        sim.consume_energy(c, 21);
        sim.set_cd_with_delay(c, Action::Burst, 720, 14);
        use Action::*;
        Ok(abil_info(table(140, &[(Attack, 139), (Skill, 139), (Jump, 139), (Swap, 138)]), 138, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 15 } else { 0 }
    }
}
