//! Яэ Мико (электро, катализатор): тотемы Сэссё Сакуры, откровение (усиленный удар после
//! сверхпроводника или звёздной проводимости), взрыв, снимающий тотемы.

use crate::num::{Num, num};
use std::collections::BTreeMap;

use super::{PLAYER, abil, abil_info, attack_info, normal_cancel, set};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, AttackPattern, CbFn, Pos, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::geom::{self, Point};
use crate::sim::mods::Mod;
use crate::sim::react::POLESTAR_FIELD_KEY;
use crate::sim::tables::{icd, yaemiko as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Yae;

#[derive(Clone)]
struct Kitsune {
    id: u64,
    src: i32,
    area: AttackPattern,
}

crate::canon_struct!(Kitsune { id, area } time { src });

#[derive(Clone, Default)]
struct State {
    radius: f64,
    kitsunes: Vec<Kitsune>,
    next_id: u64,
    revelation: bool,
    /// Номер последнего усиления откровения и номер того, что уже ударило.
    rev_serial: u64,
    rev_done: u64,
}

crate::canon_struct!(State { radius, kitsunes, next_id, revelation, rev_serial, rev_done });

const TOTEM_COUNT: &str = "totems";
const TOTEM_STATUS: &str = "yae_oldest_totem_expiry";
const KITSUNE_DUR: i32 = 900;
const SKILL_START: i32 = 34;
const PARTICLE_ICD_KEY: &str = "yaemiko-particle-icd";
const STELLAR_TEXT: &str = " (Stellar-Conduct)";
const REVELATION_KEY: &str = "yae-revelation";
const REVELATION_ICD_KEY: &str = "yae-revelation-icd";
const BURST_HITMARK: i32 = 100;
const THUNDERBOLT1_HITMARK: i32 = 154;
const CHARGE_HITMARK: i32 = 90;
const ATTACK_HITMARKS: [i32; 3] = [14, 22, 33];
const C1_KEY: &str = "yae-c1";
const NORMAL_HIT_NUM: i64 = 3;

fn attack_frames() -> [Frames; 3] {
    [
        set(normal_cancel(14, 28), Action::Attack, 16),
        set(normal_cancel(22, 40), Action::Attack, 36),
        set(normal_cancel(33, 79), Action::Charge, 74),
    ]
}

fn skill_frames() -> Frames {
    let mut f = abil(37);
    for (a, n) in [(Action::Charge, 36), (Action::Burst, 36), (Action::Dash, 20), (Action::Jump, 20), (Action::Swap, 20)] {
        f = set(f, a, n);
    }
    f
}

fn burst_frames() -> Frames {
    let mut f = abil(114);
    for (a, n) in [(Action::Attack, 112), (Action::Skill, 113), (Action::Dash, 103), (Action::Jump, 104), (Action::Swap, 101)] {
        f = set(f, a, n);
    }
    f
}

fn charge_frames() -> Frames {
    let mut f = abil(96);
    for (a, n) in [(Action::Charge, 95), (Action::Dash, 46), (Action::Jump, 47), (Action::Swap, 94)] {
        f = set(f, a, n);
    }
    f
}

pub fn new(sim: &mut Sim, c: usize, p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 90.0;
    ch.normal_hit_num = NORMAL_HIT_NUM;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.body = super::body("yaemiko");
    let revelation = p.get("revelation").copied().unwrap_or(1) > 0;
    ch.state = Box::new(State { revelation, ..State::default() });
    sim.set_num_charges(c, Action::Skill, 3);
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn revelation(sim: &Sim, c: usize) -> bool {
    sim.kit_state_ref::<State>(c).revelation
}

fn rev_bonus_dur(sim: &Sim, c: usize) -> i32 {
    if revelation(sim, c) { 10 * 60 } else { 0 }
}

fn radiance_ssc(sim: &Sim, c: usize) -> bool {
    revelation(sim, c) && sim.status_active(c, POLESTAR_FIELD_KEY)
}

fn count(sim: &Sim, c: usize) -> usize {
    sim.kit_state_ref::<State>(c).kitsunes.len()
}

fn sakura_level(sim: &Sim, c: usize) -> usize {
    let n = count(sim, c);
    if n == 0 {
        return 0;
    }
    assert!(n <= 3, "wtf more than 3 totems");
    n + if sim.chars[c].cons >= 2 { 1 } else { 0 }
}

fn alive(sim: &Sim, c: usize, id: u64) -> bool {
    sim.kit_state_ref::<State>(c).kitsunes.iter().any(|k| k.id == id)
}

fn particle_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy {
            return;
        }
        if sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 150, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("yaemiko", 1.0, Element::Electro, d);
    })
}

