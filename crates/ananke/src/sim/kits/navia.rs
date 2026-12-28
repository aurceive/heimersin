//! Navia (geo, claymore): shards of crystallize load her gunbrella, and the more of its shots hit, the stronger each is.

use std::collections::BTreeMap;

use super::{abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, set, table};
use crate::num::num;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackCb, AttackInfo, CbFn, Pos, Snapshot, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::geom::Point;
use crate::sim::mods::Mod;
use crate::sim::shield::ShieldType;
use crate::sim::tables::{icd, navia as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Navia;

#[derive(Clone, Default)]
struct State {
    shrapnel: i32,
    /// The last shot had three or more pieces of shrapnel.
    heavy: bool,
}

crate::canon_struct!(State { shrapnel, heavy });

const A1_KEY: &str = "navia-a1-dmg";
const LCR_ICD_KEY: &str = "navia-lcr-shrapnel-icd";
const PARTICLE_ICD_KEY: &str = "navia-particle-icd";
const ARKHE_ICD_KEY: &str = "navia-arkhe-icd";
const BURST_KEY: &str = "navia-artillery";
const BURST_ICD_KEY: &str = "navia-q-shrapnel-icd";
const C2_ICD_KEY: &str = "navia-c2-icd";

const MAX_SHRAPNEL: i32 = 6;
/// The damage of the gunbrella by the number of its shots that hit.
const BY_HITS: [f64; 12] = [0.0, 1.0, 1.05, 1.1, 1.15, 1.2, 1.36, 1.4, 1.6, 1.666, 1.9, 2.0];
const SHOT_LENGTH: f64 = 11.5;
/// Frames in which a shard flies to her while she aims: 2.5 m on average at 0.4 m per frame.
pub(super) const PULL: i32 = 7;

fn attack_frames() -> [Frames; 4] {
    [normal_cancel(23, 28), normal_cancel(22, 42), set(normal_cancel(29, 48), Action::Skill, 30), normal_cancel(41, 93)]
}

fn skill_frames(hold: bool, heavy: bool) -> Frames {
    use Action::*;
    match (hold, heavy) {
        (false, false) => table(40, &[(Attack, 38), (Dash, 24), (Jump, 24), (Walk, 35), (Swap, 38)]),
        (false, true) => table(41, &[(Attack, 40), (Dash, 26), (Jump, 24), (Walk, 39), (Swap, 40)]),
        (true, false) => table(71, &[(Attack, 70), (Dash, 54), (Jump, 54), (Walk, 65), (Swap, 69)]),
        (true, true) => table(73, &[(Dash, 56), (Jump, 56), (Walk, 70), (Swap, 71)]),
    }
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 4;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("navia");
    ch.state = Box::new(State::default());
    sim.set_num_charges(c, Action::Skill, 2);
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn load(sim: &mut Sim, c: usize) {
    let s = st_of(sim, c);
    s.shrapnel = (s.shrapnel + 1).min(MAX_SHRAPNEL);
}

fn geo_hit(c: usize, abil: &str, attack_tag: u8, strike: StrikeType, poise: f64, mult: f64) -> AttackInfo {
    let mut ai = hit(c, abil, attack_tag, Element::Geo, mult);
    ai.strike_type = strike;
    ai.poise_dmg = poise;
    ai
}

// --- the gunbrella ---

/// Every piece beyond three makes this shot stronger.
fn load_bonus(sim: &Sim, c: usize, snap: &mut Snapshot, count: i32) {
    let (cons, extra) = (sim.chars[c].cons, (count - 3).max(0) as f64);
    snap.stats[st::DMGP] += 0.15 * extra;
    if cons >= 2 {
        snap.stats[st::CR] += 0.12 * count.min(3) as f64;
    }
    if cons >= 6 {
        snap.stats[st::CD] += 0.45 * extra;
    }
}

fn fire(sim: &mut Sim, &c: &usize) {
    let count = st_of(sim, c).shrapnel;
    let mut ai = geo_hit(c, "Rosula Shardshot", tag::ELEMENTAL_ART, StrikeType::Blunt, 150.0, 0.0);
    let mut snap = sim.snapshot(c, &mut ai);
    load_bonus(sim, c, &mut snap, count);
    // the first shot is wide, and the others are thin
    let shots = 5 + 2 * count.min(3) as usize;
    let (wide, thin) = (sim.box_on_player(None, 0.9, SHOT_LENGTH), sim.box_on_player(None, 0.25, SHOT_LENGTH));
    let zone = sim.box_on_player(Some(pt(-0.20568, -0.043841)), 4.0722, 11.5461);
    for e in sim.combat.enemies_within(&zone) {
        let base = &sim.combat.enemies[e].base;
        let hits = usize::from(base.will_land(&wide)) + if base.will_land(&thin) { shots - 1 } else { 0 };
        if hits == 0 {
            continue;
        }
        let ap = sim.combat.single_target(base.key);
        ai.mult = num(t::SKILLSHOTGUN[sim.chars[c].talent_skill() as usize] * BY_HITS[hits]);
        sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap, 9, vec![cb(c, particles), cb(c, c2)]);
    }
    surging_blade(sim, c, count);
    let (asc, cons) = (sim.chars[c].ascension, sim.chars[c].cons);
    if asc >= 1 {
        let m = Mod::attack(A1_KEY, 240, (), |_, a, _, _| matches!(a.info.attack_tag, tag::NORMAL | tag::EXTRA | tag::PLUNGE).then(|| one_stat(st::DMGP, 0.4)));
        sim.add_mod(c, m.hitlag());
    }
    if cons >= 1 {
        let spent = count.min(3);
        sim.reduce_action_cooldown(c, Action::Burst, spent * 60);
        sim.add_energy(c, "navia-c1-energy", spent as f64 * 3.0);
    }
    let s = st_of(sim, c);
    s.heavy = count >= 3;
    s.shrapnel = if cons >= 6 { (count - 3).max(0) } else { 0 };
}

fn surging_blade(sim: &mut Sim, c: usize, count: i32) {
    if sim.status_active(c, ARKHE_ICD_KEY) {
        return;
    }
    let zone = sim.box_on_player(Some(pt(-0.20568, -0.043841)), 4.0722, 11.5461);
    let at = match sim.combat.closest_enemy_within(&zone) {
        Some(e) => sim.combat.enemies[e].base.pos(),
        None => sim.circle_on_player(Some(pt(0.0, 3.6)), 1.0).shape.pos(),
    };
    let appears = |sim: &mut Sim, &(c, count, at): &(usize, i32, Point)| {
        sim.add_status(c, ARKHE_ICD_KEY, 420, true);
        let falls = |sim: &mut Sim, &(c, count, at): &(usize, i32, Point)| {
            let mult = t::SKILLBLADE[sim.chars[c].talent_skill() as usize];
            let mut ai = geo_hit(c, "Surging Blade", tag::ELEMENTAL_ART, StrikeType::Pierce, 0.0, mult);
            ai.durability = 0.0;
            let mut snap = sim.snapshot(c, &mut ai);
            load_bonus(sim, c, &mut snap, count);
            let ap = sim.combat.circle_on_target(Pos::Point(at), None, 3.0);
            sim.queue_attack_with_snap(ai, snap, ap, 0, vec![]);
        };
        sim.queue_char_task(c, (c, count, at), falls, 36);
    };
    sim.queue_char_task(c, (c, count, at), appears, 28);
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 12, true);
        let n = if sim.roll("navia-particles", 0.5) { 4.0 } else { 3.0 };
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("navia", n, Element::Geo, d);
    }
}

