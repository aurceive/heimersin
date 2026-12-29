//! Swords.

use super::bow::{marks, moonsign_reactions, spend_marks};
use super::claymore::leaf;
use super::*;
use crate::num::Real;
use crate::sim::types::total_atk;

pub(super) const KEYS: [&str; 44] = [
    "absolution", "thealleyflash", "amenomakageuchi", "aquilafavonia", "athameartis", "azurelight", "beyondthechrysalis",
    "blackclifflongsword", "theblacksword", "calamityofeshu", "coolsteel", "darkironsword", "thedockhandsassistant", "emberwell",
    "filletblade", "finaleofthedeep", "theflute", "lightoffoliarincision", "freedomsworn", "harangeppakufutsu", "harbingerofdawn",
    "hereticsmoltenblade", "kagotsurubeisshin", "keyofkhajnisut", "lightbearingmoonshard", "lionsroar", "mistsplitterreforged",
    "moonweaversdawn", "prototyperancour", "royallongsword", "sapwoodblade", "serenityscall", "silverlight", "silversword",
    "skyridersword", "skywardblade", "sturdybone", "summitshaper", "swordofdescension", "swordofnarzissenkreuz", "toukaboushigure",
    "travelershandysword", "urakumisugiri", "whitelakefrostfeather",
];

