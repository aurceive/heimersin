//! Catalysts.

use super::*;
use crate::num::Real;
use crate::sim::combat::Snapshot;
use crate::sim::health::ROUNDING;
use crate::sim::react::POLESTAR_FIELD_KEY;
use crate::sim::types::{AnimState, total_atk};

pub(super) const KEYS: [&str; 39] = [
    "angelosheptades", "ashgravendrinkinghorn", "athousandfloatingdreams", "balladoftheboundlessblue", "blackcliffagate",
    "cashflowsupervision", "clashofkings", "cranesechoingcall", "dodocotales", "emeraldorb", "tomeoftheeternalflow",
    "etherlightspindlelute", "flowingpurity", "frostbearer", "hakushinring", "jadefallssplendor", "kagurasverity",
    "hymnofthemaelstrom", "memoryofdust", "everlastingmoonglow", "nightweaverslookingglass", "otherworldlystory", "eyeofperception",
    "pocketgrimoire", "lostprayertothesacredwinds", "prototypeamber", "reliquaryoftruth", "ringofyaxche", "royalgrimoire",
    "skywardatlas", "solarpearl", "starsealededict", "sunnymorningsleepin", "surfsup", "tulaytullahsremembrance", "twinnephrite",
    "vividnotions", "waveridingwhirl", "wineandsong",
];