/// While she aims, shards on the ground fly to her if they arrive before the shot.
fn pull(sim: &mut Sim, &At(shot): &At) {
    if sim.f + PULL >= shot {
        return;
    }
    let ready = sim.f + PULL;
    // a shard in the air is no longer on the ground, so a new one cannot push it out
    for shard in sim.shards.extract_if(.., |s| s.is_ready(ready)).collect::<Vec<_>>() {
        sim.add_task(shard, |sim, s| sim.shield_of_shard(s), PULL);
    }
}

// --- the cannon ---

fn cannon(sim: &Sim, c: usize, abil: &str) -> AttackInfo {
    let mut ai = geo_hit(c, abil, tag::ELEMENTAL_BURST, StrikeType::Blunt, 50.0, t::BURST[1][sim.chars[c].talent_burst() as usize]);
    ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
    ai.icd_group = icd::GROUP_NAVIA_BURST;
    ai
}

fn support(sim: &mut Sim, &c: &usize) {
    let near = sim.combat.enemies_within(&sim.circle_on_player(None, 10.0));
    let at = match near.len() {
        0 => sim.circle_on_player(Some(pt(0.0, 4.0)), 1.0).shape.pos(),
        1 => sim.combat.enemies[near[0]].base.pos(),
        n => {
            let e = near[sim.roll_intn(n)];
            sim.combat.enemies[e].base.pos()
        }
    };
    let ap = sim.combat.circle_on_target(Pos::Point(at), None, 3.0);
    sim.queue_attack(cannon(sim, c, "Cannon Fire Support"), ap, 0, 9, burst_cbs(c));
}

