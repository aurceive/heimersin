//! Chevreuse (pyro, spear): in a squad of pyro and electro only, Overloaded lowers the resistance to both; the skill
//! heals, and its shot with the ball that Overloaded gives raises ATK.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, abil_info_offset, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, set, table};
use crate::num::Num;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackPattern, CbFn, Pos, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::geom::{self, Circle, Shape, degrees_to_dir};
use crate::sim::mods::Mod;
use crate::sim::tables::{chevreuse as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Chevreuse;

#[derive(Clone, Default)]
struct State {
    /// Overloaded has given a ball for the next held shot.
    ball: bool,
    /// Held shots that C4 still keeps off the cooldown.
    c4: i32,
    /// C6: the team heal is on its way, and the next of the three stacks of each hero.
    c6_waits: bool,
    c6: [usize; 4],
}

crate::canon_struct!(State { ball, c4, c6_waits, c6 } time {});

const HEAL_KEY: &str = "chev-skill-heal";
const PARTICLE_ICD_KEY: &str = "chev-particle-icd";
const ARKHE_ICD_KEY: &str = "chev-arkhe-icd";
const C1_ICD_KEY: &str = "chev-c1-icd";
const C2_ICD_KEY: &str = "chev-c2-icd";
const C4_KEY: &str = "chev-c4";

const HEAL_INTERVAL: i32 = 120;
const CHARGE_HITMARK: i32 = 27;
const BURST_HITMARK: i32 = 59;
const BURST_SNAPSHOT: i32 = 43;

fn attack_frames() -> [Frames; 4] {
    let f = |hit, all, attack, charge| set(set(normal_cancel(hit, all), Action::Attack, attack), Action::Charge, charge);
    [f(11, 33, 23, 27), f(12, 33, 26, 28), f(25, 46, 33, 36), f(33, 67, 64, 67)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 4;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("chevreuse");
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn pyro_or_electro(sim: &Sim, c: usize) -> bool {
    matches!(sim.chars[c].element, Element::Pyro | Element::Electro)
}

/// A1 works in a squad of pyro and electro with at least one of each.
fn tactics(sim: &Sim, c: usize) -> bool {
    let has = |e| sim.chars.iter().any(|x| x.element == e);
    sim.chars[c].ascension >= 1 && has(Element::Electro) && (0..sim.chars.len()).all(|i| pyro_or_electro(sim, i))
}

fn a4(sim: &mut Sim, &c: &usize) {
    if sim.chars[c].ascension < 4 {
        return;
    }
    let atk = (sim.char_max_hp(c) / 1000.0 * 0.01).min(0.4);
    for i in 0..sim.chars.len() {
        if pyro_or_electro(sim, i) {
            sim.add_mod(i, Mod::stat_const("chev-a4", 1800, Some(st::ATKP), one_stat(st::ATKP, atk)).hitlag());
        }
    }
}

// --- healing ---

/// The skill heals the hero on the field every two seconds; C6 heals everyone when it ends.
fn start_healing(sim: &mut Sim, &c: &usize) {
    let on = sim.status_active(c, HEAL_KEY);
    sim.add_status(c, HEAL_KEY, 12 * 60 + 1, false);
    if on {
        return;
    }
    sim.add_task(c, heal_tick, HEAL_INTERVAL);
    if !std::mem::replace(&mut st_of(sim, c).c6_waits, true) {
        sim.add_task(c, c6_heal, 12 * 60);
    }
}

fn heal_tick(sim: &mut Sim, &c: &usize) {
    if !sim.status_active(c, HEAL_KEY) {
        return;
    }
    let l = sim.chars[c].talent_skill() as usize;
    let amount: Num = sim.char_max_hp(c) * t::SKILL_HP_REGEN[l] + t::SKILL_HP_FLAT[l];
    let to = sim.player.active;
    sim.heal(c, to, amount);
    c6_stack(sim, c, sim.player.active);
    sim.add_task(c, heal_tick, HEAL_INTERVAL);
}

fn c6_heal(sim: &mut Sim, &c: &usize) {
    if sim.chars[c].cons < 6 {
        return;
    }
    st_of(sim, c).c6_waits = false;
    (0..sim.chars.len()).for_each(|i| c6_stack(sim, c, i));
    let amount = sim.char_max_hp(c) * 0.1;
    (0..sim.chars.len()).for_each(|i| sim.heal(c, i, amount));
}

fn c6_stack(sim: &mut Sim, c: usize, to: usize) {
    if sim.chars[c].cons < 6 {
        return;
    }
    let n = &mut st_of(sim, c).c6[to];
    let key = ["chev-c6-1-stack", "chev-c6-2-stack", "chev-c6-3-stack"][*n];
    *n = (*n + 1) % 3;
    let mut v = one_stat(st::PYROP, 0.2);
    v[st::ELECTROP] = 0.2.into();
    sim.add_mod(to, Mod::stat_const(key, 480, None, v).hitlag());
}

// --- shots ---

fn particles(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
            sim.add_status(c, PARTICLE_ICD_KEY, 600, false);
            let d = sim.chars[c].particle_delay;
            sim.queue_particle("chevreuse", 4.0, Element::Pyro, d);
        }
    })
}