pub(super) fn new(sim: &mut Sim, c: usize, key: &str, r: f64, ck: &str) -> bool {
    match key {
        // no passive
        "pocketgrimoire" => {}
        // a kill never happens
        "blackcliffagate" | "twinnephrite" => {}
        "royalgrimoire" => royal(sim, c, r),
        "memoryofdust" => golden_majesty(sim, c, r),
        "angelosheptades" => {
            always(sim, c, "angelos-heptades-atk", stats(&[(st::ATKP, 0.09 + 0.03 * r)]));
            sim.subscribe(Ev::Shielded, &format!("angelos-heptades-shielded-{ck}"), (c, r), |sim, a, &(c, r)| {
                if !matches!(a, Args::Shield(s) if s.owner == c) {
                    return;
                }
                let f = sim.f;
                w(sim, c).src = f;
                status(sim, c, "angelos-heptades-buff", 20 * 60);
                heptades(sim, c, f, r);
                if ready(sim, c, "angelos-heptades-energy-icd", 14 * 60) {
                    sim.add_energy(c, "angelos-heptades-energy", 13.0 + r);
                }
            });
        }
        "ashgravendrinkinghorn" => {
            sim.subscribe(Ev::EnemyDamage, &format!("ashgraven-{ck}"), (c, 0.3 + 0.1 * r), |sim, a, &(c, hp)| {
                let Some((t @ TargetRef::Enemy(_), _)) = own(a, c) else { return };
                if !on_field(sim, c) || !ready(sim, c, "ash-graven-drinking-horn-icd", 15 * 60) {
                    return;
                }
                let mut ai = proc_info(c, "Ash-Graven Drinking Horn Proc", 0.0);
                ai.flat_dmg = sim.char_max_hp(c) * hp;
                around(sim, ai, t, 3.0, 1, vec![]);
            });
        }
        // all in `init`
        "athousandfloatingdreams" => {}
        "balladoftheboundlessblue" => {
            sim.subscribe(Ev::EnemyDamage, &format!("ballad-of-the-boundless-blue-{ck}"), (c, r), |sim, a, &(c, r)| {
                const BUFF: &str = "ballad-of-the-boundless-blue-dmgp";
                let Some((_, t)) = own(a, c) else { return };
                if !on_field(sim, c) || !ready(sim, c, "ballad-of-the-boundless-blue-icd", 18) {
                    return;
                }
                stack(sim, c, BUFF, 3);
                if !has(NA | CA, t) {
                    return;
                }
                let m = Mod::attack(BUFF, 360, (c, r), |sim, atk, _, &(c, r)| {
                    let each = match atk.info.attack_tag {
                        tag::NORMAL => 0.06 + 0.02 * r,
                        tag::EXTRA => 0.045 + 0.015 * r,
                        _ => return None,
                    };
                    Some(stats(&[(st::DMGP, each * count(sim, c))]))
                });
                sim.add_mod(c, m.hitlag());
            });
        }
        "cashflowsupervision" => {
            always(sim, c, "cashflow-supervision-atkp", stats(&[(st::ATKP, 0.12 + 0.04 * r)]));
            on_hp_change(sim, c, &format!("cashflow-{ck}"), r, false);
        }
        "clashofkings" => {
            sim.subscribe(Ev::Skill, &format!("clash-of-kings-on-skill-{ck}"), (c, r), |sim, _, &(c, r)| {
                if !on_field(sim, c) || !ready(sim, c, "clash-of-kings-icd", 12 * 60) {
                    return;
                }
                status(sim, c, "clash-of-kings-ca-extension", 12 * 60);
                timed(sim, c, "clash-of-kings", 360, stats(&[(st::ATKP, 0.15 + 0.05 * r), (st::EM, 75.0 + 25.0 * r)]));
            });
            sim.subscribe(Ev::EnemyHit, &format!("clash-of-kings-on-charge-hit-{ck}"), c, |sim, a, &c| {
                let Some((_, tag::EXTRA)) = own(a, c) else { return };
                if on_field(sim, c) && sim.status_active(c, "clash-of-kings") && sim.status_active(c, "clash-of-kings-ca-extension") {
                    sim.delete_mod(c, "clash-of-kings-ca-extension");
                    sim.extend_status(c, "clash-of-kings", 360);
                }
            });
        }
        "cranesechoingcall" => {
            sim.subscribe(Ev::EnemyDamage, &format!("crane-onhit-{ck}"), (c, r), |sim, a, &(c, r)| {
                let Args::Damage { atk, .. } = a else { return };
                if atk.info.attack_tag != tag::PLUNGE {
                    return;
                }
                if atk.info.actor == c {
                    for i in 0..sim.chars.len() {
                        dmg(sim, i, "crane-dmg%", 20 * 60, PLUNGE, 0.15 + 0.13 * r);
                    }
                }
                if ready(sim, c, "crane-energy-icd", 42) {
                    sim.add_energy(c, "crane", 2.25 + 0.25 * r);
                }
            });
        }
        "dodocotales" => {
            sim.subscribe(Ev::EnemyDamage, &format!("dodoco-{ck}"), (c, r), |sim, a, &(c, r)| {
                let Some((_, t)) = own(a, c) else { return };
                if !on_field(sim, c) {
                    return;
                }
                match t {
                    tag::NORMAL => dmg(sim, c, "dodoco-ca", 360, CA, 0.12 + 0.04 * r),
                    tag::EXTRA => timed(sim, c, "dodoco-atk", 360, stats(&[(st::ATKP, 0.06 + 0.02 * r)])),
                    _ => {}
                }
            });
        }
        "emeraldorb" => {
            let events =
                [Ev::Vaporize, Ev::ElectroCharged, Ev::LunarCharged, Ev::Frozen, Ev::SwirlHydro, Ev::Bloom, Ev::LunarBloom];
            on(sim, &events, &format!("emeraldorb-{ck}"), (c, 0.15 + 0.05 * r), |sim, a, &(c, v)| {
                if enemy_hit(a) && own(a, c).is_some() && on_field(sim, c) {
                    timed(sim, c, "emeraldorb", 720, stats(&[(st::ATKP, v)]));
                }
            });
        }
        "tomeoftheeternalflow" => {
            always(sim, c, "eternalflow-hpp", stats(&[(st::HPP, 0.12 + 0.04 * r)]));
            on_hp_change(sim, c, &format!("eternalflow-{ck}"), r, true);
        }
        "etherlightspindlelute" => {
            sim.subscribe(Ev::Skill, &format!("etherlight-{ck}"), (c, 75.0 + 25.0 * r), |sim, _, &(c, em)| {
                if on_field(sim, c) {
                    timed(sim, c, "etherlight", 20 * 60, stats(&[(st::EM, em)]));
                }
            });
        }
        "flowingpurity" => {
            sim.subscribe(Ev::Skill, &format!("flowingpurity-eledmg{ck}"), (c, r), |sim, _, &(c, r)| {
                const BOND: &str = "flowingpurity-bond";
                if !on_field(sim, c) || !ready(sim, c, "flowingpurity-icd", 600) {
                    return;
                }
                timed(sim, c, "flowingpurity-eledmg-boost", 900, elemental(num(0.06 + 0.02 * r)));
                if !sim.status_active(c, BOND) {
                    w(sim, c).v = lit(0.0);
                }
                sim.add_status(c, BOND, -1, true);
                sim.change_debt(c, num(0.24));
                let debt = sim.chars[c].hp_debt * sim.char_max_hp(c);
                w(sim, c).v += debt;
                // gcsim writes the new bonus into the very array the running buff reads
                w(sim, c).x = (w(sim, c).v / 1000.0 * (0.015 + 0.005 * r)).min(0.09 + 0.03 * r).val();
            });
            sim.subscribe(Ev::Heal, &format!("flowingpurity-bondeledmg{ck}"), c, |sim, a, &c| {
                if !matches!(a, Args::Heal { to, .. } if *to == c) || sim.chars[c].hp_debt > 0.0 {
                    return;
                }
                if !sim.status_active(c, "flowingpurity-bond") {
                    return;
                }
                sim.delete_mod(c, "flowingpurity-bond");
                let m = Mod::stat("flowingpurity-bond-eledmg-boost", 900, None, c, |sim, &c| Some(elemental(num(sim.ext_ref::<W>(c)?.x))));
                sim.add_mod(c, m.hitlag());
            });
        }
        "frostbearer" => frost_proc(sim, c, "Frostbearer Proc", &format!("frostbearer-{ck}"), r, (0.65 + 0.15 * r, 1.6 + 0.4 * r)),
        "hakushinring" => {
            // the other element of the reaction; the last flag is for dendro cores, which are not enemies
            const EVENTS: [(Ev, Element, bool); 10] = [
                (Ev::CrystallizeElectro, Element::Geo, false),
                (Ev::SwirlElectro, Element::Anemo, false),
                (Ev::ElectroCharged, Element::Hydro, false),
                (Ev::LunarCharged, Element::Hydro, false),
                (Ev::Overload, Element::Pyro, false),
                (Ev::Superconduct, Element::Cryo, false),
                (Ev::StellarConduct, Element::Cryo, false),
                (Ev::Quicken, Element::Dendro, false),
                (Ev::Aggravate, Element::Dendro, false),
                (Ev::Hyperbloom, Element::Dendro, true),
            ];
            for (e, other, gadget) in EVENTS {
                sim.subscribe(e, &format!("hakushin-ring-{ck}"), (c, 0.075 + 0.025 * r, other, gadget), |sim, a, &(c, v, other, gadget)| {
                    if own(a, c).is_none() || !on_field(sim, c) || enemy_hit(a) == gadget {
                        return;
                    }
                    let mut marked = vec![];
                    for i in 0..sim.chars.len() {
                        let e = sim.chars[i].element;
                        if (e != Element::Electro && e != other) || sim.status_active(c, &format!("hakushin-{}-icd", e.name())) {
                            continue;
                        }
                        marked.push(e);
                        let stat = e.dmg_stat().expect("a character's element");
                        sim.add_mod(i, Mod::stat_const(&format!("hakushin-{}-buff", e.name()), 360, Some(stat), stats(&[(stat, v)])).hitlag());
                    }
                    for e in marked {
                        status(sim, c, &format!("hakushin-{}-icd", e.name()), 60);
                    }
                });
            }
        }
        "jadefallssplendor" => {
            sim.subscribe(Ev::Burst, &format!("jadefall-onburst-{ck}"), (c, r), |sim, _, &(c, r)| {
                if on_field(sim, c) {
                    jade_falls(sim, c, r);
                }
            });
            sim.subscribe(Ev::Shielded, &format!("jadefall-onshielded-{ck}"), (c, r), |sim, a, &(c, r)| {
                if matches!(a, Args::Shield(s) if s.owner == c) {
                    jade_falls(sim, c, r);
                }
            });
        }
        "kagurasverity" => {
            sim.subscribe(Ev::Skill, &format!("kaguradance-{ck}"), (c, 0.12 + 0.03 * (r - 1.0)), |sim, _, &(c, v)| {
                const STACKS: &str = "kaguras-verity-stacks";
                if !on_field(sim, c) {
                    return;
                }
                stack(sim, c, STACKS, 3);
                status(sim, c, STACKS, 24 * 60);
                let m = Mod::attack("kaguras-verity", 24 * 60, (c, v), |sim, atk, _, &(c, v)| {
                    if atk.info.actor != c {
                        return None;
                    }
                    let n = count(sim, c);
                    let mut m = if n == 3.0 { elemental(num(v)) } else { zero_stats() };
                    m[st::DMGP] = num(if has(SKILL, atk.info.attack_tag) { v * n } else { 0.0 });
                    Some(m)
                });
                sim.add_mod(c, m.hitlag());
                let m = Mod::react("kaguras-verity-stellar", 24 * 60, (c, v), |sim, ai, &(c, v)| {
                    num(if ai.attack_tag == tag::DIRECT_STELLAR_CONDUCT { v * count(sim, c) } else { 0.0 })
                });
                sim.add_mod(c, m.hitlag());
            });
        }
        "hymnofthemaelstrom" => {
            always(sim, c, "maelstrom-heal-bonus", stats(&[(st::HEAL, 0.03 + 0.01 * r)]));
            sim.subscribe(Ev::Heal, &format!("maelstrom-heal-{ck}"), (c, 0.03 + 0.01 * r), |sim, a, &(c, hp)| {
                const BUFF: &str = "maelstrom-buff";
                if !matches!(a, Args::Heal { by, .. } if *by == c) {
                    return;
                }
                stack(sim, c, BUFF, 3);
                let m = Mod::stat(BUFF, 600, Some(st::HPP), (c, hp), |sim, &(c, hp)| {
                    let k = if sim.status_active(c, "maelstrom-bonus") { 1.75 } else { 1.0 };
                    Some(stats(&[(st::HPP, hp * k * count(sim, c))]))
                });
                sim.add_mod(c, m.hitlag());
            });
            on(sim, &[Ev::Frozen, Ev::StellarSwirl], &format!("maelstrom-bonus-hook-{ck}"), c, |sim, a, &c| {
                if enemy_hit(a) {
                    status(sim, c, "maelstrom-bonus", 300);
                }
            });
        }
        "everlastingmoonglow" => {
            always(sim, c, "moonglow-heal-bonus", stats(&[(st::HEAL, 0.075 + 0.025 * r)]));
            sim.subscribe(Ev::EnemyHit, &format!("moonglow-nabuff-{ck}"), (c, 0.005 + 0.005 * r), |sim, a, &(c, k)| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.actor == c && atk.info.attack_tag == tag::NORMAL {
                    atk.info.flat_dmg += sim.char_max_hp(c) * k;
                }
            });
            sim.subscribe(Ev::Burst, &format!("moonglow-onburst-{ck}"), c, |sim, _, &c| {
                if on_field(sim, c) {
                    status(sim, c, "moonglow-postburst", 720);
                }
            });
            sim.subscribe(Ev::EnemyDamage, &format!("moonglow-energy-{ck}"), c, |sim, a, &c| {
                let Some((_, tag::NORMAL)) = own(a, c) else { return };
                if sim.status_active(c, "moonglow-postburst") && ready(sim, c, "moonglow-energy-icd", 6) {
                    sim.add_energy(c, "moonglow", 0.6);
                }
            });
        }
        "nightweaverslookingglass" => {
            let em = 45.0 + 15.0 * r;
            sim.subscribe(Ev::EnemyDamage, &format!("prayer-of-the-far-north-{ck}"), (c, em), |sim, a, &(c, em)| {
                let Args::Damage { target: TargetRef::Enemy(_), atk, .. } = a else { return };
                let water_or_grass = matches!(atk.info.element, Element::Hydro | Element::Dendro);
                if atk.info.actor == c && has(SKILL, atk.info.attack_tag) && water_or_grass {
                    timed(sim, c, "prayer-of-the-far-north", 270, stats(&[(st::EM, em)]));
                }
            });
            sim.subscribe(Ev::LunarBloom, &format!("new-moon-verse-{ck}"), (c, em), |sim, a, &(c, em)| {
                if enemy_hit(a) {
                    timed(sim, c, "new-moon-verse", 600, stats(&[(st::EM, em)]));
                }
            });
        }
        "otherworldlystory" => {
            sim.subscribe(Ev::ParticleReceived, &format!("otherworldlystory-{ck}"), (c, 0.0075 + 0.0025 * r), |sim, _, &(c, share)| {
                if on_field(sim, c) {
                    heal_first(sim, share);
                }
            });
        }
        "eyeofperception" => {
            sim.subscribe(Ev::EnemyDamage, &format!("perception-{ck}"), (c, 0.63 * r, (13 - r as i32) * 60), |sim, a, &(c, mult, cd)| {
                let Some((_, t)) = own(a, c) else { return };
                if !has(NA | CA, t) || !ready(sim, c, "perception-icd", cd) {
                    return;
                }
                let mut ai = proc_info(c, "Eye of Preception Proc", mult);
                let snap = sim.snapshot(c, &mut ai);
                bounce(sim, ai, snap, TargetRef::Player, 0);
            });
        }
        "lostprayertothesacredwinds" => {
            let n = sim.chars[c].weapon.params.get("stacks").copied().unwrap_or(0).min(4);
            w(sim, c).n = n as i32;
            sim.queue_char_task(c, c, |sim, &c| prayer(sim, c), 240);
            sim.subscribe(Ev::CharacterSwap, &format!("lostprayer-{ck}"), c, |sim, _, &c| {
                if !on_field(sim, c) {
                    w(sim, c).n = 0;
                }
            });
            let m = Mod::stat("lost-prayer", -1, None, (c, 0.06 + 0.02 * r), |sim, &(c, k)| {
                let n = count(sim, c);
                (n > 0.0).then(|| elemental(num(k * n)))
            });
            sim.add_mod(c, m);
        }
        "prototypeamber" => {
            sim.subscribe(Ev::Burst, &format!("prototype-amber-{ck}"), (c, 3.5 + 0.5 * r), |sim, _, &(c, e)| {
                if !on_field(sim, c) {
                    return;
                }
                for i in [120, 240, 360] {
                    sim.queue_char_task(c, (c, e), |sim, &(c, e)| sim.add_energy(c, "prototype-amber", e), i);
                }
                for x in 0..sim.chars.len() {
                    for i in [120, 240, 360] {
                        let heal = |sim: &mut Sim, &(c, x, e): &(usize, usize, f64)| {
                            let amount = sim.char_max_hp(x) * (e / 100.0);
                            let bonus = sim.char_stat(c, st::HEAL);
                            sim.heal_with(c, x, amount, bonus);
                        };
                        sim.queue_char_task(x, (c, x, e), heal, i);
                    }
                }
            });
        }
        "reliquaryoftruth" => {
            const LIES: &str = "reliquary-secretoflies";
            const MOON: &str = "reliquary-moonoftruth";
            always(sim, c, "reliquary-cr", stats(&[(st::CR, 0.06 + 0.02 * r)]));
            sim.subscribe(Ev::Skill, &format!("{LIES}-{ck}"), (c, 60.0 + 20.0 * r), |sim, _, &(c, em)| {
                if !on_field(sim, c) {
                    return;
                }
                let m = Mod::stat(LIES, 720, Some(st::EM), (c, em), |sim, &(c, em)| {
                    Some(stats(&[(st::EM, if sim.status_active(c, MOON) { em * 1.5 } else { em })]))
                });
                sim.add_mod(c, m.hitlag());
            });
            sim.subscribe(Ev::EnemyDamage, &format!("{MOON}-{ck}"), (c, 0.18 + 0.06 * r), |sim, a, &(c, cd)| {
                let Some((TargetRef::Enemy(_), tag::DIRECT_LUNAR_BLOOM)) = own(a, c) else { return };
                let m = Mod::stat(MOON, 240, Some(st::CD), (c, cd), |sim, &(c, cd)| {
                    Some(stats(&[(st::CD, if sim.status_active(c, LIES) { cd * 1.5 } else { cd })]))
                });
                sim.add_mod(c, m.hitlag());
            });
        }
        "ringofyaxche" => {
            sim.subscribe(Ev::Skill, &format!("ring-of-yaxche-{ck}"), (c, r), |sim, _, &(c, r)| {
                if !on_field(sim, c) {
                    return;
                }
                let v = (sim.char_max_hp(c) * 0.001 * (0.005 + 0.001 * r)).min(0.12 + 0.04 * r);
                let mut m = zero_stats();
                m[st::DMGP] = v;
                sim.add_mod(c, Mod::attack("ring-of-yaxche", 600, m, |_, atk, _, &m| (atk.info.attack_tag == tag::NORMAL).then_some(m)));
            });
        }
        "skywardatlas" => {
            let travel = sim.chars[c].weapon.params.get("travel").copied().unwrap_or(10) as i32;
            always(sim, c, "skyward-atlas", elemental(num(0.09 + 0.03 * r)));
            sim.subscribe(Ev::EnemyDamage, &format!("skyward-atlas-{ck}"), (c, 1.2 + 0.4 * r, travel), |sim, a, &(c, mult, travel)| {
                let Some((_, tag::NORMAL)) = own(a, c) else { return };
                if !on_field(sim, c) || sim.status_active(c, "skyward-atlas-icd") || sim.roll("skyward-atlas", 0.5) {
                    return;
                }
                let mut ai = proc_info(c, "Skyward Atlas Proc", mult);
                let snap = sim.snapshot(c, &mut ai);
                for i in 1..=6 {
                    let cloud = |sim: &mut Sim, (ai, snap, travel): &(AttackInfo, Snapshot, i32)| {
                        if let Some(e) = closest(sim, 15.0) {
                            let ap = sim.combat.circle_on_target(Pos::Target(TargetRef::Enemy(e)), None, 1.2);
                            sim.queue_attack_with_snap(ai.clone(), snap.clone(), ap, *travel, vec![]);
                        }
                    };
                    sim.add_task((ai.clone(), snap.clone(), travel), cloud, i * 147);
                }
                status(sim, c, "skyward-atlas-icd", 1800);
            });
        }
        "solarpearl" => {
            sim.subscribe(Ev::EnemyDamage, &format!("solar-{ck}"), (c, 0.15 + 0.05 * r), |sim, a, &(c, v)| {
                let Some((_, t)) = own(a, c) else { return };
                if !on_field(sim, c) {
                    return;
                }
                if has(SKILL | BURST, t) {
                    dmg(sim, c, "solar-na-buff", 360, NA, v);
                } else if t == tag::NORMAL {
                    dmg(sim, c, "solar-skill-burst-buff", 360, SKILL | BURST, v);
                }
            });
        }
        "starsealededict" => {
            const EM: &str = "starsealed-em-buff";
            let k = 0.75 + 0.25 * r;
            always(sim, c, "starsealed-cd", stats(&[(st::CD, 0.24 * k)]));
            sim.subscribe(Ev::Skill, &format!("starsealed-on-skill-{ck}"), (c, k), |sim, _, &(c, k)| {
                if !on_field(sim, c) {
                    return;
                }
                w(sim, c).n = 0;
                let m = Mod::stat(EM, 20 * 60, Some(st::EM), (c, k), |sim, &(c, k)| {
                    Some(stats(&[(st::EM, 48.0 * k + 24.0 * k * count(sim, c))]))
                });
                sim.add_mod(c, m.hitlag());
            });
            on_reactions(sim, &format!("starsealed-reaction-{ck}"), c, |sim, a, &c| {
                if enemy_hit(a) && sim.status_active(c, EM) {
                    let s = w(sim, c);
                    s.n = (s.n + 1).min(3);
                }
            });
            let m = Mod::attack("starsealed-ssc-cd", -1, (c, 0.12 * k), |sim, atk, _, &(c, cd)| {
                let n = count(sim, c);
                let on = sim.status_active(c, EM) && sim.status_active(c, POLESTAR_FIELD_KEY);
                (on && atk.info.attack_tag == tag::DIRECT_STELLAR_CONDUCT && n > 0.0).then(|| stats(&[(st::CD, cd * n)]))
            });
            sim.add_mod(c, m.hitlag());
        }
        "sunnymorningsleepin" => {
            let k = 0.75 + 0.25 * r;
            let events = [SWIRLS[0], SWIRLS[1], SWIRLS[2], SWIRLS[3], Ev::StellarSwirl];
            on(sim, &events, &format!("sunny-morning-{ck}-swirl"), (c, 120.0 * k), |sim, a, &(c, em)| {
                if !enemy_hit(a) || own(a, c).is_none() || !on_field(sim, c) || w(sim, c).src == sim.f + 1 {
                    return;
                }
                w(sim, c).src = sim.f + 1;
                timed(sim, c, "sunny-morning-swirl", 360, stats(&[(st::EM, em)]));
            });
            sim.subscribe(Ev::EnemyHit, &format!("sunny-morning-{ck}-skill-hit"), (c, 96.0 * k), |sim, a, &(c, em)| {
                let Some((_, t)) = own(a, c) else { return };
                if on_field(sim, c) && has(SKILL, t) {
                    timed(sim, c, "sunny-morning-skill", 540, stats(&[(st::EM, em)]));
                }
            });
            sim.subscribe(Ev::EnemyHit, &format!("sunny-morning-{ck}-burst-hit"), (c, 32.0 * k), |sim, a, &(c, em)| {
                let Some((_, tag::ELEMENTAL_BURST)) = own(a, c) else { return };
                if on_field(sim, c) {
                    sim.add_mod(c, Mod::stat_const("sunny-morning-burst", 30 * 60, None, stats(&[(st::EM, em)])));
                }
            });
        }
        "surfsup" => {
            const BUFF: &str = "surfs-up-buff";
            always(sim, c, "surfs-up-hp%", stats(&[(st::HPP, 0.15 + 0.05 * r)]));
            sim.subscribe(Ev::Skill, &format!("surfs-up-skill-{ck}"), (c, 0.09 + 0.03 * r), |sim, _, &(c, each)| {
                if !on_field(sim, c) || !ready(sim, c, "surfs-up-icd", 15 * 60) {
                    return;
                }
                w(sim, c).n = 4;
                let m = Mod::attack(BUFF, 14 * 60, (c, each), |sim, atk, _, &(c, each)| {
                    (atk.info.attack_tag == tag::NORMAL).then(|| stats(&[(st::DMGP, each * count(sim, c).min(4.0))]))
                });
                sim.add_mod(c, m.hitlag());
            });
            sim.subscribe(Ev::Vaporize, &format!("surfs-up-vape-{ck}"), c, |sim, a, &c| {
                if !enemy_hit(a) || own(a, c).is_none() || !on_field(sim, c) || !sim.status_active(c, BUFF) {
                    return;
                }
                if sim.status_active(c, "surfs-up-stack-gain-icd") {
                    return;
                }
                let s = w(sim, c);
                s.n = (s.n + 1).min(5);
                if s.n == 5 {
                    sim.queue_char_task(c, c, |sim, &c| w(sim, c).n = 4, 30);
                }
                status(sim, c, "surfs-up-stack-gain-icd", 90);
            });
            sim.subscribe(Ev::EnemyDamage, &format!("surfs-up-dmg-{ck}"), c, |sim, a, &c| {
                let Some((TargetRef::Enemy(_), tag::NORMAL)) = own(a, c) else { return };
                if on_field(sim, c) && sim.status_active(c, BUFF) && ready(sim, c, "surfs-up-stack-loss-icd", 90) {
                    let s = w(sim, c);
                    s.n = (s.n - 1).max(0);
                }
            });
        }
        "tulaytullahsremembrance" => {
            const BUFF: &str = "tulaytullahsremembrance-na-dmg";
            let m = Mod::stat("tulaytullahsremembrance-atkspd", -1, None, 0.075 + 0.025 * r, |sim, &v| {
                (sim.current_state() == AnimState::NormalAttack).then(|| stats(&[(st::ATKSPD, v)]))
            });
            sim.add_mod(c, m);
            sim.subscribe(Ev::Skill, &format!("tulaytullahsremembrance-{ck}"), (c, 0.036 + 0.012 * r), |sim, _, &(c, each)| {
                if !on_field(sim, c) {
                    return;
                }
                let f = sim.f;
                (w(sim, c).n, w(sim, c).src) = (0, f);
                sim.queue_char_task(c, (c, f), |sim, &(c, f)| tulaytullah(sim, c, f), 60);
                dmg_stacks(sim, c, BUFF, 14 * 60, NA, each);
            });
            sim.subscribe(Ev::EnemyDamage, &format!("tulaytullahsremembrance-ondmg-{ck}"), c, |sim, a, &c| {
                let Some((_, tag::NORMAL)) = own(a, c) else { return };
                if ready(sim, c, "tulaytullahsremembrance-icd", 18) {
                    let s = w(sim, c);
                    s.n = (s.n + 2).min(10);
                }
            });
            sim.subscribe(Ev::CharacterSwap, &format!("tulaytullahsremembrance-exit-{ck}"), c, |sim, a, &c| {
                if matches!(a, Args::Swap { prev, .. } if *prev == c) && sim.status_active(c, BUFF) {
                    (w(sim, c).n, w(sim, c).src) = (0, -1);
                    sim.delete_mod(c, BUFF);
                }
            });
        }
        "vividnotions" => {
            const PLUNGING: &str = "dawns-first-hue";
            const CAST: &str = "twilights-splendor";
            always(sim, c, "vividnotions-atk", stats(&[(st::ATKP, 0.21 + 0.07 * r)]));
            let m = Mod::attack("vividnotions-cd", -1, (c, r), |sim, atk, _, &(c, r)| {
                if atk.info.attack_tag != tag::PLUNGE {
                    return None;
                }
                let mut cd = 0.0;
                if sim.status_active(c, PLUNGING) {
                    cd += 0.21 + 0.07 * r;
                }
                if sim.status_active(c, CAST) {
                    cd += 0.3 + 0.1 * r;
                }
                Some(stats(&[(st::CD, cd)]))
            });
            sim.add_mod(c, m);
            sim.subscribe(Ev::StateChange, &format!("vividnotions-plunge-{ck}"), c, |sim, a, &c| {
                if matches!(a, Args::StateChange { next: AnimState::PlungeAttack, .. }) {
                    status(sim, c, PLUNGING, 15 * 60);
                }
            });
            on(sim, &[Ev::Skill, Ev::Burst], &format!("vividnotions-cast-{ck}"), c, |sim, _, &c| status(sim, c, CAST, 15 * 60));
            sim.subscribe(Ev::EnemyDamage, &format!("vividnotions-{ck}"), c, |sim, a, &c| {
                let Args::Damage { atk, .. } = a else { return };
                if atk.info.actor != c || atk.info.attack_tag != tag::PLUNGE || atk.info.durability == 0.0 {
                    return;
                }
                let ends = (sim.chars[c].status_expiry(PLUNGING), sim.chars[c].status_expiry(CAST));
                let spent = |sim: &mut Sim, &(c, p, s): &(usize, i32, i32)| {
                    if sim.chars[c].status_expiry(PLUNGING) == p {
                        sim.delete_mod(c, PLUNGING);
                    }
                    if sim.chars[c].status_expiry(CAST) == s {
                        sim.delete_mod(c, CAST);
                    }
                };
                sim.queue_char_task(c, (c, ends.0, ends.1), spent, 6);
            });
        }
        // the party's bonus is in `init`
        "waveridingwhirl" => {
            sim.subscribe(Ev::Skill, &format!("waveridingwhirl-skill-{ck}"), (c, r), |sim, _, &(c, r)| {
                if !on_field(sim, c) || !ready(sim, c, "waveridingwhirl-icd", 15 * 60) {
                    return;
                }
                let n = sim.chars.iter().filter(|x| x.element == Element::Hydro).count().min(2) as f64;
                timed(sim, c, "waveridingwhirl-buff", 600, stats(&[(st::HPP, 0.15 + 0.05 * r + (0.09 + 0.03 * r) * n)]));
            });
        }
        "wineandsong" => {
            let k = format!("wineandsong-{ck}");
            sim.subscribe(Ev::Dash, &k, (c, 0.15 + 0.05 * r), |sim, _, &(c, v)| {
                if on_field(sim, c) {
                    timed(sim, c, "wineandsong", 300, stats(&[(st::ATKP, v)]));
                }
            });
            sim.subscribe(Ev::EnemyDamage, &k, (c, 0.12 + 0.02 * r), |sim, a, &(c, less)| {
                let Some((_, tag::NORMAL)) = own(a, c) else { return };
                if on_field(sim, c) {
                    let key = format!("wineandsong-{}", sim.chars[c].key);
                    let until = sim.f + 300;
                    let mods = &mut sim.player.dash_stam_mods;
                    mods.retain(|m| m.0 != key);
                    mods.push((key, until, -less));
                }
            });
        }
        _ => return false,
    }
    true
}

