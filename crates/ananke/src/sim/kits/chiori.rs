//! Chiori (geo, sword): her dolls strike near the character on the field, and a construct or another geo character gives a second one.

use std::collections::BTreeMap;

use super::{abil_info, attack_info, hit, melee_hit, normal_cancel, one_stat, pt, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackInfo, AttackPattern, Pos, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::geom::{Point, offset_point};
use crate::sim::mods::Mod;
use crate::sim::tables::{chiori as t, icd};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, StrikeType, TargetKind, st, tag, total_def};
use crate::sim::{Sim, SimResult};

pub struct Chiori;

#[derive(Clone)]
struct State {
    /// The strikes left in "Seize the Moment".
    strikes: i32,
    /// The dolls of the skill, by the frame they came at.
    doll: i32,
    second_doll: i32,
    /// Looks for a construct to call the second doll.
    lookout: i32,
    /// The time in which her burst calls simplified dolls.
    burst: i32,
    /// The simplified dolls her fourth constellation can still call.
    kinus: i32,
    /// The follow-up of the last skill has already happened.
    followed: bool,
}

crate::canon_struct!(State { strikes, kinus, followed } time { doll, second_doll, lookout, burst });

const WINDOW_KEY: &str = "chiori-a1-window";
const SEIZE_KEY: &str = "chiori-seize-the-moment";
const SEIZE_ICD_KEY: &str = "chiori-seize-the-moment-icd";
const C4_KEY: &str = "chiori-c4";
const C4_LOCKOUT_KEY: &str = "chiori-c4-lockout";
const C4_ICD_KEY: &str = "chiori-c4-icd";
const PARTICLE_ICD_KEY: &str = "chiori-particle-icd";

const NEVER: i32 = i32::MIN / 2;
const DOLL_LIFE: i32 = 1050;
const DOLL_EVERY: i32 = 216;
const LOOK_EVERY: i32 = 30;
const KINU_LIFE: i32 = 180;
const KINU_EVERY: i32 = 30;
const FIRST_STRIKE: i32 = 36;
const KINU_SHARE: f64 = 1.7;

const ATTACK_HITMARKS: [&[i32]; 4] = [&[17], &[16], &[24, 32], &[37]];

fn attack_frames() -> [Frames; 4] {
    let to_attack = |f, n| set(f, Action::Attack, n);
    [to_attack(normal_cancel(17, 22), 19), to_attack(normal_cancel(16, 33), 22), to_attack(normal_cancel(32, 42), 41), normal_cancel(37, 59)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 50.0;
    ch.normal_hit_num = 4;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.body = super::body("chiori");
    ch.state = Box::new(State { strikes: 0, doll: NEVER, second_doll: NEVER, lookout: NEVER, burst: NEVER, kinus: 0, followed: false });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

/// Queues a hit that also scales with her defense, with the stats of this moment.
fn queue_with_def(sim: &mut Sim, c: usize, mut ai: AttackInfo, def: f64, ap: AttackPattern, delay: i32, particle: bool) {
    let snap = sim.snapshot(c, &mut ai);
    ai.flat_dmg = total_def(&snap.stats) * def;
    let cbs = if particle { vec![cb(c, particles)] } else { vec![] };
    sim.queue_attack_with_snap(ai, snap, ap, delay, cbs);
}

fn skill_hit(c: usize, abil: &str, mult: f64) -> AttackInfo {
    let mut ai = hit(c, abil, tag::ELEMENTAL_ART, Element::Geo, mult);
    ai.icd_tag = icd::TAG_CHIORI_SKILL;
    ai.icd_group = icd::GROUP_CHIORI_SKILL;
    ai.strike_type = StrikeType::Blunt;
    ai
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 180, true);
        let n = if sim.roll("chiori-particles", 0.2) { 2.0 } else { 1.0 };
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("chiori", n, Element::Geo, d);
    }
}

/// A doll near `at` strikes the primary enemy if it is close enough.
fn doll_strikes(sim: &mut Sim, c: usize, abil: &str, share: f64, at: Point, particle: bool) -> bool {
    let lvl = sim.chars[c].talent_skill() as usize;
    let reach = if sim.chars[c].cons >= 1 { 27.0 } else { 12.0 };
    let near = sim.combat.circle_on_target(Pos::Point(at), None, reach);
    let primary = sim.combat.primary_target();
    if !sim.combat.base(primary).is_some_and(|t| t.within(&near)) {
        return false;
    }
    let ap = sim.combat.circle_on_target(Pos::Target(primary), None, 1.2);
    queue_with_def(sim, c, skill_hit(c, abil, t::TURRET_ATK_SCALING[lvl] * share), t::TURRET_DEF_SCALING[lvl] * share, ap, 0, particle);
    true
}

