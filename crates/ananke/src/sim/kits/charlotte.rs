//! Charlotte (cryo, catalyst): her photos mark the enemies and heal the party.
//! A1 is not here: it needs an enemy to fall, and the fight ends with that. Plunging attacks need Xianyun in gcsim.

use std::collections::BTreeMap;

use super::{abil_info, abil_info_offset, attack_info, from_fontaine, hit, one_stat, table};
use crate::num::{Num, num};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackInfo, AttackPattern, Pos, Snapshot, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::geom::Point;
use crate::sim::mods::Mod;
use crate::sim::tables::{charlotte as t, icd};
use crate::sim::task::task;
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetRef, st, tag, total_atk};
use crate::sim::{Sim, SimResult};

pub struct Charlotte;

#[derive(Clone, Default)]
struct State {
    /// When every enemy was marked: the ticks of an older mark stop.
    marks: BTreeMap<usize, At>,
    /// Enemies that the last skill has marked, five at most, and those that C2 has counted, three at most.
    marked: i32,
    c2: i32,
    /// C4: hits of the last twenty seconds that gave energy.
    c4: i32,
    /// C1: the healing now comes from her photos.
    photo: bool,
    /// The skill that has already given particles.
    paid: i32,
}

crate::canon_struct!(State { marks, marked, c2, c4, photo } time { paid });

/// The marks of a pressed and of a held skill.
const MARK_KEYS: [&str; 2] = ["charlotte-e", "charlotte-hold-e"];
const MARK_EVERY: i32 = 90;
const C1_KEY: &str = "charlotte-c1";
const C6_ICD_KEY: &str = "charlotte-c6-icd";
const ARKHE_ICD_KEY: &str = "spiritbreath-thorn-icd";
const PHOTO: &str = "Still Photo: Comprehensive Confirmation";
const KAMERA: &str = "Still Photo: Kamera";
const PHOTO_AT: i32 = 53;
const KAMERA_AT: [i32; 8] = [95, 119, 143, 166, 179, 203, 226, 249];

const ATTACK_HITMARKS: [i32; 3] = [13, 25, 31];

