//! Hu Tao (pyro, polearm): the skill turns a part of her HP into attack and pyro, charged attacks leave a Blood
//! Blossom. Enemies never die here, so C4 is left out; so is the C6 rescue from a deadly blow, only its answer
//! to HP falling below 25% is there.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, falls, hit, melee_hit, normal_cancel, one_stat, pt, queue_own_hit, set, table};
use crate::num::Num;
use crate::sim::action::{ActionInfo, Frames, normalized_fn, removed_fn};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, CbFn, Snapshot, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::{Kind, Mod, stat_fn};
use crate::sim::tables::falls::HUTAO;
use crate::sim::tables::{hutao as t, icd};
use crate::sim::task::{TaskFn, task};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, TargetRef, st, tag};
use crate::sim::{Sim, SimResult};

pub struct HuTao;

#[derive(Clone, Default)]
struct State {
    /// The last skill has not given its A1 yet.
    a1_waits: bool,
    healed: i32,
    /// When the Blossom now on an enemy was planted.
    blossoms: BTreeMap<usize, At>,
}

crate::canon_struct!(State { a1_waits, healed, blossoms });

const PARAMITA_KEY: &str = "paramita";
const PARTICLE_ICD_KEY: &str = "paramita-ball-icd";
const BLOSSOM_KEY: &str = "blood-blossom";
const C6_ICD_KEY: &str = "hutao-c6-icd";
const SKILL_START: i32 = 14;
/// A charged attack keeps Paramita going while it lasts.
const SLIDE: i32 = 108;

const ATTACK_HITMARKS: [&[i32]; 6] = [&[12], &[9], &[17], &[22], &[16, 26], &[23]];
const PARAMITA_HITMARKS: [&[i32]; 6] = [&[12], &[9], &[17], &[22], &[15, 26], &[27]];
const ATTACK_HALT: [f64; 6] = [0.01, 0.01, 0.01, 0.02, 0.02, 0.04];

fn attack_frames(paramita: bool) -> [Frames; 6] {
    let f = |hit, all, attack| set(normal_cancel(hit, all), Action::Attack, attack);
    let (n5, n6) = if paramita { (36, 27) } else { (37, 23) };
    [
        f(12, 20, 14),
        f(9, 16, 12),
        set(normal_cancel(17, 26), Action::Charge, 23),
        f(22, 31, 29),
        f(26, 48, n5),
        normal_cancel(n6, 72),
    ]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 6;
    ch.skill_con = 3;
    ch.burst_con = 5;
    ch.body = super::body("hutao");
    ch.state = Box::new(State::default());
    Ok(())
}

/// Paramita has ended: the others crit more often.
fn a1(sim: &mut Sim, c: usize) {
    if !std::mem::take(&mut sim.kit_state::<State>(c).a1_waits) || sim.chars[c].ascension < 1 {
        return;
    }
    for i in (0..sim.chars.len()).filter(|&i| i != c) {
        sim.add_stat_mod(i, Mod::stat_const("hutao-a1", 480, Some(st::CR), one_stat(st::CR, 0.12)).hitlag());
    }
}

fn particle_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || !sim.status_active(c, PARAMITA_KEY) || sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 300, true);
        let n = if sim.roll("hutao-particle", 0.5) { 3.0 } else { 2.0 };
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("hutao", n, Element::Pyro, d);
    })
}

fn blossom_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        let TargetRef::Enemy(e) = a.target else { return };
        if !sim.combat.enemies[e].status_active(BLOSSOM_KEY, sim.f) {
            let src = At(sim.f);
            sim.kit_state::<State>(c).blossoms.insert(e, src);
            sim.queue_enemy_task(e, blossom_tick(c, e, src), 240);
        }
        sim.enemy_add_status(e, BLOSSOM_KEY, 570, true);
    })
}

fn blossom_tick(c: usize, e: usize, src: At) -> TaskFn {
    task((c, e, src), |sim, &(c, e, src)| {
        let same = sim.kit_state_ref::<State>(c).blossoms.get(&e).is_some_and(|s| s.0 == src.0);
        if !same || !sim.combat.enemies[e].status_active(BLOSSOM_KEY, sim.f) {
            return;
        }
        sim.lives_by(None, BLOSSOM_KEY);
        let mut ai = hit(c, "Blood Blossom", tag::ELEMENTAL_ART, Element::Pyro, t::BB[sim.chars[c].talent_skill() as usize]);
        if sim.chars[c].cons >= 2 {
            ai.flat_dmg += sim.char_max_hp(c) * 0.1;
        }
        let ap = sim.combat.single_target(sim.combat.enemies[e].base.key);
        sim.queue_attack(ai, ap, 0, 0, vec![]);
        sim.queue_enemy_task(e, blossom_tick(c, e, src), 240);
    })
}

