//! Arlecchino (pyro, spear): she takes a Bond of Life from the enemies she has marked, and while it is at least 30% of
//! her max HP her attacks are pyro, grow with it and eat it up. Nobody but her can heal her. Left out: A1 for an enemy
//! that dies (enemies don't) and A4 (resistance to damage).

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, falls, hit, normal_cancel, one_stat, pt, set, table};
use crate::num::{Num, num};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackPattern, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::task::task;
use crate::sim::tables::{arlecchino as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Arlecchino;

/// The Blood-Debt Directive on an enemy.
#[derive(Clone, Copy)]
struct Directive {
    src: At,
    level: usize,
}

crate::canon_struct!(Directive { src, level });

#[derive(Clone, Default)]
struct State {
    /// The debt taken since the last skill, a share of max HP.
    taken: f64,
    directives: BTreeMap<usize, Directive>,
}

crate::canon_struct!(State { taken, directives });

const MASQUE_KEY: &str = "masque-of-the-red-death";
const BOND_ICD_KEY: &str = "bond-consume-icd";
const PARTICLE_ICD_KEY: &str = "arlecchino-particle-icd";
const LIMIT_KEY: &str = "directive-limit";
const DIRECTIVE_KEY: &str = "directive";
const C2_ICD_KEY: &str = "arlecchino-c2-icd";
const C4_ICD_KEY: &str = "arlecchino-c4-icd";
const C6_ICD_KEY: &str = "arlecchino-c6-icd";

/// The most debt that one skill can bring.
const LIMIT: f64 = 1.45;
/// The debt from a directive of this level.
const DEBT: [f64; 3] = [0.0, 0.65, 1.3];
const DIRECTIVE_EVERY: i32 = 5 * 60;
const SKILL_HITMARKS: [i32; 2] = [17, 38];
const BURST_HITMARK: i32 = 110;
const CHARGE_HITMARK: i32 = 37;
const ATTACK_HITMARKS: [&[i32]; 6] = [&[11], &[16], &[17], &[24, 35], &[21], &[44]];

fn attack_frames() -> [Frames; 6] {
    let f = |hit, all, attack, charge| set(set(normal_cancel(hit, all), Action::Attack, attack), Action::Charge, charge);
    [f(11, 24, 11, 17), f(16, 31, 21, 26), f(17, 39, 31, 33), f(35, 55, 49, 49), f(21, 43, 30, 33), f(44, 59, 58, 55)]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 6;
    ch.normal_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("arlecchino");
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn masked(sim: &Sim, c: usize) -> bool {
    sim.status_active(c, MASQUE_KEY)
}

/// Her total ATK times her debt.
fn debt_of_atk(sim: &Sim, c: usize) -> Num {
    sim.chars[c].hp_debt * sim.char_total_atk(c)
}

/// The pattern of a normal attack; it is bigger under the masque.
fn pattern(sim: &Sim, n: usize, big: bool) -> AttackPattern {
    let pick = |a: f64, b: f64| if big { b } else { a };
    match n {
        0 => sim.combat.box_on_target(PLAYER, Some(pt(0.0, -0.15)), 1.9, pick(3.0, 4.2)),
        1 => sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, 0.5)), pick(2.6, 3.1), 300.0),
        2 => sim.combat.box_on_target(PLAYER, Some(pt(0.0, -1.2)), pick(1.9, 3.4), pick(4.0, 5.6)),
        3 => sim.combat.circle_on_target(PLAYER, Some(pt(-0.5, 0.7)), pick(2.8, 3.3)),
        4 => sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 2.4)), pick(2.5, 2.8)),
        _ => sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 2.5)), pick(3.0, 3.7)),
    }
}

