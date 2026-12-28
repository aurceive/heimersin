//! Bows.

use super::*;
use crate::sim::types::{AnimState, StrikeType};

pub(super) const KEYS: [&str; 45] = [
    "alleyhunter", "amosbow", "aquasimulacra", "astralvulturescrimsonplumage", "blackcliffwarbow", "breezebornerefrain", "chainbreaker",
    "cloudforged", "compoundbow", "thedaybreakchronicles", "elegyfortheend", "endoftheline", "thefirstgreatmagic",
    "flowerwreathedfeathers", "goldenfrostboundoath", "hamayumi", "silvershowerheartstrings", "huntersbow", "hunterspath",
    "ibispiercer", "kingssquire", "messenger", "mitternachtswaltz", "mouunsmoon", "polarstar", "predator", "prototypecrescent",
    "rainbowserpentsrainbow", "rangegauge", "ravenbow", "recurvebow", "royalbow", "rust", "sacrificialbow", "scionoftheblazingsun",
    "seasonedhuntersbow", "sharpshootersoath", "skywardharp", "slingshot", "snarehook", "songofstillness", "thunderingpulse",
    "fadingtwilight", "theviridescenthunt", "windblumeode",
];

pub(super) fn new(sim: &mut Sim, c: usize, key: &str, r: f64, ck: &str) -> bool {
    match key {
        // no passive
        "huntersbow" | "seasonedhuntersbow" => {}
        // a kill never happens
        "blackcliffwarbow" | "recurvebow" => {}
        // all in `init`
        "chainbreaker" | "thefirstgreatmagic" | "mouunsmoon" => {}
        "royalbow" => royal(sim, c, r),
        "alleyhunter" => {
            let n = sim.chars[c].weapon.params.get("stacks").copied().unwrap_or(0).min(10);
            w(sim, c).n = n as i32;
            dmg_stacks(sim, c, "alley-hunter", -1, ALL, 0.015 + 0.005 * r);
            sim.subscribe(Ev::CharacterSwap, &format!("alley-hunter-{ck}"), c, |sim, a, &c| {
                let Args::Swap { prev, next } = a else { return };
                let (prev, next, f) = (*prev, *next, sim.f);
                if next == c {
                    (w(sim, c).on, w(sim, c).src) = (true, f);
                    sim.queue_char_task(c, (c, f), |sim, &(c, f)| alley_loses(sim, c, f), 240);
                } else if prev == c {
                    (w(sim, c).on, w(sim, c).src) = (false, f);
                    sim.add_task((c, f), |sim, &(c, f)| alley_gains(sim, c, f), 60);
                }
            });
        }
        "amosbow" => {
            sim.add_mod(
                c,
                Mod::attack("amos", -1, (0.09 + 0.03 * r, 0.06 + 0.02 * r), |sim, atk, _, &(flat, each)| {
                    has(NA | CA, atk.info.attack_tag).then(|| {
                        let travel = f64::from(sim.f - atk.snapshot.source_frame) / 60.0;
                        let n = ((travel / 0.1) as i64).min(5) as f64;
                        stats(&[(st::DMGP, flat + each * n)])
                    })
                }),
            );
        }
        "aquasimulacra" => {
            always(sim, c, "aquasimulacra-hp", stats(&[(st::HPP, 0.12 + 0.04 * r)]));
            sim.queue_char_task(c, (c, 0.15 + 0.05 * r), |sim, &(c, v)| aqua(sim, c, v), 30);
        }
        "astralvulturescrimsonplumage" => {
            let m = stats(&[(st::ATKP, 0.18 + 0.06 * r)]);
            let k = format!("astralvulturescrimsonplumage-swirl-{ck}");
            on(sim, &[SWIRLS[0], SWIRLS[1], SWIRLS[2], SWIRLS[3], Ev::StellarSwirl], &k, (c, m), |sim, a, &(c, m)| {
                if own(a, c).is_some() && on_field(sim, c) {
                    timed(sim, c, "astralvulturescrimsonplumage-atkp", 720, m);
                }
            });
        }
        "breezebornerefrain" => {
            always(sim, c, "breeze-born-refrain-er", stats(&[(st::ER, 0.15 + 0.05 * r)]));
            sim.subscribe(Ev::EnemyHit, &format!("breezeborne-refrain-on-hit-{ck}"), c, |sim, a, &c| {
                let Some((_, t)) = own(a, c) else { return };
                if !has(SKILL | BURST, t) || sim.status_active(c, "thus-lied-the-viper") || !ready(sim, c, "breezeborne-icd", 2) {
                    return;
                }
                let s = w(sim, c);
                s.n += 1;
                if s.n >= 3 {
                    s.n = 0;
                    status(sim, c, "thus-lied-the-viper", 720);
                }
            });
        }
        "cloudforged" => {
            sim.subscribe(Ev::EnergyChange, &format!("cloudforged-{ck}"), (c, 30.0 + 10.0 * r), |sim, a, &(c, em)| {
                const BUFF: &str = "cloudforged-em";
                let Args::Energy { char, change, .. } = a else { return };
                if *char != c || *change >= 0.0 {
                    return;
                }
                let n = stack(sim, c, BUFF, 2);
                timed(sim, c, BUFF, 18 * 60, stats(&[(st::EM, em * f64::from(n))]));
            });
        }
        "compoundbow" => {
            sim.subscribe(Ev::EnemyDamage, &format!("compoundbow-{ck}"), (c, r), |sim, a, &(c, r)| {
                const STACKS: &str = "compoundbow-stacks";
                let Some((_, t)) = own(a, c) else { return };
                if !has(NA | CA, t) || !on_field(sim, c) || !ready(sim, c, "compoundbow-icd", 18) {
                    return;
                }
                let n = f64::from(stack(sim, c, STACKS, 4));
                status(sim, c, STACKS, 360);
                timed(sim, c, "compoundbow", 360, stats(&[(st::ATKP, (0.03 + 0.01 * r) * n), (st::ATKSPD, (0.009 + 0.003 * r) * n)]));
            });
        }
        "thedaybreakchronicles" => {
            let s = w(sim, c);
            (s.n, s.m, s.k) = (6, 6, 6);
            sim.add_mod(
                c,
                Mod::attack("stirring-dawn-breeze", -1, (c, 0.075 + 0.025 * r), |sim, atk, _, &(c, each)| {
                    let s = sim.ext_ref::<W>(c)?;
                    let n = match atk.info.attack_tag {
                        tag::NORMAL => s.n,
                        tag::ELEMENTAL_ART | tag::ELEMENTAL_ART_HOLD => s.m,
                        tag::ELEMENTAL_BURST => s.k,
                        _ => return None,
                    };
                    Some(stats(&[(st::DMGP, each * f64::from(n))]))
                }),
            );
            sim.subscribe(Ev::EnemyHit, &format!("daybreak-chronicles-buff-refresh-{ck}"), c, |sim, a, &c| {
                let Some((_, t)) = own(a, c) else { return };
                let kind = match t {
                    tag::NORMAL => 0,
                    tag::ELEMENTAL_ART | tag::ELEMENTAL_ART_HOLD => 1,
                    tag::ELEMENTAL_BURST => 2,
                    _ => return,
                };
                let f = sim.f;
                *daybreak(w(sim, c), kind).1 = f;
                sim.queue_char_task(c, (c, kind, f), |sim, &(c, kind, f)| daybreak_loses(sim, c, kind, f), 60);
                let add = if sim.hexerei_count() >= 2 { 2 } else { 1 };
                let n = daybreak(w(sim, c), kind).0;
                *n = (*n + add).min(6);
            });
            let f = sim.f;
            for kind in 0..3usize {
                sim.queue_char_task(c, (c, kind, f), |sim, &(c, kind, f)| daybreak_loses(sim, c, kind, f), 60);
            }
        }
        "elegyfortheend" => {
            always(sim, c, "elegy-em", stats(&[(st::EM, 45.0 + 15.0 * r)]));
            sim.subscribe(Ev::EnemyDamage, &format!("elegy-{ck}"), (c, r), |sim, a, &(c, r)| {
                let Some((_, t)) = own(a, c) else { return };
                if !has(SKILL | BURST, t) || sim.status_active(c, "elegy-cd") || !ready(sim, c, "elegy-sigil-icd", 12) {
                    return;
                }
                let s = w(sim, c);
                s.n += 1;
                if s.n == 4 {
                    s.n = 0;
                    status(sim, c, "elegy-cd", 20 * 60);
                    for i in 0..sim.chars.len() {
                        timed(sim, i, "elegy-proc", 720, stats(&[(st::EM, 75.0 + 25.0 * r)]));
                        timed(sim, i, MILLENNIAL, 720, stats(&[(st::ATKP, 0.15 + 0.05 * r)]));
                    }
                }
            });
        }
        "endoftheline" => {
            const EFFECT: &str = "endoftheline-effect";
            const DMG_ICD: &str = "endoftheline-dmg-icd";
            sim.subscribe(Ev::Skill, &format!("endoftheline-effect-{ck}"), c, |sim, _, &c| {
                if !on_field(sim, c) || !ready(sim, c, "endoftheline-effect-icd", 12 * 60) {
                    return;
                }
                status(sim, c, EFFECT, 15 * 60);
                sim.delete_mod(c, DMG_ICD);
                w(sim, c).n = 0;
            });
            sim.subscribe(Ev::EnemyDamage, &format!("endoftheline-dmg-{ck}"), (c, 0.6 + 0.2 * r), |sim, a, &(c, mult)| {
                let Some((t, _)) = own(a, c) else { return };
                if !on_field(sim, c) || !sim.status_active(c, EFFECT) || sim.status_active(c, DMG_ICD) {
                    return;
                }
                around(sim, proc_info(c, "End of the Line Proc", mult), t, 2.5, 1, vec![]);
                let s = w(sim, c);
                s.n += 1;
                if s.n == 3 {
                    sim.delete_mod(c, EFFECT);
                } else {
                    status(sim, c, DMG_ICD, 120);
                }
            });
        }
        "flowerwreathedfeathers" => {
            dmg_stacks(sim, c, "flowerwreathedfeathers", -1, CA, 0.045 + 0.015 * r);
            sim.subscribe(Ev::AimShoot, &format!("flower-wreathed-aim-{ck}"), c, |sim, _, &c| {
                if !on_field(sim, c) || !ready(sim, c, "flowerwreathedfeathers-icd", 30) {
                    return;
                }
                let s = w(sim, c);
                s.on = false;
                s.n = (s.n + 1).min(6);
            });
            sim.subscribe(Ev::StateChange, &format!("flower-wreathed-state-{ck}"), c, |sim, a, &c| {
                let Args::StateChange { prev, next, .. } = a else { return };
                if on_field(sim, c) && *prev == AnimState::Aim && *next != AnimState::Aim {
                    wreath_leaves(sim, c);
                }
            });
            sim.subscribe(Ev::CharacterSwap, &format!("flower-wreathed-swap-{ck}"), c, |sim, a, &c| {
                if matches!(a, Args::Swap { prev, .. } if *prev == c) {
                    wreath_leaves(sim, c);
                }
            });
        }
        "goldenfrostboundoath" => {
            always(sim, c, "golden-frostbound-oath-def", stats(&[(st::DEFP, 0.12 + 0.04 * r)]));
            let k = format!("goldenfrostboundoath-on-skill-or-lunar-crystallize-{ck}");
            sim.subscribe(Ev::EnemyDamage, &k, (c, r), |sim, a, &(c, r)| {
                let Some((_, t)) = own(a, c) else { return };
                if t != tag::ELEMENTAL_ART && !has(LUNAR_CRYSTALLIZE, t) {
                    return;
                }
                timed(sim, c, "golden-frostbound-oath-geo", 360, stats(&[(st::GEOP, 0.3 + 0.1 * r)]));
                react(sim, c, "golden-frostbound-oath-lcr", 360, LUNAR_CRYSTALLIZE, 0.3 + 0.1 * r);
                let f = sim.f;
                w(sim, c).src = f;
                frostbound(sim, c, f, r);
            });
        }
        "hamayumi" => {
            reads_energy(sim, &format!("hamayumi-{ck}"));
            sim.add_mod(
                c,
                Mod::attack("hamayumi", -1, (c, 0.12 + 0.04 * r, 0.09 + 0.03 * r), |sim, atk, _, &(c, na, ca)| {
                    let v = match atk.info.attack_tag {
                        tag::NORMAL => na,
                        tag::EXTRA => ca,
                        _ => return None,
                    };
                    let full = sim.chars[c].energy == sim.chars[c].energy_max;
                    Some(stats(&[(st::DMGP, if full { v * 2.0 } else { v })]))
                }),
            );
        }
        "silvershowerheartstrings" => {
            sim.add_mod(
                c,
                Mod::stat("heartstrings", -1, Some(st::HPP), (c, r), |sim, &(c, r)| {
                    let n = heartstrings(sim, c);
                    let all = if n >= 3 { 0.03 + 0.01 * r } else { 0.0 };
                    Some(stats(&[(st::HPP, (0.09 + 0.03 * r) * f64::from(n) + all)]))
                }),
            );
            let k = format!("heartstrings-{ck}");
            sim.subscribe(Ev::Skill, &k, c, |sim, _, &c| {
                if on_field(sim, c) {
                    heartstring(sim, c, "heartstrings-skill", 25 * 60);
                }
            });
            sim.subscribe(Ev::HpDebt, &k, c, |sim, a, &c| {
                let Args::Debt { char, change, .. } = a else { return };
                // the bond grew, or a healing found none to pay
                if *char == c && *change >= 0.0 {
                    heartstring(sim, c, "heartstrings-bond", 25 * 60);
                }
            });
            sim.subscribe(Ev::Heal, &k, c, |sim, a, &c| {
                if matches!(a, Args::Heal { by, .. } if *by == c) {
                    heartstring(sim, c, "heartstrings-healing", 20 * 60);
                }
            });
            sim.add_mod(
                c,
                Mod::attack("heartstrings-cr", -1, (c, 0.21 + 0.07 * r), |sim, atk, _, &(c, cr)| {
                    let on = heartstrings(sim, c) >= 3 || sim.status_active(c, "heartstrings-cr-cancel");
                    (atk.info.attack_tag == tag::ELEMENTAL_BURST && on).then(|| stats(&[(st::CR, cr)]))
                }),
            );
        }
        "hunterspath" => {
            always(sim, c, "hunterspath-dmg-bonus", elemental(num(0.09 + 0.03 * r)));
            sim.subscribe(Ev::EnemyHit, &format!("hunterspath-{ck}"), (c, 1.2 + 0.4 * r), |sim, a, &(c, k)| {
                const BUFF: &str = "hunterspath-tireless-hunt";
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.actor != c || atk.info.attack_tag != tag::EXTRA {
                    return;
                }
                if ready(sim, c, "hunterspath-icd", 720) {
                    status(sim, c, BUFF, 600);
                    w(sim, c).n = 12;
                    return;
                }
                if !sim.status_active(c, BUFF) {
                    return;
                }
                atk.info.flat_dmg += sim.char_stat(c, st::EM) * k;
                let s = w(sim, c);
                s.n -= 1;
                if s.n <= 0 {
                    sim.delete_mod(c, BUFF);
                }
            });
        }
        "ibispiercer" => {
            sim.subscribe(Ev::EnemyDamage, &format!("ibispiercer-{ck}"), (c, 30.0 + 10.0 * r), |sim, a, &(c, em)| {
                const STACKS: &str = "ibispiercer-stacks";
                let Some((_, t)) = own(a, c) else { return };
                if t != tag::EXTRA || !on_field(sim, c) || !ready(sim, c, "ibispiercer-icd", 30) {
                    return;
                }
                let n = stack(sim, c, STACKS, 2);
                timed(sim, c, STACKS, 360, stats(&[(st::EM, em * f64::from(n))]));
            });
        }
        "kingssquire" => {
            let k = format!("kingssquire-{ck}");
            on(sim, &[Ev::Skill, Ev::Burst], &k, (c, r), |sim, _, &(c, r)| {
                if !on_field(sim, c) || !ready(sim, c, "kingssquire-icd", 20 * 60) {
                    return;
                }
                timed(sim, c, "kingssquire", 720, stats(&[(st::EM, 40.0 + 20.0 * r)]));
                sim.queue_char_task(c, (c, r), |sim, &(c, r)| squire(sim, c, r), 720);
            });
            sim.subscribe(Ev::CharacterSwap, &k, (c, r), |sim, a, &(c, r)| {
                if matches!(a, Args::Swap { prev, .. } if *prev == c) {
                    squire(sim, c, r);
                }
            });
        }
        "messenger" => {
            sim.subscribe(Ev::EnemyDamage, &format!("messenger-{ck}"), (c, 0.75 + 0.25 * r), |sim, a, &(c, mult)| {
                let Args::Damage { target, atk, .. } = a else { return };
                let t = *target;
                if atk.info.actor != c || !on_field(sim, c) || !atk.info.hit_weak_point || !ready(sim, c, "messenger-icd", 600) {
                    return;
                }
                let mut ai = proc_info(c, "Messenger Proc", mult);
                (ai.attack_tag, ai.strike_type, ai.hit_weak_point) = (tag::NONE, StrikeType::Pierce, true);
                single(sim, ai, t);
            });
        }
        "mitternachtswaltz" => {
            sim.subscribe(Ev::EnemyDamage, &format!("mitternachtswaltz-{ck}"), (c, 0.15 + 0.05 * r), |sim, a, &(c, v)| {
                let Some((_, t)) = own(a, c) else { return };
                if !on_field(sim, c) || sim.f <= w(sim, c).src {
                    return;
                }
                w(sim, c).src = sim.f + 1;
                if t == tag::NORMAL {
                    dmg(sim, c, "mitternachtswaltz-ele", 300, SKILL, v);
                }
                if has(SKILL, t) {
                    dmg(sim, c, "mitternachtswaltz-na", 300, NA, v);
                }
            });
        }
        "polarstar" => {
            const KINDS: [&str; 4] = ["polar-star-normal", "polar-star-charged", "polar-star-skill", "polar-star-burst"];
            sim.add_mod(
                c,
                Mod::stat("polar-star-atk", -1, None, (c, r), |sim, &(c, r)| {
                    let n = KINDS.iter().filter(|&&k| sim.status_active(c, k)).count();
                    let all = if n >= 4 { 0.06 + 0.02 * r } else { 0.0 };
                    Some(stats(&[(st::ATKP, (0.075 + 0.025 * r) * n as f64 + all)]))
                }),
            );
            sim.subscribe(Ev::EnemyDamage, &format!("polar-star-{ck}"), c, |sim, a, &c| {
                let Some((_, t)) = own(a, c) else { return };
                if !on_field(sim, c) {
                    return;
                }
                if let Some(k) = [NA, CA, SKILL, BURST].iter().position(|&m| has(m, t)) {
                    status(sim, c, KINDS[k], 720);
                }
            });
            dmg(sim, c, "polar-star-dmg", -1, SKILL | BURST, 0.09 + 0.03 * r);
        }
        "predator" => {
            if sim.chars[c].weapon.params.get("passive").copied().unwrap_or(1) != 1 {
                return true;
            }
            if ck == "aloy" {
                always(sim, c, "predator-atk", stats(&[(st::ATK, 66.0)]));
            }
            sim.subscribe(Ev::EnemyDamage, &format!("predator-{ck}"), c, |sim, a, &c| {
                const STACKS: &str = "predator-stacks";
                let Args::Damage { atk, amount, .. } = a else { return };
                if atk.info.actor != c || !on_field(sim, c) || atk.info.element != Element::Cryo || *amount == 0.0 {
                    return;
                }
                stack(sim, c, STACKS, 2);
                status(sim, c, STACKS, 360);
                dmg_stacks(sim, c, "predator-dmg", 360, NA | CA, 0.1);
            });
        }
        "prototypecrescent" => {
            sim.subscribe(Ev::EnemyDamage, &format!("prototype-crescent-{ck}"), (c, 0.27 + 0.09 * r), |sim, a, &(c, v)| {
                let Args::Damage { atk, .. } = a else { return };
                if atk.info.actor == c && on_field(sim, c) && atk.info.hit_weak_point {
                    timed(sim, c, "prototype-crescent", 600, stats(&[(st::ATKP, v)]));
                }
            });
        }
        "rainbowserpentsrainbow" => {
            sim.subscribe(Ev::EnemyDamage, &format!("rainbow-serpent-bow-{ck}"), (c, 0.21 + 0.07 * r), |sim, a, &(c, v)| {
                if own(a, c).is_some() && !on_field(sim, c) {
                    timed(sim, c, "rainbow-serpent-bow", 480, stats(&[(st::ATKP, v)]));
                }
            });
        }
        "rangegauge" => struggle(sim, c, r, "range-gauge"),
        "ravenbow" => against(sim, c, "ravenbow", Element::Hydro, Element::Pyro, 0.09 + 0.03 * r),
        "rust" => {
            dmg(sim, c, "rust", -1, NA, 0.3 + 0.1 * r);
            dmg(sim, c, "rust-charged", -1, CA, -0.1);
        }
        "scionoftheblazingsun" => {
            sim.add_mod(
                c,
                Mod::attack("scion", -1, 0.21 + 0.07 * r, |sim, atk, t, &v| {
                    let TargetRef::Enemy(e) = t else { return None };
                    let marked = sim.combat.enemies[e].status_active("scion-heartsearer", sim.f);
                    (marked && atk.info.attack_tag == tag::EXTRA).then(|| stats(&[(st::DMGP, v)]))
                }),
            );
            sim.subscribe(Ev::EnemyDamage, &format!("scion-{ck}"), (c, 0.45 + 0.15 * r), |sim, a, &(c, mult)| {
                let Some((t @ TargetRef::Enemy(_), tag::EXTRA)) = own(a, c) else { return };
                if !on_field(sim, c) || sim.status_active(c, "scion-icd") {
                    return;
                }
                let mut ai = proc_info(c, "Sunfire Arrow", mult);
                ai.strike_type = StrikeType::Pierce;
                let cb = crate::sim::combat::cb((), |sim, a: &AttackCb<'_>, _| {
                    if let TargetRef::Enemy(e) = a.target {
                        sim.enemy_add_status(e, "scion-heartsearer", 600, true);
                    }
                });
                let ap = sim.combat.circle_on_target(Pos::Target(t), None, 3.5);
                sim.queue_attack(ai, ap, 15, 15, vec![cb]);
                status(sim, c, "scion-icd", 600);
            });
        }
        "sharpshootersoath" => {
            sim.add_mod(
                c,
                Mod::attack("sharpshooter", -1, 0.18 + 0.06 * r, |_, atk, _, &v| atk.info.hit_weak_point.then(|| stats(&[(st::DMGP, v)]))),
            );
        }
        "skywardharp" => {
            always(sim, c, "skyward harp", stats(&[(st::CD, 0.15 + 0.05 * r)]));
            sim.subscribe(Ev::EnemyDamage, &format!("skyward-harp-{ck}"), (c, 0.5 + 0.1 * r, 270 - 30 * r as i32), |sim, a, &(c, p, cd)| {
                let Args::Damage { target, atk, amount } = a else { return };
                let t = *target;
                if atk.info.actor != c || !on_field(sim, c) || sim.status_active(c, "skyward-harp-icd") {
                    return;
                }
                if !sim.roll("skyward-harp", p) || *amount == 0.0 {
                    return;
                }
                let mut ai = proc_info(c, "Skyward Harp Proc", 1.25);
                ai.strike_type = StrikeType::Pierce;
                around(sim, ai, t, 3.0, 1, vec![]);
                status(sim, c, "skyward-harp-icd", cd);
            });
        }
        "slingshot" => {
            // the blades of Tartaglia and the shells of Chasca are not arrows
            let melee = sim.chars[c].key == "tartaglia";
            let shells = sim.chars[c].key == "chasca";
            sim.add_mod(
                c,
                Mod::attack("slingshot", -1, (0.3 + 0.06 * r, melee, shells), |sim, atk, _, &(v, melee, shells)| {
                    let own = melee && atk.info.strike_type == StrikeType::Slash || shells && atk.info.additional_tags.contains(&tag::NIGHTSOUL);
                    (has(NA | CA, atk.info.attack_tag) && !own)
                        .then(|| stats(&[(st::DMGP, if sim.f - atk.snapshot.source_frame > 18 { -0.1 } else { v })]))
                }),
            );
        }
        "snarehook" => moonsign_reactions(sim, c, "snarehook-em", &format!("snarehook-{ck}"), st::EM, 45.0 + 15.0 * r),
        "songofstillness" => when_healed(sim, c, &format!("songofstillness-{ck}"), "songofstillness-dmg-boost", st::DMGP, 0.12 + 0.04 * r),
        "thunderingpulse" => {
            reads_energy(sim, &format!("thundering-pulse-{ck}"));
            let k = format!("thundering-pulse-{ck}");
            sim.subscribe(Ev::EnemyDamage, &k, c, |sim, a, &c| {
                let Args::Damage { atk, amount, .. } = a else { return };
                if atk.info.actor == c && atk.info.attack_tag == tag::NORMAL && *amount != 0.0 {
                    status(sim, c, "thundering-pulse-normal", 300);
                }
            });
            sim.subscribe(Ev::Skill, &k, c, |sim, _, &c| {
                if on_field(sim, c) {
                    status(sim, c, "thundering-pulse-skill", 600);
                }
            });
            sim.add_mod(
                c,
                Mod::attack("thundering-pulse", -1, (c, r), |sim, atk, _, &(c, r)| {
                    let mut m = stats(&[(st::ATKP, 0.15 + 0.05 * r)]);
                    if atk.info.attack_tag == tag::NORMAL {
                        let n = usize::from(sim.chars[c].energy < sim.chars[c].energy_max)
                            + usize::from(sim.status_active(c, "thundering-pulse-normal"))
                            + usize::from(sim.status_active(c, "thundering-pulse-skill"));
                        m[st::DMGP] = num(if n >= 3 { 0.3 + 0.1 * r } else { n as f64 * (0.09 + 0.03 * r) });
                    }
                    Some(m)
                }),
            );
        }
        "fadingtwilight" => {
            sim.add_mod(
                c,
                Mod::attack("twilight-bonus-dmg", -1, (c, r), |sim, _, _, &(c, r)| {
                    let v = match count(sim, c) as i32 {
                        2 => 0.105 + 0.035 * r,
                        1 => 0.075 + 0.025 * r,
                        _ => 0.045 + 0.015 * r,
                    };
                    Some(stats(&[(st::DMGP, v)]))
                }),
            );
            sim.subscribe(Ev::EnemyDamage, &format!("fadingtwilight-{ck}"), c, |sim, a, &c| {
                if own(a, c).is_some() && ready(sim, c, "twilight-icd", 420) {
                    let s = w(sim, c);
                    s.n = (s.n + 1) % 3;
                }
            });
        }
        "theviridescenthunt" => {
            sim.subscribe(Ev::EnemyDamage, &format!("viridescent-{ck}"), (c, 0.3 + 0.1 * r, 900 - 60 * r as i32), |sim, a, &(c, mult, cd)| {
                let Some((t, at)) = own(a, c) else { return };
                if !on_field(sim, c) || !has(NA | CA, at) || sim.status_active(c, "viridescent-hunt-icd") || !roll_at_most(sim, "viridescent-hunt", 0.5) {
                    return;
                }
                for i in 0..=8 {
                    around(sim, proc_info(c, "Viridescent", mult), t, 3.0, i * 30 + 1, vec![]);
                }
                status(sim, c, "viridescent-hunt-icd", cd);
            });
        }
        "windblumeode" => {
            sim.subscribe(Ev::Skill, &format!("windblume-{ck}"), (c, 0.12 + 0.04 * r), |sim, _, &(c, v)| {
                if on_field(sim, c) {
                    timed(sim, c, "windblume", 360, stats(&[(st::ATKP, v)]));
                }
            });
        }
        _ => return false,
    }
    true
}

