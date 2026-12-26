//! Анастасия, «царица» (крио, лук): благословения любви (короткий навык) и чести (долгий),
//! печати на отряде от взрыва, снятие печатей навыком `unseal`, «Триумф», a1 с бонусом
//! крит. урона за печати.

use crate::num::num;
use std::collections::BTreeMap;

use super::{PLAYER, abil, abil_info, attack_info, normal_cancel, pt};
use crate::sim::data::At;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, AttackPattern, CbFn, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::mods::{Kind, Mod, stat_fn};
use crate::sim::react::{POLESTAR_FIELD_BONUS_STACKS_KEY, POLESTAR_FIELD_KEY, STELLAR_CONDUCT_ENABLE_KEY, STELLAR_SWIRL_BONUS_MULT_KEY};
use crate::sim::tables::{anastasya as t, icd};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, StrikeType, TargetKind, st, tag, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Anastasya;

#[derive(Clone, Default)]
struct State {
    skill_src: i32,
    burst_src: i32,
    love_to_seal: bool,
    unseal_points: f64,
    unseal_ready: [bool; 4],
    c6_honor_ready: bool,
}

crate::canon_struct!(State { love_to_seal, unseal_points, unseal_ready, c6_honor_ready } time { skill_src, burst_src });

const STELLAR_TEXT: &str = " (Stellar-Conduct)";
const SWIRL_TEXT: &str = " (Stellar-Swirl)";
const STELLAR_BONUS_KEY: &str = "anastasya-stellar-bonus";
const STELLAR_SWIRL_ENABLE_KEY: &str = "stellar-swirl-enabled";
const SSW_KEY: &str = "stellar-swirl";
const SKILL_TAP_KEY: &str = "anastasya-skill-tap";
const SKILL_HOLD_KEY: &str = "anastasya-skill-hold";
const SKILL_TAP_HITMARK: i32 = 17;
const PARTICLE_ICD_KEY: &str = "anastasya-particle-icd";
const A1_KEY: &str = "anastasya-a1";
const A1_SEALED_KEY: &str = "anastasya-a1-sealed";
const BURST_LOVE_KEY: &str = "anastasya-burst-love";
const BURST_TRIUMPH_KEY: &str = "anastasya-burst-triumph";
const BURST_HONOR_SEAL: i32 = 100;
const BURST_HONOR_KEY: &str = "anastasya-burst-honor";
const NORMAL_HIT_NUM: i64 = 5;

const ATTACK_HITMARKS: [&[i32]; 5] = [&[17], &[25], &[11, 26], &[15, 24, 35], &[17]];
const HONOR_HALT: [f64; 5] = [0.02, 0.03, 0.03, 0.03, 0.03];

fn attack_frames() -> [Frames; 5] {
    [normal_cancel(17, 35), normal_cancel(25, 26), normal_cancel(26, 39), normal_cancel(35, 44), normal_cancel(17, 52)]
}

