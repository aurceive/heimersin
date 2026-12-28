//! Noelle (geo, claymore): in her burst she hits with geo, and her attack grows with her defence; hits heal the party
//! while the shield of her skill stands.

use std::collections::BTreeMap;

use super::{abil_info, atk_spd_adjust, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, set, table};
use crate::num::{Real, num};
use crate::sim::action::{ActionInfo, Frames, removed_fn};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackInfo, CbFn, Snapshot, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::{Kind, Mod, stat_fn};
use crate::sim::shield::{Shield, ShieldType};
use crate::sim::tables::{icd, noelle as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag, total_def};
use crate::sim::{Sim, SimResult};

pub struct Noelle;

#[derive(Clone, Default)]
struct State {
    spin: Spin,
    /// A4: attacks that have hit since the last cut of the cooldown, and the last of them.
    hits: i32,
    counted: i32,
    /// The attack that has already healed.
    healed: i32,
}

/// A charged attack that goes on by its spins.
#[derive(Clone, Default)]
struct Spin {
    /// When it began; 0 means not yet.
    start: i32,
    /// Out of time or stamina: the next one is the last.
    ended: bool,
    /// The last blow has begun, no more spins can be added.
    late: bool,
}

crate::canon_struct!(State { spin, hits } time { counted, healed });
crate::canon_struct!(Spin { ended, late } time { start });

const BURST_KEY: &str = "noelle-burst";
const A1_ICD_KEY: &str = "noelle-a1-icd";
const BURST_START: i32 = 80;

const ATTACK_HITMARKS: [i32; 4] = [27, 24, 19, 41];
const SPIN_HITMARK: i32 = 23;
const FINAL_HITMARK: i32 = 26;
/// From the last spin to the final blow.
const SPIN_TO_FINAL: i32 = 13;
const STAM_EVERY: i32 = 18;

fn attack_frames() -> [Frames; 4] {
    let f = |hit, all, attack, charge| set(set(normal_cancel(hit, all), Action::Attack, attack), Action::Charge, charge);
    [f(27, 54, 38, 41), f(24, 66, 46, 48), f(19, 72, 31, 40), f(41, 112, 106, 109)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 4;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("noelle");
    ch.state = Box::new(State { counted: -1, healed: -1, ..State::default() });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

// --- what her hits do ---

/// A hit of an attack: in the burst it is geo, whatever else is on the weapon.
fn sweeping(ai: &mut AttackInfo) {
    ai.element = Element::Geo;
    ai.ignore_infusion = true;
    ai.icd_tag = icd::TAG_NONE;
}

/// While the shield stands, an attack can heal the party, once.
fn heals(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        let src = a.atk.source_frame;
        if a.target.kind() != TargetKind::Enemy || st_of(sim, c).healed == src || !sim.has_shield(ShieldType::NoelleSkill) {
            return;
        }
        let l = sim.chars[c].talent_skill() as usize;
        let sure = sim.chars[c].cons >= 1 && sim.status_active(c, BURST_KEY);
        if sim.roll("noelle-heal", if sure { 1.0 } else { t::HEAL_CHANCE[l] }) {
            let stats = &a.atk.snapshot.stats;
            let amount = total_def(stats) * t::SHIELD_HEAL[l] + t::SHIELD_HEAL_FLAT[l];
            sim.heal_all_with(c, amount, stats[st::HEAL]);
            st_of(sim, c).healed = src;
        }
    })
}

/// A4: every fourth normal or charged attack that hits makes the skill ready a second sooner.
fn a4(sim: &Sim, c: usize) -> Option<CbFn> {
    if sim.chars[c].ascension < 4 {
        return None;
    }
    cb(c, |sim: &mut Sim, a: &AttackCb<'_>, &c: &usize| {
        let src = a.atk.source_frame;
        if a.target.kind() != TargetKind::Enemy || std::mem::replace(&mut st_of(sim, c).counted, src) == src {
            return;
        }
        let s = st_of(sim, c);
        s.hits += 1;
        if s.hits == 4 {
            s.hits = 0;
            sim.reduce_action_cooldown(c, Action::Skill, 60);
        }
    })
}