pub(super) fn init(sim: &mut Sim, c: usize, key: &str, r: f64, _ck: &str) {
    match key {
        "alleyhunter" => {
            let (away, f) = (!on_field(sim, c), sim.f);
            if away {
                sim.add_task((c, f), |sim, &(c, f)| alley_gains(sim, c, f), 1);
            }
            (w(sim, c).on, w(sim, c).src) = (!away, f);
        }
        "astralvulturescrimsonplumage" => {
            let e = sim.chars[c].element;
            let others = sim.chars.iter().filter(|x| x.element != e).count();
            if others > 0 {
                let v = (0.025 * r + 0.075) * if others >= 2 { 2.4 } else { 1.0 };
                dmg(sim, c, "astralvulturescrimsonplumage-dmg", -1, CA, v * 2.0);
                dmg(sim, c, "astralvulturescrimsonplumage-burst", -1, BURST, v);
            }
        }
        "breezebornerefrain" => {
            for i in 0..sim.chars.len() {
                let m = Mod::react("breezeborne-stellar", -1, (c, 0.18 + 0.06 * r), |sim, ai, &(c, v)| {
                    num(if has(STELLAR, ai.attack_tag) && sim.status_active(c, "thus-lied-the-viper") { v } else { 0.0 })
                });
                sim.add_mod(i, m);
            }
        }
        "chainbreaker" => {
            let e = sim.chars[c].element;
            let n = sim.chars.iter().filter(|x| x.element != e || crate::sim::kits::from_natlan(&x.key)).count() as f64;
            always(sim, c, "chain-breaker-atk", stats(&[(st::ATKP, (0.036 + 0.012 * r) * n)]));
            if n >= 3.0 {
                always(sim, c, "chain-breaker-em", stats(&[(st::EM, 18.0 + 6.0 * r)]));
            }
        }
        "thefirstgreatmagic" => {
            let e = sim.chars[c].element;
            let same = sim.chars.iter().filter(|x| x.element == e).count().min(3) as f64;
            always(sim, c, "thefirstgreatmagic-atk", stats(&[(st::ATKP, (0.12 + 0.04 * r) * same)]));
            dmg(sim, c, "thefirstgreatmagic-dmg%", -1, CA, 0.12 + 0.04 * r);
        }
        "mouunsmoon" => wavebreaker(sim, c, r),
        _ => {}
    }
}

