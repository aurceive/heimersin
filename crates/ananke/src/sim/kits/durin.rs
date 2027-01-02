//! Дурин (пиро, меч): навык с выбором белой (навык ещё раз) или чёрной (обычная атака) формы, взрыв с
//! драконом этой формы.

use crate::num::{Num, num};
use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, normal_cancel, one_stat, pt, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, CbFn, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::tables::{durin as t, icd};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Durin;

#[derive(Clone, Default)]
struct State {
    burst_src: i32,
    a4_stacks: i32,
    /// C1: what is left of Cycle of Enlightenment, by character.
    c1_stacks: [i32; 4],
}

crate::canon_struct!(State { a4_stacks, c1_stacks } time { burst_src });

const WINDOW_KEY: &str = "durin-essential-transformation";
const PARTICLE_ICD_KEY: &str = "durin-particle-icd";
const WHITE_KEY: &str = "confirmation-of-purity";
const BLACK_KEY: &str = "denial-of-darkness";
const ENERGY_ICD_KEY: &str = "durin-skill-energy-icd";
const BURST_WHITE_KEY: &str = "durin-burst-white";
const BURST_BLACK_KEY: &str = "durin-burst-black";
const A1_BLACK_KEY: &str = "durin-a1-black";
const BURST_DUR: i32 = 1230;
const BURST_HITMARK: [i32; 3] = [97, 121, 154];
const BLACK_HITMARK: [i32; 3] = [32, 37, 42];
const ATTACK_HITMARKS: [&[i32]; 4] = [&[11], &[9], &[14, 37], &[38]];
const ATTACK_HALT: [&[f64]; 4] = [&[0.02], &[0.03], &[0.0, 0.03], &[0.05]];
const CHARGE_HITMARK: i32 = 17;

fn attack_frames() -> [Frames; 4] {
    let f = |hit, all, attack, charge| set(set(normal_cancel(hit, all), Action::Attack, attack), Action::Charge, charge);
    [f(11, 29, 19, 21), f(9, 30, 14, 21), f(37, 55, 48, 43), set(normal_cancel(38, 66), Action::Walk, 65)]
}

pub fn new(sim: &mut Sim, c: usize, p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 70.0;
    ch.normal_hit_num = 4;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("durin");
    ch.is_hexerei = super::hexerei(p);
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn hex_bonus(sim: &Sim, c: usize) -> f64 {
    if sim.chars[c].is_hexerei && sim.hexerei_count() >= 2 { 1.75 } else { 1.0 }
}

fn pyro(c: usize, abil: &str, attack_tag: u8, icd_tag: u16, icd_group: u16, mult: impl Into<Num>) -> AttackInfo {
    AttackInfo {
        actor: c,
        abil: abil.into(),
        attack_tag,
        icd_tag,
        icd_group,
        strike_type: StrikeType::Default,
        element: Element::Pyro,
        durability: 25.0,
        mult: num(mult),
        ..Default::default()
    }
}

fn particle_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 18, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("durin", 4.0, Element::Pyro, d);
    })
}

/// Повторное нажатие: форма сменяется, раз в 6 с приходит энергия.
fn recast(sim: &mut Sim, c: usize, on: &str, off: &str) {
    sim.delete_mod(c, WINDOW_KEY);
    sim.delete_mod(c, off);
    sim.add_status(c, on, 30 * 60, true);
    if !sim.status_active(c, ENERGY_ICD_KEY) {
        let e = t::SKILL_ENERGY[sim.chars[c].talent_skill() as usize];
        sim.add_energy(c, "durin-skill", e);
        sim.add_status(c, ENERGY_ICD_KEY, 6 * 60, true);
    }
}

