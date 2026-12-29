//! Мидзуки (анемо, катализатор): навык — полёт во сне, пока он идёт, бьют облака, а рассеивание отряда сильнее;
//! взрыв раскладывает закуски. Созвездия — все шесть.

use crate::num::{Num, num};
use std::collections::BTreeMap;

use super::{PLAYER, abil_info, abil_info_offset, attack_info, table};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, Gadget, GadgetTyp, Snapshot, cb, gadget_fn};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::{Kind, Mod, stat_fn};
use crate::sim::react::STELLAR_SWIRL_KEY;
use crate::sim::tables::{icd, mizuki as t};
use crate::sim::types::{Action, AnimState, Element, Failure, Params, StrikeType, TargetKind, TargetRef, st, tag, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Mizuki;

#[derive(Clone)]
struct State {
    revelation: bool,
    particles: i32,
    extensions: i32,
    c1_em: Num,
    c2_bonus: Num,
    /// EM she shares with the team while dreaming, refreshed twice a second.
    shared_em: Num,
    c4_energy: i32,
    /// C6: her own CRIT Rate and CRIT DMG from EM above 500.
    c6_crit: (Num, Num),
    cloud: Option<(AttackInfo, Snapshot)>,
    cloud_src: i32,
    c2_src: i32,
}

crate::canon_struct!(State { revelation, particles, extensions, c1_em, c2_bonus, shared_em, c4_energy, c6_crit, cloud } time { cloud_src, c2_src });

const DREAM_KEY: &str = "dreamdrifter-state";
const PARTICLE_ICD_KEY: &str = "mizuki-particle-icd";
const SWIRL_BUFF_KEY: &str = "mizuki-swirl-buff";
const A1_ICD_KEY: &str = "mizuki-a1-icd";
const A4_KEY: &str = "mizuki-a4";
const A4_ICD_KEY: &str = "mizuki-a4-icd";
const REVELATION_KEY: &str = "mizuki-revelation";
const REVELATION_ICD_KEY: &str = "mizuki-revelation-icd";
const C1_KEY: &str = "mizuki-c1";
const C2_KEY: &str = "mizuki-c2";
const C6_KEY: &str = "mizuki-c6";
const BURST_KEY: &str = "mizuki-burst";
const CLOUD_INTERVAL: i32 = 44;
const ATTACK_HITMARKS: [i32; 3] = [7, 19, 37];
const CHARGE_HITMARK: i32 = 39;
const BURST_HITMARK: i32 = 93;
const SWIRLS: [(Ev, &str); 5] = [
    (Ev::SwirlPyro, "pyro"),
    (Ev::SwirlHydro, "hydro"),
    (Ev::SwirlElectro, "electro"),
    (Ev::SwirlCryo, "cryo"),
    (Ev::StellarSwirl, "stellar"),
];

fn attack_frames() -> [Frames; 3] {
    use Action::*;
    let a = table(34, &[(Aim, 7), (Jump, 7), (Attack, 18), (Charge, 20), (Skill, 10), (Burst, 9), (Dash, 10), (Swap, 13)]);
    let b = table(38, &[(Aim, 19), (Attack, 37), (Charge, 36), (Skill, 21), (Burst, 20), (Dash, 21), (Jump, 21), (Swap, 21)]);
    let c = table(98, &[(Aim, 37), (Attack, 73), (Skill, 41), (Burst, 40), (Dash, 41), (Jump, 41), (Walk, 72), (Swap, 41)]);
    [a, b, c]
}

fn charge_frames() -> Frames {
    use Action::*;
    table(81, &[(Attack, 62), (Charge, 62), (Skill, 62), (Burst, 60), (Dash, 37), (Jump, 37), (Swap, 64)])
}

fn skill_frames() -> Frames {
    table(50, &[(Action::Burst, 34), (Action::Swap, 30)])
}

fn burst_frames() -> Frames {
    use Action::*;
    table(94, &[(Attack, 93), (Charge, 92), (Skill, 93), (Dash, 91), (Jump, 93), (Walk, 92)])
}

pub fn new(sim: &mut Sim, c: usize, p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 3;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.body = super::body("yumemizukimizuki");
    let revelation = p.get("revelation").copied().unwrap_or(1) > 0;
    ch.state = Box::new(State {
        revelation,
        particles: 0,
        extensions: 0,
        c1_em: num(0.0),
        c2_bonus: num(0.0),
        shared_em: num(0.0),
        c4_energy: 0,
        c6_crit: (num(0.0), num(0.0)),
        cloud: None,
        cloud_src: 0,
        c2_src: 0,
    });
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn dream(sim: &Sim, c: usize) -> bool {
    sim.status_active(c, DREAM_KEY)
}

fn glimmer(sim: &Sim, c: usize) -> bool {
    sim.status_active(c, STELLAR_SWIRL_KEY)
}

fn hit(c: usize, abil: &str, attack_tag: u8, icd_tag: u16, mult: f64) -> AttackInfo {
    AttackInfo {
        actor: c,
        abil: abil.into(),
        attack_tag,
        icd_tag,
        icd_group: icd::GROUP_DEFAULT,
        strike_type: StrikeType::Default,
        element: Element::Anemo,
        durability: 25.0,
        mult: num(mult),
        hitlag_factor: 0.05,
        ..Default::default()
    }
}

fn particle_cb(c: usize) -> Option<crate::sim::combat::CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) || state(sim, c).particles <= 0 {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 30, false);
        st_of(sim, c).particles -= 1;
        let (d, key) = (sim.chars[c].particle_delay, sim.chars[c].key.clone());
        sim.queue_particle(&key, 1.0, Element::Anemo, d);
    })
}