fn alley_loses(sim: &mut Sim, c: usize, src: i32) {
    let s = w(sim, c);
    if s.on && s.n > 0 && s.src == src {
        s.n = (s.n - 2).max(0);
        sim.queue_char_task(c, (c, src), |sim, &(c, src)| alley_loses(sim, c, src), 60);
    }
}

fn alley_gains(sim: &mut Sim, c: usize, src: i32) {
    let s = w(sim, c);
    if !s.on && s.n < 10 && s.src == src {
        s.n += 1;
        sim.add_task((c, src), |sim, &(c, src)| alley_gains(sim, c, src), 60);
    }
}

fn aqua(sim: &mut Sim, c: usize, v: f64) {
    let area = sim.combat.circle_on_target(Pos::Target(TargetRef::Player), None, 8.0);
    if !sim.combat.enemies_within(&area).is_empty() {
        dmg(sim, c, "aquasimulacra-dmg", 72, ALL, v);
    }
    sim.queue_char_task(c, (c, v), |sim, &(c, v)| aqua(sim, c, v), 30);
}

/// The stacks of the Daybreak Chronicles for normal attacks, the skill or the burst, and when the last one came.
fn daybreak(s: &mut W, kind: usize) -> (&mut i32, &mut i32) {
    match kind {
        0 => (&mut s.n, &mut s.src),
        1 => (&mut s.m, &mut s.src2),
        _ => (&mut s.k, &mut s.src3),
    }
}

