//! Коломбина (гидро, катализатор): навык с тиками и «притяжением», которое копится от лунных реакций и
//! бьёт лунным ударом; взрыв усиливает лунные реакции отряда. Сделан только лунный заряд: лунное
//! цветение и кристаллизация — нет. Созвездия — до третьего.

use crate::num::num;
use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info_windup, normal_cancel, pt, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, AttackPattern, CbFn, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::react::{LC_EXTRA_KEY, LUNAR_CHARGE_ENABLE_KEY};
use crate::sim::tables::{columbina as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Columbina;

#[derive(Clone, Default)]
struct State {
    skill_src: i32,
    burst_src: i32,
    gravity: f64,
    /// Накопление идёт; реакция, от которой копится, уже была.
    counting: bool,
    reacted: bool,
    a1_stacks: i64,
    area: Option<AttackPattern>,
}

crate::canon_struct!(State { gravity, counting, reacted, a1_stacks, area } time { skill_src, burst_src });

const SKILL_KEY: &str = "columbina-skill";
const GRAVITY_KEY: &str = "columbina-gravity";
const PARTICLE_ICD_KEY: &str = "columbina-particle-icd";
const BURST_KEY: &str = "columbina-q";
const BURST_BUFF_KEY: &str = "columbina-q-buff";
const A1_KEY: &str = "columbina-a1";
const C1_ICD_KEY: &str = "columbina-c1-icd";
const C2_KEY: &str = "columbina-c2";
/// How much the constellations elevate everyone's lunar damage, by their number.
const ELEVATION: [f64; 4] = [0.0, 0.015, 0.085, 0.1];
const ATTACK_HITMARKS: [i32; 3] = [23, 20, 41];
const CHARGE_HITMARK: i32 = 57;

fn attack_frames() -> [Frames; 3] {
    let f = |hit, all, attack, charge| set(set(normal_cancel(hit, all), Action::Attack, attack), Action::Charge, charge);
    [f(23, 36, 24, 24), f(20, 37, 20, 33), f(41, 76, 74, 71)]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    if sim.chars[c].cons > 3 {
        return Err("columbina c4+ is not implemented yet".into());
    }
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 3;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.moonsign = 1;
    ch.body = super::body("columbina");
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn hydro(c: usize, abil: &str, attack_tag: u8, mult: f64) -> AttackInfo {
    AttackInfo {
        actor: c,
        abil: abil.into(),
        attack_tag,
        icd_tag: icd::TAG_NONE,
        icd_group: icd::GROUP_DEFAULT,
        strike_type: StrikeType::Default,
        element: Element::Hydro,
        durability: 25.0,
        mult: num(mult),
        ..Default::default()
    }
}

/// Раз в 3 кадра копится полединицы притяжения, пока идёт навык и недавно была лунная реакция.
fn accumulate(sim: &mut Sim, c: usize) {
    if !sim.status_active(c, GRAVITY_KEY) || !sim.status_active(c, SKILL_KEY) {
        st_of(sim, c).counting = false;
        return;
    }
    let rate = if sim.chars[c].cons >= 2 { 1.34 } else { 1.0 };
    let s = st_of(sim, c);
    s.counting = true;
    if s.reacted {
        s.gravity += 10.0 * 0.05 * rate;
    }
    if s.gravity >= 60.0 {
        s.gravity = 0.0;
        interference(sim, c);
    }
    sim.queue_char_task(c, c, |sim, &c| accumulate(sim, c), 3);
}

fn interference(sim: &mut Sim, c: usize) {
    let mut ai = hydro(c, "Gravity Interference (Lunar-Charged)", tag::DIRECT_LUNAR_CHARGED, t::SKILL_LC[sim.chars[c].talent_skill() as usize]);
    ai.element = Element::Electro;
    ai.durability = 0.0;
    ai.use_hp = true;
    ai.ignore_def_percent = 1.0;
    let ap = sim.combat.circle_on_target(sim.primary(), None, 6.0);
    if sim.chars[c].ascension >= 1 {
        let on = sim.status_active(c, A1_KEY);
        let s = st_of(sim, c);
        s.a1_stacks = if on { (s.a1_stacks + 1).min(3) } else { 1 };
        let m = Mod::stat(A1_KEY, 10 * 60, Some(st::CR), c, |sim, &c| {
            let mut m = zero_stats();
            m[st::CR] = num(0.05 * state(sim, c).a1_stacks as f64);
            Some(m)
        });
        sim.add_mod(c, m.hitlag());
    }
    let (cons, gleam) = (sim.chars[c].cons, sim.moonsign_level() >= 2);
    if cons >= 1 && gleam {
        sim.add_energy(sim.player.active, "columbina-c1", 6.0);
    }
    if cons >= 2 {
        let mut m = zero_stats();
        m[st::HPP] = num(0.4);
        sim.add_mod(c, Mod::stat_const(C2_KEY, 8 * 60, Some(st::HPP), m));
        for i in (0..sim.chars.len()).filter(|_| gleam) {
            let m = Mod::stat("columbina-c2-atk", 8 * 60, Some(st::ATK), (c, i), |sim, &(c, i)| {
                (sim.player.active == i).then(|| {
                    let mut m = zero_stats();
                    m[st::ATK] = 0.01 * sim.char_max_hp(c);
                    m
                })
            });
            sim.add_mod(i, m);
        }
    }
    sim.queue_char_task(c, (ai, ap), |sim, (ai, ap)| sim.queue_attack(ai.clone(), ap.clone(), 0, 0, vec![]), 43);
}

fn gravity_from_reaction(sim: &mut Sim, c: usize) {
    sim.add_status(c, GRAVITY_KEY, 120, false);
    if !state(sim, c).counting {
        accumulate(sim, c);
    }
}

fn particle_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 180, false);
        let n = if sim.roll("columbina-particle", 0.67) { 1.0 } else { 2.0 };
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("columbina", n, Element::Hydro, d);
    })
}

