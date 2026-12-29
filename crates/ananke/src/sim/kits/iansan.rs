//! Iansan (electro, spear): while her burst lasts, the character on the field has more ATK, and the more points of
//! nightsoul she has, the more. Points come back from her passives and from the way the character covers.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, set, table};
use crate::num::{Num, num};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::cb;
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::{Kind, Mod, stat_fn};
use crate::sim::tables::{iansan as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag, total_atk};
use crate::sim::{Sim, SimResult};

pub struct Iansan;

#[derive(Clone, Default)]
struct State {
    /// The blessing and the burst that run now, by the frame they began (−1 — none).
    blessing: i32,
    burst: i32,
    /// ATK the burst gives now.
    bonus: Num,
    /// How far the characters went since points came back the last time.
    way: f64,
    /// The skill has yet to hit someone, and the charged attack, to give A1.
    particles: bool,
    a1_waits: bool,
    /// A1 gives more points next time.
    a1_more: bool,
    /// Points that did not fit.
    overflow: f64,
    /// Points spent towards C1.
    c1: f64,
    /// C4: someone has already used a burst, and how many times it still gives points.
    c4_used: bool,
    c4: i32,
}

crate::canon_struct!(State { bonus, way, particles, a1_waits, a1_more, overflow, c1, c4_used, c4 } time { blessing, burst });

const FAST_KEY: &str = "fast-skill";
const A1_KEY: &str = "precise-movement";
const A1_ICD_KEY: &str = "precise-movement-icd";
const A4_KEY: &str = "warming-up";
const A4_ICD_KEY: &str = "warming-up-icd";
const BURST_KEY: &str = "iansan-burst";
const C1_ICD_KEY: &str = "iansan-c1-icd";

const MAX_POINTS: f64 = 54.0;
const SKILL_HITMARK: i32 = 9;
const CHARGE_HITMARK: i32 = 21;
const SWIFT_HITMARK: i32 = 25;
const BURST_HITMARK: i32 = 38;