fn daybreak_loses(sim: &mut Sim, c: usize, kind: usize, src: i32) {
    let (n, last) = daybreak(w(sim, c), kind);
    if *n == 0 || *last != src {
        return;
    }
    *n -= 1;
    if *n != 0 {
        sim.queue_char_task(c, (c, kind, src), |sim, &(c, kind, src)| daybreak_loses(sim, c, kind, src), 60);
    }
}

/// Aiming is over or the archer has left: ten seconds later the stacks are lost.
fn wreath_leaves(sim: &mut Sim, c: usize) {
    let f = sim.f;
    let s = w(sim, c);
    if s.on {
        return;
    }
    (s.on, s.src) = (true, f);
    sim.queue_char_task(
        c,
        (c, f),
        |sim, &(c, f)| {
            if w(sim, c).src != f || (on_field(sim, c) && sim.current_state() == AnimState::Aim) {
                return;
            }
            w(sim, c).n = 0;
        },
        600,
    );
}

/// Once a second while the bow's own bonus lasts: the others get theirs near a moondrift.
fn frostbound(sim: &mut Sim, c: usize, src: i32, r: f64) {
    if w(sim, c).src != src || !sim.status_active(c, "golden-frostbound-oath-geo") {
        return;
    }
    let near = sim.moondrifts_within(16.0) > 0;
    sim.queue_char_task(c, (c, src, r), |sim, &(c, src, r)| frostbound(sim, c, src, r), 60);
    if !near {
        return;
    }
    const GEO: &str = "golden-frostbound-oath-team-geo";
    const LCR: &str = "golden-frostbound-oath-team-lcr";
    for i in (0..sim.chars.len()).filter(|&i| i != c) {
        let f = sim.f;
        let left = sim.chars[i].status_duration(GEO, f);
        if !sim.extend_status(i, GEO, 120 - left) {
            timed(sim, i, GEO, 120, stats(&[(st::GEOP, 0.15 + 0.05 * r)]));
        }
        let left = sim.chars[i].status_duration(LCR, f);
        if !sim.extend_status(i, LCR, 120 - left) {
            react(sim, i, LCR, 120, LUNAR_CRYSTALLIZE, 0.15 + 0.05 * r);
        }
    }
}

