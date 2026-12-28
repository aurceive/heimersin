//! Cyno (electro, polearm): fights as the Pactsworn Pathclearer after the burst, and with the revelation for a while after
//! the skill as well. The skill pressed at the right time fires bolts, which are Stellar-Conduct in a Polestar Field.

use std::collections::BTreeMap;

use super::{PLAYER, abil, abil_info, atk_spd_adjust, attack_info, falls, hit, melee_hit, normal_cancel, one_stat, pt, queue_own_hit, set, table};
use crate::num::Real;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, CbFn, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::react::POLESTAR_FIELD_KEY;
use crate::sim::tables::falls::CYNO;
use crate::sim::tables::{cyno as t, icd};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, StrikeType, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Cyno;

#[derive(Clone, Default)]
struct State {
    revelation: bool,
    /// His series of attacks is the one of the Pathclearer.
    path: bool,
    /// Times the skill has prolonged the state, two at most.
    longer: i32,
    /// When the state began.
    since: i32,
    /// A dash has already prolonged this Endseer.
    dashed: bool,
    c2: i32,
    c2_shared: i32,
    c4: i32,
    c6: i32,
}

crate::canon_struct!(State { revelation, path, longer, dashed, c2, c2_shared, c4, c6 } time { since });

/// He is the Pactsworn Pathclearer.
const PATH_KEY: &str = "cyno-q";
/// The state comes from the burst, not from the skill.
const RITE_KEY: &str = "cyno-q-rite";
/// Endseer: the skill now brings the bolts.
const ENDSEER_KEY: &str = "cyno-a1";
const C1_KEY: &str = "cyno-c1";
/// Together We Rise.
const RISE_KEY: &str = "cyno-together-we-rise";
const C2_KEY: &str = "cyno-c2";
const C6_KEY: &str = "cyno-c6";

const ATTACK_HITMARKS: [&[i32]; 4] = [&[14], &[17], &[13, 22], &[27]];
const PATH_HITMARKS: [&[i32]; 5] = [&[12], &[14], &[18], &[5, 14], &[40]];

fn attack_frames() -> [Frames; 4] {
    use Action::*;
    [set(normal_cancel(14, 28), Attack, 15), set(normal_cancel(17, 23), Attack, 22), set(normal_cancel(22, 27), Charge, 26), normal_cancel(27, 58)]
}

fn path_frames() -> [Frames; 5] {
    use Action::*;
    [
        set(normal_cancel(12, 28), Attack, 16),
        set(normal_cancel(14, 35), Attack, 31),
        set(normal_cancel(18, 41), Charge, 39),
        set(normal_cancel(14, 36), Attack, 27),
        normal_cancel(40, 62),
    ]
}

pub fn new(sim: &mut Sim, c: usize, p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 80.0;
    ch.normal_hit_num = 4;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("cyno");
    ch.state = Box::new(State { revelation: p.get("revelation").copied().unwrap_or(1) > 0, since: -1, ..State::default() });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn path(sim: &Sim, c: usize) -> bool {
    sim.status_active(c, PATH_KEY)
}

/// Radiance: Stellar-Conduct.
fn radiant(sim: &Sim, c: usize) -> bool {
    sim.kit_state_ref::<State>(c).revelation && sim.status_active(c, POLESTAR_FIELD_KEY)
}

// --- the Pactsworn Pathclearer ---

fn begin(sim: &mut Sim, c: usize, dur: i32, endseer: i32) {
    sim.add_mod(c, Mod::stat_const(PATH_KEY, dur, Some(st::EM), one_stat(st::EM, 100.0)).hitlag());
    let now = sim.f;
    let s = st_of(sim, c);
    s.since = now;
    s.c2_shared = 0;
    if sim.chars[c].ascension >= 1 {
        sim.queue_char_task(c, (c, At(now)), see_the_end, endseer);
    }
    if sim.chars[c].cons >= 1 && radiant(sim, c) {
        rise(sim, c, dur);
    }
}

/// A1: the Endseer stance comes and goes.
fn see_the_end(sim: &mut Sim, &(c, At(since)): &(usize, At)) {
    if !path(sim, c) || st_of(sim, c).since != since {
        return;
    }
    st_of(sim, c).dashed = false;
    sim.add_status(c, ENDSEER_KEY, 84, true);
    sim.queue_char_task(c, (c, At(since)), see_the_end, 234);
}

fn prolong(sim: &mut Sim, c: usize, by: i32) {
    for key in [PATH_KEY, RITE_KEY, RISE_KEY] {
        sim.extend_status(c, key, by);
    }
}

/// An action begun in the state ends in it.
fn slide(sim: &mut Sim, c: usize, hitmark: i32) {
    let left = sim.mod_duration(c, PATH_KEY);
    if left > 0 && left < hitmark {
        prolong(sim, c, hitmark - left + 1);
    }
}

/// C1: Together We Rise.
fn rise(sim: &mut Sim, who: usize, dur: i32) {
    sim.add_mod(who, Mod::stat_const(RISE_KEY, dur, Some(st::EM), one_stat(st::EM, 200.0)).hitlag());
}

fn c1(sim: &mut Sim, c: usize) {
    let m = Mod::stat(C1_KEY, 600, Some(st::ATKSPD), (), |sim, _| (sim.current_state() == AnimState::NormalAttack).then(|| one_stat(st::ATKSPD, 0.2)));
    sim.add_mod(c, m.hitlag());
}

fn c2_cb(sim: &Sim, c: usize) -> Option<CbFn> {
    if sim.chars[c].cons < 2 {
        return None;
    }
    cb(c, |sim, a, &c| {
        const ICD: &str = "cyno-c2-icd";
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, ICD) {
            return;
        }
        sim.add_status(c, ICD, 6, true);
        let had = if sim.status_active(c, C2_KEY) { st_of(sim, c).c2 } else { 0 };
        let n = (had + 1).min(5);
        st_of(sim, c).c2 = n;
        sim.add_mod(c, Mod::stat_const(C2_KEY, 240, Some(st::ELECTROP), one_stat(st::ELECTROP, 0.1 * f64::from(n))).hitlag());
    })
}

