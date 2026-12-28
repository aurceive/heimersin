//! Aloy (cryo, bow): bomblets of the skill bring Coil, and four of them turn her attacks cryo for ten seconds. She has
//! no constellations. No plunging attacks: gcsim has none.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, arrow, attack_info, hit, normal_cancel, one_stat, pt, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit, Value};
use crate::sim::combat::cb;
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::tables::{aloy as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Aloy;

#[derive(Clone)]
struct State {
    coils: i32,
    /// When she last got one.
    coil_at: i32,
    left_at: i32,
    /// The skill whose particles have already come.
    paid: i32,
}

crate::canon_struct!(State { coils } time { coil_at, left_at, paid });

const ICE_KEY: &str = "rushingice";
const ATTACK_HITMARKS: [&[i32]; 4] = [&[11, 24], &[16], &[23], &[30]];

fn attack_frames() -> [Frames; 4] {
    [normal_cancel(24, 31), normal_cancel(16, 28), normal_cancel(23, 38), normal_cancel(30, 61)]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 40.0;
    ch.normal_hit_num = 4;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.body = super::body("aloy");
    ch.state = Box::new(State { coils: 0, coil_at: -100, left_at: -1, paid: -1 });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn coil(sim: &mut Sim, c: usize) {
    let now = sim.f;
    if now < st_of(sim, c).coil_at + 6 || sim.status_active(c, ICE_KEY) {
        return;
    }
    let s = st_of(sim, c);
    s.coils += 1;
    s.coil_at = now;
    if sim.chars[c].ascension >= 1 {
        for i in 0..sim.chars.len() {
            let more = one_stat(st::ATKP, if i == c { 0.16 } else { 0.08 });
            sim.add_mod(i, Mod::stat_const("aloy-a1", 600, Some(st::ATKP), more).hitlag());
        }
    }
    if st_of(sim, c).coils == 4 {
        st_of(sim, c).coils = 0;
        rushing_ice(sim, c);
    }
}

fn rushing_ice(sim: &mut Sim, c: usize) {
    sim.add_status(c, ICE_KEY, 600, true);
    sim.infuse_weapon(c, "aloy-rushing-ice", Element::Cryo, 600, &[tag::NORMAL]);
    let more = t::SKILL_RUSHING_ICE_N_A_BONUS[sim.chars[c].talent_skill() as usize];
    let m = Mod::attack("aloy-rushing-ice", 600, more, |_, atk, _, &more| (atk.info.attack_tag == tag::NORMAL).then(|| one_stat(st::DMGP, more)));
    sim.add_mod(c, m.hitlag());
    if sim.chars[c].ascension >= 4 {
        // she has no hitlag, so the seconds are plain
        let m = Mod::stat("aloy-strong-strike", 600, Some(st::CRYOP), At(sim.f), |sim, &At(from)| {
            Some(one_stat(st::CRYOP, 0.035 * f64::from((1 + (sim.f - from) / 60).min(10))))
        });
        sim.add_mod(c, m.hitlag());
    }
}

impl Kit for Aloy {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        let m = Mod::attack("aloy-coil-stacks", -1, c, |sim, atk, _, &c| {
            let n = sim.kit_state_ref::<State>(c).coils;
            let more = |n: i32| t::SKILL_COIL_N_A_BONUS[n as usize - 1][sim.chars[c].talent_skill() as usize];
            (n > 0 && atk.info.attack_tag == tag::NORMAL).then(|| one_stat(st::DMGP, more(n)))
        });
        sim.add_mod(c, m);
        // the coils go half a minute after she has left
        sim.subscribe(Ev::CharacterSwap, "aloy-exit", c, |sim, a, &c| {
            if !matches!(a, Args::Swap { prev, .. } if *prev == c) {
                return;
            }
            let now = sim.f;
            st_of(sim, c).left_at = now;
            let clear = |sim: &mut Sim, &(c, At(left)): &(usize, At)| {
                if st_of(sim, c).left_at == left {
                    st_of(sim, c).coils = 0;
                }
            };
            sim.add_task((c, At(now)), clear, 1800);
        });
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let travel = p.get("travel").copied().unwrap_or(10) as i32;
        for (i, &h) in ATTACK_HITMARKS[n].iter().enumerate() {
            let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Physical, t::ATTACK[n][i][sim.chars[c].talent_attack() as usize]);
            ai.strike_type = StrikeType::Pierce;
            if sim.status_active(c, ICE_KEY) {
                ai.icd_tag = icd::TAG_NORMAL_ATTACK;
            }
            let ap = sim.combat.box_hit(PLAYER, sim.primary(), None, 0.1, 1.0);
            sim.queue_attack(ai, ap, h, h + travel, vec![]);
        }
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], *ATTACK_HITMARKS[n].last().expect("a hit"));
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn aimed(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let get = |k, d| p.get(k).copied().unwrap_or(d);
        let l = sim.chars[c].talent_attack() as usize;
        let (mut ai, h, len) = match get("hold", 1) {
            0 => (hit(c, "Aimed Shot", tag::EXTRA, Element::Physical, t::AIM[l]), 15, 25),
            1 => (hit(c, "Fully-Charged Aimed Shot", tag::EXTRA, Element::Cryo, t::FULLAIM[l]), 86, 96),
            h => return Err(format!("invalid hold param supplied, got {h}")),
        };
        ai.strike_type = StrikeType::Pierce;
        ai.hit_weak_point = get("weakspot", 0) == 1;
        ai.hitlag_halt_frames = 0.12 * 60.0;
        ai.hitlag_factor = 0.01;
        ai.hitlag_on_headshot_only = true;
        ai.is_deployable = true;
        sim.queue_attack(ai, arrow(sim), h, h + get("travel", 10) as i32, vec![]);
        Ok(abil_info(table(len, &[(Action::Dash, h), (Action::Jump, h)]), h, AnimState::Aim))
    }

    /// `bomblets` of the skill that reach the enemy (two), `bomb_delay` frames later than at once.
    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        const RELEASE: i32 = 20;
        let get = |k, d| p.get(k).copied().unwrap_or(d) as i32;
        let l = sim.chars[c].talent_skill() as usize;
        let lands = RELEASE + get("travel", 5);
        let ai = hit(c, "Freeze Bomb", tag::ELEMENTAL_ART, Element::Cryo, t::SKILL_MAIN[l]);
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 4.0);
        let particles = cb((c, At(sim.f)), |sim, a, &(c, At(cast))| {
            if a.target.kind() == TargetKind::Enemy && std::mem::replace(&mut st_of(sim, c).paid, cast) != cast {
                let d = sim.chars[c].particle_delay;
                sim.queue_particle("aloy", 5.0, Element::Cryo, d);
            }
        });
        sim.queue_attack(ai, ap, RELEASE, lands, vec![particles]);
        let mut ai = hit(c, "Chillwater Bomblets", tag::ELEMENTAL_ART, Element::Cryo, t::SKILL_BOMBLETS[l]);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        ai.can_be_defense_halted = true;
        ai.is_deployable = true;
        let ap = sim.combat.circle_on_target(sim.primary(), None, 2.0);
        for i in 0..get("bomblets", 2) {
            let coils = cb(c, |sim, a, &c| {
                if a.target.kind() == TargetKind::Enemy {
                    coil(sim, c);
                }
            });
            sim.queue_attack(ai.clone(), ap.clone(), lands, lands + get("bomb_delay", 0) + (i + 1) * 6, vec![coils]);
        }
        sim.set_cd_with_delay(c, Action::Skill, 1200, 19);
        let f = table(66, &[(Action::Attack, 47), (Action::Burst, 48), (Action::Jump, 47), (Action::Dash, 49)]);
        Ok(abil_info(f, RELEASE, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        let mut ai = hit(c, "Prophecies of Dawn", tag::ELEMENTAL_BURST, Element::Cryo, t::BURST[sim.chars[c].talent_burst() as usize]);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        ai.durability = 50.0;
        let ap = sim.circle_on_player(Some(pt(0.0, 6.5)), 6.5);
        sim.queue_attack(ai, ap, 0, 100, vec![]);
        sim.set_cd(c, Burst, 720);
        sim.consume_energy(c, 2);
        let f = table(117, &[(Attack, 101), (Aim, 101), (Skill, 101), (Dash, 101), (Jump, 100)]);
        Ok(abil_info(f, 100, AnimState::Burst))
    }

    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        match fields[0].as_str() {
            "coil" => Ok(Value::Int(i64::from(sim.kit_state_ref::<State>(c).coils))),
            _ => Err(format!("invalid character condition: .aloy.{}", fields.join("."))),
        }
    }
}