/// Кадры, которые в gcsim и в живой игре разные.
struct Timing {
    /// Серия в чести: удары, длина до следующей атаки, кадр отмены, через сколько кадров снимаются очки печатей.
    honor: [&'static [i32]; 5],
    honor_next: [i32; 5],
    honor_cancel: [i32; 5],
    honor_points: Option<[i32; 5]>,
    dash: i32,
    hold: i32,
    /// Корона: первый удар после удара навыка, период, задержка звёздного удара и удара взрыва.
    crown: [i32; 4],
    /// Взрывы любви и чести: удар, длина; у чести ещё и смена.
    love: [i32; 2],
    evernight: [i32; 3],
    doom: [&'static [i32]; 3],
    doom_len: [i32; 3],
    /// «Триумф»: удар, длина.
    triumph: [i32; 2],
}

static GCSIM: Timing = Timing {
    honor: [&[8], &[6, 6 + 14], &[14], &[12, 12 + 8, 12 + 8 + 10], &[32, 32, 32]],
    honor_next: [14, 28, 26, 40, 72],
    honor_cancel: [8, 20, 14, 30, 32],
    honor_points: None,
    dash: 14,
    hold: 10,
    crown: [139 - SKILL_TAP_HITMARK, 118, 4, 4],
    love: [105, 109],
    evernight: [116, 108, 106],
    doom: [&[5, 10, 15, 25, 30, 35], &[19], &[74]],
    doom_len: [34, 45, 100],
    triumph: [28, 26],
};

/// Живая игра 7.3: замеры по записям 60 кадров в секунду и логам ударов из журнала stellar-optimizer, н5 сошёлся с логом
/// пользователя (docs/characters/anastasya.md, реестр А23 и А24). Отмена н5 до третьего удара срезает оставшиеся.
static LIVE: Timing = Timing {
    honor: [&[8], &[6, 20], &[15], &[12, 25, 30], &[33, 42, 51]],
    honor_next: [14, 28, 34, 40, 72],
    honor_cancel: [8, 20, 15, 30, 51],
    honor_points: Some([3, 3, 4, 3, 44]),
    dash: 16,
    hold: 45,
    crown: [161 - SKILL_TAP_HITMARK, 120, 6, 18],
    love: [98, 110],
    evernight: [109, 113, 111],
    doom: [&[0, 11, 16, 23, 29, 34], &[24], &[77]],
    doom_len: [40, 45, 100],
    triumph: [0, 15],
};

fn timing(sim: &Sim) -> &'static Timing {
    if sim.flags.anastasya_live { &LIVE } else { &GCSIM }
}

fn honor_frames(t: &Timing) -> [Frames; 5] {
    std::array::from_fn(|n| normal_cancel(t.honor_cancel[n], t.honor_next[n]))
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 50.0;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.normal_hit_num = NORMAL_HIT_NUM;
    ch.body = super::body("anastasya");
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Radiance {
    None,
    Conduct,
    Swirl,
}

fn radiance(sim: &Sim, c: usize) -> Radiance {
    if sim.status_active(c, POLESTAR_FIELD_KEY) {
        Radiance::Conduct
    } else if sim.status_active(c, SSW_KEY) {
        Radiance::Swirl
    } else {
        Radiance::None
    }
}

fn honor(sim: &Sim, c: usize) -> bool {
    sim.status_active(c, SKILL_HOLD_KEY)
}

fn to_stellar_with_default(sim: &Sim, c: usize, ai: &mut AttackInfo, ssc: f64, ssw: f64) {
    ai.ignore_def_percent = 1.0;
    ai.durability = 0.0;
    match radiance(sim, c) {
        Radiance::Conduct | Radiance::None => {
            ai.abil += STELLAR_TEXT;
            ai.attack_tag = tag::DIRECT_STELLAR_CONDUCT;
            ai.mult = num(ssc);
        }
        Radiance::Swirl => {
            ai.abil += SWIRL_TEXT;
            ai.attack_tag = tag::DIRECT_STELLAR_SWIRL;
            ai.mult = num(ssw);
        }
    }
}

fn to_stellar(sim: &Sim, c: usize, ai: &mut AttackInfo, ssc: f64, ssw: f64) {
    let r = radiance(sim, c);
    if r == Radiance::None {
        return;
    }
    if r == Radiance::Conduct {
        ai.abil += STELLAR_TEXT;
        ai.attack_tag = tag::DIRECT_STELLAR_CONDUCT;
        ai.mult = num(ssc);
    } else {
        ai.abil += SWIRL_TEXT;
        ai.attack_tag = tag::DIRECT_STELLAR_SWIRL;
        ai.mult = num(ssw);
    }
    ai.icd_group = icd::GROUP_DEFAULT;
    ai.icd_tag = icd::TAG_NONE;
    ai.durability = 0.0;
    ai.ignore_def_percent = 1.0;
}

fn c2_mult_bonus(sim: &Sim, c: usize) -> f64 {
    if sim.chars[c].cons >= 2 {
        unimplemented!("anastasya c2");
    }
    0.0
}

fn particle_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy {
            return;
        }
        if sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 15 * 60, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("anastasya", 5.0, Element::Cryo, d);
    })
}

fn a1_on_skill(sim: &mut Sim, c: usize) {
    if sim.chars[c].ascension < 1 {
        return;
    }
    for i in 0..sim.chars.len() {
        sim.add_status(i, A1_KEY, 20 * 60, true);
    }
}