fn attack_frames() -> [Frames; 3] {
    let f = |hit, all, attack, charge| set(set(normal_cancel(hit, all), Action::Attack, attack), Action::Charge, charge);
    [f(14, 27, 21, 21), f(7, 31, 25, 25), f(22, 55, 53, 55)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 70.0;
    ch.normal_hit_num = 3;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("iansan");
    ch.state = Box::new(State { blessing: -1, burst: -1, ..Default::default() });
    Ok(())
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

// --- the blessing ---

fn enter(sim: &mut Sim, c: usize, points: f64) {
    let src = sim.f;
    st_of(sim, c).blessing = src;
    sim.enter_blessing(c, points, 16 * 60);
    sim.queue_char_task(c, (c, At(src)), burn, 6);
}

fn exit(sim: &mut Sim, c: usize) {
    let s = st_of(sim, c);
    (s.blessing, s.burst) = (-1, -1);
    sim.exit_blessing(c);
    sim.clear_nightsoul(c);
    sim.delete_mod(c, BURST_KEY);
    sim.delete_mod(c, A1_KEY);
}

/// Spends points; without them the blessing ends.
fn spend(sim: &mut Sim, c: usize, points: f64) {
    sim.change_nightsoul(c, -points, MAX_POINTS);
    if sim.chars[c].cons >= 1 && !sim.status_active(c, C1_ICD_KEY) {
        st_of(sim, c).c1 += points;
        if st_of(sim, c).c1 >= 6.0 {
            sim.add_energy(c, "iansan-c1", 15.0);
            sim.add_status(c, C1_ICD_KEY, 18 * 60, true);
            st_of(sim, c).c1 = 0.0;
        }
    }
    if sim.nightsoul(c) <= 0.2 {
        exit(sim, c);
    }
}

fn burn(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    if state(sim, c).blessing != src {
        return;
    }
    spend(sim, c, 0.6);
    if sim.nightsoul(c) > 0.2 {
        sim.queue_char_task(c, (c, At(src)), burn, 6);
    }
}

// --- passives ---

fn a1_buff(sim: &mut Sim, c: usize) {
    sim.add_mod(c, Mod::stat_const(A1_KEY, 15 * 60, None, one_stat(st::ATKP, 0.2)).hitlag());
}

/// A1: whoever is on the field gains or spends points of nightsoul, she gets more of them next time.
fn a1_notice(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Nightsoul { char, .. } = *a else { return };
    if char == sim.player.active && sim.status_active(c, A1_KEY) && !sim.status_active(c, A1_ICD_KEY) {
        sim.add_status(c, A1_ICD_KEY, 168, true);
        st_of(sim, c).a1_more = true;
    }
}

fn a1_points(sim: &mut Sim, c: usize) -> f64 {
    if sim.chars[c].ascension < 1 || !sim.status_active(c, A1_KEY) {
        return 0.0;
    }
    if std::mem::take(&mut st_of(sim, c).a1_more) { 4.0 } else { 1.0 }
}

fn a4_heal(sim: &mut Sim, c: usize) {
    if sim.status_active(c, A4_KEY) && !sim.status_active(c, A4_ICD_KEY) {
        let hp = sim.char_total_atk(c) * 0.6;
        let to = sim.player.active;
        sim.heal(c, to, hp);
        sim.add_status(c, A4_ICD_KEY, 168, true);
    }
}

fn c4_points(sim: &mut Sim, c: usize) -> f64 {
    if sim.chars[c].cons < 4 {
        return 0.0;
    }
    let s = st_of(sim, c);
    let more = if s.c4 > 0 { 4.0 } else { 0.0 };
    s.c4 = (s.c4 - 1).max(0);
    s.overflow * 0.5 + more
}

// --- the burst ---

/// Points come back once a second.
fn restore(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    if state(sim, c).burst != src {
        return;
    }
    if !sim.status_active(c, BURST_KEY) {
        st_of(sim, c).c4 = 0;
        return;
    }
    let way = std::mem::take(&mut st_of(sim, c).way);
    let points = way * 0.67 + a1_points(sim, c) + c4_points(sim, c);
    let over = (sim.nightsoul(c) + points - MAX_POINTS).max(0.0);
    st_of(sim, c).overflow = over;
    if over > 0.0 && sim.chars[c].cons >= 6 {
        let m = Mod::attack("iansan-c6", 180, (), |_, _, _, _| Some(one_stat(st::DMGP, 0.25)));
        sim.add_mod(sim.player.active, m.hitlag());
    }
    if points > 0.0 {
        sim.change_nightsoul(c, points, MAX_POINTS);
    }
    if points >= 1.0 {
        a4_heal(sim, c);
    }
    sim.add_task((c, At(src)), restore, 60);
}

fn update_bonus(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    if state(sim, c).burst != src {
        return;
    }
    if !sim.status_active(c, BURST_KEY) {
        st_of(sim, c).bonus = num(0.0);
        return;
    }
    let points = sim.nightsoul(c);
    let rate = if points < 42.0 { 0.005 * points } else { 0.27 };
    let atk = total_atk(&sim.select_stat(c, true, &[st::BASE_ATK, st::ATKP, st::ATK]));
    let max = t::MAX_A_T_K[sim.chars[c].talent_burst() as usize];
    st_of(sim, c).bonus = (atk * rate).min(max);
    sim.queue_char_task(c, (c, At(src)), update_bonus, 18);
}

/// The charged attack right after the skill.
fn swift(sim: &mut Sim, c: usize) -> ActionInfo {
    sim.delete_mod(c, FAST_KEY);
    let mut ai = hit(c, "Swift Stormflight", tag::EXTRA, Element::Electro, t::SWIFT[sim.chars[c].talent_skill() as usize]);
    ai.additional_tags = vec![tag::NIGHTSOUL];
    ai.icd_group = icd::GROUP_POLE_EXTRA_ATTACK;
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = 120.0;
    ai.ignore_infusion = true;
    ai.hitlag_factor = 0.01;
    ai.hitlag_halt_frames = 3.0;
    let ap = sim.combat.circle_on_target(sim.primary(), Some(pt(0.0, 0.5)), 2.5);
    st_of(sim, c).a1_waits = sim.chars[c].ascension >= 1;
    let a1 = cb(c, |sim, a, &c| {
        if a.target.kind() == TargetKind::Enemy && std::mem::take(&mut st_of(sim, c).a1_waits) {
            a1_buff(sim, c);
        }
    });
    sim.queue_attack(ai, ap, SWIFT_HITMARK, SWIFT_HITMARK, vec![a1]);
    use Action::*;
    abil_info(table(33, &[(Attack, 32), (Burst, 24), (Dash, 30), (Jump, 27), (Swap, 31)]), 24, AnimState::ChargeAttack)
}

impl Kit for Iansan {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        let (asc, cons) = (sim.chars[c].ascension, sim.chars[c].cons);
        for i in 0..sim.chars.len() {
            let amount = stat_fn((c, i), |sim, &(c, i)| {
                (sim.status_active(c, BURST_KEY) && sim.player.active == i).then(|| one_stat(st::ATK, state(sim, c).bonus))
            });
            sim.add_mod(i, Mod::new("iansan-burst-buff", -1, Kind::Stat { stat: Some(st::ATK), extra: true, amount }).hitlag());
        }
        sim.subscribe(Ev::Movement, "iansan-burst-buff", c, |sim, a, &c| {
            let Args::Movement(way) = *a else { return };
            if sim.status_active(c, BURST_KEY) && sim.player.active != c {
                st_of(sim, c).way += way;
            }
        });
        if asc >= 1 {
            sim.subscribe(Ev::NightsoulGenerate, "iansan-a1-generate", c, a1_notice);
            sim.subscribe(Ev::NightsoulConsume, "iansan-a1-consume", c, a1_notice);
        }
        if asc >= 4 {
            sim.subscribe(Ev::NightsoulBurst, "iansan-a4", c, |sim, _, &c| sim.add_status(c, A4_KEY, 600, true));
        }
        if asc >= 1 && cons >= 2 {
            for i in (0..sim.chars.len()).filter(|&i| i != c) {
                let m = Mod::stat("iansan-c2", -1, Some(st::ATKP), c, |sim, &c| sim.status_active(c, A1_KEY).then(|| one_stat(st::ATKP, 0.3)));
                sim.add_stat_mod(i, m);
            }
        }
        if cons >= 4 {
            sim.subscribe(Ev::Burst, "iansan-c4", c, |sim, _, &c| {
                if sim.status_active(c, BURST_KEY) && sim.player.active != c && !state(sim, c).c4_used {
                    let s = st_of(sim, c);
                    (s.c4, s.c4_used) = (2, true);
                }
            });
        }
        Ok(())
    }

    fn action_stam(&self, sim: &Sim, c: usize, a: Action, _p: &Params) -> f64 {
        if a == Action::Charge && sim.status_active(c, FAST_KEY) { 0.0 } else { sim.default_action_stam(c, a) }
    }

    fn next_queue_item_is_valid(&self, sim: &Sim, c: usize, _k: usize, a: Action, _p: &Params) -> KResult<()> {
        if a == Action::Charge && sim.status_active(c, FAST_KEY) { Ok(()) } else { sim.default_next_queue_item_is_valid(c, a) }
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if sim.status_active(c, FAST_KEY) {
            return Ok(swift(sim, c));
        }
        let n = sim.chars[c].normal_counter as usize;
        let (h, halt) = [(14, 0.01), (7, 0.06), (22, 0.0)][n];
        let mut ai = melee_hit(c, n, StrikeType::Slash, t::ATTACK[n][sim.chars[c].talent_attack() as usize], halt);
        ai.can_be_defense_halted = n < 2;
        let ap = match n {
            0 => sim.combat.circle_on_target_fan(PLAYER, Some(pt(0.0, 0.4)), 1.75, 260.0),
            1 => sim.circle_on_player(Some(pt(0.0, 0.5)), 2.0),
            _ => {
                ai.poise_dmg = 59.896;
                ai.strike_type = StrikeType::Blunt;
                sim.box_on_player(Some(pt(0.0, -0.5)), 2.2, 3.0)
            }
        };
        sim.queue_attack(ai, ap, h, h, vec![]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if sim.blessed(c) || sim.status_active(c, FAST_KEY) {
            return Ok(swift(sim, c));
        }
        let mut ai = hit(c, "Charged Attack", tag::EXTRA, Element::Physical, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_EXTRA_ATTACK;
        ai.icd_group = icd::GROUP_POLE_EXTRA_ATTACK;
        ai.strike_type = StrikeType::Spear;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        ai.is_deployable = true;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.8);
        let h = CHARGE_HITMARK;
        sim.queue_attack(ai, ap, h, h, vec![]);
        use Action::*;
        let f = table(55, &[(Attack, 52), (Skill, 51), (Burst, 50), (Dash, h), (Jump, h), (Swap, 49)]);
        Ok(abil_info(f, h, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Thunderbolt Rush", tag::ELEMENTAL_ART, Element::Electro, t::SKILL[sim.chars[c].talent_skill() as usize]);
        ai.additional_tags = vec![tag::NIGHTSOUL];
        ai.strike_type = StrikeType::Spear;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        ai.is_deployable = true;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.8);
        st_of(sim, c).particles = true;
        let particles = cb(c, |sim, a, &c| {
            if a.target.kind() == TargetKind::Enemy && std::mem::take(&mut st_of(sim, c).particles) {
                let d = sim.chars[c].particle_delay;
                sim.queue_particle("iansan", 4.0, Element::Electro, d);
            }
        });
        sim.queue_attack(ai, ap, SKILL_HITMARK, SKILL_HITMARK, vec![particles]);
        sim.add_status(c, FAST_KEY, 300, true);
        sim.add_task(c, |sim, &c| enter(sim, c, MAX_POINTS), 3);
        sim.set_cd(c, Action::Skill, 16 * 60);
        use Action::*;
        Ok(abil_info(table(137, &[(Attack, 32), (Burst, 31), (Dash, 27), (Jump, 32), (Walk, 38), (Swap, 33)]), 27, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "The Three Principles of Power", tag::ELEMENTAL_BURST, Element::Electro, t::BURST[sim.chars[c].talent_burst() as usize]);
        ai.additional_tags = vec![tag::NIGHTSOUL];
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 180.0;
        ai.hitlag_factor = 0.05;
        ai.hitlag_halt_frames = 1.2;
        let ap = sim.circle_on_player(None, 5.0);
        sim.queue_attack(ai, ap, BURST_HITMARK, BURST_HITMARK, vec![]);
        let bless = |sim: &mut Sim, &c: &usize| {
            if sim.blessed(c) {
                sim.change_nightsoul(c, 15.0, MAX_POINTS);
            } else {
                enter(sim, c, 15.0);
            }
        };
        sim.add_task(c, bless, 40);
        let cons = sim.chars[c].cons;
        if cons >= 2 {
            a1_buff(sim, c);
        }
        let src = sim.f;
        let s = st_of(sim, c);
        (s.c4, s.c4_used, s.burst, s.way) = (0, false, src, 0.0);
        sim.add_status(c, BURST_KEY, if cons >= 6 { 900 } else { 720 }, true);
        sim.set_cd(c, Action::Burst, 18 * 60);
        sim.consume_energy(c, 6);
        update_bonus(sim, &(c, At(src)));
        sim.add_task((c, At(src)), restore, 60);
        use Action::*;
        Ok(abil_info(table(45, &[(Attack, 43), (Skill, 42), (Dash, 44), (Jump, 43), (Swap, 41)]), 41, AnimState::Burst))
    }

    fn dash(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if sim.blessed(c) {
            spend(sim, c, 10.0);
        }
        Ok(sim.default_dash(c, p))
    }

    fn jump(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if sim.blessed(c) && sim.current_state() == AnimState::Dash {
            spend(sim, c, 6.0);
        }
        sim.default_jump(c, p)
    }

    fn blessing_ends(&self, sim: &mut Sim, c: usize) {
        exit(sim, c);
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        match fields[0].as_str() {
            "nightsoul" => sim.nightsoul_condition(c, fields),
            _ => Err(format!("invalid character condition: .{}.{}", sim.chars[c].key, fields.join("."))),
        }
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 10 } else { 0 }
    }
}
