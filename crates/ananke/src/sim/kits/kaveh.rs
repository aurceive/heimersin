//! Kaveh (dendro, claymore): his skill, and C6, burst the dendro cores around at once, and his burst makes blooms of the
//! whole party stronger. Charged and plunging attacks are not here: gcsim has only a plunge with Xianyun.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, set, table};
use crate::num::num;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, AttackPattern, GadgetTyp, Pos, Snapshot, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::tables::kaveh as t;
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Kaveh;

#[derive(Clone, Default)]
struct State {
    /// A4: hits in the burst, each gives elemental mastery.
    craft: i32,
}

crate::canon_struct!(State { craft });

const BURST_KEY: &str = "kaveh-q";
const BLOOM_KEY: &str = "kaveh-q-dmg-bonus";
const A4_KEY: &str = "kaveh-a4";
const C2_KEY: &str = "kaveh-c2";
const BURST_DUR: i32 = 720;

const ATTACK_HITMARKS: [i32; 4] = [27, 22, 33, 40];

fn attack_frames() -> [Frames; 4] {
    let f = |hit, all, a| set(normal_cancel(hit, all), Action::Attack, a);
    [f(27, 44, 35), f(22, 45, 35), f(33, 56, 42), f(40, 81, 67)]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 80.0;
    ch.normal_hit_num = 4;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("kaveh");
    ch.state = Box::new(State::default());
    Ok(())
}

/// Dendro cores in the area burst on the next frame.
fn burst_cores(sim: &mut Sim, area: &AttackPattern) {
    for g in sim.combat.gadgets.iter_mut().flatten() {
        if g.typ == GadgetTyp::DendroCore && g.base.will_land(area) {
            g.duration = 1;
        }
    }
}

/// His own normal, charged or plunging hit.
fn own_blow(c: usize, a: &AttackInfo) -> bool {
    a.actor == c && matches!(a.attack_tag, tag::NORMAL | tag::EXTRA | tag::PLUNGE)
}

fn c6(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    const ICD: &str = "kaveh-c6-icd";
    let Args::Hit { target, atk } = a else { return };
    if !own_blow(c, &atk.info) || target.kind() != TargetKind::Enemy || !sim.status_active(c, BURST_KEY) || sim.status_active(c, ICD) {
        return;
    }
    sim.add_status(c, ICD, 180, false);
    let mut ai = hit(c, "Pairidaeza's Dreams (C6)", tag::NONE, Element::Dendro, 0.618);
    ai.hitlag_factor = 0.01;
    ai.hitlag_halt_frames = 0.09 * 60.0;
    let ap = sim.combat.circle_on_target(Pos::Target(*target), None, 4.0);
    sim.queue_attack(ai, ap.clone(), 0, 18, vec![]);
    sim.queue_char_task(c, ap, burst_cores, 18);
}

/// The dome opens: dendro blows, faster at C2, and stronger blooms.
fn dome(sim: &mut Sim, (c, area): &(usize, AttackPattern)) {
    let c = *c;
    burst_cores(sim, area);
    sim.add_status(c, BURST_KEY, BURST_DUR, true);
    let m = Mod::stat(A4_KEY, BURST_DUR, Some(st::EM), c, |sim, &c| Some(one_stat(st::EM, 25.0 * sim.kit_state_ref::<State>(c).craft as f64)));
    sim.add_mod(c, m.hitlag());
    if sim.chars[c].cons >= 2 {
        sim.add_mod(c, Mod::stat_const(C2_KEY, BURST_DUR, Some(st::ATKSPD), one_stat(st::ATKSPD, 0.15)).hitlag());
    }
    for i in 0..sim.chars.len() {
        let m = Mod::react(BLOOM_KEY, BURST_DUR, c, |sim, ai, &c| {
            num(if ai.attack_tag == tag::BLOOM { t::BURST_DMG_BONUS[sim.chars[c].talent_burst() as usize] } else { 0.0 })
        });
        sim.add_mod(i, m.hitlag());
    }
}