/// C6: HP at a quarter or below after a loss.
fn c6(sim: &mut Sim, c: usize) {
    if sim.status_active(c, C6_ICD_KEY) || sim.hp_above(c, 0.25) {
        return;
    }
    sim.add_stat_mod(c, Mod::stat_const("hutao-c6", 600, Some(st::CR), one_stat(st::CR, 1.0)).hitlag());
    sim.add_status(c, C6_ICD_KEY, 3600, false);
}

fn paramita_charge(sim: &mut Sim, c: usize, ai: AttackInfo) -> ActionInfo {
    sim.extend_status(c, PARAMITA_KEY, SLIDE);
    let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.8);
    let ai = AttackInfo { strike_type: StrikeType::Slash, ..ai };
    sim.queue_attack(ai, ap, 0, 3, vec![particle_cb(c), blossom_cb(c)]);
    // right after a normal attack the dash and the jump come sooner or later, by its number
    let last = &sim.player.last_action;
    let (dash, jump) = if last.char == c && last.typ == Action::Attack {
        let ch = &sim.chars[c];
        let n = if ch.normal_counter == 0 { ch.normal_hit_num } else { ch.normal_counter };
        match n {
            1 => (1, 2),
            2 => (4, 5),
            3 => (2, 2),
            4 | 5 => (3, 3),
            _ => (500, 500),
        }
    } else {
        (3, 3)
    };
    use Action::*;
    let mut r = abil_info(table(42, &[(Burst, 33), (Dash, dash), (Jump, jump)]), 1, AnimState::ChargeAttack);
    r.on_removed = Some(removed_fn(c, |sim, next, &c| {
        if next != AnimState::Burst {
            sim.extend_status(c, PARAMITA_KEY, -SLIDE);
        }
    }));
    r
}

