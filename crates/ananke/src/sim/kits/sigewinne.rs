//! Sigewinne (hydro, bow): her bubble bounces, heals the others and hits with her max HP; droplets that she picks up
//! give her a Bond of Life, and energy when it is paid. The burst goes on until its end or until a dash or a jump. No
//! plunging attacks: gcsim has none. In the game droplets fall at random points; here every one lies in the middle of
//! its area.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, arrow, attack_info, hit, normal_cancel, one_stat, pt, set, table};
use crate::num::{Num, Real, num};
use crate::sim::action::{ActionInfo, Frames, removed_fn};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackEvent, CbFn, Gadget, GadgetTyp, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::geom::offset_point;
use crate::sim::mods::Mod;
use crate::sim::shield::{Shield, ShieldType};
use crate::sim::tables::{icd, sigewinne as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Sigewinne;

#[derive(Clone, Default)]
struct State {
    /// The size of the bubble: each step is 5% of its damage and healing.
    size: i32,
    /// When the bubble was let go.
    bubble: i32,
    /// The bubble has yet to bring particles.
    pays: bool,
    /// The Bond of Life paid since the last energy for it.
    paid: Num,
    /// Stacks of A1.
    quills: i32,
    /// When the burst began to hit, and how long it lasts up to its next hit.
    burst: i32,
    until_hit: i32,
    /// The burst was stopped by the number of its hits: only a dash or a jump can follow.
    cut: bool,
    /// When she came to the field.
    came: i32,
}

crate::canon_struct!(State { size, pays, paid, quills, until_hit, cut } time { bubble, burst, came });

const BUBBLE: &str = "Rebound Hydrotherapy";
const SKILL_KEY: &str = "sigewinne-skill";
const QUILL_KEY: &str = "sigewinne-convalescence";
const THORN_ICD_KEY: &str = "sigewinne-aligned-icd";
const STEP: f64 = 0.05;
const SKILL_CD: i32 = 1080;

/// Frames of the burst before its first hit.
const WINDUP: i32 = 99;
const HIT_EVERY: i32 = 25;
/// No swap while the burst goes.
const NO_SWAP: i32 = i16::MAX as i32;

const ATTACK_HITMARKS: [i32; 3] = [12, 14, 38];

fn attack_frames() -> [Frames; 3] {
    use Action::*;
    [set(normal_cancel(12, 33), Attack, 20), set(normal_cancel(14, 40), Attack, 36), set(normal_cancel(38, 82), Walk, 67)]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 70.0;
    ch.normal_hit_num = 3;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.body = super::body("sigewinne");
    ch.state = Box::new(State { burst: -1, ..State::default() });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

/// She has to dash or jump out of a burst stopped before its end.
fn not_after_cut(sim: &mut Sim, c: usize, what: &str) -> KResult<()> {
    if st_of(sim, c).cut { Err(format!("sigewinne: {what} cannot stop her burst")) } else { Ok(()) }
}

// --- droplets and the Bond of Life ---

fn droplets(sim: &Sim) -> Vec<i32> {
    let ahead = sim.combat.circle_on_target_fan(PLAYER, None, 14.0, 80.0);
    let around = sim.box_on_player(Some(pt(0.0, -7.0)), 8.0, 18.0);
    let near = |g: &&Gadget| g.typ.is_droplet() && (g.base.within(&around) || g.base.within(&ahead));
    sim.combat.gadgets.iter().flatten().filter(near).map(|g| g.base.key).collect()
}

fn pick_up(sim: &mut Sim, c: usize, most: usize) {
    for key in droplets(sim).into_iter().take(most) {
        sim.kill_gadget(key);
        sim.change_debt(c, num(0.1));
    }
}

fn spawn_droplets(sim: &mut Sim, _: &()) {
    for _ in 0..2 {
        let p = &sim.combat.player;
        let mut g = Gadget::new(sim, offset_point(p.pos(), pt(0.0, 1.5), p.direction), 1.0, GadgetTyp::SourcewaterDropletSigewinne);
        g.duration = 878;
        sim.add_gadget(g);
    }
}

/// The Bond of Life that is paid in full turns into energy.
fn debt_paid(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Debt { char, change, .. } = *a else { return };
    if char != c {
        return;
    }
    if change < 0.0 {
        let hp = sim.char_max_hp(c);
        let s = st_of(sim, c);
        s.paid = s.paid - change * hp;
    }
    if sim.chars[c].hp_debt > 0.0 || st_of(sim, c).paid < 0.0001 {
        return;
    }
    let paid = std::mem::replace(&mut st_of(sim, c).paid, num(0.0));
    sim.add_energy(c, "sigewinne-skill", (paid / 2000.0).min(5.0).pin());
}

// --- the bubble ---

/// Bounce `n`, from zero, of the bubble let go at `src`.
fn bounce(sim: &mut Sim, (c, At(src), n, ae): &(usize, At, i32, AttackEvent)) {
    let (c, n) = (*c, *n);
    if st_of(sim, c).bubble != *src || !sim.status_active(c, SKILL_KEY) {
        return;
    }
    let cons = sim.chars[c].cons;
    let target = sim.primary();
    let mut hit_now = ae.clone();
    hit_now.pattern = sim.combat.circle_on_target(target, None, 1.0);
    hit_now.source_frame = sim.f;
    sim.queue_attack_event(hit_now, 0);
    thorn(sim, c);

    let l = sim.chars[c].talent_skill() as usize;
    let more = f64::from(st_of(sim, c).size) * STEP;
    for to in (0..sim.chars.len()).filter(|&i| i != c) {
        let amount = sim.char_max_hp(c) * t::BOLSTERING_BUBBLEBALM_HEALING_PCT[l] + t::BOLSTERING_BUBBLEBALM_HEALING_FLAT[l];
        let bonus = sim.char_stat(c, st::HEAL) + more;
        sim.heal_with(c, to, amount, bonus);
        c6(sim, c);
    }
    if cons >= 1 {
        st_of(sim, c).quills += 1;
    }
    if n == if cons >= 1 { 7 } else { 4 } {
        // the last one is for her
        let bonus = sim.char_stat(c, st::HEAL) + more;
        sim.heal_with(c, c, sim.char_max_hp(c) * 0.5, bonus);
        c6(sim, c);
        sim.delete_mod(c, SKILL_KEY);
        return;
    }
    if cons < 1 || n > 2 {
        let s = st_of(sim, c);
        s.size = (s.size - 1).max(0);
    }
    sim.add_task((c, At(*src), n + 1, ae.clone()), bounce, 107);
}

fn thorn(sim: &mut Sim, c: usize) {
    if sim.status_active(c, THORN_ICD_KEY) {
        return;
    }
    sim.add_status(c, THORN_ICD_KEY, 600, true);
    let mut ai = hit(c, "Spiritbreath Thorn (sigewinne)", tag::ELEMENTAL_ART, Element::Hydro, 0.0);
    ai.flat_dmg = sim.char_max_hp(c) * t::SURGING_BLADE_D_M_G[sim.chars[c].talent_skill() as usize];
    ai.durability = 0.0;
    ai.strike_type = StrikeType::Pierce;
    ai.hitlag_factor = 0.01;
    let ap = sim.combat.circle_on_target(sim.primary(), None, 3.0);
    sim.queue_attack(ai, ap, 40, 40, vec![]);
}

fn particle_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() == TargetKind::Enemy && std::mem::take(&mut st_of(sim, c).pays) {
            let d = sim.chars[c].particle_delay;
            sim.queue_particle("sigewinne", 4.0, Element::Hydro, d);
        }
    })
}

