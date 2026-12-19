//! Оружие и сеты артефактов.

use std::collections::BTreeMap;

use super::event::{Args, Ev, REACTION_EVENTS};
use super::mods::Mod;
use super::react::{STELLAR_CONDUCT_SHRED_KEY, SUPERCONDUCT_SHRED_KEY};
use super::types::{TargetRef, st, tag, zero_stats};
use super::{Sim, SimResult};

pub fn new_weapon(sim: &mut Sim, c: usize, key: &str) -> SimResult<()> {
    let r = sim.chars[c].weapon.refine as f64;
    let ck = sim.chars[c].key.clone();
    match key {
        // всё в Init
        "jadevista" => {}
        "echoesoftheheart" => {
            let em = 45.0 + r * 15.0;
            let on_reaction = move |sim: &mut Sim, a: &mut Args| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.actor != c {
                    return;
                }
                let mut m = zero_stats();
                m[st::EM] = em;
                sim.add_mod(c, Mod::stat("echoes-of-the-heart-em", 12 * 60, Some(st::EM), move |_| Some(m)).hitlag());
            };
            let bonus = 0.12 + r * 0.04;
            let on_stellar = move |sim: &mut Sim, a: &mut Args| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.actor != c {
                    return;
                }
                let m = Mod::react("echoes-of-the-heart-stellar", 12 * 60, move |_, ai| if tag::is_stellar(ai.attack_tag) { bonus } else { 0.0 });
                sim.add_mod(c, m.hitlag());
            };
            subscribe_reactions(sim, &format!("echoes-of-the-heart-on-reaction-{ck}"), on_reaction);
            let k = format!("echoes-of-the-heart-on-stellar-{ck}");
            sim.subscribe(Ev::StellarConduct, &k, on_stellar);
            sim.subscribe(Ev::StellarSwirl, &k, on_stellar);
        }
        "bladeofatonement" => {
            let em = 48.0 + r * 16.0;
            let on_reaction = move |sim: &mut Sim, a: &mut Args| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.actor != c {
                    return;
                }
                let mut m = zero_stats();
                m[st::EM] = em;
                sim.add_mod(c, Mod::stat("blade-of-atonement-em", 12 * 60, Some(st::EM), move |_| Some(m)).hitlag());
            };
            let atkp = 0.12 + r * 0.04;
            let on_stellar = move |sim: &mut Sim, a: &mut Args| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.actor != c {
                    return;
                }
                let mut m = zero_stats();
                m[st::ATKP] = atkp;
                sim.add_mod(c, Mod::stat("blade-of-atonement-atk", 12 * 60, Some(st::ATKP), move |_| Some(m)).hitlag());
            };
            subscribe_reactions(sim, &format!("blade-of-atonement-on-reaction-{ck}"), on_reaction);
            let k = format!("blade-of-atonement-on-stellar-{ck}");
            sim.subscribe(Ev::StellarConduct, &k, on_stellar);
            sim.subscribe(Ev::StellarSwirl, &k, on_stellar);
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
fn subscribe_reactions(sim: &mut Sim, key: &str, f: impl Fn(&mut Sim, &mut Args) + Send + Sync + Clone + 'static) {
    for (e, _) in REACTION_EVENTS {
        sim.subscribe(e, key, f.clone());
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
            sim.add_mod(c, Mod::stat("disenchantment-2pc", -1, Some(st::ATKP), move |_| Some(m2)));
            if count < 4 {
                return Ok(());
            }
            sim.add_mod(
                c,
                Mod::react("disenchantment-4pc-dmg", -1, |_, ai| match ai.attack_tag {
                    tag::SUPERCONDUCT => 0.8,
                    tag::DIRECT_STELLAR_CONDUCT => 0.4,
                    _ => 0.0,
                }),
            );
            let mut cr = zero_stats();
            cr[st::CR] = 0.16;
            sim.add_mod(
                c,
                Mod::attack("disenchantment-4pc-cr", -1, move |sim, _, t| {
                    let TargetRef::Enemy(e) = t else { return None };
                    shredded(sim, e).then_some(cr)
                }),
            );
            sim.subscribe(Ev::SpecialReactionAttack, &format!("disenchantment-4pc-superconduct-{ck}"), |sim, a| {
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
                sim.add_mod(c, Mod::stat("tom-2pc", -1, Some(st::HPP), move |_| Some(m)));
            }
            if count >= 4 {
                const ICD_KEY: &str = "tom-4pc-icd";
                sim.subscribe(Ev::EnemyDamage, &format!("tom4-{ck}"), move |sim, a| {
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
                        sim.add_mod(i, Mod::stat("tom-4pc", 180, Some(st::ATKP), move |_| Some(m)).hitlag());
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
            sim.add_mod(c, Mod::stat("furnace-2pc", -1, Some(st::ATKP), move |_| Some(m)));
            if count < 4 {
                return Ok(());
            }
            let add_buffs = move |sim: &mut Sim| {
                let mut m = zero_stats();
                m[st::ATKP] = 0.12;
                sim.add_mod(c, Mod::stat("furnace-4pc-atk", 12 * 60, Some(st::ATKP), move |_| Some(m)).hitlag());
                for i in 0..sim.chars.len() {
                    let b = Mod::react("furnace-4pc-react", 12 * 60, |_, ai| if tag::is_stellar(ai.attack_tag) { 0.50 } else { 0.0 });
                    sim.add_mod(i, b.hitlag());
                }
            };
            let on_reaction = move |sim: &mut Sim, a: &mut Args| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.actor == c {
                    add_buffs(sim);
                }
            };
            let k = format!("furnace-4pc-{ck}");
            sim.subscribe(Ev::StellarConduct, &k, on_reaction);
            sim.subscribe(Ev::StellarSwirl, &k, on_reaction);
            sim.subscribe(Ev::EnemyDamage, &k, move |sim, a| {
                let Args::Damage { atk, .. } = a else { return };
                if atk.info.actor == c && tag::is_stellar(atk.info.attack_tag) {
                    add_buffs(sim);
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
        sim.add_mod(c, Mod::stat("jade-vista", -1, None, move |_| Some(m)));
    }
    Ok(())
}

pub fn init_sets(_sim: &mut Sim, _c: usize) -> SimResult<()> {
    Ok(())
}