fn recast_white(sim: &mut Sim, c: usize) -> ActionInfo {
    let mult = t::SKILL_WHITE[sim.chars[c].talent_skill() as usize];
    let ai = pyro(c, "Confirmation of Purity", tag::ELEMENTAL_ART, icd::TAG_ELEMENTAL_ART, icd::GROUP_DEFAULT, mult);
    sim.queue_char_task(
        c,
        (c, ai),
        |sim, (c, ai)| {
            let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 1.2)), 4.5);
            sim.queue_attack(ai.clone(), ap, 0, 0, vec![particle_cb(*c)]);
        },
        35,
    );
    recast(sim, c, WHITE_KEY, BLACK_KEY);
    use Action::*;
    let f = table(83, &[(Attack, 62), (Skill, 53), (Burst, 50), (Dash, 46), (Jump, 47), (Swap, 48)]);
    abil_info(f, 46, AnimState::Skill)
}

fn recast_black(sim: &mut Sim, c: usize) -> ActionInfo {
    let lvl = sim.chars[c].talent_skill() as usize;
    for (i, _) in t::SKILL_BLACK.iter().enumerate() {
        // у gcsim все три удара берут множитель последнего: переменная цикла общая (реестр, А18)
        let mult = t::SKILL_BLACK[2][lvl];
        let ai = pyro(c, "Denial of Darkness", tag::ELEMENTAL_ART, icd::TAG_ELEMENTAL_ART, icd::GROUP_DURIN_SKILL, mult);
        sim.queue_char_task(
            c,
            (c, ai),
            |sim, (c, ai)| {
                let ap = sim.combat.box_on_target(PLAYER, Some(pt(0.0, -3.0)), 3.0, 7.0);
                sim.queue_attack(ai.clone(), ap, 0, 0, vec![particle_cb(*c)]);
            },
            BLACK_HITMARK[i],
        );
    }
    recast(sim, c, BLACK_KEY, WHITE_KEY);
    use Action::*;
    let f = table(67, &[(Attack, 64), (Skill, 48), (Burst, 45), (Dash, 42), (Jump, 41), (Swap, 43)]);
    abil_info(f, 41, AnimState::Skill)
}

/// a4: десять тиков дракона после взрыва сильнее — от атаки.
fn a4_dmg(sim: &mut Sim, c: usize) -> Num {
    if sim.chars[c].ascension < 4 || sim.kit_state_ref::<State>(c).a4_stacks <= 0 {
        return num(1.0);
    }
    if !sim.status_active(c, BURST_WHITE_KEY) && !sim.status_active(c, BURST_BLACK_KEY) {
        return num(1.0);
    }
    st_of(sim, c).a4_stacks -= 1;
    1.0 + (sim.char_total_atk(c) / 100.0 * 0.03).min(0.75)
}

/// C1: how many stacks of Cycle of Enlightenment a hit takes. C4: with a chance of 30 % none.
fn c1_cost(sim: &mut Sim, c: usize, n: i32) -> i32 {
    if sim.chars[c].cons >= 4 && sim.roll("durin-c4", 0.3) { 0 } else { n }
}

/// C1: stacks add a part of Durin's ATK to the hits of the active character (white form) or of his own burst (black form).
fn c1_init(sim: &mut Sim, c: usize) {
    sim.subscribe(Ev::EnemyHit, "durin-c1-white-hook", c, |sim, a, &c| {
        let Args::Hit { atk, .. } = a else { return };
        let who = atk.info.actor;
        let ok = matches!(atk.info.attack_tag, tag::NORMAL | tag::EXTRA | tag::PLUNGE | tag::ELEMENTAL_ART | tag::ELEMENTAL_ART_HOLD | tag::ELEMENTAL_BURST);
        if !ok || who == c || who != sim.player.active || st_of(sim, c).c1_stacks[who] <= 0 || !sim.status_active(c, BURST_WHITE_KEY) {
            return;
        }
        let n = c1_cost(sim, c, 1);
        st_of(sim, c).c1_stacks[who] -= n;
        atk.info.flat_dmg += 0.6 * sim.char_total_atk(c);
    });
    sim.subscribe(Ev::EnemyHit, "durin-c1-black-hook", c, |sim, a, &c| {
        let Args::Hit { atk, .. } = a else { return };
        if atk.info.attack_tag != tag::ELEMENTAL_BURST || atk.info.actor != c || st_of(sim, c).c1_stacks[c] <= 0 || !sim.status_active(c, BURST_BLACK_KEY) {
            return;
        }
        let n = c1_cost(sim, c, 2);
        st_of(sim, c).c1_stacks[c] -= n;
        atk.info.flat_dmg += 1.5 * sim.char_total_atk(c);
    });
}