fn skill_tick(sim: &mut Sim, c: usize, src: i32) {
    if state(sim, c).skill_src != src || !sim.status_active(c, SKILL_KEY) {
        return;
    }
    let mut ai = hydro(c, "Skill (DoT)", tag::ELEMENTAL_ART, t::SKILL_DOT[sim.chars[c].talent_skill() as usize]);
    ai.use_hp = true;
    let r = if sim.moonsign_level() >= 2 { 6.0 } else { 4.0 };
    let ap = sim.combat.circle_on_target(PLAYER, None, r);
    sim.queue_attack(ai, ap, 0, 0, vec![particle_cb(c)]);
    sim.add_task((c, At(src)), |sim, &(c, At(src))| skill_tick(sim, c, src), 117);
}

fn burst_buff(sim: &mut Sim, c: usize, src: i32) {
    let s = state(sim, c);
    if s.burst_src != src || !s.area.as_ref().is_some_and(|a| sim.combat.player.within(a)) {
        return;
    }
    let v = t::BURST_BUFF[sim.chars[c].talent_burst() as usize];
    for i in 0..sim.chars.len() {
        let m = Mod::react(BURST_BUFF_KEY, 72, v, |_, ai, &v| if tag::is_lunar(ai.attack_tag) { num(v) } else { num(0.0) });
        sim.add_mod(i, m.hitlag());
    }
}

