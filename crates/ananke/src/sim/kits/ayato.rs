//! Ayato (hydro, sword): after the skill his normal attacks are quick hydro slashes that grow stronger with every hit,
//! and his burst rains on an area and strengthens the normal attacks in it.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, atk_spd_adjust, attack_info, falls, hit, melee_hit, normal_cancel, one_stat, pt, queue_own_hit, ring_share, set, table};
use crate::num::Real;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackInfo, Pos, Snapshot, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::geom::Point;
use crate::sim::mods::Mod;
use crate::sim::tables::{ayato as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Ayato;

#[derive(Clone, Default)]
struct State {
    /// Namisen.
    stacks: i32,
    /// C6: the next slash calls two more.
    c6_ready: bool,
    /// The rain falls with the stats at the moment its circle forms.
    rain: Option<(AttackInfo, Snapshot)>,
}

crate::canon_struct!(State { stacks, c6_ready, rain });

const SKILL_KEY: &str = "soukaikanka";
const PARTICLE_ICD_KEY: &str = "ayato-particle-icd";
const MARK_KEY: &str = "ayato-burst-mark";
const C6_ABIL: &str = "Boundless Origin (C6)";
const DROP_RADIUS: f64 = 2.5;
const BURST_START: i32 = 101;

const ATTACK_HITMARKS: [&[i32]; 5] = [&[12], &[18], &[20], &[22, 25], &[41]];

fn attack_frames() -> [Frames; 5] {
    let f = |hit, all, attack| set(normal_cancel(hit, all), Action::Attack, attack);
    [f(12, 21, 15), normal_cancel(18, 27), f(20, 34, 30), f(25, 29, 27), normal_cancel(41, 63)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 80.0;
    ch.normal_hit_num = 5;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.body = super::body("kamisatoayato");
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn most(sim: &Sim, c: usize) -> i32 {
    if sim.chars[c].cons >= 2 { 5 } else { 4 }
}

/// The attack series is three slashes long while the skill lasts.
fn next_attack(sim: &mut Sim, c: usize) {
    let last = if sim.status_active(c, SKILL_KEY) { 3 } else { 5 };
    let ch = &mut sim.chars[c];
    ch.normal_counter += 1;
    if ch.normal_counter == last {
        ch.normal_counter = 0;
    }
}

/// A4: off the field he gains energy while he has less than 40.
fn a4(sim: &mut Sim, &c: &usize) {
    if sim.chars[c].ascension < 4 || sim.player.active == c || !sim.energy_below(c, 40.0) {
        return;
    }
    sim.add_energy(c, "ayato-a4", 2.0);
    sim.add_task(c, a4, 60);
}

// --- the slashes ---

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 114, true);
        let n = if sim.roll("ayato-particles", 0.5) { 2.0 } else { 1.0 };
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("kamisatoayato", n, Element::Hydro, d);
    }
}

fn gain(sim: &mut Sim, _: &AttackCb<'_>, &c: &usize) {
    let most = most(sim, c);
    let s = st_of(sim, c);
    s.stacks = (s.stacks + 1).min(most);
}

fn c6(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() != TargetKind::Enemy || sim.player.active != c || !std::mem::take(&mut st_of(sim, c).c6_ready) {
        return;
    }
    let mut ai = hit(c, C6_ABIL, tag::NORMAL, Element::Hydro, 4.5);
    ai.strike_type = StrikeType::Slash;
    ai.hitlag_factor = 0.01;
    ai.hitlag_halt_frames = 1.8;
    ai.is_deployable = true;
    for h in [20, 22] {
        let ap = sim.box_on_player(None, 8.0, 7.0);
        sim.queue_attack(ai.clone(), ap, h, h, vec![]);
    }
}

fn slash(sim: &mut Sim, c: usize) -> ActionInfo {
    const HITMARK: i32 = 5;
    let n = sim.chars[c].normal_counter as usize;
    let mut ai = melee_hit(c, n, StrikeType::Slash, t::SHUNSUIKEN[n][sim.chars[c].talent_skill() as usize], 0.03);
    ai.abil = format!("Shunsuiken {n}").into();
    ai.can_be_defense_halted = false;
    let extra = if sim.chars[c].cons >= 6 && st_of(sim, c).c6_ready { cb(c, c6) } else { None };
    let ap = sim.box_on_player(None, 8.0, 7.0);
    sim.queue_attack(ai, ap, 0, HITMARK, vec![cb(c, particles), cb(c, gain), extra]);
    let (f, spd) = (normal_cancel(HITMARK, 23), sim.char_stat(c, st::ATKSPD).pin());
    next_attack(sim, c);
    ActionInfo::new((f, spd), |_, a, (f, spd)| atk_spd_adjust(f[a as usize], *spd), f[Action::Invalid as usize], HITMARK, AnimState::NormalAttack)
}

