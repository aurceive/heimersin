//! Barbara (hydro, catalyst): she heals the party with her song, and more with every hit of hers while it lasts.
//! C6 is not here: it brings back a fallen hero, and heroes do not fall. Plunging attacks need Xianyun in gcsim.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, abil_info_offset, attack_info, hit, normal_cancel, one_stat, pt, set, table};
use crate::num::{Num, num};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackCb, AttackInfo, cb};
use crate::sim::data::At;
use crate::sim::event::Ev;
use crate::sim::mods::Mod;
use crate::sim::tables::{barbara as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, TargetKind, st, tag};
use crate::sim::{Sim, SimResult};

pub struct Barbara;

#[derive(Clone, Default)]
struct State {
    /// The last song: the ticks of an older one stop.
    song: i32,
    /// Seconds that particles have added to it.
    longer: i32,
    /// The attack that has already healed, and the charged attack that gives energy with C4.
    healed: i32,
    c4_src: i32,
    c4_hits: i32,
}

crate::canon_struct!(State { longer, c4_hits } time { song, healed, c4_src });

const SONG_KEY: &str = "barbara-e";
const SONG_DUR: i32 = 901;
const CHARGE_HITMARK: i32 = 55;
const ATTACK_HITMARKS: [i32; 4] = [6, 11, 12, 32];

fn attack_frames() -> [Frames; 4] {
    use Action::*;
    let f = |hit, all, attack, charge| set(set(normal_cancel(hit, all), Attack, attack), Charge, charge);
    let last = [(Dash, 2), (Jump, 3), (Swap, 2), (Walk, 57)].iter().fold(normal_cancel(32, 60), |t, &(a, n)| set(t, a, n));
    [f(6, 23, 15, 18), f(11, 28, 21, 24), f(12, 30, 22, 28), last]
}