/// C4: energy for his electro reactions.
fn c4(sim: &mut Sim, a: &mut Args, &(c, gadgets): &(usize, bool)) {
    const ICD: &str = "cyno-c4-revelation-icd";
    let Args::Hit { target, atk } = a else { return };
    if !gadgets && target.kind() != TargetKind::Enemy {
        return;
    }
    let who = atk.info.actor;
    if who != c {
        if st_of(sim, c).revelation && sim.status_active(who, RISE_KEY) && !sim.status_active(c, ICD) {
            sim.add_status(c, ICD, 1080, true);
            sim.add_energy(c, "cyno-c4-revelation", 20.0);
        }
        return;
    }
    if !sim.status_active(c, RITE_KEY) || st_of(sim, c).c4 >= 5 {
        return;
    }
    st_of(sim, c).c4 += 1;
    for i in (0..sim.chars.len()).filter(|&i| i != c) {
        sim.add_energy(i, "cyno-c4", 3.0);
    }
}

/// C6: four more bolts for his attacks.
fn c6(sim: &mut Sim, c: usize) {
    if sim.chars[c].cons >= 6 {
        let had = if sim.status_active(c, C6_KEY) { st_of(sim, c).c6 } else { 0 };
        st_of(sim, c).c6 = (had + 4).min(8);
        sim.add_status(c, C6_KEY, 480, true);
    }
}

fn c6_ready(sim: &Sim, c: usize) -> bool {
    sim.kit_state_ref::<State>(c).c6 > 0 && sim.status_active(c, C6_KEY)
}

fn c6_cb(sim: &Sim, c: usize) -> Option<CbFn> {
    if sim.chars[c].cons < 6 || !c6_ready(sim, c) || !path(sim, c) {
        return None;
    }
    cb(c, |sim, a, &c| {
        const ICD: &str = "cyno-c6-icd";
        if a.target.kind() != TargetKind::Enemy || !c6_ready(sim, c) || sim.status_active(c, ICD) {
            return;
        }
        sim.add_status(c, ICD, 24, true);
        st_of(sim, c).c6 -= 1;
        let starsame = st_of(sim, c).revelation && sim.status_active(c, RISE_KEY);
        let mut ai = bolt(sim, c, "Raiment: Just Scales (C6)", starsame);
        ai.is_deployable = !starsame;
        ai.icd_group = icd::GROUP_DEFAULT;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.3);
        sim.queue_attack(ai, ap, 0, 0, vec![]);
    })
}

/// A Duststalker Bolt, or a Starsame one.
fn bolt(sim: &Sim, c: usize, abil: &str, starsame: bool) -> AttackInfo {
    let em = if sim.chars[c].ascension >= 4 { sim.char_stat(c, st::EM) } else { 0.0.into() };
    let mut ai = if starsame {
        let mut ai = hit(c, format!("{abil} (Stellar-Conduct)"), tag::DIRECT_STELLAR_CONDUCT, Element::Electro, 2.0);
        ai.durability = 0.0;
        ai.ignore_def_percent = 1.0;
        ai.flat_dmg = em * 6.0;
        ai
    } else {
        let mut ai = hit(c, abil, tag::ELEMENTAL_ART_HOLD, Element::Electro, 1.0);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        ai.icd_group = icd::GROUP_CYNO_BOLT;
        ai.flat_dmg = em * 2.5;
        ai
    };
    ai.strike_type = StrikeType::Slash;
    ai
}

