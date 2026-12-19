//! Оружие и сеты артефактов.

use std::collections::BTreeMap;

use super::event::{Args, Ev, REACTION_EVENTS};
use super::mods::Mod;
use super::react::{STELLAR_CONDUCT_SHRED_KEY, SUPERCONDUCT_SHRED_KEY};
use super::data::Data;
use super::types::{Stats, TargetRef, st, tag, zero_stats};
use super::{Sim, SimResult};

pub fn new_weapon(sim: &mut Sim, c: usize, key: &str) -> SimResult<()> {
    let r = sim.chars[c].weapon.refine as f64;
    let ck = sim.chars[c].key.clone();
    match key {
        // всё в Init
        "jadevista" => {}
        "echoesoftheheart" => {
            let mut em = zero_stats();
            em[st::EM] = 45.0 + r * 15.0;
            subscribe_reactions(sim, &format!("echoes-of-the-heart-on-reaction-{ck}"), (c, em), |sim, a, &(c, em)| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.actor == c {
                    sim.add_mod(c, Mod::stat_const("echoes-of-the-heart-em", 12 * 60, Some(st::EM), em).hitlag());
                }
            });
            let bonus = 0.12 + r * 0.04;
            let on_stellar = |sim: &mut Sim, a: &mut Args<'_>, &(c, bonus): &(usize, f64)| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.actor != c {
                    return;
                }
                let m = Mod::react("echoes-of-the-heart-stellar", 12 * 60, bonus, |_, ai, &b| if tag::is_stellar(ai.attack_tag) { b } else { 0.0 });
                sim.add_mod(c, m.hitlag());
            };
            let k = format!("echoes-of-the-heart-on-stellar-{ck}");
            sim.subscribe(Ev::StellarConduct, &k, (c, bonus), on_stellar);
            sim.subscribe(Ev::StellarSwirl, &k, (c, bonus), on_stellar);
        }
        "bladeofatonement" => {
            let mut em = zero_stats();
            em[st::EM] = 48.0 + r * 16.0;
            subscribe_reactions(sim, &format!("blade-of-atonement-on-reaction-{ck}"), (c, em), |sim, a, &(c, em)| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.actor == c {
                    sim.add_mod(c, Mod::stat_const("blade-of-atonement-em", 12 * 60, Some(st::EM), em).hitlag());
                }
            });
            let mut atkp = zero_stats();
            atkp[st::ATKP] = 0.12 + r * 0.04;
            let on_stellar = |sim: &mut Sim, a: &mut Args<'_>, &(c, m): &(usize, Stats)| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.actor == c {
                    sim.add_mod(c, Mod::stat_const("blade-of-atonement-atk", 12 * 60, Some(st::ATKP), m).hitlag());
                }
            };
            let k = format!("blade-of-atonement-on-stellar-{ck}");
            sim.subscribe(Ev::StellarConduct, &k, (c, atkp), on_stellar);
            sim.subscribe(Ev::StellarSwirl, &k, (c, atkp), on_stellar);
        }
        "exaiphanesblade" => {
            // действует только на путешественника
            if ck.starts_with("aether") || ck.starts_with("lumine") {
                return Err("exaiphanesblade on the traveler is not implemented yet".into());
            }
        }
        _ => return Err(format!("weapon {key} is not implemented yet")),
    }
    Ok(())
}

