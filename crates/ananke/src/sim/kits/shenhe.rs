//! Shenhe (cryo, spear): her skill gives everyone quills that add a share of her ATK to cryo damage; her burst brings
//! a field that weakens the enemies against cryo and physical damage and strengthens the cryo damage of the character in it.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, queue_own_hit, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, AttackPattern, CbFn, Pos, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::react::MAX_CHARS;
use crate::sim::tables::{icd, shenhe as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Shenhe;

#[derive(Clone, Default)]
struct State {
    /// Quills left on every character.
    quills: [i32; MAX_CHARS],
    /// The press of the skill has yet to bring particles.
    particles: bool,
    /// C4: quills spent since the last skill.
    mantra: i32,
}

crate::canon_struct!(State { quills, particles, mantra });

const QUILL_KEY: &str = "shenhe-quill";
const HOLD_ICD_KEY: &str = "shenhe-hold-particle-icd";
const C2_KEY: &str = "shenhe-c2";
const C4_KEY: &str = "shenhe-c4";

const ATTACK_HITMARKS: [&[i32]; 5] = [&[14], &[17], &[19], &[14, 18], &[26]];
const CHARGE_HITMARK: i32 = 25;
const PRESS_HITMARK: i32 = 4;
const HOLD_HITMARK: i32 = 33;
const BURST_START: i32 = 47;
const BURST_HITMARK: i32 = 78;

fn attack_frames() -> [Frames; 5] {
    let f = |hit, all, a, n| set(normal_cancel(hit, all), a, n);
    [f(14, 23, Action::Charge, 22), f(17, 29, Action::Attack, 17), f(19, 33, Action::Attack, 32), f(18, 27, Action::Attack, 25), normal_cancel(26, 49)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 80.0;
    ch.normal_hit_num = 5;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.body = super::body("shenhe");
    ch.state = Box::new(State::default());
    if sim.chars[c].cons >= 1 {
        sim.set_num_charges(c, Action::Skill, 2);
    }
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

/// The strike of the skill: C4 turns the spent quills into damage.
fn strike(sim: &mut Sim, c: usize, mut ai: AttackInfo, ap: AttackPattern, done: Option<CbFn>) {
    let mut snap = sim.snapshot(c, &mut ai);
    let stacks = std::mem::take(&mut st_of(sim, c).mantra);
    if sim.status_active(c, C4_KEY) {
        snap.stats[st::DMGP] += 0.05 * stacks as f64;
        sim.delete_mod(c, C4_KEY);
    }
    sim.queue_attack_with_snap(ai, snap, ap, 0, vec![done]);
}

/// Quills for everyone, and the bonus of A4: to skills and bursts after a press, to normal, charged and plunging
/// attacks after a hold.
fn give_quills(sim: &mut Sim, c: usize, hold: bool) {
    let (n, dur) = if hold { (7, 900) } else { (5, 600) };
    for i in 0..sim.chars.len() {
        sim.add_status(i, QUILL_KEY, dur, true);
        st_of(sim, c).quills[i] = n;
    }
    if sim.chars[c].ascension < 4 {
        return;
    }
    for i in 0..sim.chars.len() {
        let m = if hold {
            Mod::attack("shenhe-a4-hold", dur, (), |_, ae, _, _| {
                matches!(ae.info.attack_tag, tag::NORMAL | tag::EXTRA | tag::PLUNGE).then(|| one_stat(st::DMGP, 0.15))
            })
        } else {
            Mod::attack("shenhe-a4-press", dur, (), |_, ae, _, _| {
                matches!(ae.info.attack_tag, tag::ELEMENTAL_ART | tag::ELEMENTAL_ART_HOLD | tag::ELEMENTAL_BURST).then(|| one_stat(st::DMGP, 0.15))
            })
        };
        sim.add_mod(i, m.hitlag());
    }
}

/// C4 counts a quill once the hit has landed.
fn c4_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, _, &c| {
        let on = sim.status_active(c, C4_KEY);
        let s = st_of(sim, c);
        s.mantra = if on { (s.mantra + 1).min(50) } else { 1 };
        sim.add_status(c, C4_KEY, 3600, true);
    })
}

fn quill_hook(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Hit { atk, .. } = a else { return };
    if atk.info.element != Element::Cryo {
        return;
    }
    let spends = match atk.info.attack_tag {
        tag::ELEMENTAL_ART | tag::ELEMENTAL_ART_HOLD | tag::ELEMENTAL_BURST | tag::PLUNGE => true,
        tag::NORMAL | tag::EXTRA => sim.chars[c].cons < 6,
        _ => return,
    };
    let who = atk.info.actor;
    if !sim.status_active(who, QUILL_KEY) || st_of(sim, c).quills[who] <= 0 {
        return;
    }
    if spends {
        st_of(sim, c).quills[who] -= 1;
    }
    atk.info.flat_dmg += sim.char_total_atk(c) * t::SKILLPP[sim.chars[c].talent_skill() as usize];
    if sim.chars[c].cons >= 4 {
        atk.callbacks.extend(c4_cb(c));
    }
}

/// The field touches those inside it.
fn field(sim: &mut Sim, (c, area): &(usize, AttackPattern)) {
    let c = *c;
    const DUR: i32 = 36;
    if sim.combat.player.within(area) {
        let active = sim.player.active;
        if sim.chars[c].ascension >= 1 {
            sim.add_mod(active, Mod::stat_const("shenhe-a1", DUR, Some(st::CRYOP), one_stat(st::CRYOP, 0.15)).hitlag());
        }
        if sim.chars[c].cons >= 2 {
            let m = Mod::attack(C2_KEY, DUR, (), |_, ae, _, _| (ae.info.element == Element::Cryo).then(|| one_stat(st::CD, 0.15)));
            sim.add_mod(active, m.hitlag());
        }
    }
    let by = -t::BURSTRESPP[sim.chars[c].talent_burst() as usize];
    for e in sim.combat.enemies_within(area) {
        sim.enemy_add_resist_mod(e, "shenhe-burst-shred-cryo", DUR, true, Element::Cryo, by);
        sim.enemy_add_resist_mod(e, "shenhe-burst-shred-phys", DUR, true, Element::Physical, by);
    }
}

impl Kit for Shenhe {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::EnemyHit, "shenhe-quill-hook", c, quill_hook);
        if sim.chars[c].cons >= 2 {
            sim.subscribe(Ev::SpecialReactionAttack, "shenhe-c2-on-stellar", (), |sim, a, _| {
                let Args::Hit { atk, .. } = a else { return };
                if tag::is_stellar_react(atk.info.attack_tag) && sim.status_active(atk.info.actor, C2_KEY) {
                    atk.snapshot.stats[st::CD] += 0.15;
                }
            });
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let lvl = sim.chars[c].talent_attack() as usize;
        for (i, &at) in ATTACK_HITMARKS[n].iter().enumerate() {
            // the first of the two hits of the fourth attack stops nothing
            let halt = if (n, i) == (3, 0) { 0.0 } else if n == 4 { 0.1 } else { 0.02 };
            let mut ai = melee_hit(c, n, if n == 3 { StrikeType::Spear } else { StrikeType::Slash }, t::ATTACK[n][i][lvl], halt);
            ai.can_be_defense_halted = halt > 0.0;
            let ap = match n {
                0 | 1 => sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, 0.5)), 2.5, 270.0),
                2 => sim.circle_on_player(Some(pt(0.0, 0.5)), 2.5),
                3 => sim.box_on_player(Some(pt(0.0, 0.0)), 2.2, 3.6),
                _ => sim.circle_on_player(Some(pt(0.0, 0.5)), 3.0),
            };
            queue_own_hit(sim, c, ai, ap, at, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], *ATTACK_HITMARKS[n].last().expect("a hit"));
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Charge", tag::EXTRA, Element::Physical, t::CHARGED[sim.chars[c].talent_attack() as usize]);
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
        let f = table(81, &[(Attack, 48), (Skill, 49), (Burst, 49), (Dash, h), (Jump, h), (Swap, 46)]);
        Ok(abil_info(f, h, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        let lvl = sim.chars[c].talent_skill() as usize;
        if p.get("hold").is_some_and(|&x| x != 0) {
            let mut ai = hit(c, "Spring Spirit Summoning (Hold)", tag::ELEMENTAL_ART, Element::Cryo, t::SKILL_HOLD[lvl]);
            ai.strike_type = StrikeType::Slash;
            ai.durability = 50.0;
            let land = |sim: &mut Sim, (c, ai): &(usize, AttackInfo)| {
                let particles = cb(*c, |sim, a, &c| {
                    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, HOLD_ICD_KEY) {
                        sim.add_status(c, HOLD_ICD_KEY, 30, true);
                        let d = sim.chars[c].particle_delay;
                        sim.queue_particle("shenhe", 4.0, Element::Cryo, d);
                    }
                });
                let ap = sim.circle_on_player(Some(pt(0.0, 1.5)), 4.0);
                strike(sim, *c, ai.clone(), ap, particles);
            };
            sim.add_task((c, ai), land, HOLD_HITMARK);
            sim.add_task(c, |sim, &c| give_quills(sim, c, true), 32);
            sim.set_cd_with_delay(c, Skill, 900, 32);
            let f = table(78, &[(Attack, 45), (Skill, 45), (Burst, 45), (Dash, 38), (Jump, 39), (Swap, 44)]);
            return Ok(abil_info(f, 38, AnimState::Skill));
        }
        let mut ai = hit(c, "Spring Spirit Summoning (Press)", tag::ELEMENTAL_ART, Element::Cryo, t::SKILL_PRESS[lvl]);
        ai.strike_type = StrikeType::Spear;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        ai.is_deployable = true;
        let land = |sim: &mut Sim, (c, ai): &(usize, AttackInfo)| {
            st_of(sim, *c).particles = true;
            let particles = cb(*c, |sim, a, &c| {
                if a.target.kind() == TargetKind::Enemy && std::mem::take(&mut st_of(sim, c).particles) {
                    let d = sim.chars[c].particle_delay;
                    sim.queue_particle("shenhe", 3.0, Element::Cryo, d);
                }
            });
            let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.8);
            strike(sim, *c, ai.clone(), ap, particles);
        };
        sim.add_task((c, ai), land, PRESS_HITMARK);
        sim.add_task(c, |sim, &c| give_quills(sim, c, false), 3);
        sim.set_cd_with_delay(c, Skill, 600, 2);
        let f = table(38, &[(Attack, 27), (Skill, 27), (Burst, 27), (Dash, 21), (Jump, 21), (Swap, 27)]);
        Ok(abil_info(f, 21, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_burst() as usize;
        let mut ai = hit(c, "Divine Maiden's Deliverance (Initial)", tag::ELEMENTAL_BURST, Element::Cryo, t::BURST[lvl]);
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 250.0;
        let area = sim.circle_on_player(Some(pt(0.0, 2.0)), 8.0);
        let at = Pos::Point(area.shape.pos());
        let ap = sim.combat.circle_on_target_fan(at, None, 8.0, 120.0);
        sim.queue_attack(ai, ap, BURST_HITMARK, BURST_HITMARK, vec![]);

        let (count, dur) = if sim.chars[c].cons >= 2 { (9, 1080) } else { (6, 720) };
        sim.add_status(c, "shenheburst", dur, false);
        let mut ai = hit(c, "Divine Maiden's Deliverance (DoT)", tag::ELEMENTAL_BURST, Element::Cryo, t::BURSTDOT[lvl]);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        let ap = sim.combat.circle_on_target(at, None, 7.0);
        // the stats of all the later hits are taken here, before A1 begins
        let waves = |sim: &mut Sim, (c, count, ai, ap): &(usize, i32, AttackInfo, AttackPattern)| {
            let mut ai = ai.clone();
            let snap = sim.snapshot(*c, &mut ai);
            for i in 0..*count {
                let h = 82 + i * 117;
                for h in [h, h + 30 + 2 * (i % 3)] {
                    sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap.clone(), h, vec![]);
                }
            }
        };
        sim.add_task((c, count, ai, ap), waves, BURST_START);
        for i in (BURST_START..BURST_START + dur).step_by(18) {
            sim.add_task((c, area.clone()), field, i);
        }
        sim.set_cd(c, Action::Burst, 1200);
        sim.consume_energy(c, 4);
        use Action::*;
        let f = table(100, &[(Attack, 99), (Dash, 78), (Jump, 79), (Walk, 98), (Swap, 98)]);
        Ok(abil_info(f, 78, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 12 } else { 0 }
    }
}