fn total_dur(sim: &Sim, c: usize) -> i32 {
    KITSUNE_DUR + rev_bonus_dur(sim, c) - SKILL_START
}

fn make_kitsune(sim: &mut Sim, c: usize) {
    let f = sim.f;
    let r = st_of(sim, c).radius;
    let ppos = sim.combat.player.pos();
    let area = sim.combat.circle_on_target(Pos::Point(ppos), None, r);
    let s = st_of(sim, c);
    let id = s.next_id;
    s.next_id += 1;
    let k = Kitsune { id, src: f, area };
    sim.add_task((c, id), |sim, &(c, id)| kitsune_tick(sim, c, id), 120 - SKILL_START);
    let td = total_dur(sim, c);
    sim.add_task((c, id), |sim, &(c, id)| {
            if !alive(sim, c, id) {
                return;
            }
            pop_oldest(sim, c);
        },
        td,
    );
    if count(sim, c) == 0 {
        sim.add_global_status(TOTEM_STATUS, td);
    }
    if count(sim, c) == 3 {
        pop_oldest(sim, c);
        a1_on_pop(sim, c);
    }
    st_of(sim, c).kitsunes.push(k);
    let n = count(sim, c) as i64;
    sim.chars[c].set_tag(TOTEM_COUNT, n);
}

fn pop_all(sim: &mut Sim, c: usize) {
    st_of(sim, c).kitsunes.clear();
    sim.status.remove(TOTEM_STATUS);
    sim.chars[c].set_tag(TOTEM_COUNT, 0);
}

fn pop_oldest(sim: &mut Sim, c: usize) {
    if count(sim, c) == 0 {
        return;
    }
    st_of(sim, c).kitsunes.remove(0);
    if count(sim, c) > 0 {
        let src = sim.kit_state_ref::<State>(c).kitsunes[0].src;
        // так у gcsim: от появления тотема вперёд, а не до его конца
        let dur = sim.f - src + total_dur(sim, c);
        assert!(dur >= 0, "oldest totem should have expired already?");
        sim.add_global_status(TOTEM_STATUS, dur);
    } else {
        sim.status.remove(TOTEM_STATUS);
    }
    let n = count(sim, c) as i64;
    sim.chars[c].set_tag(TOTEM_COUNT, n);
}

fn a1_on_pop(sim: &mut Sim, c: usize) {
    if sim.chars[c].ascension < 1 || !revelation(sim, c) {
        return;
    }
    let mut ai = AttackInfo {
        actor: c,
        abil: "Yae A1".into(),
        attack_tag: tag::NONE,
        icd_tag: icd::TAG_NONE,
        icd_group: icd::GROUP_DEFAULT,
        strike_type: StrikeType::Default,
        element: Element::Electro,
        durability: 0.0,
        mult: num(0.4),
        ..Default::default()
    };
    let ap = sim.combat.circle_on_target(sim.primary(), None, 0.5);
    if radiance_ssc(sim, c) {
        ai.attack_tag = tag::DIRECT_STELLAR_CONDUCT;
        ai.abil += STELLAR_TEXT;
        ai.ignore_def_percent = 1.0;
        ai.mult = num(0.5);
    }
    sim.queue_attack(ai, ap, 64, 64, vec![]);
}