fn a1_on_unseal(sim: &mut Sim, c: usize, who: usize) {
    if sim.chars[c].ascension < 1 {
        return;
    }
    sim.add_status(who, A1_SEALED_KEY, 8 * 60, true);
}

fn skill_ticker(sim: &mut Sim, c: usize, src: i32) {
    if st_of(sim, c).skill_src != src || !sim.status_active(c, SKILL_TAP_KEY) {
        return;
    }
    let lvl = sim.chars[c].talent_skill() as usize;
    let mut ai = AttackInfo {
        actor: c,
        abil: "Skill (DoT)".into(),
        attack_tag: tag::ELEMENTAL_ART,
        icd_tag: icd::TAG_ELEMENTAL_ART,
        icd_group: icd::GROUP_ANASTASYA_SKILL,
        strike_type: StrikeType::Default,
        element: Element::Cryo,
        durability: 25.0,
        mult: num(t::SKILL_CROWN[lvl]),
        ..Default::default()
    };
    let ap = sim.combat.circle_on_target(sim.primary(), None, 6.0);
    sim.queue_attack(ai.clone(), ap.clone(), 0, 0, vec![]);
    to_stellar(sim, c, &mut ai, t::SKILL_CROWN_SSC[lvl], t::SKILL_CROWN_S_SW[lvl]);
    let [_, period, stellar, _] = timing(sim).crown;
    sim.queue_attack(ai, ap.clone(), stellar, stellar, vec![]);
    burst_love_on_skill_tick(sim, c, ap);
    sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| skill_ticker(sim, c, src), period);
}

fn burst_love_on_skill_tick(sim: &mut Sim, c: usize, ap: AttackPattern) {
    if !sim.status_active(c, BURST_LOVE_KEY) {
        return;
    }
    let lvl = sim.chars[c].talent_burst() as usize;
    let mut ai = AttackInfo {
        actor: c,
        abil: "Burst (DoT)".into(),
        attack_tag: tag::DIRECT_STELLAR_CONDUCT,
        ignore_def_percent: 1.0,
        element: Element::Cryo,
        mult: num(t::BURST_LOVE_CROWN_SSC[lvl]),
        ..Default::default()
    };
    to_stellar_with_default(sim, c, &mut ai, t::BURST_LOVE_CROWN_SSC[lvl], t::BURST_LOVE_CROWN_S_SW[lvl]);
    let late = timing(sim).crown[3];
    sim.queue_attack(ai, ap, late, late, vec![]);
}

fn unseal_ticker(sim: &mut Sim, c: usize, src: i32) {
    let s = st_of(sim, c);
    if s.burst_src != src || s.unseal_points <= 0.0 {
        return;
    }
    unseal_points(sim, c, 1.0);
    sim.add_task((c, At(src)), |sim, &(c, At(src))| unseal_ticker(sim, c, src), 12);
}

fn unseal_points(sim: &mut Sim, c: usize, amt: f64) {
    let s = st_of(sim, c);
    if s.unseal_points <= 0.0 {
        return;
    }
    s.unseal_points -= amt;
    if s.unseal_points > 0.0 {
        return;
    }
    s.unseal_points = 0.0;
    for i in 0..sim.chars.len() {
        if !sim.chars[i].sealed {
            continue;
        }
        if i == c {
            sim.add_status(c, BURST_TRIUMPH_KEY, 20 * 60, false);
            sim.chars[i].sealed = false;
            a1_on_unseal(sim, c, i);
        } else {
            st_of(sim, c).unseal_ready[i] = true;
        }
    }
}