fn particle_cb(c: usize, path: bool) -> Option<CbFn> {
    cb((c, path), |sim, a, &(c, path)| {
        const ICD: &str = "cyno-particle-icd";
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, ICD) {
            return;
        }
        sim.add_status(c, ICD, 30, true);
        let n = match path {
            false => 3.0,
            true if sim.roll("cyno-particle", 0.33) => 2.0,
            true => 1.0,
        };
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("cyno", n, Element::Electro, d);
    })
}

/// The skill in either form starts both cooldowns.
fn start_cd(sim: &mut Sim, &c: &usize) {
    for (a, cd) in [(Action::Skill, 450), (Action::SpecialSkill, 180)] {
        if sim.raw_charges(c, a) > 0 {
            sim.set_cd(c, a, cd);
        }
    }
}

fn mortuary_rite(sim: &mut Sim, c: usize) -> ActionInfo {
    const HITMARK: i32 = 28;
    let mut ai = hit(c, "Mortuary Rite", tag::ELEMENTAL_ART, Element::Electro, t::SKILL_B[sim.chars[c].talent_skill() as usize]);
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = 75.0;
    ai.hitlag_factor = 0.01;
    ai.hitlag_halt_frames = 0.03 * 60.0;
    let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 1.5)), 6.0);
    let judication = sim.status_active(c, ENDSEER_KEY);
    if judication {
        let more = Mod::attack("cyno-a1-dmg", 60, (), |_, atk, _, _| (atk.info.abil == "Mortuary Rite").then(|| one_stat(st::DMGP, 0.35)));
        sim.add_mod(c, more.hitlag());
        if sim.chars[c].cons >= 1 && sim.status_active(c, C1_KEY) {
            c1(sim, c);
        }
        c6(sim, c);
    }
    sim.queue_attack(ai, ap, HITMARK, HITMARK, vec![particle_cb(c, true)]);
    if judication {
        let ai = bolt(sim, c, "Duststalker Bolt", radiant(sim, c));
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.3);
        for _ in 0..3 {
            sim.queue_attack(ai.clone(), ap.clone(), HITMARK, HITMARK, vec![particle_cb(c, true)]);
        }
    }
    if st_of(sim, c).longer < 2 {
        prolong(sim, c, 240);
        st_of(sim, c).longer += 1;
    }
    slide(sim, c, HITMARK);
    sim.add_task(c, start_cd, 26);
    abil_info(table(34, &[(Action::Dash, 30), (Action::Jump, 31), (Action::Swap, 33)]), 30, AnimState::Skill)
}

fn path_attack(sim: &mut Sim, c: usize) -> ActionInfo {
    const HALT: [&[f64]; 5] = [&[0.01], &[0.01], &[0.03], &[0.01, 0.03], &[0.05]];
    let n = sim.chars[c].normal_counter as usize;
    let last = *PATH_HITMARKS[n].last().expect("a hit");
    slide(sim, c, last);
    let em = if sim.chars[c].ascension >= 4 { sim.char_stat(c, st::EM) * 1.5 } else { 0.0.into() };
    for (i, &h) in PATH_HITMARKS[n].iter().enumerate() {
        let strike = if n == 2 || n == 4 { StrikeType::Blunt } else { StrikeType::Slash };
        let mut ai = melee_hit(c, n, strike, t::ATTACK_B[n][i][sim.chars[c].talent_burst() as usize], HALT[n][i]);
        ai.abil = format!("Pactsworn Pathclearer {n}");
        ai.element = Element::Electro;
        ai.ignore_infusion = true;
        ai.can_be_defense_halted = n == 4;
        ai.flat_dmg = em;
        ai.poise_dmg = [0.0, 0.0, 64.0248, 0.0, 77.7][n];
        let ap = if n == 2 {
            sim.combat.box_on_target(PLAYER, Some(pt(0.0, -0.2)), 2.5, 6.0)
        } else {
            sim.combat.circle_on_target(PLAYER, Some(pt(0.0, [1.0, 1.0, 0.0, 0.8, 1.5][n])), [2.0, 2.0, 0.0, 2.5, 3.5][n])
        };
        let cbs = vec![c2_cb(sim, c), c6_cb(sim, c)];
        queue_own_hit(sim, c, ai, ap, h, cbs);
    }
    let f = path_frames()[n];
    let spd = sim.char_stat(c, st::ATKSPD).pin();
    ActionInfo::new((f, spd), |_, a, (f, spd)| atk_spd_adjust(f[a as usize], *spd), f[Action::Invalid as usize], last, AnimState::NormalAttack)
}