fn beside_player(sim: &Sim, offset: Point) -> Point {
    let p = &sim.combat.player;
    offset_point(p.pos(), offset, p.direction)
}

/// Calls a doll of the skill; the second one is its own doll that lives beside the first.
fn call_doll(sim: &mut Sim, c: usize, second: bool) {
    let (f, at) = (sim.f, beside_player(sim, pt(1.2, -0.3)));
    let s = st_of(sim, c);
    *if second { &mut s.second_doll } else { &mut s.doll } = f;
    sim.add_task((c, second, At(f), at), doll_tick, if second { 72 } else { FIRST_STRIKE });
}

fn doll_tick(sim: &mut Sim, &(c, second, At(src), at): &(usize, bool, At, Point)) {
    let s = st_of(sim, c);
    if (if second { s.second_doll } else { s.doll }) != src || sim.f >= src + DOLL_LIFE {
        return;
    }
    let strike = |sim: &mut Sim, &(c, second, at): &(usize, bool, Point)| {
        let abil = if second { "Fluttering Hasode (Tamato - Construct)" } else { "Fluttering Hasode (Tamato)" };
        doll_strikes(sim, c, abil, 1.0, at, true);
    };
    sim.add_task((c, second, at), strike, 5);
    sim.add_task((c, second, At(src), at), doll_tick, DOLL_EVERY);
}

/// While the doll is here, the first construct calls the second one.
fn look_for_construct(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    let f = sim.f;
    let s = st_of(sim, c);
    if s.lookout != src || f >= src + DOLL_LIFE {
        return;
    }
    let has_second = f < s.second_doll + DOLL_LIFE;
    if !has_second && !sim.constructs.is_empty() {
        call_doll(sim, c, true);
        st_of(sim, c).lookout = NEVER;
        return;
    }
    sim.add_task((c, At(src)), look_for_construct, LOOK_EVERY);
}

/// Calls a simplified doll, which leaves after its strike. gcsim puts it at a random place near the player, which is
/// always much closer than the doll can reach with these constellations.
fn call_kinu(sim: &mut Sim, c: usize) {
    let (f, at) = (sim.f, beside_player(sim, pt(0.0, 0.0)));
    sim.add_task((c, At(f), at), kinu_tick, FIRST_STRIKE + 5);
}

fn kinu_tick(sim: &mut Sim, &(c, At(src), at): &(usize, At, Point)) {
    if !doll_strikes(sim, c, "Fluttering Hasode (Kinu)", KINU_SHARE, at, false) && sim.f - 5 + KINU_EVERY < src + KINU_LIFE {
        sim.add_task((c, At(src), at), kinu_tick, KINU_EVERY);
    }
}

fn a4(sim: &mut Sim, c: usize) {
    sim.add_mod(c, Mod::stat_const("chiori-a4", 1200, Some(st::GEOP), one_stat(st::GEOP, 0.2)).hitlag());
}

/// A follow-up of the skill: the second press or her own normal attack.
fn follow_up(sim: &mut Sim, c: usize, seize: bool) {
    st_of(sim, c).followed = true;
    sim.delete_mod(c, WINDOW_KEY);
    let cons = sim.chars[c].cons;
    if cons >= 4 && !sim.status_active(c, C4_LOCKOUT_KEY) {
        sim.add_status(c, C4_LOCKOUT_KEY, 900, true);
        st_of(sim, c).kinus = 3;
        sim.delete_mod(c, C4_ICD_KEY);
        sim.add_status(c, C4_KEY, 480, false);
    }
    if cons >= 6 {
        sim.reduce_action_cooldown(c, Action::Skill, 720);
    }
    if seize {
        sim.add_status(c, SEIZE_KEY, 480, true);
        st_of(sim, c).strikes = 2;
    } else {
        sim.infuse_weapon(c, "chiori-tailoring", Element::Geo, 300, &[tag::NORMAL, tag::EXTRA, tag::PLUNGE]);
    }
}

fn follow_with_attack(sim: &mut Sim, c: usize) {
    if sim.status_active(c, WINDOW_KEY) {
        follow_up(sim, c, false);
    }
}

fn open_window(sim: &mut Sim, &(c, dur): &(usize, i32)) {
    sim.add_status(c, WINDOW_KEY, dur, true);
    st_of(sim, c).followed = false;
    let over = |sim: &mut Sim, &c: &usize| {
        if !st_of(sim, c).followed {
            follow_up(sim, c, false);
        }
    };
    sim.queue_char_task(c, c, over, dur);
}