pub(super) fn init(sim: &mut Sim, c: usize, key: &str, r: f64, ck: &str) {
    match key {
        "angelosheptades" => {
            for i in 0..sim.chars.len() {
                let m = Mod::attack("pathfinders-light", -1, (c, i), |sim, _, _, &(c, i)| {
                    if !sim.status_active(c, "angelos-heptades-buff") {
                        return None;
                    }
                    let mut v = sim.ext_ref::<W>(c).map_or(lit(0.0), |s| s.v);
                    if !on_field(sim, i) {
                        if !sim.chars[i].is_hexerei {
                            return None;
                        }
                        v *= 0.5;
                    }
                    let mut m = zero_stats();
                    m[st::DMGP] = v;
                    Some(m)
                });
                sim.add_mod(i, m);
            }
        }
        "athousandfloatingdreams" => {
            let e = sim.chars[c].element;
            let (mut same, mut other) = (0.0, 0.0);
            for i in (0..sim.chars.len()).filter(|&i| i != c) {
                *(if sim.chars[i].element == e { &mut same } else { &mut other }) += 1.0;
                always(sim, i, &format!("a-thousand-floating-dreams-party-{ck}"), stats(&[(st::EM, 38.0 + 2.0 * r)]));
            }
            let mut m = stats(&[(st::EM, (24.0 + 8.0 * r) * same)]);
            m[e.dmg_stat().expect("a character's element")] = num((0.06 + 0.04 * r) * other);
            always(sim, c, "a-thousand-floating-dreams", m);
        }
        "hymnofthemaelstrom" => {
            for i in 0..sim.chars.len() {
                let m = Mod::stat("maelstrom-atkp-bonus", -1, Some(st::ATKP), (c, i, r), |sim, &(c, i, r)| {
                    if !on_field(sim, i) || !sim.status_active(c, "maelstrom-buff") {
                        return None;
                    }
                    let over = (sim.char_max_hp(c) - 40000.0).max(0.0);
                    let each = (over * ((0.003 + 0.001 * r) / 1000.0)).min(0.06 + 0.02 * r);
                    let k = if sim.status_active(c, "maelstrom-bonus") { 1.75 } else { 1.0 };
                    let mut m = zero_stats();
                    m[st::ATKP] = each * (count(sim, c) * k);
                    Some(m)
                });
                sim.add_mod(i, m);
            }
        }
        "nightweaverslookingglass" => {
            for i in 0..sim.chars.len() {
                let m = Mod::react("nightweavers", -1, (c, 0.3 + 0.1 * r), |sim, ai, &(c, v)| {
                    if !sim.status_active(c, "prayer-of-the-far-north") || !sim.status_active(c, "new-moon-verse") {
                        return num(0.0);
                    }
                    num(match ai.attack_tag {
                        tag::BLOOM | tag::BOUNTIFUL_CORE => v * 3.0,
                        tag::HYPERBLOOM | tag::BURGEON => v * 2.0,
                        tag::DIRECT_LUNAR_BLOOM => v,
                        _ => 0.0,
                    })
                });
                sim.add_mod(i, m);
            }
        }
        _ => {}
    }
}