fn heartstrings(sim: &Sim, c: usize) -> i32 {
    ["heartstrings-skill", "heartstrings-bond", "heartstrings-healing"].iter().filter(|&&k| sim.status_active(c, k)).count() as i32
}

fn heartstring(sim: &mut Sim, c: usize, key: &'static str, dur: i32) {
    status(sim, c, key, dur);
    sim.queue_char_task(
        c,
        (c, key),
        |sim, &(c, key)| {
            if !sim.status_active(c, key) {
                heartstrings_changed(sim, c);
            }
        },
        dur + 1,
    );
    heartstrings_changed(sim, c);
}

fn heartstrings_changed(sim: &mut Sim, c: usize) {
    let n = heartstrings(sim, c);
    if w(sim, c).n == 3 && n < 3 {
        status(sim, c, "heartstrings-cr-cancel", 240);
    }
    w(sim, c).n = n;
}

fn squire(sim: &mut Sim, c: usize, r: f64) {
    if !sim.status_active(c, "kingssquire") {
        return;
    }
    sim.delete_mod(c, "kingssquire");
    let at = closest(sim, 15.0).map_or(TargetRef::Player, TargetRef::Enemy);
    let mut ai = proc_info(c, "King's Squire Proc", 0.8 + 0.2 * r);
    ai.durability = 0.0;
    around(sim, ai, at, 1.6, 1, vec![]);
}