/// A1: skills of the others hit harder while she has quills.
fn a1(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Hit { atk, .. } = a else { return };
    let who = atk.info.actor;
    if !matches!(atk.info.attack_tag, tag::ELEMENTAL_ART | tag::ELEMENTAL_ART_HOLD) || who == c || who == sim.player.active {
        return;
    }
    if !sim.status_active(c, QUILL_KEY) || st_of(sim, c).quills == 0 {
        return;
    }
    st_of(sim, c).quills -= 1;
    let (part, most) = if sim.chars[c].cons >= 1 { (0.1, 3500.0) } else { (0.08, 2800.0) };
    atk.info.flat_dmg += ((sim.char_max_hp(c) - 30000.0).max(0.0) * part).min(most);
}

// --- constellations ---

fn c2_cb(sim: &Sim, c: usize) -> Option<CbFn> {
    if sim.chars[c].cons < 2 {
        return None;
    }
    cb((), |sim, a, _| {
        if let TargetRef::Enemy(e) = a.target {
            if a.damage != 0.0 {
                sim.enemy_add_resist_mod(e, "sigewinne-c2", 480, true, Element::Hydro, -0.35);
            }
        }
    })
}

/// C2: a shield for the time of the animation.
fn c2_shield(sim: &mut Sim, c: usize) {
    if sim.chars[c].cons < 2 {
        return;
    }
    let (src, hp) = (sim.f, sim.char_max_hp(c) * 0.3);
    sim.add_shield(Shield {
        owner: c,
        target: c as i32,
        typ: ShieldType::SigewinneC2,
        name: "Bubbly Shield (C2)",
        src,
        ele: Element::Hydro,
        hp,
        em_bonus: num(0.0),
        expires: src + 900,
    });
}

