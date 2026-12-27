//! Linnea (geo, bow): the skill calls Lumi, who hits off the field and lowers the resistance to geo. Pressed once,
//! Lumi is in the super power form and every third attack near moondrifts is direct Lunar-Crystallize damage;
//! pressed five times in a row, she opens with one great crush and then goes on in the standard form.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, normal_cancel, one_stat, pt, table};
use crate::num::lit;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackEvent, AttackInfo, CbFn, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::geo::LUNAR_CRYSTALLIZE_ENABLE_KEY;
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, linnea as t};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, StrikeType, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Linnea;

#[derive(Clone, Default)]
struct State {
    recasts: i32,
    recast_src: i32,
    /// Which Lumi is on the field.
    lumi_src: i32,
    /// Place in the cycle of the super power form: the third attack is the heavy one.
    step: usize,
    c1_stacks: i32,
}

crate::canon_struct!(State { recasts, step, c1_stacks } time { recast_src, lumi_src });

const RECAST_KEY: &str = "linnea-skill-recast";
const SUPER_KEY: &str = "linnea-super-power";
const STANDARD_KEY: &str = "linnea-standard-power";
const PARTICLE_ICD_KEY: &str = "linnea-particle-icd";
const A4_KEY: &str = "linnea-a4";
const C1_KEY: &str = "linnea-c1";
const MILLION: &str = "Lumi Million Ton Crush";

/// This many more presses call the great crush.
const RECASTS: i32 = 4;
const RECAST_WINDOW: i32 = 18;
const LUMI_LIFE: i32 = 25 * 60;
const MILLION_HITMARK: i32 = 31;
const STANDARD_START: i32 = 48;
const STANDARD_INTERVAL: i32 = 120;
const SUPER_INTERVALS: [i32; 3] = [62, 122, 90];
const HEAVY_STEP: usize = 2;
/// How near a moondrift must be for the heavy attack.
const MOONDRIFT_REACH: f64 = 16.0;
const SKILL_NEXT: i32 = 44;
const RECAST_NEXT: i32 = 16;
const ATTACK_HITMARKS: [i32; 3] = [15, 12, 47];

fn attack_frames() -> [Frames; 3] {
    [normal_cancel(15, 21), normal_cancel(12, 26), normal_cancel(47, 47)]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 3;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.moonsign = 1;
    ch.body = super::body("linnea");
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

// --- Lumi ---

#[derive(Clone, Copy, PartialEq)]
enum Form {
    Super,
    Standard,
    /// The standard form after the great crush.
    Ultimate,
}

crate::canon_enum!(Form);

fn dismiss(sim: &mut Sim, c: usize) {
    sim.delete_mod(c, STANDARD_KEY);
    sim.delete_mod(c, SUPER_KEY);
}

fn summon(sim: &mut Sim, c: usize, src: i32, form: Form) {
    dismiss(sim, c);
    sim.add_status(c, if form == Form::Super { SUPER_KEY } else { STANDARD_KEY }, LUMI_LIFE, false);
    // near moondrifts the super power form starts with the heavy attack
    let step = if form != Form::Super { 0 } else if moondrift_near(sim) { HEAVY_STEP } else { 1 };
    let s = st_of(sim, c);
    s.step = step;
    s.lumi_src = src;
    a1(sim, c, src);
    match form {
        Form::Super => sim.add_task((c, At(src)), |sim, &(c, At(src))| super_attack(sim, c, src), SUPER_INTERVALS[1]),
        Form::Standard => sim.add_task((c, At(src)), |sim, &(c, At(src))| standard_attack(sim, c, src), STANDARD_START),
        Form::Ultimate => {
            sim.add_task(c, |sim, &c| lunar(sim, c, MILLION), MILLION_HITMARK);
            sim.add_task((c, At(src)), |sim, &(c, At(src))| standard_attack(sim, c, src), MILLION_HITMARK + STANDARD_START);
        }
    }
}

fn moondrift_near(sim: &Sim) -> bool {
    sim.moondrifts_within(MOONDRIFT_REACH) > 0
}

fn standard_attack(sim: &mut Sim, c: usize, src: i32) {
    if st_of(sim, c).lumi_src != src || !sim.status_active(c, STANDARD_KEY) {
        return;
    }
    pound(sim, c, src);
    sim.add_task((c, At(src)), |sim, &(c, At(src))| standard_attack(sim, c, src), STANDARD_INTERVAL);
}

fn super_attack(sim: &mut Sim, c: usize, src: i32) {
    if st_of(sim, c).lumi_src != src || !sim.status_active(c, SUPER_KEY) {
        return;
    }
    if st_of(sim, c).step == HEAVY_STEP && moondrift_near(sim) {
        lunar(sim, c, "Lumi Heavy Overdrive Hammer");
    } else {
        pound(sim, c, src);
    }
    let near = moondrift_near(sim);
    let s = st_of(sim, c);
    if near {
        s.step = (s.step + 1) % SUPER_INTERVALS.len();
    }
    let next = SUPER_INTERVALS[s.step];
    sim.add_task((c, At(src)), |sim, &(c, At(src))| super_attack(sim, c, src), next);
}

fn particle_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 9 * 60, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("linnea", 3.0, Element::Geo, d);
    })
}