// --- the rain ---

fn drop(sim: &mut Sim, &(c, at): &(usize, Point)) {
    let area = sim.combat.circle_on_target(Pos::Point(at), None, 10.0);
    let f = sim.f;
    let free: Vec<usize> = sim.combat.enemies_within(&area).into_iter().filter(|&e| !sim.combat.enemies[e].status_active(MARK_KEY, f)).collect();
    let (ai, snap) = st_of(sim, c).rain.clone().expect("the circle forms before the first drop");
    if free.is_empty() {
        for e in 0..sim.combat.enemies.len() {
            let base = &sim.combat.enemies[e].base;
            let (key, p) = (base.key, ring_share(at, (1.5, 9.5), base.pos(), DROP_RADIUS + base.hitbox.r));
            if sim.roll("ayato-drop", p) {
                sim.queue_attack_with_snap(ai.clone(), snap.clone(), sim.combat.single_target(key), 38, vec![]);
            }
        }
    } else {
        let e = if free.len() == 1 { free[0] } else { free[sim.roll_intn(free.len())] };
        sim.enemy_add_status(e, MARK_KEY, 87, true);
        let ap = sim.combat.circle_on_target(Pos::Point(sim.combat.enemies[e].base.pos()), None, DROP_RADIUS);
        sim.queue_attack_with_snap(ai, snap, ap, 38, vec![]);
    }
    if sim.combat.player.will_land(&area) {
        let v = t::BURSTATKP[sim.chars[c].talent_burst() as usize];
        let m = Mod::attack("ayato-burst", 90, v, |_, a, _, &v| (a.info.attack_tag == tag::NORMAL).then(|| one_stat(st::DMGP, v)));
        sim.add_mod(sim.player.active, m.hitlag());
    }
}