/// Усиление откровения: плоский урон и обратный вызов с ударом звёздной проводимости.
fn revelation_enhance(sim: &mut Sim, c: usize) -> (Num, Option<CbFn>) {
    if !revelation(sim, c) || !sim.status_active(c, REVELATION_KEY) || sim.status_active(c, REVELATION_ICD_KEY) {
        return (num(0.0), None);
    }
    sim.add_status(c, REVELATION_ICD_KEY, 150, true);
    sim.delete_mod(c, REVELATION_KEY);
    let dmg = 0.8 * sim.char_total_atk(c);
    if !radiance_ssc(sim, c) {
        return (dmg, None);
    }
    // удар один на атаку: метка в состоянии по номеру усиления
    let s = st_of(sim, c);
    s.rev_serial += 1;
    let serial = s.rev_serial;
    let f = cb((c, serial), |sim, a, &(c, serial)| {
        if a.target.kind() != TargetKind::Enemy {
            return;
        }
        let s = st_of(sim, c);
        if s.rev_done >= serial {
            return;
        }
        s.rev_done = serial;
        let ai = AttackInfo {
            actor: c,
            abil: format!("Sesshou Sakura{STELLAR_TEXT}"),
            attack_tag: tag::DIRECT_STELLAR_CONDUCT,
            icd_tag: icd::TAG_NONE,
            icd_group: icd::GROUP_DEFAULT,
            strike_type: StrikeType::Pierce,
            element: Element::Electro,
            mult: num(2.0),
            ignore_def_percent: 1.0,
            ..Default::default()
        };
        let key = sim.combat.key_of(a.target);
        let ap = sim.combat.single_target(key);
        sim.queue_attack(ai, ap, 12, 12, vec![]);
    });
    (dmg, f)
}

fn kitsune_tick(sim: &mut Sim, c: usize, id: u64) {
    let Some(k) = sim.kit_state_ref::<State>(c).kitsunes.iter().find(|k| k.id == id).cloned() else {
        return;
    };
    let tick = |sim: &mut Sim, c: usize, pos: Point| {
        let lvl = sakura_level(sim, c);
        assert!(lvl >= 1, "sakura level should not be < 1 during tick");
        let (flat, rev_cb) = revelation_enhance(sim, c);
        let tl = sim.chars[c].talent_skill() as usize;
        let ai = AttackInfo {
            abil: "Sesshou Sakura Tick".into(),
            actor: c,
            attack_tag: tag::ELEMENTAL_ART,
            mult: num(t::SKILL[lvl - 1][tl]),
            icd_tag: icd::TAG_ELEMENTAL_ART,
            icd_group: icd::GROUP_DEFAULT,
            strike_type: StrikeType::Default,
            element: Element::Electro,
            durability: 25.0,
            flat_dmg: num(flat),
            ignore_def_percent: if sim.chars[c].cons >= 6 { 0.6 } else { 0.0 },
            ..Default::default()
        };
        let ap = sim.combat.circle_on_target(Pos::Point(pos), None, 0.5);
        let c4 = c4_cb(sim, c);
        sim.queue_attack(ai, ap, 1, 1, vec![particle_cb(c), rev_cb, c4]);
    };
    let enemies = sim.combat.enemies_within(&k.area);
    match enemies.len() {
        0 => {
            if sim.combat.gadgets.iter().flatten().any(|g| g.base.within(&k.area)) {
                unimplemented!("yae totem ticking a gadget");
            }
        }
        1 => {
            let p = sim.combat.enemies[enemies[0]].base.pos();
            tick(sim, c, p);
        }
        _ => unimplemented!("random enemy choice: ananke branches on it"),
    }
    sim.add_task((c, id), |sim, &(c, id)| kitsune_tick(sim, c, id), 176);
}

fn c4_cb(sim: &Sim, c: usize) -> Option<CbFn> {
    if sim.chars[c].cons >= 4 {
        unimplemented!("yae c4");
    }
    None
}

