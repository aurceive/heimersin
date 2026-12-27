//! Lauma (dendro, catalyst): blooms of the party become Lunar-Blooms. Her skill leaves a sanctuary that hits off
//! the field and lowers the resistance to dendro and hydro; held, it spends dew. Her burst sings Pale Hymns, and
//! each one adds her mastery to one hit of bloom.

use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info, hit, normal_cancel, one_stat, set, table};
use crate::num::{Real, num};
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::bloom::LUNAR_BLOOM_ENABLE_KEY;
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, CbFn, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::mods::Mod;
use crate::sim::tables::{icd, lauma as t};
use crate::sim::types::{Action, AnimState, Element, Params, TargetKind, TargetRef, st, tag, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Lauma;

#[derive(Clone)]
struct State {
    /// The charged attack turns her into a deer.
    deer_ready: bool,
    is_deer: bool,
    deer_src: i32,
    skill_src: i32,
    moon_song: i64,
    moon_song_src: i32,
    c6_hits: i32,
    /// Pale Hymns in the order they are spent: of C6, of Moonsong, of the burst.
    hymns: [i64; 3],
    hymn_src: [At; 3],
}

crate::canon_struct!(State { deer_ready, is_deer, moon_song, c6_hits, hymns, hymn_src } time { deer_src, skill_src, moon_song_src });

const C6: usize = 0;
const MOONSONG: usize = 1;
const BURST: usize = 2;

const A1_KEY: &str = "light-for-the-frosty-night";
const BURST_KEY: &str = "lauma-burst";
const MOONSONG_ICD_KEY: &str = "moonsong-icd";
const PARTICLE_ICD_KEY: &str = "lauma-frostgrove-sanctuary-particle-icd";
const C1_KEY: &str = "lauma-c1";
const C1_ICD_KEY: &str = "lauma-c1-icd";
const C4_ICD_KEY: &str = "lauma-c4-icd";
const C6_HIT: &str = "Frostgrove Sanctuary C6";

const ATTACK_HITMARKS: [i32; 3] = [14, 11, 16];
const ATTACK_WIDTH: [f64; 3] = [2.0, 2.0, 2.8];
const HYMNS_LAST: i32 = 15 * 60;
const DEER_FRAME: i32 = 49;

fn attack_frames() -> [Frames; 3] {
    use Action::*;
    [
        set(set(normal_cancel(14, 29), Charge, 17), Walk, 26),
        set(set(normal_cancel(11, 33), Charge, 19), Walk, 28),
        set(normal_cancel(16, 38), Charge, 33),
    ]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 3;
    ch.skill_con = 5;
    ch.burst_con = 3;
    ch.moonsign = 1;
    ch.body = super::body("lauma");
    ch.state = Box::new(State {
        deer_ready: true,
        is_deer: false,
        deer_src: 0,
        skill_src: 0,
        moon_song: 0,
        moon_song_src: -1,
        c6_hits: 0,
        hymns: [0; 3],
        hymn_src: [At(0); 3],
    });
    Ok(())
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

/// Direct Lunar-Bloom damage of her mastery.
fn lunar(c: usize, abil: &str, mult: f64) -> AttackInfo {
    AttackInfo { durability: 0.0, use_em: true, ignore_def_percent: 1.0, ..hit(c, abil, tag::DIRECT_LUNAR_BLOOM, Element::Dendro, mult) }
}

fn is_bloom(attack_tag: u8) -> bool {
    matches!(attack_tag, tag::BLOOM | tag::HYPERBLOOM | tag::BURGEON)
}

// --- Pale Hymns ---

fn hymns(sim: &Sim, c: usize) -> i64 {
    state(sim, c).hymns.iter().sum()
}

/// `add`: on top of what is left there.
fn give_hymns(sim: &mut Sim, c: usize, kind: usize, n: i64, add: bool) {
    let src = sim.f;
    let s = st_of(sim, c);
    s.hymns[kind] = n + if add { s.hymns[kind] } else { 0 };
    s.hymn_src[kind] = At(src);
    sim.queue_char_task(
        c,
        (c, kind, At(src)),
        |sim, &(c, kind, At(src))| {
            let s = st_of(sim, c);
            if s.hymn_src[kind].0 == src {
                s.hymns[kind] = 0;
            }
        },
        HYMNS_LAST,
    );
}

fn spend_hymn(sim: &mut Sim, c: usize) {
    if let Some(n) = st_of(sim, c).hymns.iter_mut().find(|n| **n > 0) {
        *n -= 1;
    }
}

/// Moonsong turns into hymns once a burst; while it can't, it waits for 15 seconds.
fn sing(sim: &mut Sim, c: usize) -> bool {
    let n = state(sim, c).moon_song;
    if n <= 0 || !sim.status_active(c, BURST_KEY) || sim.status_active(c, MOONSONG_ICD_KEY) {
        return false;
    }
    give_hymns(sim, c, MOONSONG, n * 6, false);
    let left = sim.mod_duration(c, BURST_KEY);
    sim.add_status(c, MOONSONG_ICD_KEY, left, true);
    let s = st_of(sim, c);
    s.moon_song = 0;
    s.moon_song_src = -1;
    true
}

fn add_moonsong(sim: &mut Sim, c: usize, n: i64) {
    if n <= 0 {
        return;
    }
    let src = sim.f;
    let s = st_of(sim, c);
    s.moon_song = n;
    s.moon_song_src = src;
    if !sing(sim, c) {
        sim.queue_char_task(
            c,
            (c, At(src)),
            |sim, &(c, At(src))| {
                let s = st_of(sim, c);
                if s.moon_song_src == src {
                    s.moon_song = 0;
                }
            },
            15 * 60,
        );
    }
}

// --- skill ---

fn shred_cb(sim: &Sim, c: usize) -> Option<CbFn> {
    cb(t::SKILL_RES_SHRED[sim.chars[c].talent_skill() as usize], |sim, a, &v| {
        let TargetRef::Enemy(e) = a.target else { return };
        sim.enemy_add_resist_mod(e, "lauma-skill-shred-dendro", 10 * 60, true, Element::Dendro, -v);
        sim.enemy_add_resist_mod(e, "lauma-skill-shred-hydro", 10 * 60, true, Element::Hydro, -v);
    })
}

fn sanctuary(sim: &mut Sim, c: usize, src: i32) {
    if state(sim, c).skill_src != src {
        return;
    }
    let lvl = sim.chars[c].talent_skill() as usize;
    let mut ai = hit(c, "Frostgrove Sanctuary", tag::ELEMENTAL_ART_HOLD, Element::Dendro, t::FROSTGROVE_SANCTUARY_ATK[lvl]);
    ai.flat_dmg = sim.char_stat(c, st::EM) * t::FROSTGROVE_SANCTUARY_E_M[lvl];
    let particle = cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 198, true);
        let n = if sim.roll("lauma-particle", 0.3) { 2.0 } else { 1.0 };
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("lauma", n, Element::Dendro, d);
    });
    let c4 = cb(c, |sim, _, &c| {
        if !sim.status_active(c, C4_ICD_KEY) {
            sim.add_energy(c, "lauma-c4", 5.0);
            sim.add_status(c, C4_ICD_KEY, 300, true);
        }
    });
    let cons = sim.chars[c].cons;
    let ap = sim.combat.circle_on_target(PLAYER, None, 6.0);
    let cbs = vec![particle, shred_cb(sim, c), c4.filter(|_| cons >= 4)];
    sim.queue_attack(ai, ap, 0, 0, cbs);
    if cons >= 6 && state(sim, c).c6_hits < 8 {
        st_of(sim, c).c6_hits += 1;
        let ap = sim.combat.circle_on_target(PLAYER, None, 6.0);
        sim.queue_attack(lunar(c, C6_HIT, 1.85), ap, 16, 16, vec![cb(c, |sim, _, &c| give_hymns(sim, c, C6, 2, true))]);
    }
}