/// Two blows with the hammers.
fn pound(sim: &mut Sim, c: usize, src: i32) {
    fn blow(sim: &mut Sim, c: usize, name: &str) {
        let mut ai = hit(c, name, tag::ELEMENTAL_ART, Element::Geo, t::SKILL_POUND[sim.chars[c].talent_skill() as usize]);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 35.0;
        ai.use_def = true;
        let ap = sim.combat.circle_on_target(sim.primary(), None, 3.0);
        sim.queue_attack(ai, ap, 0, 0, vec![particle_cb(c)]);
    }
    blow(sim, c, "Lumi Pound-Pound Pummeler 1");
    sim.add_task(
        (c, At(src)),
        |sim, &(c, At(src))| {
            if st_of(sim, c).lumi_src == src {
                blow(sim, c, "Lumi Pound-Pound Pummeler 2");
            }
        },
        21,
    );
}

/// Direct Lunar-Crystallize damage: the heavy attack or the great crush.
fn lunar(sim: &mut Sim, c: usize, name: &'static str) {
    let lvl = sim.chars[c].talent_skill() as usize;
    let million = name == MILLION;
    let (mult, poise, r) = if million { (t::SKILL_MILLION[lvl], 150.0, 5.0) } else { (t::SKILL_HEAVY[lvl], 75.0, 4.0) };
    let mut ai = AttackInfo { durability: 0.0, use_def: true, ignore_def_percent: 1.0, ..hit(c, name, tag::DIRECT_LUNAR_CRYSTALLIZE, Element::Geo, mult) };
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = poise;
    let cons = sim.chars[c].cons;
    let mut snap = sim.snapshot(c, &mut ai);
    if million && cons >= 2 {
        snap.stats[st::CD] += 1.5;
    }
    let ap = sim.combat.circle_on_target(sim.primary(), None, r);
    let mut ae = AttackEvent { info: ai, pattern: ap, snapshot: snap, source_frame: sim.f, callbacks: particle_cb(c).into_iter().collect(), reacted: false };
    sim.queue_attack_event(ae.clone(), 0);
    if cons >= 2 && sim.moonsign_level() >= 2 {
        // C2: the moondrifts strike too
        let who = std::array::from_fn(|i| sim.chars.get(i).is_some_and(|x| of_crystallize(x.element)));
        let target = sim.combat.primary_target();
        sim.emit(Ev::MoondriftHarmony, &mut Args::Hit { target, atk: &mut ae });
        sim.strike_harmony(target, c, who);
    }
}

fn of_crystallize(e: Element) -> bool {
    matches!(e, Element::Geo | Element::Hydro)
}

/// A1: geo resistance falls around Lumi.
fn a1(sim: &mut Sim, c: usize, src: i32) {
    let there = sim.status_active(c, STANDARD_KEY) || sim.status_active(c, SUPER_KEY);
    if sim.chars[c].ascension < 1 || st_of(sim, c).lumi_src != src || !there {
        return;
    }
    let v = if sim.moonsign_level() >= 2 { -0.3 } else { -0.15 };
    let area = sim.combat.circle_on_target(sim.primary(), None, 10.0);
    for e in sim.combat.enemies_within(&area) {
        sim.enemy_add_resist_mod(e, "linnea-a1", 90, true, Element::Geo, v);
    }
    sim.add_task((c, At(src)), |sim, &(c, At(src))| a1(sim, c, src), 60);
}

// --- constellations ---

fn c1_gain(sim: &mut Sim, c: usize) {
    let n = if sim.chars[c].cons >= 6 { 18 } else { 6 };
    let had = if sim.status_active(c, C1_KEY) { st_of(sim, c).c1_stacks } else { 0 };
    sim.add_status(c, C1_KEY, 10 * 60, true);
    st_of(sim, c).c1_stacks = (had + n).min(18);
}