/// C2: three simplified dolls after the burst.
fn c2(sim: &mut Sim, &(c, At(src), left): &(usize, At, i32)) {
    if st_of(sim, c).burst != src {
        return;
    }
    call_kinu(sim, c);
    if left > 1 {
        sim.queue_char_task(c, (c, At(src), left - 1), c2, 180);
    }
}

fn on_damage(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Damage { atk, target, .. } = a else { return };
    if atk.info.actor != sim.player.active || !matches!(atk.info.attack_tag, tag::NORMAL | tag::EXTRA | tag::PLUNGE) {
        return;
    }
    let near = sim.circle_on_player(None, 30.0);
    if sim.status_active(c, SEIZE_KEY) && !sim.status_active(c, SEIZE_ICD_KEY) && sim.combat.base(*target).is_some_and(|t| t.within(&near)) {
        sim.add_status(c, SEIZE_ICD_KEY, 120, true);
        let lvl = sim.chars[c].talent_skill() as usize;
        let mut ai = skill_hit(c, "Fluttering Hasode (Seize the Moment)", t::THRUST_ATK_SCALING[lvl]);
        ai.strike_type = StrikeType::Slash;
        let ap = sim.combat.circle_on_target(Pos::Target(*target), None, 2.5);
        queue_with_def(sim, c, ai, t::THRUST_DEF_SCALING[lvl], ap, 1, false);
        let s = st_of(sim, c);
        s.strikes -= 1;
        if s.strikes == 0 {
            sim.delete_mod(c, SEIZE_KEY);
        }
    }
    if sim.status_active(c, C4_KEY) && !sim.status_active(c, C4_ICD_KEY) {
        sim.add_status(c, C4_ICD_KEY, 60, true);
        call_kinu(sim, c);
        let s = st_of(sim, c);
        s.kinus -= 1;
        if s.kinus == 0 {
            sim.delete_mod(c, C4_KEY);
        }
    }
}

