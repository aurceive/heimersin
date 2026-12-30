//! Митя (электро, катализатор): призмы копятся, пока идёт звёздная проводимость. Навык нажатием — призмы дают
//! мастерство отряду и бьют сами; удержанием — их тратит особая заряженная атака. Созвездия — до третьего.

use crate::num::{Real, num};
use std::collections::BTreeMap;

use super::{PLAYER, abil, abil_info, abil_info_offset, atk_spd_adjust, normal_cancel, pt, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::{Kind, Mod, stat_fn};
use crate::sim::react::{POLESTAR_FIELD_KEY, STELLAR_CONDUCT_ENABLE_KEY};
use crate::sim::tables::{icd, mitya as t};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, StrikeType, TargetKind, TargetRef, st, tag, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Mitya;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Mode {
    #[default]
    None,
    Press,
    Hold,
}

#[derive(Clone)]
struct State {
    mode: Mode,
    charge_dur: i32,
    prisms: i32,
    a4_stacks: i32,
    skill_src: i32,
    charge_src: i32,
    prism_src: i32,
    remove_src: i32,
}

crate::canon_enum!(Mode);
crate::canon_struct!(State { mode, charge_dur, prisms, a4_stacks } time { skill_src, charge_src, prism_src, remove_src });

/// How many prisms he can carry.
fn max_prisms(sim: &Sim, c: usize) -> i32 {
    if sim.chars[c].cons >= 1 { 5 } else { 4 }
}
const C1_ICD_KEY: &str = "mitya-c1-icd";
const SKILL_KEY: &str = "mitya-skill";
const RECAST_KEY: &str = "mitya-skill-recast";
const RECAST_CD_KEY: &str = "mitya-skill-recast-cd";
const PARTICLE_ICD_KEY: &str = "mitya-particle-icd";
const PRISM_KEY: &str = "mitya-prism";
const PRISM_DUR: i32 = 3 * 60 - 1;
const A1_KEY: &str = "mitya-a1";
const A4_KEY: &str = "mitya-a4";
const PULSE: i32 = 88;
const ATTACK_HITMARKS: [i32; 3] = [19, 20, 32];
const CHARGE_HITMARK: i32 = 42;
const SPECIAL_START: i32 = 62;
const SPECIAL_TICK: i32 = 18;
const SPECIAL_LAST: i32 = 21;
const SPECIAL_FINISH: i32 = 30;

fn attack_frames() -> [Frames; 3] {
    let a = set(set(normal_cancel(19, 42), Action::Attack, 28), Action::Charge, 40);
    let b = set(set(normal_cancel(20, 52), Action::Attack, 33), Action::Charge, 45);
    let c = set(set(normal_cancel(32, 63), Action::Attack, 51), Action::Walk, 59);
    [a, b, c]
}

fn charge_frames() -> Frames {
    use Action::*;
    table(63, &[(Attack, 53), (Charge, 52), (Skill, 53), (Burst, 54), (Dash, 42), (Jump, 42), (Swap, 41)])
}

fn special_end() -> Frames {
    use Action::*;
    table(14, &[(Attack, 3), (Skill, 1), (Burst, 3), (Dash, 0), (Jump, 0), (Walk, 1), (Swap, 0)])
}

fn press_frames() -> Frames {
    use Action::*;
    table(29, &[(Attack, 27), (Charge, 24), (Skill, 25), (Burst, 30), (Jump, 27), (Walk, 28), (Swap, 23)])
}

fn hold_frames() -> Frames {
    use Action::*;
    table(57, &[(Attack, 55), (Charge, 55), (Skill, 55), (Burst, 55), (Dash, 44), (Jump, 44), (Swap, 43)])
}

fn burst_frames() -> Frames {
    use Action::*;
    table(130, &[(Attack, 109), (Charge, 106), (Skill, 107), (Dash, 107), (Jump, 107), (Swap, 106)])
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    if ch.cons > 3 {
        return Err("mitya c4+ is not implemented yet".into());
    }
    ch.energy_max = 60.0;
    ch.normal_hit_num = 3;
    ch.skill_con = 3;
    ch.normal_con = 5;
    ch.body = super::body("mitya");
    ch.state = Box::new(State { mode: Mode::None, charge_dur: 0, prisms: 0, a4_stacks: 0, skill_src: 0, charge_src: 0, prism_src: -1, remove_src: 0 });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn mode(sim: &Sim, c: usize) -> Mode {
    if sim.status_active(c, SKILL_KEY) { state(sim, c).mode } else { Mode::None }
}

fn hit(c: usize, abil: &str, attack_tag: u8, icd_tag: u16, mult: f64) -> AttackInfo {
    AttackInfo {
        actor: c,
        abil: abil.into(),
        attack_tag,
        icd_tag,
        icd_group: icd::GROUP_DEFAULT,
        strike_type: StrikeType::Default,
        element: Element::Electro,
        durability: 25.0,
        mult: num(mult),
        ..Default::default()
    }
}

/// Звёздный удар: от мастерства, без защиты врага.
fn stellar(c: usize, abil: &str, mult: f64) -> AttackInfo {
    AttackInfo {
        actor: c,
        abil: format!("{abil} (Stellar-Conduct)"),
        attack_tag: tag::DIRECT_STELLAR_CONDUCT,
        element: Element::Electro,
        mult: num(mult),
        use_em: true,
        ignore_def_percent: 1.0,
        ..Default::default()
    }
}

fn particle_cb(c: usize) -> Option<crate::sim::combat::CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 6 * 60, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("mitya", 5.0, Element::Electro, d);
    })
}

