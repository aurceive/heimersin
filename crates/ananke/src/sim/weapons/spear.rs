//! Polearms.

use super::catalyst::frost_proc;
use super::claymore::{leaf, nagamasa};
use super::*;
use crate::sim::types::{AuraMod, ZERO_DUR};

pub(super) const KEYS: [&str; 28] = [
    "beginnersprotector", "blackcliffpole", "blacktassel", "bloodsoakedruins", "calamityqueller", "crescentpike",
    "dialoguesofthedesertsages", "disasterandremorse", "dragonspinespear", "frostbreath", "halberd", "ironpoint", "kitaincrossspear",
    "lithicspear", "lumidouceelegy", "moonpiercer", "mountainbracingbolt", "prospectorsdrill", "prototypestarglitter",
    "rightfulreward", "royalspear", "sacrificersstaff", "staffofthescarletsands", "skywardspine", "symphonistofscents",
    "tamayurateinoohanashi", "vortexvanquisher", "wavebreakersfin",
];

pub(super) fn new(sim: &mut Sim, c: usize, key: &str, r: f64, ck: &str) -> bool {
    match key {
        // no passive; a kill never happens
        "beginnersprotector" | "blacktassel" | "ironpoint" | "blackcliffpole" => {}
        // all in `init`
        "frostbreath" | "lithicspear" | "wavebreakersfin" => {}
        "royalspear" => royal(sim, c, r),
        "vortexvanquisher" => golden_majesty(sim, c, r),
        "bloodsoakedruins" => {
            let k = format!("bloodsoakedruins-{ck}");
            sim.subscribe(Ev::Burst, &k, (c, 0.24 + 0.12 * r), |sim, _, &(c, v)| {
                if on_field(sim, c) {
                    react(sim, c, "bloodsoakedruins-lc", 210, LUNAR_CHARGED, v);
                }
            });
            sim.subscribe(Ev::LunarCharged, &k, (c, 0.21 + 0.07 * r, 11.0 + r), |sim, a, &(c, cd, energy)| {
                if own(a, c).is_none() || !on_field(sim, c) {
                    return;
                }
                timed(sim, c, "bloodsoakedruins-cd", 360, stats(&[(st::CD, cd)]));
                if ready(sim, c, "bloodsoakedruins-energy-icd", 840) {
                    sim.add_energy(c, "bloodsoakedruins", energy);
                }
            });
        }
        "calamityqueller" => {
            always(sim, c, "calamity-dmg", elemental(num(0.09 + 0.03 * r)));
            sim.subscribe(Ev::Skill, &format!("calamity-queller-{ck}"), (c, 0.024 + 0.008 * r), |sim, _, &(c, each)| {
                if !on_field(sim, c) {
                    return;
                }
                let f = sim.f;
                w(sim, c).src = f;
                let expired = |sim: &mut Sim, &(c, f): &(usize, i32)| {
                    let s = w(sim, c);
                    if s.src == f {
                        s.n = 0;
                    }
                };
                sim.queue_char_task(c, (c, f), expired, 1200);
                sim.queue_char_task(c, c, |sim, &c| calamity(sim, c), 60);
                let m = Mod::stat("calamity-consummation", 1200, None, (c, each), |sim, &(c, each)| {
                    let k = if on_field(sim, c) { 1.0 } else { 2.0 };
                    Some(stats(&[(st::ATKP, each * count(sim, c) * k)]))
                });
                sim.add_mod(c, m.hitlag());
            });
        }
        "crescentpike" => {
            const BUFF: &str = "crescent-pike-buff";
            sim.subscribe(Ev::ParticleReceived, &format!("cp-{ck}"), c, |sim, _, &c| {
                if on_field(sim, c) {
                    status(sim, c, BUFF, 300);
                }
            });
            sim.subscribe(Ev::EnemyDamage, &format!("cpp-{ck}"), (c, 0.15 + 0.05 * r), |sim, a, &(c, mult)| {
                let Args::Damage { target, atk, amount } = a else { return };
                let t = *target;
                if atk.info.actor != c || !has(NA | CA, atk.info.attack_tag) || *amount == 0.0 {
                    return;
                }
                if sim.status_active(c, BUFF) {
                    single(sim, proc_info(c, "Crescent Pike Proc", mult), t);
                }
            });
        }
        "dialoguesofthedesertsages" => {
            sim.subscribe(Ev::Heal, &format!("dialoguesofthedesertsages-{ck}"), (c, 6.0 + 2.0 * r), |sim, a, &(c, energy)| {
                if matches!(a, Args::Heal { by, .. } if *by == c) && ready(sim, c, "dialoguesofthedesertsages-icd", 600) {
                    sim.add_energy(c, "dialoguesofthedesertsages", energy);
                }
            });
        }
        "disasterandremorse" => {
            const PATH: &str = "path-of-conflict";
            const UNFORGIVABLE: &str = "unforgivable";
            const IRREPARABLE: &str = "irreparable";
            let bonus = 0.40 + 0.10 * (r - 1.0);
            let k = format!("disaster-remorse-{ck}");
            sim.subscribe(Ev::Skill, &k, (c, bonus), |sim, _, &(c, bonus)| {
                if !on_field(sim, c) || !ready(sim, c, "disaster-remorse-proc", 18 * 60) {
                    return;
                }
                status(sim, c, PATH, 17 * 60);
                for (key, mask) in [(UNFORGIVABLE, NA | CA), (IRREPARABLE, SKILL | BURST)] {
                    let m = Mod::attack(key, 180, (mask, bonus), |sim, atk, _, &(mask, bonus)| {
                        let k = if sim.hexerei_count() >= 2 { 1.75 } else { 1.0 };
                        has(mask, atk.info.attack_tag).then(|| stats(&[(st::DMGP, bonus * k)]))
                    });
                    sim.add_mod(c, m.hitlag());
                }
                let gone = |sim: &mut Sim, &c: &usize| {
                    sim.delete_mod(c, UNFORGIVABLE);
                    sim.delete_mod(c, IRREPARABLE);
                };
                sim.queue_char_task(c, c, gone, 17 * 60);
            });
            sim.subscribe(Ev::EnemyHit, &format!("{k}-extend"), c, |sim, a, &c| {
                let Some((TargetRef::Enemy(_), t)) = own(a, c) else { return };
                if !sim.status_active(c, PATH) {
                    return;
                }
                if has(NA | CA, t) && ready(sim, c, "disaster-remorse-na-ca-icd", 6) {
                    sim.extend_status(c, IRREPARABLE, 60);
                }
                if has(SKILL | BURST, t) && ready(sim, c, "disaster-remorse-skill-burst-icd", 6) {
                    sim.extend_status(c, UNFORGIVABLE, 60);
                }
            });
            sim.subscribe(Ev::CharacterSwap, &format!("{k}-swap"), c, |sim, a, &c| {
                if matches!(a, Args::Swap { prev, .. } if *prev == c) {
                    for key in [UNFORGIVABLE, IRREPARABLE, PATH] {
                        sim.delete_mod(c, key);
                    }
                }
            });
        }
        "dragonspinespear" => frost_proc(sim, c, "Dragonspine Proc", &format!("dragonspine-{ck}"), r, (0.65 + 0.15 * r, 1.6 + 0.4 * r)),
        "halberd" => {
            sim.subscribe(Ev::EnemyDamage, &format!("halberd-{ck}"), (c, 1.2 + 0.4 * r), |sim, a, &(c, mult)| {
                let Some((t, tag::NORMAL)) = own(a, c) else { return };
                if !ready(sim, c, "halberd-icd", 600) {
                    return;
                }
                let mut ai = proc_info(c, "Halberd Proc", mult);
                ai.attack_tag = tag::NONE;
                single(sim, ai, t);
            });
        }
        "kitaincrossspear" => nagamasa(sim, c, r, "kitain", &format!("kitain-{ck}"), "kitain-icd", "kitain-skill-dmg-buff"),
        "lumidouceelegy" => {
            always(sim, c, "lumidouceelegy-atk-buff", stats(&[(st::ATKP, 0.11 + 0.04 * r)]));
            sim.subscribe(Ev::Burning, &format!("lumidouceelegy-on-burning-{ck}"), (c, r), |sim, a, &(c, r)| {
                if enemy_hit(a) && own(a, c).is_some() {
                    elegy(sim, c, r);
                }
            });
            sim.subscribe(Ev::EnemyDamage, &format!("lumidouceelegy-on-damage-{ck}"), (c, r), |sim, a, &(c, r)| {
                let Args::Damage { target: t @ TargetRef::Enemy(_), atk, .. } = a else { return };
                let (t, mine) = (*t, atk.info.actor == c && atk.info.element == Element::Dendro);
                if mine && sim.aura_dur(t, AuraMod::Burning) > ZERO_DUR {
                    elegy(sim, c, r);
                }
            });
        }
        "moonpiercer" => leaf(sim, c, ck, "moonpiercer-icd", "stillwood-moonshadow", st::ATKP, 0.12 + 0.04 * r),
        "mountainbracingbolt" => {
            let v = 0.09 + 0.03 * r;
            dmg(sim, c, "mountain-bracing-bolt-base", -1, SKILL, v);
            sim.subscribe(Ev::Skill, &format!("mountain-bracing-bolt-{ck}"), (c, v), |sim, _, &(c, v)| {
                if !on_field(sim, c) {
                    dmg(sim, c, "mountain-bracing-bolt-other", 480, SKILL, v);
                }
            });
        }
        "prospectorsdrill" => super::bow::struggle(sim, c, r, "prospectors-drill"),
        "prototypestarglitter" => {
            sim.subscribe(Ev::Skill, &format!("prototype-starglitter-{ck}"), (c, 0.06 + 0.02 * r), |sim, _, &(c, each)| {
                const BUFF: &str = "prototype";
                if !on_field(sim, c) {
                    return;
                }
                stack(sim, c, BUFF, 2);
                dmg_stacks_atk(sim, c, BUFF, 720, each);
            });
        }
        "rightfulreward" => {
            sim.subscribe(Ev::Heal, &format!("rightfulreward-{ck}"), (c, 6.0 + 2.0 * r), |sim, a, &(c, energy)| {
                if matches!(a, Args::Heal { to, .. } if *to == c) && ready(sim, c, "rightfulreward-icd", 600) {
                    sim.add_energy(c, "rightfulreward", energy);
                }
            });
        }
        "sacrificersstaff" => {
            sim.subscribe(Ev::EnemyDamage, &format!("sacrificersstaff-{ck}"), (c, 0.06 + 0.02 * r, 0.045 + 0.015 * r), |sim, a, &(c, atk, er)| {
                const BUFF: &str = "sacrificersstaff-buff";
                let Some((_, t)) = own(a, c) else { return };
                if !has(SKILL, t) {
                    return;
                }
                let n = f64::from(stack(sim, c, BUFF, 3));
                timed(sim, c, BUFF, 300, stats(&[(st::ATKP, atk * n), (st::ER, er * n)]));
            });
        }
        "staffofthescarletsands" => {
            const SKILL_BUFF: &str = "scarletsands-skill";
            converted(sim, c, "scarletsands", -1, st::ATK, (c, 0.39 + 0.13 * r), |sim, &(c, k)| {
                let mut m = zero_stats();
                m[st::ATK] = sim.non_extra_stat(c, st::EM) * k;
                Some(m)
            });
            sim.subscribe(Ev::EnemyDamage, &format!("scarletsands-{ck}"), (c, 0.21 + 0.07 * r), |sim, a, &(c, k)| {
                let Some((_, t)) = own(a, c) else { return };
                if !on_field(sim, c) || !has(SKILL, t) || w(sim, c).k >= 3 {
                    return;
                }
                w(sim, c).k += 1;
                sim.queue_char_task(c, c, |sim, &c| w(sim, c).k -= 1, 18);
                stack(sim, c, SKILL_BUFF, 3);
                converted(sim, c, SKILL_BUFF, 600, st::ATK, (c, k), |sim, &(c, k)| {
                    let mut m = zero_stats();
                    m[st::ATK] = sim.non_extra_stat(c, st::EM) * k * count(sim, c);
                    Some(m)
                });
            });
        }
        "skywardspine" => {
            always(sim, c, "skyward spine", stats(&[(st::CR, 0.06 + 0.02 * r), (st::ATKSPD, 0.12)]));
            sim.subscribe(Ev::EnemyDamage, &format!("skyward-spine-{ck}"), (c, 0.25 + 0.15 * r), |sim, a, &(c, mult)| {
                let Some((t, at)) = own(a, c) else { return };
                if !on_field(sim, c) || !has(NA | CA, at) || sim.status_active(c, "skyward-spine-icd") {
                    return;
                }
                if !roll_at_most(sim, "skyward-spine", 0.5) {
                    return;
                }
                let ap = sim.combat.box_on_target(Pos::Target(t), None, 0.1, 0.1);
                sim.queue_attack(proc_info(c, "Skyward Spine Proc", mult), ap, 0, 1, vec![]);
                status(sim, c, "skyward-spine-icd", 120);
            });
        }
        "symphonistofscents" => {
            let m = Mod::stat("symphonist-atkp", -1, Some(st::ATKP), (c, 0.09 + 0.03 * r), |sim, &(c, v)| {
                Some(stats(&[(st::ATKP, if on_field(sim, c) { v } else { v + v })]))
            });
            sim.add_mod(c, m);
            sim.subscribe(Ev::Heal, &format!("symphonist-of-scents-{ck}"), (c, 0.24 + 0.08 * r), |sim, a, &(c, v)| {
                const BUFF: &str = "symphonist-chanson-de-baies";
                let Args::Heal { by, to, .. } = a else { return };
                let (by, to) = (*by, *to);
                if by != c {
                    return;
                }
                timed(sim, c, BUFF, 180, stats(&[(st::ATKP, v)]));
                if to != c {
                    timed(sim, to, BUFF, 180, stats(&[(st::ATKP, v)]));
                }
            });
        }
        "tamayurateinoohanashi" => {
            sim.subscribe(Ev::Skill, &format!("tamayuratei-{ck}"), (c, 0.15 + 0.05 * r), |sim, _, &(c, v)| {
                if on_field(sim, c) {
                    timed(sim, c, "tamayuratei", 600, stats(&[(st::ATKP, v)]));
                }
            });
        }
        _ => return false,
    }
    true
}