fn wake(sim: &mut Sim, c: usize) {
    sim.delete_mod(c, DREAM_KEY);
    st_of(sim, c).cloud_src = -1;
}

fn cloud_task(sim: &mut Sim, c: usize, travel: i32, src: i32, delay: i32) {
    sim.queue_char_task(c, (c, travel, At(src)), |sim, &(c, travel, At(src))| {
            if state(sim, c).cloud_src != src || !dream(sim, c) {
                return;
            }
            let Some((ai, snap)) = state(sim, c).cloud.clone() else { return };
            let ap = sim.combat.circle_on_target(sim.primary(), None, 4.0);
            sim.queue_attack_with_snap(ai, snap, ap, travel, vec![particle_cb(c)]);
            cloud_task(sim, c, travel, src, CLOUD_INTERVAL);
        },
        delay,
    );
}

/// Every half a second of the dream the team's share is taken from her EM again.
fn share_em(sim: &mut Sim, c: usize, src: i32) {
    if !state(sim, c).revelation || state(sim, c).cloud_src != src || !dream(sim, c) {
        return;
    }
    let em = sim.non_extra_stat(c, st::EM) * 0.1;
    st_of(sim, c).shared_em = em;
    sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| share_em(sim, c, src), 30);
}

fn c6_update(sim: &mut Sim, c: usize) {
    let over = (sim.non_extra_stat(c, st::EM) - 500.0).max(0.0);
    st_of(sim, c).c6_crit = ((over * 0.0004).min(0.2), (over * 0.0016).min(0.8));
    sim.queue_char_task(c, c, |sim, &c| c6_update(sim, c), 30);
}

fn c1_task(sim: &mut Sim, c: usize, src: i32, delay: i32) {
    sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| {
            if state(sim, c).cloud_src != src || !dream(sim, c) {
                return;
            }
            let em = sim.char_stat(c, st::EM);
            st_of(sim, c).c1_em = em;
            let area = sim.circle_on_player(None, 12.0);
            for e in sim.combat.enemies_within(&area) {
                sim.enemy_add_status(e, C1_KEY, 180, true);
            }
            c1_task(sim, c, src, 210);
        },
        delay,
    );
}

fn c2_update(sim: &mut Sim, c: usize) {
    sim.queue_char_task(c, c, |sim, &c| {
            let bonus = sim.non_extra_stat(c, st::EM) * 0.0004;
            st_of(sim, c).c2_bonus = bonus;
            c2_update(sim, c);
        },
        30,
    );
}