fn burst_love(sim: &mut Sim, c: usize) -> ActionInfo {
    let [hitmark, len] = timing(sim).love;
    sim.queue_char_task(c, c, |sim, &c| {
            let lvl = sim.chars[c].talent_burst() as usize;
            let ai = AttackInfo {
                actor: c,
                abil: "To the New World".into(),
                attack_tag: tag::ELEMENTAL_BURST,
                icd_tag: icd::TAG_ELEMENTAL_BURST,
                icd_group: icd::GROUP_DEFAULT,
                strike_type: StrikeType::Default,
                element: Element::Cryo,
                durability: 25.0,
                mult: num(t::BURST_LOVE[lvl]),
                ..Default::default()
            };
            let ap = sim.box_on_player(Some(pt(0.0, -5.0)), 14.0, 12.0);
            sim.queue_attack(ai, ap, 0, 0, vec![]);
            sim.add_status(c, BURST_LOVE_KEY, 20 * 60, true);
            sim.extend_status(c, SKILL_TAP_KEY, 20 * 60);
            for ch in sim.chars.iter_mut() {
                ch.sealed = false;
            }
            st_of(sim, c).love_to_seal = true;
        },
        hitmark,
    );
    let f = sim.f;
    st_of(sim, c).burst_src = f;
    sim.consume_energy(c, 7);
    sim.set_cd(c, Action::Burst, 18 * 60);
    let fr = abil(len);
    abil_info(fr, fr[Action::Skill as usize], AnimState::Burst)
}

fn burst_honor(sim: &mut Sim, c: usize) -> ActionInfo {
    let [hitmark, len, swap] = timing(sim).evernight;
    sim.queue_char_task(c, c, |sim, &c| {
            sim.add_status(c, BURST_HONOR_KEY, 14 * 60, true);
            sim.extend_status(c, SKILL_HOLD_KEY, 14 * 60);
            for i in 0..sim.chars.len() {
                if i != c {
                    sim.chars[i].sealed = true;
                }
            }
            st_of(sim, c).unseal_points = 120.0;
            sim.add_task(c, |sim, &c| {
                    let src = st_of(sim, c).burst_src;
                    unseal_ticker(sim, c, src);
                },
                12,
            );
        },
        BURST_HONOR_SEAL,
    );
    sim.queue_char_task(c, c, |sim, &c| {
            let lvl = sim.chars[c].talent_burst() as usize;
            let mut ai = AttackInfo {
                actor: c,
                abil: "The Evernight Yields to Dawn".into(),
                element: Element::Cryo,
                ..Default::default()
            };
            let b = 1.0 + c2_mult_bonus(sim, c);
            to_stellar_with_default(sim, c, &mut ai, t::BURST_HONOR_SSC[lvl] * b, t::BURST_HONOR_S_SW[lvl] * b);
            let ap = sim.box_on_player(Some(pt(0.0, -5.0)), 14.0, 12.0);
            sim.queue_attack(ai, ap, 0, 0, vec![]);
        },
        hitmark,
    );
    let f = sim.f;
    st_of(sim, c).burst_src = f;
    sim.consume_energy(c, 7);
    sim.set_cd(c, Action::Burst, 18 * 60);
    let fr = super::set(abil(len), Action::Swap, swap);
    abil_info(fr, fr[Action::Skill as usize], AnimState::Burst)
}

fn skill_triumph(sim: &mut Sim, c: usize) -> ActionInfo {
    let lvl = sim.chars[c].talent_burst() as usize;
    let mut ai = AttackInfo {
        actor: c,
        abil: "Triumph".into(),
        attack_tag: tag::DIRECT_STELLAR_CONDUCT,
        ignore_def_percent: 1.0,
        element: Element::Cryo,
        mult: num(t::BURST_LOVE_TRIUMPH_SSC[lvl]),
        ..Default::default()
    };
    to_stellar_with_default(sim, c, &mut ai, t::BURST_LOVE_TRIUMPH_SSC[lvl], t::BURST_LOVE_TRIUMPH_S_SW[lvl]);
    let ap = sim.combat.circle_on_target(sim.primary(), None, 5.0);
    let [hitmark, len] = timing(sim).triumph;
    sim.queue_attack(ai, ap, hitmark, hitmark, vec![]);
    sim.delete_mod(c, BURST_TRIUMPH_KEY);
    let fr = abil(len);
    abil_info(fr, fr[Action::Dash as usize], AnimState::Skill)
}

