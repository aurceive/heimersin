//! Kirara (dendro, sword): her skill is a kick and a shield, held it is a ride in a box with a stronger kick at the end;
//! the burst scatters cardamoms. C2 is for co-op only. No plunging attacks: gcsim has them only with Xianyun.

use std::collections::BTreeMap;

use super::{abil_info, abil_info_offset, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, queue_own_hit, set, table};
use crate::num::{Num, Real, num};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackEvent, AttackInfo, AttackPattern, Pos, Snapshot, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::shield::{Shield, ShieldType};
use crate::sim::tables::{icd, kirara as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Kirara;

#[derive(Clone, Default)]
struct State {
    /// A1: hits of the box, each is a fifth of a shield.
    packed: i32,
    /// Cardamoms that have not burst yet.
    cardamoms: i32,
    snap: Option<Snapshot>,
}

crate::canon_struct!(State { packed, cardamoms, snap });

const KICK_ICD_KEY: &str = "kirara-kick-particle-icd";
const ROLL_ICD_KEY: &str = "kirara-roll-particle-icd";
const A1_ICD_KEY: &str = "kirara-a1-icd";
const C4_ICD_KEY: &str = "kirara-c4-icd";

const ATTACK_HITMARKS: [&[i32]; 4] = [&[13], &[18], &[17, 39], &[39]];

fn attack_frames() -> [Frames; 4] {
    let f = |hit, all, a, ch| set(set(normal_cancel(hit, all), Action::Attack, a), Action::Charge, ch);
    [f(13, 33, 20, 24), f(18, 35, 28, 28), f(39, 61, 54, 40), set(normal_cancel(39, 63), Action::Attack, 60)]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 4;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.body = super::body("kirara");
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

// --- the shield ---

fn shield_hp(sim: &Sim, c: usize) -> Num {
    let l = sim.chars[c].talent_skill() as usize;
    sim.char_max_hp(c) * t::SHIELD_P_P[l] + t::SHIELD_FLAT[l]
}

/// Adds to the shield that is there, up to a limit.
fn protect(sim: &mut Sim, c: usize, hp: Num) {
    let l = sim.chars[c].talent_skill() as usize;
    let have = sim.shields.list.iter().find(|s| s.typ == ShieldType::KiraraSkill).map_or(num(0.0), |s| s.hp);
    let hp = (hp + have).min(sim.char_max_hp(c) * t::MAX_SHIELD_P_P[l] + t::MAX_SHIELD_FLAT[l]);
    let put = |sim: &mut Sim, &(c, hp): &(usize, Num)| {
        let src = sim.f;
        sim.add_shield(Shield {
            owner: c,
            target: -1,
            typ: ShieldType::KiraraSkill,
            name: "Shield of Safe Transport",
            src,
            ele: Element::Dendro,
            hp,
            em_bonus: num(0.0),
            expires: src + 720,
        });
    };
    sim.add_task((c, hp), put, 1);
}

fn skill_shield(sim: &mut Sim, &c: &usize) {
    let hp = shield_hp(sim, c);
    protect(sim, c, hp);
    sim.self_infusion(Element::Dendro, 25.0, 6);
}

fn a1(sim: &mut Sim, &c: &usize) {
    let n = std::mem::take(&mut st_of(sim, c).packed);
    let hp = shield_hp(sim, c) * (0.2 * n as f64);
    protect(sim, c, hp);
}

// --- the skill ---

/// Particles: three for a kick and one for the ride, each with a pause of its own.
fn particles(sim: &mut Sim, a: &AttackCb<'_>, &(c, kick): &(usize, bool)) {
    let (key, dur, n, from) = if kick { (KICK_ICD_KEY, 18, 3.0, "kirara-kick") } else { (ROLL_ICD_KEY, 240, 1.0, "kirara-roll") };
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, key) {
        sim.add_status(c, key, dur, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle(from, n, Element::Dendro, d);
    }
}

/// The ride in the box: `hits` of the box and the kick at `kick_at`; the box opens at `open_at`.
fn ride(sim: &mut Sim, c: usize, first: i32, hits: i32, kick_at: i32, open_at: i32) {
    let l = sim.chars[c].talent_skill() as usize;
    let mut ai = hit(c, "Urgent Neko Parcel", tag::ELEMENTAL_ART_HOLD, Element::Dendro, t::CAT_DMG[l]);
    ai.icd_tag = icd::TAG_ELEMENTAL_ART_HOLD;
    let snapshot = sim.snapshot(c, &mut ai);
    let pack = cb(c, |sim, a, &c| {
        if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, A1_ICD_KEY) && st_of(sim, c).packed < 3 {
            st_of(sim, c).packed += 1;
            sim.add_status(c, A1_ICD_KEY, 30, true);
        }
    });
    let asc = sim.chars[c].ascension;
    let callbacks = cb((c, false), particles).into_iter().chain(pack.filter(|_| asc >= 1)).collect();
    let ae = AttackEvent { info: ai, pattern: sim.circle_on_player(None, 3.0), snapshot, source_frame: sim.f, callbacks, reacted: false };
    for i in 0..hits {
        let bump = |sim: &mut Sim, ae: &AttackEvent| {
            let mut ae = ae.clone();
            ae.pattern = sim.circle_on_player(None, 3.0);
            sim.queue_attack_event(ae, 0);
        };
        sim.add_task(ae.clone(), bump, first + 30 * i);
    }
    let mut ai = hit(c, "Flipclaw Strike", tag::ELEMENTAL_ART, Element::Dendro, t::FLIPCLAW_DMG[l]);
    ai.hitlag_halt_frames = 0.1 * 60.0;
    ai.hitlag_factor = 0.01;
    ai.can_be_defense_halted = true;
    let snap = sim.snapshot(c, &mut ai);
    let ap = sim.circle_on_player(Some(pt(0.0, 0.5)), 2.6);
    sim.queue_attack_with_snap(ai, snap, ap, kick_at, vec![cb((c, true), particles)]);
    if asc >= 1 {
        sim.queue_char_task(c, c, a1, open_at);
    }
    c6(sim, c);
    sim.queue_char_task(c, c, skill_shield, 14);
}

fn c6(sim: &mut Sim, c: usize) {
    if sim.chars[c].cons >= 6 {
        let mut m = zero_stats();
        for s in [st::PYROP, st::HYDROP, st::CRYOP, st::ELECTROP, st::ANEMOP, st::GEOP, st::DENDROP] {
            m[s] = num(0.12);
        }
        for i in 0..sim.chars.len() {
            sim.add_mod(i, Mod::stat_const("kirara-c6", 900, None, m).hitlag());
        }
    }
}

// --- the cardamoms ---

fn cardamoms_burst(sim: &mut Sim, (c, ai, area, n, every): &(usize, AttackInfo, AttackPattern, i32, i32)) {
    let have = std::mem::take(&mut st_of(sim, *c).cardamoms);
    let n = have.min(*n);
    st_of(sim, *c).cardamoms = have - n;
    if n > 0 {
        let snap = st_of(sim, *c).snap.clone().expect("cardamoms");
        for i in 0..n {
            sim.queue_attack_with_snap(ai.clone(), snap.clone(), area.clone(), i * every, vec![]);
        }
    }
}

/// C4: while the shield holds, a cardamom strikes with the attacks of the party.
fn c4(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Damage { target, atk, .. } = a else { return };
    if sim.status_active(c, C4_ICD_KEY) || !sim.has_shield(ShieldType::KiraraSkill) || !matches!(atk.info.attack_tag, tag::NORMAL | tag::EXTRA | tag::PLUNGE) {
        return;
    }
    let mut ai = hit(c, "Steed of Skanda", tag::ELEMENTAL_BURST, Element::Dendro, 2.0);
    ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
    ai.can_be_defense_halted = true;
    let ap = sim.combat.circle_on_target(Pos::Target(*target), None, 2.0);
    sim.queue_attack(ai, ap, 0, 0, vec![]);
    sim.add_status(c, C4_ICD_KEY, 228, true);
}

impl Kit for Kirara {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension >= 4 {
            for (key, tags, per) in [
                ("kirara-a4-skill", [tag::ELEMENTAL_ART, tag::ELEMENTAL_ART_HOLD], 0.004),
                ("kirara-a4-burst", [tag::ELEMENTAL_BURST; 2], 0.003),
            ] {
                let m = Mod::attack(key, -1, (c, tags, per), |sim, a, _, &(c, tags, per)| {
                    tags.contains(&a.info.attack_tag).then(|| one_stat(st::DMGP, sim.char_max_hp(c) * 0.001 * per))
                });
                sim.add_mod(c, m);
            }
        }
        if sim.chars[c].cons >= 4 {
            sim.subscribe(Ev::EnemyDamage, "kirara-c4", c, c4);
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        for (i, &h) in ATTACK_HITMARKS[n].iter().enumerate() {
            let halt = [[0.03, 0.0], [0.03, 0.0], [0.01, 0.05], [0.06, 0.0]][n][i];
            let ai = melee_hit(c, n, StrikeType::Slash, t::ATTACK[n][i][sim.chars[c].talent_attack() as usize], halt);
            let ap = match (n, i) {
                (0, _) => sim.circle_on_player(Some(pt(0.0, 0.6)), 2.0),
                (1, _) => sim.box_on_player(Some(pt(0.0, -0.3)), 1.8, 3.8),
                (2, 0) => sim.circle_on_player(Some(pt(0.0, 0.4)), 2.0),
                (2, _) => sim.circle_on_player(Some(pt(0.0, 0.9)), 2.0),
                _ => sim.circle_on_player(Some(pt(0.0, 1.0)), 2.1),
            };
            queue_own_hit(sim, c, ai, ap, h, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n][ATTACK_HITMARKS[n].len() - 1]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        for (i, (h, at)) in [(20, 1.0), (27, 1.0), (37, 1.5)].into_iter().enumerate() {
            let mult = t::CHARGE[i][sim.chars[c].talent_attack() as usize];
            let mut ai = hit(c, format!("Charge {i}"), tag::EXTRA, Element::Physical, mult);
            ai.icd_tag = icd::TAG_NORMAL_ATTACK;
            ai.strike_type = StrikeType::Slash;
            if i == 2 {
                ai.hitlag_factor = 0.01;
                ai.hitlag_halt_frames = 0.1 * 60.0;
                ai.can_be_defense_halted = true;
            }
            let ap = sim.circle_on_player(Some(pt(0.0, at)), 2.8);
            sim.queue_attack(ai, ap, h, h, vec![]);
        }
        use Action::*;
        Ok(abil_info(table(52, &[(Attack, 43), (Skill, 43), (Burst, 43), (Dash, 38), (Jump, 38), (Swap, 37)]), 37, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        let on = |k: &str| p.get(k).copied().unwrap_or(0);
        if on("short_hold") != 0 {
            ride(sim, c, 17, 1, 48, 26);
            sim.set_cd_with_delay(c, Skill, 492, 27);
            let f = table(79, &[(Attack, 72), (Skill, 75), (Burst, 74), (Dash, 74), (Jump, 74), (Swap, 72)]);
            return Ok(abil_info(f, 72, AnimState::Skill));
        }
        if on("hold") > 0 {
            let dur = on("hold").min(600) as i32;
            let hits = if dur >= 4 { (dur - 4) / 30 + 1 } else { 0 };
            ride(sim, c, 16, hits, 36 + dur, 14 + dur);
            sim.set_cd_with_delay(c, Skill, 480 + dur / 30 * 12, 14 + dur);
            let f = table(68, &[(Attack, 59), (Skill, 62), (Burst, 63), (Dash, 62), (Jump, 63), (Swap, 63)]);
            return Ok(abil_info_offset(f, 59, dur, AnimState::Skill));
        }
        let mut ai = hit(c, "Tail-Flicking Flying Kick", tag::ELEMENTAL_ART, Element::Dendro, t::SKILL_PRESS[sim.chars[c].talent_skill() as usize]);
        ai.strike_type = StrikeType::Slash;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        let ap = sim.combat.circle_on_target_fan(super::PLAYER, Some(pt(0.0, 0.5)), 2.5, 270.0);
        sim.queue_attack(ai, ap, 14, 14, vec![cb((c, true), particles)]);
        c6(sim, c);
        sim.queue_char_task(c, c, skill_shield, 14);
        sim.set_cd_with_delay(c, Skill, 480, 12);
        Ok(abil_info(table(38, &[(Attack, 34), (Skill, 34), (Burst, 34), (Dash, 35), (Jump, 35), (Swap, 33)]), 33, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let l = sim.chars[c].talent_burst() as usize;
        let more = if sim.chars[c].cons >= 1 { ((sim.char_max_hp(c) / 8000.0).pin() as i32).min(4) } else { 0 };
        st_of(sim, c).cardamoms = 6 + more;
        // how many cardamoms the enemies touch, and when; the others burst at the end
        let touched = p.get("hits").copied().unwrap_or(2).max(0) as i32;
        let delay = p.get("mine_delay").copied().unwrap_or(180) as i32;
        let mut mine = hit(c, "Cat Grass Cardamom Explosion", tag::ELEMENTAL_BURST, Element::Dendro, t::CARDAMOM[l]);
        mine.icd_tag = icd::TAG_ELEMENTAL_BURST;
        mine.can_be_defense_halted = true;
        mine.is_deployable = true;
        let take = |sim: &mut Sim, (c, ai): &(usize, AttackInfo)| {
            let snap = sim.snapshot(*c, &mut ai.clone());
            st_of(sim, *c).snap = Some(snap);
        };
        sim.queue_char_task(c, (c, mine.clone()), take, 34);
        let area = sim.combat.circle_hit(super::PLAYER, sim.primary(), None, 2.0);
        let mut ai = hit(c, "Secret Art: Surprise Dispatch", tag::ELEMENTAL_BURST, Element::Dendro, t::BURST[l]);
        ai.durability = 50.0;
        let ap = sim.circle_on_player(Some(pt(0.0, 3.0)), 6.0);
        sim.queue_char_task(c, (ai, ap), |sim, (ai, ap)| sim.queue_attack(ai.clone(), ap.clone(), 0, 0, vec![]), 38);
        sim.queue_char_task(c, (c, mine.clone(), area.clone(), touched, 0), cardamoms_burst, delay);
        sim.queue_char_task(c, (c, mine, area, i32::MAX, 18), cardamoms_burst, 800);
        c6(sim, c);
        sim.set_cd(c, Action::Burst, 900);
        sim.consume_energy(c, 7);
        use Action::*;
        Ok(abil_info(table(58, &[(Attack, 57), (Skill, 57), (Dash, 52), (Jump, 52), (Swap, 57)]), 52, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" => 13,
            "yelan-n0" => 6,
            _ => 0,
        }
    }
}