fn c2_ticker(sim: &mut Sim, c: usize, src: i32) {
    if !dream(sim, c) || state(sim, c).c2_src != src {
        return;
    }
    let area = sim.circle_on_player(None, 20.0);
    for e in sim.combat.enemies_within(&area) {
        for ele in [Element::Pyro, Element::Hydro, Element::Electro, Element::Cryo, Element::Anemo] {
            sim.enemy_add_resist_mod(e, &format!("{C2_KEY}-{}", ele.name()), 60, true, ele, -0.20);
        }
    }
    sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| c2_ticker(sim, c, src), 42);
}

/// Закуска: статы — на момент появления; лежит у ног, поэтому её подбирают, как только можно, — через 18 кадров.
fn snack(sim: &mut Sim, c: usize) {
    let lvl = sim.chars[c].talent_burst() as usize;
    let mut ai = hit(c, "Munen Shockwave", tag::ELEMENTAL_BURST, icd::TAG_ELEMENTAL_BURST, t::SNACK_D_M_G[lvl]);
    let snap = sim.snapshot(c, &mut ai);
    let pos = sim.combat.pos_of(sim.primary());
    let mut g = Gadget::new(sim, pos, 2.5, GadgetTyp::YumemiSnack);
    g.duration = 4 * 60;
    g.touch_from = sim.f + 18;
    g.on_touch = Some(gadget_fn((ai, snap), |sim, key, (ai, snap)| {
        // a healthy character makes the snack explode, a hurt one eats it; with C4 both happen
        let c = ai.actor;
        let a = sim.player.active;
        let healthy = sim.hp_ratio(a) > 0.7;
        let c4 = sim.chars[c].cons >= 4;
        if c4 && state(sim, c).revelation {
            let mut to = None;
            for i in (0..sim.chars.len()).filter(|&i| i != c) {
                if sim.hp_ratio(i) > 0.0 && to.is_none_or(|t| sim.hp_ratio(i) < sim.hp_ratio(t)) {
                    to = Some(i);
                }
            }
            if let Some(to) = to {
                let hp = sim.char_stat(c, st::EM) * 2.66;
                sim.heal(c, to, hp);
            }
        }
        if healthy || c4 {
            let ap = sim.combat.circle_on_target(sim.primary(), None, 4.0);
            sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap, 0, vec![]);
        }
        if !healthy || c4 {
            let lvl = sim.chars[c].talent_burst() as usize;
            let hp = sim.char_stat(c, st::EM) * t::SNACK_HEAL_E_M[lvl] + t::SNACK_HEAL_FLAT[lvl];
            let bonus = sim.char_stat(c, st::HEAL) + if a == c { 1.0 } else { 0.0 };
            sim.heal_with(c, a, hp, bonus);
        }
        if sim.chars[c].cons >= 4 && state(sim, c).c4_energy > 0 {
            st_of(sim, c).c4_energy -= 1;
            sim.add_energy(c, "mizuki-c4", 5.0);
        }
        sim.kill_gadget(key);
    }));
    sim.add_gadget(g);
}