fn prism_ticker(sim: &mut Sim, c: usize, src: i32) {
    if state(sim, c).prism_src != src {
        return;
    }
    if !sim.status_active(c, PRISM_KEY) {
        st_of(sim, c).prism_src = -1;
        return;
    }
    sim.lives_by(Some(c), PRISM_KEY);
    add_prism(sim, c);
    sim.add_task((c, At(src)), |sim, &(c, At(src))| prism_ticker(sim, c, src), 90);
}

fn add_prism(sim: &mut Sim, c: usize) {
    let max = max_prisms(sim, c);
    if sim.chars[c].cons >= 1 && !sim.status_active(c, C1_ICD_KEY) {
        sim.add_status(c, C1_ICD_KEY, 8 * 60, true);
        sim.add_energy(c, "mitya-c1", 10.0);
    }
    st_of(sim, c).prisms += 1;
    if mode(sim, c) == Mode::Press && state(sim, c).prisms > max {
        consume_prism(sim, c);
        let lvl = sim.chars[c].talent_skill() as usize;
        let ai = stellar(c, "Prism Surge", t::SKILL_PRISM_SURGE[lvl]);
        let ap = sim.circle_on_player(Some(pt(0.0, 2.0)), 5.0);
        sim.queue_attack(ai, ap, 0, 0, vec![]);
    } else {
        let s = st_of(sim, c);
        s.prisms = s.prisms.min(max);
    }
    let a4 = sim.chars[c].ascension >= 4;
    if a4 {
        let dur = sim.mod_duration(c, A4_KEY);
        if dur > 0 {
            let s = st_of(sim, c);
            s.a4_stacks = (s.a4_stacks + 1).min(4);
            sim.extend_status(c, A4_KEY, 15 * 60 - dur);
        } else {
            st_of(sim, c).a4_stacks = 1;
            let m = Mod::stat(A4_KEY, 15 * 60, Some(st::CR), c, |sim, &c| {
                let mut m = zero_stats();
                m[st::CR] = num(0.05 * state(sim, c).a4_stacks as f64);
                Some(m)
            });
            sim.add_mod(c, m.hitlag());
        }
    }
    // a prism makes the Polestar Field by itself and keeps it as long as it lives
    let life = 6 * 60 + if a4 { 4 * 60 } else { 0 };
    sim.hold_polestar_field(life);
    let src = sim.f;
    st_of(sim, c).remove_src = src;
    sim.add_task((c, At(src)), |sim, &(c, At(src))| {
            let s = st_of(sim, c);
            if s.remove_src == src {
                s.prisms = 0;
            }
        },
        life,
    );
}

fn consume_prism(sim: &mut Sim, c: usize) {
    let s = st_of(sim, c);
    s.prisms = (s.prisms - 1).max(0);
}

