//! Jean (anemo, sword): her normal attacks and her field heal, and the field swirls what is on the character in it.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, set, table};
use crate::num::{Num, num};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackEvent, AttackPattern, cb};
use crate::sim::event::Ev;
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, jean as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag, total_atk, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Jean;

/// The attack that A1 has already rolled for: one roll however many enemies it hits.
#[derive(Clone, Default)]
struct State {
    rolled: i32,
}

crate::canon_struct!(State {} time { rolled });

const PARTICLE_ICD_KEY: &str = "jean-base-particle-icd";
const EXTRA_ICD_KEY: &str = "jean-extra-particle-icd";

const ATTACK_HITMARKS: [i32; 5] = [13, 6, 17, 37, 25];

fn attack_frames() -> [Frames; 5] {
    let f = |hit, all, attack| set(normal_cancel(hit, all), Action::Attack, attack);
    [f(13, 25, 22), f(6, 20, 14), f(17, 31, 28), f(37, 49, 44), normal_cancel(25, 68)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 80.0;
    ch.normal_hit_num = 5;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("jean");
    ch.state = Box::new(State { rolled: -1 });
    Ok(())
}

/// A1: half of her normal attacks heal everyone.
fn a1(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    let src = a.atk.source_frame;
    if a.target.kind() != TargetKind::Enemy || std::mem::replace(&mut sim.kit_state::<State>(c).rolled, src) == src {
        return;
    }
    if sim.roll("jean-a1", 0.5) {
        sim.heal_all(c, total_atk(&a.atk.snapshot.stats) * 0.15);
    }
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() != TargetKind::Enemy {
        return;
    }
    let d = sim.chars[c].particle_delay;
    if !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 18, true);
        sim.queue_particle("jean", 2.0, Element::Anemo, d);
    }
}

fn extra_particle(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() != TargetKind::Enemy || sim.status_active(c, EXTRA_ICD_KEY) {
        return;
    }
    sim.add_status(c, EXTRA_ICD_KEY, 60, true);
    if sim.roll("jean-particles", 0.67) {
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("jean", 1.0, Element::Anemo, d);
    }
}

/// C4: enemies in the field lose anemo resistance.
fn c4(sim: &mut Sim, (c, area): &(usize, AttackPattern)) {
    if sim.chars[*c].cons >= 4 {
        for e in sim.combat.enemies_within(area) {
            sim.enemy_add_resist_mod(e, "jean-c4", 72, true, Element::Anemo, -0.4);
        }
    }
}

/// Every second the field heals the character in it and swirls what is on them.
fn field(sim: &mut Sim, (c, area, amount, bonus): &(usize, AttackPattern, Num, Num)) {
    if sim.combat.player.will_land(area) {
        sim.heal_with(*c, sim.player.active, *amount, *bonus);
        if sim.combat.player_aura.any() {
            let info = hit(*c, "Dandelion Breeze (Self Swirl)", tag::NONE, Element::Anemo, 0.0);
            let pattern = sim.combat.single_target(sim.combat.player.key);
            let snapshot = crate::sim::combat::Snapshot { stats: zero_stats(), char_lvl: 0, source_frame: sim.f };
            let mut atk = AttackEvent { info, pattern, snapshot, source_frame: sim.f, callbacks: vec![], reacted: false };
            sim.react(TargetRef::Player, &mut atk);
        }
    }
    c4(sim, &(*c, area.clone()));
}