impl Kit for Mizuki {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        if state(sim, c).revelation {
            // her swirl strengthens the next skill hit, and in Radiance adds a stellar hit to it
            for (ev, _) in SWIRLS {
                sim.subscribe(ev, "mizuki-swirl", c, |sim, a, &c| {
                    let Args::Hit { target: TargetRef::Enemy(_), atk } = a else { return };
                    if atk.info.actor != c || sim.status_active(c, REVELATION_ICD_KEY) || sim.status_active(c, REVELATION_KEY) {
                        return;
                    }
                    sim.add_status(c, REVELATION_ICD_KEY, 150, true);
                    sim.queue_char_task(c, c, |sim, &c| sim.add_status(c, REVELATION_KEY, -1, false), 15);
                });
            }
            sim.subscribe(Ev::EnemyHit, "mizuki-on-skill-hit", c, |sim, a, &c| {
                let Args::Hit { target, atk } = a else { return };
                if atk.info.attack_tag != tag::ELEMENTAL_ART || atk.info.actor != c || !sim.status_active(c, REVELATION_KEY) {
                    return;
                }
                sim.queue_char_task(c, c, |sim, &c| sim.delete_mod(c, REVELATION_KEY), 15);
                atk.info.flat_dmg += sim.char_stat(c, st::EM) * 10.0;
                if !glimmer(sim, c) {
                    return;
                }
                let mut ai = hit(c, "Dreamdrifter (Stellar Swirl)", tag::DIRECT_STELLAR_SWIRL, icd::TAG_NONE, 10.0);
                ai.durability = 0.0;
                ai.poise_dmg = 30.0;
                ai.hitlag_factor = 0.0;
                ai.use_em = true;
                ai.ignore_def_percent = 1.0;
                let ap = sim.combat.single_target(sim.combat.key_of(*target));
                sim.queue_attack(ai, ap, 12, 12, vec![]);
            });
            for i in 0..sim.chars.len() {
                let amount = stat_fn(c, |sim, &c| {
                    if !dream(sim, c) {
                        return None;
                    }
                    let mut m = zero_stats();
                    m[st::EM] = state(sim, c).shared_em;
                    Some(m)
                });
                sim.add_mod(i, Mod::new("mizuki-revelation-share-em", -1, Kind::Stat { stat: None, extra: true, amount }));
            }
        }
        for i in 0..sim.chars.len() {
            let m = Mod::react(SWIRL_BUFF_KEY, -1, c, |sim, ai, &c| {
                if !dream(sim, c) || ai.amped || ai.catalyzed {
                    return num(0.0);
                }
                let lvl = sim.chars[c].talent_skill() as usize;
                let k = match ai.attack_tag {
                    tag::SWIRL_CRYO | tag::SWIRL_ELECTRO | tag::SWIRL_HYDRO | tag::SWIRL_PYRO => t::SWIRL_D_M_G[lvl],
                    tag::DIRECT_STELLAR_SWIRL | tag::REACTION_STELLAR_SWIRL => t::STELLAR_SWIRL_D_M_G[lvl],
                    _ => return num(0.0),
                };
                k * sim.char_stat(c, st::EM) * 0.01
            });
            sim.add_mod(i, m);
        }
        sim.subscribe(Ev::CharacterSwap, "mizuki-exit", c, |sim, a, &c| {
            let Args::Swap { prev, .. } = a else { return };
            if *prev == c && dream(sim, c) {
                wake(sim, c);
            }
        });
        if sim.chars[c].ascension >= 1 {
            for (ev, name) in SWIRLS {
                sim.subscribe(ev, &format!("mizuki-a1-swirl-{name}"), c, |sim, a, &c| {
                    let Args::Hit { target: TargetRef::Enemy(_), atk } = a else { return };
                    if atk.info.actor != c || !dream(sim, c) || state(sim, c).extensions <= 0 || sim.status_active(c, A1_ICD_KEY) {
                        return;
                    }
                    sim.add_status(c, A1_ICD_KEY, 18, true);
                    sim.extend_status(c, DREAM_KEY, 150);
                    st_of(sim, c).extensions -= 1;
                });
            }
        }
        if sim.chars[c].ascension >= 4 {
            sim.subscribe(Ev::EnemyHit, A4_KEY, c, |sim, a, &c| {
                let Args::Hit { target: TargetRef::Enemy(_), atk } = a else { return };
                if atk.info.actor == c || !dream(sim, c) || sim.status_active(c, A4_ICD_KEY) {
                    return;
                }
                sim.add_status(c, A4_ICD_KEY, 18, true);
                if matches!(atk.info.element, Element::Electro | Element::Hydro | Element::Pyro | Element::Cryo) {
                    let mut m = zero_stats();
                    m[st::EM] = num(100.0);
                    sim.add_mod(c, Mod::stat_const(A4_KEY, 240, Some(st::EM), m).hitlag());
                }
            });
        }
        if sim.chars[c].cons >= 1 {
            sim.subscribe(Ev::EnemyHit, C1_KEY, c, |sim, a, &c| {
                let Args::Hit { target: TargetRef::Enemy(e), atk } = a else { return };
                let e = *e;
                use tag::*;
                let k = match atk.info.attack_tag {
                    SWIRL_CRYO | SWIRL_ELECTRO | SWIRL_HYDRO | SWIRL_PYRO => 11.0,
                    REACTION_STELLAR_SWIRL if atk.info.element == Element::Anemo => 5.5,
                    _ => return,
                };
                if !sim.combat.enemies[e].status_active(C1_KEY, sim.f) || atk.info.flat_dmg == 0.0 {
                    return;
                }
                atk.info.flat_dmg += k * state(sim, c).c1_em;
                atk.info.abil += " (Mizuki C1)";
                sim.enemy_delete_status(e, C1_KEY);
                let mut ai = hit(c, "Mizuki C1 (Anemo)", NONE, icd::TAG_NONE, 10.0);
                ai.hitlag_factor = 0.0;
                ai.use_em = true;
                if glimmer(sim, c) {
                    ai.abil = "Mizuki C1 (Stellar Swirl)".into();
                    ai.attack_tag = DIRECT_STELLAR_SWIRL;
                    ai.mult = num(4.0);
                    ai.ignore_def_percent = 1.0;
                    ai.durability = 0.0;
                }
                let ap = sim.combat.single_target(sim.combat.key_of(TargetRef::Enemy(e)));
                sim.queue_attack(ai, ap, 0, 0, vec![]);
            });
        }
        if sim.chars[c].cons >= 2 {
            c2_update(sim, c);
            for i in (0..sim.chars.len()).filter(|&i| i != c) {
                let m = Mod::stat(C2_KEY, -1, None, c, |sim, &c| {
                    let mut m = zero_stats();
                    if !dream(sim, c) {
                        return None;
                    }
                    for s in [st::PYROP, st::HYDROP, st::ELECTROP, st::CRYOP] {
                        m[s] = state(sim, c).c2_bonus;
                    }
                    Some(m)
                });
                sim.add_mod(i, m);
            }
        }
        if sim.chars[c].cons >= 6 {
            sim.subscribe(Ev::EnemyHit, C6_KEY, c, |sim, a, &c| {
                let Args::Hit { target: TargetRef::Enemy(_), atk } = a else { return };
                use tag::*;
                if dream(sim, c) && matches!(atk.info.attack_tag, SWIRL_CRYO | SWIRL_ELECTRO | SWIRL_HYDRO | SWIRL_PYRO) {
                    atk.snapshot.stats[st::CR] = num(0.3);
                    atk.snapshot.stats[st::CD] = num(1.0);
                }
            });
            sim.subscribe(Ev::SpecialReactionAttack, "mizuki-c6-stellarswirl", c, |sim, a, &c| {
                let Args::Hit { atk, .. } = a else { return };
                if dream(sim, c) && atk.info.attack_tag == tag::REACTION_STELLAR_SWIRL {
                    atk.snapshot.stats[st::CR] += 0.1;
                    atk.snapshot.stats[st::CD] += 0.2;
                }
            });
            for i in 0..sim.chars.len() {
                let m = Mod::attack(C6_KEY, -1, (), |_, atk, _, _| {
                    let mut m = zero_stats();
                    m[st::CR] = num(0.1);
                    m[st::CD] = num(0.2);
                    (atk.info.attack_tag == tag::DIRECT_STELLAR_SWIRL).then_some(m)
                });
                sim.add_mod(i, m);
            }
            if state(sim, c).revelation {
                c6_update(sim, c);
                let amount = stat_fn(c, |sim, &c| {
                    let mut m = zero_stats();
                    (m[st::CR], m[st::CD]) = state(sim, c).c6_crit;
                    Some(m)
                });
                sim.add_mod(c, Mod::new("mizuki-c6-revelation", -1, Kind::Stat { stat: None, extra: true, amount }));
            }
        }
        Ok(())
    }

    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if dream(sim, c) {
            // повторный навык обрывает сон; из остального можно рывок, смену и взрыв
            if a == Action::Skill {
                return (true, Failure::None);
            }
            if !matches!(a, Action::Dash | Action::Swap | Action::Burst | Action::Walk) {
                return (false, Failure::None);
            }
        }
        sim.default_action_ready(c, a, p)
    }

    fn attack(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let travel = p.get("travel").copied().unwrap_or(10) as i32;
        let n = sim.chars[c].normal_counter as usize;
        let lvl = sim.chars[c].talent_attack() as usize;
        let mut ai = hit(c, &format!("Normal {n}"), tag::NORMAL, icd::TAG_NORMAL_ATTACK, t::ATTACK[n][lvl]);
        ai.is_deployable = true;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 0.7);
        sim.queue_attack(ai, ap, ATTACK_HITMARKS[n], ATTACK_HITMARKS[n] + travel, vec![]);
        let fr = attack_frames();
        let info = attack_info(sim, c, &fr, fr[n][Action::Invalid as usize], ATTACK_HITMARKS[n]);
        sim.chars[c].advance_normal_index();
        Ok(info)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_attack() as usize;
        let ai = hit(c, "Charge", tag::EXTRA, icd::TAG_NONE, t::CHARGE[lvl]);
        let skip = if sim.current_state() == AnimState::Idle { 0 } else { 14 };
        let ap = sim.combat.circle_on_target(sim.primary(), None, 3.5);
        sim.queue_attack(ai, ap, CHARGE_HITMARK - skip, CHARGE_HITMARK - skip, vec![]);
        let fr = charge_frames();
        Ok(abil_info_offset(fr, fr[Action::Dash as usize], -skip, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        let fr = skill_frames();
        let info = abil_info(fr, fr[Action::Swap as usize], AnimState::Skill);
        if dream(sim, c) {
            wake(sim, c);
            return Ok(info);
        }
        let lvl = sim.chars[c].talent_skill() as usize;
        let mut ai = hit(c, "Aisa Utamakura Pilgrimage", tag::ELEMENTAL_ART, icd::TAG_NONE, t::SKILL[lvl]);
        ai.poise_dmg = 30.0;
        let ap = sim.circle_on_player(None, 5.5);
        sim.queue_attack(ai, ap, 0, 2, vec![particle_cb(c)]);
        let a1 = sim.chars[c].ascension >= 1;
        let s = st_of(sim, c);
        s.particles = 4;
        if a1 {
            s.extensions = 2;
        }
        sim.add_status(c, DREAM_KEY, 300, true);
        // облака бьют статами на момент навыка
        let mut ai = hit(c, "Dreamdrifter Continuous Attack", tag::ELEMENTAL_ART, icd::TAG_ELEMENTAL_ART, t::CLOUD_D_M_G[lvl]);
        ai.icd_group = icd::GROUP_MIZUKI_SKILL;
        ai.poise_dmg = 20.0;
        let snap = sim.snapshot(c, &mut ai);
        let src = sim.f;
        let s = st_of(sim, c);
        s.cloud = Some((ai, snap));
        s.cloud_src = src;
        cloud_task(sim, c, p.get("travel").copied().unwrap_or(30) as i32, src, 18);
        share_em(sim, c, src);
        if sim.chars[c].cons >= 1 {
            c1_task(sim, c, src, 4);
        }
        if sim.chars[c].cons >= 2 && state(sim, c).revelation {
            st_of(sim, c).c2_src = src;
            c2_ticker(sim, c, src);
        }
        sim.set_cd_with_delay(c, Action::Skill, 15 * 60, 23);
        Ok(info)
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let lvl = sim.chars[c].talent_burst() as usize;
        let mut ai = hit(c, "Anraku Secret Spring Therapy", tag::ELEMENTAL_BURST, icd::TAG_NONE, t::BURST_D_M_G[lvl]);
        ai.durability = 50.0;
        ai.poise_dmg = 100.0;
        let ap = sim.combat.circle_on_target(sim.primary(), None, 8.0);
        sim.queue_attack(ai, ap, BURST_HITMARK, BURST_HITMARK, vec![]);
        sim.add_status(c, BURST_KEY, 12 * 60, false);
        st_of(sim, c).c4_energy = 4;
        for i in (90..=12 * 60).step_by(90) {
            sim.add_task(c, |sim, &c| snack(sim, c), BURST_HITMARK + i);
        }
        sim.consume_energy(c, 4);
        sim.set_cd_with_delay(c, Action::Burst, 15 * 60, 1);
        let fr = burst_frames();
        Ok(abil_info(fr, fr[Action::Dash as usize], AnimState::Burst))
    }
}
