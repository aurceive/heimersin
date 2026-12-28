//! Chongyun (cryo, claymore): his frost field gives cryo to the melee weapon of the hero inside, and quickens it.
//! Plunging attacks are not here: in gcsim he only plunges with the help of Xianyun.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackInfo, AttackPattern, CbFn, Pos, Snapshot, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::{Kind, Mod, cooldown_fn};
use crate::sim::tables::{chongyun as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, WeaponClass, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Chongyun;

/// The last field: where and when it was laid, and the stats its closing blade keeps.
#[derive(Clone)]
struct State {
    area: Option<AttackPattern>,
    src: i32,
    snap: Option<Snapshot>,
}

impl Default for State {
    fn default() -> State {
        State { area: None, src: -601, snap: None }
    }
}

crate::canon_struct!(State { area, snap } time { src });

const FIELD_KEY: &str = "chongyunfield";
const PARTICLE_ICD_KEY: &str = "chongyun-particle-icd";
const C4_ICD_KEY: &str = "chongyun-c4-icd";
const SKILL_HITMARK: i32 = 36;

const ATTACK_HITMARKS: [i32; 4] = [26, 24, 41, 53];

fn attack_frames() -> [Frames; 4] {
    [normal_cancel(26, 30), normal_cancel(24, 36), normal_cancel(41, 57), normal_cancel(53, 101)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 40.0;
    ch.normal_hit_num = 4;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("chongyun");
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

/// C4: hitting an enemy with cryo on it gives energy.
fn c4(sim: &Sim, c: usize) -> Option<CbFn> {
    if sim.chars[c].cons < 4 {
        return None;
    }
    cb(c, |sim, a, &c| {
        let TargetRef::Enemy(e) = a.target else { return };
        if sim.player.active == c && sim.combat.enemies[e].aura.aura_contains(Element::Cryo) && !sim.status_active(c, C4_ICD_KEY) {
            sim.add_status(c, C4_ICD_KEY, 120, true);
            sim.add_energy(c, "chongyun-c4", 2.0);
        }
    })
}

/// The field touches the active hero.
fn infuse(sim: &mut Sim, c: usize) {
    let who = sim.player.active;
    let dur = (t::INFUSE_DUR[sim.chars[c].talent_skill() as usize] * 60.0) as i32;
    if sim.chars[c].cons >= 2 {
        let quick = cooldown_fn((), |_, a, _| if matches!(a, Action::Skill | Action::Burst) { -0.15 } else { 0.0 });
        sim.add_mod(who, Mod::new("chongyun-c2", dur, Kind::Cooldown(quick)).hitlag());
    }
    if matches!(sim.chars[who].weapon.class, WeaponClass::Claymore | WeaponClass::Spear | WeaponClass::Sword) {
        sim.infuse_weapon(who, "chongyun-ice-weapon", Element::Cryo, dur, &[tag::NORMAL, tag::EXTRA, tag::PLUNGE]);
        if sim.chars[c].ascension >= 1 {
            sim.add_mod(who, Mod::stat_const("chongyun-field", dur, Some(st::ATKSPD), one_stat(st::ATKSPD, 0.08)).hitlag());
        }
    }
}

fn field_tick(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    let s = sim.kit_state_ref::<State>(c);
    if s.src == src && s.area.as_ref().is_some_and(|a| sim.combat.player.within(a)) {
        infuse(sim, c);
    }
}

/// A4: a blade falls where the field ends. A field replaced early ends with the stats of its own cast.
fn a4(sim: &mut Sim, c: usize, delay: i32, replaced: bool) {
    if sim.chars[c].ascension < 4 {
        return;
    }
    let mut ai = hit(c, "Spirit Blade: Chonghua's Layered Frost (A4)", tag::ELEMENTAL_ART, Element::Cryo, t::SKILL[sim.chars[c].talent_skill() as usize]);
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = 100.0;
    let old = if replaced { st_of(sim, c).snap.clone() } else { None };
    let snap = old.unwrap_or_else(|| sim.snapshot(c, &mut ai));
    let src = sim.f;
    let s = st_of(sim, c);
    s.snap = Some(snap.clone());
    let area = s.area.clone().expect("a field");
    sim.add_task((c, At(src), ai, snap, area), closing_blade, delay);
}

fn closing_blade(sim: &mut Sim, (c, At(src), ai, snap, area): &(usize, At, AttackInfo, Snapshot, AttackPattern)) {
    if st_of(sim, *c).src != *src {
        return;
    }
    let at = match sim.combat.closest_enemy_within(area) {
        Some(e) => sim.combat.enemies[e].base.pos(),
        None => area.shape.pos(),
    };
    let ap = sim.combat.circle_on_target(Pos::Point(at), None, 3.5);
    let shred = cb((), |sim, a, _| {
        if let TargetRef::Enemy(e) = a.target {
            sim.enemy_add_resist_mod(e, "chongyun-a4", 480, true, Element::Cryo, -0.1);
        }
    });
    let c4 = c4(sim, *c);
    sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap, 0, vec![shred, c4]);
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 12, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("chongyun", 4.0, Element::Cryo, d);
    }
}

impl Kit for Chongyun {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::CharacterSwap, "chongyun-field", c, |sim, _: &mut Args<'_>, &c| {
            if sim.status_duration(FIELD_KEY) > 0 {
                infuse(sim, c);
            }
        });
        if sim.chars[c].cons >= 6 && sim.flags.damage_mode {
            let m = Mod::attack("chongyun-c6", -1, c, |sim, a, target, &c| {
                let TargetRef::Enemy(e) = target else { return None };
                let e = &sim.combat.enemies[e];
                (a.info.attack_tag == tag::ELEMENTAL_BURST && e.hp / e.max_hp < sim.chars[c].hp_ratio).then(|| one_stat(st::DMGP, 0.15))
            });
            sim.add_mod(c, m);
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let h = ATTACK_HITMARKS[n];
        let mut ai = melee_hit(c, n, StrikeType::Blunt, t::ATTACK[n][sim.chars[c].talent_attack() as usize], [0.1, 0.09, 0.12, 0.12][n]);
        ai.poise_dmg = [105.0, 95.0, 121.0, 152.0][n];
        let ap = match n {
            3 => sim.box_on_player(Some(pt(0.0, -0.5)), 2.0, 3.0),
            _ => sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, 1.0)), 2.0, if n == 1 { 270.0 } else { 360.0 }),
        };
        let c4 = c4(sim, c);
        sim.queue_attack(ai, ap, h, h, vec![c4.clone()]);
        if n == 3 && sim.chars[c].cons >= 1 {
            let ai = hit(c, "Chongyun C1", tag::NONE, Element::Cryo, 0.5);
            let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 1.0);
            for h in [h, h + 5, h + 10] {
                sim.queue_attack(ai.clone(), ap.clone(), h, h, vec![c4.clone()]);
            }
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let src = sim.f;
        st_of(sim, c).src = src;
        // the blade of a field that is still there falls as the new one lands
        if sim.status_duration(FIELD_KEY) > 0 {
            a4(sim, c, SKILL_HITMARK + 45, true);
        }
        let area = sim.circle_on_player(Some(pt(0.0, 1.5)), 8.0);
        let mut ai = hit(c, "Spirit Blade: Chonghua's Layered Frost", tag::ELEMENTAL_ART, Element::Cryo, t::SKILL[sim.chars[c].talent_skill() as usize]);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 150.0;
        ai.durability = 50.0;
        ai.hitlag_factor = 0.01;
        ai.hitlag_halt_frames = 5.4;
        let ap = sim.combat.circle_on_target(Pos::Point(area.shape.pos()), None, 2.5);
        st_of(sim, c).area = Some(area);
        let cbs = vec![cb(c, particles), c4(sim, c)];
        sim.queue_attack(ai, ap, 0, SKILL_HITMARK, cbs);
        sim.queue_char_task(c, (), |sim, _| sim.add_global_status(FIELD_KEY, 600), SKILL_HITMARK);
        for i in (0..=600).step_by(60) {
            sim.add_task((c, At(src)), field_tick, i + SKILL_HITMARK);
        }
        a4(sim, c, 655, false);
        sim.set_cd_with_delay(c, Action::Skill, 900, 34);
        use Action::*;
        Ok(abil_info(table(52, &[(Burst, 51), (Dash, 35), (Jump, 35), (Swap, 49)]), 35, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Spirit Blade: Cloud-Parting Star", tag::ELEMENTAL_BURST, Element::Cryo, t::BURST[sim.chars[c].talent_burst() as usize]);
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 100.0;
        let ap = sim.combat.circle_on_target(sim.primary(), None, 3.5);
        let c4 = c4(sim, c);
        for &h in &[50, 59, 67, 77][..if sim.chars[c].cons >= 6 { 4 } else { 3 }] {
            sim.queue_attack(ai.clone(), ap.clone(), h, h, vec![c4.clone()]);
        }
        sim.set_cd(c, Action::Burst, 720);
        sim.consume_energy(c, 6);
        use Action::*;
        Ok(abil_info(table(79, &[(Attack, 64), (Skill, 64), (Dash, 64), (Jump, 66)]), 64, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 18 } else { 0 }
    }
}