fn strike(sim: &mut Sim, c: usize, n: usize, i: usize) {
    let lvl = sim.chars[c].talent_attack() as usize;
    let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Physical, t::ATTACK[n][i][lvl]);
    ai.icd_tag = icd::TAG_NORMAL_ATTACK;
    ai.strike_type = if n == 4 { StrikeType::Spear } else { StrikeType::Slash };
    ai.hitlag_halt_frames = if matches!(n, 3 | 4) { 0.0 } else { 0.02 * 60.0 };
    ai.can_be_defense_halted = (n, i) != (3, 1) && n != 4;
    // gcsim means the fourth attack here but looks at the counter, which has already moved on
    ai.hitlag_factor = if i == 0 && sim.chars[c].normal_counter == 3 { 0.0 } else { 0.01 };
    let masque = masked(sim, c);
    if masque {
        ai.element = Element::Pyro;
        ai.ignore_infusion = true;
        let c1 = if sim.chars[c].cons >= 1 { 1.0 } else { 0.0 };
        ai.flat_dmg += debt_of_atk(sim, c) * (t::MASQUE[lvl] + c1);
    }
    let eat = cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || !masked(sim, c) || sim.status_active(c, BOND_ICD_KEY) {
            return;
        }
        sim.add_status(c, BOND_ICD_KEY, 2, true);
        let part = sim.chars[c].hp_debt * -0.075;
        sim.change_debt(c, part);
        sim.reduce_action_cooldown(c, Action::Skill, 48);
    });
    let ap = pattern(sim, n, masque);
    sim.queue_attack(ai, ap, 0, 0, vec![eat]);
}

/// Takes the directives of the enemies around and turns them into her debt.
fn absorb(sim: &mut Sim, c: usize) {
    let area = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 3.0)), 6.5);
    for e in sim.combat.enemies_within(&area) {
        if !sim.combat.enemies[e].status_active(DIRECTIVE_KEY, sim.f) {
            continue;
        }
        let Some(Directive { level, .. }) = st_of(sim, c).directives.remove(&e) else { continue };
        let mut debt = DEBT[level];
        if sim.status_active(c, LIMIT_KEY) {
            debt = debt.min(LIMIT - st_of(sim, c).taken);
        }
        if debt > 0.0 {
            st_of(sim, c).taken += debt;
            sim.change_debt(c, num(debt));
        }
        sim.enemy_delete_status(e, DIRECTIVE_KEY);
        if sim.chars[c].cons >= 4 && !sim.status_active(c, C4_ICD_KEY) {
            sim.add_status(c, C4_ICD_KEY, 600, true);
            sim.reduce_action_cooldown(c, Action::Burst, 120);
            sim.add_energy(c, "arlecchino-c4", 15.0);
        }
        if level >= 2 && sim.chars[c].cons >= 2 && !sim.status_active(c, C2_ICD_KEY) {
            sim.add_status(c, C2_ICD_KEY, 600, true);
            let ai = hit(c, "Balemoon Bloodfire (C2)", tag::NONE, Element::Pyro, 9.0);
            let ap = sim.combat.circle_hit(PLAYER, sim.primary(), Some(pt(0.0, 3.0)), 6.5);
            sim.queue_attack(ai, ap, 50, 50, vec![]);
        }
    }
}

/// The directive burns twice, and with A1 becomes stronger after the first time.
fn mark(sim: &mut Sim, c: usize, e: usize) {
    let src = At(sim.f);
    let ch = &sim.chars[c];
    let level = if ch.cons >= 2 && ch.ascension >= 1 { 2 } else { 1 };
    let grows = ch.ascension >= 1;
    sim.enemy_add_status(e, DIRECTIVE_KEY, 30 * 60, true);
    st_of(sim, c).directives.insert(e, Directive { src, level });
    queue_burn(sim, c, e, src, 2);
    if grows {
        let grow = task((c, e, src), |sim, &(c, e, src)| {
            if let Some(d) = st_of(sim, c).directives.get_mut(&e).filter(|d| d.src.0 == src.0) {
                d.level = 2;
            }
        });
        sim.queue_enemy_task(e, grow, DIRECTIVE_EVERY);
    }
}

fn queue_burn(sim: &mut Sim, c: usize, e: usize, src: At, left: i32) {
    let burn = task((c, e, src, left), |sim, &(c, e, src, left)| {
        let same = sim.kit_state_ref::<State>(c).directives.get(&e).is_some_and(|d| d.src.0 == src.0);
        if !same || !sim.combat.enemies[e].status_active(DIRECTIVE_KEY, sim.f) {
            return;
        }
        let mut ai = hit(c, "Blood Debt Directive", tag::ELEMENTAL_ART, Element::Pyro, t::SKILL_SIGIL[sim.chars[c].talent_skill() as usize]);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        ai.icd_group = icd::GROUP_ARLECCHINO_ELEMENTAL_ART;
        let ap = sim.combat.single_target(sim.combat.enemies[e].base.key);
        sim.queue_attack(ai, ap, 0, 0, vec![]);
        if left > 1 {
            queue_burn(sim, c, e, src, left - 1);
        }
    });
    sim.queue_enemy_task(e, burn, DIRECTIVE_EVERY);
}