/// The surging blade falls this long after the shot has hit.
fn blade(c: usize, delay: i32) -> Option<CbFn> {
    cb((c, delay), |sim, a, &(c, delay)| {
        if sim.status_active(c, ARKHE_ICD_KEY) {
            return;
        }
        sim.add_status(c, ARKHE_ICD_KEY, 600, true);
        let mut ai = hit(c, "Surging Blade (chevreuse)", tag::ELEMENTAL_ART, Element::Pyro, t::ARKHE[sim.chars[c].talent_skill() as usize]);
        ai.durability = 0.0;
        let at = sim.combat.pos_of(Pos::Target(a.target));
        let ap = sim.combat.circle_on_target(Pos::Point(at), None, 2.0);
        sim.queue_attack(ai, ap, delay, delay, vec![]);
    })
}

/// C2: two more explosions after a held shot.
fn c2(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if sim.status_active(c, C2_ICD_KEY) {
            return;
        }
        sim.add_status(c, C2_ICD_KEY, 600, true);
        let mut ai = hit(c, "Sniper Induced Explosion (C2)", tag::ELEMENTAL_ART, Element::Pyro, 1.2);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 25.0;
        let (at, dir) = (sim.combat.pos_of(Pos::Target(a.target)), sim.combat.player.direction);
        // 0.6 to 1 s after the hit, by chance; the middle outside of a fight with fixed draws
        let delay = 36 + (24.0 * sim.flags.fixed_rand.unwrap_or(0.5)) as i32;
        for x in [-1.5, 1.5] {
            let ap = sim.combat.circle_on_target(Pos::Point(geom::offset_point(at, pt(x, 0.0), dir)), None, 3.0);
            sim.queue_attack(ai.clone(), ap, delay, delay, vec![]);
        }
    })
}

fn press(sim: &mut Sim, c: usize) -> ActionInfo {
    let ai = hit(c, "Short-Range Rapid Interdiction Fire", tag::ELEMENTAL_ART, Element::Pyro, t::SKILL_PRESS[sim.chars[c].talent_skill() as usize]);
    let ap = sim.combat.box_hit(sim.primary(), sim.primary(), Some(pt(0.0, -0.5)), 2.0, 6.0);
    sim.queue_attack(ai, ap, 25, 25, vec![particles(c), blade(c, 34)]);
    sim.add_task(c, start_healing, 18);
    sim.set_cd_with_delay(c, Action::Skill, 15 * 60, 18);
    use Action::*;
    abil_info(table(31, &[(Dash, 23), (Jump, 25), (Walk, 24), (Swap, 24)]), 23, AnimState::Skill)
}

/// `hold` — for how many frames, from 1 to 301.
fn aimed(sim: &mut Sim, c: usize, hold: i32) -> ActionInfo {
    let wait = hold.clamp(1, 301) - 1;
    let (hitmark, cd_start) = (wait + 19, wait + 13);
    let l = sim.chars[c].talent_skill() as usize;
    let shot = |abil, mult| hit(c, abil, tag::ELEMENTAL_ART, Element::Pyro, mult);
    let (ai, ap) = if std::mem::take(&mut st_of(sim, c).ball) {
        sim.add_task(c, a4, cd_start);
        let mut ai = shot("Short-Range Rapid Interdiction Fire [Overcharged]", t::SKILL_OVERCHARGED[l]);
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 125.0;
        (ai, sim.combat.circle_on_target(sim.primary(), None, 5.0))
    } else {
        let ap = sim.combat.box_hit(sim.primary(), sim.primary(), Some(pt(0.0, -0.5)), 3.0, 7.0);
        (shot("Short-Range Rapid Interdiction Fire [Hold]", t::SKILL_HOLD[l]), ap)
    };
    if sim.status_active(c, C4_KEY) {
        st_of(sim, c).c4 -= 1;
        if st_of(sim, c).c4 == 0 {
            sim.delete_mod(c, C4_KEY);
        }
    } else {
        sim.set_cd_with_delay(c, Action::Skill, 15 * 60, cd_start);
    }
    let c2 = if sim.chars[c].cons >= 2 { c2(c) } else { None };
    sim.queue_attack(ai, ap, hitmark, hitmark, vec![particles(c), c2, blade(c, 36)]);
    sim.add_task(c, start_healing, cd_start);
    use Action::*;
    let f = table(26, &[(Attack, 25), (Dash, 21), (Jump, 23), (Walk, 24), (Swap, 23)]);
    abil_info_offset(f, 21, wait, AnimState::Skill)
}