fn hold(sim: &mut Sim, c: usize) -> ActionInfo {
    const HIT: i32 = 45;
    const SPENT: i32 = 29;
    let ai = hit(c, "Hymn of Eternal Rest (Hold)", tag::ELEMENTAL_ART_HOLD, Element::Dendro, t::SKILL_HOLD1[sim.chars[c].talent_skill() as usize]);
    let ap = sim.combat.circle_on_target(PLAYER, None, 6.0);
    let cbs = vec![shred_cb(sim, c)];
    sim.queue_attack(ai, ap, HIT, HIT, cbs);
    sim.queue_char_task(
        c,
        c,
        |sim, &c| {
            let n = sim.player.dew.spend(3);
            add_moonsong(sim, c, n);
            let mult = t::SKILL_HOLD2[sim.chars[c].talent_skill() as usize] * n as f64;
            let ap = sim.combat.circle_on_target(PLAYER, None, 6.0);
            let cbs = vec![shred_cb(sim, c)];
            sim.queue_attack(lunar(c, "Hymn of Eternal Rest (Hold) (Lunar-Bloom)", mult), ap, HIT - SPENT, HIT - SPENT, cbs);
        },
        SPENT,
    );
    use Action::*;
    let f = table(64, &[(Attack, 57), (Charge, 57), (Burst, 58), (Jump, 57), (Walk, 58), (Swap, 56)]);
    abil_info(f, 56, AnimState::Skill)
}

