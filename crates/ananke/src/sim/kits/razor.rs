//! Razor (electro, claymore): in his burst the wolf strikes with every normal attack; the skill collects sigils, and the
//! held skill or the burst turns them into energy. Charged and plunging attacks are not here, as in gcsim.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, table};
use crate::num::num;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, CbFn, Pos, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, razor as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Razor;

#[derive(Clone, Default)]
struct State {
    sigils: i32,
    /// The attacks that have already called the wolf and given a sigil.
    howled: i32,
    marked: i32,
}

crate::canon_struct!(State { sigils } time { howled, marked });

const SIGIL_KEY: &str = "razor-sigil";
const BURST_KEY: &str = "razor-q";
const SURGE_ICD_KEY: &str = "razor-hexerei-icd";
const C6_ICD_KEY: &str = "razor-c6-icd";

const ATTACK_HITMARKS: [i32; 4] = [25, 16, 13, 38];

fn attack_frames() -> [Frames; 4] {
    [normal_cancel(25, 45), normal_cancel(16, 33), normal_cancel(13, 47), normal_cancel(38, 116)]
}

pub fn new(sim: &mut Sim, c: usize, p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 80.0;
    ch.normal_hit_num = 4;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.is_hexerei = super::hexerei(p);
    ch.body = super::body("razor");
    ch.state = Box::new(State { howled: -1, marked: -1, ..State::default() });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

// --- sigils ---

/// A hit on an enemy gives a sigil: up to three, each is a fifth of energy recharge.
fn add_sigil(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    let src = a.atk.source_frame;
    if a.target.kind() != TargetKind::Enemy || std::mem::replace(&mut st_of(sim, c).marked, src) == src {
        return;
    }
    let more = if sim.chars[c].is_hexerei && sim.chars[c].cons >= 6 { 3 } else { 1 };
    let had = if sim.status_active(c, SIGIL_KEY) { st_of(sim, c).sigils } else { 0 };
    if had + more > 3 {
        surge(sim, c);
    }
    let n = (had + more).min(3);
    st_of(sim, c).sigils = n;
    sim.add_mod(c, Mod::stat_const(SIGIL_KEY, 1080, Some(st::ER), one_stat(st::ER, n as f64 * 0.2)));
}

/// With another hexerei hero sigils over the limit call lightning, while the wolf is there.
fn surge(sim: &mut Sim, c: usize) {
    if !sim.chars[c].is_hexerei || sim.hexerei_count() < 2 || !sim.status_active(c, BURST_KEY) || sim.status_active(c, SURGE_ICD_KEY) {
        return;
    }
    c6_crit(sim, c);
    let ai = hit(c, "Surge of Lightning", tag::NONE, Element::Electro, 1.5);
    let ap = sim.circle_on_player(Some(pt(0.0, 2.0)), 5.0);
    sim.add_status(c, SURGE_ICD_KEY, 134, false);
    sim.queue_attack(ai, ap, 0, 37, vec![]);
    sim.add_task(c, |sim, &c| sim.add_energy(c, "razor-surge-of-lightning", 7.0), 74);
}

fn spend_sigils(sim: &mut Sim, &c: &usize) {
    let n = std::mem::take(&mut st_of(sim, c).sigils);
    if n > 0 && sim.status_active(c, SIGIL_KEY) {
        sim.add_energy(c, "razor", n as f64 * 5.0);
        c6_crit(sim, c);
        sim.delete_mod(c, SIGIL_KEY);
    }
}

fn c6_crit(sim: &mut Sim, c: usize) {
    if sim.chars[c].is_hexerei && sim.chars[c].cons >= 6 {
        let mut m = zero_stats();
        m[st::CR] = num(0.1);
        m[st::CD] = num(0.5);
        sim.add_mod(c, Mod::stat_const("razor-hexerei-c6-buff", 900, None, m));
    }
}

// --- normal attacks ---

fn wolf(sim: &mut Sim, a: &AttackCb<'_>, &(c, n): &(usize, usize)) {
    let src = a.atk.source_frame;
    if std::mem::replace(&mut st_of(sim, c).howled, src) == src {
        return;
    }
    let mult = a.atk.info.mult * t::WOLF_DMG[sim.chars[c].talent_burst() as usize];
    let mut ai = hit(c, format!("The Wolf Within {n}"), tag::ELEMENTAL_BURST, Element::Electro, 0.0);
    ai.mult = mult;
    ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
    ai.strike_type = StrikeType::Slash;
    if sim.chars[c].is_hexerei {
        ai.flat_dmg = sim.char_total_atk(c) * 0.7;
    }
    let ap = match n {
        1 => sim.box_on_player(Some(pt(0.0, 0.5)), 3.4, 3.4),
        3 => sim.circle_on_player(Some(pt(0.0, 1.8)), 2.4),
        _ => sim.circle_on_player(Some(pt(0.0, 1.0)), 2.4),
    };
    sim.queue_attack(ai, ap, 1, 1, vec![]);
}

/// C6: once in ten seconds a normal attack calls lightning, and outside of the burst it gives a sigil.
fn c6(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() != TargetKind::Enemy || sim.status_active(c, C6_ICD_KEY) {
        return;
    }
    sim.add_status(c, C6_ICD_KEY, 600, true);
    let ai = hit(c, "Lupus Fulguris", tag::NONE, Element::Electro, 1.0);
    let ap = sim.combat.circle_hit(PLAYER, Pos::Target(a.target), Some(pt(0.0, 0.7)), 1.5);
    let sigil = cb(c, |sim, a, &c| {
        if !sim.status_active(c, BURST_KEY) {
            add_sigil(sim, a, &c);
        }
    });
    sim.queue_attack(ai, ap, 1, 1, vec![sigil]);
}

/// Particles come only outside of the burst.
fn particles(sim: &Sim, c: usize, held: bool) -> Option<CbFn> {
    if sim.status_active(c, BURST_KEY) {
        return None;
    }
    cb((c, held), |sim, a, &(c, held)| {
        let (key, n) = if held { ("razor-hold-particle-icd", 4.0) } else { ("razor-press-particle-icd", 3.0) };
        if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, key) {
            sim.add_status(c, key, 60, true);
            let d = sim.chars[c].particle_delay;
            sim.queue_particle("razor", n, Element::Electro, d);
        }
    })
}