/// C2: a reaction with Pyro gives the party DMG of both its elements.
fn c2_buff(sim: &mut Sim, c: usize, other: Element) {
    if !sim.status_active(c, BURST_WHITE_KEY) && !sim.status_active(c, BURST_BLACK_KEY) {
        return;
    }
    for e in [other, Element::Pyro] {
        let stat = e.dmg_stat().unwrap();
        for i in 0..sim.chars.len() {
            sim.add_mod(i, Mod::stat_const(&format!("durin-c2-{}", e.name()), 6 * 60, Some(stat), one_stat(stat, 0.5)).hitlag());
        }
    }
}

fn c2_init(sim: &mut Sim, c: usize) {
    for (ev, other) in [
        (Ev::Overload, Element::Electro),
        (Ev::SwirlPyro, Element::Anemo),
        (Ev::CrystallizePyro, Element::Geo),
        (Ev::Burning, Element::Dendro),
        (Ev::Vaporize, Element::Hydro),
        (Ev::Melt, Element::Cryo),
    ] {
        sim.subscribe(ev, "durin-c2-hook", (c, other), |sim, a, &(c, other)| {
            if matches!(a, Args::Hit { target: TargetRef::Enemy(_), .. }) {
                c2_buff(sim, c, other);
            }
        });
    }
    sim.subscribe(Ev::EnemyDamage, "durin-c2-hook-on-dmg", c, |sim, a, &c| {
        if on_burning(sim, a).is_some() {
            c2_buff(sim, c, Element::Dendro);
        }
    });
}

/// Pyro or Dendro DMG to a burning enemy: the enemy.
fn on_burning(sim: &Sim, a: &Args) -> Option<usize> {
    let Args::Damage { target: TargetRef::Enemy(e), atk, .. } = a else { return None };
    (matches!(atk.info.element, Element::Pyro | Element::Dendro) && sim.burning(*e)).then_some(*e)
}

/// C6: the burst ignores a part of the enemy's DEF.
fn c6_ignore(sim: &Sim, c: usize, white: bool) -> f64 {
    match (sim.chars[c].cons >= 6, white) {
        (false, _) => 0.0,
        (true, true) => 0.3,
        (true, false) => 0.7,
    }
}

/// C6: the white form lowers the enemy's DEF.
fn c6_cbs(sim: &Sim, c: usize, white: bool) -> Vec<Option<CbFn>> {
    if sim.chars[c].cons < 6 || !white {
        return vec![];
    }
    vec![cb((), |sim, a, _| {
        if let TargetRef::Enemy(e) = a.target {
            sim.enemy_add_def_mod(e, "durin-c6", 6 * 60, true, -0.3);
        }
    })]
}

fn dragon_tick(sim: &mut Sim, c: usize, src: i32, white: bool, travel: i32) {
    if sim.kit_state_ref::<State>(c).burst_src != src {
        return;
    }
    let lvl = sim.chars[c].talent_burst() as usize;
    let k = a4_dmg(sim, c);
    let (mut ai, r) = if white {
        let m = t::BURST_WHITE_DOT[lvl] * k;
        (pyro(c, "Dragon of White Flame", tag::ELEMENTAL_BURST, icd::TAG_DURIN_BURST_WHITE, icd::GROUP_DURIN_BURST_WHITE, m), 3.5)
    } else {
        let m = t::BURST_BLACK_DOT[lvl] * k;
        (pyro(c, "Dragon of Dark Decay", tag::ELEMENTAL_BURST, icd::TAG_DURIN_BURST_BLACK, icd::GROUP_DURIN_BURST_BLACK, m), 1.5)
    };
    let ap = sim.combat.circle_on_target(sim.primary(), None, r);
    ai.ignore_def_percent = c6_ignore(sim, c, white);
    let cbs = c6_cbs(sim, c, white);
    sim.queue_attack(ai, ap, 0, if white { 0 } else { travel }, cbs);
}