/// The Range Gauge and the Prospector's Drill: healing leaves marks, a skill or a burst turns them into a bonus.
pub(super) fn struggle(sim: &mut Sim, c: usize, r: f64, name: &'static str) {
    let ck = sim.chars[c].key.clone();
    marks(sim, c, &format!("{name}-heal-{ck}"), name);
    on(sim, &[Ev::Burst, Ev::Skill], &format!("{name}-struggle-{ck}"), (c, r, name), |sim, _, &(c, r, name)| {
        let Some(n) = spend_marks(sim, c, name) else { return };
        let mut m = elemental(num((0.055 + 0.015 * r) * n));
        m[st::ATKP] = num((0.02 + 0.01 * r) * n);
        timed(sim, c, name, 600, m);
    });
}

/// Healing of the wielder or by them leaves up to three marks for 30 s.
pub(super) fn marks(sim: &mut Sim, c: usize, key: &str, name: &'static str) {
    sim.subscribe(Ev::Heal, key, (c, name), |sim, a, &(c, name)| {
        let Args::Heal { by, to, healed, .. } = a else { return };
        if (*by != c && *to != c) || *healed <= 0.0 {
            return;
        }
        let symbol = mark(name);
        stack(sim, c, symbol, 3);
        status(sim, c, symbol, 30 * 60);
    });
}