/// Подписка на все события реакций (от перегрузки до раскола).
fn subscribe_reactions<D: Data>(sim: &mut Sim, key: &str, d: D, f: fn(&mut Sim, &mut Args<'_>, &D)) {
    for (e, _) in REACTION_EVENTS {
        sim.subscribe(e, key, d.clone(), f);
    }
}

pub fn new_set(sim: &mut Sim, c: usize, key: &str, count: i64, _params: BTreeMap<String, i64>) -> SimResult<()> {
    let ck = sim.chars[c].key.clone();
    match key {
        "disenchantmentindeepshadow" | "deepshadow" => {
            if count < 2 {
                return Ok(());
            }
            let mut m2 = zero_stats();
            m2[st::ATKP] = 0.18;
            sim.add_mod(c, Mod::stat_const("disenchantment-2pc", -1, Some(st::ATKP), m2));
            if count < 4 {
                return Ok(());
            }
            sim.add_mod(
                c,
                Mod::react("disenchantment-4pc-dmg", -1, (), |_, ai, _| match ai.attack_tag {
                    tag::SUPERCONDUCT => 0.8,
                    tag::DIRECT_STELLAR_CONDUCT => 0.4,
                    _ => 0.0,
                }),
            );
            let mut cr = zero_stats();
            cr[st::CR] = 0.16;
            sim.add_mod(
                c,
                Mod::attack("disenchantment-4pc-cr", -1, cr, |sim, _, t, cr| {
                    let TargetRef::Enemy(e) = t else { return None };
                    shredded(sim, e).then_some(*cr)
                }),
            );
            sim.subscribe(Ev::SpecialReactionAttack, &format!("disenchantment-4pc-superconduct-{ck}"), (), |sim, a, _| {
                let Args::Hit { target: TargetRef::Enemy(e), atk } = a else { return };
                if shredded(sim, *e) {
                    atk.snapshot.stats[st::CR] += 0.16;
                }
            });
        }
        "tenacityofthemillelith" | "tom" => {
            if count >= 2 {
                let mut m = zero_stats();
                m[st::HPP] = 0.20;
                sim.add_mod(c, Mod::stat_const("tom-2pc", -1, Some(st::HPP), m));
            }
            if count >= 4 {
                const ICD_KEY: &str = "tom-4pc-icd";
                sim.subscribe(Ev::EnemyDamage, &format!("tom4-{ck}"), c, |sim, a, &c| {
                    let Args::Damage { atk, .. } = a else { return };
                    if atk.info.actor != c {
                        return;
                    }
                    if atk.info.attack_tag != tag::ELEMENTAL_ART && atk.info.attack_tag != tag::ELEMENTAL_ART_HOLD {
                        return;
                    }
                    if sim.status_active(c, ICD_KEY) {
                        return;
                    }
                    sim.add_status(c, ICD_KEY, 30, true);
                    let mut m = zero_stats();
                    m[st::ATKP] = 0.2;
                    for i in 0..sim.chars.len() {
                        sim.add_mod(i, Mod::stat_const("tom-4pc", 180, Some(st::ATKP), m).hitlag());
                    }
                    sim.add_shield_bonus("tom-4pc", 180, 0.30);
                });
            }
        }
        "heartofthefurnace" => {
            if count < 2 {
                return Ok(());
            }
            let mut m = zero_stats();
            m[st::ATKP] = 0.18;
            sim.add_mod(c, Mod::stat_const("furnace-2pc", -1, Some(st::ATKP), m));
            if count < 4 {
                return Ok(());
            }
            fn add_buffs(sim: &mut Sim, c: usize) {
                let mut m = zero_stats();
                m[st::ATKP] = 0.12;
                sim.add_mod(c, Mod::stat_const("furnace-4pc-atk", 12 * 60, Some(st::ATKP), m).hitlag());
                for i in 0..sim.chars.len() {
                    let b = Mod::react("furnace-4pc-react", 12 * 60, (), |_, ai, _| if tag::is_stellar(ai.attack_tag) { 0.50 } else { 0.0 });
                    sim.add_mod(i, b.hitlag());
                }
            }
            let on_reaction = |sim: &mut Sim, a: &mut Args<'_>, &c: &usize| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.actor == c {
                    add_buffs(sim, c);
                }
            };
            let k = format!("furnace-4pc-{ck}");
            sim.subscribe(Ev::StellarConduct, &k, c, on_reaction);
            sim.subscribe(Ev::StellarSwirl, &k, c, on_reaction);
            sim.subscribe(Ev::EnemyDamage, &k, c, |sim, a, &c| {
                let Args::Damage { atk, .. } = a else { return };
                if atk.info.actor == c && tag::is_stellar(atk.info.attack_tag) {
                    add_buffs(sim, c);
                }
            });
        }
        _ => return Err(format!("set {key} is not implemented yet")),
    }
    Ok(())
}

fn shredded(sim: &Sim, e: usize) -> bool {
    let en = &sim.combat.enemies[e];
    en.status_active(SUPERCONDUCT_SHRED_KEY, sim.f) || en.status_active(STELLAR_CONDUCT_SHRED_KEY, sim.f)
}

pub fn init_weapon(sim: &mut Sim, c: usize) -> SimResult<()> {
    if sim.chars[c].weapon.key == "jadevista" {
        let ele = sim.chars[c].element;
        let (mut same, mut different) = (0, 0);
        for i in 0..sim.chars.len() {
            if i == c {
                continue;
            }
            if sim.chars[i].element == ele {
                same += 1;
            } else {
                different += 1;
            }
        }
        let r = sim.chars[c].weapon.refine as f64;
        let mut m = zero_stats();
        m[st::EM] = (48.0 + r * 16.0) * same.min(3) as f64;
        m[st::ATKP] = (0.09 + r * 0.03) * different.min(3) as f64;
        sim.add_mod(c, Mod::stat_const("jade-vista", -1, None, m));
    }
    Ok(())
}

pub fn init_sets(_sim: &mut Sim, _c: usize) -> SimResult<()> {
    Ok(())
}