/// A1 of the white form: a reaction with Pyro lowers the enemy's resistance to both its elements.
fn a1_init(sim: &mut Sim, c: usize) {
    for (ev, other) in [
        (Ev::Overload, Element::Electro),
        (Ev::SwirlPyro, Element::Anemo),
        (Ev::CrystallizePyro, Element::Geo),
        (Ev::Burning, Element::Dendro),
    ] {
        sim.subscribe(ev, "durin-a1-hook", (c, other), |sim, a, &(c, other)| {
            let Args::Hit { target: TargetRef::Enemy(e), .. } = a else { return };
            a1_shred(sim, c, *e, other);
        });
    }
    sim.subscribe(Ev::EnemyDamage, "durin-a1-hook-on-dmg", c, |sim, a, &c| {
        if let Some(e) = on_burning(sim, a) {
            a1_shred(sim, c, e, Element::Dendro);
        }
    });
}

fn a1_shred(sim: &mut Sim, c: usize, e: usize, other: Element) {
    if !sim.status_active(c, BURST_WHITE_KEY) {
        return;
    }
    let v = -0.20 * hex_bonus(sim, c);
    for ele in [other, Element::Pyro] {
        sim.enemy_add_resist_mod(e, &format!("durin-a1-{}", ele.name()), 6 * 60, true, ele, v);
    }
}