/// The bonus of Angelos' Heptades follows the wielder's attack twice a second.
fn heptades(sim: &mut Sim, c: usize, src: i32, r: f64) {
    if w(sim, c).src != src {
        return;
    }
    if !sim.status_active(c, "angelos-heptades-buff") {
        w(sim, c).v = lit(0.0);
        return;
    }
    let atk = total_atk(&sim.select_stat(c, true, &[st::BASE_ATK, st::ATKP, st::ATK]));
    w(sim, c).v = (atk / 1000.0 * (0.07 + 0.03 * r)).min(0.18 + 0.08 * r);
    sim.add_task((c, src, r), |sim, &(c, src, r)| heptades(sim, c, src, r), 30);
}

/// The Cashflow Supervision or the Tome of the Eternal Flow: a stack when the HP of the wielder on the field is drained
/// or really healed.
fn on_hp_change(sim: &mut Sim, c: usize, key: &str, r: f64, tome: bool) {
    sim.subscribe(Ev::PlayerHpDrain, &format!("{key}-drain"), (c, r, tome), |sim, a, &(c, r, tome)| {
        let Args::Drain { char, share, .. } = a else { return };
        if on_field(sim, c) && *char == c && **share > 0.0 {
            hp_changed(sim, c, r, tome);
        }
    });
    sim.subscribe(Ev::Heal, &format!("{key}-heal"), (c, r, tome), |sim, a, &(c, r, tome)| {
        let Args::Heal { to, healed, gained, .. } = a else { return };
        if on_field(sim, c) && *to == c && *healed > 0.0 && *gained > ROUNDING {
            hp_changed(sim, c, r, tome);
        }
    });
}