/// C4: the shield bursts when it ends in any way.
pub(in crate::sim) fn shield_ends(sim: &mut Sim, c: usize) {
    if sim.chars[c].cons < 4 {
        return;
    }
    let mut ai = hit(c, "Breastplate (C4)", tag::ELEMENTAL_ART, Element::Geo, 4.0);
    ai.icd_tag = icd::TAG_ELEMENTAL_ART;
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = 100.0;
    ai.durability = 50.0;
    ai.hitlag_factor = 0.01;
    ai.hitlag_halt_frames = 0.15 * 60.0;
    ai.can_be_defense_halted = true;
    let ap = sim.circle_on_player(None, 4.0);
    sim.queue_attack(ai, ap, 0, 0, vec![]);
}

// --- the charged attack ---

fn charge_hit(sim: &mut Sim, &(c, last): &(usize, bool)) {
    let l = sim.chars[c].talent_attack() as usize;
    let (abil, mult) = if last { ("Charge Attack (Finisher)", t::CHARGE_FINAL[l]) } else { ("Charge Attack", t::CHARGE[l]) };
    let mut ai = hit(c, abil, tag::EXTRA, Element::Physical, mult);
    ai.icd_tag = icd::TAG_NORMAL_ATTACK;
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = if last { 120.0 } else { 60.0 };
    ai.hitlag_factor = 0.01;
    ai.hitlag_halt_frames = if last { 0.15 } else { 0.03 } * 60.0;
    ai.can_be_defense_halted = true;
    let great = sim.status_active(c, BURST_KEY);
    if great {
        sweeping(&mut ai);
    }
    let ap = match (last, great) {
        (false, false) => sim.circle_on_player(Some(pt(0.0, 0.3)), 3.0),
        (false, true) => sim.circle_on_player(Some(pt(0.0, 0.3)), 5.0),
        (true, false) => sim.circle_on_player(Some(pt(0.0, 0.0)), 3.5),
        (true, true) => sim.circle_on_player(Some(pt(0.0, 0.0)), 5.5),
    };
    let cbs = vec![heals(c), a4(sim, c)];
    sim.queue_attack(ai, ap, 0, 0, cbs);
}

fn windup(sim: &Sim, c: usize) -> i32 {
    match sim.current_state() {
        AnimState::NormalAttack if sim.chars[c].normal_counter == 3 => 45,
        AnimState::ChargeAttack if sim.kit_state_ref::<State>(c).spin.start != 0 => 0,
        AnimState::ChargeAttack => 41,
        AnimState::PlungeAttack => 47,
        AnimState::Dash => 44,
        _ => 56,
    }
}

/// The spinning takes stamina until it stops.
fn tire(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    let s = &st_of(sim, c).spin;
    if s.start != src || s.ended {
        return;
    }
    if sim.player.stam == 0.0 {
        st_of(sim, c).spin.ended = true;
        return;
    }
    // C2: a fifth less for her charged attacks
    let share = 1.0 + sim.stam_percent_mod(Action::Charge) - if sim.chars[c].cons >= 2 { 0.2 } else { 0.0 };
    sim.use_stam(40.0 * share.max(0.0) * 0.3, Action::Charge);
    sim.queue_char_task(c, (c, At(src)), tire, STAM_EVERY);
}

