//! Kaedehara Kazuha (anemo, sword): the skill throws him up for a plunge that may carry the absorbed
//! element; swirls raise the party's bonus to the swirled element.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, falls, hit, melee_hit, normal_cancel, one_stat, pt, queue_own_hit, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackPattern, CbFn, Pos, Snapshot, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::{Kind, Mod, stat_fn};
use crate::sim::tables::{icd, kazuha as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Kazuha;

#[derive(Clone, Default)]
struct State {
    a1_absorb: Element,
    q_absorb: Element,
    q_area: Option<AttackPattern>,
    /// Snapshots of the burst's ticks: anemo and absorbed.
    q_snap: Option<(Snapshot, Snapshot)>,
    q_src: i32,
    a4_icd: [i32; 5],
}

crate::canon_struct!(State { a1_absorb, q_absorb, q_area, q_snap } time { q_src } until { a4_icd });

const PARTICLE_ICD_KEY: &str = "kazuha-particle-icd";
const BURST_KEY: &str = "kazuha-q";
const BURST_HITMARK: i32 = 82;
const BURST_FIRST_TICK: i32 = 140;
const ATTACK_HITMARKS: [&[i32]; 5] = [&[13], &[11], &[16, 25], &[15], &[15, 19, 27]];
const ATTACK_HALT: [&[f64]; 5] = [&[0.03], &[0.03], &[0.01, 0.05], &[0.06], &[0.0; 3]];
const ATTACK_OFFSET: [&[f64]; 5] = [&[1.0], &[0.7], &[0.8, 0.7], &[1.0], &[0.0; 3]];

fn attack_frames() -> [Frames; 5] {
    let f = |hit, all, charge| set(normal_cancel(hit, all), Action::Charge, charge);
    [normal_cancel(13, 21), normal_cancel(11, 20), f(25, 33, 31), f(15, 38, 35), normal_cancel(27, 72)]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 5;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.body = super::body("kaedeharakazuha");
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn particle_cb(c: usize, n: f64) -> Option<CbFn> {
    cb((c, n), |sim, a, &(c, n)| {
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 12, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("kaedeharakazuha", n, Element::Anemo, d);
    })
}

/// A1: the skill looks for an element to absorb, once every 6 frames.
fn a1_check(sim: &mut Sim, c: usize, area: &AttackPattern, left: i32) {
    if left == 0 {
        return;
    }
    match sim.absorb_check(area) {
        Some(e) => st_of(sim, c).a1_absorb = e,
        None => sim.add_task((c, area.clone(), left - 1), |sim, (c, area, left)| a1_check(sim, *c, area, *left), 6),
    }
}

fn q_check(sim: &mut Sim, c: usize, left: i32) {
    if left == 0 {
        return;
    }
    let area = st_of(sim, c).q_area.clone().expect("burst area");
    match sim.absorb_check(&area) {
        Some(e) => st_of(sim, c).q_absorb = e,
        None => sim.add_task((c, left - 1), |sim, &(c, left)| q_check(sim, c, left), 18),
    }
}

/// C2: mastery to the character in the field and to Kazuha himself.
fn c2_tick(sim: &mut Sim, c: usize, src: i32) {
    if st_of(sim, c).q_src != src || sim.status_duration(BURST_KEY) == 0 {
        return;
    }
    sim.add_task((c, At(src)), |sim, &(c, src)| c2_tick(sim, c, src.0), 30);
    let center = st_of(sim, c).q_area.as_ref().expect("burst area").shape.pos();
    let area = sim.combat.circle_on_target(Pos::Point(center), None, 9.0);
    if !sim.combat.player.within(&area) {
        return;
    }
    let a = sim.player.active;
    for i in 0..sim.chars.len() {
        if i == a || i == c {
            sim.add_stat_mod(i, Mod::stat_const("kazuha-c2", 60, Some(st::EM), one_stat(st::EM, 200.0)).hitlag());
        }
    }
}

const NORMALS: &[u8] = &[tag::NORMAL, tag::EXTRA, tag::PLUNGE];

fn c6(sim: &mut Sim, c: usize) {
    sim.infuse_weapon(c, "kazuha-c6-infusion", Element::Anemo, 300, NORMALS);
    let m = Mod::attack("kazuha-c6-dmgup", 300, c, |sim, atk, _, &c| {
        NORMALS.contains(&atk.info.attack_tag).then(|| one_stat(st::DMGP, 0.002 * sim.char_stat(c, st::EM)))
    });
    sim.add_mod(c, m.hitlag());
}

/// The plunge after the skill: anemo, plus the absorbed element from A1.
fn skill_plunge(sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
    let last = &sim.player.last_action.param;
    let get = |k| last.get(k).copied().unwrap_or(0);
    if get("glide_cancel") != 0 {
        return Err("only plunge after skill without glide cancel".into());
    }
    use Action::*;
    let (hitmark, f) = if get("hold") == 0 {
        (36, table(55, &[(Dash, 43), (Jump, 50), (Swap, 50)]))
    } else {
        (41, table(61, &[(Skill, 60), (Burst, 60), (Dash, 48), (Jump, 55), (Swap, 54)]))
    };
    let lvl = sim.chars[c].talent_attack() as usize;
    let plunge = |abil: &str, element, mult| {
        let mut ai = hit(c, abil, tag::PLUNGE, element, mult);
        ai.strike_type = StrikeType::Blunt;
        ai.ignore_infusion = true;
        ai
    };
    if p.get("collision").is_some_and(|&x| x > 0) {
        let mut ai = plunge("Plunge Collision", Element::Anemo, t::COLLISION[lvl]);
        ai.strike_type = StrikeType::Slash;
        ai.durability = 0.0;
        let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 1.0)), 1.0);
        sim.queue_attack(ai, ap, hitmark - 6, hitmark - 6, vec![]);
    }
    let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.5)), 4.5);
    let mut ai = plunge("High Plunge", Element::Anemo, t::HIGH_PLUNGE[lvl]);
    ai.poise_dmg = 150.0;
    sim.queue_attack(ai, ap.clone(), hitmark, hitmark, vec![]);
    let e = std::mem::replace(&mut st_of(sim, c).a1_absorb, Element::None);
    if e != Element::None {
        let mut ai = plunge("Soumon Swordsmanship (A1)", e, 2.0);
        ai.poise_dmg = 20.0;
        sim.queue_attack(ai, ap, hitmark - 1, hitmark - 1, vec![]);
    }
    Ok(abil_info(f, f[Dash as usize], AnimState::PlungeAttack))
}

