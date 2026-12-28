//! Ningguang (geo, catalyst): star jades fly with the charged attack, and her screen joins the burst.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, atk_spd_adjust, hit, normal_cancel, one_stat, pt, set, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, Snapshot, cb};
use crate::sim::event::{Args, Ev};
use crate::sim::geo::{Construct, ConstructTyp};
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, ningguang as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};
use crate::num::Real;

pub struct Ningguang;

/// The way she throws: left, right or with a twirl; never the same way twice in a row.
const LEFT: usize = 0;
const RIGHT: usize = 1;
const WAYS: [&str; 3] = ["Left", "Right", "Twirl"];

#[derive(Clone, Default)]
struct State {
    jades: i32,
    way: usize,
    /// The attack that has already given its jade.
    paid: i32,
    screen: i32,
    screen_snap: Option<Snapshot>,
    /// C2 can give the skill back again from this frame.
    c2: i32,
}

crate::canon_struct!(State { jades, way, screen_snap } time { paid, screen } until { c2 });

const PARTICLE_ICD_KEY: &str = "ningguang-particle-icd";
const ATTACK_LOCKOUT: [i32; 3] = [15, 5, 13];
const ATTACK_HITMARKS: [i32; 3] = [29, 19, 27];
const CHARGE_HITMARKS: [i32; 3] = [35, 58, 66];
const JADE_HITMARKS: [i32; 3] = [45, 66, 74];
/// The jades of C6 fly sooner.
const C6_HITMARKS: [i32; 3] = [40, 58, 67];
const BURST_HITMARKS: [i32; 6] = [62, 97, 106, 110, 116, 124];

fn attack_frames(way: usize) -> Frames {
    let (all, charge, walk) = [(61, 42, 44), (56, 40, 41), (66, 40, 42)][way];
    set(set(normal_cancel(ATTACK_LOCKOUT[way], all), Action::Charge, charge), Action::Walk, walk)
}