impl Kit for Columbina {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::LunarCharged, "columbina-gravity-lc", c, |sim, a, &c| {
            let Args::Hit { target, .. } = a else { return };
            if target.kind() != TargetKind::Enemy || !sim.status_active(c, SKILL_KEY) {
                return;
            }
            st_of(sim, c).reacted = true;
            gravity_from_reaction(sim, c);
        });
        sim.subscribe(Ev::EnemyDamage, "columbina-gravity-on-dmg", c, |sim, a, &c| {
            let Args::Damage { atk, .. } = a else { return };
            if !tag::is_lunar(atk.info.attack_tag) || !sim.status_active(c, SKILL_KEY) {
                return;
            }
            gravity_from_reaction(sim, c);
            st_of(sim, c).reacted = true;
        });
        if sim.chars[c].ascension >= 4 {
            sim.subscribe(Ev::LunarCharged, "columbina-a4-lc", c, |sim, a, &c| {
                let Args::Hit { target, .. } = a else { return };
                if target.kind() != TargetKind::Enemy {
                    return;
                }
                if sim.status_active(c, BURST_BUFF_KEY) {
                    sim.custom.insert(LC_EXTRA_KEY.into(), 0.33);
                } else {
                    sim.custom.remove(LC_EXTRA_KEY);
                }
            });
        }
        if sim.chars.iter().any(|x| x.element == Element::Dendro) {
            return Err("columbina with a dendro character is not supported yet: they would trigger Lunar-Bloom".into());
        }
        if sim.chars.iter().any(|x| x.element == Element::Geo) {
            return Err("columbina with a geo character is not supported yet: they would trigger Lunar-Crystallize".into());
        }
        // the strike of C1 comes without any reaction, and only its Lunar-Charged kind is supported
        if sim.chars[c].cons >= 1 && !sim.chars.iter().any(|x| x.element == Element::Electro) {
            return Err("columbina with constellations needs an electro character: other lunar reactions are not supported".into());
        }
        sim.custom.insert(LUNAR_CHARGE_ENABLE_KEY.into(), 1.0);
        for (ev, key, direct) in [(Ev::EnemyHit, "columbina-lunar-bonus", true), (Ev::SpecialReactionAttack, "columbina-lunar-bonus-lunar-atk", false)] {
            sim.subscribe(ev, key, (c, direct), |sim, a, &(c, direct)| {
                let Args::Hit { atk, .. } = a else { return };
                let tag = atk.info.attack_tag;
                if if direct { tag::is_lunar_direct(tag) } else { tag::is_lunar_react(tag) } {
                    atk.info.elevation += ELEVATION[sim.chars[c].cons as usize];
                    atk.info.base_dmg_bonus += (sim.char_max_hp(c) / 1000.0 * 0.002).min(0.07);
                }
            });
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let windup = if n == 0 && matches!(sim.current_state(), AnimState::NormalAttack | AnimState::ChargeAttack) { 2 } else { 0 };
        let mut ai = hydro(c, &format!("Normal {n}"), tag::NORMAL, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, [1.0, 1.0, 2.5][n]);
        sim.queue_attack(ai, ap, ATTACK_HITMARKS[n] + windup, ATTACK_HITMARKS[n] + windup, vec![]);
        let r = attack_info_windup(sim, c, &attack_frames(), ATTACK_HITMARKS[n], windup);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        // росы для лунного цветения без дендро нет
        let windup = match sim.current_state() {
            AnimState::ChargeAttack => 3,
            AnimState::NormalAttack => -2,
            _ => 15,
        };
        let ai = hydro(c, "Charge Attack", tag::EXTRA, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 3.5);
        sim.queue_attack(ai, ap, CHARGE_HITMARK + windup, CHARGE_HITMARK + windup, vec![]);
        use Action::*;
        let h = CHARGE_HITMARK;
        let f = table(101, &[(Attack, 94), (Skill, h), (Burst, h), (Dash, h), (Jump, h), (Walk, 99), (Swap, h)]);
        Ok(abil_info(f, h, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.queue_char_task(
            c,
            c,
            |sim, &c| {
                let mut ai = hydro(c, "Skill", tag::ELEMENTAL_ART, t::SKILL[sim.chars[c].talent_skill() as usize]);
                ai.use_hp = true;
                let ap = sim.combat.circle_on_target(PLAYER, None, 6.0);
                sim.queue_attack(ai, ap, 0, 0, vec![]);
                // повтор при действующем навыке тиков не сбивает
                if !sim.status_active(c, SKILL_KEY) {
                    let src = sim.f;
                    let s = st_of(sim, c);
                    s.gravity = 0.0;
                    s.skill_src = src;
                    sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| skill_tick(sim, c, src), 117);
                }
                sim.add_status(c, SKILL_KEY, 25 * 60, true);
                if sim.chars[c].cons >= 1 && !sim.status_active(c, C1_ICD_KEY) {
                    sim.add_status(c, C1_ICD_KEY, 15 * 60, true);
                    interference(sim, c);
                }
            },
            21,
        );
        sim.set_cd_with_delay(c, Action::Skill, 17 * 60, 20);
        use Action::*;
        let f = table(41, &[(Charge, 40), (Skill, 28), (Burst, 28), (Dash, 27), (Jump, 32), (Swap, 26)]);
        Ok(abil_info(f, 26, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hydro(c, "Burst", tag::ELEMENTAL_BURST, t::BURST[sim.chars[c].talent_burst() as usize]);
        ai.durability = 50.0;
        ai.use_hp = true;
        let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.5)), 6.5);
        sim.queue_attack(ai, ap, 110, 110, vec![]);
        let area = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.5)), 20.0);
        st_of(sim, c).area = Some(area);
        sim.add_task(
            c,
            |sim, &c| {
                let src = sim.f;
                st_of(sim, c).burst_src = src;
                sim.add_global_status(BURST_KEY, 20 * 60);
                for i in (0..=20 * 60).step_by(48) {
                    sim.add_task((c, At(src)), |sim, &(c, At(src))| burst_buff(sim, c, src), i);
                }
            },
            86,
        );
        sim.consume_energy(c, 6);
        sim.set_cd(c, Action::Burst, 15 * 60);
        use Action::*;
        let f = table(131, &[(Charge, 130), (Skill, 122), (Dash, 122), (Jump, 124), (Swap, 122)]);
        Ok(abil_info(f, 122, AnimState::Burst))
    }

    fn jump(&self, sim: &mut Sim, _c: usize, _p: &Params) -> KResult<ActionInfo> {
        let f = if sim.current_state() == AnimState::Dash { 52 } else { 48 };
        Ok(abil_info(super::abil(f), f, AnimState::Jump))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" || k == "yelan-n0" { 10 } else { 0 }
    }
}