impl Kit for Durin {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension >= 1 {
            a1_init(sim, c);
        }
        let cons = sim.chars[c].cons;
        if cons >= 1 {
            c1_init(sim, c);
        }
        if cons >= 2 {
            c2_init(sim, c);
        }
        if cons >= 4 {
            sim.add_mod(c, Mod::attack("durin-c4", -1, (), |_, ae, _, _| (ae.info.attack_tag == tag::ELEMENTAL_BURST).then(|| one_stat(st::DMGP, 0.4))).hitlag());
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if sim.status_active(c, WINDOW_KEY) {
            return Ok(recast_black(sim, c));
        }
        let n = sim.chars[c].normal_counter as usize;
        let lvl = sim.chars[c].talent_attack() as usize;
        for (i, &hit) in ATTACK_HITMARKS[n].iter().enumerate() {
            let ai = AttackInfo {
                strike_type: StrikeType::Slash,
                element: Element::Physical,
                hitlag_factor: 0.01,
                hitlag_halt_frames: ATTACK_HALT[n][i] * 60.0,
                ..pyro(c, &format!("Normal {n}"), tag::NORMAL, icd::TAG_NORMAL_ATTACK, icd::GROUP_DEFAULT, t::ATTACK[n][i][lvl])
            };
            let ap = match n {
                0 => sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.3)), 2.15),
                1 => sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.6)), 2.15),
                2 => sim.combat.circle_on_target(PLAYER, Some(pt(-0.2, 0.4)), 2.4),
                _ => sim.combat.box_on_target(PLAYER, Some(pt(-0.2, -0.6)), 3.3, 4.8),
            };
            sim.queue_char_task(c, (ai, ap), |sim, (ai, ap)| sim.queue_attack(ai.clone(), ap.clone(), 0, 0, vec![]), hit);
        }
        let f = attack_frames();
        let info = attack_info(sim, c, &f, f[n][Action::Invalid as usize], *ATTACK_HITMARKS[n].last().unwrap());
        sim.chars[c].advance_normal_index();
        Ok(info)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mult = t::CHARGE[sim.chars[c].talent_attack() as usize];
        let ai = AttackInfo {
            strike_type: StrikeType::Slash,
            element: Element::Physical,
            ..pyro(c, "Charge", tag::NORMAL, icd::TAG_NORMAL_ATTACK, icd::GROUP_DEFAULT, mult)
        };
        let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.8)), 2.5);
        sim.queue_attack(ai, ap, CHARGE_HITMARK, CHARGE_HITMARK, vec![]);
        use Action::*;
        let f = table(58, &[(Attack, 53), (Skill, 52), (Burst, 52), (Dash, CHARGE_HITMARK), (Jump, CHARGE_HITMARK), (Swap, 51)]);
        Ok(abil_info(f, CHARGE_HITMARK, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if sim.status_active(c, WINDOW_KEY) {
            return Ok(recast_white(sim, c));
        }
        sim.add_status(c, WINDOW_KEY, 6 * 60, true);
        sim.set_cd(c, Action::Skill, 12 * 60);
        use Action::*;
        let f = table(49, &[(Attack, 16), (Skill, 15), (Burst, 4), (Dash, 14), (Jump, 14), (Swap, 13)]);
        Ok(abil_info(f, 4, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let white = !sim.status_active(c, BLACK_KEY);
        let travel = p.get("travel").copied().unwrap_or(9) as i32;
        let lvl = sim.chars[c].talent_burst() as usize;
        let (abil, mults) = if white { ("As the Light Shifts", t::BURST_WHITE_INITIAL) } else { ("As the Stars Smolder", t::BURST_BLACK_INITIAL) };
        let ap = sim.combat.circle_on_target(sim.primary(), None, 6.5);
        for (i, m) in mults.iter().enumerate() {
            let mut ai = pyro(c, abil, tag::ELEMENTAL_BURST, icd::TAG_DURIN_BURST_TORNADO, icd::GROUP_DEFAULT, m[lvl]);
            ai.ignore_def_percent = c6_ignore(sim, c, white);
            let cbs = c6_cbs(sim, c, white);
            sim.queue_attack(ai, ap.clone(), BURST_HITMARK[i], BURST_HITMARK[i], cbs);
        }
        let src = sim.f;
        st_of(sim, c).burst_src = src;
        sim.delete_mod(c, if white { BURST_BLACK_KEY } else { BURST_WHITE_KEY });
        let (n, first, every) = if white { (20, 154.0 + 60.0 - 58.8, 58.8) } else { (16, 154.0 + 95.0 - 73.6, 73.6) };
        for i in 0..n {
            let delay = (first + every * i as f64).ceil() as i32;
            sim.add_task((c, crate::sim::data::At(src), white, travel), |sim, &(c, src, white, travel)| dragon_tick(sim, c, src.0, white, travel), delay);
        }
        sim.queue_char_task(
            c,
            (c, white),
            |sim, &(c, white)| {
                if sim.chars[c].ascension >= 1 {
                    if white {
                        sim.delete_mod(c, A1_BLACK_KEY);
                    } else {
                        let m = Mod::react(A1_BLACK_KEY, BURST_DUR, c, |sim, ai, &c| if ai.amped { num(0.40 * hex_bonus(sim, c)) } else { num(0.0) });
                        sim.add_mod(c, m.hitlag());
                    }
                }
                if sim.chars[c].ascension >= 4 {
                    st_of(sim, c).a4_stacks = 10;
                }
                if sim.chars[c].cons >= 1 {
                    // white: everyone but Durin has the stacks, black: only he
                    st_of(sim, c).c1_stacks = std::array::from_fn(|i| if (i == c) != white { 20 } else { 0 });
                }
                sim.add_status(c, if white { BURST_WHITE_KEY } else { BURST_BLACK_KEY }, BURST_DUR, false);
            },
            BURST_HITMARK[0],
        );
        sim.set_cd(c, Action::Burst, 18 * 60);
        sim.consume_energy(c, 10);
        use Action::*;
        let f = table(104, &[(Attack, 103), (Skill, 103), (Dash, 102), (Walk, 102), (Swap, 102)]);
        Ok(abil_info(f, 102, AnimState::Burst))
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if a == Action::Skill && sim.status_active(c, WINDOW_KEY) {
            return (true, Failure::None);
        }
        sim.default_action_ready(c, a, p)
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<crate::sim::character::Value> {
        if fields.first().is_some_and(|f| f == "a4-stacks") {
            return Err("durin a4-stacks condition is not implemented yet".into());
        }
        Err(format!("invalid character condition: .{}.{}", sim.chars[c].key, fields.join(".")))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 11 } else { 0 }
    }
}