pub fn new(sim: &mut Sim, c: usize, _: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 80.0;
    ch.normal_hit_num = 4;
    ch.burst_con = 3;
    ch.skill_con = 5;
    ch.body = super::body("barbara");
    ch.state = Box::new(State { healed: -1, c4_src: -1, ..State::default() });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

/// During the song a hit heals the party, a charged one four times as much.
fn heal_by_hit(sim: &mut Sim, a: &AttackCb<'_>, &(c, times): &(usize, f64)) {
    let src = a.atk.source_frame;
    if a.target.kind() != TargetKind::Enemy || sim.status_duration(SONG_KEY) == 0 || std::mem::replace(&mut st_of(sim, c).healed, src) == src {
        return;
    }
    let l = sim.chars[c].talent_skill() as usize;
    let amount = (sim.char_max_hp(c) * t::PROCHPP[l] + t::PROCHP[l]) * times;
    sim.heal_all(c, amount);
}

/// C4: a charged attack gives one energy for each enemy, five at most.
fn c4(sim: &mut Sim, a: &AttackCb<'_>, &c: &usize) {
    if a.target.kind() != TargetKind::Enemy || sim.status_duration(SONG_KEY) == 0 {
        return;
    }
    let src = a.atk.source_frame;
    let s = st_of(sim, c);
    if s.c4_src != src {
        (s.c4_src, s.c4_hits) = (src, 0);
    }
    if s.c4_hits < 5 {
        s.c4_hits += 1;
        sim.add_energy(c, "barbara-c4", 1.0);
    }
}

fn singing(sim: &mut Sim, c: usize, song: i32) -> bool {
    st_of(sim, c).song == song && sim.status_duration(SONG_KEY) > 0
}

/// Every five seconds the song heals the active hero and wets them.
fn verse(sim: &mut Sim, &(c, At(song), heal, bonus): &(usize, At, Num, Num)) {
    if singing(sim, c, song) {
        sim.heal_with(c, sim.player.active, heal, bonus);
        sim.self_infusion(Element::Hydro, 25.0, 18);
        sim.add_task((c, At(song), heal, bonus), verse, 300);
    }
}

/// The ring around the hero touches those who stand close, without damage.
fn ring(sim: &mut Sim, (c, At(song), ai): &(usize, At, AttackInfo)) {
    if singing(sim, *c, *song) {
        let ap = sim.circle_on_player(None, 1.0);
        sim.queue_attack(ai.clone(), ap, -1, 0, vec![]);
        sim.add_task((*c, At(*song), ai.clone()), ring, 90);
    }
}

fn c1(sim: &mut Sim, &c: &usize) {
    sim.add_energy(c, "barbara-c1", 1.0);
    sim.add_task(c, c1, 600);
}

impl Kit for Barbara {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if sim.chars[c].ascension >= 4 {
            sim.subscribe(Ev::ParticleReceived, "barbara-a4", c, |sim, _, &c| {
                if sim.status_duration(SONG_KEY) > 0 && st_of(sim, c).longer < 5 {
                    st_of(sim, c).longer += 1;
                    *sim.status.get_mut(SONG_KEY).expect("the song") += 60;
                }
            });
        }
        if sim.chars[c].cons >= 1 {
            sim.add_task(c, c1, 601);
        }
        Ok(())
    }

    fn next_queue_item_is_valid(&self, sim: &Sim, c: usize, _k: usize, a: Action, _p: &Params) -> KResult<()> {
        if a == Action::Charge && sim.player.last_action.typ == Action::Attack && sim.chars[c].normal_counter == 0 {
            return Err("need to use attack right before charge".into());
        }
        sim.default_next_queue_item_is_valid(c, a)
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let h = ATTACK_HITMARKS[n];
        let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Hydro, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, if n == 3 { 2.0 } else { 1.0 });
        sim.queue_attack(ai, ap, h, h, vec![cb((c, 1.0), heal_by_hit)]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], f[n][Action::Dash as usize]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let ai = hit(c, "Charge Attack", tag::EXTRA, Element::Hydro, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        let windup = if sim.current_state() == AnimState::NormalAttack { 14 } else { 0 };
        let ap = sim.circle_on_player(Some(pt(0.0, 5.0)), 3.0);
        let c4 = if sim.chars[c].cons >= 4 { cb(c, c4) } else { None };
        let h = CHARGE_HITMARK - windup;
        sim.queue_attack(ai, ap, h, h, vec![cb((c, 4.0), heal_by_hit), c4]);
        use Action::*;
        let f = table(89, &[(Dash, 56), (Jump, 56), (Swap, 55), (Skill, 88), (Burst, 87), (Charge, 88)]);
        Ok(abil_info_offset(f, CHARGE_HITMARK, -windup, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let l = sim.chars[c].talent_skill() as usize;
        let mut ai = hit(c, "Let the Show Begin♪ (Droplet)", tag::ELEMENTAL_ART, Element::Hydro, t::SKILL[l]);
        ai.icd_tag = icd::TAG_ELEMENTAL_ART;
        let ap = sim.circle_on_player(None, 3.0);
        for h in [42, 78] {
            sim.queue_attack(ai.clone(), ap.clone(), 5, h, vec![]);
        }
        ai.abil = "Let the Show Begin♪ (Melody Loop)".into();
        ai.attack_tag = tag::NONE;
        ai.mult = num(0.0);
        ai.hitlag_factor = 0.05;
        ai.hitlag_halt_frames = 3.0;
        ai.can_be_defense_halted = true;
        ai.is_deployable = true;
        let song = sim.f;
        let s = st_of(sim, c);
        (s.song, s.longer) = (song, 0);
        let bonus = sim.char_stat(c, st::HEAL);
        let heal = sim.char_max_hp(c) * t::SKILLHPP[l] + t::SKILLHP[l];
        sim.add_task(
            (c, At(song), heal, bonus, ai),
            |sim, (c, song, heal, bonus, ai)| {
                sim.add_global_status(SONG_KEY, SONG_DUR);
                if sim.chars[*c].ascension >= 1 {
                    sim.set_stam_mod("barb-a1-stam", sim.f + SONG_DUR, -0.12);
                }
                verse(sim, &(*c, *song, *heal, *bonus));
                ring(sim, &(*c, *song, ai.clone()));
            },
            3,
        );
        let mut cd = 1920;
        if sim.chars[c].cons >= 2 {
            for i in (0..sim.chars.len()).filter(|&i| i != c) {
                sim.add_mod(i, Mod::stat_const("barbara-c2", SONG_DUR, None, one_stat(st::HYDROP, 0.15)));
            }
            cd = 1632;
        }
        sim.set_cd_with_delay(c, Action::Skill, cd, 3);
        use Action::*;
        let f = table(55, &[(Walk, 54), (Dash, 4), (Jump, 5), (Swap, 53), (Skill, 54), (Attack, 54), (Charge, 54)]);
        Ok(abil_info(f, 4, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let bonus = sim.char_stat(c, st::HEAL);
        sim.add_task(
            (c, bonus),
            |sim, &(c, bonus)| {
                let l = sim.chars[c].talent_burst() as usize;
                let amount = sim.char_max_hp(c) * t::BURSTHPP[l] + t::BURSTHP[l];
                sim.heal_all_with(c, amount, bonus);
            },
            77,
        );
        sim.consume_energy(c, 6);
        sim.set_cd_with_delay(c, Action::Burst, 1200, 1);
        use Action::*;
        Ok(abil_info(table(195, &[(Attack, 141), (Charge, 140), (Skill, 141), (Dash, 160), (Jump, 160)]), 140, AnimState::Burst))
    }

    fn dash(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        sim.default_dash(c, p);
        use Action::*;
        Ok(abil_info(table(21, &[(Swap, 20), (Skill, 2), (Burst, 1), (Charge, 20)]), 1, AnimState::Dash))
    }
}