pub(super) fn init(sim: &mut Sim, c: usize, key: &str, r: f64, ck: &str) {
    match key {
        "lithicspear" => lithic(sim, c, r),
        "wavebreakersfin" => wavebreaker(sim, c, r),
        "frostbreath" => {
            let events = [
                Ev::Melt,
                Ev::Frozen,
                Ev::Shatter,
                Ev::Superconduct,
                Ev::SwirlCryo,
                Ev::SwirlHydro,
                Ev::CrystallizeCryo,
                Ev::CrystallizeHydro,
                Ev::Vaporize,
                Ev::ElectroCharged,
                Ev::Bloom,
                Ev::LunarCharged,
                Ev::LunarBloom,
                Ev::LunarCrystallize,
                Ev::StellarConduct,
                Ev::StellarSwirl,
            ];
            let k = format!("frostbreath-on-hydro-or-cryo-reaction-{ck}");
            on(sim, &events, &k, (c, 0.15 + 0.05 * r, 4.5 + 1.5 * r), |sim, a, &(c, atk, energy)| {
                if own(a, c).is_none() || !ready(sim, c, "frostbreath-buff-icd", 16 * 60) {
                    return;
                }
                timed(sim, c, "frostbreath-atk", 900, stats(&[(st::ATKP, atk)]));
                for i in 0..sim.chars.len() {
                    if ready(sim, i, "frostbreath-energy-icd", 18) {
                        sim.add_energy(i, "frostbreath-energy", energy);
                    }
                }
            });
        }
        _ => {}
    }
}

fn calamity(sim: &mut Sim, c: usize) {
    let s = w(sim, c);
    if s.n < 6 {
        s.n += 1;
        if s.n != 6 {
            sim.queue_char_task(c, c, |sim, &c| calamity(sim, c), 60);
        }
    }
}

/// The attack of the Prototype Starglitter for normal and charged attacks only.
fn dmg_stacks_atk(sim: &mut Sim, c: usize, key: &str, dur: i32, each: f64) {
    let m = Mod::attack(key, dur, (c, each), |sim, atk, _, &(c, each)| {
        has(NA | CA, atk.info.attack_tag).then(|| stats(&[(st::ATKP, each * count(sim, c))]))
    });
    sim.add_mod(c, m.hitlag());
}

fn elegy(sim: &mut Sim, c: usize, r: f64) {
    const BUFF: &str = "lumidouceelegy-bonus-buff";
    if stack(sim, c, BUFF, 2) == 2 && ready(sim, c, "lumidouceelegy-energy-icd", 720) {
        sim.add_energy(c, "lumidouceelegy-energy", r + 11.0);
    }
    dmg_stacks(sim, c, BUFF, 480, ALL, 0.05 * r + 0.13);
}