fn detonate(sim: &mut Sim, c: usize) {
    let lvl = sim.chars[c].talent_skill() as usize;
    let n = state(sim, c).prisms;
    if n == 0 {
        return;
    }
    // the prisms are gone before the strike, so it does not get the mastery they gave
    st_of(sim, c).prisms = 0;
    let ai = stellar(c, "Prism Shatter", t::SKILL_PRISM_SHARD_PER_PRISM[lvl] * n as f64);
    let ap = sim.circle_on_player(Some(pt(0.0, 2.0)), 5.0);
    sim.queue_attack(ai, ap, 0, 0, vec![]);
}

fn pulse_ticker(sim: &mut Sim, c: usize, src: i32) {
    if state(sim, c).skill_src != src || !sim.status_active(c, SKILL_KEY) {
        return;
    }
    let lvl = sim.chars[c].talent_skill() as usize;
    let ai = hit(c, "Skill Pulse", tag::ELEMENTAL_ART, icd::TAG_ELEMENTAL_ART, t::SKILL_PULSE[lvl]);
    let ap = sim.combat.circle_on_target(sim.primary(), None, 3.0);
    sim.queue_attack(ai, ap, 0, 0, vec![]);
    sim.add_task((c, At(src)), |sim, &(c, At(src))| pulse_ticker(sim, c, src), PULSE);
}

/// Режим нажатия: удары раз в 88 кадров, а через `end` призмы разбиваются.
fn press_from_now(sim: &mut Sim, c: usize, end: i32) {
    let src = sim.f;
    st_of(sim, c).skill_src = src;
    sim.add_task((c, At(src)), |sim, &(c, At(src))| pulse_ticker(sim, c, src), PULSE);
    sim.add_task((c, At(src)), |sim, &(c, At(src))| {
            if state(sim, c).skill_src == src {
                detonate(sim, c);
            }
        },
        end,
    );
}

fn enter(sim: &mut Sim, c: usize, new: Mode) {
    if mode(sim, c) == Mode::Press {
        detonate(sim, c);
    }
    st_of(sim, c).mode = new;
    sim.add_status(c, RECAST_KEY, 283 + 90, false);
    sim.add_status(c, RECAST_CD_KEY, 90, false);
    sim.add_status(c, SKILL_KEY, 25 * 60, false);
    if new == Mode::Press {
        press_from_now(sim, c, 25 * 60);
    } else {
        st_of(sim, c).skill_src = -1;
    }
}

fn special_hit(sim: &mut Sim, c: usize, delay: i32) {
    consume_prism(sim, c);
    let lvl = sim.chars[c].talent_attack() as usize;
    let ai = stellar(c, "Special Charge", t::CHARGE_S_S_C[lvl]);
    let ap = sim.combat.circle_on_target(sim.primary(), None, 5.0);
    sim.queue_attack(ai, ap, delay, delay, vec![]);
}

fn special_ticker(sim: &mut Sim, c: usize, src: i32) {
    let s = st_of(sim, c);
    if s.prisms == 0 || s.charge_src != src {
        return;
    }
    if s.prisms > 1 {
        s.charge_dur += SPECIAL_TICK;
        sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| {
                special_hit(sim, c, 0);
                special_ticker(sim, c, src);
            },
            SPECIAL_TICK,
        );
    } else {
        s.charge_dur += SPECIAL_LAST + SPECIAL_FINISH;
        sim.queue_char_task(c, c, |sim, &c| special_hit(sim, c, SPECIAL_FINISH), SPECIAL_LAST);
    }
}

fn special_charge(sim: &mut Sim, c: usize) -> ActionInfo {
    let windup = if sim.current_state() == AnimState::Idle { 14 } else { 0 };
    sim.queue_char_task(c, c, |sim, &c| {
            let lvl = sim.chars[c].talent_attack() as usize;
            let ai = hit(c, "Special Charge", tag::EXTRA, icd::TAG_NONE, t::CHARGE_SPECIAL[lvl]);
            let ap = sim.combat.circle_on_target(sim.primary(), None, 5.0);
            sim.queue_attack(ai, ap, 0, 0, vec![]);
            let src = sim.f;
            st_of(sim, c).charge_src = src;
            special_ticker(sim, c, src);
        },
        SPECIAL_START + windup,
    );
    st_of(sim, c).charge_dur = SPECIAL_START + windup;
    // длина растёт, пока атака тратит призмы
    let end = |sim: &Sim, a: Action, &c: &usize| state(sim, c).charge_dur + special_end()[a as usize];
    ActionInfo::new(c, end, 1200, SPECIAL_START + windup, AnimState::ChargeAttack)
}