fn charge_frames(way: usize) -> Frames {
    use Action::*;
    match way {
        LEFT => table(52, &[(Attack, 46), (Charge, 47), (Skill, 48), (Burst, 47), (Dash, 32), (Jump, 32), (Swap, 46)]),
        RIGHT => table(74, &[(Attack, 68), (Charge, 69), (Skill, 72), (Burst, 69), (Dash, 54), (Jump, 54), (Swap, 67)]),
        _ => table(82, &[(Attack, 76), (Charge, 76), (Skill, 77), (Burst, 77), (Dash, 61), (Jump, 62), (Swap, 76)]),
    }
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 40.0;
    ch.normal_hit_num = 1;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("ningguang");
    ch.state = Box::new(State { paid: -1, screen: -1, ..State::default() });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

/// One of the two ways other than the last.
fn other_way(sim: &mut Sim, c: usize) -> usize {
    let last = st_of(sim, c).way;
    let pick = sim.roll_intn(2);
    (0..3).filter(|&w| w != last).nth(pick).expect("two other ways")
}

/// An attack that hits gives one jade; she holds three, and the seven of C6 stay as they are.
fn jade(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    let src = a.atk.source_frame;
    if sim.player.active != c || st_of(sim, c).paid == src {
        return;
    }
    let s = st_of(sim, c);
    s.paid = src;
    if s.jades != 7 {
        s.jades = (s.jades + 1).min(3);
    }
}

fn particles(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() == TargetKind::Enemy && !sim.status_active(c, PARTICLE_ICD_KEY) {
        sim.add_status(c, PARTICLE_ICD_KEY, 360, true);
        let n = if sim.roll("ningguang-particles", 0.33) { 4.0 } else { 3.0 };
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("ningguang", n, Element::Geo, d);
    }
}

/// C2: a screen that breaks gives the skill back, once in six seconds.
pub fn screen_broke(sim: &mut Sim) {
    let Some(c) = sim.char_index("ningguang") else { return };
    let f = sim.f;
    if sim.chars[c].cons >= 2 && st_of(sim, c).c2 <= f && sim.char_cooldown(c, Action::Skill) > 0 {
        st_of(sim, c).c2 = f + 360;
        sim.char_reset_cd(c, Action::Skill);
    }
}

impl Kit for Ningguang {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension >= 4 {
            // a dash goes through the screen wherever it stands, as in gcsim
            sim.subscribe(Ev::Dash, "ningguang-a4", (), |sim, _, _| {
                if sim.count_constructs(ConstructTyp::Ningguang) > 0 {
                    let who = sim.player.active;
                    sim.add_mod(who, Mod::stat_const("ning-screen", 600, Some(st::GEOP), one_stat(st::GEOP, 0.12)).hitlag());
                }
            });
        }
        sim.subscribe(Ev::CharacterSwap, "ningguang-exit", c, |sim, a, &c| {
            if matches!(a, Args::Swap { prev, .. } if *prev == c) {
                st_of(sim, c).jades = 0;
            }
        });
        Ok(())
    }

    fn action_stam(&self, sim: &Sim, c: usize, a: Action, _p: &Params) -> f64 {
        match a {
            // A1: the jades pay for it
            Action::Charge if sim.chars[c].ascension >= 1 && sim.kit_state_ref::<State>(c).jades > 0 => 0.0,
            Action::Charge => 50.0,
            _ => sim.default_action_stam(c, a),
        }
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let way = if sim.current_state() == AnimState::Dash { LEFT } else { other_way(sim, c) };
        let mut ai = hit(c, format!("Normal ({})", WAYS[way]), tag::NORMAL, Element::Geo, t::ATTACK[sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 45.0;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, if sim.chars[c].cons >= 1 { 3.5 } else { 0.5 });
        let h = ATTACK_HITMARKS[way];
        let travel = p.get("travel").copied().unwrap_or(10) as i32;
        for _ in 0..2 {
            sim.queue_attack(ai.clone(), ap.clone(), h, h + travel, vec![cb(c, jade)]);
        }
        st_of(sim, c).way = way;
        let f = attack_frames(way);
        let spd = sim.char_stat(c, st::ATKSPD).pin();
        let len = f[Action::Invalid as usize];
        Ok(ActionInfo::new((f, spd), |_, a, (f, spd)| atk_spd_adjust(f[a as usize], *spd), len, ATTACK_LOCKOUT[way], AnimState::NormalAttack))
    }

    fn charge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let state = sim.current_state();
        let way = match (state, st_of(sim, c).way) {
            (AnimState::NormalAttack, RIGHT) => RIGHT,
            (AnimState::NormalAttack, _) => LEFT,
            _ => other_way(sim, c),
        };
        // no windup out of another attack
        let windup = if matches!(state, AnimState::NormalAttack | AnimState::ChargeAttack) { 15 } else { 0 };
        let travel = p.get("travel").copied().unwrap_or(10) as i32;
        let lvl = sim.chars[c].talent_attack() as usize;
        let mut ai = hit(c, format!("Charge ({})", WAYS[way]), tag::EXTRA, Element::Geo, t::CHARGE[lvl]);
        ai.icd_tag = icd::TAG_EXTRA_ATTACK;
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 45.0;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 1.5);
        let h = CHARGE_HITMARKS[way] - windup;
        sim.queue_attack(ai.clone(), ap, h, h + travel, vec![]);
        ai.abil = format!("Charge Gem ({})", WAYS[way]).into();
        ai.poise_dmg = 30.0;
        ai.durability = 50.0;
        ai.mult = crate::num::num(t::JADE[lvl]);
        ai.can_be_defense_halted = true;
        ai.is_deployable = true;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.5);
        let jades = std::mem::take(&mut st_of(sim, c).jades);
        let h = if jades == 7 { C6_HITMARKS } else { JADE_HITMARKS }[way] - windup;
        for _ in 0..jades {
            sim.queue_attack(ai.clone(), ap.clone(), h, h + travel, vec![]);
        }
        let f = charge_frames(way).map(|x| x - windup);
        Ok(abil_info(f, *f.iter().min().expect("frames"), AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Jade Screen", tag::ELEMENTAL_ART, Element::Geo, t::SKILL[sim.chars[c].talent_skill() as usize]);
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 133.2;
        ai.hitlag_halt_frames = 3.0;
        ai.hitlag_factor = 0.05;
        ai.can_be_defense_halted = true;
        ai.is_deployable = true;
        let ap = sim.circle_on_player(Some(pt(0.0, 3.0)), 5.0);
        let (pos, dir) = (ap.shape.pos(), sim.combat.player.direction);
        sim.add_task(
            (c, ai, ap),
            |sim, (c, ai, ap)| {
                let mut ai = ai.clone();
                let snap = sim.snapshot(*c, &mut ai);
                st_of(sim, *c).screen_snap = Some(snap.clone());
                sim.queue_attack_with_snap(ai, snap, ap.clone(), 0, vec![cb(*c, particles)]);
            },
            17,
        );
        // the cooldown goes first: the old screen breaks now, and C2 may give the skill back
        sim.set_cd(c, Action::Skill, 720);
        let src = sim.f;
        sim.add_construct(Construct { typ: ConstructTyp::Ningguang, src, expires: src + 1800, pos, dir }, true);
        st_of(sim, c).screen = src;
        if p.get("noscreen").is_some_and(|&x| x != 0) {
            sim.add_task(c, |sim, &c| _ = sim.destroy_construct(sim.kit_state_ref::<State>(c).screen), 1);
        }
        use Action::*;
        Ok(abil_info(table(62, &[(Dash, 28), (Jump, 29), (Walk, 53), (Swap, 60)]), 28, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Starshatter", tag::ELEMENTAL_BURST, Element::Geo, t::BURST[sim.chars[c].talent_burst() as usize]);
        ai.icd_tag = icd::TAG_ELEMENTAL_BURST;
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 30.0;
        ai.durability = 50.0;
        ai.can_be_defense_halted = true;
        ai.is_deployable = true;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.5);
        let travel = p.get("travel").copied().unwrap_or(0) as i32;
        let gems = |k: &str| p.get(k).copied().unwrap_or(6).clamp(0, 6) as usize;
        for h in &BURST_HITMARKS[..gems("jade")] {
            sim.queue_attack(ai.clone(), ap.clone(), 0, h + travel, vec![]);
        }
        // the screen shatters into six more with the stats it was put up with
        let s = st_of(sim, c);
        let (screen, snap) = (s.screen, s.screen_snap.clone());
        if sim.destroy_construct(screen) {
            ai.abil = "Starshatter (Jade Screen Gems)".into();
            let snap = snap.unwrap_or_default();
            for _ in 0..gems("screen") {
                sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap.clone(), BURST_HITMARKS[5] + 30 + travel, vec![]);
            }
        }
        if sim.chars[c].cons >= 6 {
            st_of(sim, c).jades = 7;
        }
        sim.consume_energy(c, 3);
        sim.set_cd(c, Action::Burst, 720);
        use Action::*;
        Ok(abil_info(table(127, &[(Dash, 99), (Jump, 100), (Walk, 99), (Swap, 98)]), 98, AnimState::Burst))
    }

    fn animation_start_delay(&self, sim: &Sim, c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { ATTACK_LOCKOUT[sim.kit_state_ref::<State>(c).way] } else { 0 }
    }
}