fn c2_shield_ends(sim: &mut Sim, src: i32) {
    let f = sim.f;
    if let Some(s) = sim.shields.list.iter_mut().find(|s| s.typ == ShieldType::SigewinneC2 && s.src == src) {
        s.expires = f + 1;
    }
}

/// C6: any of her healing makes the crits of the burst better.
fn c6(sim: &mut Sim, c: usize) {
    if sim.chars[c].cons < 6 {
        return;
    }
    let m = Mod::attack("sigewinne-c6", 900, c, |sim, atk, _, &c| {
        (atk.info.attack_tag == tag::ELEMENTAL_BURST).then(|| {
            let hp = sim.char_max_hp(c) / 1000.0;
            let mut m = one_stat(st::CD, (hp * 0.022).min(1.1));
            m[st::CR] = (hp * 0.004).min(0.2);
            m
        })
    });
    sim.add_mod(c, m.hitlag());
}

// --- the burst ---

fn burst_len(sim: &Sim, c: usize) -> i32 {
    if sim.chars[c].cons >= 4 { 425 - WINDUP } else { 241 - WINDUP }
}

fn end_lag() -> Frames {
    use Action::*;
    table(30, &[(Attack, 28), (Swap, 4), (Walk, 17), (Dash, 0), (Jump, 0)])
}

/// Hit number `n` of the burst that began at `src`, at most `most` of them (0 — while it lasts). `last` — the very end.
fn wave(sim: &mut Sim, &(c, At(src), n, most, last): &(usize, At, i64, i64, bool)) {
    let len = burst_len(sim, c);
    if st_of(sim, c).burst != src || sim.f > src + len {
        return;
    }
    let swap = end_lag()[Action::Swap as usize];
    if last {
        sim.player.swap_cd = swap;
        return;
    }
    let mut ai = hit(c, "Super Saturated Syringing", tag::ELEMENTAL_BURST, Element::Hydro, 0.0);
    ai.flat_dmg = sim.char_max_hp(c) * t::BURST_D_M_G[sim.chars[c].talent_burst() as usize];
    ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
    ai.icd_group = icd::GROUP_SIGEWINNE_BURST;
    ai.hitlag_factor = 0.01;
    let ap = sim.box_on_player(None, 4.0, 10.0);
    let c2 = c2_cb(sim, c);
    sim.queue_attack(ai, ap, 0, 0, vec![c2]);
    if n == most {
        st_of(sim, c).cut = true;
        sim.player.swap_cd = swap;
        return;
    }
    let next = sim.f - src + HIT_EVERY;
    sim.add_task((c, At(src), n + 1, most, false), wave, HIT_EVERY);
    let until = st_of(sim, c).until_hit;
    if next > len {
        sim.add_task((c, At(src), n + 1, most, true), wave, len - until);
    }
    st_of(sim, c).until_hit = next.min(len);
}