fn skill_doom(sim: &mut Sim, c: usize, unseal: i64) -> KResult<ActionInfo> {
    let n = sim.chars.len();
    if unseal as usize > n {
        return Err(format!("invalid unseal index: {unseal}"));
    }
    let who = unseal as usize - 1;
    if !sim.chars[who].sealed {
        return Err(format!("character {} is not sealed", sim.chars[who].key));
    }
    if !honor(sim, c) {
        return Err("cannot use unsealing skill in love blessing".into());
    }
    let mut counter: i64 = 3;
    for i in 0..n {
        if i != c && sim.chars[i].sealed {
            counter -= 1;
        }
    }
    if counter < 0 {
        return Err(format!("invalid unseal counter: {counter}"));
    }
    let counter = counter as usize;
    let lvl = sim.chars[c].talent_burst() as usize;
    let b = 1.0 + c2_mult_bonus(sim, c);
    let ap = sim.circle_on_player(None, 7.0);
    let hm = timing(sim).doom[counter];
    if counter == 0 {
        let ai = AttackInfo {
            actor: c,
            abil: "Doom 1".into(),
            attack_tag: tag::ELEMENTAL_ART,
            durability: 25.0,
            ignore_def_percent: 1.0,
            element: Element::Cryo,
            mult: num(t::BURST_HONOR_SKILL1[lvl] * b),
            ..Default::default()
        };
        for &d in hm.iter().take(5) {
            sim.queue_attack(ai.clone(), ap.clone(), d, d, vec![]);
        }
    }
    let mut ai = AttackInfo { actor: c, abil: format!("Doom {}", counter + 1), element: Element::Cryo, ..Default::default() };
    let ssc = t::BURST_HONOR_SKILL_SSC[counter][lvl] * b;
    let ssw = t::BURST_HONOR_SKILL_S_SW[counter][lvl] * b;
    to_stellar_with_default(sim, c, &mut ai, ssc, ssw);
    let last = hm[hm.len() - 1];
    sim.queue_attack(ai, ap, last, last, vec![]);
    st_of(sim, c).unseal_ready[who] = false;
    sim.chars[who].sealed = false;
    a1_on_unseal(sim, c, who);
    if sim.chars[c].cons >= 6 {
        st_of(sim, c).c6_honor_ready = false;
    }
    let fr = abil(timing(sim).doom_len[counter]);
    Ok(abil_info(fr, fr[Action::Dash as usize], AnimState::Skill))
}

fn skill_tap(sim: &mut Sim, c: usize) -> ActionInfo {
    let src = sim.f;
    st_of(sim, c).skill_src = src;
    sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| {
            let lvl = sim.chars[c].talent_skill() as usize;
            let ai = AttackInfo {
                actor: c,
                abil: "Skill (Tap)".into(),
                attack_tag: tag::ELEMENTAL_ART,
                icd_tag: icd::TAG_NONE,
                icd_group: icd::GROUP_DEFAULT,
                strike_type: StrikeType::Default,
                element: Element::Cryo,
                durability: 25.0,
                mult: num(t::SKILL_TAP[lvl]),
                ..Default::default()
            };
            let ap = sim.circle_on_player(None, 6.0);
            sim.queue_attack(ai, ap, 0, 0, vec![particle_cb(c)]);
            let first = timing(sim).crown[0];
            sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| skill_ticker(sim, c, src), first);
        },
        SKILL_TAP_HITMARK,
    );
    sim.add_status(c, SKILL_TAP_KEY, 20 * 60, true);
    sim.set_cd_with_delay(c, Action::Skill, 15 * 60, 14);
    a1_on_skill(sim, c);
    if sim.chars[c].cons >= 2 {
        unimplemented!("anastasya c2");
    }
    let fr = abil(35);
    abil_info(fr, fr[Action::Dash as usize], AnimState::Skill)
}