/// C2: an enemy with less than 30 % HP.
fn weak(sim: &Sim, target: TargetRef) -> bool {
    matches!(target, TargetRef::Enemy(e) if sim.combat.enemies[e].hp / sim.combat.enemies[e].max_hp < 0.3)
}

impl Kit for Razor {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::CharacterSwap, "razor-burst-clear", c, |sim, a, &c| {
            if matches!(a, Args::Swap { prev, .. } if *prev == c) {
                sim.delete_mod(c, BURST_KEY);
            }
        });
        if sim.chars[c].ascension >= 4 {
            let half = sim.chars[c].energy_max * 0.5;
            let m = Mod::stat("razor-a4", -1, Some(st::ER), (c, half), |sim, &(c, half)| {
                let share = sim.energy_below_share(c, half);
                (share > 0.0).then(|| one_stat(st::ER, 0.3 * share))
            });
            sim.add_mod(c, m);
        }
        sim.player.dash_stam_mods.retain(|m| m.0 != "utility-dash");
        sim.player.dash_stam_mods.push(("utility-dash".into(), -1, -0.2));
        if sim.chars[c].cons >= 1 {
            sim.subscribe(Ev::ParticleReceived, "razor-c1", c, |sim, _, &c| {
                if sim.player.active == c {
                    sim.add_mod(c, Mod::stat_const("razor-c1", 480, Some(st::DMGP), one_stat(st::DMGP, 0.1)).hitlag());
                }
            });
        }
        if sim.chars[c].cons >= 2 && sim.flags.damage_mode {
            sim.add_mod(c, Mod::attack("razor-c2", -1, (), |sim, _, target, _| weak(sim, target).then(|| one_stat(st::CR, 0.1))));
            sim.subscribe(Ev::SpecialReactionAttack, "razor-c2-on-special-reaction", (), |sim, a, _| {
                if let Args::Hit { target, atk } = a
                    && weak(sim, *target)
                {
                    atk.snapshot.stats[st::CR] += 0.1;
                }
            });
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let mut ai = melee_hit(c, n, StrikeType::Blunt, t::ATTACK[n][sim.chars[c].talent_attack() as usize], [0.1, 0.1, 0.1, 0.15][n]);
        ai.poise_dmg = [112.93, 97.29, 121.67, 160.19][n];
        ai.hitlag_factor = if n == 2 { 0.05 } else { 0.01 };
        let ap = match n {
            1 => sim.box_on_player(Some(pt(0.0, 0.5)), 3.2, 3.0),
            3 => sim.circle_on_player(Some(pt(0.0, 1.8)), 2.0),
            _ => sim.circle_on_player(Some(pt(0.0, 1.0)), 2.0),
        };
        let cbs = vec![
            if sim.status_active(c, BURST_KEY) { cb((c, n), wolf) } else { None },
            if sim.chars[c].cons >= 6 { cb(c, c6) } else { None },
        ];
        let h = ATTACK_HITMARKS[n];
        sim.queue_attack(ai, ap, h, h, cbs);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        let wild = sim.status_active(c, BURST_KEY);
        let l = sim.chars[c].talent_skill() as usize;
        // A1: 18 % sooner
        let cd = |sec: f64, sim: &Sim| (sec * 60.0 * if sim.chars[c].ascension >= 1 { 0.82 } else { 1.0 }) as i32;
        if p.get("hold").is_some_and(|&x| x > 0) {
            let mut ai = hit(c, "Claw and Thunder (Hold)", tag::ELEMENTAL_ART, Element::Electro, t::SKILL_HOLD[l]);
            ai.strike_type = StrikeType::Blunt;
            ai.poise_dmg = 300.0;
            let ap = sim.circle_on_player(None, 5.0);
            let cbs = vec![particles(sim, c, true)];
            sim.queue_attack(ai, ap, 55, 55, cbs);
            sim.add_task(c, spend_sigils, 55);
            sim.set_cd_with_delay(c, Skill, cd(10.0, sim), 52);
            let f = if wild {
                table(96, &[(Dash, 53), (Jump, 52), (Swap, 88)])
            } else {
                table(103, &[(Attack, 102), (Dash, 52), (Jump, 52), (Swap, 91)])
            };
            return Ok(abil_info(f, 52, AnimState::Skill));
        }
        let mut ai = hit(c, "Claw and Thunder (Press)", tag::ELEMENTAL_ART, Element::Electro, t::SKILL_PRESS[l]);
        ai.strike_type = StrikeType::Slash;
        ai.hitlag_halt_frames = 0.1 * 60.0;
        ai.hitlag_factor = 0.03;
        ai.can_be_defense_halted = true;
        let c4 = if sim.chars[c].cons >= 4 {
            cb((), |sim, a, _| {
                if let TargetRef::Enemy(e) = a.target {
                    sim.enemy_add_def_mod(e, "razor-c4", 420, true, -0.15);
                }
            })
        } else {
            None
        };
        let ap = sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, 1.0)), if wild { 3.0 } else { 2.4 }, 240.0);
        let (h, late) = if wild { (33, 1) } else { (32, 0) };
        let cbs = vec![particles(sim, c, false), c4, cb(c, add_sigil)];
        sim.queue_attack(ai, ap, h, h, cbs);
        sim.set_cd_with_delay(c, Skill, cd(6.0, sim), 30 + late);
        let f = if wild { table(76, &[(Dash, 32), (Jump, 32), (Swap, 75)]) } else { table(74, &[(Attack, 70), (Burst, 69), (Dash, 31), (Jump, 31)]) };
        Ok(abil_info(f, 31 + late, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let l = sim.chars[c].talent_burst() as usize;
        let begin = |sim: &mut Sim, &(c, speed): &(usize, f64)| {
            if sim.chars[c].ascension >= 1 {
                sim.reset_action_cooldown(c, Action::Skill);
            }
            sim.add_mod(c, Mod::stat_const(BURST_KEY, 900, Some(st::ATKSPD), one_stat(st::ATKSPD, speed)).hitlag());
        };
        sim.add_task((c, t::BURST_A_T_K_SPEED[l]), begin, 32);
        let mut ai = hit(c, "Lightning Fang", tag::ELEMENTAL_BURST, Element::Electro, t::BURST_DMG[l]);
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 51.75;
        ai.durability = 50.0;
        let ap = sim.circle_on_player(None, 5.0);
        sim.queue_attack(ai, ap, 32, 32, vec![]);
        sim.set_cd(c, Action::Burst, 1200);
        sim.consume_energy(c, 6);
        sim.add_task(c, spend_sigils, 7);
        use Action::*;
        Ok(abil_info(table(74, &[(Attack, 73), (Dash, 58), (Jump, 57), (Swap, 63)]), 32, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 18 } else { 0 }
    }
}