fn hp_changed(sim: &mut Sim, c: usize, r: f64, tome: bool) {
    if tome { eternal_flow(sim, c, r) } else { cashflow(sim, c, r) }
}

fn cashflow(sim: &mut Sim, c: usize, r: f64) {
    const BUFF: &str = "cashflow-buff";
    if !ready(sim, c, "cashflow-icd", 18) {
        return;
    }
    let n = stack(sim, c, BUFF, 3);
    let m = Mod::attack(BUFF, 240, (c, r), |sim, atk, _, &(c, r)| {
        let each = match atk.info.attack_tag {
            tag::NORMAL => 0.12 + 0.04 * r,
            tag::EXTRA => 0.105 + 0.035 * r,
            _ => return None,
        };
        Some(stats(&[(st::DMGP, each * count(sim, c))]))
    });
    sim.add_mod(c, m.hitlag());
    let m = Mod::react("cashflow-stellar", 240, (c, 0.105 + 0.035 * r), |sim, ai, &(c, each)| {
        num(if ai.attack_tag == tag::DIRECT_STELLAR_CONDUCT { each * count(sim, c) } else { 0.0 })
    });
    sim.add_mod(c, m.hitlag());
    if n == 3 {
        let m = Mod::stat("cashflow-atkspd", 240, Some(st::ATKSPD), 0.06 + 0.02 * r, |sim, &v| {
            (sim.current_state() == AnimState::NormalAttack).then(|| stats(&[(st::ATKSPD, v)]))
        });
        sim.add_mod(c, m.hitlag());
    }
}