/// How many stacks of C1 a hit takes, and the share of defense for each.
fn c1_of(sim: &mut Sim, c: usize, ai: &AttackInfo) -> (i32, f64) {
    if !sim.status_active(c, C1_KEY) {
        return (0, 0.0);
    }
    let (mut n, mut k) = if ai.abil == MILLION { (5, 1.5) } else { (1, 0.75) };
    if sim.chars[c].cons >= 6 {
        (n, k) = (2 * n, 1.5 * k);
    }
    (n.min(st_of(sim, c).c1_stacks), k)
}

fn c1_apply(sim: &mut Sim, c: usize, ai: &mut AttackInfo) {
    let (n, k) = c1_of(sim, c, ai);
    if n > 0 {
        ai.flat_dmg += sim.char_total_def(c, false) * (k * n as f64);
    }
}

fn constellations(sim: &mut Sim, c: usize) {
    let cons = sim.chars[c].cons;
    if cons >= 1 {
        sim.subscribe(Ev::EnemyHit, C1_KEY, c, |sim, a, &c| {
            let Args::Hit { atk, .. } = a else { return };
            match atk.info.attack_tag {
                // every hero of the reaction has already got the bonus
                tag::REACTION_LUNAR_CRYSTALLIZE => {}
                tag::DIRECT_LUNAR_CRYSTALLIZE => c1_apply(sim, c, &mut atk.info),
                _ => return,
            }
            let (n, _) = c1_of(sim, c, &atk.info);
            st_of(sim, c).c1_stacks -= n;
        });
        sim.subscribe(Ev::SpecialReactionAttack, C1_KEY, c, |sim, a, &c| {
            let Args::Hit { atk, .. } = a else { return };
            if atk.info.attack_tag == tag::REACTION_LUNAR_CRYSTALLIZE {
                c1_apply(sim, c, &mut atk.info);
            }
        });
        sim.subscribe(Ev::MoondriftHarmony, C1_KEY, c, |sim, _, &c| c1_gain(sim, c));
    }
    if cons >= 2 {
        sim.subscribe(Ev::MoondriftHarmony, "linnea-c2", (), |sim, _, _| {
            for i in 0..sim.chars.len() {
                if of_crystallize(sim.chars[i].element) {
                    sim.add_mod(i, Mod::stat_const("linnea-c2", 8 * 60, Some(st::CD), one_stat(st::CD, 0.4)).hitlag());
                }
            }
        });
    }
    if cons >= 4 {
        sim.subscribe(Ev::MoondriftHarmony, "linnea-c4", c, |sim, _, &c| {
            for i in 0..sim.chars.len() {
                let m = Mod::stat("linnea-c4", 5 * 60, Some(st::DEFP), i, |sim, &i| (sim.player.active == i).then(|| one_stat(st::DEFP, 0.25)));
                sim.add_mod(i, m.hitlag());
            }
            sim.add_mod(c, Mod::stat_const("linnea-c4-self", 5 * 60, Some(st::DEFP), one_stat(st::DEFP, 0.25)).hitlag());
        });
    }
    if cons >= 6 && sim.moonsign_level() >= 2 {
        sim.subscribe(Ev::ApplyAttack, "linnea-c6-direct", (), |_, a, _| {
            let Args::Attack(atk) = a else { return };
            if atk.info.attack_tag == tag::DIRECT_LUNAR_CRYSTALLIZE {
                atk.info.elevation += 0.25;
            }
        });
        sim.subscribe(Ev::SpecialReactionAttack, "linnea-c6-reaction", (), |_, a, _| {
            let Args::Hit { atk, .. } = a else { return };
            if atk.info.attack_tag == tag::REACTION_LUNAR_CRYSTALLIZE {
                atk.info.elevation += 0.25;
            }
        });
    }
}

/// Lumi in the super power form comes if the skill isn't pressed again in time.
fn await_recast(sim: &mut Sim, c: usize, next: i32) {
    let src = sim.f;
    let wait = RECAST_WINDOW + next;
    sim.add_status(c, RECAST_KEY, wait, true);
    st_of(sim, c).recast_src = src;
    sim.queue_char_task(
        c,
        (c, At(src)),
        |sim, &(c, At(src))| {
            if st_of(sim, c).recast_src == src {
                summon(sim, c, src, Form::Super);
            }
        },
        wait,
    );
}

