//! Layla (cryo, sword): stars gather under her shield, and the fourth sends them all to the enemy.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, set, table};
use crate::num::num;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackInfo, AttackPattern, Pos, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::shield::{Shield, ShieldType};
use crate::sim::tables::{icd, layla as t};
use crate::sim::types::{Action, AnimState, Element, Params, TargetKind, TargetRef, StrikeType, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Layla;

#[derive(Clone, Default)]
struct State {
    stars: i32,
    /// The stars are flying out: no new ones come.
    shooting: bool,
    /// A1: the stars that came under this shield.
    a1: i32,
    /// Volleys take turns at the two cooldowns of particles.
    volley: usize,
    /// An older chain of stars or shots stops.
    gather_src: i32,
    shoot_src: i32,
    /// The hits that have already given the energy of C2 and the star of the burst.
    c2_paid: i32,
    burst_paid: i32,
}

crate::canon_struct!(State { stars, shooting, a1, volley } time { gather_src, shoot_src, c2_paid, burst_paid });

const A1_KEY: &str = "layla-a1";
const C4_KEY: &str = "layla-c4";
const STAR: &str = "Shooting Star";
const PARTICLE_ICD_KEYS: [&str; 2] = ["layla-particle-icd-1", "layla-particle-icd-2"];
/// Why a star has come, with the cooldown of that way.
const BY_SKILL: (&str, i32) = ("nightstar-skill-icd", 18);
const BY_BURST: (&str, i32) = ("nightstar-burst-icd", 30);
/// How long a star flies, by the number of those still here.
const TRAVEL: [i32; 4] = [28, 30, 33, 35];
const SHIELD_DUR: i32 = 720;
const BURST_START: i32 = 36;

const ATTACK_HITMARKS: [i32; 3] = [13, 12, 31];

fn attack_frames() -> [Frames; 3] {
    use Action::*;
    [
        set(set(normal_cancel(13, 33), Attack, 19), Charge, 31),
        set(set(normal_cancel(12, 50), Attack, 36), Charge, 37),
        set(normal_cancel(31, 74), Attack, 65),
    ]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 40.0;
    ch.normal_hit_num = 3;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.body = super::body("layla");
    ch.state = Box::new(State { gather_src: -1, shoot_src: -1, c2_paid: -1, burst_paid: -1, ..State::default() });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn a1(sim: &mut Sim, c: usize, stacks: i32) {
    st_of(sim, c).a1 = stacks;
    if sim.chars[c].ascension >= 1 {
        sim.add_shield_bonus(A1_KEY, -1, stacks as f64 * 0.06);
    }
}

fn add_stars(sim: &mut Sim, c: usize, n: i32, (icd, every): (&str, i32)) {
    if st_of(sim, c).shooting || sim.status_active(c, icd) {
        return;
    }
    sim.add_status(c, icd, every, false);
    let stacks = (st_of(sim, c).a1 + 1).min(4);
    a1(sim, c, stacks);
    let f = sim.f;
    let s = st_of(sim, c);
    s.stars = (s.stars + n).min(4);
    if s.stars == 4 {
        (s.shooting, s.shoot_src) = (true, f);
        let volley = s.volley;
        s.volley = 1 - volley;
        sim.add_task((c, At(f), None, volley), shoot, 6);
    }
}

/// One star flies; the first look at the enemy comes half a second before.
fn shoot(sim: &mut Sim, &(c, At(src), last, volley): &(usize, At, Option<usize>, usize)) {
    let s = st_of(sim, c);
    let stars = s.stars;
    if s.shoot_src != src || !s.shooting {
        return;
    }
    let near = sim.combat.closest_enemy_within(&sim.circle_on_player(None, 10.0));
    let Some(last) = last else {
        return sim.add_task((c, At(src), near, volley), shoot, if near.is_some() { 30 } else { 6 });
    };
    let e = near.unwrap_or(last);
    if stars == 4 && sim.chars[c].cons >= 4 {
        for i in 0..sim.chars.len() {
            sim.add_status(i, C4_KEY, 180, true);
        }
    }
    let mut ai = hit(c, STAR, tag::ELEMENTAL_ART, Element::Cryo, t::STAR_DMG[sim.chars[c].talent_skill() as usize]);
    ai.icd_tag = icd::TAG_ELEMENTAL_ART;
    ai.icd_group = icd::GROUP_LAYLA;
    if sim.chars[c].ascension >= 4 {
        ai.flat_dmg = 0.015 * sim.char_max_hp(c);
    }
    let c2 = |sim: &mut Sim, a: &AttackCb<'_>, &c: &usize| {
        let src = a.atk.source_frame;
        if std::mem::replace(&mut st_of(sim, c).c2_paid, src) != src {
            sim.add_energy(c, "layla-c2", 1.0);
        }
    };
    let c2 = if sim.chars[c].cons >= 2 { cb(c, c2) } else { None };
    let ap = sim.combat.circle_hit(PLAYER, Pos::Target(TargetRef::Enemy(e)), None, 0.8);
    sim.queue_attack(ai, ap, 0, TRAVEL[stars as usize - 1], vec![c2, cb((c, volley), particles)]);
    let left = stars - 1;
    let f = sim.f;
    let s = st_of(sim, c);
    s.stars = left;
    if left > 0 {
        return sim.add_task((c, At(src), Some(e), volley), shoot, 27);
    }
    (s.shooting, s.gather_src) = (false, f);
    gather(sim, c, f, false);
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &(c, volley): &(usize, usize)) {
    let icd = PARTICLE_ICD_KEYS[volley];
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, icd) {
        sim.add_status(c, icd, 210, false);
        let n = if sim.roll("layla-particles", 0.33) { 2.0 } else { 1.0 };
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("layla", n, Element::Cryo, d);
    }
}

