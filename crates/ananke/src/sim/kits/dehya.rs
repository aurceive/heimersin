//! Dehya (pyro, claymore): in the field of her skill enemies that are hit take one more hit, and she takes a part of the
//! damage to the active hero on herself; in her burst she only punches, faster by presses.
//! Plunging attacks are not here: in gcsim she only plunges with the help of Xianyun.

use std::collections::BTreeMap;

use super::{abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, table};
use crate::num::{Num, lit};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, CbFn, Pos, Snapshot, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::geom::Point;
use crate::sim::mods::Mod;
use crate::sim::tables::{dehya as t, icd};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, StrikeType, TargetKind, TargetRef, st, tag, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Dehya;

#[derive(Clone, Default)]
struct State {
    /// The field has been moved once already.
    moved: bool,
    /// Where the field is, what it hits with and what her stats were when it was placed.
    at: Point,
    field: Option<(AttackInfo, Snapshot)>,
    /// What is left of a field that she has picked up, and of the pause before its next hit.
    saved: i32,
    saved_icd: i32,
    /// C2: the next hit of the field is stronger.
    angry: bool,
    /// Damage that she has taken on herself, and whether it is being paid.
    blood: Num,
    paying: bool,
    bleeds: bool,
    /// Punches of the burst, and the number of the last ordered one: older ones don't come.
    punches: i32,
    ordered: i32,
    /// C6: critical punches of the burst, four at most.
    crits: i32,
}

crate::canon_struct!(State { moved, at, field, saved, saved_icd, angry, blood, paying, bleeds, punches, ordered, crits });

const FIELD_KEY: &str = "dehya-field-status";
const FIELD_ICD_KEY: &str = "dehya-skill-icd";
const FIELD_HIT: &str = "Molten Inferno (DoT)";
const FIELD_DUR: i32 = 720;
/// A field picked up and placed again stands a little longer.
const PICKUP_GIFT: i32 = 24;
const SKILL_HITMARK: i32 = 20;
const RECAST_HITMARK: i32 = 40;
const BLOOD_KEY: &str = "dehya-redmanes-blood";
const A1_KEY: &str = "dehya-a1-reduction";
const A1_ICD_KEY: &str = "dehya-a1-icd";
const A4_ICD_KEY: &str = "dehya-a4-icd";
const BURST_KEY: &str = "dehya-burst";
const KICK_KEY: &str = "dehya-burst-kick";
const FIRST_PUNCH: i32 = 105;
const SLOW_PUNCH: i32 = 50;
const KICK_AT: i32 = 46;
const JUMP_KICK_KEY: &str = "dehya-jump-kick-window";
const C4_ICD_KEY: &str = "dehya-c4-icd";
const C6_ICD_KEY: &str = "dehya-c6-icd";

const ATTACK_HITMARKS: [i32; 4] = [22, 26, 26, 41];
const PUNCHES: [i32; 15] = [30, 30, 28, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27];