fn mark(name: &str) -> &'static str {
    crate::sim::event::name(&format!("{name}-symbol"))
}

/// The marks, if the skill or the burst may spend them now.
pub(super) fn spend_marks(sim: &mut Sim, c: usize, name: &str) -> Option<f64> {
    let symbol = mark(name);
    if !sim.status_active(c, symbol) || !on_field(sim, c) || !ready(sim, c, &format!("{name}-icd"), 15 * 60) {
        return None;
    }
    let n = w(sim, c).n;
    sim.delete_mod(c, symbol);
    w(sim, c).n = 0;
    Some(f64::from(n))
}

/// A bonus after a reaction of the wielder on an enemy, twice as large in the Ascendant Gleam.
pub(super) fn moonsign_reactions(sim: &mut Sim, c: usize, buff: &'static str, key: &str, stat: usize, v: f64) {
    on_reactions(sim, key, (c, buff, stat, v), |sim, a, &(c, buff, stat, v)| {
        if !enemy_hit(a) || own(a, c).is_none() {
            return;
        }
        let m = Mod::stat(buff, 720, Some(stat), (stat, v), |sim, &(stat, v)| {
            Some(stats(&[(stat, if sim.moonsign_level() >= 2 { v * 2.0 } else { v })]))
        });
        sim.add_mod(c, m.hitlag());
    });
}

/// A bonus for eight seconds after the wielder is healed.
pub(super) fn when_healed(sim: &mut Sim, c: usize, key: &str, buff: &'static str, stat: usize, v: f64) {
    sim.subscribe(Ev::Heal, key, (c, buff, stat, v), |sim, a, &(c, buff, stat, v)| {
        if matches!(a, Args::Heal { to, .. } if *to == c) {
            timed(sim, c, buff, 480, stats(&[(stat, v)]));
        }
    });
}