pub(super) fn new(sim: &mut Sim, c: usize, key: &str, r: f64, ck: &str) -> bool {
    match key {
        // no passive; a kill never happens
        "silversword" | "blackclifflongsword" => {}
        // all in `init`
        "athameartis" => {}
        "royallongsword" => royal(sim, c, r),
        "summitshaper" => golden_majesty(sim, c, r),
        "absolution" => {
            always(sim, c, "absolution-crit-dmg", stats(&[(st::CD, 0.15 + 0.05 * r)]));
            sim.subscribe(Ev::HpDebt, &format!("absolution-{ck}"), (c, 0.12 + 0.04 * r), |sim, a, &(c, each)| {
                const BUFF: &str = "absolution-dmg-bonus";
                let Args::Debt { char, change, .. } = a else { return };
                if *char != c || *change <= 0.0 {
                    return;
                }
                stack(sim, c, BUFF, 3);
                dmg_stacks(sim, c, BUFF, 360, ALL, each);
            });
        }
        "thealleyflash" => {
            const LOCKOUT: &str = "alley-flash-lockout";
            sim.subscribe(Ev::PlayerHpDrain, &format!("alleyflash-{ck}"), c, |sim, a, &c| {
                let Args::Drain { char, share, external } = a else { return };
                if *char == c && **share > 0.0 && *external {
                    status(sim, c, LOCKOUT, 300);
                }
            });
            let m = Mod::stat("alleyflash", -1, None, (c, 0.09 + 0.03 * r), |sim, &(c, v)| {
                (!sim.status_active(c, LOCKOUT)).then(|| stats(&[(st::DMGP, v)]))
            });
            sim.add_mod(c, m);
        }
        "amenomakageuchi" => {
            const SEEDS: [&str; 3] = ["amenoma-seed-0", "amenoma-seed-1", "amenoma-seed-2"];
            sim.subscribe(Ev::Skill, &format!("amenoma-skill-{ck}"), c, |sim, _, &c| {
                if !on_field(sim, c) || !ready(sim, c, "amenoma-icd", 300) {
                    return;
                }
                let mut index = 0;
                for (i, s) in SEEDS.iter().enumerate() {
                    if sim.chars[c].status_expiry(s) < sim.chars[c].status_expiry(SEEDS[index]) {
                        index = i;
                    }
                }
                status(sim, c, SEEDS[index], 30 * 60);
            });
            sim.subscribe(Ev::Burst, &format!("amenoma-burst-{ck}"), (c, 4.5 + 1.5 * r), |sim, _, &(c, refund)| {
                if !on_field(sim, c) {
                    return;
                }
                let mut n = 0;
                for s in SEEDS {
                    n += i32::from(sim.status_active(c, s));
                    sim.delete_mod(c, s);
                }
                if n > 0 {
                    sim.queue_char_task(c, (c, refund * f64::from(n)), |sim, &(c, e)| sim.add_energy(c, "amenoma", e), 180);
                }
            });
        }
        "aquilafavonia" => {
            always(sim, c, "aquila favonia", stats(&[(st::ATKP, 0.15 + 0.05 * r)]));
            sim.subscribe(Ev::PlayerHpDrain, &format!("aquila-{ck}"), (c, 1.7 + 0.3 * r, 0.85 + 0.15 * r), |sim, a, &(c, mult, heal)| {
                let Args::Drain { char, share, external } = a else { return };
                if *char != c || **share <= 0.0 || !*external || !ready(sim, c, "aquila-icd", 900) {
                    return;
                }
                let mut ai = proc_info(c, "Aquila Favonia", mult);
                let snap = sim.snapshot(c, &mut ai);
                let amount = total_atk(&snap.stats) * heal;
                let ap = sim.combat.circle_on_target(Pos::Target(TargetRef::Player), None, 6.0);
                sim.queue_attack_with_snap(ai, snap, ap, 1, vec![]);
                let (to, bonus) = (sim.player.active, sim.char_stat(c, st::HEAL));
                sim.heal_with(c, to, amount, bonus);
            });
        }
        "azurelight" => {
            reads_energy(sim, &format!("azurelight-{ck}"));
            sim.subscribe(Ev::Skill, &format!("azurelight-{ck}"), (c, 0.18 + 0.06 * r, 0.30 + 0.10 * r), |sim, _, &(c, atk, cd)| {
                if !on_field(sim, c) {
                    return;
                }
                let m = Mod::stat("azurelight-buff", 720, None, (c, atk, cd), |sim, &(c, atk, cd)| {
                    let empty = sim.chars[c].energy.val() == 0.0;
                    Some(stats(&[(st::ATKP, if empty { atk * 2.0 } else { atk }), (st::CD, if empty { cd } else { 0.0 })]))
                });
                sim.add_mod(c, m.hitlag());
            });
        }
        "beyondthechrysalis" => {
            const CD: &str = "beyond-the-chrysalis-crit-dmg";
            const STELLAR_BUFF: &str = "beyond-the-chrysalis-stellar-buff";
            const ENERGY_ICD: &str = "beyond-the-chrysalis-energy-icd";
            let k = format!("beyond-the-chrysalis-{ck}");
            on(sim, &[Ev::Skill, Ev::Burst], &k, (c, r), |sim, _, &(c, r)| {
                if !on_field(sim, c) {
                    return;
                }
                match w(sim, c).n {
                    0 => timed(sim, c, CD, 600, stats(&[(st::CD, 0.4 + 0.16 * r)])),
                    1 => {
                        let swirls = 1 << tag::DIRECT_STELLAR_SWIRL | 1 << tag::REACTION_STELLAR_SWIRL;
                        react(sim, c, STELLAR_BUFF, 600, swirls, 0.27 + 0.09 * r);
                    }
                    _ => {
                        if ready(sim, c, ENERGY_ICD, 240) {
                            sim.add_energy(c, "beyond-the-chrysalis-energy", 4.5 + 0.5 * r);
                        }
                    }
                }
                let s = w(sim, c);
                s.n = (s.n + 1) % 3;
            });
            sim.subscribe(Ev::CharacterSwap, &k, c, |sim, a, &c| {
                if matches!(a, Args::Swap { prev, .. } if *prev == c) {
                    w(sim, c).n = 0;
                    for key in [CD, STELLAR_BUFF, ENERGY_ICD] {
                        sim.delete_mod(c, key);
                    }
                }
            });
        }
        "theblacksword" => {
            dmg(sim, c, "blacksword", -1, NA | CA, 0.15 + 0.05 * r);
            sim.subscribe(Ev::EnemyDamage, &format!("black-sword-{ck}"), (c, 0.5 + 0.1 * r), |sim, a, &(c, k)| {
                let Args::Damage { atk, .. } = a else { return };
                if atk.info.actor != c || !has(NA | CA, atk.info.attack_tag) || !on_field(sim, c) {
                    return;
                }
                if sim.status_active(c, "black-sword-icd") || !sim.crit_proc("black-sword", 1.0) {
                    return;
                }
                let amount = total_atk(&atk.snapshot.stats) * k;
                let (to, bonus) = (sim.player.active, sim.char_stat(c, st::HEAL));
                sim.heal_with(c, to, amount, bonus);
                status(sim, c, "black-sword-icd", 300);
            });
        }
        "calamityofeshu" => {
            let m = stats(&[(st::DMGP, 0.15 + 0.05 * r), (st::CR, 0.06 + 0.02 * r)]);
            sim.add_mod(
                c,
                Mod::attack("calamityofeshu", -1, (c, m), |sim, atk, _, &(c, m)| {
                    (sim.char_is_shielded(c) && has(NA | CA, atk.info.attack_tag)).then_some(m)
                }),
            );
        }
        "coolsteel" => against(sim, c, "coolsteel", Element::Hydro, Element::Cryo, 0.09 + 0.03 * r),
        "darkironsword" => {
            let v = 0.15 + 0.05 * r;
            let events = [
                (Ev::Overload, false),
                (Ev::Superconduct, false),
                (Ev::StellarConduct, false),
                (Ev::ElectroCharged, false),
                (Ev::LunarCharged, false),
                (Ev::Quicken, false),
                (Ev::Aggravate, false),
                (Ev::Hyperbloom, true),
                (Ev::SwirlElectro, false),
            ];
            for (e, cores) in events {
                sim.subscribe(e, &format!("darkironsword-{ck}"), (c, v, cores), |sim, a, &(c, v, cores)| {
                    if (cores || enemy_hit(a)) && own(a, c).is_some() && on_field(sim, c) {
                        timed(sim, c, "darkironsword", 720, stats(&[(st::ATKP, v)]));
                    }
                });
            }
        }
        "thedockhandsassistant" => {
            const NAME: &str = "dockhands-assistant";
            marks(sim, c, &format!("dockhands-assistant-heal-{ck}"), NAME);
            let k = format!("dockhands-assistant-roused-{ck}");
            on(sim, &[Ev::Burst, Ev::Skill], &k, (c, 30.0 + 10.0 * r, 1.5 + 0.5 * r), |sim, _, &(c, em, refund)| {
                let Some(n) = spend_marks(sim, c, NAME) else { return };
                timed(sim, c, "dockhands-assistant-em", 600, stats(&[(st::EM, em * n)]));
                sim.queue_char_task(c, (c, refund * n), |sim, &(c, e)| sim.add_energy(c, "dockhands-assistant-energy", e), 120);
            });
        }
        "emberwell" => {
            on_reactions(sim, &format!("emberwell-on-reaction-{ck}"), (c, 0.12 + 0.04 * r), |sim, a, &(c, v)| {
                if own(a, c).is_some() {
                    timed(sim, c, "emberwell-atk", 720, stats(&[(st::ATKP, v)]));
                }
            });
            let k = format!("emberwell-stellar-{ck}");
            on(sim, &[Ev::StellarConduct, Ev::StellarSwirl], &k, (c, 0.12 + 0.04 * r), |sim, a, &(c, v)| {
                if own(a, c).is_some() {
                    react(sim, c, "emberwell-stellar", 720, STELLAR, v);
                }
            });
        }
        "filletblade" => {
            sim.subscribe(Ev::EnemyDamage, &format!("fillet-blade-{ck}"), (c, 2.0 + 0.4 * r, 960 - 60 * r as i32), |sim, a, &(c, mult, cd)| {
                let Args::Damage { target, atk, amount } = a else { return };
                let t = *target;
                if atk.info.actor != c || !on_field(sim, c) || sim.status_active(c, "fillet-blade-icd") {
                    return;
                }
                if !roll_at_most(sim, "fillet-blade", 0.5) || *amount == 0.0 {
                    return;
                }
                single(sim, proc_info(c, "Fillet Blade Proc", mult), t);
                status(sim, c, "fillet-blade-icd", cd);
            });
        }
        "finaleofthedeep" => {
            sim.subscribe(Ev::Skill, &format!("finaleofthedeep-atk{ck}"), (c, 0.09 + 0.03 * r), |sim, _, &(c, v)| {
                if !on_field(sim, c) || !ready(sim, c, "finaleofthedeep-icd", 600) {
                    return;
                }
                timed(sim, c, "finaleofthedeep-atk-boost", 900, stats(&[(st::ATKP, v)]));
                sim.change_debt(c, num(0.25));
            });
            sim.subscribe(Ev::HpDebt, &format!("finaleofthedeep-flatatk{ck}"), (c, r), |sim, a, &(c, r)| {
                let Args::Debt { char, change, .. } = a else { return };
                if *char != c {
                    return;
                }
                // what counts is what the bond grew by; any payment or healing with no bond left turns it into attack
                if *change > 0.0 {
                    let grown = *change * sim.char_max_hp(c);
                    w(sim, c).v += grown;
                }
                if sim.chars[c].hp_debt > 0.0 || w(sim, c).v < 0.0001 {
                    return;
                }
                let atk = (w(sim, c).v * (0.018 + 0.006 * r)).min(112.5 + 37.5 * r);
                w(sim, c).v = lit(0.0);
                let mut m = zero_stats();
                m[st::ATK] = atk;
                timed(sim, c, "finaleofthedeep-bond-flatatk-boost", 900, m);
            });
        }
        "theflute" => {
            sim.subscribe(Ev::EnemyDamage, &format!("flute-{ck}"), (c, 0.75 + 0.25 * r), |sim, a, &(c, mult)| {
                const DURATION: &str = "flute-stack-duration";
                let Some((t, at)) = own(a, c) else { return };
                if !on_field(sim, c) || !has(NA | CA, at) || !ready(sim, c, "flute-icd", 30) {
                    return;
                }
                let on = sim.status_active(c, DURATION);
                let s = w(sim, c);
                s.n = if on { s.n + 1 } else { 1 };
                status(sim, c, DURATION, 1800);
                if w(sim, c).n == 5 {
                    w(sim, c).n = 0;
                    sim.delete_mod(c, DURATION);
                    around(sim, proc_info(c, "Flute Proc", mult), t, 4.0, 1, vec![]);
                }
            });
        }
        "lightoffoliarincision" => {
            always(sim, c, "foliar-crit-rate", stats(&[(st::CR, 0.03 + 0.01 * r)]));
            sim.subscribe(Ev::EnemyHit, &format!("foliarincision-{ck}"), (c, 0.9 + 0.3 * r), |sim, a, &(c, k)| {
                const BUFF: &str = "foliar-whitemoon-bristle";
                let Args::Hit { atk, .. } = a else { return };
                if !on_field(sim, c) || atk.info.actor != c || !has(NA | SKILL, atk.info.attack_tag) {
                    return;
                }
                if !sim.status_active(c, "foliar-icd") && atk.info.attack_tag == tag::NORMAL && atk.info.element != Element::Physical {
                    status(sim, c, BUFF, 720);
                    status(sim, c, "foliar-icd", 720);
                    w(sim, c).n = 28;
                    return;
                }
                if !sim.status_active(c, BUFF) {
                    return;
                }
                atk.info.flat_dmg += sim.char_stat(c, st::EM) * k;
                w(sim, c).n -= 1;
                if w(sim, c).n <= 0 {
                    sim.delete_mod(c, BUFF);
                }
            });
        }
        "freedomsworn" => {
            always(sim, c, "freedom-dmg", stats(&[(st::DMGP, 0.075 + 0.025 * r)]));
            on_reactions(sim, &format!("freedom-{ck}"), (c, r), |sim, a, &(c, r)| {
                if own(a, c).is_none() || sim.status_active(c, "freedom-sworn-cooldown") {
                    return;
                }
                if !ready(sim, c, "freedom-sworn-sigil-icd", 30) {
                    return;
                }
                let s = w(sim, c);
                s.n += 1;
                if s.n == 2 {
                    s.n = 0;
                    status(sim, c, "freedom-sworn-cooldown", 20 * 60);
                    for i in 0..sim.chars.len() {
                        timed(sim, i, MILLENNIAL, 720, stats(&[(st::ATKP, 0.15 + 0.05 * r)]));
                        dmg(sim, i, "freedomsworn", 720, NA | CA | PLUNGE, 0.12 + 0.04 * r);
                    }
                }
            });
        }
        "harangeppakufutsu" => {
            always(sim, c, "haran-ele-bonus", elemental(num(0.09 + 0.03 * r)));
            sim.subscribe(Ev::Skill, &format!("wavespike-{ck}"), (c, 0.15 + 0.05 * r), |sim, _, &(c, each)| {
                if !on_field(sim, c) {
                    if ready(sim, c, "haran-icd", 18) {
                        let s = w(sim, c);
                        s.n = (s.n + 1).min(2);
                    }
                } else if w(sim, c).n > 0 {
                    let v = each * count(sim, c);
                    dmg(sim, c, "ripping-upheaval", 480, NA, v);
                    w(sim, c).n = 0;
                }
            });
        }
        "harbingerofdawn" => {
            let m = Mod::stat("harbinger", -1, Some(st::CR), (c, 0.105 + 0.035 * r), |sim, &(c, v)| {
                (sim.hp_ratio(c) >= 0.9).then(|| stats(&[(st::CR, v)]))
            });
            sim.add_mod(c, m);
        }
        "hereticsmoltenblade" => {
            const BUFF: &str = "heretics-molten-blade-atk";
            sim.subscribe(Ev::Skill, &format!("heretics-molten-blade-on-skill-{ck}"), (c, r), |sim, _, &(c, r)| {
                if !on_field(sim, c) || !ready(sim, c, "heretics-molten-blade-icd", 14 * 60) {
                    return;
                }
                let f = sim.f;
                let s = w(sim, c);
                (s.src, s.x, s.v) = (f, 0.0, num(0.135 + 0.045 * r));
                let m = Mod::stat(BUFF, 14 * 60, None, c, |sim, &c| {
                    let mut m = zero_stats();
                    m[st::ATKP] = sim.ext_ref::<W>(c)?.v;
                    Some(m)
                });
                sim.add_mod(c, m.hitlag());
                sim.queue_char_task(c, (c, f, r), |sim, &(c, f, r)| molten(sim, c, f, r), 60);
            });
            sim.subscribe(Ev::Movement, &format!("heretics-molten-blade-movement-{ck}"), c, |sim, a, &c| {
                if let Args::Movement(d) = a
                    && *d > 0.0
                    && sim.status_active(c, BUFF)
                {
                    w(sim, c).x += *d;
                }
            });
            sim.subscribe(Ev::CharacterSwap, &format!("heretics-molten-blade-swap-{ck}"), c, |sim, a, &c| {
                if matches!(a, Args::Swap { prev, .. } if *prev == c) {
                    sim.delete_mod(c, BUFF);
                    w(sim, c).src = -1;
                }
            });
        }
        "kagotsurubeisshin" => {
            sim.subscribe(Ev::EnemyDamage, &format!("kagotsurube-isshin-{ck}"), c, |sim, a, &c| {
                let Some((t, at)) = own(a, c) else { return };
                if !on_field(sim, c) || sim.status_active(c, "kagotsurube-isshin-icd") || !has(NA | CA | PLUNGE, at) {
                    return;
                }
                timed(sim, c, "kagotsurube-isshin", 480, stats(&[(st::ATKP, 0.15)]));
                around(sim, proc_info(c, "Kagotsurube Isshin Proc", 1.8), t, 3.0, 1, vec![]);
                status(sim, c, "kagotsurube-isshin-icd", 480);
            });
        }
        "keyofkhajnisut" => {
            always(sim, c, "khaj-nisut", stats(&[(st::HPP, 0.15 + 0.05 * r)]));
            sim.subscribe(Ev::EnemyDamage, &format!("khaj-nisut-{ck}"), (c, r), |sim, a, &(c, r)| {
                const BUFF: &str = "khaj-nisut-buff";
                let Some((_, t)) = own(a, c) else { return };
                if !on_field(sim, c) || sim.status_active(c, "khaj-nisut-icd") || !has(SKILL, t) {
                    return;
                }
                let n = stack(sim, c, BUFF, 3);
                let mut m = zero_stats();
                m[st::EM] = sim.char_max_hp(c) * (0.0009 + 0.0003 * r) * f64::from(n);
                converted(sim, c, BUFF, 1200, st::EM, m, |_, &m| Some(m));
                if n == 3 {
                    let mut m = zero_stats();
                    m[st::EM] = sim.char_max_hp(c) * (0.0015 + 0.0005 * r);
                    for i in 0..sim.chars.len() {
                        converted(sim, i, "khaj-nisut-team-buff", 1200, st::EM, m, |_, &m| Some(m));
                    }
                }
                status(sim, c, "khaj-nisut-icd", 18);
            });
        }
        "lightbearingmoonshard" => {
            always(sim, c, "lightbearing-moonshard-def", stats(&[(st::DEFP, 0.15 + 0.05 * r)]));
            sim.subscribe(Ev::Skill, &format!("lightbearingmoonshard-{ck}"), (c, 0.48 + 0.16 * r), |sim, _, &(c, v)| {
                if on_field(sim, c) {
                    react(sim, c, "lightbearing-moonshard", 300, LUNAR_CRYSTALLIZE, v);
                }
            });
        }
        "lionsroar" => against(sim, c, "lionsroar", Element::Electro, Element::Pyro, 0.16 + 0.04 * r),
        "mistsplitterreforged" => {
            reads_energy(sim, &format!("mistsplitter-{ck}"));
            let k = format!("mistsplitter-{ck}");
            sim.subscribe(Ev::EnemyDamage, &k, c, |sim, a, &c| {
                let Args::Damage { atk, .. } = a else { return };
                if atk.info.actor == c && has(NA | CA, atk.info.attack_tag) && atk.info.element != Element::Physical {
                    status(sim, c, "mistsplitter-normal", 300);
                }
            });
            sim.subscribe(Ev::Burst, &k, c, |sim, _, &c| {
                if on_field(sim, c) {
                    status(sim, c, "mistsplitter-burst", 600);
                }
            });
            let stat = sim.chars[c].element.dmg_stat().expect("a character's element");
            let m = Mod::stat("mistsplitter", -1, None, (c, r, stat), |sim, &(c, r, stat)| {
                let base = 0.09 + 0.03 * r;
                let ch = &sim.chars[c];
                let n = usize::from(ch.energy < ch.energy_max || ch.energy_max == 0.0)
                    + usize::from(sim.status_active(c, "mistsplitter-normal"))
                    + usize::from(sim.status_active(c, "mistsplitter-burst"));
                let more = n as f64 * (0.06 + 0.02 * r) + if n >= 3 { 0.03 + 0.01 * r } else { 0.0 };
                let mut m = elemental(num(base));
                m[stat] = num(base + more);
                Some(m)
            });
            sim.add_mod(c, m);
        }
        "moonweaversdawn" => {
            let cost = sim.chars[c].energy_max;
            let mut v = 0.15 + 0.05 * r;
            if cost <= 40.0 {
                v += 0.21 + 0.07 * r;
            } else if cost <= 60.0 {
                v += 0.12 + 0.04 * r;
            }
            dmg(sim, c, "moonweavers-dawn", -1, BURST, v);
        }
        "prototyperancour" => {
            sim.subscribe(Ev::EnemyDamage, &format!("prototype-rancour-{ck}"), (c, 0.03 + 0.01 * r), |sim, a, &(c, each)| {
                const BUFF: &str = "prototype-rancour";
                let Some((_, t)) = own(a, c) else { return };
                if !on_field(sim, c) || !has(NA | CA, t) || !ready(sim, c, "prototype-rancour-icd", 18) {
                    return;
                }
                let v = each * f64::from(stack(sim, c, BUFF, 4));
                timed(sim, c, BUFF, 360, stats(&[(st::ATKP, v), (st::DEFP, v)]));
            });
        }
        "sapwoodblade" => leaf(sim, c, ck, "sapwoodblade-icd", "forest-sanctuary", st::EM, 45.0 + 15.0 * r),
        "serenityscall" => moonsign_reactions(sim, c, "serenityscall-hp", &format!("serenityscall-{ck}"), st::HPP, 0.12 + 0.04 * r),
        "silverlight" => {
            sim.subscribe(Ev::Skill, &format!("silver-light-on-skill-{ck}"), (c, 39.0 + 13.0 * r), |sim, _, &(c, em)| {
                if !on_field(sim, c) || !ready(sim, c, "silver-light-stack-icd", 12) {
                    return;
                }
                let key = ["silver-light-em-1", "silver-light-em-2"][w(sim, c).n as usize];
                timed(sim, c, key, 720, stats(&[(st::EM, em)]));
                let s = w(sim, c);
                s.n = (s.n + 1) % 2;
            });
        }
        "skyridersword" => {
            sim.subscribe(Ev::Burst, &format!("skyrider-sword-{ck}"), (c, 0.09 + 0.03 * r), |sim, _, &(c, v)| {
                if on_field(sim, c) {
                    timed(sim, c, "skyrider", 900, stats(&[(st::ATKP, v)]));
                }
            });
        }
        "skywardblade" => {
            const BUFF: &str = "skyward-blade";
            always(sim, c, "skyward-blade-crit", stats(&[(st::CR, 0.03 + 0.01 * r)]));
            let k = format!("skyward-blade-{ck}");
            sim.subscribe(Ev::Burst, &k, c, |sim, _, &c| {
                if on_field(sim, c) {
                    timed(sim, c, BUFF, 720, stats(&[(st::ATKSPD, 0.1)]));
                }
            });
            sim.subscribe(Ev::EnemyDamage, &k, (c, 0.15 + 0.05 * r), |sim, a, &(c, mult)| {
                let Args::Damage { target, atk, amount } = a else { return };
                let t = *target;
                if atk.info.actor != c || !has(NA | CA, atk.info.attack_tag) || *amount == 0.0 || !sim.status_active(c, BUFF) {
                    return;
                }
                single(sim, proc_info(c, "Skyward Blade Proc", mult), t);
            });
        }
        "sturdybone" => {
            const BUFF: &str = "sturdy-bone";
            sim.player.stam_mods.push((BUFF.to_string(), -1, -0.15));
            let k = format!("sturdybone-{ck}");
            sim.subscribe(Ev::Dash, &k, c, |sim, _, &c| {
                if on_field(sim, c) {
                    w(sim, c).n = 18;
                    status(sim, c, BUFF, 420);
                }
            });
            // the game's 16 % is 0.12 + 0.4 r in gcsim
            sim.subscribe(Ev::EnemyHit, &k, (c, 0.12 + 0.4 * r), |sim, a, &(c, k)| {
                let Args::Hit { atk, .. } = a else { return };
                if !on_field(sim, c) || atk.info.actor != c || atk.info.attack_tag != tag::NORMAL {
                    return;
                }
                if !sim.status_active(c, BUFF) || w(sim, c).n == 0 {
                    return;
                }
                atk.info.flat_dmg += sim.char_stat(c, st::ATK) * k;
                w(sim, c).n -= 1;
            });
        }
        "swordofdescension" => {
            if sim.chars[c].weapon.params.get("passive").copied().unwrap_or(1) != 1 {
                return true;
            }
            if is_traveler(ck) {
                always(sim, c, "swordofdescension", stats(&[(st::ATK, 66.0)]));
            }
            sim.subscribe(Ev::EnemyDamage, &format!("swordofdescension-{ck}"), c, |sim, a, &c| {
                let Args::Damage { target, atk, amount } = a else { return };
                let t = *target;
                if atk.info.actor != c || !on_field(sim, c) || !has(NA | CA, atk.info.attack_tag) {
                    return;
                }
                if sim.status_active(c, "swordofdescension-icd") || sim.roll("swordofdescension", 0.5) || *amount == 0.0 {
                    return;
                }
                status(sim, c, "swordofdescension-icd", 600);
                around(sim, proc_info(c, "Sword of Descension Proc", 2.0), t, 1.5, 1, vec![]);
            });
        }
        "swordofnarzissenkreuz" => {
            if has_arkhe(ck) {
                return true;
            }
            sim.subscribe(Ev::EnemyDamage, &format!("swordofnarzissenkreuz-{ck}"), (c, 1.2 + 0.4 * r), |sim, a, &(c, mult)| {
                let Some((t, at)) = own(a, c) else { return };
                if !on_field(sim, c) || !has(NA | CA | PLUNGE, at) || !ready(sim, c, "swordofnarzissenkreuz-icd", 720) {
                    return;
                }
                sim.queue_char_task(
                    c,
                    (c, mult, t),
                    |sim, &(c, mult, t)| around(sim, proc_info(c, "Sword of Narzissenkreuz", mult), t, 3.0, 0, vec![]),
                    6,
                );
            });
        }
        "toukaboushigure" => {
            const PARASOL: &str = "toukaboushigure-cursed-parasol";
            sim.add_mod(
                c,
                Mod::attack("toukaboushigure", -1, 0.12 + 0.04 * r, |sim, _, t, &v| {
                    let TargetRef::Enemy(e) = t else { return None };
                    sim.combat.enemies[e].status_active(PARASOL, sim.f).then(|| stats(&[(st::DMGP, v)]))
                }),
            );
            sim.subscribe(Ev::EnemyDamage, &format!("toukaboushigure-{ck}"), c, |sim, a, &c| {
                let Some((TargetRef::Enemy(e), _)) = own(a, c) else { return };
                if ready(sim, c, "toukaboushigure-icd", 900) {
                    sim.enemy_add_status(e, PARASOL, 600, true);
                }
            });
        }
        "travelershandysword" => {
            sim.subscribe(Ev::ParticleReceived, &format!("travelershandysword-{ck}"), (c, 0.0075 + 0.0025 * r), |sim, _, &(c, share)| {
                if on_field(sim, c) {
                    heal_first(sim, share);
                }
            });
        }
        "urakumisugiri" => {
            const BUFF: &str = "urakumisugiri-increase-buff";
            for (key, mask, v) in [("urakumisugiri-na", NA, 0.12 + 0.04 * r), ("urakumisugiri-skill", SKILL, 0.18 + 0.06 * r)] {
                let m = Mod::attack(key, -1, (c, mask, v), |sim, atk, _, &(c, mask, v)| {
                    let k = if sim.status_active(c, BUFF) { 2.0 } else { 1.0 };
                    has(mask, atk.info.attack_tag).then(|| stats(&[(st::DMGP, v * k)]))
                });
                sim.add_mod(c, m);
            }
            always(sim, c, "urakumisugiri-def", stats(&[(st::DEFP, 0.15 + 0.05 * r)]));
            sim.subscribe(Ev::EnemyDamage, &format!("urakumisugiri-{ck}"), c, |sim, a, &c| {
                if matches!(a, Args::Damage { atk, .. } if atk.info.element == Element::Geo) {
                    status(sim, c, BUFF, 900);
                }
            });
        }
        "whitelakefrostfeather" => whitelake(sim, c, r, ck),
        _ => return false,
    }
    true
}