fn attack_frames() -> [Frames; 4] {
    [normal_cancel(22, 31), normal_cancel(26, 34), normal_cancel(26, 43), normal_cancel(41, 85)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 70.0;
    ch.normal_hit_num = 4;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("dehya");
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn in_burst(sim: &Sim, c: usize) -> bool {
    sim.status_active(c, BURST_KEY) || sim.status_active(c, KICK_KEY)
}

/// A pyro blow by her attack and max HP; C1 adds a share of max HP.
fn blow(sim: &Sim, c: usize, abil: &'static str, tag: u8, mult: f64, hp: f64) -> AttackInfo {
    let mut ai = hit(c, abil, tag, Element::Pyro, mult);
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = 50.0;
    let c1 = match (sim.chars[c].cons >= 1, tag == tag::ELEMENTAL_BURST) {
        (false, _) => 0.0,
        (true, false) => 0.036,
        (true, true) => 0.06,
    };
    ai.flat_dmg = sim.char_max_hp(c) * (hp + c1);
    ai
}

// --- the field ---

fn place_field(sim: &mut Sim, c: usize, dur: i32) {
    sim.add_status(c, FIELD_KEY, dur, false);
    let l = sim.chars[c].talent_skill() as usize;
    let mut ai = blow(sim, c, FIELD_HIT, tag::ELEMENTAL_ART, t::SKILL_DOT_ATK[l], t::SKILL_DOT_H_P[l]);
    ai.strike_type = StrikeType::Default;
    ai.poise_dmg = 0.0;
    ai.hitlag_halt_frames = 0.02 * 60.0;
    ai.hitlag_factor = 0.01;
    ai.is_deployable = true;
    let snap = sim.snapshot(c, &mut ai);
    st_of(sim, c).field = Some((ai, snap));
}

/// Places again the field that she has picked up, if there is one.
fn put_back(sim: &mut Sim, c: usize) -> i32 {
    std::mem::take(&mut st_of(sim, c).saved)
}

fn pick_up(sim: &mut Sim, &c: &usize) {
    if sim.chars[c].ascension >= 1 && !sim.status_active(c, A1_ICD_KEY) {
        sim.add_status(c, A1_ICD_KEY, 120, true);
        sim.add_status(c, A1_KEY, 360, true);
    }
    let f = sim.f;
    let (icd, left) = (sim.chars[c].status_duration(FIELD_ICD_KEY, f), sim.chars[c].status_duration(FIELD_KEY, f));
    let s = st_of(sim, c);
    s.saved_icd = icd;
    s.saved = left + PICKUP_GIFT;
    sim.add_task(c, |sim, &c| sim.delete_mod(c, FIELD_KEY), 1);
}

fn stand(sim: &mut Sim, c: usize, ahead: f64) -> Pos {
    let at = sim.circle_on_player(Some(pt(0.0, ahead)), 1.0).shape.pos();
    st_of(sim, c).at = at;
    Pos::Point(at)
}

fn in_field(sim: &Sim, c: usize) -> bool {
    let area = sim.combat.circle_on_target(Pos::Point(sim.kit_state_ref::<State>(c).at), None, 10.0);
    sim.status_active(c, FIELD_KEY) && sim.combat.player.within(&area)
}

fn field_hits(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Damage { target: TargetRef::Enemy(e), amount, .. } = a else { return };
    if !sim.status_active(c, FIELD_KEY) || sim.status_active(c, FIELD_ICD_KEY) || *amount == 0.0 {
        return;
    }
    let at = st_of(sim, c).at;
    let area = sim.combat.circle_on_target(Pos::Point(at), None, 10.0);
    if !sim.combat.enemies[*e].base.within(&area) {
        return;
    }
    sim.add_status(c, FIELD_ICD_KEY, 150, false);
    let Some((ai, snap)) = st_of(sim, c).field.clone() else { return };
    let ap = sim.combat.circle_on_target(Pos::Target(TargetRef::Enemy(*e)), None, 4.5);
    sim.queue_attack_with_snap(ai, snap, ap, 2, vec![]);
    if st_of(sim, c).angry {
        sim.add_task(c, |sim, &c| st_of(sim, c).angry = false, 3);
    }
    let d = sim.chars[c].particle_delay;
    sim.queue_particle("dehya", 1.0, Element::Pyro, d);
}

/// In the field a part of any damage goes to her, and she loses it little by little.
fn take_on(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Drain { char, share, external: true } = a else { return };
    let full = sim.char_max_hp(c) * 2.0;
    if **share <= 0.0 || st_of(sim, c).bleeds || !in_field(sim, c) || st_of(sim, c).blood >= full {
        return;
    }
    let taken = **share * t::SKILL_MITIGATION[sim.chars[c].talent_skill() as usize];
    **share -= taken;
    let amount = taken * sim.char_max_hp(*char);
    let s = st_of(sim, c);
    s.blood += amount;
    let paying = std::mem::replace(&mut s.paying, true);
    sim.add_status(c, BLOOD_KEY, 600, true);
    if !paying {
        sim.queue_char_task(c, c, bleed, 6);
    }
}

fn bleed(sim: &mut Sim, &c: &usize) {
    if !sim.status_active(c, BLOOD_KEY) {
        st_of(sim, c).paying = false;
        return;
    }
    sim.queue_char_task(c, c, bleed, 60);
    if sim.player.active == c && sim.current_state() == AnimState::Burst {
        return;
    }
    let mut dmg = st_of(sim, c).blood * 0.1;
    st_of(sim, c).blood -= dmg;
    if sim.status_active(c, A1_KEY) {
        dmg *= 0.4;
    }
    struck(sim, c, c);
    let left = sim.damage_shields(c, dmg, Element::Physical);
    if left > 0.0 {
        st_of(sim, c).bleeds = true;
        let share = left / sim.char_max_hp(c);
        sim.drain_by_damage(c, share);
        st_of(sim, c).bleeds = false;
    }
}

/// C2: a hit on the active hero in the field makes its next hit stronger.
fn struck(sim: &mut Sim, c: usize, who: usize) {
    if sim.chars[c].cons >= 2 && who == sim.player.active && in_field(sim, c) {
        st_of(sim, c).angry = true;
    }
}

// --- the burst ---

/// C4: punches and kicks give energy and heal her.
fn c4(sim: &Sim, c: usize) -> Option<CbFn> {
    if sim.chars[c].cons < 4 {
        return None;
    }
    cb(c, |sim, a, &c| {
        if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, C4_ICD_KEY) {
            sim.add_status(c, C4_ICD_KEY, 12, true);
            sim.add_energy(c, "dehya-c4", 1.5);
            let amount = sim.char_max_hp(c) * 0.025;
            sim.heal(c, c, amount);
        }
    })
}

/// C6: a critical punch makes the burst longer and its next hits stronger.
fn c6(sim: &Sim, c: usize) -> Option<CbFn> {
    if sim.chars[c].cons < 6 {
        return None;
    }
    cb(c, |sim, a, &c| {
        if a.target.kind() == TargetKind::Enemy
            && st_of(sim, c).crits < 4
            && !sim.status_active(c, C6_ICD_KEY)
            && sim.crit_proc("dehya-c6", 1.0)
        {
            sim.add_status(c, C6_ICD_KEY, 12, true);
            st_of(sim, c).crits += 1;
            sim.extend_status(c, BURST_KEY, 30);
        }
    })
}

fn punch(sim: &mut Sim, &(c, order): &(usize, i32)) {
    if st_of(sim, c).ordered != order || sim.player.active != c {
        return;
    }
    let l = sim.chars[c].talent_burst() as usize;
    let mut ai = blow(sim, c, "Flame-Mane's Fist", tag::ELEMENTAL_BURST, t::BURST_PUNCH_ATK[l], t::BURST_PUNCH_H_P[l]);
    ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
    let ap = sim.box_on_player(Some(pt(0.0, -2.8)), 5.0, 7.8);
    let cbs = vec![c4(sim, c), c6(sim, c)];
    sim.queue_attack(ai, ap, 0, 0, cbs);
    let goes_on = sim.status_active(c, BURST_KEY);
    let s = st_of(sim, c);
    s.ordered += 1;
    let order = s.ordered;
    if goes_on {
        s.punches += 1;
        sim.add_task((c, order), punch, SLOW_PUNCH);
    } else {
        sim.add_status(c, KICK_KEY, KICK_AT, true);
        sim.add_task((c, order), kick, KICK_AT);
    }
}

fn kick(sim: &mut Sim, &(c, order): &(usize, i32)) {
    if st_of(sim, c).ordered != order || sim.player.active != c {
        return;
    }
    let l = sim.chars[c].talent_burst() as usize;
    let mut ai = blow(sim, c, "Incineration Drive", tag::ELEMENTAL_BURST, t::BURST_KICK_ATK[l], t::BURST_KICK_H_P[l]);
    ai.poise_dmg = 100.0;
    let ap = sim.circle_on_player(Some(pt(0.0, 1.0)), 6.5);
    let cbs = vec![c4(sim, c)];
    sim.queue_attack(ai, ap, 0, 0, cbs);
    let dur = put_back(sim, c);
    if dur > 0 {
        // a frame later, so that the kick itself does not make the field hit
        let place = |sim: &mut Sim, &(c, dur): &(usize, i32)| {
            let icd = st_of(sim, c).saved_icd;
            sim.add_status(c, FIELD_ICD_KEY, icd, false);
            place_field(sim, c, dur);
        };
        sim.add_task((c, dur), place, 1);
    }
}

fn press_kick(sim: &mut Sim, c: usize) -> ActionInfo {
    use Action::*;
    let order = st_of(sim, c).ordered;
    sim.add_task((c, order), kick, KICK_AT);
    let f = table(76, &[(Skill, 71), (Dash, 73), (Jump, 73), (Swap, KICK_AT)]);
    abil_info(f, KICK_AT, AnimState::Idle)
}

/// A press of the attack or the skill in the burst.
fn press(sim: &mut Sim, c: usize) -> Option<ActionInfo> {
    let s = st_of(sim, c);
    s.ordered += 1;
    let (order, n) = (s.ordered, s.punches as usize);
    if sim.status_active(c, KICK_KEY) {
        return Some(press_kick(sim, c));
    }
    if !sim.status_active(c, BURST_KEY) {
        return None;
    }
    let h = PUNCHES[n];
    sim.add_task((c, order), punch, h);
    Some(abil_info(table(h, &[]), h, AnimState::Idle))
}

impl Kit for Dehya {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::CharacterSwap, "dehya-exit", c, |sim, _, &c| {
            if in_burst(sim, c) {
                sim.delete_mod(c, BURST_KEY);
                let dur = put_back(sim, c);
                if dur > 0 {
                    sim.queue_char_task(c, (c, dur), |sim, &(c, dur)| place_field(sim, c, dur), KICK_AT);
                }
            }
        });
        sim.subscribe(Ev::PlayerPreHpDrain, "dehya-field-dmgtaken", c, take_on);
        sim.subscribe(Ev::EnemyDamage, "dehya-skill", c, field_hits);
        if sim.chars[c].ascension >= 4 {
            sim.subscribe(Ev::PlayerHpDrain, "dehya-a4", c, |sim, a, &c| {
                if matches!(a, Args::Drain { share, .. } if **share <= 0.0) || sim.hp_above(c, 0.4) || sim.status_active(c, A4_ICD_KEY) {
                    return;
                }
                sim.add_status(c, A4_ICD_KEY, 1200, true);
                recover(sim, &(c, 0));
            });
        }
        let cons = sim.chars[c].cons;
        if cons >= 1 {
            sim.add_mod(c, Mod::stat_const("dehya-c1", -1, Some(st::HPP), one_stat(st::HPP, 0.2)));
        }
        if cons >= 2 {
            let m = Mod::attack("dehya-sanctum-dot-c2", -1, c, |sim, a, _, &c| {
                (a.info.abil == FIELD_HIT && sim.kit_state_ref::<State>(c).angry).then(|| one_stat(st::DMGP, 0.5))
            });
            sim.add_mod(c, m);
            sim.subscribe(Ev::PlayerHit, "dehya-c2", c, |sim, _, &c| {
                let who = sim.player.active;
                struck(sim, c, who);
            });
        }
        if cons >= 6 {
            let m = Mod::attack("dehya-c6", -1, c, |sim, a, _, &c| {
                (a.info.attack_tag == tag::ELEMENTAL_BURST).then(|| {
                    let mut m = zero_stats();
                    m[st::CR] = lit(0.1);
                    m[st::CD] = lit(0.15 * sim.kit_state_ref::<State>(c).crits as f64);
                    m
                })
            });
            sim.add_mod(c, m);
        }
        Ok(())
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        let moves = a == Action::Skill && sim.status_active(c, FIELD_KEY) && !st_of(sim, c).moved;
        if moves || matches!(a, Action::Skill | Action::Attack) && in_burst(sim, c) {
            return (true, Failure::None);
        }
        sim.default_action_ready(c, a, p)
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if let Some(r) = press(sim, c) {
            return Ok(r);
        }
        let n = sim.chars[c].normal_counter as usize;
        let mut ai = melee_hit(c, n, StrikeType::Blunt, t::ATTACK[n][sim.chars[c].talent_attack() as usize], [0.09, 0.10, 0.08, 0.12][n]);
        ai.poise_dmg = [93.33, 92.72, 115.14, 143.17][n];
        let ap = match n {
            1 => sim.box_on_player(Some(pt(0.0, -1.3)), 2.3, 4.3),
            3 => sim.box_on_player(Some(pt(0.0, -0.8)), 3.0, 4.3),
            _ => sim.circle_on_player(Some(pt(0.0, 0.5)), [2.2, 0.0, 1.8][n]),
        };
        let h = ATTACK_HITMARKS[n];
        sim.queue_attack(ai, ap, h, h, vec![]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    /// The second press while the field stands moves it, once.
    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if let Some(r) = press(sim, c) {
            return Ok(r);
        }
        use Action::*;
        let l = sim.chars[c].talent_skill() as usize;
        let stands = sim.status_active(c, FIELD_KEY);
        if stands && !std::mem::replace(&mut st_of(sim, c).moved, true) {
            let mut ai = blow(sim, c, "Ranging Flame", tag::ELEMENTAL_ART, t::SKILL_REPOSITION[l], 0.0);
            ai.hitlag_halt_frames = 0.02 * 60.0;
            ai.hitlag_factor = 0.01;
            pick_up(sim, &c);
            let icd = st_of(sim, c).saved_icd;
            sim.add_status(c, FIELD_ICD_KEY, RECAST_HITMARK + icd, false);
            let at = stand(sim, c, 0.5);
            let ap = sim.combat.circle_on_target(at, None, 6.0);
            let Some((_, snap)) = st_of(sim, c).field.clone() else { return Err("the field has no stats".into()) };
            sim.queue_attack_with_snap(ai, snap, ap, RECAST_HITMARK, vec![]);
            let place = |sim: &mut Sim, &c: &usize| {
                if sim.chars[c].cons >= 2 {
                    st_of(sim, c).saved += 360;
                }
                let dur = st_of(sim, c).saved;
                place_field(sim, c, dur);
            };
            sim.add_task(c, place, RECAST_HITMARK + 1);
            let f = table(74, &[(Skill, 45), (Burst, 45), (Dash, 45), (Jump, 49), (Swap, 44)]);
            return Ok(abil_info(f, 44, AnimState::Skill));
        }
        let s = st_of(sim, c);
        s.moved = false;
        s.angry = false;
        let mut ai = blow(sim, c, "Molten Inferno", tag::ELEMENTAL_ART, t::SKILL[l], 0.0);
        let snap = sim.snapshot(c, &mut ai);
        let at = stand(sim, c, 0.8);
        let ap = sim.combat.circle_on_target(at, None, 5.0);
        if let Some(field) = &mut st_of(sim, c).field {
            // an old field that still stands hits with her new stats
            field.1 = snap.clone();
        }
        sim.queue_attack_with_snap(ai, snap, ap, SKILL_HITMARK, vec![]);
        // the hit of the skill itself does not count for the field
        sim.add_status(c, FIELD_ICD_KEY, SKILL_HITMARK + 1, false);
        if stands {
            sim.add_task(c, pick_up, SKILL_HITMARK - 1);
        }
        sim.add_task(c, |sim, &c| place_field(sim, c, FIELD_DUR), SKILL_HITMARK + 1);
        sim.set_cd_with_delay(c, Skill, 1200, 18);
        let f = table(39, &[(Skill, 30), (Burst, 29), (Dash, 26), (Jump, 28), (Swap, 25)]);
        Ok(abil_info(f, 25, AnimState::Skill))
    }

    /// Four seconds of fists: `attack` or `skill` for a faster punch, without presses they come by themselves.
    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let s = st_of(sim, c);
        s.crits = 0;
        s.saved = 0;
        if sim.status_active(c, FIELD_KEY) {
            pick_up(sim, &c);
        }
        let begin = |sim: &mut Sim, &c: &usize| {
            let s = st_of(sim, c);
            s.ordered = 0;
            s.punches = 0;
            sim.add_status(c, BURST_KEY, 246, true);
            punch(sim, &(c, 0));
        };
        sim.add_task(c, begin, FIRST_PUNCH);
        sim.consume_energy(c, 15);
        sim.set_cd_with_delay(c, Action::Burst, 1080, 1);
        Ok(abil_info(table(FIRST_PUNCH, &[]), FIRST_PUNCH, AnimState::Burst))
    }

    fn dash(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let length = sim.dash_length(c);
        let punching = sim.status_active(c, BURST_KEY);
        let first = if punching { 7 } else { length };
        if punching {
            sim.add_status(c, JUMP_KICK_KEY, 17, false);
        }
        sim.default_dash(c, p);
        let frames = |sim: &Sim, a: Action, &(c, first, length): &(usize, i32, i32)| {
            if a == Action::Jump && sim.status_active(c, BURST_KEY) { first } else { length }
        };
        Ok(ActionInfo::new((c, first, length), frames, length, first, AnimState::Dash))
    }

    /// In the burst a jump right after a dash is the last kick, and any other jump ends the burst.
    fn jump(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let punching = sim.status_active(c, BURST_KEY);
        if punching && sim.status_active(c, JUMP_KICK_KEY) {
            st_of(sim, c).ordered += 1;
            sim.delete_mod(c, JUMP_KICK_KEY);
            return Ok(press_kick(sim, c));
        }
        if sim.status_active(c, KICK_KEY) {
            return Err("can't jump cancel burst kick".into());
        }
        if punching {
            st_of(sim, c).ordered = -1;
            sim.delete_mod(c, BURST_KEY);
            let dur = put_back(sim, c);
            if dur > 0 {
                place_field(sim, c, dur);
            }
        }
        sim.default_jump(c, p)
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if matches!(k, "xingqiu-n0" | "yelan-n0") { 22 } else { 0 }
    }
}

/// A4: below 40 % HP she heals a fifth of it, and five times a little more.
fn recover(sim: &mut Sim, &(c, times): &(usize, i32)) {
    let amount = sim.char_max_hp(c) * if times == 0 { 0.2 } else { 0.06 };
    sim.heal(c, c, amount);
    if times < 5 {
        sim.queue_char_task(c, (c, times + 1), recover, 120);
    }
}