// --- deer ---

/// The deer spends stamina every frame. In gcsim it goes on even after she has turned back, up to the next
/// deer; in the game it stops, and here too.
fn run_as_deer(sim: &mut Sim, c: usize, src: i32) {
    if state(sim, c).deer_src != src || !state(sim, c).is_deer {
        return;
    }
    let cost = 25.0 / 60.0 * if sim.chars[c].cons >= 1 { 0.6 } else { 1.0 };
    if sim.player.stam < cost {
        end_deer(sim, c);
    }
    sim.use_stam(cost, Action::Wait);
    sim.add_task((c, At(src)), |sim, &(c, At(src))| run_as_deer(sim, c, src), 1);
}

fn end_deer(sim: &mut Sim, c: usize) {
    if !std::mem::take(&mut st_of(sim, c).is_deer) {
        return;
    }
    let cut = if sim.chars[c].ascension >= 4 { (sim.char_stat(c, st::EM) * 0.0002).min(0.2).pin() } else { 0.0 };
    sim.add_task(c, |sim, &c| st_of(sim, c).deer_ready = true, (240.0 * (1.0 - cut)) as i32);
}

fn become_deer(sim: &mut Sim, c: usize) -> ActionInfo {
    let lasts: i32 = 600 + if sim.chars[c].cons >= 1 { 300 } else { 0 };
    let src = sim.f;
    let s = st_of(sim, c);
    s.deer_ready = false;
    s.deer_src = src;
    sim.queue_char_task(
        c,
        (c, At(src)),
        |sim, &(c, At(src))| {
            st_of(sim, c).is_deer = true;
            run_as_deer(sim, c, src);
        },
        DEER_FRAME,
    );
    sim.queue_char_task(
        c,
        (c, At(src)),
        |sim, &(c, At(src))| {
            if state(sim, c).deer_src == src {
                end_deer(sim, c);
            }
        },
        DEER_FRAME + lasts,
    );
    use Action::*;
    let f = table(64, &[(Attack, 61), (Charge, 63), (Burst, 63), (Skill, 63), (Swap, DEER_FRAME), (Jump, DEER_FRAME)]);
    abil_info(f, DEER_FRAME, AnimState::ChargeAttack)
}