fn attack_frames() -> [Frames; 3] {
    use Action::*;
    [
        table(32, &[(Attack, 23), (Charge, 25), (Skill, 5), (Burst, 5), (Dash, 5), (Jump, 6), (Swap, 12)]),
        table(45, &[(Attack, 35), (Charge, 26), (Skill, 15), (Burst, 17), (Dash, 16), (Jump, 16), (Swap, 16)]),
        table(74, &[(Charge, 66), (Skill, 14), (Burst, 7), (Dash, 8), (Jump, 7), (Walk, 70), (Swap, 4)]),
    ]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 80.0;
    ch.normal_hit_num = 3;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("charlotte");
    ch.state = Box::new(State { paid: -1, ..State::default() });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

// --- the marks ---

/// The skill has hit: particles once, a mark on every enemy, and attack for her with C2.
fn focused(sim: &mut Sim, a: &AttackCb<'_>, &(c, held): &(usize, bool)) {
    let TargetRef::Enemy(e) = a.target else { return };
    let src = a.atk.source_frame;
    if std::mem::replace(&mut st_of(sim, c).paid, src) != src {
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("charlotte", if held { 5.0 } else { 3.0 }, Element::Cryo, d);
    }
    if st_of(sim, c).marked < 5 {
        let f = At(sim.f);
        let s = st_of(sim, c);
        s.marked += 1;
        s.marks.insert(e, f);
        for k in MARK_KEYS {
            sim.enemy_delete_status(e, k);
        }
        sim.enemy_add_status(e, MARK_KEYS[held as usize], if held { 774 } else { 408 }, true);
        sim.queue_enemy_task(e, task((c, e, f, held), mark_tick), MARK_EVERY);
    }
    if sim.chars[c].cons >= 2 && st_of(sim, c).c2 < 3 {
        st_of(sim, c).c2 += 1;
        let by = 0.1 * st_of(sim, c).c2 as f64;
        sim.add_mod(c, Mod::stat_const("charlotte-c2", 720, Some(st::ATKP), one_stat(st::ATKP, by)).hitlag());
    }
}

fn mark_tick(sim: &mut Sim, &(c, e, src, held): &(usize, usize, At, bool)) {
    if st_of(sim, c).marks.get(&e).is_none_or(|s| s.0 != src.0) || !marked(sim, e, held) {
        return;
    }
    let l = sim.chars[c].talent_skill() as usize;
    let (abil, mult) = if held { ("Focused Impression Mark", t::SKILL_HOLD_MARK[l]) } else { ("Snappy Silhouette Mark", t::SKILL_PRESS_MARK[l]) };
    let mut ai = hit(c, abil, tag::ELEMENTAL_ART, Element::Cryo, mult);
    ai.icd_tag = icd::TAG_CHARLOTTE_MARK;
    ai.icd_group = icd::GROUP_CHARLOTTE_MARK;
    let ap = sim.combat.single_target(sim.combat.enemies[e].base.key);
    sim.queue_attack(ai, ap, 0, 0, vec![]);
    sim.add_task((c, e, src, held), mark_tick, MARK_EVERY);
}

fn marked(sim: &Sim, e: usize, held: bool) -> bool {
    sim.combat.enemies[e].status_active(MARK_KEYS[held as usize], sim.f)
}

// --- healing ---

/// Healing by a photo, of one hero or of all.
fn photo_heal(sim: &mut Sim, c: usize, who: Option<usize>, amount: Num, bonus: Num) {
    st_of(sim, c).photo = true;
    match who {
        Some(who) => sim.heal_with(c, who, amount, bonus),
        None => sim.heal_all_with(c, amount, bonus),
    }
    st_of(sim, c).photo = false;
}

/// C1: a hero healed by her photos is healed every two seconds for six more.
fn c1(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Heal { to, .. } = *a else { return };
    if st_of(sim, c).photo && !sim.status_active(to, C1_KEY) {
        sim.add_status(to, C1_KEY, 360, true);
        verify(sim, &(c, to));
    }
}

fn verify(sim: &mut Sim, &(c, who): &(usize, usize)) {
    if sim.status_active(who, C1_KEY) {
        let amount = sim.char_total_atk(c) * 0.8;
        sim.heal(c, who, amount);
        sim.queue_char_task(who, (c, who), verify, 120);
    }
}

/// C6: a hit of the active hero on an enemy with the mark of a held skill calls one more photo.
fn c6(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Damage { target: TargetRef::Enemy(e), atk, .. } = a else { return };
    if atk.info.actor != sim.player.active
        || !matches!(atk.info.attack_tag, tag::NORMAL | tag::EXTRA)
        || sim.status_active(c, C6_ICD_KEY)
        || !marked(sim, *e, true)
    {
        return;
    }
    sim.add_status(c, C6_ICD_KEY, 360, true);
    let mut ai = hit(c, "A Summation of Interest (C6)", tag::ELEMENTAL_BURST, Element::Cryo, 1.8);
    ai.hitlag_factor = 0.02;
    ai.can_be_defense_halted = true;
    ai.is_deployable = true;
    let at = sim.combat.enemies[*e].base.pos();
    let shoot = |sim: &mut Sim, (c, ai, at): &(usize, AttackInfo, Point)| {
        let ap = sim.combat.circle_on_target(Pos::Point(*at), None, 3.5);
        sim.queue_attack(ai.clone(), ap, 0, 0, vec![]);
        if sim.combat.player.within(&sim.combat.circle_on_target(Pos::Point(*at), None, 5.0)) {
            let (who, amount) = (sim.player.active, sim.char_total_atk(*c) * 0.42);
            let bonus = sim.char_stat(*c, st::HEAL);
            photo_heal(sim, *c, Some(who), amount, bonus);
        }
    };
    sim.add_task((c, ai, at), shoot, 14);
}

type Photo = (usize, AttackInfo, Snapshot, AttackPattern, AttackPattern, Num, Num);

fn kamera(sim: &mut Sim, (c, ai, snap, hits, heals, amount, bonus): &Photo) {
    sim.queue_attack_with_snap(ai.clone(), snap.clone(), hits.clone(), 0, vec![]);
    if sim.combat.player.within(heals) {
        let who = sim.player.active;
        photo_heal(sim, *c, Some(who), *amount, *bonus);
    }
}

// --- the charged attack ---

fn charged(sim: &mut Sim, &(c, at): &(usize, Point)) {
    let ai = hit(c, "Charge Attack", tag::EXTRA, Element::Cryo, t::CHARGE[sim.chars[c].talent_attack() as usize]);
    let ap = sim.combat.circle_on_target(Pos::Point(at), None, 2.5);
    sim.queue_attack(ai, ap, 0, 0, vec![]);
    sim.queue_char_task(c, (c, at), thorn, 30);
}

fn thorn(sim: &mut Sim, &(c, at): &(usize, Point)) {
    if sim.status_active(c, ARKHE_ICD_KEY) {
        return;
    }
    sim.add_status(c, ARKHE_ICD_KEY, 360, true);
    let mut ai = hit(c, "Spiritbreath Thorn (charlotte)", tag::EXTRA, Element::Cryo, t::ARKHE[sim.chars[c].talent_attack() as usize]);
    ai.strike_type = StrikeType::Pierce;
    ai.durability = 0.0;
    ai.ignore_infusion = true;
    let ap = sim.combat.circle_on_target(Pos::Point(at), None, 2.5);
    sim.queue_attack(ai, ap, 0, 0, vec![]);
}

impl Kit for Charlotte {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension >= 4 {
            let own = (0..sim.chars.len()).filter(|&i| i != c && from_fontaine(&sim.chars[i].key)).count();
            let mut bonus = one_stat(st::HEAL, 0.05 * own as f64);
            bonus[st::CRYOP] = num(0.05 * (sim.chars.len() - 1 - own) as f64);
            sim.add_mod(c, Mod::stat_const("charlotte-a4", -1, None, bonus));
        }
        if sim.chars[c].cons >= 1 {
            sim.subscribe(Ev::Heal, C1_KEY, c, c1);
        }
        if sim.chars[c].cons >= 4 {
            sim.subscribe(Ev::EnemyHit, "charlotte-c4", c, |sim, a, &c| {
                let Args::Hit { target: TargetRef::Enemy(e), atk } = a else { return };
                let hers = atk.info.abil == PHOTO || atk.info.abil == KAMERA;
                if !hers || st_of(sim, c).c4 == 5 || !marked(sim, *e, false) && !marked(sim, *e, true) {
                    return;
                }
                if st_of(sim, c).c4 == 0 {
                    sim.add_task(c, |sim, &c| st_of(sim, c).c4 = 0, 1200);
                }
                atk.snapshot.stats[st::DMGP] += 0.1;
                sim.add_energy(c, "charlotte-c4", 2.0);
                st_of(sim, c).c4 += 1;
            });
        }
        if sim.chars[c].cons >= 6 {
            sim.subscribe(Ev::EnemyDamage, "charlotte-c6", c, c6);
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let h = ATTACK_HITMARKS[n];
        let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Cryo, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        let ap = sim.combat.circle_on_target(sim.primary(), None, if n == 2 { 2.0 } else { 1.0 });
        sim.queue_attack(ai, ap, h, h, vec![]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], [5, 15, 4][n]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let held = sim.player.last_action.param.get("hold").is_some_and(|&h| h != 0);
        let windup = match sim.current_state() {
            AnimState::NormalAttack => 14,
            AnimState::Skill if !held => 8,
            AnimState::Burst => 3,
            _ => 0,
        };
        let at = sim.combat.pos_of(sim.primary());
        sim.queue_char_task(c, (c, at), charged, 67 - windup);
        use Action::*;
        let f = table(84, &[(Attack, 79), (Skill, 71), (Burst, 71), (Dash, 21), (Jump, 21), (Walk, 74), (Swap, 60)]);
        Ok(abil_info_offset(f, 21, -windup, AnimState::ChargeAttack))
    }

    /// `hold` is how many frames she aims after the camera is up.
    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let hold = p.get("hold").copied().unwrap_or(0).min(809) as i32;
        let held = hold != 0;
        let hold = if held { hold.max(1) } else { 0 };
        let l = sim.chars[c].talent_skill() as usize;
        let (abil, mult) = if held {
            ("Framing: Freezing Point Composition (Hold)", t::SKILL_HOLD[l])
        } else {
            ("Framing: Freezing Point Composition", t::SKILL_PRESS[l])
        };
        let mut ai = hit(c, abil, tag::ELEMENTAL_ART, Element::Cryo, mult);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        let s = st_of(sim, c);
        (s.marked, s.c2) = (0, 0);
        let ap = if held { sim.box_on_player(Some(super::pt(1.3, 0.0)), 4.5, 30.0) } else { sim.box_on_player(None, 4.0, 8.0) };
        let (h, cd, wait) = if held { (hold + 111, 1080, hold + 109) } else { (31, 720, 29) };
        sim.queue_attack(ai, ap, 0, h, vec![cb((c, held), focused)]);
        sim.set_cd_with_delay(c, Action::Skill, cd, wait);
        use Action::*;
        if held {
            let f = table(137, &[(Attack, 132), (Charge, 132), (Skill, 130), (Burst, 130), (Walk, 136), (Swap, 134)]);
            return Ok(abil_info_offset(f, 130, hold, AnimState::Skill));
        }
        let f = table(49, &[(Attack, 42), (Skill, 48), (Burst, 42), (Dash, 42), (Jump, 42), (Walk, 42), (Swap, 41)]);
        Ok(abil_info(f, 41, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let l = sim.chars[c].talent_burst() as usize;
        let mut ai = hit(c, PHOTO, tag::ELEMENTAL_BURST, Element::Cryo, t::BURST[l]);
        ai.durability = 50.0;
        let center = Some(super::pt(0.0, 4.5));
        let (hits, heals) = (sim.circle_on_player(center, 6.0), sim.circle_on_player(center, 7.0));
        let snap = sim.snapshot(c, &mut ai);
        let (atk, bonus) = (total_atk(&snap.stats), snap.stats[st::HEAL]);
        let first = atk * t::BURST_INITIAL_HEAL_PER[l] + t::BURST_INITIAL_HEAL_FLAT[l];
        let more = atk * t::BURST_DOT_HEAL_PER[l] + t::BURST_DOT_HEAL_FLAT[l];
        sim.queue_attack(ai.clone(), hits.clone(), 0, PHOTO_AT, vec![]);
        ai.abil = KAMERA.into();
        ai.mult = num(t::BURST_DOT[l]);
        ai.icd_tag = icd::TAG_CHARLOTTE_KAMERA;
        ai.icd_group = icd::GROUP_CHARLOTTE_KAMERA;
        ai.durability = 25.0;
        sim.add_task(
            (first, (c, ai, snap, hits, heals, more, bonus)),
            |sim, (first, photo)| {
                let (c, bonus) = (photo.0, photo.6);
                photo_heal(sim, c, None, *first, bonus);
                for at in KAMERA_AT {
                    sim.add_task(photo.clone(), kamera, at - PHOTO_AT);
                }
            },
            PHOTO_AT,
        );
        sim.consume_energy(c, 7);
        sim.set_cd(c, Action::Burst, 1200);
        use Action::*;
        let f = table(70, &[(Attack, 68), (Charge, 68), (Skill, 69), (Dash, 57), (Jump, 58), (Swap, 68)]);
        Ok(abil_info(f, 57, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" => 6,
            "yelan-n0" => 4,
            _ => 0,
        }
    }
}
