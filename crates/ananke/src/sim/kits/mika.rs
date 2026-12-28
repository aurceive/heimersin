//! Mika (cryo, polearm): the wind of his skill makes the party attack faster and hit harder with physical damage, his
//! burst heals the hero whose normal attacks land. No plunging attacks: gcsim has them only with Xianyun.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, queue_own_hit, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{CbFn, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, mika as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Mika;

#[derive(Clone, Default)]
struct State {
    /// Detector stacks of A1.
    stacks: i32,
    /// This Soulwind has already given the stack of A4.
    a4: bool,
    /// Enemies hit by the last skill.
    hits: i32,
    /// C4: heals of this burst that still give energy.
    c4: i32,
}

crate::canon_struct!(State { stacks, a4, hits, c4 });

const WIND_KEY: &str = "soulwind";
const PLUME_KEY: &str = "eagleplume";
const WIND_DUR: i32 = 720;

const ATTACK_HITMARKS: [&[i32]; 5] = [&[20], &[14], &[16], &[15, 24], &[30]];

fn attack_frames() -> [Frames; 5] {
    use Action::*;
    let f = |hit, all, attack, charge| set(set(normal_cancel(hit, all), Attack, attack), Charge, charge);
    [f(20, 35, 23, 28), f(14, 28, 19, 19), f(16, 41, 34, 39), f(24, 48, 32, 40), set(normal_cancel(30, 71), Walk, 63)]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 70.0;
    ch.normal_hit_num = 5;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("mika");
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn add_stack(sim: &mut Sim, c: usize) {
    let max = 3 + (sim.chars[c].ascension >= 4) as i32 + (sim.chars[c].cons >= 6) as i32;
    let s = st_of(sim, c);
    s.stacks = (s.stacks + 1).min(max);
}

fn wind_speed(sim: &Sim, c: usize) -> f64 {
    t::ATK_SPD_BUFF[sim.chars[c].talent_skill() as usize]
}

fn soulwind(sim: &mut Sim, &c: &usize) {
    let s = st_of(sim, c);
    (s.stacks, s.a4) = (0, false);
    let speed = one_stat(st::ATKSPD, wind_speed(sim, c));
    for i in 0..sim.chars.len() {
        sim.add_mod(i, Mod::stat_const(WIND_KEY, WIND_DUR, Some(st::ATKSPD), speed).hitlag());
        if sim.chars[c].ascension >= 1 {
            let m = Mod::stat("detector-buff", WIND_DUR, Some(st::PHYP), (c, i), |sim, &(c, i)| {
                (sim.player.active == i).then(|| one_stat(st::PHYP, 0.1 * sim.kit_state_ref::<State>(c).stacks as f64))
            });
            sim.add_mod(i, m.hitlag());
        }
        if sim.chars[c].cons >= 6 {
            let m = Mod::attack("mika-c6", WIND_DUR, i, |sim, a, _, &i| {
                (sim.player.active == i && a.info.element == Element::Physical).then(|| one_stat(st::CD, 0.6))
            });
            sim.add_mod(i, m.hitlag());
        }
    }
}

/// The first enemy hit by the skill gives particles and the stack of C2.
fn first_hit(sim: &mut Sim, c: usize) {
    let d = sim.chars[c].particle_delay;
    sim.queue_particle("mika", 4.0, Element::Cryo, d);
    if sim.chars[c].cons >= 2 && sim.chars[c].ascension >= 1 {
        add_stack(sim, c);
    }
}

fn press_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if !matches!(a.target, TargetRef::Enemy(_)) {
            return;
        }
        st_of(sim, c).hits += 1;
        if st_of(sim, c).hits == 1 {
            first_hit(sim, c);
        } else if sim.chars[c].ascension >= 1 {
            add_stack(sim, c);
        }
    })
}

/// The flare breaks into shards that fly to up to three other enemies.
fn flare_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        let TargetRef::Enemy(e) = a.target else { return };
        first_hit(sim, c);
        let mut ai = hit(c, "Rimestar Shard", tag::ELEMENTAL_ART, Element::Cryo, t::SKILL_EXPLODE[sim.chars[c].talent_skill() as usize]);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        ai.strike_type = StrikeType::Pierce;
        let near = sim.circle_on_player(None, 10.0);
        for i in sim.combat.closest_enemies_within(&near).into_iter().filter(|&i| i != e).take(3) {
            let ap = sim.combat.single_target(sim.combat.enemies[i].base.key);
            let stack = cb(c, |sim, a, &c| {
                if matches!(a.target, TargetRef::Enemy(_)) && sim.chars[c].ascension >= 1 {
                    add_stack(sim, c);
                }
            });
            sim.queue_attack(ai.clone(), ap, 0, 46, vec![stack]);
        }
    })
}