impl Kit for Linnea {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension >= 4 {
            // mastery goes to the active hero of the moon, or to her when the active one is not of it
            for i in 0..sim.chars.len() {
                if i != c && sim.chars[i].moonsign == 0 {
                    continue;
                }
                let m = Mod::stat(A4_KEY, -1, Some(st::EM), (c, i), |sim, &(c, i)| {
                    let on = sim.player.active;
                    (on == i || i == c && sim.chars[on].moonsign == 0).then(|| one_stat(st::EM, sim.char_total_def(c, true) * 0.05))
                });
                sim.add_mod(i, m.hitlag());
            }
        }
        sim.custom.insert(LUNAR_CRYSTALLIZE_ENABLE_KEY.into(), 1.0);
        for (ev, key, of) in [
            (Ev::EnemyHit, "linnea-lcr-bonus", tag::DIRECT_LUNAR_CRYSTALLIZE),
            (Ev::SpecialReactionAttack, "linnea-lcr-bonusreaction", tag::REACTION_LUNAR_CRYSTALLIZE),
        ] {
            sim.subscribe(ev, key, (c, of), |sim, a, &(c, of)| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.attack_tag == of {
                    atk.info.base_dmg_bonus += (sim.char_total_def(c, false) / 100.0 * 0.007).min(0.14);
                }
            });
        }
        constellations(sim, c);
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let travel = p.get("travel").copied().unwrap_or(10) as i32;
        let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Physical, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
        ai.strike_type = StrikeType::Pierce;
        let ap = sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -0.5)), 0.1, 1.0);
        sim.queue_attack(ai, ap, ATTACK_HITMARKS[n], ATTACK_HITMARKS[n] + travel, vec![]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        let base = [(Attack, 33), (Burst, 15), (Jump, 14), (Walk, 32), (Dash, 14), (Swap, 13)];
        if !sim.status_active(c, RECAST_KEY) {
            dismiss(sim, c);
            st_of(sim, c).recasts = 0;
            await_recast(sim, c, SKILL_NEXT);
            sim.set_cd(c, Skill, 18 * 60);
            if sim.chars[c].cons >= 1 {
                c1_gain(sim, c);
            }
            return Ok(abil_info(table(SKILL_NEXT, &base), 13, AnimState::Skill));
        }
        let s = st_of(sim, c);
        s.recasts += 1;
        if s.recasts == RECASTS {
            s.recast_src = -1;
            sim.delete_mod(c, RECAST_KEY);
            let src = sim.f;
            summon(sim, c, src, Form::Ultimate);
            return Ok(abil_info(table(124, &[(Jump, 70), (Walk, 107), (Dash, 70)]), 70, AnimState::Skill));
        }
        await_recast(sim, c, RECAST_NEXT);
        let mut f = table(SKILL_NEXT, &base);
        f[Skill as usize] = RECAST_NEXT;
        f[Attack as usize] = RECAST_NEXT;
        Ok(abil_info(f, 13, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        const HEAL: i32 = 96;
        let src = sim.f;
        st_of(sim, c).lumi_src = src;
        let form = if sim.status_active(c, STANDARD_KEY) { Form::Standard } else { Form::Super };
        sim.add_task((c, At(src), form), |sim, &(c, At(src), form)| summon(sim, c, src, form), 92);
        sim.queue_char_task(
            c,
            c,
            |sim, &c| {
                let lvl = sim.chars[c].talent_burst() as usize;
                let amount = lit(t::BURST_INITIAL_FLAT[lvl]) + sim.char_total_def(c, false) * t::BURST_INITIAL_DEF[lvl];
                for i in 0..sim.chars.len() {
                    sim.heal(c, i, amount);
                }
            },
            HEAL,
        );
        for i in 0..12 {
            sim.queue_char_task(
                c,
                c,
                |sim, &c| {
                    let lvl = sim.chars[c].talent_burst() as usize;
                    let amount = lit(t::BURST_TICK_FLAT[lvl]) + sim.char_total_def(c, false) * t::BURST_TICK_DEF[lvl];
                    sim.heal(c, sim.player.active, amount);
                },
                HEAL + 60 + 59 * i,
            );
        }
        sim.set_cd(c, Action::Burst, 15 * 60);
        sim.consume_energy(c, 4);
        use Action::*;
        let f = table(151, &[(Attack, 147), (Skill, 95), (Dash, 98), (Jump, 99), (Walk, 119), (Swap, 97)]);
        Ok(abil_info(f, 95, AnimState::Burst))
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if a == Action::Skill && sim.status_active(c, RECAST_KEY) {
            return (true, Failure::None);
        }
        sim.default_action_ready(c, a, p)
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" => 13,
            "yelan-n0" => 5,
            _ => 0,
        }
    }
}