impl Kit for Mitya {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::StellarConduct, "mitya-prism", c, |sim, _, &c| {
            let longer = if sim.chars[c].ascension >= 1 && mode(sim, c) == Mode::Hold { 3 * 60 } else { 0 };
            let was = sim.status_active(c, PRISM_KEY);
            sim.add_status(c, PRISM_KEY, PRISM_DUR + longer, false);
            if !was && state(sim, c).prism_src < 0 {
                let src = sim.f;
                st_of(sim, c).prism_src = src;
                prism_ticker(sim, c, src);
            }
        });
        sim.custom.insert(STELLAR_CONDUCT_ENABLE_KEY.into(), 1.0);
        sim.subscribe(Ev::EnemyHit, "mitya-stellar-bonus", c, |sim, a, &c| {
            let Args::Hit { atk, .. } = a else { return };
            if atk.info.attack_tag == tag::DIRECT_STELLAR_CONDUCT {
                atk.info.base_dmg_bonus += (sim.char_stat(c, st::EM) * 0.028e-2).min(0.14);
            }
        });
        let (n, cons) = (sim.chars.len(), sim.chars[c].cons);
        for i in (0..n).filter(|_| cons >= 1) {
            // while the core stands, for the character on the field
            sim.add_mod(i, Mod::stat("mitya-c1", -1, Some(st::CD), (c, i), |sim, &(c, i)| {
                (sim.player.active == i && mode(sim, c) != Mode::None).then(|| {
                    let mut m = zero_stats();
                    m[st::CD] = num(0.4);
                    m
                })
            }));
        }
        for i in (0..n).filter(|_| cons >= 2) {
            sim.add_mod(i, Mod::stat("mitya-c2", -1, Some(st::EM), (c, i), |sim, &(c, i)| {
                let em = match mode(sim, c) {
                    Mode::Press => 123.0,
                    Mode::Hold if sim.player.active == i => 234.0,
                    _ => return None,
                };
                let mut m = zero_stats();
                m[st::EM] = num(em);
                Some(m)
            }));
        }
        if cons >= 2 {
            // enemies in the field are taken to be all of them while the active character is in it; set anew right
            // before every hit, so it ends together with the core and the field
            sim.subscribe(Ev::EnemyHit, "mitya-c2-res", c, |sim, a, &c| {
                let Args::Hit { target: TargetRef::Enemy(e), .. } = a else { return };
                if mode(sim, c) != Mode::None && sim.status_active(sim.player.active, POLESTAR_FIELD_KEY) {
                    for ele in [Element::Cryo, Element::Electro] {
                        sim.enemy_add_resist_mod(*e, &format!("mitya-c2-{}", ele.name()), 1, false, ele, -0.2);
                    }
                }
            });
        }
        if sim.chars[c].ascension >= 1 {
            for i in 0..sim.chars.len() {
                let amount = stat_fn(c, |sim, &c| {
                    if mode(sim, c) != Mode::Press {
                        return None;
                    }
                    let mut m = zero_stats();
                    m[st::EM] = num(30.0 * state(sim, c).prisms as f64);
                    Some(m)
                });
                sim.add_mod(i, Mod::new(A1_KEY, -1, Kind::Stat { stat: Some(st::EM), extra: false, amount }));
            }
        }
        Ok(())
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if a == Action::Skill && p.get("recast").copied().unwrap_or(0) != 0 {
            return if sim.status_active(c, RECAST_CD_KEY) { (false, Failure::SkillCd) } else { (true, Failure::None) };
        }
        sim.default_action_ready(c, a, p)
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let lvl = sim.chars[c].talent_attack() as usize;
        let ai = hit(c, &format!("Normal {n}"), tag::NORMAL, icd::TAG_NORMAL_ATTACK, t::ATTACK[n][lvl]);
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 1.2);
        sim.queue_attack(ai, ap, ATTACK_HITMARKS[n], ATTACK_HITMARKS[n], vec![]);
        let (fr, spd) = (attack_frames()[n], sim.char_stat(c, st::ATKSPD).pin());
        let end = |sim: &Sim, a: Action, (c, n, fr, spd): &(usize, usize, Frames, f64)| {
            if mode(sim, *c) == Mode::Hold { ATTACK_HITMARKS[*n] } else { atk_spd_adjust(fr[a as usize], *spd) }
        };
        let info = ActionInfo::new((c, n, fr, spd), end, fr[Action::Invalid as usize], ATTACK_HITMARKS[n], AnimState::NormalAttack);
        sim.chars[c].advance_normal_index();
        Ok(info)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if mode(sim, c) == Mode::Hold {
            return Ok(special_charge(sim, c));
        }
        let lvl = sim.chars[c].talent_attack() as usize;
        let ai = hit(c, "Charge", tag::EXTRA, icd::TAG_NONE, t::CHARGE[lvl]);
        let windup = match sim.current_state() {
            AnimState::Idle | AnimState::ChargeAttack | AnimState::Skill => 13,
            AnimState::Burst => 11,
            _ => 0,
        };
        let ap = sim.combat.circle_on_target(sim.primary(), None, 3.5);
        sim.queue_attack(ai, ap, CHARGE_HITMARK + windup, CHARGE_HITMARK + windup, vec![]);
        let fr = charge_frames();
        Ok(abil_info_offset(fr, fr[Action::Swap as usize], windup, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let on = |k: &str| p.get(k).copied().unwrap_or(0) != 0;
        if on("recast") {
            if !sim.status_active(c, RECAST_KEY) {
                return Err("cannot recast skill, not in recast period".into());
            }
            sim.add_status(c, RECAST_CD_KEY, 90, false);
            if mode(sim, c) == Mode::Press {
                let s = st_of(sim, c);
                (s.mode, s.skill_src) = (Mode::Hold, -1);
            } else {
                st_of(sim, c).mode = Mode::Press;
                let end = sim.mod_duration(c, SKILL_KEY);
                press_from_now(sim, c, end);
            }
            return Ok(abil_info(abil(1), 1, AnimState::Skill));
        }
        let hold = on("hold");
        let start = if hold { 35 } else { 22 };
        sim.queue_char_task(c, (c, hold), |sim, &(c, hold)| {
                let lvl = sim.chars[c].talent_skill() as usize;
                let (ai, ap) = if hold {
                    (hit(c, "Skill (Hold)", tag::ELEMENTAL_ART, icd::TAG_NONE, t::SKILL_HOLD[lvl]), sim.combat.single_target(sim.combat.key_of(sim.combat.primary_target())))
                } else {
                    (hit(c, "Skill (Press)", tag::ELEMENTAL_ART, icd::TAG_NONE, t::SKILL_PRESS[lvl]), sim.box_on_player(Some(pt(0.0, -0.4)), 2.5, 10.0))
                };
                sim.queue_attack(ai, ap, 1, 1, vec![particle_cb(c)]);
                enter(sim, c, if hold { Mode::Hold } else { Mode::Press });
                if sim.chars[c].cons >= 1 {
                    add_prism(sim, c);
                }
            },
            start,
        );
        sim.set_cd_with_delay(c, Action::Skill, 18 * 60, start);
        let fr = if hold { hold_frames() } else { press_frames() };
        Ok(abil_info(fr, fr[Action::Swap as usize], AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.queue_char_task(c, c, |sim, &c| {
                let lvl = sim.chars[c].talent_burst() as usize;
                let mut ai = hit(c, "Burst", tag::ELEMENTAL_BURST, icd::TAG_NONE, t::BURST[lvl]);
                ai.durability = 50.0;
                ai.flat_dmg = t::BURST_E_M[lvl] * sim.char_stat(c, st::EM);
                let ap = sim.circle_on_player(None, 6.0);
                sim.queue_attack(ai, ap, 0, 0, vec![]);
            },
            116,
        );
        for _ in 0..3 {
            sim.queue_char_task(c, c, |sim, &c| add_prism(sim, c), 119);
        }
        sim.set_cd(c, Action::Burst, 15 * 60);
        sim.consume_energy(c, 4);
        let fr = burst_frames();
        Ok(abil_info(fr, fr[Action::Swap as usize], AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" => 15,
            "yelan-n0" => 14,
            _ => 0,
        }
    }
}
