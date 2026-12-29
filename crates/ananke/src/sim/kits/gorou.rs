//! Gorou (geo, bow): his banner, and after the burst the character on the field, strengthens defence and geo.

use std::collections::BTreeMap;

use super::navia::PULL;
use super::{PLAYER, abil_info, attack_info, hit, normal_cancel, one_stat, pt, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackPattern, Pos, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::shield::ShieldType;
use crate::sim::tables::{gorou as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag, total_def};
use crate::sim::{Sim, SimResult};
use crate::num::Num;

pub struct Gorou;

#[derive(Clone, Default)]
struct State {
    banner: Option<AttackPattern>,
    /// Seconds that C2 has added to this burst.
    longer: i32,
    /// Defence that the healing of C4 counts from.
    heal_def: Num,
    /// When the field that gives the bonuses and the burst were started; an older chain stops.
    field_src: i32,
    burst_src: i32,
    c1_ready: i32,
}

crate::canon_struct!(State { banner, longer, heal_def } time { field_src, burst_src } until { c1_ready });

const BANNER_KEY: &str = "gorou-e-warbanner";
const GLORY_KEY: &str = "gorou-q-glory";
const C6_KEY: &str = "gorou-c6";
const PARTICLE_ICD_KEY: &str = "gorou-particle-icd";
const REACH: f64 = 8.0;

const ATTACK_HITMARKS: [i32; 4] = [17, 12, 27, 31];

fn attack_frames() -> [Frames; 4] {
    [normal_cancel(17, 21), normal_cancel(12, 26), normal_cancel(27, 43), normal_cancel(31, 55)]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 80.0;
    ch.normal_hit_num = 4;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.body = super::body("gorou");
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn geo_characters(sim: &Sim) -> usize {
    sim.chars.iter().filter(|c| c.element == Element::Geo).count()
}

/// A4: a share of his defence on top of the skill or the burst.
fn a4(sim: &Sim, c: usize, share: f64) -> Num {
    if sim.chars[c].ascension >= 4 { sim.char_total_def(c, false) * share } else { crate::num::num(0.0) }
}

/// The active character in the field gets the bonuses for two seconds.
fn field(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    let (banner, glory) = (sim.status_duration(BANNER_KEY) > 0, sim.status_duration(GLORY_KEY) > 0);
    let s = sim.kit_state_ref::<State>(c);
    // the chain ends for good when the character has left the banner, as in gcsim
    if s.field_src != src || !banner && !glory || !glory && !s.banner.as_ref().is_some_and(|a| sim.combat.player.within(a)) {
        return;
    }
    let mut bonus = one_stat(st::DEF, t::SKILL_DEF_BONUS[sim.chars[c].talent_skill() as usize]);
    if geo_characters(sim) > 2 {
        bonus[st::GEOP] = crate::num::num(0.15);
    }
    sim.add_mod(sim.player.active, Mod::stat_const("gorou-e-defbuff", 120, None, bonus).hitlag());
    sim.add_task((c, At(src)), field, 18);
}

fn start_field(sim: &mut Sim, c: usize) {
    let f = sim.f;
    st_of(sim, c).field_src = f;
    sim.add_task((c, At(f)), field, 17);
}

/// C6: the geo damage of the party gets critical damage by the number of geo characters.
fn c6_bonus(sim: &Sim) -> f64 {
    [0.1, 0.2, 0.4][geo_characters(sim).clamp(1, 3) - 1]
}

fn c6(sim: &mut Sim, c: usize) {
    if sim.chars[c].cons < 6 {
        return;
    }
    for i in 0..sim.chars.len() {
        let m = Mod::attack(C6_KEY, 720, (), |sim, a, _, _| (a.info.element == Element::Geo).then(|| one_stat(st::CD, c6_bonus(sim))));
        sim.add_mod(i, m.hitlag());
    }
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 12, true);
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("gorou", 2.0, Element::Geo, d);
    }
}

