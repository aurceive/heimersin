//! Furina (hydro, sword): the salon strikes for the HP it takes from the party, the singer heals instead; under
//! the burst every change of HP is Fanfare, and Fanfare raises the damage of everyone and the healing they get.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, abil_info_offset, attack_info, falls, hit, melee_hit, normal_cancel, one_stat, pt, set, table};
use crate::num::{Num, Real, lit, round};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{CbFn, Pos, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::geom;
use crate::sim::mods::{Kind, Mod, amount_fn};
use crate::sim::tables::{furina as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Furina;

#[derive(Clone)]
struct State {
    /// Pneuma: the singer instead of the salon.
    pneuma: bool,
    fanfare: Num,
    /// The status that delays Fanfare goes on in the next frame.
    debounce_queued: bool,
    /// Bonus to the salon's damage and how much sooner the singer heals (A4).
    a4: Num,
    a4_haste: Num,
    c6_count: i64,
    a1_src: i32,
    summon_src: i32,
    c6_heal_src: i32,
}

crate::canon_struct!(State { pneuma, fanfare, debounce_queued, a4, a4_haste, c6_count } time { a1_src, summon_src, c6_heal_src });

const SKILL_KEY: &str = "furina-skill";
const SKILL_DUR: i32 = 1736;
const PARTICLE_ICD_KEY: &str = "furina-skill-particle-icd";
const BURST_KEY: &str = "furina-burst";
const DEBOUNCE_KEY: &str = "furina-fanfare-debounce";
const A1_KEY: &str = "furina-a1";
const C4_ICD_KEY: &str = "furina-c4-icd";
const C6_KEY: &str = "center-of-attention";
const C6_ICD_KEY: &str = "furina-c6-icd";
const C6_HEAL_KEY: &str = "furina-c6-ousia-heal";

struct Member {
    name: &'static str,
    mult: &'static [f64],
    icd_tag: u16,
    icd_group: u16,
    /// Mean frames from the summoning to the first strike and between strikes.
    first: f64,
    every: f64,
    /// Share of HP a strike takes from every character above half.
    price: f64,
    travel: i32,
    radius: f64,
}

const SALON: [Member; 3] = [
    Member {
        name: "Salon Member: Surintendante Chevalmarin",
        mult: t::SKILL_CHEVALMARIN,
        icd_tag: icd::TAG_FURINA_CHEVALMARIN,
        icd_group: icd::GROUP_FURINA_SALON_SOLITAIRE,
        first: 72.3333,
        every: 97.5858,
        price: 0.016,
        travel: 20,
        radius: 0.5,
    },
    Member {
        name: "Salon Member: Gentilhomme Usher",
        mult: t::SKILL_USHER,
        icd_tag: icd::TAG_FURINA_USHER,
        icd_group: icd::GROUP_FURINA_SALON_SOLITAIRE,
        first: 74.5,
        every: 202.138,
        price: 0.024,
        travel: 40,
        radius: 2.5,
    },
    Member {
        name: "Salon Member: Mademoiselle Crabaletta",
        mult: t::SKILL_CRABALETTA,
        icd_tag: icd::TAG_NONE,
        icd_group: icd::GROUP_DEFAULT,
        first: 71.5926,
        every: 313.859,
        price: 0.036,
        travel: 41,
        radius: 3.5,
    },
];

/// How far a strike is from its mean frame. gcsim draws it from a skewed normal distribution, (1.0403 z + 4.073)
/// to the power 1/0.728, minus 7; these are the middles of its eight equal parts.
const JITTER: [f64; 8] = [-3.5236, -2.1637, -1.2688, -0.4937, 0.266, 1.0905, 2.1125, 3.8401];

const ATTACK_HITMARKS: [i32; 4] = [15, 12, 21, 27];
const ATTACK_HALT: [f64; 4] = [0.01, 0.01, 0.02, 0.02];

fn attack_frames() -> [Frames; 4] {
    let f = |hit, all, attack| set(normal_cancel(hit, all), Action::Attack, attack);
    [f(15, 34, 31), f(12, 28, 23), set(f(21, 48, 36), Action::Charge, 45), f(27, 58, 53)]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 4;
    ch.skill_con = 5;
    ch.burst_con = 3;
    ch.body = super::body("furina");
    ch.state = Box::new(State {
        pneuma: false,
        fanfare: lit(0.0),
        debounce_queued: false,
        a4: lit(0.0),
        a4_haste: lit(0.0),
        c6_count: 0,
        a1_src: -1,
        summon_src: -1,
        c6_heal_src: -1,
    });
    Ok(())
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

// --- passives ---

/// Healing by others above the max HP: the party heals little by little.
fn a1_tick(sim: &mut Sim, c: usize, src: i32) {
    if !sim.status_active(c, A1_KEY) || state(sim, c).a1_src != src {
        return;
    }
    sim.heal_all_by_share(c, 0.02);
    sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| a1_tick(sim, c, src), 120);
}

fn a4_tick(sim: &mut Sim, c: usize) {
    let thousands = sim.char_max_hp(c) / 1000.0;
    let s = sim.kit_state::<State>(c);
    s.a4 = (thousands * 0.007).min(0.28);
    s.a4_haste = (thousands * 0.004).min(0.16);
    sim.queue_char_task(c, c, |sim, &c| a4_tick(sim, c), 30);
}

// --- skill ---

fn strike_frame(sim: &mut Sim, m: &Member, n: i32) -> i32 {
    let k = sim.roll_of(JITTER.len());
    let jitter = (JITTER[k.floor() as usize] + JITTER[k.ceil() as usize]) / 2.0;
    (m.first + n as f64 * m.every + jitter).round() as i32
}

fn summoned(sim: &Sim, c: usize, src: i32) -> bool {
    state(sim, c).summon_src == src && sim.status_active(c, SKILL_KEY)
}

fn summon(sim: &mut Sim, c: usize, delay: i32) {
    let come = |sim: &mut Sim, &(c, pneuma): &(usize, bool)| {
        let src = sim.f;
        sim.kit_state::<State>(c).summon_src = src;
        if pneuma {
            sim.add_task((c, At(src)), |sim, &(c, At(src))| sing(sim, c, src), 63);
            return;
        }
        for (i, m) in SALON.iter().enumerate() {
            let at = strike_frame(sim, m, 0);
            sim.add_task((c, i, At(src), 0), salon_strike, at);
        }
    };
    let pneuma = state(sim, c).pneuma;
    sim.add_task((c, pneuma), come, delay);
}

fn salon_strike(sim: &mut Sim, &(c, i, At(src), n): &(usize, usize, At, i32)) {
    if state(sim, c).pneuma || !summoned(sim, c, src) {
        return;
    }
    let m = &SALON[i];
    let mut payers = 0;
    for h in 0..sim.chars.len() {
        if !sim.hp_above(h, 0.5) {
            continue;
        }
        payers += 1;
        // the character is out of reach during the burst animation, but the strike is as strong
        if sim.player.active != h || sim.current_state() != AnimState::Burst {
            sim.drain(h, m.price);
        }
    }
    let mut ai = hit(c, m.name, tag::ELEMENTAL_ART, Element::Hydro, 0.0);
    (ai.icd_tag, ai.icd_group) = (m.icd_tag, m.icd_group);
    ai.flat_dmg = sim.char_max_hp(c) * m.mult[sim.chars[c].talent_skill() as usize] * (1.0 + 0.1 * payers as f64);
    let ap = sim.combat.circle_on_target(sim.primary(), None, m.radius);
    let land = |sim: &mut Sim, (c, At(src), ai, ap): &(usize, At, crate::sim::combat::AttackInfo, crate::sim::combat::AttackPattern)| {
        if summoned(sim, *c, *src) {
            let c4 = if sim.chars[*c].cons >= 4 { enemy_cb(*c, c4_energy) } else { None };
            sim.queue_attack(ai.clone(), ap.clone(), 0, 0, vec![enemy_cb(*c, particle), c4]);
        }
    };
    sim.add_task((c, At(src), ai, ap), land, m.travel);
    let next = strike_frame(sim, m, n + 1) - (sim.f - src);
    sim.add_task((c, i, At(src), n + 1), salon_strike, next);
}

fn enemy_cb(c: usize, f: fn(&mut Sim, usize)) -> Option<CbFn> {
    cb((c, Call(f)), |sim, a, &(c, Call(f))| {
        if a.target.kind() == TargetKind::Enemy {
            f(sim, c);
        }
    })
}

#[derive(Clone, Copy)]
struct Call(fn(&mut Sim, usize));

impl crate::sim::data::Canon for Call {
    fn canon(&self, w: &mut crate::sim::data::Words) {
        w.word(self.0 as usize as u64);
    }
}

fn particle(sim: &mut Sim, c: usize) {
    if !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 150, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("furina", 1.0, Element::Hydro, d);
    }
}

fn c4_energy(sim: &mut Sim, c: usize) {
    if !sim.status_active(c, C4_ICD_KEY) {
        sim.add_status(c, C4_ICD_KEY, 300, true);
        sim.add_energy(c, "furina-c4", 4.0);
    }
}

fn sing(sim: &mut Sim, c: usize, src: i32) {
    if !state(sim, c).pneuma || !summoned(sim, c, src) {
        return;
    }
    let lvl = sim.chars[c].talent_skill() as usize;
    let hp = sim.char_max_hp(c) * t::SKILL_SINGER_HEAL_SCALE[lvl] + t::SKILL_SINGER_HEAL_FLAT[lvl];
    sim.heal(c, sim.player.active, hp);
    let wait = round(120.0 * (1.0 - state(sim, c).a4_haste)) as i32;
    sim.add_task((c, At(src)), |sim, &(c, At(src))| sing(sim, c, src), wait);
    if sim.chars[c].cons >= 4 {
        c4_energy(sim, c);
    }
}

// --- Fanfare ---

fn max_fanfare(sim: &Sim, c: usize) -> f64 {
    if sim.chars[c].cons >= 1 { 400.0 } else { 300.0 }
}

/// Fanfare that counts for the bonuses; none outside the burst.
fn fanfare(sim: &Sim, c: usize) -> Num {
    if sim.status_active(c, BURST_KEY) { state(sim, c).fanfare.min(max_fanfare(sim, c)) } else { lit(0.0) }
}

/// A change of a character's HP by a share. Changes come in waves: those within half a second wait for its end.
fn hp_changed(sim: &mut Sim, c: usize, share: Num) {
    if !sim.status_active(c, BURST_KEY) {
        return;
    }
    let delay = if sim.status_active(c, DEBOUNCE_KEY) {
        sim.mod_duration(c, DEBOUNCE_KEY)
    } else {
        if !std::mem::replace(&mut sim.kit_state::<State>(c).debounce_queued, true) {
            let start = |sim: &mut Sim, &c: &usize| {
                sim.add_status(c, DEBOUNCE_KEY, 35, false);
                sim.kit_state::<State>(c).debounce_queued = false;
            };
            sim.add_task(c, start, 1);
        }
        6
    };
    let gain = |sim: &mut Sim, &(c, share): &(usize, Num)| {
        let (k, max) = if sim.chars[c].cons >= 2 { (3.5, 800.0) } else { (1.0, max_fanfare(sim, c)) };
        let s = sim.kit_state::<State>(c);
        s.fanfare = (s.fanfare + share * 100.0 * k).min(max);
    };
    sim.add_task((c, share), gain, delay);
}

// --- C6 ---

fn c6_on(sim: &Sim, c: usize) -> bool {
    sim.chars[c].cons >= 6 && sim.status_active(c, C6_KEY)
}

/// A normal or charged hit under C6: hydro with a part of her max HP.
fn c6_hit(sim: &Sim, c: usize, ai: &mut crate::sim::combat::AttackInfo) -> Option<CbFn> {
    if !c6_on(sim, c) {
        return None;
    }
    ai.element = Element::Hydro;
    ai.ignore_infusion = true;
    ai.flat_dmg = sim.char_max_hp(c) * if state(sim, c).pneuma { 0.18 + 0.25 } else { 0.18 };
    enemy_cb(c, c6_landed)
}

fn c6_landed(sim: &mut Sim, c: usize) {
    if sim.status_active(c, C6_ICD_KEY) {
        return;
    }
    sim.add_status(c, C6_ICD_KEY, 6, true);
    let party = 0..sim.chars.len();
    if state(sim, c).pneuma {
        for i in party {
            let price = sim.hp_ratio(i) * 0.01;
            sim.drain(i, price);
        }
    } else if sim.status_active(c, C6_HEAL_KEY) {
        for i in party {
            sim.extend_status(i, C6_HEAL_KEY, 174);
        }
    } else {
        let src = sim.f;
        sim.kit_state::<State>(c).c6_heal_src = src;
        for i in party {
            sim.queue_char_task(i, (c, i, At(src)), c6_heal, 60);
            sim.add_status(i, C6_HEAL_KEY, 174, true);
        }
    }
    let s = sim.kit_state::<State>(c);
    s.c6_count += 1;
    if s.c6_count == 6 {
        sim.delete_mod(c, C6_KEY);
    }
}

fn c6_heal(sim: &mut Sim, &(c, i, At(src)): &(usize, usize, At)) {
    if state(sim, c).c6_heal_src != src || !sim.status_active(c, C6_HEAL_KEY) {
        return;
    }
    let hp = sim.char_max_hp(c) * 0.04;
    sim.heal(c, i, hp);
    sim.queue_char_task(i, (c, i, At(src)), c6_heal, 60);
}

/// The blade of light or the thorn after a normal hit, once in six seconds for each.
fn arkhe_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, _, &c| {
        let pneuma = state(sim, c).pneuma;
        let (key, name) = if pneuma { ("surging-blade-icd", "Surging Blade") } else { ("spiritbreath-thorn-icd", "Spiritbreath Thorn") };
        if sim.status_active(c, key) {
            return;
        }
        sim.add_status(c, key, 360, true);
        let p = &sim.combat.player;
        let at = geom::offset_point(p.pos(), pt(0.0, -0.3), p.direction);
        let abil = format!("{name} (furina)");
        sim.queue_char_task(
            c,
            (c, abil, at.x, at.y),
            |sim, (c, abil, x, y)| {
                let c = *c;
                let mut ai = hit(c, abil.clone(), tag::NORMAL, Element::Hydro, t::ARKHE[sim.chars[c].talent_attack() as usize]);
                ai.strike_type = StrikeType::Slash;
                ai.durability = 0.0;
                ai.ignore_infusion = true;
                if c6_on(sim, c) {
                    ai.flat_dmg = sim.char_max_hp(c) * 0.18;
                }
                let ap = sim.combat.box_on_target(Pos::Point(pt(*x, *y)), None, 1.2, 4.5);
                sim.queue_attack(ai, ap, 0, 0, vec![]);
            },
            30,
        );
    })
}