fn skill_hold(sim: &mut Sim, c: usize) -> ActionInfo {
    let src = sim.f;
    st_of(sim, c).skill_src = src;
    sim.queue_char_task(c, c, |sim, &c| {
            a1_on_skill(sim, c);
            sim.add_status(c, SKILL_HOLD_KEY, 15 * 60, true);
            sim.set_cd(c, Action::Skill, 15 * 60);
            if sim.chars[c].cons >= 2 {
                unimplemented!("anastasya c2");
            }
        },
        15,
    );
    sim.queue_char_task(c, c, |sim, &c| {
            let lvl = sim.chars[c].talent_skill() as usize;
            let ai = AttackInfo {
                actor: c,
                abil: "Skill (Hold)".into(),
                attack_tag: tag::ELEMENTAL_ART,
                icd_tag: icd::TAG_NONE,
                icd_group: icd::GROUP_DEFAULT,
                strike_type: StrikeType::Default,
                element: Element::Cryo,
                durability: 25.0,
                mult: num(t::SKILL_HOLD[lvl]),
                ..Default::default()
            };
            let ap = sim.circle_on_player(None, 6.0);
            sim.queue_attack(ai, ap, 0, 0, vec![particle_cb(c)]);
        },
        timing(sim).hold,
    );
    let fr = abil(55);
    abil_info(fr, fr[Action::Dash as usize], AnimState::Skill)
}

fn attack_honor(sim: &mut Sim, c: usize) -> ActionInfo {
    let n = sim.chars[c].normal_counter as usize;
    let lvl = sim.chars[c].talent_skill() as usize;
    let b = 1.0 + c2_mult_bonus(sim, c);
    let mut ai = AttackInfo {
        actor: c,
        abil: format!("Normal {n}"),
        attack_tag: tag::NORMAL,
        icd_tag: icd::TAG_ANASTASYA_HONOR_NA,
        icd_group: icd::GROUP_ANASTASYA_HONOR_NA,
        strike_type: StrikeType::Pierce,
        element: Element::Cryo,
        mult: num(t::SKILL_ATTACK[n][lvl] * b),
        hitlag_factor: 0.01,
        hitlag_halt_frames: HONOR_HALT[n] * 60.0,
        durability: 25.0,
        ..Default::default()
    };
    if n == 4 {
        ai.is_deployable = true;
    }
    let time = timing(sim);
    let hm = time.honor[n];
    for (i, &d) in hm.iter().enumerate() {
        if i == hm.len() - 1 {
            to_stellar(sim, c, &mut ai, t::SKILL_ATTACK_SSC[n][lvl] * b, t::SKILL_ATTACK_S_SW[n][lvl] * b);
        }
        let ap = sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, -0.5)), 5.0, 180.0);
        sim.queue_attack(ai.clone(), ap, d, d, vec![]);
    }
    let pts = match n {
        0 => 10.0,
        1 | 2 => 20.0,
        _ => 30.0,
    };
    match time.honor_points {
        Some(at) => sim.queue_char_task(c, (c, pts), |sim, &(c, pts)| unseal_points(sim, c, pts), at[n]),
        None => unseal_points(sim, c, pts),
    }
    let fr = honor_frames(time);
    let info = attack_info(sim, c, &fr, fr[n][Action::Invalid as usize], hm[hm.len() - 1]);
    sim.chars[c].advance_normal_index();
    info
}