fn plant(sim: &mut Sim, &c: &usize) {
    let mut ai = hit(c, "Inuzaka All-Round Defense", tag::ELEMENTAL_ART, Element::Geo, t::SKILL[sim.chars[c].talent_skill() as usize]);
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = 80.0;
    ai.flat_dmg = a4(sim, c, 1.56);
    let area = sim.circle_on_player(Some(pt(0.0, 2.0)), REACH);
    let ap = sim.combat.circle_on_target(Pos::Point(area.shape.pos()), None, 5.0);
    st_of(sim, c).banner = Some(area);
    sim.queue_attack(ai, ap, 0, 0, vec![cb(c, particles)]);
    // no banner while the burst lasts
    if sim.status_duration(GLORY_KEY) == 0 {
        start_field(sim, c);
        sim.add_global_status(BANNER_KEY, 600);
    }
    c6(sim, c);
}

fn glory(sim: &mut Sim, &c: &usize) {
    let mut ai = hit(c, "Juuga: Forward Unto Victory", tag::ELEMENTAL_BURST, Element::Geo, t::BURST[sim.chars[c].talent_burst() as usize]);
    ai.strike_type = StrikeType::Blunt;
    ai.poise_dmg = 40.0;
    ai.use_def = true;
    ai.flat_dmg = a4(sim, c, 0.156);
    let ap = sim.circle_on_player(None, 5.0);
    sim.queue_attack(ai, ap, 0, 0, vec![]);
    start_field(sim, c);
    sim.status.remove(BANNER_KEY);
    sim.add_global_status(GLORY_KEY, 540);
    let f = sim.f;
    st_of(sim, c).burst_src = f;
    sim.add_task((c, At(f)), collapse, 90);
    if sim.chars[c].ascension >= 1 {
        for i in 0..sim.chars.len() {
            sim.add_mod(i, Mod::stat_const("gorou-a1", 720, Some(st::DEFP), one_stat(st::DEFP, 0.25)).hitlag());
        }
    }
    if sim.chars[c].cons >= 4 && geo_characters(sim) > 1 {
        st_of(sim, c).heal_def = total_def(&sim.char_stats(c));
        sim.add_task((c, At(f)), heal, 90);
    }
    c6(sim, c);
}

/// Every second and a half the burst strikes an enemy and pulls a shard to the character on the field.
fn collapse(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    if st_of(sim, c).burst_src != src || sim.status_duration(GLORY_KEY) == 0 {
        return;
    }
    let mut ai = hit(c, "Crystal Collapse", tag::ELEMENTAL_BURST, Element::Geo, t::BURST_TICK[sim.chars[c].talent_burst() as usize]);
    ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
    ai.use_def = true;
    ai.flat_dmg = a4(sim, c, 0.156);
    if let Some(e) = sim.combat.closest_enemy_within(&sim.circle_on_player(None, REACH)) {
        let ap = sim.combat.circle_on_target(Pos::Target(TargetRef::Enemy(e)), None, 3.5);
        sim.queue_attack(ai, ap, 0, 1, vec![]);
    }
    let ready = sim.f + PULL;
    if let Some(i) = sim.shards.iter().position(|s| s.is_ready(ready)) {
        let shard = sim.shards.remove(i);
        sim.add_task(shard, |sim, s| sim.shield_of_shard(s), PULL);
    }
    sim.add_task((c, At(src)), collapse, 90);
}

/// C4: with two geo characters the burst heals the character on the field.
fn heal(sim: &mut Sim, &(c, At(src)): &(usize, At)) {
    if st_of(sim, c).burst_src != src || sim.status_duration(GLORY_KEY) == 0 {
        return;
    }
    let amount = st_of(sim, c).heal_def * 0.5;
    let bonus = sim.char_stat(c, st::HEAL);
    sim.heal_with(c, sim.player.active, amount, bonus);
    sim.add_task((c, At(src)), heal, 90);
}

/// C2: a shard picked up, or lunar crystallize of the active character, makes the burst a second longer, three times at most.
fn c2(sim: &mut Sim, c: usize) {
    if sim.status_duration(GLORY_KEY) > 0 && st_of(sim, c).longer < 3 {
        st_of(sim, c).longer += 1;
        *sim.status.get_mut(GLORY_KEY).expect("the burst") += 60;
    }
}