impl Kit for Chiori {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension >= 1 {
            sim.subscribe(Ev::EnemyDamage, SEIZE_KEY, c, on_damage);
        }
        if sim.chars[c].ascension >= 4 {
            sim.subscribe(Ev::ConstructSpawned, "chiori-a4", c, |sim, _, &c| a4(sim, c));
        }
        Ok(())
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if a == Action::Skill && sim.status_active(c, WINDOW_KEY) {
            return (true, Failure::None);
        }
        sim.default_action_ready(c, a, p)
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let ap = match n {
            0 => sim.circle_on_player(Some(pt(0.0, 0.5)), 1.6),
            1 => sim.circle_on_player(Some(pt(0.0, 0.6)), 1.8),
            2 => sim.box_on_player(Some(pt(0.0, -0.6)), 1.8, 3.6),
            _ => sim.circle_on_player(Some(pt(0.0, 0.9)), 2.8),
        };
        let def = if sim.chars[c].cons >= 6 { 2.35 } else { 0.0 };
        for (i, &h) in ATTACK_HITMARKS[n].iter().enumerate() {
            let halt = if i > 0 { 0.0 } else { [0.03, 0.03, 0.06, 0.0][n] };
            let mut ai = melee_hit(c, n, StrikeType::Slash, t::ATTACK[n][i][sim.chars[c].talent_attack() as usize], halt);
            ai.can_be_defense_halted = i == 0;
            if n == 3 {
                ai.hitlag_factor = 0.05;
            }
            sim.add_task((c, ai, def, ap.clone()), |sim, (c, ai, def, ap)| queue_with_def(sim, *c, ai.clone(), *def, ap.clone(), 0, false), h);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n][ATTACK_HITMARKS[n].len() - 1]);
        sim.chars[c].advance_normal_index();
        follow_with_attack(sim, c);
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        for (i, (h, halt, y, r)) in [(25, 0.0, 1.4, 2.3), (26, 0.06, 1.6, 2.4)].into_iter().enumerate() {
            let mut ai = melee_hit(c, i, StrikeType::Slash, t::CHARGE[i][sim.chars[c].talent_attack() as usize], halt);
            ai.abil = format!("Charge {i}").into();
            ai.attack_tag = tag::EXTRA;
            ai.can_be_defense_halted = i == 1;
            let ap = sim.circle_on_player(Some(pt(0.0, y)), r);
            sim.queue_attack(ai, ap, h, h, vec![]);
        }
        use Action::*;
        Ok(abil_info(table(44, &[(Attack, 39), (Skill, 39), (Burst, 39), (Dash, 26), (Jump, 26), (Swap, 26)]), 26, AnimState::ChargeAttack))
    }

    /// After the held skill she is in the air.
    fn low_plunge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let last = &sim.player.last_action;
        if last.typ != Action::Skill || last.param.get("hold").copied().unwrap_or(0) < 1 {
            return Err("low_plunge can only be used after hold skill".into());
        }
        follow_with_attack(sim, c);
        let mut ai = hit(c, "Low Plunge Attack", tag::PLUNGE, Element::Physical, t::LOW_PLUNGE[sim.chars[c].talent_attack() as usize]);
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 100.0;
        let ap = sim.circle_on_player(Some(pt(0.0, 1.0)), 3.0);
        sim.queue_attack(ai, ap, 41, 41, vec![]);
        use Action::*;
        Ok(abil_info(table(69, &[(Attack, 54), (Skill, 53), (Burst, 54), (Dash, 44), (Swap, 56)]), 44, AnimState::PlungeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        if sim.status_active(c, WINDOW_KEY) {
            // the second press gives the field to the next character
            follow_up(sim, c, true);
            let next = (c + 1) % sim.chars.len();
            let leave = |sim: &mut Sim, &next: &usize| {
                let _ = sim.exec(Action::Swap, next, &Params::new());
            };
            sim.add_task(next, leave, 1);
            let d = sim.player.swap_delay;
            return Ok(ActionInfo::new(d, |_, _, &d| d, d, d, AnimState::Skill));
        }
        let hold = p.get("hold").copied().unwrap_or(0) >= 1;
        let (hitmark, start, window, f, queue) = if hold {
            (37, 34, (42, 77), table(88, &[(LowPlunge, 52), (Skill, 44), (Walk, 86), (Swap, 87)]), 44)
        } else {
            (21, 19, (26, 78), table(51, &[(Attack, 42), (Skill, 30), (Burst, 43), (Dash, 42), (Jump, 42), (Swap, 49)]), 30)
        };
        let sweep = |sim: &mut Sim, &c: &usize| {
            let lvl = sim.chars[c].talent_skill() as usize;
            let mut ai = skill_hit(c, "Fluttering Hasode (Upward Sweep)", t::THRUST_ATK_SCALING[lvl]);
            ai.poise_dmg = 50.0;
            let ap = sim.box_on_player(None, 5.5, 3.5);
            queue_with_def(sim, c, ai, t::THRUST_DEF_SCALING[lvl], ap, 0, false);
        };
        sim.add_task(c, sweep, hitmark);
        sim.set_cd_with_delay(c, Skill, 960, start);
        if sim.chars[c].ascension >= 1 {
            sim.queue_char_task(c, (c, window.1), open_window, window.0);
        }
        let dolls = |sim: &mut Sim, &c: &usize| {
            call_doll(sim, c, false);
            if sim.chars[c].cons >= 1 && sim.chars.iter().filter(|x| x.element == Element::Geo).count() > 1 {
                call_doll(sim, c, true);
                if sim.chars[c].ascension >= 4 {
                    a4(sim, c);
                }
            } else {
                let f = sim.f;
                st_of(sim, c).lookout = f;
                look_for_construct(sim, &(c, At(f)));
            }
        };
        sim.add_task(c, dolls, start);
        Ok(abil_info(f, queue, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let cut = |sim: &mut Sim, &c: &usize| {
            let lvl = sim.chars[c].talent_burst() as usize;
            let mut ai = hit(c, "Hiyoku: Twin Blades", tag::ELEMENTAL_BURST, Element::Geo, t::BURST_ATK_SCALING[lvl]);
            ai.strike_type = StrikeType::Blunt;
            ai.poise_dmg = 200.0;
            ai.durability = 50.0;
            if sim.chars[c].cons >= 2 {
                let f = sim.f;
                st_of(sim, c).burst = f;
                sim.queue_char_task(c, (c, At(f), 3), c2, 180);
            }
            let ap = sim.circle_on_player(None, 12.0);
            queue_with_def(sim, c, ai, t::BURST_DEF_SCALING[lvl], ap, 1, false);
        };
        sim.add_task(c, cut, 91);
        sim.consume_energy(c, 10);
        sim.set_cd(c, Action::Burst, 810);
        Ok(abil_info(table(101, &[(Action::Skill, 100), (Action::Dash, 100), (Action::Swap, 99)]), 99, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        match k {
            "xingqiu-n0" => 11,
            "yelan-n0" => 3,
            _ => 0,
        }
    }
}