impl Kit for Anastasya {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        // взрыв: бонус звёздных реакций в благословении любви, печати и «Триумф»
        for i in 0..sim.chars.len() {
            sim.add_mod(
                i,
                Mod::react(&format!("{BURST_LOVE_KEY}-buff"), -1, c, |sim, ai, &c| {
                    if !tag::is_stellar(ai.attack_tag) || !sim.status_active(c, BURST_LOVE_KEY) {
                        return num(0.0);
                    }
                    num(t::BURST_LOVE_STELLAR[sim.chars[c].talent_burst() as usize])
                }),
            );
        }
        sim.subscribe(Ev::CharacterSwap, "anastasya-burst-seal", c, |sim, a, &c| {
            let Args::Swap { prev, .. } = a else { return };
            if *prev != c {
                return;
            }
            if sim.flags.honor_ends_on_swap {
                sim.delete_mod(c, SKILL_HOLD_KEY);
            }
            if st_of(sim, c).love_to_seal {
                let s = st_of(sim, c);
                s.love_to_seal = false;
                s.unseal_points = 100.0;
                sim.chars[c].sealed = true;
                sim.add_task(c, |sim, &c| {
                        let src = st_of(sim, c).burst_src;
                        unseal_ticker(sim, c, src);
                    },
                    12,
                );
                return;
            }
            for i in 0..sim.chars.len() {
                if i != c && sim.kit_state_ref::<State>(c).unseal_ready[i] {
                    sim.chars[i].sealed = false;
                }
            }
        });
        sim.subscribe(Ev::CharacterSwap, "anastasya-burst-triumph", c, |sim, a, &c| {
            let Args::Swap { next, .. } = a else { return };
            if *next != c || !sim.status_active(c, BURST_TRIUMPH_KEY) {
                return;
            }
            let _ = sim.exec(Action::Skill, c, &Params::new());
        });
        sim.subscribe(Ev::EnemyHit, "anastasya-burst", c, |sim, a, &c| {
            let Args::Hit { target, atk } = a else { return };
            if target.kind() != TargetKind::Enemy || !tag::is_stellar(atk.info.attack_tag) || !sim.chars[c].sealed {
                return;
            }
            unseal_points(sim, c, 2.0);
        });
        // a1: крит. урон за печати
        if sim.chars[c].ascension >= 1 {
            for i in 0..sim.chars.len() {
                let amount = stat_fn((c, i), |sim, &(c, i)| {
                    if sim.chars[i].sealed || !sim.status_active(c, A1_KEY) || sim.status_active(i, A1_SEALED_KEY) {
                        return None;
                    }
                    let sealed = (0..sim.chars.len())
                        .filter(|&j| sim.chars[j].sealed || sim.status_active(j, A1_SEALED_KEY))
                        .count();
                    let unsealed = sim.chars.len() - sealed;
                    let mut m = zero_stats();
                    m[st::CD] = num(0.12 + 0.12 * sealed as f64 / unsealed as f64);
                    Some(m)
                });
                sim.add_mod(i, Mod::new(&format!("{A1_KEY}-buff"), -1, Kind::Stat { stat: None, extra: false, amount }));
            }
        }
        if sim.chars[c].ascension >= 4 {
            sim.custom.insert(STELLAR_SWIRL_BONUS_MULT_KEY.into(), 0.1);
            sim.custom.insert(POLESTAR_FIELD_BONUS_STACKS_KEY.into(), 1.0);
        }
        // звёздные реакции
        sim.custom.insert(STELLAR_CONDUCT_ENABLE_KEY.into(), 1.0);
        sim.custom.insert(STELLAR_SWIRL_ENABLE_KEY.into(), 1.0);
        sim.subscribe(Ev::EnemyHit, STELLAR_BONUS_KEY, c, |sim, a, &c| {
            let Args::Hit { atk, .. } = a else { return };
            if !tag::is_stellar_direct(atk.info.attack_tag) {
                return;
            }
            let bonus = (sim.char_total_atk(c) / 100.0 * 0.007).min(0.14);
            atk.info.base_dmg_bonus += bonus;
        });
        sim.subscribe(Ev::SpecialReactionAttack, &format!("{STELLAR_BONUS_KEY}-reaction"), c, |sim, a, &c| {
            let Args::Hit { atk, .. } = a else { return };
            if !tag::is_stellar_react(atk.info.attack_tag) {
                return;
            }
            let bonus = (sim.char_total_atk(c) / 100.0 * 0.007).min(0.14);
            atk.info.base_dmg_bonus += bonus;
        });
        if sim.chars[c].cons >= 1 {
            return Err("anastasya c1+ is not implemented yet".into());
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if honor(sim, c) {
            return Ok(attack_honor(sim, c));
        }
        let n = sim.chars[c].normal_counter as usize;
        let travel = p.get("travel").copied().unwrap_or(10) as i32;
        let lvl = sim.chars[c].talent_attack() as usize;
        let ai = AttackInfo {
            actor: c,
            abil: format!("Normal {n}"),
            attack_tag: tag::NORMAL,
            icd_tag: icd::TAG_NORMAL_ATTACK,
            icd_group: icd::GROUP_DEFAULT,
            strike_type: StrikeType::Pierce,
            element: Element::Physical,
            mult: num(t::ATTACK[n][lvl]),
            durability: 25.0,
            ..Default::default()
        };
        let hm = ATTACK_HITMARKS[n];
        for &d in hm {
            let ap = sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -0.5)), 0.1, 1.0);
            sim.queue_attack(ai.clone(), ap, d, d + travel, vec![]);
        }
        let fr = attack_frames();
        let info = attack_info(sim, c, &fr, fr[n][Action::Invalid as usize], hm[hm.len() - 1]);
        sim.chars[c].advance_normal_index();
        Ok(info)
    }

    fn aimed(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if honor(sim, c) {
            return Err("cannot use aim in honor blessing".into());
        }
        let hold = p.get("hold").copied().unwrap_or(1);
        if hold != 0 && hold != 1 {
            return Err(format!("invalid hold param supplied, got {hold}"));
        }
        let travel = p.get("travel").copied().unwrap_or(10) as i32;
        let weakspot = p.get("weakspot").copied().unwrap_or(0);
        let lvl = sim.chars[c].talent_attack() as usize;
        let mut ai = AttackInfo {
            actor: c,
            abil: "Fully-Charged Aimed Shot".into(),
            attack_tag: tag::EXTRA,
            icd_tag: icd::TAG_NONE,
            icd_group: icd::GROUP_DEFAULT,
            strike_type: StrikeType::Pierce,
            element: Element::Cryo,
            durability: 25.0,
            mult: num(t::FULL_AIM[lvl]),
            hit_weak_point: weakspot == 1,
            hitlag_halt_frames: 7.2,
            hitlag_factor: 0.01,
            hitlag_on_headshot_only: true,
            is_deployable: true,
            ..Default::default()
        };
        if hold < 1 {
            ai.abil = "Aimed Shot".into();
            ai.element = Element::Physical;
            ai.mult = num(t::AIM[lvl]);
        }
        let hm = [14, 86][hold as usize];
        let ap = sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -0.5)), 0.1, 1.0);
        sim.queue_attack(ai, ap, hm, hm + travel, vec![]);
        let fr = super::set(super::set(abil([26, 96][hold as usize]), Action::Dash, hm), Action::Jump, hm);
        Ok(abil_info(fr, hm, AnimState::Aim))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if sim.status_active(c, BURST_TRIUMPH_KEY) {
            return Ok(skill_triumph(sim, c));
        }
        if let Some(&u) = p.get("unseal") {
            if u > 0 {
                return skill_doom(sim, c, u);
            }
        }
        if sim.kit_state_ref::<State>(c).c6_honor_ready {
            return Err("anastasya c6 is not implemented yet".into());
        }
        if p.get("hold").copied().unwrap_or(0) > 0 {
            return Ok(skill_hold(sim, c));
        }
        Ok(skill_tap(sim, c))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if honor(sim, c) { Ok(burst_honor(sim, c)) } else { Ok(burst_love(sim, c)) }
    }

    fn dash(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if !sim.status_active(c, SKILL_HOLD_KEY) {
            return Ok(sim.default_dash(c, p));
        }
        sim.apply_dash_cd();
        let len = timing(sim).dash;
        let p = p.clone();
        sim.add_task((c, p), |sim, (c, p)| {
                let req = sim.abil_stam_cost(*c, Action::Dash, p);
                sim.use_stam(req, Action::Dash);
            },
            len,
        );
        let jump = sim.dash_to_jump_length(c);
        Ok(ActionInfo::new(
            jump,
            |sim, a, &jump| if a == Action::Jump { jump } else { timing(sim).dash },
            len,
            jump,
            AnimState::Dash,
        ))
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if a == Action::Skill {
            if let Some(&u) = p.get("unseal") {
                if honor(sim, c) && 0 < u && u as usize <= sim.chars.len() {
                    return (sim.kit_state_ref::<State>(c).unseal_ready[u as usize - 1], Failure::None);
                }
                return (true, Failure::None);
            }
            if sim.kit_state_ref::<State>(c).c6_honor_ready {
                return (true, Failure::None);
            }
        }
        sim.default_action_ready(c, a, p)
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 17 } else { 0 }
    }
}