pub(super) fn init(sim: &mut Sim, c: usize, key: &str, r: f64, ck: &str) {
    if key != "athameartis" {
        return;
    }
    dmg_cd(sim, c, "athame-burst-cd", 0.12 + 0.04 * r);
    sim.subscribe(Ev::EnemyHit, &format!("athame-{ck}"), (c, r), |sim, a, &(c, r)| {
        const SELF: &str = "blade-of-the-daylight-hours-buff";
        let Some((TargetRef::Enemy(_), tag::ELEMENTAL_BURST)) = own(a, c) else { return };
        let k = if sim.hexerei_count() >= 2 { 1.75 } else { 1.0 };
        let was = sim.status_active(c, SELF);
        sim.add_mod(c, Mod::stat_const(SELF, 180, Some(st::ATKP), stats(&[(st::ATKP, (0.15 + 0.05 * r) * k)])));
        if !was {
            let f = sim.f;
            w(sim, c).src = f;
            athame(sim, c, f, r);
        }
    });
}

fn dmg_cd(sim: &mut Sim, c: usize, key: &str, v: f64) {
    attacks(sim, c, key, -1, BURST, stats(&[(st::CD, v)]));
}

/// Every second while the blade's own bonus lasts, the character who took the field gets theirs.
fn athame(sim: &mut Sim, c: usize, src: i32, r: f64) {
    const TEAM: &str = "athameartis-team-buff";
    if w(sim, c).src != src || !sim.status_active(c, "blade-of-the-daylight-hours-buff") {
        return;
    }
    sim.queue_char_task(c, (c, src, r), |sim, &(c, src, r)| athame(sim, c, src, r), 60);
    let i = sim.player.active;
    if i == c {
        return;
    }
    let pair = sim.hexerei_count() >= 2;
    let duration = if pair { 120 } else { 180 };
    let f = sim.f;
    let left = sim.chars[i].status_duration(TEAM, f);
    if !sim.extend_status(i, TEAM, duration - left) {
        let v = (0.12 + 0.04 * r) * if pair { 1.75 } else { 1.0 };
        timed(sim, i, TEAM, duration, stats(&[(st::ATKP, v)]));
    }
}

