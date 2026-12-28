//! Kamisato Ayaka (cryo, sword): her dash fills the sword with cryo; her burst is a storm that cuts the enemies for
//! five seconds.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, abil_info_offset, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, queue_own_hit, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{CbFn, Pos, cb};
use crate::sim::geom::Point;
use crate::sim::mods::Mod;
use crate::sim::tables::{ayaka as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Ayaka;

#[derive(Clone, Default)]
struct State {
    /// The dash has yet to hit someone.
    a4_waits: bool,
    /// C6 is there and not yet spent.
    c6: bool,
}

crate::canon_struct!(State { a4_waits, c6 });

const C1_ICD_KEY: &str = "ayaka-c1-icd";
const C6_KEY: &str = "ayaka-c6";
const PARTICLE_ICD_KEY: &str = "ayaka-particle-icd";

const ATTACK_HITMARKS: [&[i32]; 5] = [&[8], &[10], &[16], &[8, 15, 22], &[27]];
const CHARGE_HITMARKS: [i32; 3] = [27, 33, 39];
const DASH_HITMARK: i32 = 20;
const SKILL_HITMARK: i32 = 33;
const BURST_HITMARK: i32 = 104;

fn attack_frames() -> [Frames; 5] {
    let f = |hit, all, a, n| set(normal_cancel(hit, all), a, n);
    [f(8, 22, Action::Attack, 9), f(10, 20, Action::Attack, 19), f(16, 32, Action::Charge, 31), f(22, 23, Action::Attack, 22), normal_cancel(27, 66)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 80.0;
    ch.normal_hit_num = 5;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("kamisatoayaka");
    ch.state = Box::new(State { c6: ch.cons >= 6, ..Default::default() });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

/// C1: a cryo hit of a normal or charged attack shortens the cooldown of the skill half of the time.
fn c1_cb(sim: &Sim, c: usize) -> Option<CbFn> {
    if sim.chars[c].cons < 1 {
        return None;
    }
    cb(c, |sim, a, &c| {
        if a.atk.info.element != Element::Cryo || a.target.kind() != TargetKind::Enemy || sim.status_active(c, C1_ICD_KEY) {
            return;
        }
        if !sim.roll("ayaka-c1", 0.5) {
            sim.reduce_action_cooldown(c, Action::Skill, 18);
            sim.add_status(c, C1_ICD_KEY, 6, true);
        }
    })
}

/// C4: the storm lowers the defence.
fn c4_cb(sim: &Sim, c: usize) -> Option<CbFn> {
    if sim.chars[c].cons < 4 {
        return None;
    }
    cb((), |sim, a, _| {
        if let (TargetRef::Enemy(e), true) = (a.target, a.damage != 0.0) {
            sim.enemy_add_def_mod(e, "ayaka-c4", 360, true, -0.3);
        }
    })
}

// --- C6: ten seconds after the last one, a charged attack deals much more ---

fn c6_give(sim: &mut Sim, c: usize) {
    let m = Mod::attack(C6_KEY, -1, (), |_, ae, _, _| (ae.info.attack_tag == tag::EXTRA).then(|| one_stat(st::DMGP, 2.98)));
    sim.add_mod(c, m);
}

fn c6_cb(sim: &Sim, c: usize) -> Option<CbFn> {
    if sim.chars[c].cons < 6 {
        return None;
    }
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || !std::mem::take(&mut st_of(sim, c).c6) {
            return;
        }
        let spent = |sim: &mut Sim, &c: &usize| {
            sim.delete_mod(c, C6_KEY);
            let again = |sim: &mut Sim, &c: &usize| {
                st_of(sim, c).c6 = true;
                c6_give(sim, c);
            };
            sim.queue_char_task(c, c, again, 600);
        };
        sim.queue_char_task(c, c, spent, 30);
    })
}

/// The charged attack looks for up to five targets near the first enemy, cores of dendro included, and strikes each
/// place three times.
fn cuts(sim: &mut Sim, &c: &usize) {
    let near = sim.circle_on_player(None, 5.0);
    let Some(&first) = sim.combat.enemies_within(&near).first() else { return };
    let around = sim.combat.circle_on_target(Pos::Target(TargetRef::Enemy(first)), None, 4.0);
    let enemies = sim.combat.enemies_within(&around).into_iter().filter(|&e| e != first);
    let mut places: Vec<Point> = std::iter::once(first).chain(enemies).map(|e| sim.combat.enemies[e].base.pos()).collect();
    places.extend(sim.combat.gadgets.iter().flatten().filter(|g| g.base.alive && g.base.within(&around)).map(|g| g.base.pos()));
    places.truncate(5);
    for at in places {
        for h in CHARGE_HITMARKS {
            let cut = |sim: &mut Sim, &(c, at): &(usize, Point)| {
                let mut ai = hit(c, "Charge", tag::EXTRA, Element::Physical, t::CA[sim.chars[c].talent_attack() as usize]);
                ai.icd_tag = icd::TAG_EXTRA_ATTACK;
                ai.icd_group = icd::GROUP_AYAKA_EXTRA_ATTACK;
                ai.strike_type = StrikeType::Slash;
                let ap = sim.combat.circle_on_target(Pos::Point(at), None, 1.0);
                let cbs = vec![c1_cb(sim, c), c6_cb(sim, c)];
                sim.queue_attack(ai, ap, 0, 0, cbs);
            };
            sim.add_task((c, at), cut, h - (CHARGE_HITMARKS[0] - 1));
        }
    }
}

impl Kit for Ayaka {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].cons >= 6 {
            c6_give(sim, c);
        }
        Ok(())
    }

    fn action_stam(&self, sim: &Sim, c: usize, a: Action, p: &Params) -> f64 {
        if a != Action::Dash {
            return sim.default_action_stam(c, a);
        }
        // every whole second under the snow costs more
        10.0 + 15.0 * (p.get("f").copied().unwrap_or(0) / 60) as f64
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let lvl = sim.chars[c].talent_attack() as usize;
        let at = if n == 4 { sim.primary() } else { PLAYER };
        let (y, r, fan) = [(0.8, 1.6, 360.0), (0.8, 1.2, 360.0), (-0.5, 2.8, 60.0), (0.6, 1.6, 360.0), (0.0, 0.8, 360.0)][n];
        for (i, &h) in ATTACK_HITMARKS[n].iter().enumerate() {
            let halt = [0.03, 0.03, 0.06, if i == 2 { 0.03 } else { 0.0 }, 0.0][n];
            let mut ai = melee_hit(c, n, StrikeType::Slash, t::ATTACK[n][i][lvl], halt);
            ai.can_be_defense_halted = halt > 0.0;
            if n == 3 {
                ai.hitlag_factor = if i == 2 { 0.05 } else { 0.0 };
            }
            if n == 4 {
                ai.icd_group = icd::GROUP_POLE_EXTRA_ATTACK;
            }
            let ap = sim.combat.circle_hit_fan(PLAYER, at, Some(pt(0.0, y)), r, fan);
            let c1 = c1_cb(sim, c);
            queue_own_hit(sim, c, ai, ap, h, vec![c1]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], *ATTACK_HITMARKS[n].last().expect("a hit"));
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.add_task(c, cuts, CHARGE_HITMARKS[0] - 1);
        use Action::*;
        let f = table(71, &[(Skill, 62), (Burst, 63), (Dash, 39), (Jump, 39), (Swap, 39)]);
        Ok(abil_info(f, 39, AnimState::ChargeAttack))
    }

    /// `f` — how many frames she stays under the snow longer than a tap.
    fn dash(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let more = p.get("f").copied().unwrap_or(0) as i32;
        let mut ai = hit(c, "Dash", tag::NONE, Element::Cryo, 0.0);
        ai.icd_tag = icd::TAG_DASH;
        let ap = sim.circle_on_player(Some(pt(0.0, 0.1)), 2.0);
        st_of(sim, c).a4_waits = sim.chars[c].ascension >= 4;
        let a4 = cb(c, |sim, a, &c| {
            if a.target.kind() == TargetKind::Enemy && std::mem::take(&mut st_of(sim, c).a4_waits) {
                sim.restore_stam(10.0);
                sim.add_mod(c, Mod::stat_const("ayaka-a4", 600, Some(st::CRYOP), one_stat(st::CRYOP, 0.18)).hitlag());
            }
        });
        let h = DASH_HITMARK + more;
        sim.queue_attack(ai, ap, h, h, vec![a4]);
        sim.add_task(c, |sim, &c| sim.infuse_weapon(c, "ayaka-dash", Element::Cryo, 300, &[tag::NORMAL, tag::EXTRA, tag::PLUNGE]), h);
        // she is not running, so there is no pause between dashes
        sim.queue_dash_stamina(c, p);
        Ok(abil_info_offset(table(35, &[(Action::Dash, 30), (Action::Swap, 34)]), 30, more, AnimState::Dash))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Hyouka", tag::ELEMENTAL_ART, Element::Cryo, t::SKILL[sim.chars[c].talent_skill() as usize]);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        ai.durability = 50.0;
        if sim.chars[c].ascension >= 1 {
            let m = Mod::attack("ayaka-a1", 360, (), |_, ae, _, _| matches!(ae.info.attack_tag, tag::NORMAL | tag::EXTRA).then(|| one_stat(st::DMGP, 0.3)));
            sim.add_mod(c, m.hitlag());
        }
        let particles = cb(c, |sim, a, &c| {
            if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
                return;
            }
            sim.add_status(c, PARTICLE_ICD_KEY, 18, false);
            let n = if sim.roll("ayaka-particles", 0.5) { 5.0 } else { 4.0 };
            let d = sim.chars[c].particle_delay;
            sim.queue_particle("kamisatoayaka", n, Element::Cryo, d);
        });
        let ap = sim.circle_on_player(None, 4.5);
        sim.queue_attack(ai, ap, 0, SKILL_HITMARK, vec![particles]);
        sim.set_cd(c, Action::Skill, 600);
        use Action::*;
        Ok(abil_info(table(49, &[(Burst, 48), (Dash, 30), (Jump, 32), (Swap, 48)]), 30, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_burst() as usize;
        let h = BURST_HITMARK;
        let at = sim.primary();
        // C2 brings two small storms, a fifth as strong each
        let mut storm = |abil: &str, c2_abil: &str, strike: StrikeType, mult: f64, off: Option<Point>, (r, small): (f64, f64), delay: i32| {
            let copies = if sim.chars[c].cons >= 2 { 2 } else { 0 };
            for i in 0..1 + copies {
                let (abil, k, r) = if i == 0 { (abil, 1.0, r) } else { (c2_abil, 0.2, small) };
                let mut ai = hit(c, abil, tag::ELEMENTAL_BURST, Element::Cryo, mult * k);
                ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
                ai.strike_type = strike;
                let ap = sim.combat.circle_hit(PLAYER, at, off, r);
                let c4 = c4_cb(sim, c);
                sim.queue_attack(ai, ap, h, h + delay, vec![c4]);
            }
        };
        let names = ("Soumetsu (Bloom)", "Mini-Frostflake Seki no To (Bloom) (C2)");
        storm(names.0, names.1, StrikeType::Default, t::BURST_BLOOM[lvl], None, (5.0, 3.0), 300);
        let names = ("Soumetsu (Cutting)", "Mini-Frostflake Seki no To (Cutting) (C2)");
        for i in 0..19 {
            storm(names.0, names.1, StrikeType::Slash, t::BURST_CUT[lvl], Some(pt(0.0, 0.3)), (3.0, 1.5), i * 15);
        }
        sim.consume_energy(c, 8);
        sim.set_cd(c, Action::Burst, 1200);
        use Action::*;
        Ok(abil_info(table(125, &[(Attack, 124), (Skill, 124), (Jump, 113), (Swap, 123)]), 113, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 7 } else { 0 }
    }
}