impl Kit for Kazuha {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.player.dash_stam_mods.retain(|m| m.0 != "utility-dash");
        sim.player.dash_stam_mods.push(("utility-dash".into(), -1, -0.2));
        if sim.chars[c].ascension < 4 {
            return Ok(());
        }
        for (k, (ev, stat, key)) in [
            (Ev::SwirlCryo, st::CRYOP, "kazuha-a4-cryo"),
            (Ev::StellarSwirl, st::CRYOP, "kazuha-a4-cryo"),
            (Ev::SwirlElectro, st::ELECTROP, "kazuha-a4-electro"),
            (Ev::SwirlHydro, st::HYDROP, "kazuha-a4-hydro"),
            (Ev::SwirlPyro, st::PYROP, "kazuha-a4-pyro"),
        ]
        .into_iter()
        .enumerate()
        {
            sim.subscribe(ev, key, (c, k, stat, key), |sim, a, &(c, k, stat, key)| {
                let Args::Hit { target, atk } = a else { return };
                if target.kind() != TargetKind::Enemy || atk.info.actor != c || sim.f < st_of(sim, c).a4_icd[k] {
                    return;
                }
                st_of(sim, c).a4_icd[k] = sim.f + 1;
                let v = 0.0004 * sim.non_extra_stat(c, st::EM);
                for i in 0..sim.chars.len() {
                    let amount = stat_fn((stat, v), |_, &(stat, v)| Some(one_stat(stat, v)));
                    sim.add_mod(i, Mod::new(key, 480, Kind::Stat { stat: Some(stat), extra: true, amount }).hitlag());
                }
            });
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let lvl = sim.chars[c].talent_attack() as usize;
        for (i, &hit) in ATTACK_HITMARKS[n].iter().enumerate() {
            let mut ai = melee_hit(c, n, StrikeType::Slash, t::ATTACK[n][i][lvl], ATTACK_HALT[n][i]);
            ai.can_be_defense_halted = !matches!((n, i), (2, 0) | (4, 1));
            if n == 4 {
                ai.hitlag_factor = 0.05;
            }
            let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, ATTACK_OFFSET[n][i])), if n == 4 { 2.2 } else { 1.5 });
            queue_own_hit(sim, c, ai, ap, hit, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], *ATTACK_HITMARKS[n].last().unwrap());
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_attack() as usize;
        for i in 0..2 {
            let mut ai = hit(c, format!("Charge {i}"), tag::EXTRA, Element::Physical, t::CHARGE[i][lvl]);
            ai.icd_tag = icd::TAG_NORMAL_ATTACK;
            ai.strike_type = StrikeType::Slash;
            let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 1.0)), 2.2);
            sim.queue_attack(ai, ap, 20, 20, vec![]);
        }
        use Action::*;
        Ok(abil_info(table(55, &[(Skill, 30), (Burst, 30), (Dash, 20), (Jump, 20), (Swap, 28)]), 20, AnimState::ChargeAttack))
    }

    fn high_plunge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if sim.player.last_action.typ == Action::Skill {
            return skill_plunge(sim, c, p);
        }
        falls::plunge(self, sim, c, p, true)
    }

    fn low_plunge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if sim.player.last_action.typ == Action::Skill {
            return Err("cannot low_plunge after skill".into());
        }
        falls::plunge(self, sim, c, p, false)
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let get = |k| p.get(k).copied().unwrap_or(0);
        let (hold, glide) = (get("hold") != 0, get("glide_cancel") > 0);
        st_of(sim, c).a1_absorb = Element::None;
        let lvl = sim.chars[c].talent_skill() as usize;
        let cons = sim.chars[c].cons;
        let (abil, mult, gauge, hitmark, r, n, cd, cd_start) = if hold {
            ("Chihayaburu (Hold)", t::SKILL_HOLD[lvl], 50.0, 33, 9.0, 4.0, if cons >= 1 { 486 } else { 540 }, 31)
        } else {
            ("Chihayaburu (Press)", t::SKILL[lvl], 25.0, 10, 5.0, 3.0, if cons >= 1 { 324 } else { 360 }, 8)
        };
        let mut ai = hit(c, abil, tag::ELEMENTAL_ART, Element::Anemo, mult);
        ai.durability = gauge;
        let ap = sim.combat.circle_on_target(PLAYER, None, r);
        sim.queue_attack(ai, ap.clone(), 0, hitmark, vec![particle_cb(c, n)]);
        if sim.chars[c].ascension >= 1 {
            sim.add_task((c, ap, hitmark / 6), |sim, (c, area, left)| a1_check(sim, *c, area, *left), 1);
        }
        if cons >= 6 {
            sim.add_task(c, |sim, &c| c6(sim, c), hitmark);
        }
        sim.set_cd_with_delay(c, Action::Skill, cd, cd_start);
        use Action::*;
        let (f, first) = match (hold, glide) {
            (false, false) => (table(77, &[(HighPlunge, 24)]), HighPlunge),
            (false, true) => (table(69, &[(Burst, 61), (Dash, 61), (Jump, 59), (Swap, 60)]), Jump),
            (true, false) => (table(175, &[(HighPlunge, 58)]), HighPlunge),
            (true, true) => (table(160, &[(Attack, 158), (Burst, 159), (Swap, 155)]), Swap),
        };
        Ok(abil_info(f, f[first as usize], AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_burst() as usize;
        let area = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 1.0)), 8.0);
        let s = st_of(sim, c);
        s.q_absorb = Element::None;
        s.q_area = Some(area);
        let mut slash = hit(c, "Kazuha Slash", tag::ELEMENTAL_BURST, Element::Anemo, t::BURST_SLASH[lvl]);
        slash.strike_type = StrikeType::Slash;
        slash.durability = 50.0;
        slash.hitlag_halt_frames = 3.0;
        slash.hitlag_factor = 0.05;
        let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 1.0)), 9.0);
        sim.queue_attack(slash, ap.clone(), BURST_HITMARK, BURST_HITMARK, vec![]);
        sim.add_task(c, |sim, &c| q_check(sim, c, 17), BURST_HITMARK - 1);
        let dot = hit(c, "Kazuha Slash (DoT)", tag::ELEMENTAL_BURST, Element::Anemo, t::BURST_DOT[lvl]);
        let abs = hit(c, "Kazuha Slash (Absorb DoT)", tag::ELEMENTAL_BURST, Element::None, t::BURST_ELE_DOT[lvl]);
        sim.queue_char_task(
            c,
            (c, dot.clone(), abs.clone()),
            |sim, (c, dot, abs)| {
                let c = *c;
                let snap = sim.snapshot(c, &mut dot.clone());
                let snap_abs = sim.snapshot(c, &mut abs.clone());
                st_of(sim, c).q_snap = Some((snap, snap_abs));
                sim.add_global_status(BURST_KEY, BURST_FIRST_TICK - (BURST_HITMARK - 1) + 117 * 4);
                if sim.chars[c].cons >= 2 {
                    let f = sim.f;
                    st_of(sim, c).q_src = f;
                    c2_tick(sim, c, f);
                }
            },
            BURST_HITMARK - 1,
        );
        // the ticks are set after the hitlag of the slash
        sim.queue_char_task(
            c,
            (c, dot, abs, ap),
            |sim, (c, dot, abs, ap)| {
                for i in 0..5 {
                    sim.add_task(
                        (*c, dot.clone(), abs.clone(), ap.clone()),
                        |sim, (c, dot, abs, ap)| {
                            let s = st_of(sim, *c);
                            let (e, (snap, snap_abs)) = (s.q_absorb, s.q_snap.clone().expect("burst snapshots"));
                            if e != Element::None {
                                let mut ai = abs.clone();
                                ai.element = e;
                                sim.queue_attack_with_snap(ai, snap_abs, ap.clone(), 0, vec![]);
                            }
                            sim.queue_attack_with_snap(dot.clone(), snap, ap.clone(), 0, vec![]);
                        },
                        BURST_FIRST_TICK - (BURST_HITMARK + 1) + 117 * i,
                    );
                }
                if sim.chars[*c].cons >= 6 {
                    c6(sim, *c);
                }
            },
            BURST_HITMARK + 1,
        );
        if sim.chars[c].cons >= 1 {
            sim.reset_action_cooldown(c, Action::Skill);
        }
        sim.set_cd(c, Action::Burst, 900);
        sim.consume_energy(c, 4);
        use Action::*;
        Ok(abil_info(table(93, &[(Attack, 92), (Skill, 92), (Dash, 92), (Swap, 90)]), 90, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 10 } else { 0 }
    }
}