impl Kit for Jean {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].cons >= 2 {
            sim.subscribe(Ev::ParticleReceived, "jean-c2", c, |sim, _, &c| {
                if sim.player.active == c {
                    for i in 0..sim.chars.len() {
                        sim.add_mod(i, Mod::stat_const("jean-c2", 900, Some(st::ATKSPD), one_stat(st::ATKSPD, 0.15)).hitlag());
                    }
                }
            });
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let h = ATTACK_HITMARKS[n];
        let ai = melee_hit(c, n, StrikeType::Slash, t::AUTO[n][sim.chars[c].talent_attack() as usize], [0.03, 0.03, 0.06, 0.06, 0.1][n]);
        let ap = sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, [1.5, -0.5, -1.0, 0.6, 0.6][n])), [1.5, 2.2, 2.8, 1.6, 1.6][n], [360.0, 150.0, 30.0, 360.0, 360.0][n]);
        let heals = if sim.chars[c].ascension >= 1 { cb(c, a1) } else { None };
        sim.queue_attack(ai, ap, h, h, vec![heals]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        const HITMARK: i32 = 36;
        let mut ai = hit(c, "Charge", tag::EXTRA, Element::Physical, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        ai.strike_type = StrikeType::Slash;
        let ap = sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, 1.0)), 1.8, 160.0);
        sim.queue_attack(ai, ap, HITMARK, HITMARK, vec![]);
        use Action::*;
        Ok(abil_info(table(57, &[(Burst, 56), (Dash, HITMARK), (Jump, HITMARK), (Swap, 39)]), HITMARK, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let hold = p.get("hold").copied().unwrap_or(0).min(300) as i32;
        let hitmark = 21 + hold;
        let mut ai = hit(c, "Gale Blade", tag::ELEMENTAL_ART, Element::Anemo, t::SKILL[sim.chars[c].talent_skill() as usize]);
        ai.durability = 50.0;
        let mut snap = sim.snapshot(c, &mut ai);
        if sim.chars[c].cons >= 1 && hold >= 60 {
            snap.stats[st::DMGP] += num(0.4);
        }
        let ap = sim.box_on_player(None, 4.0, 4.1);
        sim.queue_attack_with_snap(ai, snap, ap, hitmark, vec![cb(c, particles), cb(c, extra_particle)]);
        sim.set_cd_with_delay(c, Action::Skill, 360, hitmark - 2);
        use Action::*;
        let f = table(46, &[(Dash, 28), (Jump, 28), (Swap, 45)]).map(|x| x + hold);
        Ok(abil_info(f, 28 + hold, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        const START: i32 = 40;
        const DUR: i32 = 600;
        // how many times the enemy walks into the field or out of it
        let enters = p.get("enter").copied().unwrap_or(1).max(1) as i32;
        let every = p.get("enter_delay").map_or(DUR / enters, |&d| d as i32);
        let l = sim.chars[c].talent_burst() as usize;
        let mut ai = hit(c, "Dandelion Breeze", tag::ELEMENTAL_BURST, Element::Anemo, t::BURST[l]);
        ai.durability = 50.0;
        let snap = sim.snapshot(c, &mut ai);
        let area = sim.circle_on_player(None, 6.0);
        sim.queue_attack_with_snap(ai.clone(), snap.clone(), area.clone(), START + 15, vec![]);
        ai.abil = "Dandelion Breeze (In/Out)".into();
        ai.mult = num(t::BURST_ENTER[l]);
        let edge = sim.combat.circle_on_target(sim.primary(), None, 6.0);
        for h in (0..enters).map(|i| START + i * every).chain([START + DUR]) {
            sim.queue_attack_with_snap(ai.clone(), snap.clone(), edge.clone(), h, vec![]);
        }
        let (atk, bonus) = (total_atk(&snap.stats), snap.stats[st::HEAL]);
        let first = atk * t::BURST_INITIAL_HEAL_PER[l] + t::BURST_INITIAL_HEAL_FLAT[l];
        let dot = atk * t::BURST_DOT_HEAL_PER[l] + t::BURST_DOT_HEAL_FLAT[l];
        sim.add_task((c, first, bonus), |sim, &(c, amount, bonus)| sim.heal_all_with(c, amount, bonus), START);
        sim.add_task((c, area.clone()), c4, START - 1);
        for f in (100..=DUR + START).step_by(60) {
            sim.add_task((c, area.clone(), dot, bonus), field, f);
        }
        sim.consume_energy(c, 41);
        sim.set_cd_with_delay(c, Action::Burst, 1200, 38);
        if sim.chars[c].ascension >= 4 {
            sim.add_task(c, |sim, &c| sim.add_energy(c, "jean-a4", 16.0), START + 1);
        }
        use Action::*;
        Ok(abil_info(table(90, &[(Attack, 88), (Skill, 89), (Swap, 88)]), 88, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 6 } else { 0 }
    }
}