impl Kit for Cyno {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        let (cons, revelation) = (sim.chars[c].cons, st_of(sim, c).revelation);
        sim.subscribe(Ev::CharacterSwap, "cyno-burst-clear", c, |sim, a, &c| {
            if matches!(a, Args::Swap { prev, .. } if *prev == c) {
                sim.delete_mod(c, PATH_KEY);
                sim.delete_mod(c, RITE_KEY);
            }
        });
        if sim.chars[c].ascension >= 1 {
            // a dash in the Endseer stance makes it a little longer, once
            sim.subscribe(Ev::Dash, "cyno-a1-dash", c, |sim, _, &c| {
                if !st_of(sim, c).dashed && sim.player.active == c && sim.status_active(c, ENDSEER_KEY) {
                    sim.extend_status(c, ENDSEER_KEY, 17);
                    st_of(sim, c).dashed = true;
                }
            });
        }
        if cons >= 1 && revelation {
            // who comes after him takes the effect over
            sim.subscribe(Ev::CharacterSwap, "cyno-c1-revelation", c, |sim, a, &c| {
                let Args::Swap { prev, next } = a else { return };
                let left = sim.mod_duration(c, RISE_KEY);
                if *prev == c && left > 0 {
                    sim.delete_mod(c, RISE_KEY);
                    rise(sim, *next, left);
                }
            });
        }
        if cons >= 2 && revelation {
            sim.subscribe(Ev::EnemyHit, "cyno-c2-revelation", c, |sim, a, &c| {
                const ICD: &str = "cyno-c2-revelation-icd";
                let Args::Hit { atk, .. } = a else { return };
                let who = atk.info.actor;
                if matches!(atk.info.attack_tag, tag::NORMAL | tag::EXTRA) && sim.status_active(who, RISE_KEY) && !sim.status_active(who, ICD) {
                    sim.add_status(who, ICD, 6, true);
                    let s = st_of(sim, c);
                    s.c2_shared = (s.c2_shared + 1).min(5);
                }
            });
            for i in 0..sim.chars.len() {
                let m = Mod::react("cyno-c2-revelation", -1, (c, i), |sim, ai, &(c, i)| {
                    let on = ai.attack_tag == tag::DIRECT_STELLAR_CONDUCT && sim.status_active(i, RISE_KEY);
                    (if on { 0.16 * f64::from(sim.kit_state_ref::<State>(c).c2_shared) } else { 0.0 }).into()
                });
                sim.add_mod(i, m);
            }
        }
        if cons >= 4 {
            for ev in [
                Ev::Overload, Ev::ElectroCharged, Ev::LunarCharged, Ev::Superconduct, Ev::StellarConduct, Ev::Quicken, Ev::Aggravate, Ev::Hyperbloom,
                Ev::SwirlElectro,
            ] {
                sim.subscribe(ev, "cyno-c4", (c, ev == Ev::Hyperbloom), c4);
            }
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        // the series of the other form does not go on in this one
        let now = path(sim, c);
        if std::mem::replace(&mut st_of(sim, c).path, now) != now {
            sim.chars[c].normal_counter = 0;
        }
        let r = if now {
            path_attack(sim, c)
        } else {
            const HALT: [&[f64]; 4] = [&[0.01], &[0.06], &[0.0, 0.02], &[0.04]];
            let n = sim.chars[c].normal_counter as usize;
            for (i, &h) in ATTACK_HITMARKS[n].iter().enumerate() {
                let strike = if n == 2 { StrikeType::Spear } else { StrikeType::Slash };
                let mut ai = melee_hit(c, n, strike, t::ATTACK[n][i][sim.chars[c].talent_attack() as usize], HALT[n][i]);
                ai.can_be_defense_halted = [false, true, i == 1, true][n];
                let ap = match n {
                    0 => sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, 0.5)), 1.8, 270.0),
                    1 => sim.combat.box_on_target(PLAYER, Some(pt(0.0, -0.2)), 1.8, 2.7),
                    2 => sim.combat.box_on_target(PLAYER, Some(pt(0.0, 0.0)), 2.2, 3.6),
                    _ => sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 1.0)), 2.3),
                };
                let cbs = vec![c2_cb(sim, c), c6_cb(sim, c)];
                sim.queue_attack(ai, ap, h, h, cbs);
            }
            let f = attack_frames();
            attack_info(sim, c, &f, f[n][Action::Invalid as usize], *ATTACK_HITMARKS[n].last().expect("a hit"))
        };
        let ch = &mut sim.chars[c];
        ch.normal_counter = (ch.normal_counter + 1) % if now { 5 } else { 4 };
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        let in_path = path(sim, c);
        let (abil, ele, mult, h, f) = if in_path {
            slide(sim, c, 27);
            let mult = t::CHARGE_B[sim.chars[c].talent_burst() as usize];
            ("Pactsworn Pathclearer Charge", Element::Electro, mult, 27, table(65, &[(Skill, 63), (Dash, 27), (Jump, 27), (Swap, 63)]))
        } else {
            let mult = t::CHARGE[sim.chars[c].talent_attack() as usize];
            ("Charge Attack", Element::Physical, mult, 24, table(63, &[(Burst, 62), (Dash, 24), (Jump, 24), (Swap, 61)]))
        };
        let mut ai = hit(c, abil, tag::EXTRA, ele, mult);
        ai.icd_tag = icd::TAG_EXTRA_ATTACK;
        ai.icd_group = icd::GROUP_POLE_EXTRA_ATTACK;
        ai.strike_type = StrikeType::Spear;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        ai.is_deployable = true;
        ai.ignore_infusion = in_path;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.8);
        sim.queue_attack(ai, ap, 0, h, vec![]);
        Ok(abil_info(f, h, AnimState::ChargeAttack))
    }

    fn fall(&self, sim: &mut Sim, c: usize, p: &Params, high: bool) -> KResult<ActionInfo> {
        if !sim.status_active(c, PATH_KEY) {
            return falls::plain(sim, c, p, high);
        }
        let level = sim.chars[c].talent_burst() as usize;
        Ok(falls::land(sim, c, p, high, &CYNO, level, |_, _| vec![]))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if path(sim, c) {
            return Ok(mortuary_rite(sim, c));
        }
        const HITMARK: i32 = 21;
        let mult = t::SKILL[sim.chars[c].talent_skill() as usize];
        let mut ai = hit(c, "Secret Rite: Chasmic Soulfarer", tag::ELEMENTAL_ART, Element::Electro, mult);
        ai.strike_type = StrikeType::Slash;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 1.0);
        sim.queue_attack(ai, ap, HITMARK, HITMARK, vec![particle_cb(c, false)]);
        sim.add_task(c, start_cd, 17);
        if st_of(sim, c).revelation {
            // this state cannot be prolonged
            st_of(sim, c).longer = 2;
            begin(sim, c, 379, 265);
        }
        Ok(abil_info(table(43, &[(Action::Dash, 31), (Action::Jump, 32), (Action::Swap, 42)]), 31, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        const LEN: i32 = 712;
        let s = st_of(sim, c);
        (s.longer, s.c4, s.c6) = (0, 0, 0);
        begin(sim, c, LEN, 328);
        sim.add_status(c, RITE_KEY, LEN, true);
        sim.set_cd(c, Action::Burst, 1200);
        sim.consume_energy(c, 3);
        if sim.chars[c].cons >= 1 {
            c1(sim, c);
        }
        c6(sim, c);
        let f = [(Action::Jump, 86), (Action::Swap, 83)].into_iter().fold(abil(86), |f, (a, n)| set(f, a, n));
        let f = [Action::Attack, Action::Skill, Action::Dash].into_iter().fold(f, |f, a| set(f, a, 84));
        Ok(abil_info(f, 83, AnimState::Burst))
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if a != Action::Skill {
            return sim.default_action_ready(c, a, p);
        }
        let ok = sim.raw_charges(c, if path(sim, c) { Action::SpecialSkill } else { Action::Skill }) > 0;
        (ok, if ok { Failure::None } else { Failure::SkillCd })
    }

    fn cd_twin(&self, a: Action) -> Option<Action> {
        (a == Action::Skill).then_some(Action::SpecialSkill)
    }

    fn next_queue_item_is_valid(&self, sim: &Sim, c: usize, _k: usize, a: Action, _p: &Params) -> KResult<()> {
        // the state may have ended in the middle of the series
        if a == Action::Charge && sim.kit_state_ref::<State>(c).path != path(sim, c) {
            return Err("need to use attack right before charge".into());
        }
        sim.default_next_queue_item_is_valid(c, a)
    }

    fn animation_start_delay(&self, sim: &Sim, c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" if path(sim, c) => 12,
            "xingqiu-n0" => 10,
            _ => 0,
        }
    }
}