impl Kit for Sigewinne {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        let asc = sim.chars[c].ascension;
        if asc >= 1 {
            sim.subscribe(Ev::EnemyHit, "sigewinne-convalescence-hook", c, a1);
        }
        if asc >= 4 {
            let m = Mod::stat("sigewinne-a4", -1, Some(st::HEAL), (), |sim, _| {
                let debt = (0..sim.chars.len()).fold(num(0.0), |sum, i| sum + sim.chars[i].hp_debt * sim.char_max_hp(i));
                Some(one_stat(st::HEAL, (debt * (0.03 / 1000.0)).min(0.3)))
            });
            sim.add_mod(c, m);
        }
        let m = Mod::attack("sigewinne-bubble-tier", -1, c, |sim, atk, _, &c| {
            let size = sim.kit_state_ref::<State>(c).size;
            (size > 0 && atk.info.abil == BUBBLE).then(|| one_stat(st::DMGP, f64::from(size) * STEP))
        });
        sim.add_mod(c, m);
        sim.subscribe(Ev::HpDebt, "sigewinne-hpdebt-hook", c, debt_paid);
        sim.subscribe(Ev::CharacterSwap, "sigewinne-swap", c, |sim, a, &c| {
            if matches!(a, Args::Swap { next, .. } if *next == c) {
                st_of(sim, c).came = sim.f;
            }
        });
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        not_after_cut(sim, c, "a normal attack")?;
        let n = sim.chars[c].normal_counter as usize;
        let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Physical, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
        ai.strike_type = StrikeType::Pierce;
        let ap = if n == 0 { arrow(sim) } else { sim.combat.circle_on_target(sim.primary(), None, 1.0) };
        let h = ATTACK_HITMARKS[n];
        sim.queue_attack(ai, ap, h, h + p.get("travel").copied().unwrap_or(10) as i32, vec![]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    /// `hold=2` waits for the small bubble that follows the arrow.
    fn aimed(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        not_after_cut(sim, c, "an aimed shot")?;
        let get = |k, d| p.get(k).copied().unwrap_or(d) as i32;
        let l = sim.chars[c].talent_attack() as usize;
        let hold = get("hold", 1);
        let (h, len) = match hold {
            0 => (14, 23),
            1 => (86, 94),
            2 => (103, 112),
            h => return Err(format!("invalid hold param supplied, got {h}")),
        };
        let mut ai = if hold == 0 {
            hit(c, "Aimed Shot", tag::EXTRA, Element::Physical, t::AIM[l])
        } else {
            hit(c, "Fully-Charged Aimed Shot", tag::EXTRA, Element::Hydro, t::FULLAIM[l])
        };
        ai.icd_tag = icd::TAG_EXTRA_ATTACK;
        ai.icd_group = icd::GROUP_SIGEWINNE;
        ai.strike_type = StrikeType::Pierce;
        ai.hit_weak_point = get("weakspot", 0) == 1;
        ai.hitlag_halt_frames = 0.12 * 60.0;
        ai.hitlag_factor = 0.01;
        ai.hitlag_on_headshot_only = true;
        ai.is_deployable = true;
        let travel = get("travel", 10);
        sim.queue_attack(ai, arrow(sim), h, h + travel, vec![]);
        if hold == 2 {
            let mut ai = hit(c, "Mini-Stration Bubble", tag::EXTRA, Element::Hydro, t::MINI_STRATION_BUBBLE_D_M_G[l]);
            ai.icd_tag = icd::TAG_EXTRA_ATTACK;
            ai.icd_group = icd::GROUP_SIGEWINNE;
            ai.hitlag_factor = 0.01;
            let ap = sim.combat.box_hit(PLAYER, sim.primary(), None, 0.3, 0.3);
            sim.queue_attack(ai, ap, h + 1, h + 1 + 7 * travel, vec![]);
        }
        Ok(abil_info(table(len, &[(Action::Dash, h), (Action::Jump, h)]), h, AnimState::Aim))
    }

    /// `hold=1` and `hold=2` make the bubble bigger by one step and by two.
    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        not_after_cut(sim, c, "the skill")?;
        let hold = p.get("hold").copied().unwrap_or(0) as i32;
        let (cd_start, h, f) = match hold {
            0 => (16, 35, table(41, &[(Attack, 39), (Charge, 40), (Walk, 40)])),
            1 => (40, 66, table(56, &[])),
            2 => (66, 90, table(89, &[(Walk, 86)])),
            h => return Err(format!("invalid hold param supplied, got {h}")),
        };
        let src = sim.f;
        let s = st_of(sim, c);
        (s.size, s.pays, s.bubble) = (hold, true, src);

        let mut ai = hit(c, BUBBLE, tag::ELEMENTAL_ART, Element::Hydro, 0.0);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        ai.icd_group = icd::GROUP_SIGEWINNE;
        ai.flat_dmg = sim.char_max_hp(c) * t::BOLSTERING_BUBBLEBALM_D_M_G[sim.chars[c].talent_skill() as usize];
        ai.hitlag_factor = 0.02;
        let snapshot = sim.snapshot(c, &mut ai);
        let pattern = sim.combat.circle_on_target(sim.primary(), None, 1.0);
        let callbacks = [particle_cb(c), c2_cb(sim, c)].into_iter().flatten().collect();
        let ae = AttackEvent { info: ai, pattern, snapshot, source_frame: src, callbacks, reacted: false };

        sim.add_status(c, SKILL_KEY, -1, false);
        sim.set_cd_with_delay(c, Skill, SKILL_CD, cd_start);
        sim.add_task((), spawn_droplets, cd_start + 4);
        sim.add_task((c, At(src), 0, ae), bounce, h);
        if sim.chars[c].ascension >= 1 {
            sim.add_status(c, QUILL_KEY, SKILL_CD, true);
            st_of(sim, c).quills = 10;
            sim.add_mod(c, Mod::attack("sigewinne-a1", SKILL_CD, (), |_, _, _, _| Some(one_stat(st::HYDROP, 0.08))).hitlag());
        }
        c2_shield(sim, c);
        let mut r = abil_info(f, f[Attack as usize], AnimState::Skill);
        r.on_removed = Some(removed_fn(At(src), |sim, _, &At(src)| c2_shield_ends(sim, src)));
        Ok(r)
    }