/// Eagleplume: a normal attack that lands heals its hero. The wind makes it come sooner at C1.
fn plume(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    const ICD: &str = "eagleplume-icd";
    let Args::Damage { atk, .. } = a else { return };
    let who = atk.info.actor;
    if atk.info.attack_tag != tag::NORMAL || !sim.status_active(c, PLUME_KEY) || sim.status_active(who, ICD) {
        return;
    }
    let quick = sim.chars[c].cons >= 1 && sim.status_active(who, WIND_KEY);
    let icd = if quick { (150.0 * (1.0 - wind_speed(sim, c))) as i32 } else { 150 };
    sim.add_status(who, ICD, icd, true);
    let l = sim.chars[c].talent_burst() as usize;
    let hp = sim.char_max_hp(c) * t::BURST_HEAL_P[l] + t::BURST_HEAL_F[l];
    sim.heal(c, who, hp);
    if st_of(sim, c).c4 > 0 {
        st_of(sim, c).c4 -= 1;
        sim.add_energy(c, "mika-c4", 3.0);
    }
}

impl Kit for Mika {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::EnemyDamage, "mika-eagleplume", c, plume);
        if sim.chars[c].ascension >= 4 {
            sim.subscribe(Ev::EnemyDamage, "mika-a4", c, |sim, a, &c| {
                let Args::Damage { atk, .. } = a else { return };
                let who = atk.info.actor;
                if !st_of(sim, c).a4
                    && who == sim.player.active
                    && sim.status_active(who, WIND_KEY)
                    && sim.status_active(c, PLUME_KEY)
                    && sim.crit_proc("mika-a4", 1.0)
                {
                    add_stack(sim, c);
                    st_of(sim, c).a4 = true;
                }
            });
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let ap = match n {
            0 => sim.box_on_player(None, 1.8, 2.5),
            1 => sim.circle_on_player(Some(pt(0.0, 0.2)), 1.6),
            2 => sim.box_on_player(Some(pt(0.0, 0.5)), 2.5, 2.5),
            3 => sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, -0.3)), 4.0, 45.0),
            _ => sim.box_on_player(Some(pt(0.0, 1.0)), 1.5, 5.0),
        };
        let strike = if n == 2 || n == 3 { StrikeType::Spear } else { StrikeType::Slash };
        for (i, &h) in ATTACK_HITMARKS[n].iter().enumerate() {
            let mut ai = melee_hit(c, n, strike, t::ATTACK[n][i][sim.chars[c].talent_attack() as usize], [0.02, 0.02, 0.02, 0.0, 0.04][n]);
            ai.can_be_defense_halted = n != 0 && n != 2;
            queue_own_hit(sim, c, ai, ap.clone(), h, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], *ATTACK_HITMARKS[n].last().expect("a hit"));
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Charge Attack", tag::EXTRA, Element::Physical, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_EXTRA_ATTACK;
        ai.icd_group = icd::GROUP_POLE_EXTRA_ATTACK;
        ai.strike_type = StrikeType::Spear;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        ai.is_deployable = true;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.8);
        sim.queue_attack(ai, ap, 26, 26, vec![]);
        use Action::*;
        Ok(abil_info(table(66, &[(Attack, 63), (Skill, 62), (Burst, 62), (Dash, 26), (Jump, 26), (Swap, 61)]), 26, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        let l = sim.chars[c].talent_skill() as usize;
        st_of(sim, c).hits = 0;
        if p.get("hold").copied().unwrap_or(0) != 0 {
            let mut ai = hit(c, "Rimestar Flare", tag::ELEMENTAL_ART, Element::Cryo, t::SKILL_HOLD[l]);
            ai.icd_tag = icd::TAG_ELEMENTAL_ART;
            ai.strike_type = StrikeType::Pierce;
            let ap = sim.combat.single_target(sim.combat.key_of(sim.combat.primary_target()));
            sim.queue_attack(ai, ap, 12, 15, vec![flare_cb(c)]);
            sim.queue_char_task(c, c, soulwind, 12);
            sim.set_cd_with_delay(c, Skill, 900, 12);
            let f = table(46, &[(Attack, 38), (Burst, 37), (Dash, 30), (Jump, 30), (Walk, 30)]);
            return Ok(abil_info(f, 30, AnimState::Skill));
        }
        let mut ai = hit(c, "Flowfrost Arrow", tag::ELEMENTAL_ART, Element::Cryo, t::SKILL_PRESS[l]);
        ai.strike_type = StrikeType::Spear;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        let ap = sim.box_on_player(Some(pt(0.0, -0.4)), 2.5, 10.0);
        sim.queue_attack(ai, ap, 17, 18, vec![press_cb(c)]);
        sim.queue_char_task(c, c, soulwind, 16);
        sim.set_cd_with_delay(c, Skill, 900, 16);
        Ok(abil_info(table(39, &[(Dash, 34), (Jump, 35), (Walk, 19), (Swap, 37)]), 19, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let sing = |sim: &mut Sim, &c: &usize| {
            let l = sim.chars[c].talent_burst() as usize;
            let hp = sim.char_max_hp(c) * t::BURST_HEAL_FIRST_P[l] + t::BURST_HEAL_FIRST_F[l];
            sim.heal_all(c, hp);
            if sim.chars[c].cons >= 4 {
                st_of(sim, c).c4 = 5;
            }
            sim.add_status(c, PLUME_KEY, 900, false);
        };
        sim.queue_char_task(c, c, sing, 51);
        sim.set_cd(c, Action::Burst, 1080);
        sim.consume_energy(c, 6);
        use Action::*;
        Ok(abil_info(table(61, &[(Skill, 60), (Jump, 60), (Swap, 59)]), 59, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 10 } else { 0 }
    }
}