impl Kit for Chevreuse {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::Overload, "chev-overcharged-ball", c, |sim, a, &c| {
            if matches!(a, Args::Hit { target: TargetRef::Enemy(_), .. }) {
                st_of(sim, c).ball = true;
            }
        });
        // the same key for everyone with this passive, so that it doesn't stack
        if !sim.player.dash_stam_mods.iter().any(|m| m.0 == "utility-dash") {
            sim.player.dash_stam_mods.push(("utility-dash".into(), -1, -0.2));
        }
        if !tactics(sim, c) {
            return Ok(());
        }
        sim.subscribe(Ev::EnemyDamage, "chev-a1", (), |sim, a, _| {
            let Args::Damage { target: TargetRef::Enemy(e), atk, .. } = a else { return };
            let e = *e;
            if atk.info.attack_tag == tag::OVERLOAD {
                sim.enemy_add_resist_mod(e, "chev-a1-pyro", 360, true, Element::Pyro, -0.4);
                sim.enemy_add_resist_mod(e, "chev-a1-electro", 360, true, Element::Electro, -0.4);
            }
        });
        if sim.chars[c].cons >= 1 {
            sim.subscribe(Ev::Overload, "chev-c1", c, |sim, a, &c| {
                let Args::Hit { atk, .. } = a else { return };
                let who = atk.info.actor;
                if who != c && who == sim.player.active && !sim.status_active(c, C1_ICD_KEY) {
                    sim.add_status(c, C1_ICD_KEY, 600, true);
                    sim.add_energy(who, "chev-c1", 6.0);
                }
            });
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        // hitmark, hitlag, defence halt, and a box or a circle with its offset
        type Blow = (i32, f64, bool, Option<(f64, f64)>, f64);
        let blows: &[Blow] = match n {
            0 => &[(11, 0.06, true, Some((1.6, 2.0)), 0.0)],
            1 => &[(12, 0.06, true, None, 0.4)],
            2 => &[(15, 0.0, false, Some((1.6, 2.0)), 0.0), (25, 0.06, true, None, 0.4)],
            _ => &[(33, 0.1, true, Some((1.5, 4.0)), 1.0)],
        };
        let strike = if n == 3 { StrikeType::Spear } else { StrikeType::Slash };
        for (mult, &(h, halt, stops, size, y)) in t::ATTACK[n].iter().zip(blows) {
            let mut ai = melee_hit(c, n, strike, mult[sim.chars[c].talent_attack() as usize], halt);
            ai.can_be_defense_halted = stops;
            let at = Some(pt(0.0, y));
            let ap = match size {
                Some((w, l)) => sim.box_on_player(at, w, l),
                None => sim.circle_on_player(at, 1.6),
            };
            sim.queue_attack(ai, ap, h, h, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], [11, 12, 25, 33][n]);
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
        let h = CHARGE_HITMARK;
        sim.queue_attack(ai, ap, h, h, vec![]);
        use Action::*;
        Ok(abil_info(table(65, &[(Attack, 58), (Skill, 58), (Burst, 58), (Dash, h), (Jump, h), (Swap, 57)]), h, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let hold = p.get("hold").copied().unwrap_or(0) as i32;
        Ok(if hold == 0 { press(sim, c) } else { aimed(sim, c, hold) })
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let l = sim.chars[c].talent_burst() as usize;
        let mut ai = hit(c, "Explosive Grenade", tag::ELEMENTAL_BURST, Element::Pyro, t::BURST[l]);
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 100.0;
        ai.durability = 50.0;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 6.0);
        sim.queue_attack(ai, ap, BURST_SNAPSHOT, BURST_HITMARK, vec![]);

        // eight shells fall around the enemy, each covers its own sixth of the circle
        let mut ai = hit(c, "Secondary Explosive Shell", tag::ELEMENTAL_BURST, Element::Pyro, t::BURST_SECONDARY[l]);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        ai.icd_group = icd::GROUP_CHEVREUSE_BURST_MINES;
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 25.0;
        let (at, dir) = (sim.combat.pos_of(sim.primary()), sim.combat.player.direction);
        for (angle, delay) in [(0, 24), (45, 33), (315, 33), (90, 42), (270, 42), (135, 51), (225, 51), (180, 60)] {
            let dir = degrees_to_dir(angle as f64).rotate(dir);
            let ap = AttackPattern { shape: Shape::Circle(Circle::new(at, 6.0, dir, 60.0)), skip: [false, true, false], ignored: vec![] };
            sim.queue_attack(ai.clone(), ap, BURST_SNAPSHOT, BURST_HITMARK + delay, vec![]);
        }

        if sim.chars[c].cons >= 4 {
            sim.add_status(c, C4_KEY, 360, true);
            st_of(sim, c).c4 = 2;
        }
        sim.consume_energy(c, 4);
        sim.set_cd(c, Action::Burst, 15 * 60);
        use Action::*;
        Ok(abil_info(table(61, &[(Attack, 57), (Skill, 59), (Dash, 57), (Jump, 57), (Swap, 56)]), 56, AnimState::Burst))
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        match fields[0].as_str() {
            "overcharged-ball" => Ok(Value::Bool(sim.kit_state_ref::<State>(c).ball)),
            _ => Err(format!("invalid character condition: .{}.{}", sim.chars[c].key, fields.join("."))),
        }
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 12 } else { 0 }
    }
}