/// C1: geo damage of the others in the field makes the skill ready two seconds sooner, once in ten seconds.
fn c1(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Damage { target, atk, amount } = a else { return };
    let (banner, glory) = (sim.status_duration(BANNER_KEY) > 0, sim.status_duration(GLORY_KEY) > 0);
    if !banner && !glory || atk.info.actor == c || atk.info.element != Element::Geo || *amount == 0.0 || st_of(sim, c).c1_ready > sim.f {
        return;
    }
    let area = if banner { st_of(sim, c).banner.clone().expect("a banner") } else { sim.circle_on_player(None, REACH) };
    if sim.combat.base(*target).is_some_and(|b| b.within(&area)) {
        st_of(sim, c).c1_ready = sim.f + 600;
        sim.reduce_action_cooldown(c, Action::Skill, 120);
    }
}

impl Kit for Gorou {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].cons >= 1 {
            sim.subscribe(Ev::EnemyDamage, "gorou-c1", c, c1);
        }
        if sim.chars[c].cons >= 2 {
            sim.subscribe(Ev::LunarCrystallize, "gorou-c2", c, |sim, a, &c| {
                if matches!(a, Args::Hit { target: TargetRef::Enemy(_), atk } if atk.info.actor == sim.player.active) {
                    c2(sim, c);
                }
            });
            sim.subscribe(Ev::Shielded, "gorou-c2", c, |sim, a, &c| {
                if matches!(a, Args::Shield(s) if s.typ == ShieldType::Crystallize) {
                    c2(sim, c);
                }
            });
        }
        if sim.chars[c].cons >= 6 {
            sim.subscribe(Ev::SpecialReactionAttack, "gorou-c6-on-lunar-crystallize", (), |sim, a, _| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.element == Element::Geo && sim.status_active(atk.info.actor, C6_KEY) {
                    atk.snapshot.stats[st::CD] += c6_bonus(sim);
                }
            });
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let h = ATTACK_HITMARKS[n];
        let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Physical, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
        ai.strike_type = StrikeType::Pierce;
        let ap = sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -0.5)), 0.1, 1.0);
        sim.queue_attack(ai, ap, h, h + p.get("travel").copied().unwrap_or(10) as i32, vec![]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn aimed(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_attack() as usize;
        let (abil, ele, mult, h, len) = match p.get("hold").copied().unwrap_or(1) {
            0 => ("Aimed Shot", Element::Physical, t::AIM[lvl], 15, 23),
            1 => ("Fully-Charged Aimed Shot", Element::Geo, t::FULLAIM[lvl], 86, 94),
            h => return Err(format!("invalid hold param supplied, got {h}")),
        };
        let mut ai = hit(c, abil, tag::EXTRA, ele, mult);
        ai.strike_type = StrikeType::Pierce;
        ai.hit_weak_point = p.get("weakspot") == Some(&1);
        ai.hitlag_halt_frames = 7.2;
        ai.hitlag_on_headshot_only = true;
        ai.is_deployable = true;
        let ap = sim.combat.box_hit(PLAYER, sim.primary(), Some(pt(0.0, -0.5)), 0.1, 1.0);
        sim.queue_attack(ai, ap, h, h + p.get("travel").copied().unwrap_or(10) as i32, vec![]);
        Ok(abil_info(table(len, &[(Action::Dash, h), (Action::Jump, h)]), h, AnimState::Aim))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.add_task(c, plant, 34);
        sim.set_cd_with_delay(c, Action::Skill, 600, 32);
        use Action::*;
        Ok(abil_info(table(47, &[(Dash, 33), (Jump, 33), (Swap, 46)]), 33, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.add_task(c, glory, 31);
        st_of(sim, c).longer = 0;
        sim.set_cd(c, Action::Burst, 1200);
        sim.consume_energy(c, 7);
        use Action::*;
        Ok(abil_info(table(56, &[(Attack, 53), (Dash, 42), (Jump, 43), (Swap, 55)]), 42, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 11 } else { 0 }
    }
}