impl Kit for Lauma {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        sim.custom.insert(LUNAR_BLOOM_ENABLE_KEY.into(), 1.0);
        let (cons, gleam) = (sim.chars[c].cons, sim.moonsign_level() >= 2);
        sim.subscribe(Ev::EnemyHit, "lauma-lunarbloom-bonus", (c, cons >= 6 && gleam), |sim, a, &(c, c6)| {
            let Args::Hit { atk, .. } = a else { return };
            if atk.info.attack_tag == tag::DIRECT_LUNAR_BLOOM {
                atk.info.base_dmg_bonus += (sim.char_stat(c, st::EM) * 0.000175).min(0.14);
                if c6 {
                    atk.info.elevation += 0.25;
                }
            }
        });
        if sim.chars[c].ascension >= 1 {
            if gleam {
                for i in 0..sim.chars.len() {
                    let m = Mod::attack("lauma-a1-ascendant", -1, (), |_, atk, _, _| {
                        (atk.info.attack_tag == tag::DIRECT_LUNAR_BLOOM).then(|| {
                            let mut m = zero_stats();
                            (m[st::CR], m[st::CD]) = (num(0.1), num(0.2));
                            m
                        })
                    });
                    sim.add_mod(i, m);
                }
            } else {
                sim.subscribe(Ev::EnemyHit, "lauma-a1-reaction-dmg-buff", c, |sim, a, &c| {
                    let Args::Hit { target: TargetRef::Enemy(_), atk } = a else { return };
                    if sim.status_active(c, A1_KEY) && is_bloom(atk.info.attack_tag) {
                        atk.snapshot.stats[st::CR] += 0.15;
                        atk.snapshot.stats[st::CD] = num(1.0);
                    }
                });
            }
        }
        if sim.chars[c].ascension >= 4 {
            // the mastery she enters the fight with
            let v = (sim.char_stat(c, st::EM) * 0.004).min(0.32);
            let m = Mod::attack("lauma-a4", -1, v, |_, atk, _, &v| {
                matches!(atk.info.attack_tag, tag::ELEMENTAL_ART | tag::ELEMENTAL_ART_HOLD).then(|| one_stat(st::DMGP, v))
            });
            sim.add_mod(c, m);
        }
        if cons >= 1 {
            sim.subscribe(Ev::LunarBloom, "lauma-c1", c, |sim, a, &c| {
                if !matches!(a, Args::Hit { target: TargetRef::Enemy(_), .. }) || !sim.status_active(c, C1_KEY) || sim.status_active(c, C1_ICD_KEY) {
                    return;
                }
                sim.add_status(c, C1_ICD_KEY, 114, true);
                let amount = 5.0 * sim.char_stat(c, st::EM);
                sim.add_task((c, amount), |sim, &(c, amount)| sim.heal(c, sim.player.active, amount), 5);
            });
        }
        if cons >= 2 && gleam {
            for i in 0..sim.chars.len() {
                let m = Mod::react("lauma-c2-lunarbloom-buff", -1, (), |_, ai, _| num(if ai.attack_tag == tag::DIRECT_LUNAR_BLOOM { 0.4 } else { 0.0 }));
                sim.add_mod(i, m);
            }
        }
        sim.subscribe(Ev::EnemyHit, "lauma-pale-hymn-buff", c, |sim, a, &c| {
            let Args::Hit { target: TargetRef::Enemy(_), atk } = a else { return };
            if hymns(sim, c) <= 0 {
                return;
            }
            let (lvl, c2) = (sim.chars[c].talent_burst() as usize, sim.chars[c].cons >= 2);
            let k = match atk.info.attack_tag {
                tag::DIRECT_LUNAR_BLOOM => t::LUNAR_BLOOM_DMG_INCREASE[lvl] + if c2 { 4.0 } else { 0.0 },
                x if is_bloom(x) || x == tag::BOUNTIFUL_CORE => t::BLOOM_DMG_INCREASE[lvl] + if c2 { 5.0 } else { 0.0 },
                _ => return,
            };
            atk.info.flat_dmg += sim.char_stat(c, st::EM) * k;
            if atk.info.abil != C6_HIT {
                spend_hymn(sim, c);
            }
        });
        sim.subscribe(Ev::ActionExec, "lauma-exit-deer-state", c, |sim, a, &c| {
            let Args::Action { action, .. } = a else { return };
            if sim.player.active == c && !matches!(action, Action::Jump | Action::Walk) {
                end_deer(sim, c);
            }
        });
        sim.subscribe(Ev::CharacterSwap, "lauma-exit-deer-state-swap", c, |sim, a, &c| {
            if matches!(a, Args::Swap { prev, .. } if *prev == c) {
                end_deer(sim, c);
            }
        });
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let ai = if sim.chars[c].cons >= 6 && hymns(sim, c) > 0 {
            spend_hymn(sim, c);
            lunar(c, "Normal C6 Pale Hymn", 1.5)
        } else {
            let mut ai = hit(c, format!("Normal {n}"), tag::NORMAL, Element::Dendro, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
            ai.icd_tag = icd::TAG_NORMAL_ATTACK;
            ai
        };
        let ap = sim.combat.box_hit(PLAYER, sim.primary(), None, ATTACK_WIDTH[n], 8.0);
        sim.queue_attack(ai, ap, ATTACK_HITMARKS[n], ATTACK_HITMARKS[n], vec![]);
        let f = attack_frames();
        let r = attack_info(sim, c, &f, f[n][Action::Invalid as usize], ATTACK_HITMARKS[n]);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if state(sim, c).deer_ready {
            return Ok(become_deer(sim, c));
        }
        let ai = hit(c, "Charge Attack", tag::EXTRA, Element::Dendro, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        let ap = sim.combat.box_hit(PLAYER, sim.primary(), None, 2.8, 8.0);
        sim.queue_attack(ai, ap, 68, 73, vec![]);
        const DONE: i32 = 67;
        use Action::*;
        let f = table(68, &[(Attack, DONE), (Skill, DONE), (Burst, DONE), (Dash, DONE), (Jump, DONE), (Swap, DONE)]);
        Ok(ActionInfo::new(
            (c, f),
            |sim, a, (c, f)| if a == Charge && state(sim, *c).deer_ready { DONE } else { f[a as usize] },
            68,
            DONE,
            AnimState::ChargeAttack,
        ))
    }

    fn skill(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        sim.add_status(c, C1_KEY, 20 * 60, true);
        sim.add_status(c, A1_KEY, 20 * 60, true);
        let src = sim.f;
        let s = st_of(sim, c);
        s.skill_src = src;
        if sim.chars[c].cons >= 6 {
            let s = st_of(sim, c);
            s.hymns[C6] = 0;
            s.hymn_src[C6] = At(0);
            s.c6_hits = 0;
        }
        for i in 0..8 {
            sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| sanctuary(sim, c, src), 62 + 117 * i);
        }
        // held without dew, it is the usual one; gcsim stops the fight here
        let r = if p.get("hold").copied().unwrap_or(0) == 0 || sim.player.dew.total() == 0 {
            let ai = hit(c, "Hymn of Hunting (Press)", tag::ELEMENTAL_ART, Element::Dendro, t::SKILL_PRESS[sim.chars[c].talent_skill() as usize]);
            let ap = sim.combat.circle_on_target(PLAYER, None, 6.0);
            let cbs = vec![shred_cb(sim, c)];
            sim.queue_attack(ai, ap, 16, 16, cbs);
            use Action::*;
            let f = table(42, &[(Attack, 38), (Charge, 38), (Burst, 38), (Dash, 37), (Jump, 38), (Walk, 38), (Swap, 36)]);
            abil_info(f, 36, AnimState::Skill)
        } else {
            hold(sim, c)
        };
        sim.set_cd_with_delay(c, Action::Skill, 12 * 60, 13);
        Ok(r)
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.delete_mod(c, BURST_KEY);
        sim.delete_mod(c, MOONSONG_ICD_KEY);
        sim.add_task(
            c,
            |sim, &c| {
                give_hymns(sim, c, BURST, 18, false);
                sim.add_status(c, BURST_KEY, HYMNS_LAST, true);
                sing(sim, c);
                if sim.chars[c].cons >= 1 {
                    sim.add_status(c, C1_KEY, 20 * 60, true);
                }
            },
            96,
        );
        sim.consume_energy(c, 8);
        sim.set_cd(c, Action::Burst, 15 * 60);
        use Action::*;
        let f = table(115, &[(Attack, 111), (Charge, 110), (Skill, 110), (Dash, 111), (Walk, 111), (Swap, 109)]);
        Ok(ActionInfo::new(
            (c, f),
            |sim, a, (c, f)| if a == Charge && state(sim, *c).deer_ready { 115 } else { f[a as usize] },
            115,
            109,
            AnimState::Burst,
        ))
    }

    fn dash(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if state(sim, c).is_deer {
            return Err("lauma: the deer can't dash".into());
        }
        Ok(sim.default_dash(c, p))
    }

    fn jump(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        if state(sim, c).is_deer {
            return Err("lauma: the jump of the deer is not implemented".into());
        }
        sim.default_jump(c, p)
    }

    fn action_stam(&self, sim: &Sim, c: usize, a: Action, _p: &Params) -> f64 {
        if a == Action::Charge && state(sim, c).deer_ready { 0.0 } else { sim.default_action_stam(c, a) }
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" || k == "yelan-n0" { 10 } else { 0 }
    }
}