fn c6(sim: &mut Sim, c: usize) {
    if sim.chars[c].cons < 6 || sim.status_active(c, C6_ICD_KEY) {
        return;
    }
    sim.add_status(c, C6_ICD_KEY, 15 * 60, true);
    let m = Mod::attack("arlecchino-c6", 20 * 60, (), |_, atk, _, _| {
        matches!(atk.info.attack_tag, tag::ELEMENTAL_BURST | tag::NORMAL).then(|| {
            let mut m = one_stat(st::CR, 0.1);
            m[st::CD] = num(0.7);
            m
        })
    });
    sim.add_mod(c, m.hitlag());
}

impl Kit for Arlecchino {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::HpDebt, "arlecchino-masque", c, |sim, a, &c| {
            if !matches!(a, Args::Debt { char, .. } if *char == c) {
                return;
            }
            if sim.chars[c].hp_debt >= 0.3 {
                sim.add_status(c, MASQUE_KEY, -1, false);
            } else {
                sim.delete_mod(c, MASQUE_KEY);
            }
        });
        sim.add_stat_mod(c, Mod::stat_const("arlecchino-passive", -1, Some(st::PYROP), one_stat(st::PYROP, 0.4)));
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        for (i, &h) in ATTACK_HITMARKS[n].iter().enumerate() {
            sim.queue_char_task(c, (c, n, i), |sim, &(c, n, i)| strike(sim, c, n, i), h);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], *ATTACK_HITMARKS[n].last().unwrap());
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let windup = if sim.current_state() == AnimState::NormalAttack { 12 } else { 0 };
        sim.queue_char_task(c, c, |sim, &c| absorb(sim, c), 12 - windup);
        if p.get("early_cancel").is_some_and(|&x| x > 0) {
            let at = 13 - windup;
            return Ok(ActionInfo::new(at, |_, _, &at| at, CHARGE_HITMARK - 1, at, AnimState::ChargeAttack));
        }
        let strike = |sim: &mut Sim, &c: &usize| {
            let mut ai = hit(c, "Charge", tag::EXTRA, Element::Physical, t::CHARGE[sim.chars[c].talent_attack() as usize]);
            ai.icd_tag = icd::TAG_EXTRA_ATTACK;
            ai.icd_group = icd::GROUP_POLE_EXTRA_ATTACK;
            ai.strike_type = StrikeType::Spear;
            // seconds and not frames, as in gcsim
            ai.hitlag_halt_frames = 0.02;
            ai.hitlag_factor = 0.01;
            ai.can_be_defense_halted = true;
            if masked(sim, c) {
                ai.element = Element::Pyro;
                ai.ignore_infusion = true;
            }
            let ap = sim.combat.circle_hit(PLAYER, sim.primary(), Some(pt(0.0, 0.9)), 4.0);
            sim.queue_attack(ai, ap, 0, 0, vec![]);
        };
        sim.queue_char_task(c, c, strike, CHARGE_HITMARK - windup);
        use Action::*;
        let h = CHARGE_HITMARK;
        let f = table(60, &[(Attack, 42), (Charge, 53), (Skill, 42), (Burst, 42), (Dash, h), (Jump, h), (Swap, 58)]);
        Ok(ActionInfo::new((f, windup), |_, a, (f, w)| f[a as usize] - w, 60 - windup, h - windup, AnimState::ChargeAttack))
    }

    fn fall(&self, sim: &mut Sim, c: usize, p: &Params, high: bool) -> KResult<ActionInfo> {
        falls::with(sim, c, p, high, |sim, ai| {
            if masked(sim, c) {
                ai.element = Element::Pyro;
                ai.ignore_infusion = true;
            }
            None
        })
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_skill() as usize;
        let [spike, cleave] = SKILL_HITMARKS;
        let mut ai = hit(c, "All is Ash (Spike)", tag::ELEMENTAL_ART, Element::Pyro, t::SKILL_SPIKE[lvl]);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        ai.icd_group = icd::GROUP_ARLECCHINO_ELEMENTAL_ART;
        let ap = sim.combat.circle_on_target(PLAYER, None, 0.5);
        sim.queue_attack(ai, ap, spike, spike, vec![]);

        let mut ai = hit(c, "All is Ash (Cleave)", tag::ELEMENTAL_ART, Element::Pyro, t::SKILL_FINAL[lvl]);
        ai.can_be_defense_halted = true;
        let particles = cb(c, |sim, a, &c| {
            if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
                sim.add_status(c, PARTICLE_ICD_KEY, 18, false);
                let d = sim.chars[c].particle_delay;
                sim.queue_particle("arlecchino", 5.0, Element::Pyro, d);
            }
        });
        let directive = cb(c, |sim, a, &c| {
            if let TargetRef::Enemy(e) = a.target {
                mark(sim, c, e);
            }
        });
        let ap = sim.combat.circle_on_target(sim.primary(), Some(pt(0.0, 4.5)), 6.0);
        sim.queue_attack(ai, ap, cleave, cleave, vec![particles, directive]);
        let limit = |sim: &mut Sim, &c: &usize| {
            sim.add_status(c, LIMIT_KEY, 35 * 60, true);
            st_of(sim, c).taken = 0.0;
        };
        sim.queue_char_task(c, c, limit, cleave + 1);
        sim.set_cd_with_delay(c, Action::Skill, 30 * 60, 16);
        sim.queue_char_task(c, c, |sim, &c| c6(sim, c), cleave);
        use Action::*;
        let f = table(77, &[(Attack, 70), (Charge, 65), (Burst, 70), (Dash, 72), (Jump, 73), (Swap, 60)]);
        Ok(abil_info(f, 60, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.queue_char_task(c, c, |sim, &c| absorb(sim, c), 22);
        sim.queue_char_task(c, c, |sim, &c| sim.reset_action_cooldown(c, Action::Skill), 107);
        let ai = hit(c, "Balemoon Rising", tag::ELEMENTAL_BURST, Element::Pyro, t::BURST[sim.chars[c].talent_burst() as usize]);
        let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 6.0)), 6.5);
        let strike = |sim: &mut Sim, (c, ai, ap): &(usize, crate::sim::combat::AttackInfo, AttackPattern)| {
            let mut ai = ai.clone();
            if sim.chars[*c].cons >= 6 {
                ai.flat_dmg += debt_of_atk(sim, *c) * 7.0;
            }
            sim.queue_attack(ai, ap.clone(), 0, 0, vec![]);
        };
        sim.queue_char_task(c, (c, ai, ap), strike, BURST_HITMARK);
        let heal = |sim: &mut Sim, &c: &usize| {
            let share = sim.chars[c].hp_debt * 1.5 + sim.char_total_atk(c) * 1.5 / sim.char_max_hp(c);
            sim.heal_self_through(c, share);
        };
        sim.queue_char_task(c, c, heal, 123);
        sim.set_cd_with_delay(c, Action::Burst, 15 * 60, 0);
        sim.consume_energy(c, 12);
        use Action::*;
        let f = table(146, &[(Attack, 113), (Charge, 124), (Dash, 111), (Jump, 113), (Swap, 145)]);
        Ok(abil_info(f, 111, AnimState::Burst))
    }

    fn takes_healing(&self) -> bool {
        false
    }

    fn next_queue_item_is_valid(&self, sim: &Sim, _c: usize, _k: usize, a: Action, _p: &Params) -> KResult<()> {
        let last = &sim.player.last_action;
        if last.typ == Action::Charge && last.param.get("early_cancel").is_some_and(|&x| x > 0) && !matches!(a, Action::Dash | Action::Jump) {
            return Err("only a dash or a jump can cancel her charged attack early".into());
        }
        // her charged attack needs no attack before it
        Ok(())
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" => 15,
            "yelan-n0" => 7,
            _ => 0,
        }
    }
}
