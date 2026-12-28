//! Baizhu (dendro, catalyst): the sprite of his skill strikes three times and heals everyone; the shields of his burst
//! come one after another, and each heals, strikes and strengthens the dendro reactions of the hero on the field.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, abil_info_offset, attack_info, hit, normal_cancel, one_stat, pt, set, table};
use crate::num::num;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, CbFn, Pos, Snapshot, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::shield::{Shield, ShieldType};
use crate::sim::tables::{baizhu as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Baizhu;

#[derive(Clone, Default)]
struct State {
    /// The first strike of the sprite has yet to bring particles.
    particles: bool,
    /// C6: the sprite of the skill and the sprite of C2 have yet to give a shield.
    c6: [bool; 2],
}

crate::canon_struct!(State { particles, c6 });

const ATTACK_HITMARKS: [&[i32]; 4] = [&[17], &[25], &[23, 35], &[30]];
const CHARGE_HITMARK: i32 = 59;
const SKILL_HITMARK: i32 = 13;
/// From one strike of the sprite to the next, and from the last one to the healing.
const SKILL_INTERVAL: i32 = 48;
const SKILL_RETURN: i32 = 51;
const FIRST_SHIELD: i32 = 81;
const FIRST_REFRESH: i32 = 142;
const REFRESH_EVERY: i32 = 146;

fn attack_frames() -> [Frames; 4] {
    let f = |hit, all, attack, charge| set(set(normal_cancel(hit, all), Action::Attack, attack), Action::Charge, charge);
    [f(17, 33, 22, 19), f(25, 39, 33, 31), f(35, 46, 40, 39), set(f(30, 67, 67, 57), Action::Walk, 62)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 80.0;
    ch.normal_hit_num = 4;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("baizhu");
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

// --- the shields ---

/// A new shield takes the place of the old one, and the old one strikes.
fn shield(sim: &mut Sim, c: usize) {
    if sim.has_shield(ShieldType::BaizhuBurst) {
        spiritvein(sim, c);
    }
    let l = sim.chars[c].talent_burst() as usize;
    let s = Shield {
        owner: c,
        target: -1,
        typ: ShieldType::BaizhuBurst,
        name: "Baizhu Seamless shield",
        src: sim.f,
        ele: Element::Dendro,
        hp: sim.char_max_hp(c) * t::BURST_SHIELD_P_P[l] + t::BURST_SHIELD_FLAT[l],
        em_bonus: num(0.0),
        expires: sim.f + 152,
    };
    sim.add_shield(s);
}

fn spiritvein(sim: &mut Sim, c: usize) {
    let mut ai = hit(c, "Spiritvein Damage", tag::ELEMENTAL_BURST, Element::Dendro, t::BURST_ATK[sim.chars[c].talent_burst() as usize]);
    if sim.chars[c].cons >= 6 {
        ai.flat_dmg = sim.char_max_hp(c) * 0.08;
    }
    let ap = sim.combat.circle_on_target(sim.primary(), None, 1.5);
    sim.queue_attack(ai, ap, 21, 29, vec![]);
}

/// The hero on the field is healed and gets A4.
fn shield_heal(sim: &mut Sim, c: usize) {
    let l = sim.chars[c].talent_burst() as usize;
    let (hp, to) = (sim.char_max_hp(c) * t::BURST_HEAL_P_P[l] + t::BURST_HEAL_FLAT[l], sim.player.active);
    sim.heal(c, to, hp);
    if sim.chars[c].ascension < 4 {
        return;
    }
    let m = Mod::react("baizhu-a4", 360, c, |sim, ai, &c| {
        let share = if ai.catalyzed && matches!(ai.catalyzed_type, "aggravate" | "spread") {
            0.008
        } else {
            match ai.attack_tag {
                tag::BLOOM | tag::HYPERBLOOM | tag::BURGEON | tag::BURNING => 0.02,
                tag::DIRECT_LUNAR_BLOOM => 0.007,
                _ => return num(0.0),
            }
        };
        (sim.char_max_hp(c) / 1000.0).min(50.0) * share
    });
    sim.add_mod(sim.player.active, m.hitlag());
}

fn c6_cb(sim: &mut Sim, c: usize, which: usize) -> Option<CbFn> {
    if sim.chars[c].cons < 6 {
        return None;
    }
    st_of(sim, c).c6[which] = true;
    cb((c, which), |sim, _, &(c, which)| {
        if std::mem::take(&mut st_of(sim, c).c6[which]) {
            shield(sim, c);
        }
    })
}

// --- the sprite ---

fn sprite_heal(sim: &mut Sim, &c: &usize) {
    let l = sim.chars[c].talent_skill() as usize;
    let hp = sim.char_max_hp(c) * t::SKILL_HEAL_P_P[l] + t::SKILL_HEAL_FLAT[l];
    let bonus = sim.char_stat(c, st::HEAL);
    for to in 0..sim.chars.len() {
        sim.heal_with(c, to, hp, bonus);
    }
}

/// After a strike the sprite flies on. Among several enemies it takes the closest of the others, where gcsim takes a
/// random one.
fn fly_on((c, ai, snap, struck): (usize, AttackInfo, Snapshot, i32)) -> Option<CbFn> {
    cb((c, ai, snap, struck), |sim, a, (c, ai, snap, struck)| {
        let near = sim.combat.circle_on_target(Pos::Target(a.target), None, 10.0);
        let all = sim.combat.closest_enemies_within(&near);
        let next = all.iter().copied().find(|&e| TargetRef::Enemy(e) != a.target).or(all.first().copied());
        let Some(next) = next.map(TargetRef::Enemy) else {
            sim.add_task(*c, sprite_heal, SKILL_RETURN);
            return;
        };
        let delay = SKILL_INTERVAL + if next == a.target { 0 } else { 6 };
        let more = if struck + 1 < 3 {
            fly_on((*c, ai.clone(), snap.clone(), struck + 1))
        } else {
            sim.add_task(*c, |sim, &c| sim.add_task(c, sprite_heal, SKILL_RETURN), delay);
            None
        };
        let ap = sim.combat.circle_on_target(Pos::Target(next), None, 0.6);
        sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap, delay, vec![more]);
    })
}

/// C2: once in five seconds a hit of the hero on the field sends one more sprite.
fn c2(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Damage { target, atk, .. } = a else { return };
    if atk.info.actor != sim.player.active || sim.status_active(c, "baizhu-c2-icd") {
        return;
    }
    let mut ai = hit(c, "Gossamer Sprite: Splice. (C2)", tag::ELEMENTAL_ART, Element::Dendro, 2.5);
    ai.icd_tag = icd::TAG_ELEMENTAL_ART;
    ai.icd_group = icd::GROUP_BAIZHU_C2;
    let ap = sim.combat.circle_on_target(Pos::Target(*target), None, 0.6);
    let c6 = c6_cb(sim, c, 1);
    sim.queue_attack(ai, ap, 0, SKILL_HITMARK, vec![c6]);
    let back = |sim: &mut Sim, &c: &usize| {
        let l = sim.chars[c].talent_skill() as usize;
        let hp = (sim.char_max_hp(c) * t::SKILL_HEAL_P_P[l] + t::SKILL_HEAL_FLAT[l]) * 0.2;
        let to = sim.player.active;
        sim.heal(c, to, hp);
    };
    sim.add_task(c, back, SKILL_RETURN);
    sim.add_status(c, "baizhu-c2-icd", 300, false);
}

impl Kit for Baizhu {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension >= 1 {
            let heal = Mod::stat("baizhu-a1-heal-bonus", -1, Some(st::HEAL), (), |sim, _| {
                (sim.hp_ratio(sim.player.active) < 0.5).then(|| one_stat(st::HEAL, 0.2))
            });
            sim.add_mod(c, heal);
            let dendro = Mod::stat("baizhu-a1-dendro-dmg", -1, Some(st::DENDROP), (), |sim, _| {
                (sim.hp_ratio(sim.player.active) >= 0.5).then(|| one_stat(st::DENDROP, 0.25))
            });
            sim.add_mod(c, dendro);
        }
        if sim.chars[c].cons >= 1 {
            sim.set_num_charges(c, Action::Skill, 2);
        }
        if sim.chars[c].cons >= 2 {
            sim.subscribe(Ev::EnemyDamage, "baizhu-c2", c, c2);
        }
        // a shield that ran out or was broken heals and strikes
        sim.subscribe(Ev::ShieldBreak, "baizhu-shield", c, |sim, a, &c| {
            if matches!(a, Args::Shield(s) if s.typ == ShieldType::BaizhuBurst) {
                shield_heal(sim, c);
                spiritvein(sim, c);
            }
        });
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let lvl = sim.chars[c].talent_attack() as usize;
        let (w, h) = [(2.0, 3.0), (2.0, 3.0), (2.4, 3.0), (3.2, 3.0)][n];
        for (&at, mult) in ATTACK_HITMARKS[n].iter().zip(t::ATTACK[n]) {
            let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Dendro, mult[lvl]);
            ai.icd_tag = icd::TAG_NORMAL_ATTACK;
            ai.hitlag_factor = 0.01;
            let ap = sim.box_on_player(Some(pt(0.0, -0.2)), w, h);
            sim.queue_attack(ai, ap, at, at, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], *ATTACK_HITMARKS[n].last().expect("a hit"));
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let ai = hit(c, "Charge Attack", tag::EXTRA, Element::Dendro, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        // the windup is shorter right after a normal attack
        let windup = if sim.current_state() == AnimState::NormalAttack { 14 } else { 0 };
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 2.3);
        let h = CHARGE_HITMARK - windup;
        sim.queue_attack(ai, ap, h, h, vec![]);
        use Action::*;
        let f = table(75, &[(Attack, 70), (Charge, 70), (Skill, 69), (Burst, 70), (Dash, 53), (Jump, 53), (Swap, 68)]);
        Ok(abil_info_offset(f, 53, -windup, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Universal Diagnosis", tag::ELEMENTAL_ART, Element::Dendro, t::SKILL_DAMAGE[sim.chars[c].talent_skill() as usize]);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        let snap = sim.snapshot(c, &mut ai);
        st_of(sim, c).particles = true;
        let particles = cb(c, |sim, a, &c| {
            if a.target.kind() == TargetKind::Enemy && std::mem::take(&mut st_of(sim, c).particles) {
                let n = if sim.roll("baizhu-particles", 0.5) { 4.0 } else { 3.0 };
                let d = sim.chars[c].particle_delay;
                sim.queue_particle("baizhu", n, Element::Dendro, d);
            }
        });
        let next = fly_on((c, ai.clone(), snap.clone(), 1));
        let c6 = c6_cb(sim, c, 0);
        let ap = sim.combat.circle_on_target(sim.primary(), None, 0.6);
        sim.queue_attack_with_snap(ai, snap, ap, SKILL_HITMARK, vec![particles, next, c6]);
        sim.set_cd_with_delay(c, Action::Skill, 600, 23);
        use Action::*;
        let f = table(49, &[(Charge, 48), (Skill, 40), (Burst, 30), (Dash, 29), (Jump, 29), (Walk, 47), (Swap, 28)]);
        Ok(abil_info(f, 28, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.add_task(c, |sim, &c| shield(sim, c), FIRST_SHIELD);
        for i in 0..5 {
            let renew = |sim: &mut Sim, &c: &usize| {
                shield(sim, c);
                shield_heal(sim, c);
            };
            sim.add_task(c, renew, FIRST_SHIELD + FIRST_REFRESH + REFRESH_EVERY * i);
        }
        if sim.chars[c].cons >= 4 {
            for i in 0..sim.chars.len() {
                sim.add_mod(i, Mod::stat_const("baizhu-c4", 900, Some(st::EM), one_stat(st::EM, 80.0)).hitlag());
            }
        }
        sim.set_cd(c, Action::Burst, 1200);
        sim.consume_energy(c, 5);
        use Action::*;
        let f = table(105, &[(Attack, 104), (Skill, 104), (Jump, 104), (Walk, 104), (Swap, 102)]);
        Ok(abil_info(f, 102, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" => 8,
            "yelan-n0" => 5,
            _ => 0,
        }
    }
}
