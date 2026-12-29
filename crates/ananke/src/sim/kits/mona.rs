//! Mona (hydro, catalyst): her bubble bursts at the first blow, and the omen it leaves strengthens every hit on the enemy.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, abil_info_offset, attack_info, hit, normal_cancel, one_stat, pt, set, table};
use crate::num::{Num, num};
use crate::sim::action::{ActionInfo, Frames, removed_fn};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::{AttackCb, AttackEvent, Pos, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::{self, Kind, Mod, stat_fn};
use crate::sim::tables::{icd, mona as t};
use crate::sim::types::{Action, AnimState, Element, Params, TargetKind, TargetRef, st, tag, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Mona;

#[derive(Clone)]
struct State {
    a4: Num,
    /// Astral glow and the frame of its last stack.
    glow: i32,
    glow_at: i32,
    /// The glow that the last vaporize has taken.
    taken: i32,
    /// How many times the omen on each enemy can still be made longer.
    refreshes: Vec<i32>,
    /// C6: stacks, the frame their clock started at (−1 while it stands) and whether an omen is near.
    c6: i32,
    c6_from: i32,
    omen_near: bool,
}

crate::canon_struct!(State { a4, glow, taken, refreshes, c6, omen_near } time { glow_at, c6_from });

const BUBBLE_KEY: &str = "mona-bubble";
const OMEN_KEY: &str = "omen-debuff";
const REFRESH_ICD_KEY: &str = "mona-omen-refresh-icd";
const GLOW_ICD_KEY: &str = "mona-astral-glow-icd";
const PARTICLE_ICD_KEY: &str = "mona-particle-icd";
const C2_ICD_KEY: &str = "mona-c2-icd";
const C2_READY_KEY: &str = "mona-c2-hexerei-post-burst-ca";
const C6_KEY: &str = "mona-c6";

const ATTACK_HITMARKS: [i32; 4] = [11, 14, 25, 27];

fn attack_frames() -> [Frames; 4] {
    let f = |hit, all, attack| set(normal_cancel(hit, all), Action::Attack, attack);
    [f(11, 29, 18), f(14, 30, 23), f(25, 54, 39), normal_cancel(27, 67)]
}

pub fn new(sim: &mut Sim, c: usize, p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 4;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("mona");
    ch.is_hexerei = super::hexerei(p);
    ch.state = Box::new(State { a4: num(0.0), glow: 0, glow_at: -1, taken: 0, refreshes: vec![], c6: 0, c6_from: -1, omen_near: false });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

/// Her own hexerei gifts need another hexerei character in the party.
fn coven(sim: &Sim, c: usize) -> bool {
    sim.chars[c].is_hexerei && sim.hexerei_count() >= 2
}

/// The enemy is in the bubble or under the omen.
fn marked(sim: &Sim, e: usize) -> bool {
    let enemy = &sim.combat.enemies[e];
    enemy.status_active(BUBBLE_KEY, sim.f) || enemy.status_active(OMEN_KEY, sim.f)
}

// --- the bubble and the omen ---

fn pop(sim: &mut Sim, c: usize, e: usize) {
    let l = sim.chars[c].talent_burst() as usize;
    sim.enemy_delete_status(e, BUBBLE_KEY);
    sim.enemy_add_status(e, OMEN_KEY, (t::OMEN_DURATION[l] * 60.0) as i32, true);
    if sim.chars[c].is_hexerei {
        let all = &mut st_of(sim, c).refreshes;
        all.resize(all.len().max(e + 1), 0);
        all[e] = 4;
    }
    let mut ai = hit(c, "Illusory Bubble (Explosion)", tag::ELEMENTAL_BURST, Element::Hydro, t::EXPLOSION[l]);
    ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
    ai.durability = 50.0;
    let ap = sim.combat.single_target(sim.combat.enemies[e].base.key);
    sim.queue_attack(ai, ap, 1, 1, vec![]);
}

/// Her normal and charged attacks make the omen two seconds longer, four times at most.
fn refresh(sim: &mut Sim, c: usize, e: usize) {
    let (enemy, f) = (&sim.combat.enemies[e], sim.f);
    if !coven(sim, c) || enemy.status_active(REFRESH_ICD_KEY, f) {
        return;
    }
    let Some(until) = mods::find_active(&enemy.mods, OMEN_KEY, f).map(|i| enemy.mods[i].expiry()) else { return };
    let Some(left) = st_of(sim, c).refreshes.get_mut(e).filter(|n| **n > 0) else { return };
    *left -= 1;
    sim.enemy_add_status(e, REFRESH_ICD_KEY, 30, true);
    sim.enemy_add_status(e, OMEN_KEY, until - f + 120, true);
}

fn on_damage(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Damage { target: TargetRef::Enemy(e), atk, .. } = a else { return };
    if atk.info.actor == c && matches!(atk.info.attack_tag, tag::NORMAL | tag::EXTRA) {
        refresh(sim, c, *e);
    }
    let whole = sim.combat.enemies[*e].status_active(BUBBLE_KEY, sim.f);
    // the last hit is her own, when its time is up
    if whole && (atk.info.attack_tag == tag::MONA_BUBBLE_BREAK || !atk.info.no_impulse) {
        pop(sim, c, *e);
    }
}

// --- astral glow ---

fn glow(sim: &mut Sim, _: &AttackCb<'_>, &c: &usize) {
    if !coven(sim, c) || sim.status_active(c, GLOW_ICD_KEY) {
        return;
    }
    sim.add_status(c, GLOW_ICD_KEY, 6, false);
    let f = sim.f;
    let s = st_of(sim, c);
    s.glow = (s.glow + 1).min(3);
    s.glow_at = f;
    let fades = |sim: &mut Sim, &(c, At(from)): &(usize, At)| {
        let s = st_of(sim, c);
        if s.glow_at == from {
            s.glow = 0;
        }
    };
    sim.queue_char_task(c, (c, At(f)), fades, 480);
}

/// Another character's vaporize takes all of it; of several enemies hit at once the first one gets it.
fn glow_init(sim: &mut Sim, c: usize) {
    if !coven(sim, c) {
        return;
    }
    sim.subscribe(Ev::Vaporize, "mona-hexerei-astral-glow", c, |sim, a, &c| {
        if matches!(a, Args::Hit { atk, .. } if atk.info.actor != c) {
            let s = st_of(sim, c);
            s.taken = std::mem::take(&mut s.glow);
        }
    });
    for i in (0..sim.chars.len()).filter(|&i| i != c) {
        let m = Mod::react("mona-hexerei-astral-glow-vaporize", -1, c, |sim, ai, &c| {
            let n = if ai.amped && ai.amp_type == "vaporize" { sim.kit_state_ref::<State>(c).taken } else { 0 };
            num(0.05 * n as f64)
        });
        sim.add_mod(i, m);
    }
}

// --- ascensions ---

/// A phantom for every two seconds of her dash.
fn a1(sim: &mut Sim, &c: &usize) {
    if sim.chars[c].ascension < 1 || sim.player.active != c || sim.current_state() != AnimState::Dash {
        return;
    }
    let near = sim.circle_on_player(None, 15.0);
    if !sim.combat.enemies_within(&near).is_empty() {
        let bursts = |sim: &mut Sim, &c: &usize| {
            let ai = hit(c, "Mirror Reflection of Doom (A1 Explode)", tag::ELEMENTAL_ART, Element::Hydro, 0.5 * t::SKILL[sim.chars[c].talent_skill() as usize]);
            let ap = sim.circle_on_player(None, 5.0);
            sim.queue_attack(ai, ap, 0, 0, vec![]);
        };
        sim.add_task(c, bursts, 120);
    }
    sim.add_task(c, a1, 120);
}

/// Energy recharge gives hydro damage; read once a second.
fn a4(sim: &mut Sim, &c: &usize) {
    let v = sim.non_extra_stat(c, st::ER) * 0.2;
    st_of(sim, c).a4 = v;
    sim.queue_char_task(c, c, a4, 60);
}

// --- constellations ---

/// C1: who hits an enemy under the omen has stronger hydro reactions from the next frame.
fn c1(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Damage { target: TargetRef::Enemy(e), atk, .. } = a else { return };
    if !sim.combat.enemies[*e].status_active(OMEN_KEY, sim.f) {
        return;
    }
    let give = |sim: &mut Sim, &(c, i): &(usize, usize)| {
        let m = Mod::react("mona-c1", 480, (c, i), |sim, ai, &(c, i)| {
            use tag::*;
            let hydro = matches!(
                ai.attack_tag,
                SWIRL_HYDRO | EC | REACTION_LUNAR_CHARGE | DIRECT_LUNAR_CHARGED | REACTION_LUNAR_CRYSTALLIZE | DIRECT_LUNAR_CRYSTALLIZE
            );
            if !hydro && !(ai.amped && ai.amp_type == "vaporize") {
                return num(0.0);
            }
            num(if sim.chars[c].is_hexerei && sim.player.active != i { 0.15 * 1.6 } else { 0.15 })
        });
        sim.add_mod(i, m.hitlag());
    };
    sim.add_task((c, atk.info.actor), give, 1);
}

/// C2: a normal attack may call a charged one, and the first after the burst always does.
fn c2(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Damage { target: target @ TargetRef::Enemy(_), atk, .. } = a else { return };
    if atk.info.actor != c || atk.info.attack_tag != tag::NORMAL || sim.status_active(c, C2_ICD_KEY) {
        return;
    }
    if sim.status_active(c, C2_READY_KEY) || sim.roll("mona-c2", 0.2) {
        sim.delete_mod(c, C2_READY_KEY);
        sim.add_status(c, C2_ICD_KEY, 300, true);
        charged(sim, c, Pos::Target(*target), 53);
    }
}

fn c6_starts(sim: &mut Sim, c: usize) {
    let f = sim.f;
    let s = st_of(sim, c);
    if s.c6_from < 0 {
        s.c6_from = f;
        sim.queue_char_task(c, (c, At(f)), c6_tick, 59);
    }
}

fn c6_tick(sim: &mut Sim, &(c, At(from)): &(usize, At)) {
    if st_of(sim, c).c6_from != from {
        return;
    }
    let on_field = sim.player.active == c;
    if !(on_field && sim.current_state() == AnimState::Dash) && !st_of(sim, c).omen_near {
        st_of(sim, c).c6_from = -1;
        return;
    }
    if !sim.status_active(c, C6_KEY) {
        st_of(sim, c).c6 = 0;
    }
    sim.queue_char_task(c, (c, At(from)), c6_tick, 60);
    if on_field {
        let s = st_of(sim, c);
        s.c6 = (s.c6 + 1).min(3);
        let m = Mod::attack(C6_KEY, 480, c, |sim, a, _, &c| {
            let n = sim.kit_state_ref::<State>(c).c6;
            (a.info.attack_tag == tag::EXTRA && n > 0).then(|| one_stat(st::DMGP, 0.6 * n as f64))
        });
        sim.add_mod(c, m.hitlag());
    }
}

/// After the hexerei quest the stacks also grow while an enemy with the omen is near.
fn c6_near(sim: &mut Sim, &c: &usize) {
    sim.queue_char_task(c, c, c6_near, 18);
    let area = sim.circle_on_player(None, 15.0);
    let near = sim.combat.enemies_within(&area).into_iter().any(|e| marked(sim, e));
    st_of(sim, c).omen_near = near;
    if near {
        c6_starts(sim, c);
    } else if sim.player.active != c || sim.current_state() != AnimState::Dash {
        st_of(sim, c).c6_from = -1;
    }
}

// --- attacks ---

fn charged(sim: &mut Sim, c: usize, at: Pos, delay: i32) {
    let ai = hit(c, "Charge Attack", tag::EXTRA, Element::Hydro, t::CHARGE[sim.chars[c].talent_attack() as usize]);
    let ap = sim.combat.circle_hit(PLAYER, at, None, 3.0);
    let c6 = |sim: &mut Sim, a: &AttackCb<'_>, &c: &usize| {
        if a.target.kind() == TargetKind::Enemy && sim.status_active(c, C6_KEY) {
            sim.delete_mod(c, C6_KEY);
            st_of(sim, c).c6 = 0;
        }
    };
    let c2 = |sim: &mut Sim, a: &AttackCb<'_>, _: &()| {
        if a.target.kind() == TargetKind::Enemy {
            for i in 0..sim.chars.len() {
                sim.add_mod(i, Mod::stat_const("mona-hexerei-c2-em", 720, Some(st::EM), one_stat(st::EM, 80.0)).hitlag());
            }
        }
    };
    let c6 = if sim.chars[c].cons >= 6 { cb(c, c6) } else { None };
    let c2 = if sim.chars[c].cons >= 2 && sim.chars[c].is_hexerei { cb((), c2) } else { None };
    sim.queue_attack(ai, ap, delay, delay, vec![c6, cb(c, glow), c2]);
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 60, false);
        let n = if sim.roll("mona-particles", 0.33) { 4.0 } else { 3.0 };
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("mona", n, Element::Hydro, d);
    }
}