impl Kit for Ayato {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        a4(sim, &c);
        sim.subscribe(Ev::CharacterSwap, "ayato-exit", c, |sim, a, &c| {
            if matches!(a, Args::Swap { prev, .. } if *prev == c) {
                st_of(sim, c).stacks = 0;
                sim.delete_mod(c, SKILL_KEY);
                sim.add_task(c, a4, 60);
            }
        });
        if sim.flags.damage_mode && sim.chars[c].cons >= 1 {
            let m = Mod::attack("ayato-c1", -1, (), |sim, a, t, _| {
                let TargetRef::Enemy(i) = t else { return None };
                // exactly half counts too, but HP does not stop there
                (a.info.attack_tag == tag::NORMAL && sim.enemy_hp_below(i, 0.5)).then(|| one_stat(st::DMGP, 0.4))
            });
            sim.add_mod(c, m);
        }
        if sim.chars[c].cons >= 2 {
            let m = Mod::stat("ayato-c2", -1, Some(st::HPP), c, |sim, &c| (sim.kit_state_ref::<State>(c).stacks >= 3).then(|| one_stat(st::HPP, 0.5)));
            sim.add_mod(c, m);
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if sim.status_active(c, SKILL_KEY) {
            return Ok(slash(sim, c));
        }
        let n = sim.chars[c].normal_counter as usize;
        let at = Some(pt(0.0, [0.6, 0.8, 0.3, -0.2, 0.6][n]));
        let ap = match n {
            0 | 1 => sim.circle_on_player(at, 1.7),
            _ => sim.box_on_player(at, [1.6, 2.0, 6.0][n - 2], [2.8, 2.6, 2.0][n - 2]),
        };
        for (i, &h) in ATTACK_HITMARKS[n].iter().enumerate() {
            let mut ai = melee_hit(c, n, StrikeType::Slash, t::ATTACK[n][i][sim.chars[c].talent_attack() as usize], [0.03, 0.03, 0.06, 0.0, 0.08][n]);
            ai.can_be_defense_halted = n != 3;
            queue_own_hit(sim, c, ai, ap.clone(), h, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n][ATTACK_HITMARKS[n].len() - 1]);
        next_attack(sim, c);
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        const HITMARK: i32 = 24;
        if sim.status_active(c, SKILL_KEY) {
            return Err("charged attack called in skill state".into());
        }
        let mut ai = hit(c, "Charge", tag::EXTRA, Element::Physical, t::CA[sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_EXTRA_ATTACK;
        ai.icd_group = icd::GROUP_POLE_EXTRA_ATTACK;
        ai.strike_type = StrikeType::Slash;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.8);
        sim.queue_attack(ai, ap, HITMARK, HITMARK, vec![]);
        use Action::*;
        Ok(abil_info(table(55, &[(Dash, HITMARK), (Jump, HITMARK), (Swap, 53)]), HITMARK, AnimState::ChargeAttack))
    }

    fn fall(&self, sim: &mut Sim, c: usize, p: &Params, high: bool) -> KResult<ActionInfo> {
        if sim.status_active(c, SKILL_KEY) {
            return Err(format!("cannot use {} while in skill state", falls::name(high)));
        }
        falls::plain(sim, c, p, high)
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        // when the illusion he leaves behind bursts
        let delay = p.get("illusion_delay").copied().unwrap_or(0).clamp(35, 360) as i32;
        if sim.chars[c].ascension >= 1 {
            st_of(sim, c).stacks = 2;
        }
        let mut ai = hit(c, "Kamisato Art: Kyouka", tag::ELEMENTAL_ART, Element::Hydro, t::SKILL[sim.chars[c].talent_skill() as usize]);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        let ap = sim.circle_on_player(None, 3.5);
        let bursts = |sim: &mut Sim, (c, ai, ap): &(usize, AttackInfo, crate::sim::combat::AttackPattern)| {
            sim.queue_attack(ai.clone(), ap.clone(), 0, 0, vec![]);
            if sim.chars[*c].ascension >= 1 {
                st_of(sim, *c).stacks = most(sim, *c);
            }
        };
        sim.add_task((c, ai, ap), bursts, delay);
        sim.add_status(c, SKILL_KEY, 360, true);
        if sim.chars[c].cons >= 6 {
            st_of(sim, c).c6_ready = true;
        }
        sim.set_cd(c, Action::Skill, 720);
        Ok(abil_info(table(21, &[]), 21, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let form = |sim: &mut Sim, &c: &usize| {
            let mut ai = hit(c, "Kamisato Art: Suiyuu", tag::ELEMENTAL_BURST, Element::Hydro, t::BURST[sim.chars[c].talent_burst() as usize]);
            ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
            let snap = sim.snapshot(c, &mut ai);
            st_of(sim, c).rain = Some((ai, snap));
        };
        sim.add_task(c, form, BURST_START);
        let at = sim.combat.player.pos();
        for i in (0..1080).step_by(30) {
            sim.add_task((c, at), drop, BURST_START + i);
        }
        if sim.chars[c].cons >= 4 {
            for i in 0..sim.chars.len() {
                sim.add_mod(i, Mod::stat_const("ayato-c4", 900, Some(st::ATKSPD), one_stat(st::ATKSPD, 0.15)).hitlag());
            }
        }
        sim.set_cd(c, Action::Burst, 1200);
        sim.consume_energy(c, 5);
        use Action::*;
        Ok(abil_info(table(123, &[(Skill, 122), (Dash, 122), (Jump, 122), (Swap, 120)]), 120, AnimState::Burst))
    }

    fn snapshot(&self, sim: &mut Sim, c: usize, ai: &mut AttackInfo) -> Snapshot {
        let s = sim.default_snapshot(c, ai);
        if matches!(ai.attack_tag, tag::NORMAL | tag::EXTRA) && sim.status_active(c, SKILL_KEY) {
            ai.element = Element::Hydro;
            if ai.abil != C6_ABIL {
                let stacks = sim.kit_state_ref::<State>(c).stacks as f64;
                ai.flat_dmg += sim.char_max_hp(c) * t::SKILLPP[sim.chars[c].talent_skill() as usize] * stacks;
            }
        }
        s
    }

    fn animation_start_delay(&self, sim: &Sim, c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" if sim.status_active(c, SKILL_KEY) => 17,
            "xingqiu-n0" => 15,
            _ => 0,
        }
    }
}
