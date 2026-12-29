//! Traveler (electro, sword): blades of the skill leave amulets that give energy to who picks them up; after the burst
//! normal and charged attacks of the character on the field call lightning. No plunging attacks: gcsim has none.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, hit, one_stat, table, traveler};
use crate::num::num;
use crate::sim::action::ActionInfo;
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackEvent, Pos, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::{Kind, Mod, stat_fn};
use crate::sim::tables::{icd, lumineelectro as t};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct LumineElectro;

#[derive(Clone)]
struct State {
    amulets: i32,
    /// The skill whose blades bring particles, and the blades that already have.
    blades: i32,
    paid: [bool; 3],
    /// The lightning of the last burst, with the stats at its cast.
    thunder: Option<AttackEvent>,
    /// When the next lightning can strike.
    ready: i32,
    /// When the lightning last gave energy: once for all it hits.
    fed: i32,
    /// C6: lightnings since the last strong one.
    strikes: i32,
}

crate::canon_struct!(State { amulets, paid, thunder, strikes } time { blades, fed } until { ready });

const BURST_KEY: &str = "travelerelectroburst";

pub fn new(sim: &mut Sim, c: usize, p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 80.0;
    ch.normal_hit_num = 5;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("lumineelectro");
    ch.state = Box::new(State { amulets: 0, blades: -1, paid: [false; 3], thunder: None, ready: 0, fed: -1, strikes: 0 });
    traveler::story(sim, c, p);
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

/// The character on the field picks up all the amulets.
fn collect(sim: &mut Sim, &c: &usize) {
    let n = std::mem::take(&mut st_of(sim, c).amulets);
    if n == 0 {
        return;
    }
    let who = sim.player.active;
    let mut er = num(0.2);
    if sim.chars[c].ascension >= 4 {
        er += sim.non_extra_stat(c, st::ER) * 0.1;
    }
    let mut energy = t::SKILL_REGEN[sim.chars[c].talent_skill() as usize] * f64::from(n);
    if sim.chars[c].cons >= 4 && sim.chars[who].energy / sim.chars[who].energy_max < 0.35 {
        energy *= 2.0;
    }
    sim.add_energy(who, "abundance-amulet", energy);
    if sim.chars[c].ascension >= 1 && who != c {
        sim.reduce_action_cooldown(c, Action::Skill, 90 * n);
    }
    let amount = stat_fn(er, |_, &er| Some(one_stat(st::ER, er)));
    sim.add_mod(who, Mod::new("abundance-amulet", 360, Kind::Stat { stat: Some(st::ER), extra: true, amount }).hitlag());
}

/// Lightning Shroud: a blow of the character on the field calls a lightning, twice a second at most.
fn call(sim: &mut Sim, a: &mut Args<'_>, &c: &usize) {
    let Args::Damage { target, atk, .. } = a else { return };
    let blow = matches!(atk.info.attack_tag, tag::NORMAL | tag::EXTRA) && atk.info.actor == sim.player.active;
    let now = sim.f;
    if !blow || sim.status_duration(BURST_KEY) == 0 || st_of(sim, c).ready > now {
        return;
    }
    let Some(mut ae) = st_of(sim, c).thunder.clone() else { return };
    let cons = sim.chars[c].cons;
    let mut strong = false;
    if cons >= 6 {
        let s = st_of(sim, c);
        s.strikes = (s.strikes + 1) % 3;
        strong = s.strikes == 0;
    }
    if strong {
        ae.info.mult *= 2.0;
    }
    ae.source_frame = now;
    ae.pattern = sim.combat.circle_on_target(Pos::Target(*target), None, if strong { 2.5 } else { 2.0 });
    let strike = cb((c, strong), |sim, a, &(c, strong)| {
        let TargetRef::Enemy(e) = a.target else { return };
        let now = sim.f;
        if std::mem::replace(&mut st_of(sim, c).fed, now) != now {
            let who = sim.player.active;
            let energy = t::BURST_REGEN[sim.chars[c].talent_burst() as usize];
            sim.add_energy(who, "travelerelectro-fallingthunder", energy);
            if strong {
                sim.add_energy(who, "travelerelectro-c6", 1.0);
            }
        }
        if sim.chars[c].cons >= 2 {
            sim.enemy_add_resist_mod(e, "travelerelectro-c2", 480, true, Element::Electro, -0.15);
        }
    });
    ae.callbacks.extend(strike);
    sim.queue_attack_event(ae, 1);
    st_of(sim, c).ready = now + 30;
}

impl Kit for LumineElectro {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::EnemyDamage, "travelerelectro-bellowingthunder", c, call);
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        Ok(traveler::attack(sim, c, t::ATTACK, |_| {}))
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        Ok(traveler::charge(sim, c, t::CHARGE[1], |_| {}))
    }

    /// `hits` — how many of the three blades reach the enemy (one), `max_amulets` — how many amulets are left at most,
    /// `amulet_delay` — when they are picked up (107, the soonest).
    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        const HITMARK: i32 = 21;
        let get = |k, d| p.get(k).copied().unwrap_or(d) as i32;
        let most = get("max_amulets", 3).min(if sim.chars[c].cons >= 1 { 3 } else { 2 });
        let cast = sim.f;
        let s = st_of(sim, c);
        (s.amulets, s.blades, s.paid) = (0, cast, [false; 3]);
        let mut ai = hit(c, "Lightning Blade", tag::ELEMENTAL_ART, Element::Electro, t::SKILL[sim.chars[c].talent_skill() as usize]);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        ai.strike_type = StrikeType::Pierce;
        let snap = sim.snapshot(c, &mut ai);
        for i in 0..get("hits", 1).clamp(0, 3) as usize {
            let blade = cb((c, At(cast), i, most), |sim, a, &(c, At(cast), i, most)| {
                let s = st_of(sim, c);
                if a.target.kind() != TargetKind::Enemy || s.blades != cast {
                    return;
                }
                s.amulets = (s.amulets + 1).min(most.max(s.amulets));
                if !std::mem::replace(&mut s.paid[i], true) {
                    let d = sim.chars[c].particle_delay;
                    sim.queue_particle("lumineelectro", 1.0, Element::Electro, d);
                }
            });
            let ap = sim.combat.box_hit(PLAYER, sim.primary(), None, 0.1, 0.6);
            sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap, HITMARK, vec![blade]);
        }
        sim.add_task(c, collect, get("amulet_delay", 0).max(107));
        sim.set_cd_with_delay(c, Skill, 810, 20);
        Ok(abil_info(table(57, &[(Dash, 42), (Jump, 42), (Swap, 55)]), 42, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        use Action::*;
        let l = sim.chars[c].talent_burst() as usize;
        let mut ai = hit(c, "Bellowing Thunder", tag::ELEMENTAL_BURST, Element::Electro, t::BURST[l]);
        ai.strike_type = StrikeType::Blunt;
        ai.poise_dmg = 150.0;
        let ap = sim.circle_on_player(None, 5.0);
        sim.queue_attack(ai, ap, 0, 37, vec![]);
        sim.set_cd_with_delay(c, Burst, 1200, 35);
        sim.consume_energy(c, 37);
        sim.add_global_status(BURST_KEY, 720);
        let mut info = hit(c, "Falling Thunder", tag::ELEMENTAL_BURST, Element::Electro, t::BURST_TICK[l]);
        info.icd_tag = icd::TAG_ELEMENTAL_BURST;
        let snapshot = sim.snapshot(c, &mut info);
        let pattern = sim.circle_on_player(None, 2.0);
        st_of(sim, c).thunder = Some(AttackEvent { info, pattern, snapshot, source_frame: sim.f, callbacks: vec![], reacted: false });
        Ok(abil_info(table(62, &[(Attack, 61), (Jump, 61), (Swap, 61)]), 61, AnimState::Burst))
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 7 } else { 0 }
    }
}