impl Kit for Noelle {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension >= 1 {
            sim.subscribe(Ev::PlayerHpDrain, "noelle-a1", c, |sim, a, &c| {
                let active = sim.player.active;
                if matches!(a, Args::Drain { share, .. } if **share <= 0.0) || sim.status_active(c, A1_ICD_KEY) || sim.hp_above(active, 0.3) {
                    return;
                }
                sim.add_status(c, A1_ICD_KEY, 3600, false);
                let (src, hp) = (sim.f, sim.char_total_def(c, false) * 4.0);
                sim.add_shield(Shield {
                    owner: c,
                    target: active as i32,
                    typ: ShieldType::NoelleA1,
                    name: "Devotion (Shield)",
                    src,
                    ele: Element::Cryo,
                    hp,
                    em_bonus: num(0.0),
                    expires: src + 1200,
                });
            });
        }
        if sim.chars[c].cons >= 2 {
            let m = Mod::attack("noelle-c2-dmg", -1, (), |_, a, _, _| (a.info.attack_tag == tag::EXTRA).then(|| one_stat(st::DMGP, 0.15)));
            sim.add_mod(c, m);
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let ai = melee_hit(c, n, StrikeType::Blunt, t::ATTACK[n][sim.chars[c].talent_attack() as usize], [0.10, 0.10, 0.09, 0.15][n]);
        let strike = |sim: &mut Sim, (c, n, ai): &(usize, usize, AttackInfo)| {
            let (c, n, mut ai) = (*c, *n, ai.clone());
            let great = sim.status_active(c, BURST_KEY);
            if great {
                sweeping(&mut ai);
                if n == 2 {
                    ai.hitlag_halt_frames = 6.0;
                }
            }
            ai.poise_dmg = [[105.8, 98.1, 115.34, 151.68], [132.25, 122.82, 143.865, 189.75]][great as usize][n];
            let ap = match (n, great) {
                (3, false) => sim.box_on_player(Some(pt(0.0, -1.0)), 2.0, 3.0),
                (3, true) => sim.box_on_player(Some(pt(0.0, -1.0)), 3.3, 6.2),
                _ => sim.circle_on_player(Some(pt(0.0, 1.0)), if great { 5.2 } else { 2.0 }),
            };
            let cbs = vec![heals(c), a4(sim, c)];
            sim.queue_attack(ai, ap, 0, 0, cbs);
        };
        sim.queue_char_task(c, (c, n, ai), strike, ATTACK_HITMARKS[n]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    /// One spin and the final blow; the next `charge` right after the spin adds one more. `final` is the blow alone.
    fn charge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if sim.current_state() != AnimState::ChargeAttack {
            st_of(sim, c).spin = Spin::default();
        }
        if st_of(sim, c).spin.late {
            return Err("use of delays between charge attack hits is invalid".into());
        }
        let segmented = st_of(sim, c).spin.start != 0;
        let last = st_of(sim, c).spin.ended || p.get("final").is_some_and(|&x| x != 0);
        let windup = windup(sim, c);
        let trans = if segmented || !last { SPIN_TO_FINAL } else { 0 };
        let (hitmark, spin) = if last { (FINAL_HITMARK + trans, 0) } else { (SPIN_HITMARK, SPIN_HITMARK) };
        use Action::*;
        let mut f = table(108, &[(Attack, 106), (Skill, 63), (Burst, 63), (Walk, 103)]).map(|n| n + spin + trans);
        for a in [Dash, Jump, Swap] {
            f[a as usize] = hitmark;
        }
        if !last {
            f[Charge as usize] = hitmark;
        }
        let spd = sim.char_stat(c, st::ATKSPD).pin();
        let mut r = ActionInfo::new(
            (f, spd, windup),
            |_, a, (f, spd, windup)| windup + atk_spd_adjust(f[a as usize], *spd),
            windup + spin + trans + 108,
            windup + hitmark,
            AnimState::ChargeAttack,
        );
        r.segmented = segmented;
        r.on_removed = Some(removed_fn(c, |sim, next, &c| {
            if next != AnimState::ChargeAttack {
                st_of(sim, c).spin = Spin::default();
            }
        }));
        r.queue_action((c, !last), |sim, &(c, late)| st_of(sim, c).spin.late = late, windup + hitmark + 1);
        if !segmented && !last {
            let now = sim.f;
            st_of(sim, c).spin.start = now;
            let stop = |sim: &mut Sim, &(c, At(src)): &(usize, At)| {
                let s = &mut st_of(sim, c).spin;
                s.ended |= s.start == src;
            };
            sim.add_task((c, At(now)), stop, 300);
            r.queue_action((c, At(now)), |sim, &d| sim.queue_char_task(d.0, d, tire, STAM_EVERY), windup);
        }
        r.queue_action((c, last), |sim, &d| sim.add_task(d, charge_hit, 0), windup + hitmark);
        let end = windup + spin + trans;
        r.queue_action(c, |sim, &c| st_of(sim, c).spin = Spin::default(), end);
        if !last {
            r.queue_action((c, true), |sim, &d| sim.add_task(d, charge_hit, 0), end + FINAL_HITMARK);
        }
        Ok(r)
    }

    /// In the burst it is geo too.
    fn snapshot(&self, sim: &mut Sim, c: usize, ai: &mut AttackInfo) -> Snapshot {
        let s = sim.default_snapshot(c, ai);
        if ai.attack_tag == tag::PLUNGE && sim.status_active(c, BURST_KEY) {
            ai.element = Element::Geo;
        }
        s
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let l = sim.chars[c].talent_skill() as usize;
        let mut ai = hit(c, "Breastplate", tag::ELEMENTAL_ART, Element::Geo, t::SHIELD_DMG[l]);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 100.0;
        ai.durability = 50.0;
        ai.use_def = true;
        ai.can_be_defense_halted = true;
        let (src, hp) = (sim.f, sim.char_total_def(c, false) * t::SHIELD_DEF[l] + t::SHIELD_FLAT[l]);
        if sim.has_shield(ShieldType::NoelleSkill) {
            shield_ends(sim, c);
        }
        sim.add_shield(Shield {
            owner: c,
            target: -1,
            typ: ShieldType::NoelleSkill,
            name: "Noelle Skill",
            src,
            ele: Element::Geo,
            hp,
            em_bonus: num(0.0),
            expires: src + 720,
        });
        st_of(sim, c).hits = 0;
        let strike = |sim: &mut Sim, (c, ai): &(usize, AttackInfo)| {
            let ap = sim.circle_on_player(None, 2.0);
            sim.queue_attack(ai.clone(), ap, 0, 0, vec![heals(*c)]);
        };
        sim.queue_char_task(c, (c, ai), strike, 14);
        sim.set_cd_with_delay(c, Action::Skill, 1440, 6);
        use Action::*;
        let f = table(78, &[(Attack, 12), (Charge, 13), (Skill, 14), (Burst, 14), (Dash, 11), (Jump, 11), (Walk, 43)]);
        Ok(abil_info(f, 11, AnimState::Skill))
    }

    /// `extend` is how many enemies fall in her burst with C6: every one of them gives a second more, ten at most.
    fn burst(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let l = sim.chars[c].talent_burst() as usize;
        let c6 = sim.chars[c].cons >= 6;
        let share = t::DEFCONV[l] + if c6 { 0.5 } else { 0.0 };
        let more = if c6 { p.get("extend").copied().unwrap_or(0).clamp(0, 10) as i32 } else { 0 };
        let atk = sim.char_total_def(c, true) * share;
        let amount = stat_fn(one_stat(st::ATK, atk), |_, m| Some(m.clone()));
        let kind = Kind::Stat { stat: Some(st::ATK), extra: true, amount };
        sim.add_mod(c, Mod::new(BURST_KEY, 900 + BURST_START + 60 * more, kind).hitlag());
        let mut ai = hit(c, "Sweeping Time (Burst)", tag::ELEMENTAL_BURST, Element::Geo, t::BURST[l]);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 150.0;
        ai.hitlag_factor = 0.01;
        ai.hitlag_halt_frames = 0.15 * 60.0;
        ai.can_be_defense_halted = true;
        let strike = |sim: &mut Sim, (c, r, ai): &(usize, f64, AttackInfo)| {
            let ap = sim.circle_on_player(None, *r);
            sim.queue_attack(ai.clone(), ap, 0, 0, vec![heals(*c)]);
        };
        sim.queue_char_task(c, (c, 6.5, ai.clone()), strike, 24);
        ai.abil = "Sweeping Time (Skill)".into();
        ai.mult = num(t::BURSTSKILL[l]);
        sim.queue_char_task(c, (c, 4.0, ai), strike, 65);
        sim.set_cd(c, Action::Burst, 900);
        sim.consume_energy(c, 8);
        use Action::*;
        let f = table(121, &[(Attack, 83), (Charge, 82), (Skill, 82), (Dash, 81), (Jump, 81), (Walk, 90)]);
        Ok(abil_info(f, 81, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" => 24,
            "yelan-n0" => 18,
            _ => 0,
        }
    }
}