impl Kit for Kaveh {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].cons >= 4 {
            sim.add_mod(c, Mod::react("kaveh-c4", -1, (), |_, ai, _| num(if ai.attack_tag == tag::BLOOM { 0.6 } else { 0.0 })));
        }
        if sim.chars[c].cons >= 6 {
            sim.subscribe(Ev::EnemyHit, "kaveh-c6", c, c6);
        }
        if sim.chars[c].ascension >= 1 {
            // the cores that hurt him heal him too
            sim.subscribe(Ev::PlayerHit, "kaveh-a1", c, |sim, a, &c| {
                const ICD: &str = "kaveh-a1-icd";
                let Args::Hit { atk, .. } = a else { return };
                if sim.player.active == c && matches!(atk.info.attack_tag, tag::BLOOM | tag::HYPERBLOOM | tag::BURGEON) && !sim.status_active(c, ICD) {
                    sim.add_status(c, ICD, 30, true);
                    let amount = sim.char_stat(c, st::EM) * 3.0;
                    sim.heal(c, c, amount);
                }
            });
        }
        if sim.chars[c].ascension >= 4 {
            sim.subscribe(Ev::EnemyHit, "kaveh-a4", c, |sim, a, &c| {
                const ICD: &str = "kaveh-a4-icd";
                if matches!(a, Args::Hit { atk, .. } if own_blow(c, &atk.info))
                    && sim.kit_state_ref::<State>(c).craft < 4
                    && sim.status_active(c, BURST_KEY)
                    && !sim.status_active(c, ICD)
                {
                    sim.add_status(c, ICD, 6, true);
                    sim.kit_state::<State>(c).craft += 1;
                }
            });
        }
        sim.subscribe(Ev::CharacterSwap, "kaveh-exit", c, |sim, _, &c| {
            for key in [BURST_KEY, A4_KEY, C2_KEY] {
                sim.delete_mod(c, key);
            }
            for i in 0..sim.chars.len() {
                sim.delete_mod(i, BLOOM_KEY);
            }
        });
        Ok(())
    }

    fn snapshot(&self, sim: &mut Sim, c: usize, ai: &mut AttackInfo) -> Snapshot {
        let snap = sim.default_snapshot(c, ai);
        if own_blow(c, ai) && sim.status_active(c, BURST_KEY) {
            ai.element = Element::Dendro;
        }
        snap
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let mut ai = melee_hit(c, n, StrikeType::Blunt, t::ATTACK[n][sim.chars[c].talent_attack() as usize], [0.1, 0.09, 0.09, 0.1][n]);
        ai.poise_dmg = [107.738, 98.524, 123.542, 148.118][n];
        let r = if sim.status_active(c, BURST_KEY) { [3.1, 3.1, 3.2, 3.1] } else { [2.2, 2.2, 2.3, 2.3] }[n];
        let ap = match n {
            3 => sim.circle_on_player(Some(pt(0.0, 2.5)), r),
            _ => sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, 0.5)), r, [260.0, 260.0, 240.0][n]),
        };
        let h = ATTACK_HITMARKS[n];
        sim.queue_attack(ai, ap, h, h, vec![]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let ai = hit(c, "Artistic Ingenuity", tag::ELEMENTAL_ART, Element::Dendro, t::SKILL[sim.chars[c].talent_skill() as usize]);
        let ap = sim.circle_on_player(None, 5.0);
        let particles = cb(c, |sim, a, &c| {
            const ICD: &str = "kaveh-particle-icd";
            if matches!(a.target, TargetRef::Enemy(_)) && !sim.status_active(c, ICD) {
                sim.add_status(c, ICD, 12, false);
                let d = sim.chars[c].particle_delay;
                sim.queue_particle("kaveh", 2.0, Element::Dendro, d);
            }
        });
        sim.queue_attack(ai, ap.clone(), 0, 35, vec![particles]);
        sim.add_task(ap, burst_cores, 38);
        if sim.chars[c].cons >= 1 {
            sim.add_task(c, |sim, &c| sim.add_mod(c, Mod::stat_const("kaveh-c1", 180, None, one_stat(st::HEAL, 0.25)).hitlag()), 33);
        }
        sim.set_cd_with_delay(c, Action::Skill, 360, 33);
        use Action::*;
        Ok(abil_info(table(52, &[(Attack, 45), (Skill, 45), (Burst, 45), (Dash, 34), (Jump, 34), (Swap, 44)]), 34, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.kit_state::<State>(c).craft = 0;
        let mut ai = hit(c, "Painted Dome", tag::ELEMENTAL_BURST, Element::Dendro, t::BURST[sim.chars[c].talent_burst() as usize]);
        ai.durability = 50.0;
        let ap = sim.circle_on_player(None, 5.0);
        sim.queue_attack(ai, ap.clone(), 36, 36, vec![]);
        sim.set_cd(c, Action::Burst, 1200);
        sim.consume_energy(c, 3);
        sim.add_task((c, ap), dome, 36);
        use Action::*;
        Ok(abil_info(table(49, &[(Attack, 48), (Dash, 44), (Jump, 44), (Walk, 48), (Swap, 42)]), 42, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" => 25,
            "yelan-n0" => 23,
            _ => 0,
        }
    }
}