    /// `ticks` hits, two at least, instead of all of them: then only a dash, a jump or a swap can follow.
    fn burst(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        not_after_cut(sim, c, "another burst")?;
        let most = p.get("ticks").map_or(0, |&n| n.max(2));
        sim.player.swap_cd = NO_SWAP;
        st_of(sim, c).until_hit = 0;
        let begin = |sim: &mut Sim, &(c, most): &(usize, i64)| {
            pick_up(sim, c, usize::MAX);
            let src = sim.f;
            st_of(sim, c).burst = src;
            sim.add_task((c, At(src), 1, most, false), wave, 0);
        };
        sim.add_task((c, most), begin, WINDUP);
        sim.set_cd_with_delay(c, Action::Burst, 1080, 1);
        sim.consume_energy(c, 5);
        c2_shield(sim, c);
        let frames = |sim: &Sim, a: Action, &c: &usize| WINDUP + sim.kit_state_ref::<State>(c).until_hit + end_lag()[a as usize];
        let mut r = ActionInfo::new(c, frames, WINDUP + burst_len(sim, c), WINDUP, AnimState::Burst);
        r.on_removed = Some(removed_fn((c, At(sim.f)), |sim, next, &(c, At(src))| {
            if matches!(next, AnimState::Dash | AnimState::Jump) {
                sim.player.swap_cd = (sim.player.swap_icd - (sim.f - st_of(sim, c).came)).max(0);
            }
            c2_shield_ends(sim, src);
        }));
        Ok(r)
    }

    /// `pickup_droplets` — how many droplets she takes on the way.
    fn dash(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        st_of(sim, c).cut = false;
        pick_up(sim, c, p.get("pickup_droplets").copied().unwrap_or(0).max(0) as usize);
        Ok(sim.default_dash(c, p))
    }

    fn jump(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        st_of(sim, c).cut = false;
        sim.default_jump(c, p)
    }

    fn walk(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        not_after_cut(sim, c, "walking")?;
        let f = p.get("f").copied().unwrap_or(1) as i32;
        Ok(ActionInfo::new(f, |_, _, &f| f, f, f, AnimState::Walk))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" => 13,
            "yelan-n0" => 5,
            _ => 0,
        }
    }
}