/// A star comes every second and a half while the shield stands.
fn gather(sim: &mut Sim, c: usize, src: i32, star: bool) {
    if st_of(sim, c).gather_src != src || !sim.has_shield(ShieldType::LaylaSkill) {
        return;
    }
    if star {
        add_stars(sim, c, 1, BY_SKILL);
    }
    let every = if sim.chars[c].cons >= 6 { 72 } else { 90 };
    sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| gather(sim, c, src, true), every);
}

fn curtain(sim: &mut Sim, &c: &usize) {
    let f = sim.f;
    if let Some(s) = sim.shields.list.iter_mut().find(|s| s.typ == ShieldType::LaylaSkill) {
        s.expires = f + SHIELD_DUR;
    } else {
        let l = sim.chars[c].talent_skill() as usize;
        let hp = (sim.char_max_hp(c) * t::SHIELD_PER[l] + t::SHIELD_BASE[l]) * if sim.chars[c].cons >= 1 { 1.2 } else { 1.0 };
        sim.add_shield(Shield {
            owner: c,
            target: -1,
            typ: ShieldType::LaylaSkill,
            name: "Curtain of Slumber (Shield)",
            src: f,
            ele: Element::Cryo,
            hp,
            em_bonus: num(0.0),
            expires: f + SHIELD_DUR,
        });
    }
    sim.self_infusion(Element::Cryo, 25.0, 6);
    st_of(sim, c).gather_src = f;
    gather(sim, c, f, false);
}

fn slug(sim: &mut Sim, (c, ai, area): &(usize, AttackInfo, AttackPattern)) {
    let Some(e) = sim.combat.closest_enemy_within(area) else { return };
    let star = |sim: &mut Sim, a: &AttackCb<'_>, &c: &usize| {
        let src = a.atk.source_frame;
        if std::mem::replace(&mut st_of(sim, c).burst_paid, src) != src && sim.has_shield(ShieldType::LaylaSkill) {
            add_stars(sim, c, 1, BY_BURST);
        }
    };
    let ap = sim.combat.circle_hit(PLAYER, Pos::Target(TargetRef::Enemy(e)), None, 1.5);
    sim.queue_attack(ai.clone(), ap, 56, 56 + 22, vec![cb(*c, star)]);
}