fn burst_cbs(c: usize) -> Vec<Option<CbFn>> {
    let loads = |sim: &mut Sim, a: &AttackCb<'_>, &c: &usize| {
        if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, BURST_ICD_KEY) {
            sim.add_status(c, BURST_ICD_KEY, 144, true);
            load(sim, c);
        }
    };
    let c4 = |sim: &mut Sim, a: &AttackCb<'_>, &c: &usize| {
        if let (TargetRef::Enemy(e), true) = (a.target, sim.chars[c].cons >= 4) {
            sim.enemy_add_resist_mod(e, "navia-c4-shred", 480, true, Element::Geo, -0.2);
        }
    };
    vec![cb(c, loads), cb(c, c4)]
}

fn c2(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    let TargetRef::Enemy(e) = a.target else { return };
    if sim.chars[c].cons < 2 || sim.status_active(c, C2_ICD_KEY) {
        return;
    }
    sim.add_status(c, C2_ICD_KEY, 15, true);
    let ap = sim.combat.circle_on_target(Pos::Point(sim.combat.enemies[e].base.pos()), None, 3.0);
    sim.queue_attack(cannon(sim, c, "Cannon Fire Support (C2)"), ap, 0, 30, burst_cbs(c));
}

impl Kit for Navia {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension >= 4 {
            let others = sim.chars.iter().filter(|h| matches!(h.element, Element::Pyro | Element::Electro | Element::Cryo | Element::Hydro)).count();
            sim.add_mod(c, Mod::stat_const("navia-a4", -1, Some(st::ATKP), one_stat(st::ATKP, 0.2 * others.min(2) as f64)));
        }
        sim.subscribe(Ev::LunarCrystallize, "shrapnel-gain", c, |sim, _, &c| {
            if !sim.status_active(c, LCR_ICD_KEY) {
                sim.add_status(c, LCR_ICD_KEY, 60, true);
                load(sim, c);
            }
        });
        sim.subscribe(Ev::Shielded, "shrapnel-gain", c, |sim, a, &c| {
            if matches!(a, Args::Shield(s) if s.typ == ShieldType::Crystallize) {
                load(sim, c);
            }
        });
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let hits: &[i32] = [&[23][..], &[22], &[31, 39, 48], &[41]][n];
        let first = [23, 22, 29, 41][n];
        let ap = match n {
            0 => sim.circle_on_player(Some(pt(0.0, 0.5)), 2.0),
            1 => sim.box_on_player(Some(pt(0.0, -1.5)), 2.0, 4.3),
            2 => sim.box_on_player(Some(pt(0.0, 0.3)), 3.0, 4.5),
            _ => sim.box_on_player(Some(pt(0.0, -1.85)), 2.0, 4.7),
        };
        for (i, &h) in hits.iter().enumerate() {
            let mult = t::AUTO[n][i][sim.chars[c].talent_attack() as usize];
            let mut ai = melee_hit(c, n, StrikeType::Blunt, mult, if n == 2 { 0.01 } else { 0.06 });
            ai.poise_dmg = [129.8, 120.1, 50.5, 185.9][n];
            ai.can_be_defense_halted = n != 2;
            ai.is_deployable = n == 2;
            sim.queue_attack(ai, ap.clone(), first, h, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], first);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let hold = p.get("hold").copied().unwrap_or(0).clamp(0, 241) as i32;
        let (aims, wait) = (hold > 0, (hold - 1).max(0));
        let shot = if aims { 41 + wait } else { 11 };
        if aims {
            let at = At(sim.f + shot);
            for i in (12..shot).step_by(30) {
                sim.add_task(at, pull, i);
            }
        }
        sim.set_cd_with_delay(c, Action::Skill, 9 * 60, shot);
        st_of(sim, c).heavy = false;
        sim.queue_char_task(c, c, fire, shot);
        let frames = |sim: &Sim, a: Action, &(c, aims, wait): &(usize, bool, i32)| {
            skill_frames(aims, sim.kit_state_ref::<State>(c).heavy)[a as usize] + wait
        };
        let (all, first) = (skill_frames(aims, true)[Action::Invalid as usize], skill_frames(aims, false)[Action::Jump as usize]);
        Ok(ActionInfo::new((c, aims, wait), frames, all + wait, first + wait, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mult = t::BURST[0][sim.chars[c].talent_burst() as usize];
        let mut ai = geo_hit(c, "As the Sunlit Sky's Singing Salute", tag::ELEMENTAL_BURST, StrikeType::Blunt, 100.0, mult);
        ai.durability = 50.0;
        let ap = sim.box_on_player(None, 5.0, 12.0);
        sim.queue_attack(ai, ap, 104, 104, burst_cbs(c));
        let begins = |sim: &mut Sim, &c: &usize| {
            sim.add_status(c, BURST_KEY, 720, false);
            // three shots in 132 frames
            for at in (0..=720).step_by(132).flat_map(|r| [r, r + 42, r + 90]).filter(|&at| at <= 720) {
                sim.add_task(c, support, at);
            }
        };
        sim.queue_char_task(c, c, begins, 154);
        sim.consume_energy(c, 12);
        sim.set_cd(c, Action::Burst, 15 * 60);
        use Action::*;
        Ok(abil_info(table(127, &[(Attack, 102), (Skill, 102), (Dash, 103), (Jump, 103), (Swap, 93)]), 93, AnimState::Burst))
    }

    /// After the shot her attacks are geo, and no infusion can change that.
    fn snapshot(&self, sim: &mut Sim, c: usize, ai: &mut AttackInfo) -> Snapshot {
        let s = sim.default_snapshot(c, ai);
        if matches!(ai.attack_tag, tag::NORMAL | tag::EXTRA | tag::PLUNGE) && sim.status_active(c, A1_KEY) {
            ai.element = Element::Geo;
        }
        s
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        match fields[0].as_str() {
            "shrapnel" => Ok(Value::Int(sim.kit_state_ref::<State>(c).shrapnel as i64)),
            _ => Err(format!("invalid character condition: .{}.{}", sim.chars[c].key, fields.join("."))),
        }
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if matches!(k, "xingqiu-n0" | "yelan-n0") { 19 } else { 0 }
    }
}