impl Kit for Mona {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::EnemyDamage, "mona-bubble-check", c, on_damage);
        let v = t::DMG_BONUS[sim.chars[c].talent_burst() as usize];
        for i in 0..sim.chars.len() {
            let omen = |sim: &Sim, _: &AttackEvent, t: TargetRef, &v: &f64| match t {
                TargetRef::Enemy(e) if marked(sim, e) => Some(one_stat(st::DMGP, v)),
                _ => None,
            };
            sim.add_mod(i, Mod::attack("mona-omen", -1, v, omen));
        }
        if sim.chars[c].ascension >= 4 {
            let amount = stat_fn(c, |sim, &c| Some(one_stat(st::HYDROP, sim.kit_state_ref::<State>(c).a4)));
            sim.add_mod(c, Mod::new("mona-a4", -1, Kind::Stat { stat: Some(st::HYDROP), extra: true, amount }));
            a4(sim, &c);
        }
        glow_init(sim, c);
        let cons = sim.chars[c].cons;
        if cons >= 1 {
            sim.subscribe(Ev::EnemyDamage, "mona-c1-check", c, c1);
        }
        if cons >= 2 {
            sim.subscribe(Ev::EnemyDamage, "mona-c2-followup", c, c2);
        }
        if cons >= 4 {
            for i in 0..sim.chars.len() {
                let pair = sim.chars[c].is_hexerei && sim.chars[i].is_hexerei;
                let crit = |sim: &Sim, _: &AttackEvent, t: TargetRef, &pair: &bool| {
                    let TargetRef::Enemy(e) = t else { return None };
                    let mut m = zero_stats();
                    (m[st::CR], m[st::CD]) = (num(0.15), num(if pair { 0.15 } else { 0.0 }));
                    marked(sim, e).then_some(m)
                };
                sim.add_mod(i, Mod::attack("mona-c4", -1, pair, crit));
            }
            sim.subscribe(Ev::SpecialReactionAttack, "mona-c4-lunar-reaction", c, |sim, a, &c| {
                let Args::Hit { target: TargetRef::Enemy(e), atk } = a else { return };
                if marked(sim, *e) {
                    atk.snapshot.stats[st::CR] += num(0.15);
                    if sim.chars[c].is_hexerei && sim.chars[atk.info.actor].is_hexerei {
                        atk.snapshot.stats[st::CD] += num(0.15);
                    }
                }
            });
        }
        if cons >= 6 && sim.chars[c].is_hexerei {
            sim.subscribe(Ev::EnemyHit, "mona-hexerei-c6-ca-buff", c, |sim, a, &c| {
                let Args::Hit { target: TargetRef::Enemy(e), atk } = a else { return };
                if atk.info.actor == c && atk.info.attack_tag == tag::EXTRA && marked(sim, *e) {
                    atk.info.mult *= 2.0;
                }
            });
            c6_near(sim, &c);
        }
        Ok(())
    }

    fn next_queue_item_is_valid(&self, sim: &Sim, c: usize, _k: usize, a: Action, _p: &Params) -> KResult<()> {
        if a == Action::Charge && sim.player.last_action.typ == Action::Attack && sim.chars[c].normal_counter == 0 {
            return Err("mona: no charged attack right after the last normal one".into());
        }
        sim.default_next_queue_item_is_valid(c, a)
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let h = ATTACK_HITMARKS[n];
        let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Hydro, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_MONA_WATER_DAMAGE;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, if n == 3 { 2.0 } else { 1.0 });
        sim.queue_attack(ai, ap, h, h, vec![cb(c, glow)]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], h);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let windup = if matches!(sim.current_state(), AnimState::Idle | AnimState::Swap) { 0 } else { 14 };
        charged(sim, c, sim.primary(), 66 - windup);
        use Action::*;
        let f = table(113, &[(Charge, 105), (Skill, 92), (Burst, 68), (Dash, 72), (Jump, 64), (Swap, 54)]);
        Ok(abil_info_offset(f, 54, -windup, AnimState::ChargeAttack))
    }

    fn dash(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        const HITMARK: i32 = 20;
        let more = p.get("f").copied().unwrap_or(0) as i32;
        let mut ai = hit(c, "Dash", tag::NONE, Element::Hydro, 0.0);
        ai.icd_tag = icd::TAG_DASH;
        let ap = sim.circle_on_player(Some(pt(0.0, 0.1)), 2.0);
        sim.queue_attack(ai, ap, HITMARK + more, HITMARK + more, vec![]);
        sim.add_task(c, a1, 120);
        if sim.chars[c].cons >= 6 {
            c6_starts(sim, c);
        }
        sim.queue_dash_stamina(c, p);
        use Action::*;
        // no jump out of the water: gcsim keeps her there
        let f = table(500, &[(Attack, 42), (Charge, 36), (Skill, 35), (Burst, 21), (Dash, 30), (Swap, 34)]);
        let mut r = abil_info_offset(f, HITMARK, more, AnimState::Dash);
        if sim.chars[c].cons >= 6 {
            r.on_removed = Some(removed_fn(c, |sim, _, &c| {
                let s = st_of(sim, c);
                if !s.omen_near {
                    s.c6_from = -1;
                }
            }));
        }
        Ok(r)
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let hold = p.get("hold").is_some_and(|&x| x != 0);
        let first = if hold { 101 } else { 86 };
        let l = sim.chars[c].talent_skill() as usize;
        let mut ai = hit(c, "Mirror Reflection of Doom (Tick)", tag::ELEMENTAL_ART, Element::Hydro, t::SKILL_DOT[l]);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        let snap = sim.snapshot(c, &mut ai);
        let ap = sim.circle_on_player(None, 5.0);
        for h in (first..300).step_by(59) {
            sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap.clone(), h, vec![]);
        }
        let ai = hit(c, "Mirror Reflection of Doom (Explode)", tag::ELEMENTAL_ART, Element::Hydro, t::SKILL[l]);
        sim.queue_attack(ai, ap, 0, first + 243, vec![cb(c, particles)]);
        sim.set_cd_with_delay(c, Action::Skill, 720, 24);
        use Action::*;
        let f = if hold {
            table(80, &[(Charge, 76), (Burst, 58), (Dash, 66), (Jump, 59), (Swap, 73)])
        } else {
            table(50, &[(Charge, 46), (Burst, 28), (Dash, 36), (Jump, 28), (Swap, 43)])
        };
        Ok(abil_info(f, f[Burst as usize], AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        const HITMARK: i32 = 107;
        let mut ai = hit(c, "Illusory Bubble (Initial)", tag::NONE, Element::Hydro, 0.0);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        let ap = sim.circle_on_player(None, 10.0);
        let wrap = |sim: &mut Sim, a: &AttackCb<'_>, _: &()| {
            if let TargetRef::Enemy(e) = a.target {
                sim.enemy_add_status(e, BUBBLE_KEY, 481, true);
            }
        };
        sim.queue_attack(ai, ap.clone(), -1, HITMARK, vec![cb((), wrap)]);
        if sim.chars[c].is_hexerei {
            sim.add_status(c, C2_READY_KEY, 300, false);
        }
        // whoever is still in the bubble after eight seconds
        let mut ai = hit(c, "Illusory Bubble (Break)", tag::MONA_BUBBLE_BREAK, Element::Physical, 0.0);
        ai.durability = 0.0;
        sim.queue_attack(ai, ap, -1, HITMARK + 480, vec![]);
        sim.set_cd(c, Action::Burst, 900);
        sim.consume_energy(c, 5);
        use Action::*;
        Ok(abil_info(table(127, &[(Attack, 121), (Charge, 118), (Skill, 115), (Dash, 115), (Jump, 104)]), 104, AnimState::Burst))
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        let s = sim.kit_state_ref::<State>(c);
        match fields[0].as_str() {
            "astral-glow" => Ok(Value::Int(s.glow as i64)),
            "c6-stacks" => Ok(Value::Int(if sim.status_active(c, C6_KEY) { s.c6 as i64 } else { 0 })),
            _ => Err(format!("invalid character condition: .{}.{}", sim.chars[c].key, fields.join("."))),
        }
    }
}