impl Kit for Layla {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::Skill, "stars-skill", c, |sim, _, &c| {
            if sim.has_shield(ShieldType::LaylaSkill) {
                add_stars(sim, c, 2, BY_SKILL);
            }
        });
        sim.subscribe(Ev::ShieldBreak, "layla-shield", c, |sim, a, &c| {
            if matches!(a, Args::Shield(s) if s.typ == ShieldType::LaylaSkill) {
                if !st_of(sim, c).shooting {
                    st_of(sim, c).stars = 0;
                }
                a1(sim, c, 0);
            }
        });
        if sim.chars[c].cons >= 4 {
            sim.subscribe(Ev::EnemyHit, C4_KEY, c, |sim, a, &c| {
                let Args::Hit { atk, .. } = a else { return };
                let who = atk.info.actor;
                if matches!(atk.info.attack_tag, tag::NORMAL | tag::EXTRA) && sim.status_active(who, C4_KEY) {
                    atk.info.flat_dmg += 0.05 * sim.char_max_hp(c);
                    sim.queue_char_task(c, who, |sim, &who| sim.delete_mod(who, C4_KEY), 3);
                }
            });
        }
        if sim.chars[c].cons >= 6 {
            let m = Mod::attack("layla-c6", -1, (), |_, a, _, _| {
                (a.info.attack_tag == tag::ELEMENTAL_BURST || a.info.abil == STAR).then(|| one_stat(st::DMGP, 0.4))
            });
            sim.add_mod(c, m);
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let h = ATTACK_HITMARKS[n];
        let ai = melee_hit(c, n, StrikeType::Slash, t::AUTO[n][sim.chars[c].talent_attack() as usize], [0.03, 0.03, 0.06][n]);
        let ap = match n {
            0 => sim.circle_on_player(Some(pt(0.0, 0.5)), 1.5),
            1 => sim.box_on_player(Some(pt(0.0, -0.6)), 2.2, 3.0),
            _ => sim.box_on_player(Some(pt(0.0, 0.0)), 3.0, 4.5),
        };
        sim.queue_attack(ai, ap, h, h, vec![]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let ap = sim.circle_on_player(Some(pt(0.0, 0.3)), 2.8);
        for (i, h) in [16, 27].into_iter().enumerate() {
            let mut ai = hit(c, format!("Charge {i}"), tag::EXTRA, Element::Physical, t::CHARGE[i][sim.chars[c].talent_attack() as usize]);
            ai.icd_tag = icd::TAG_NORMAL_ATTACK;
            ai.strike_type = StrikeType::Slash;
            if i == 1 {
                ai.hitlag_factor = 0.01;
                ai.hitlag_halt_frames = 3.6;
                ai.can_be_defense_halted = true;
            }
            sim.queue_attack(ai, ap.clone(), h, h, vec![]);
        }
        use Action::*;
        Ok(abil_info(table(49, &[(Skill, 34), (Burst, 34), (Dash, 27), (Jump, 27), (Swap, 29)]), 27, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let ai = hit(c, "Nights of Formal Focus", tag::ELEMENTAL_ART, Element::Cryo, t::SKILL[sim.chars[c].talent_skill() as usize]);
        let ap = sim.circle_on_player(None, 2.5);
        sim.queue_attack(ai, ap, 0, 32, vec![]);
        sim.queue_char_task(c, c, curtain, 19);
        sim.set_cd_with_delay(c, Action::Skill, 720, 19);
        use Action::*;
        Ok(abil_info(table(43, &[(Attack, 41), (Skill, 42), (Walk, 42), (Swap, 41)]), 41, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Starlight Slug", tag::ELEMENTAL_BURST, Element::Cryo, 0.0);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        ai.flat_dmg = sim.char_max_hp(c) * t::BURST[sim.chars[c].talent_burst() as usize];
        let area = sim.circle_on_player(Some(pt(0.0, 1.0)), 12.0);
        for i in 0..8 {
            sim.add_task((c, ai.clone(), area.clone()), slug, BURST_START + 90 * i);
        }
        sim.set_cd(c, Action::Burst, 720);
        sim.consume_energy(c, 6);
        use Action::*;
        Ok(abil_info(table(79, &[(Attack, 65), (Skill, 66), (Dash, 67), (Jump, 66), (Swap, 65)]), 65, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 12 } else { 0 }
    }
}