impl Kit for Furina {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension >= 1 {
            sim.subscribe(Ev::Heal, A1_KEY, c, |sim, a, &c| {
                let Args::Heal { by, to, all, healed, gained } = *a else { return };
                if by == c || !(all || to == sim.player.active) || healed <= gained + crate::sim::health::ROUNDING {
                    return;
                }
                if !sim.status_active(c, A1_KEY) {
                    let src = sim.f;
                    sim.kit_state::<State>(c).a1_src = src;
                    sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| a1_tick(sim, c, src), 120);
                }
                sim.add_status(c, A1_KEY, 240, true);
            });
        }
        if sim.chars[c].ascension >= 4 {
            let m = Mod::attack("furina-a4", -1, c, |sim, atk, _, &c| {
                (atk.info.attack_tag == tag::ELEMENTAL_ART && atk.info.abil.contains("Salon Member")).then(|| one_stat(st::DMGP, state(sim, c).a4))
            });
            sim.add_mod(c, m);
            a4_tick(sim, c);
        }
        sim.subscribe(Ev::PlayerHpDrain, "furina-fanfare-on-hp-drain", c, |sim, a, &c| {
            let Args::Drain { share, .. } = a else { return };
            if **share > 0.0 {
                hp_changed(sim, c, **share);
            }
        });
        sim.subscribe(Ev::Heal, "furina-fanfare-on-heal", c, |sim, a, &c| {
            let Args::Heal { gained, .. } = *a else { return };
            if gained > crate::sim::health::ROUNDING {
                hp_changed(sim, c, gained);
            }
        });
        let lvl = sim.chars[c].talent_burst() as usize;
        for i in 0..sim.chars.len() {
            let m = Mod::attack("furina-burst-damage-buff", -1, (c, t::BURST_FANFARE_D_M_G_RATIO[lvl]), |sim, _, _, &(c, k)| {
                sim.status_active(c, BURST_KEY).then(|| one_stat(st::DMGP, fanfare(sim, c) * k))
            });
            sim.add_mod(i, m);
            let amount = amount_fn((c, t::BURST_FANFARE_H_B_RATIO[lvl]), |sim, &(c, k)| fanfare(sim, c) * k);
            sim.add_mod(i, Mod::new("furina-burst-heal-buff", -1, Kind::HealBonus(amount)));
        }
        if sim.chars[c].cons >= 2 {
            let m = Mod::stat("furina-c2-hp", -1, Some(st::HPP), c, |sim, &c| {
                let extra = |sim| (state(sim, c).fanfare - max_fanfare(sim, c)).max(0.0);
                sim.status_active(c, BURST_KEY).then(|| one_stat(st::HPP, extra(sim) * 0.0035))
            });
            sim.add_stat_mod(c, m);
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let strike = if n == 0 { StrikeType::Spear } else { StrikeType::Slash };
        let ai = melee_hit(c, n, strike, t::ATTACK[n][sim.chars[c].talent_attack() as usize], ATTACK_HALT[n]);
        let land = |sim: &mut Sim, (c, n, ai): &(usize, usize, crate::sim::combat::AttackInfo)| {
            let mut ai = ai.clone();
            let c6 = c6_hit(sim, *c, &mut ai);
            let wide = c6.is_some();
            let pick = |usual: f64, big: f64| if wide { big } else { usual };
            let at = |y| Some(pt(0.0, y));
            let ap = match n {
                0 => sim.combat.box_on_target(PLAYER, at(-0.1), 1.5, pick(2.8, 3.0)),
                1 => sim.combat.circle_on_target(PLAYER, at(0.1), pick(1.7, 2.3)),
                2 => sim.combat.circle_on_target(PLAYER, at(pick(0.5, 0.8)), pick(1.9, 2.2)),
                _ => sim.combat.box_on_target(PLAYER, at(-2.5), pick(5.0, 6.0), pick(6.0, 7.0)),
            };
            sim.queue_attack(ai, ap, 0, 0, vec![arkhe_cb(*c), c6]);
        };
        let hitmark = ATTACK_HITMARKS[n];
        sim.queue_char_task(c, (c, n, ai), land, hitmark);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], hitmark);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        const HITMARK: i32 = 33;
        let windup = if sim.current_state() == AnimState::NormalAttack { 11 } else { 0 };
        let name = if state(sim, c).pneuma { "Charge Pneuma" } else { "Charge Ousia" };
        let mut ai = hit(c, name, tag::EXTRA, Element::Physical, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_EXTRA_ATTACK;
        ai.strike_type = StrikeType::Slash;
        ai.hitlag_halt_frames = 1.2;
        let ap = sim.combat.circle_on_target(PLAYER, None, 2.6);
        let land = |sim: &mut Sim, (c, ai, ap): &(usize, crate::sim::combat::AttackInfo, crate::sim::combat::AttackPattern)| {
            let mut ai = ai.clone();
            let c6 = c6_hit(sim, *c, &mut ai);
            sim.queue_attack(ai, ap.clone(), 0, 0, vec![c6]);
        };
        sim.queue_char_task(c, (c, ai, ap), land, HITMARK - windup);
        // the other arkhe; whoever is on the field changes with it
        let turn = |sim: &mut Sim, &(c, to): &(usize, bool)| {
            sim.kit_state::<State>(c).pneuma = to;
            if sim.status_active(c, SKILL_KEY) {
                summon(sim, c, 0);
            }
        };
        let to = !state(sim, c).pneuma;
        sim.queue_char_task(c, (c, to), turn, HITMARK - windup + 1);
        use Action::*;
        let f = table(253, &[(Attack, 37), (Skill, 47), (Burst, HITMARK), (Dash, HITMARK), (Jump, HITMARK), (Swap, HITMARK)]);
        Ok(abil_info_offset(f, HITMARK, -windup, AnimState::ChargeAttack))
    }

    /// The hit on the way down gets hydro from C6 too, but nothing more.
    fn fall(&self, sim: &mut Sim, c: usize, p: &Params, high: bool) -> KResult<ActionInfo> {
        falls::with(sim, c, p, high, |sim, ai| {
            let landed = c6_hit(sim, c, ai);
            if ai.durability == 0.0 && landed.is_some() {
                ai.flat_dmg = sim.char_max_hp(c) * 0.18;
                return None;
            }
            landed
        })
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if sim.chars[c].cons >= 6 {
            sim.kit_state::<State>(c).c6_count = 0;
            sim.add_status(c, C6_KEY, 600, true);
        }
        use Action::*;
        if state(sim, c).pneuma {
            sim.add_status(c, SKILL_KEY, SKILL_DUR + 10, false);
            summon(sim, c, 10);
            sim.set_cd_with_delay(c, Skill, 1200, 10);
            let f = table(57, &[(Attack, 56), (Charge, 56), (Dash, 15), (Jump, 18), (Walk, 41), (Swap, 56)]);
            return Ok(abil_info(f, 15, AnimState::Skill));
        }
        const HITMARK: i32 = 18;
        let mut ai = hit(c, "Salon Solitaire: Ousia Bubble", tag::ELEMENTAL_ART, Element::Hydro, 0.0);
        ai.flat_dmg = sim.char_max_hp(c) * t::SKILL_OUSIA_BUBBLE[sim.chars[c].talent_skill() as usize];
        let ap = sim.combat.circle_on_target(PLAYER, None, 5.0);
        sim.queue_attack(ai, ap, HITMARK, HITMARK, vec![]);
        sim.add_status(c, SKILL_KEY, SKILL_DUR + HITMARK, false);
        summon(sim, c, HITMARK);
        sim.set_cd_with_delay(c, Skill, 1200, 0);
        let f = table(54, &[(Attack, 53), (Charge, 53), (Dash, 18), (Jump, 18), (Walk, 42), (Swap, 53)]);
        Ok(abil_info(f, 18, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Let the People Rejoice", tag::ELEMENTAL_BURST, Element::Hydro, 0.0);
        ai.flat_dmg = sim.char_max_hp(c) * t::BURST_D_M_G[sim.chars[c].talent_burst() as usize];
        sim.kit_state::<State>(c).fanfare = lit(0.0);
        sim.delete_mod(c, BURST_KEY);
        // just before the hit, so that it has the Fanfare of C1
        let start = |sim: &mut Sim, &c: &usize| {
            if sim.chars[c].cons >= 1 {
                sim.kit_state::<State>(c).fanfare = lit(150.0);
            }
            sim.add_status(c, BURST_KEY, 1092, true);
        };
        sim.queue_char_task(c, c, start, 95);
        let ap = sim.combat.circle_on_target(PLAYER, None, 5.0);
        sim.queue_attack(ai, ap, 98, 98, vec![]);
        sim.set_cd(c, Action::Burst, 900);
        sim.consume_energy(c, 7);
        use Action::*;
        let f = table(121, &[(Attack, 113), (Charge, 113), (Skill, 114), (Dash, 115), (Jump, 115), (Swap, 111)]);
        Ok(abil_info(f, 111, AnimState::Burst))
    }

    fn next_queue_item_is_valid(&self, sim: &Sim, c: usize, _k: usize, a: Action, _p: &Params) -> KResult<()> {
        // unlike most sword characters, she can start with a charged attack
        if a == Action::Charge { Ok(()) } else { sim.default_next_queue_item_is_valid(c, a) }
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        let s = state(sim, c);
        match fields[0].as_str() {
            "ousia" => Ok(Value::Bool(!s.pneuma)),
            "fanfare" => Ok(Value::Float(if sim.status_active(c, BURST_KEY) { s.fanfare.pin() } else { 0.0 })),
            "c6-count" => Ok(Value::Int(s.c6_count)),
            _ => Err(format!("invalid character condition: .{}.{}", sim.chars[c].key, fields.join("."))),
        }
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 13 } else { 0 }
    }
}
