//! Beidou (electro, claymore): while her burst lasts, hits of the active character call lightning that jumps between enemies.
//! Nobody attacks the characters, so the bonus of her counter is only taken when the rotation asks for it.

use std::collections::BTreeMap;

use super::{abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, table};
use crate::num::num;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackInfo, Pos, Snapshot, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::shield::{Shield, ShieldType};
use crate::sim::tables::{beidou as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Beidou;

/// The lightning of the last burst with the stats it was cast with.
#[derive(Clone, Default)]
struct State {
    bolt: Option<(AttackInfo, Snapshot)>,
}

crate::canon_struct!(State { bolt });

const BURST_KEY: &str = "beidouburst";
const BURST_ICD_KEY: &str = "beidou-burst-icd";
const PARTICLE_ICD_KEY: &str = "beidou-particle-icd";
const C4_KEY: &str = "beidou-c4";
const BURST_DUR: i32 = 900;

const ATTACK_HITMARKS: [i32; 5] = [23, 22, 45, 25, 43];

fn attack_frames() -> [Frames; 5] {
    [normal_cancel(23, 31), normal_cancel(22, 36), normal_cancel(45, 54), normal_cancel(25, 36), normal_cancel(43, 96)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 80.0;
    ch.normal_hit_num = 5;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("beidou");
    ch.state = Box::new(State::default());
    Ok(())
}

/// Jump number `n` of the lightning to an enemy.
fn strike(sim: &mut Sim, c: usize, key: i32, n: i32) {
    let Some((ai, snap)) = sim.kit_state::<State>(c).bolt.clone() else { return };
    let last = if sim.chars[c].cons >= 2 { 5 } else { 3 };
    let next = if n < last { cb((c, n), jump) } else { None };
    let ap = sim.combat.single_target(key);
    sim.queue_attack_with_snap(ai, snap, ap, 1, vec![next]);
}

fn jump(sim: &mut Sim, a: &AttackCb<'_>, &(c, n): &(usize, i32)) {
    let TargetRef::Enemy(at) = a.target else { return };
    let near = sim.combat.circle_on_target(Pos::Target(a.target), None, 8.0);
    let others: Vec<usize> = sim.combat.enemies_within(&near).into_iter().filter(|&i| i != at).collect();
    if !others.is_empty() {
        let e = others[sim.roll_intn(others.len())];
        strike(sim, c, sim.combat.enemies[e].base.key, n + 1);
    }
}

fn on_damage(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Damage { target: TargetRef::Enemy(e), atk, .. } = a else { return };
    if !matches!(atk.info.attack_tag, tag::NORMAL | tag::EXTRA) || atk.info.actor != sim.player.active {
        return;
    }
    if sim.status_active(c, BURST_KEY) && !sim.status_active(c, BURST_ICD_KEY) {
        strike(sim, c, sim.combat.enemies[*e].base.key, 1);
        sim.add_status(c, BURST_ICD_KEY, 60, false);
    }
}

/// C4: after she is hurt, her normal attacks also strike with electro.
fn c4(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    let TargetRef::Enemy(e) = a.target else { return };
    if sim.status_active(c, C4_KEY) {
        let mut ai = hit(c, "Stunning Revenge (C4)", tag::NONE, Element::Electro, 0.2);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        let ap = sim.combat.single_target(sim.combat.enemies[e].base.key);
        sim.queue_attack(ai, ap, 0, 1, vec![]);
    }
}

impl Kit for Beidou {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::EnemyDamage, "beidou-burst", c, on_damage);
        if sim.chars[c].cons >= 4 {
            sim.subscribe(Ev::PlayerHpDrain, C4_KEY, c, |sim, a, &c| {
                if matches!(a, Args::Drain { external: true, .. }) && sim.player.active == c {
                    sim.add_status(c, C4_KEY, 600, true);
                }
            });
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let mut ai = melee_hit(c, n, StrikeType::Blunt, t::ATTACK[n][sim.chars[c].talent_attack() as usize], [0.09, 0.12, 0.09, 0.09, 0.12][n]);
        ai.poise_dmg = [85.67, 85.33, 106.37, 104.19, 135.12][n];
        let ap = match n {
            1 => sim.box_on_player(Some(pt(0.0, 0.0)), 2.0, 2.5),
            4 => sim.box_on_player(Some(pt(0.0, -0.5)), 2.0, 3.0),
            _ => sim.combat.circle_on_target_fan(super::PLAYER, Some(pt(0.0, [0.5, 0.0, 1.0, 1.0][n])), 2.0, if n == 2 { 360.0 } else { 270.0 }),
        };
        let h = ATTACK_HITMARKS[n];
        let c4 = if sim.chars[c].cons >= 4 { cb(c, c4) } else { None };
        sim.queue_attack(ai, ap, h, h, vec![c4]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        const HITMARK: i32 = 23;
        // how many hits the shield has taken
        let n = p.get("counter").copied().unwrap_or(0).clamp(0, 2) as usize;
        if n == 2 && sim.chars[c].ascension >= 4 {
            let dmg = Mod::attack("beidou-a4-dmg", 600, (), |_, a, _, _| matches!(a.info.attack_tag, tag::NORMAL | tag::EXTRA).then(|| one_stat(st::DMGP, 0.15)));
            sim.add_mod(c, dmg.hitlag());
            sim.add_mod(c, Mod::stat_const("beidou-a4-atkspd", 600, Some(st::ATKSPD), one_stat(st::ATKSPD, 0.15)).hitlag());
        }
        let l = sim.chars[c].talent_skill() as usize;
        let abil = if n > 0 { format!("Tidecaller (Level {n})") } else { "Tidecaller".into() };
        let mut ai = hit(c, abil, tag::ELEMENTAL_ART, Element::Electro, t::SKILLBASE[l] + t::SKILLBONUS[l] * n as f64);
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 100.0 * (n + 1) as f64;
        ai.durability = 50.0;
        ai.hitlag_factor = 0.01;
        ai.hitlag_halt_frames = [0.09, 0.09, 0.15][n] * 60.0;
        ai.can_be_defense_halted = true;
        let particles = cb((c, n), |sim, a, &(c, n)| {
            if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
                sim.add_status(c, PARTICLE_ICD_KEY, 24, true);
                let d = sim.chars[c].particle_delay;
                sim.queue_particle("beidou", 2.0 + n as f64, Element::Electro, d);
            }
        });
        let ap = sim.circle_on_player(None, [6.0, 7.0, 8.0][n]);
        sim.queue_attack(ai, ap, HITMARK, HITMARK, vec![particles]);
        let hp = sim.char_max_hp(c) * t::SHIELD_PER[l] + t::SHIELD_BASE[l];
        let (src, name) = (sim.f, "Tidecaller (Shield)");
        sim.add_shield(Shield { owner: c, target: c as i32, typ: ShieldType::BeidouThunderShield, name, src, ele: Element::Electro, hp, em_bonus: num(0.0), expires: src + HITMARK });
        sim.set_cd_with_delay(c, Action::Skill, 450, 4);
        use Action::*;
        Ok(abil_info(table(45, &[(Attack, 44), (Dash, 24), (Jump, 24), (Swap, 44)]), 24, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        const HITMARK: i32 = 28;
        let l = sim.chars[c].talent_burst() as usize;
        let mut ai = hit(c, "Stormbreaker (Initial)", tag::ELEMENTAL_BURST, Element::Electro, t::BURSTONHIT[l]);
        ai.durability = 100.0;
        ai.hitlag_factor = 0.01;
        ai.hitlag_halt_frames = 6.0;
        let ap = sim.circle_on_player(None, 4.0);
        sim.queue_attack(ai, ap, HITMARK, HITMARK, vec![]);
        sim.add_status(c, BURST_KEY, BURST_DUR, false);
        let mut bolt = hit(c, "Stormbreaker (Bounce)", tag::ELEMENTAL_BURST, Element::Electro, t::BURSTPROC[l]);
        bolt.icd_tag = icd::TAG_ELEMENTAL_BURST;
        let snap = sim.snapshot(c, &mut bolt);
        sim.kit_state::<State>(c).bolt = Some((bolt, snap));
        let cons = sim.chars[c].cons;
        if cons >= 1 {
            let (src, name, hp) = (sim.f, "Sea Beast's Scourge (Shield)", sim.char_max_hp(c) * 0.16);
            sim.add_shield(Shield { owner: c, target: -1, typ: ShieldType::BeidouC1, name, src, ele: Element::Electro, hp, em_bonus: num(0.0), expires: src + BURST_DUR });
        }
        if cons >= 6 {
            let weaken = |sim: &mut Sim, _: &()| {
                let near = sim.circle_on_player(None, 5.0);
                for e in sim.combat.enemies_within(&near) {
                    sim.enemy_add_resist_mod(e, "beidouc6", 90, true, Element::Electro, -0.15);
                }
            };
            for i in (30..=BURST_DUR).step_by(30) {
                sim.add_task((), weaken, i);
            }
        }
        sim.consume_energy(c, 6);
        sim.set_cd(c, Action::Burst, 1200);
        use Action::*;
        Ok(abil_info(table(58, &[(Attack, 55), (Dash, 48), (Jump, 48), (Swap, 46)]), 46, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 22 } else { 0 }
    }
}
