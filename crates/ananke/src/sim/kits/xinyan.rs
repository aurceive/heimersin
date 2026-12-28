//! Xinyan (pyro, claymore): a shield whose level depends on how many enemies her skill hits, at the third one it burns
//! those around; her burst is a physical blow. No charged and plunging attacks (nor C6, which is only about charged
//! ones): gcsim has only a plunge with Xianyun.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, table};
use crate::num::Num;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, CbFn, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::shield::{Shield, ShieldType};
use crate::sim::tables::{icd, xinyan as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag, total_def};
use crate::sim::{Sim, SimResult};

pub struct Xinyan;

#[derive(Clone)]
struct State {
    /// Level of the shield, 1 without one.
    level: usize,
    /// When the shield that burns was put on.
    burning: i32,
    /// Enemies hit by the last skill.
    hits: usize,
}

crate::canon_struct!(State { level, hits } time { burning });

const ATTACK_HITMARKS: [i32; 4] = [25, 27, 47, 35];

fn attack_frames() -> [Frames; 4] {
    [normal_cancel(25, 33), normal_cancel(27, 39), normal_cancel(47, 64), normal_cancel(35, 94)]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 4;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("xinyan");
    ch.state = Box::new(State { level: 1, burning: -1, hits: 0 });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

/// C1: a critical hit makes her attacks faster.
fn c1_cb(sim: &Sim, c: usize) -> Option<CbFn> {
    if sim.chars[c].cons < 1 {
        return None;
    }
    cb(c, |sim, a, &c| {
        const ICD: &str = "xinyan-c1-icd";
        if a.target.kind() == TargetKind::Enemy && sim.player.active == c && !sim.status_active(c, ICD) && sim.crit_proc("xinyan-c1", 1.0) {
            sim.add_status(c, ICD, 300, true);
            sim.add_mod(c, Mod::stat_const("xinyan-c1", 300, Some(st::ATKSPD), one_stat(st::ATKSPD, 0.12)).hitlag());
        }
    })
}

// --- the shield ---

fn shield(sim: &mut Sim, c: usize, level: usize, def: Num) {
    let l = sim.chars[c].talent_skill() as usize;
    let (share, flat) = [(t::SHIELD_LEVEL1, t::SHIELD_LEVEL1_FLAT), (t::SHIELD_LEVEL2, t::SHIELD_LEVEL2_FLAT), (t::SHIELD_LEVEL3, t::SHIELD_LEVEL3_FLAT)][level - 1];
    let f = sim.f;
    let s = st_of(sim, c);
    s.level = level;
    if level == 3 {
        s.burning = f;
        sim.add_task((c, At(f)), burn, 120);
    }
    sim.add_shield(Shield {
        owner: c,
        target: -1,
        typ: ShieldType::XinyanSkill,
        name: "Xinyan Skill",
        src: f,
        ele: Element::Pyro,
        hp: def * share[l] + flat[l],
        em_bonus: Num::default(),
        expires: f + 720,
    });
}

fn burn_hit(sim: &Sim, c: usize) -> AttackInfo {
    hit(c, "Sweeping Fervor (DoT)", tag::ELEMENTAL_ART, Element::Pyro, t::SKILL_DOT[sim.chars[c].talent_skill() as usize])
}

/// Every two seconds, while this shield of the third level is on.
fn burn(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    let s = sim.kit_state_ref::<State>(c);
    if s.level != 3 || s.burning != src || !sim.has_shield(ShieldType::XinyanSkill) {
        return;
    }
    let ap = sim.circle_on_player(None, 3.0);
    let cbs = vec![c1_cb(sim, c)];
    sim.queue_attack(burn_hit(sim, c), ap, 1, 1, cbs);
    sim.add_task((c, At(src)), burn, 120);
}

/// The shield grows with the enemies that the skill has hit.
fn grow(sim: &mut Sim, &(c, def): &(usize, Num)) {
    let need = if sim.chars[c].ascension >= 1 { [1, 2] } else { [2, 3] };
    let &State { level, hits, .. } = sim.kit_state_ref::<State>(c);
    if hits >= need[1] && level < 3 {
        shield(sim, c, 3, def);
    } else if hits >= need[0] && level < 2 {
        shield(sim, c, 2, def);
    }
}

impl Kit for Xinyan {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::ShieldBreak, "xinyan-shield", c, |sim, a, &c| {
            if matches!(a, Args::Shield(s) if s.typ == ShieldType::XinyanSkill) {
                st_of(sim, c).level = 1;
            }
        });
        if sim.chars[c].ascension >= 4 {
            for i in 0..sim.chars.len() {
                let m = Mod::attack("xinyan-a4", -1, i, |sim, _, _, &i| {
                    (sim.player.active == i && sim.has_shield(ShieldType::XinyanSkill)).then(|| one_stat(st::PHYP, 0.15))
                });
                sim.add_mod(i, m);
            }
        }
        if sim.chars[c].cons >= 2 {
            let m = Mod::attack("xinyan-c2", -1, (), |_, a, _, _| {
                (a.info.attack_tag == tag::ELEMENTAL_BURST && a.info.element == Element::Physical).then(|| one_stat(st::CR, 1.0))
            });
            sim.add_mod(c, m);
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let mut ai = melee_hit(c, n, StrikeType::Blunt, t::ATTACK[n][sim.chars[c].talent_attack() as usize], [0.1, 0.1, 0.12, 0.12][n]);
        ai.poise_dmg = [96.6, 93.15, 121.9, 146.63][n];
        let ap = match n {
            1 => sim.box_on_player(None, 2.0, 2.5),
            _ => sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, [0.5, 0.0, 1.0, 1.0][n])), 2.0, [270.0, 360.0, 360.0, 270.0][n]),
        };
        let h = ATTACK_HITMARKS[n];
        let cbs = vec![c1_cb(sim, c)];
        sim.queue_attack(ai, ap, h, h, cbs);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        const HITMARK: i32 = 15;
        const SHIELD: i32 = 28;
        let mut ai = hit(c, "Sweeping Fervor (Initial)", tag::ELEMENTAL_ART, Element::Pyro, t::SKILL[sim.chars[c].talent_skill() as usize]);
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 200.0;
        ai.hitlag_factor = 0.01;
        ai.hitlag_halt_frames = 0.09 * 60.0;
        ai.can_be_defense_halted = true;
        let def = total_def(&sim.snapshot(c, &mut ai).stats);
        st_of(sim, c).hits = 0;
        if !sim.has_shield(ShieldType::XinyanSkill) {
            sim.queue_char_task(c, (c, def), |sim, &(c, def)| shield(sim, c, 1, def), SHIELD);
        }
        let landed = cb((c, def), |sim, a, &(c, def)| {
            const ICD: &str = "xinyan-particle-icd";
            let TargetRef::Enemy(e) = a.target else { return };
            st_of(sim, c).hits += 1;
            sim.queue_char_task(c, (c, def), grow, SHIELD - HITMARK);
            if !sim.status_active(c, ICD) {
                sim.add_status(c, ICD, 12, true);
                let d = sim.chars[c].particle_delay;
                sim.queue_particle("xinyan", 4.0, Element::Pyro, d);
            }
            if sim.chars[c].cons >= 4 {
                sim.enemy_add_resist_mod(e, "xinyan-c4", 720, true, Element::Physical, -0.15);
            }
        });
        let ap = sim.circle_on_player(Some(pt(0.0, 1.0)), 3.0);
        let cbs = vec![landed, c1_cb(sim, c)];
        sim.queue_attack(ai, ap, HITMARK, HITMARK, cbs);
        sim.set_cd_with_delay(c, Action::Skill, 1080, 13);
        use Action::*;
        Ok(abil_info(table(62, &[(Attack, 53), (Burst, 54), (Dash, 54), (Jump, 53)]), 53, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let l = sim.chars[c].talent_burst() as usize;
        let mut ai = hit(c, "Riff Revolution (Initial)", tag::ELEMENTAL_BURST, Element::Physical, t::BURST_DMG[l]);
        ai.durability = 100.0;
        ai.can_be_defense_halted = true;
        let near = sim.circle_on_player(None, 3.0);
        let c1 = c1_cb(sim, c);
        sim.queue_attack(ai, near.clone(), 22, 22, vec![c1.clone()]);
        let mut ai = hit(c, "Riff Revolution (DoT)", tag::ELEMENTAL_BURST, Element::Pyro, t::BURST_DOT[l]);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST_PYRO;
        // only the first of them has hitlag
        ai.can_be_defense_halted = true;
        let first = |sim: &mut Sim, (c, ai): &(usize, AttackInfo)| {
            let ap = sim.circle_on_player(Some(pt(0.0, 2.0)), 4.0);
            let cbs = vec![c1_cb(sim, *c)];
            sim.queue_attack(ai.clone(), ap, 0, 0, cbs);
            let rest = |sim: &mut Sim, (c, ai): &(usize, AttackInfo)| {
                let ap = sim.circle_on_player(Some(pt(0.0, 2.0)), 4.0);
                for i in 0..6 {
                    let cbs = vec![c1_cb(sim, *c)];
                    sim.queue_attack(ai.clone(), ap.clone(), i * 17, i * 17, cbs);
                }
            };
            sim.queue_char_task(*c, (*c, AttackInfo { can_be_defense_halted: false, ..ai.clone() }), rest, 17);
        };
        sim.queue_char_task(c, (c, ai), first, 57);
        if sim.chars[c].cons >= 2 {
            let def = sim.char_total_def(c, false);
            sim.queue_char_task(c, (c, def), |sim, &(c, def)| shield(sim, c, 3, def), 43);
            for h in [65, 83] {
                sim.queue_attack(burn_hit(sim, c), near.clone(), 1, h, vec![c1.clone()]);
            }
        }
        sim.consume_energy(c, 5);
        sim.set_cd_with_delay(c, Action::Burst, 900, 1);
        use Action::*;
        Ok(abil_info(table(87, &[(Attack, 86), (Swap, 86)]), 86, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 28 } else { 0 }
    }
}