impl Kit for Yae {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        // a4: урон навыка от мастерства
        if sim.chars[c].ascension >= 4 {
            let m = Mod::attack("yaemiko-a4", -1, c, |sim, atk, _, &c| {
                if atk.info.attack_tag != tag::ELEMENTAL_ART {
                    return None;
                }
                let mut m = zero_stats();
                m[st::DMGP] = sim.char_stat(c, st::EM) * 0.0015;
                Some(m)
            });
            sim.add_mod(c, m);
        }
        // откровение
        if revelation(sim, c) {
            let hook = |sim: &mut Sim, a: &mut Args<'_>, &c: &usize| {
                let Args::Hit { target, .. } = a else { return };
                if target.kind() != TargetKind::Enemy {
                    return;
                }
                sim.add_status(c, REVELATION_KEY, 8 * 60, true);
            };
            sim.subscribe(Ev::Superconduct, REVELATION_KEY, c, hook);
            sim.subscribe(Ev::StellarConduct, REVELATION_KEY, c, hook);
        }
        // c1
        if sim.chars[c].cons >= 1 && revelation(sim, c) {
            fn gain(sim: &mut Sim) {
                for i in 0..sim.chars.len() {
                    let mut m = zero_stats();
                    m[st::ELECTROP] = num(0.5);
                    let sm = Mod::stat_const(&format!("{C1_KEY}-electro"), 600, Some(st::ELECTROP), m).hitlag();
                    sim.add_mod(i, sm);
                    let rm = Mod::react(&format!("{C1_KEY}-ssc"), 600, (), |_, ai, _| {
                        if ai.attack_tag == tag::DIRECT_STELLAR_CONDUCT { num(0.5) } else { num(0.0) }
                    })
                    .hitlag();
                    sim.add_mod(i, rm);
                }
            }
            let hook = |sim: &mut Sim, a: &mut Args<'_>, &c: &usize| {
                let Args::Hit { target, atk } = a else { return };
                if target.kind() != TargetKind::Enemy || atk.info.actor != c {
                    return;
                }
                gain(sim);
            };
            sim.subscribe(Ev::Superconduct, C1_KEY, c, hook);
            sim.subscribe(Ev::StellarConduct, C1_KEY, c, hook);
            sim.subscribe(Ev::EnemyDamage, C1_KEY, c, |sim, a, &c| {
                let Args::Damage { target, atk, .. } = a else { return };
                if target.kind() != TargetKind::Enemy || atk.info.actor != c {
                    return;
                }
                if atk.info.attack_tag != tag::DIRECT_STELLAR_CONDUCT {
                    return;
                }
                gain(sim);
            });
        }
        // c2
        if sim.chars[c].cons < 2 {
            st_of(sim, c).radius = 12.5;
        } else {
            st_of(sim, c).radius = 20.0;
            if revelation(sim, c) {
                return Err("yae c2 is not implemented yet".into());
            }
        }
        if sim.chars[c].cons >= 4 {
            return Err("yae c4 is not implemented yet".into());
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let travel = p.get("travel").copied().unwrap_or(10) as i32;
        let n = sim.chars[c].normal_counter as usize;
        let lvl = sim.chars[c].talent_attack() as usize;
        let ai = AttackInfo {
            actor: c,
            abil: format!("Normal {n}"),
            attack_tag: tag::NORMAL,
            icd_tag: icd::TAG_NORMAL_ATTACK,
            icd_group: icd::GROUP_DEFAULT,
            strike_type: StrikeType::Default,
            element: Element::Electro,
            durability: 25.0,
            mult: num(t::ATTACK[n][lvl]),
            ..Default::default()
        };
        let ap = sim.combat.box_hit(PLAYER, sim.primary(), None, 2.0, 8.0);
        sim.queue_attack(ai, ap, 0, ATTACK_HITMARKS[n] + travel, vec![]);
        let fr = attack_frames();
        let info = attack_info(sim, c, &fr, fr[n][Action::Invalid as usize], ATTACK_HITMARKS[n]);
        sim.chars[c].advance_normal_index();
        Ok(info)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_attack() as usize;
        let ai = AttackInfo {
            actor: c,
            abil: "Charge Attack".into(),
            attack_tag: tag::EXTRA,
            icd_tag: icd::TAG_EXTRA_ATTACK,
            icd_group: icd::GROUP_YAE_CHARGED,
            strike_type: StrikeType::Default,
            element: Element::Electro,
            durability: 25.0,
            mult: num(t::CHARGE[lvl]),
            ..Default::default()
        };
        let windup = if sim.current_state() == AnimState::NormalAttack { 14 } else { 0 };
        let pos = sim.combat.player.pos();
        let dir = sim.combat.player.direction;
        for i in 0..5 {
            let next = geom::offset_point(pos, geom::pt(0.0, 1.65 * (i + 1) as f64), dir);
            let ap = sim.combat.box_hit(PLAYER, Pos::Point(next), None, 2.0, 2.0);
            sim.queue_attack(ai.clone(), ap, 0, CHARGE_HITMARK + i * 9 - windup, vec![]);
        }
        let fr = charge_frames();
        Ok(ActionInfo::new(
            (fr, windup),
            |_, a, (fr, windup)| fr[a as usize] - windup,
            fr[Action::Invalid as usize] - windup,
            fr[Action::Dash as usize] - windup,
            AnimState::ChargeAttack,
        ))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.add_task(c, |sim, &c| make_kitsune(sim, c), SKILL_START);
        sim.set_cd_with_delay(c, Action::Skill, 4 * 60, 16);
        let fr = skill_frames();
        Ok(abil_info(fr, fr[Action::Dash as usize], AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_burst() as usize;
        let mut ai = AttackInfo {
            actor: c,
            abil: "Great Secret Art: Tenko Kenshin".into(),
            attack_tag: tag::ELEMENTAL_BURST,
            icd_tag: icd::TAG_NONE,
            icd_group: icd::GROUP_DEFAULT,
            strike_type: StrikeType::Default,
            element: Element::Electro,
            durability: 25.0,
            mult: num(t::BURST[0][lvl]),
            ..Default::default()
        };
        let ap = sim.combat.circle_on_target(sim.primary(), None, 7.0);
        sim.queue_attack(ai.clone(), ap, BURST_HITMARK, BURST_HITMARK, vec![]);
        ai.abil = "Tenko Thunderbolt".into();
        ai.mult = num(t::BURST[1][lvl]);
        let ap = sim.combat.circle_on_target(sim.primary(), None, 7.0);
        for i in 0..count(sim, c) as i32 {
            let d = THUNDERBOLT1_HITMARK + i * 24;
            sim.queue_attack(ai.clone(), ap.clone(), d, d, vec![]);
            if sim.chars[c].cons >= 1 {
                sim.add_task(c, |sim, &c| sim.add_energy(c, "yae-c1", 8.0), d);
            }
            if sim.chars[c].ascension >= 1 {
                sim.reset_action_cooldown(c, Action::Skill);
            }
        }
        if !revelation(sim, c) {
            pop_all(sim, c);
        }
        sim.consume_energy(c, 2);
        sim.set_cd(c, Action::Burst, 22 * 60);
        let fr = burst_frames();
        Ok(abil_info(fr, fr[Action::Swap as usize], AnimState::Burst))
    }

    fn low_plunge(&self, sim: &mut Sim, _c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.player.airborne = crate::sim::player::Airborne::Grounded;
        Err("low_plunge can only be used while airborne".into())
    }
    fn high_plunge(&self, sim: &mut Sim, _c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.player.airborne = crate::sim::player::Airborne::Grounded;
        Err("high_plunge can only be used while airborne".into())
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 7 } else { 0 }
    }
}

#[allow(dead_code)]
fn _target(_: TargetRef) {}