fn eternal_flow(sim: &mut Sim, c: usize, r: f64) {
    const BUFF: &str = "eternalflow-buff";
    if !ready(sim, c, "eternalflow-icd", 18) {
        return;
    }
    let n = stack(sim, c, BUFF, 3);
    dmg_stacks(sim, c, BUFF, 240, CA, 0.1 + 0.04 * r);
    if n == 3 && ready(sim, c, "eternalflow-energy-icd", 720) {
        sim.add_energy(c, "eternalflow-energy", 7.0 + r);
    }
}

/// An icy proc of normal and charged attacks, stronger on a frozen or cryo enemy.
pub(super) fn frost_proc(sim: &mut Sim, c: usize, name: &'static str, key: &str, r: f64, mults: (f64, f64)) {
    sim.subscribe(Ev::EnemyDamage, key, (c, name, 0.5 + 0.1 * r, mults), |sim, a, &(c, name, p, mults)| {
        let Some((t @ TargetRef::Enemy(_), at)) = own(a, c) else { return };
        let icd = crate::sim::event::name(&format!("{name}-icd"));
        if !on_field(sim, c) || sim.status_active(c, icd) || !has(NA | CA, at) || !sim.roll(name, p) {
            return;
        }
        status(sim, c, icd, 600);
        let icy = sim.aura_contains(t, Element::Cryo) || sim.aura_contains(t, Element::Frozen);
        around(sim, proc_info(c, name, if icy { mults.1 } else { mults.0 }), t, 3.0, 1, vec![]);
    });
}