impl Kit for HuTao {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.subscribe(Ev::CharacterSwap, "hutao-exit", c, |sim, _, &c| {
            if sim.status_active(c, PARAMITA_KEY) {
                a1(sim, c);
                sim.delete_mod(c, PARAMITA_KEY);
            }
        });
        if sim.chars[c].ascension >= 4 {
            let m = Mod::stat("hutao-a4", -1, Some(st::PYROP), c, |sim, &c| (!sim.hp_above(c, 0.5)).then(|| one_stat(st::PYROP, 0.33)));
            sim.add_stat_mod(c, m);
        }
        if sim.chars[c].cons >= 6 {
            sim.subscribe(Ev::PlayerHpDrain, "hutao-c6", c, |sim, a, &c| {
                if matches!(a, Args::Drain { share, .. } if **share > 0.0) {
                    c6(sim, c);
                }
            });
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let paramita = sim.status_active(c, PARAMITA_KEY);
        let n = sim.chars[c].normal_counter as usize;
        let lvl = sim.chars[c].talent_attack() as usize;
        let hitmarks = if paramita { PARAMITA_HITMARKS } else { ATTACK_HITMARKS }[n];
        for (i, &hitmark) in hitmarks.iter().enumerate() {
            let strike = if n == 1 { StrikeType::Spear } else { StrikeType::Slash };
            let mut ai = melee_hit(c, n, strike, t::ATTACK[n][i][lvl], ATTACK_HALT[n]);
            ai.can_be_defense_halted = (n, i) != (4, 0);
            let pick = |usual: f64, reach: f64| if paramita { reach } else { usual };
            let combat = &sim.combat;
            let fan = |x, y, r, angle| combat.circle_on_target_fan(PLAYER, Some(pt(x, y)), r, angle);
            let ap = match (n, i) {
                (0, _) => fan(0.0, 0.8, pick(1.8, 2.3), pick(150.0, 180.0)),
                (1, _) => combat.box_on_target(PLAYER, Some(pt(0.0, -0.1)), pick(1.5, 1.9), 3.0),
                (2, _) => fan(0.0, 1.1, pick(2.0, 2.6), 300.0),
                (3, _) => fan(0.0, 2.4, pick(1.8, 2.2), 360.0),
                (4, 0) => fan(0.0, 0.5, pick(1.8, 2.3), 320.0),
                (4, _) => combat.box_on_target(PLAYER, Some(pt(0.0, 0.3)), pick(2.0, 2.2), pick(3.0, 3.2)),
                _ => fan(-0.2, 1.1, pick(2.3, 2.8), 360.0),
            };
            let cbs = vec![paramita.then(|| particle_cb(c)).flatten()];
            queue_own_hit(sim, c, ai, ap, hitmark, cbs);
        }
        let f = attack_frames(paramita);
        let mut r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], *hitmarks.last().unwrap());
        if paramita && n == 1 {
            r.use_normalized_time = Some(normalized_fn((), |next, _| next == Action::Charge));
        }
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hit(c, "Charge Attack", tag::EXTRA, Element::Physical, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_EXTRA_ATTACK;
        ai.icd_group = icd::GROUP_POLE_EXTRA_ATTACK;
        ai.strike_type = StrikeType::Spear;
        ai.hitlag_factor = 0.01;
        ai.can_be_defense_halted = true;
        ai.is_deployable = true;
        if sim.status_active(c, PARAMITA_KEY) {
            return Ok(paramita_charge(sim, c, ai));
        }
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.8);
        sim.queue_attack(ai, ap, 0, 19, vec![]);
        use Action::*;
        Ok(abil_info(table(62, &[(Attack, 57), (Skill, 60), (Dash, 19), (Jump, 19)]), 19, AnimState::ChargeAttack))
    }

    fn fall(&self, sim: &mut Sim, c: usize, p: &Params, high: bool) -> KResult<ActionInfo> {
        if !sim.status_active(c, PARAMITA_KEY) {
            return falls::plain(sim, c, p, high);
        }
        let level = sim.chars[c].talent_attack() as usize;
        Ok(falls::land(sim, c, p, high, &HUTAO, level, |_, ai| {
            ai.element = Element::Pyro;
            vec![]
        }))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let atk = (sim.char_max_hp(c) * t::PPATK[sim.chars[c].talent_skill() as usize]).min(sim.char_stat(c, st::BASE_ATK) * 4.0);
        let amount = stat_fn(atk, |_, &atk| Some(one_stat(st::ATK, atk)));
        let dur = 540 + SKILL_START;
        sim.add_stat_mod(c, Mod::with_hitlag(PARAMITA_KEY, dur, Kind::Stat { stat: Some(st::ATK), extra: true, amount }));
        sim.kit_state::<State>(c).a1_waits = true;
        sim.queue_char_task(c, c, |sim, &c| a1(sim, c), dur);
        let price = sim.hp_ratio(c) * 0.3;
        sim.drain(c, price);
        // no damage, but it breaks the freeze
        let mut ai = hit(c, "Paramita (0 dmg)", tag::NONE, Element::Physical, 0.0);
        ai.durability = 0.0;
        let ap = sim.combat.circle_on_target(PLAYER, None, 3.0);
        sim.queue_attack(ai, ap, SKILL_START, SKILL_START, vec![]);
        sim.set_cd_with_delay(c, Action::Skill, 960, 14);
        use Action::*;
        Ok(abil_info(table(52, &[(Attack, 29), (Burst, 28), (Dash, 37), (Jump, 37)]), 28, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_burst() as usize;
        let (abil, mult, regen) = if !sim.hp_above(c, 0.5) {
            ("Spirit Soother (Low HP)", t::BURST_LOW[lvl], t::REGEN_LOW[lvl])
        } else {
            ("Spirit Soother", t::BURST[lvl], t::REGEN[lvl])
        };
        sim.kit_state::<State>(c).healed = 0;
        let mut ai = hit(c, abil, tag::ELEMENTAL_BURST, Element::Pyro, mult);
        ai.durability = 50.0;
        let heal: (usize, Num, Num) = (c, sim.char_max_hp(c) * regen, sim.char_stat(c, st::HEAL));
        let heal = cb(heal, |sim, _, &(c, hp, bonus)| {
            let n = &mut sim.kit_state::<State>(c).healed;
            if *n < 5 {
                *n += 1;
                sim.heal_with(c, c, hp, bonus);
            }
        });
        let blossom = if sim.chars[c].cons >= 2 { blossom_cb(c) } else { None };
        let ap = sim.combat.circle_on_target(PLAYER, None, 6.0);
        sim.queue_attack(ai, ap, 0, 66, vec![blossom, heal]);
        sim.consume_energy(c, 68);
        sim.set_cd_with_delay(c, Action::Burst, 900, 62);
        use Action::*;
        Ok(abil_info(table(98, &[(Attack, 97), (Skill, 97), (Swap, 95)]), 95, AnimState::Burst))
    }

    fn action_stam(&self, sim: &Sim, c: usize, a: Action, _p: &Params) -> f64 {
        match a {
            Action::Charge if sim.chars[c].cons >= 1 && sim.status_active(c, PARAMITA_KEY) => 0.0,
            Action::Charge => 25.0,
            _ => sim.default_action_stam(c, a),
        }
    }

    fn snapshot(&self, sim: &mut Sim, c: usize, ai: &mut AttackInfo) -> Snapshot {
        let s = sim.default_snapshot(c, ai);
        if matches!(ai.attack_tag, tag::NORMAL | tag::EXTRA | tag::PLUNGE) && sim.status_active(c, PARAMITA_KEY) {
            ai.element = Element::Pyro;
        }
        s
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" { 10 } else { 0 }
    }
}