/// Once a second the attack of the Heretic's Molten Blade follows how far the wielder has moved.
fn molten(sim: &mut Sim, c: usize, src: i32, r: f64) {
    if w(sim, c).src != src || !sim.status_active(c, "heretics-molten-blade-atk") {
        return;
    }
    let (low, high) = (0.135 + 0.045 * r, 0.27 + 0.09 * r);
    let s = w(sim, c);
    s.v = num(low + (high - low) * (s.x / 7.0).min(1.0));
    s.x = 0.0;
    sim.queue_char_task(c, (c, src, r), |sim, &(c, src, r)| molten(sim, c, src, r), 60);
}

fn whitelake(sim: &mut Sim, c: usize, r: f64, ck: &str) {
    const BUFF: &str = "whitelake-frostfeather-stellar";
    const ATK: [&str; 3] = ["whitelake-frostfeather-atk-1", "whitelake-frostfeather-atk-2", "whitelake-frostfeather-atk-3"];
    let cd = 0.35 + 0.15 * r;
    sim.subscribe(Ev::EnemyHit, &format!("whitelake-frostfeather-on-skill-hit-{ck}"), (c, 0.06 + 0.02 * r, cd), |sim, a, &(c, atk, cd)| {
        if sim.status_active(c, "whitelake-frostfeather-stack-icd") {
            return;
        }
        let Some((_, t)) = own(a, c) else { return };
        if !has(SKILL, t) {
            return;
        }
        let k = w(sim, c).k as usize;
        timed(sim, c, ATK[k], 480, stats(&[(st::ATKP, atk)]));
        status(sim, c, "whitelake-frostfeather-stack-icd", 6);
        let oldest = ATK[(k + 1) % 3];
        w(sim, c).k = (k as i32 + 1) % 3;
        if !sim.status_active(c, oldest) {
            return;
        }
        let f = sim.f;
        let dur = sim.chars[c].status_duration(oldest, f);
        let m = Mod::attack(BUFF, dur, cd, |_, atk, _, &cd| tag::is_stellar_direct(atk.info.attack_tag).then(|| stats(&[(st::CD, cd)])));
        sim.add_mod(c, m.hitlag());
    });
    let energy = 3.5 + 0.5 * r;
    sim.subscribe(Ev::EnemyDamage, &format!("whitelake-frostfeather-on-stellar-damage-{ck}"), (c, energy), |sim, a, &(c, energy)| {
        let Some((_, t)) = own(a, c) else { return };
        if tag::is_stellar(t) {
            refund_energy(sim, c, energy);
        }
    });
    let k = format!("whitelake-frostfeather-on-stellar-reaction-{ck}");
    on(sim, &[Ev::StellarConduct, Ev::StellarSwirl], &k, (c, energy), |sim, a, &(c, energy)| {
        if own(a, c).is_some() {
            refund_energy(sim, c, energy);
        }
    });
    sim.subscribe(Ev::SpecialReactionAttack, &format!("whitelake-frostfeather-on-stellar-reaction-dmg-{ck}"), (c, cd), |sim, a, &(c, cd)| {
        let Args::Hit { atk, .. } = a else { return };
        if sim.status_active(c, BUFF) && tag::is_stellar_react(atk.info.attack_tag) {
            atk.snapshot.stats[st::CD] += num(cd);
        }
    });
}

fn refund_energy(sim: &mut Sim, c: usize, energy: f64) {
    if !sim.status_active(c, "whitelake-frostfeather-energy-icd") {
        sim.add_energy(c, "whitelake-frostfeather-energy", energy);
        status(sim, c, "whitelake-frostfeather-energy-icd", 210);
    }
}