fn jade_falls(sim: &mut Sim, c: usize, r: f64) {
    let f = sim.f;
    w(sim, c).src = f;
    let energy = 4.0 + 0.5 * r;
    let give = |sim: &mut Sim, &(c, f, e): &(usize, i32, f64)| {
        if w(sim, c).src == f {
            sim.add_energy(c, "jadefall-energy", e);
        }
    };
    sim.queue_char_task(c, (c, f, energy), give, 142);
    let k = 0.001 + 0.002 * r;
    let v = (sim.char_max_hp(c) * 0.001 * k).min(0.04 + 0.08 * r);
    let stat = sim.chars[c].element.dmg_stat().expect("a character's element");
    let mut m = zero_stats();
    m[stat] = v;
    sim.add_mod(c, Mod::stat_const("jadefall-buff", 180, Some(stat), m).hitlag());
}

/// The bolt of the Eye of Perception jumps between up to five enemies, once each.
fn bounce(sim: &mut Sim, ai: AttackInfo, snap: Snapshot, from: TargetRef, jumps: i32) {
    const MARK: &str = "eye-of-perception-bounce";
    let area = sim.combat.circle_on_target(Pos::Target(from), None, 8.0);
    let f = sim.f;
    let next = sim.combat.closest_enemies_within(&area).into_iter().find(|&e| !sim.combat.enemies[e].status_active(MARK, f));
    let Some(e) = next else { return };
    sim.enemy_add_status(e, MARK, 36, true);
    let again = (jumps < 4)
        .then(|| {
            crate::sim::combat::cb((ai.clone(), snap.clone(), jumps + 1), |sim, a: &AttackCb<'_>, (ai, snap, jumps)| {
                if matches!(a.target, TargetRef::Enemy(_)) {
                    bounce(sim, ai.clone(), snap.clone(), a.target, *jumps);
                }
            })
        })
        .flatten();
    let ap = sim.combat.circle_on_target(Pos::Target(TargetRef::Enemy(e)), None, 0.6);
    sim.queue_attack_with_snap(ai, snap, ap, 10, vec![again]);
}

fn prayer(sim: &mut Sim, c: usize) {
    if on_field(sim, c) {
        let s = w(sim, c);
        s.n = (s.n + 1).min(4);
    }
    sim.queue_char_task(c, c, |sim, &c| prayer(sim, c), 240);
}

fn tulaytullah(sim: &mut Sim, c: usize, src: i32) {
    let s = w(sim, c);
    if s.n <= 9 && s.src == src {
        s.n += 1;
        sim.queue_char_task(c, (c, src), |sim, &(c, src)| tulaytullah(sim, c, src), 60);
    }
}
