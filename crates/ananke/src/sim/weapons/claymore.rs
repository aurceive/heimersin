//! Claymores.

use super::bow::{marks, moonsign_reactions, spend_marks};
use super::catalyst::frost_proc;
use super::*;
use crate::sim::shield::{Shield, ShieldType};
use crate::sim::types::AnimState;

pub(super) const KEYS: [&str; 43] = [
    "akuoumaru", "makhairaaquamarine", "ateaspoonoftranscendence", "athousandblazingsuns", "beaconofthereedsea", "thebell",
    "blackcliffslasher", "bloodtaintedgreatsword", "debateclub", "earthshaker", "fangofthemountainking", "ferrousshadow",
    "flameforgedinsight", "forestregalia", "forgedbythegoldenmelody", "fruitfulhook", "gestofthemightywolf", "lithicblade",
    "masterkey", "katsuragikirinagamasa", "oldmercspal", "songofbrokenpines", "portablepowersaw", "prototypearchaic",
    "rainslasher", "redhornstonethresher", "royalgreatsword", "sacrificialgreatsword", "luxurioussealord", "skyridergreatsword",
    "skywardpride", "snowtombedstarsilver", "talkingstick", "tidalshadow", "ultimateoverlordsmegamagicsword", "theunforged",
    "verdict", "wastergreatsword", "whiteblind", "whiteirongreatsword", "wolfsgravestone",
    "blazinglionfang", "torrentsofspring",
];

/// The six stacks of the Fang of the Mountain King: which addition holds each and when it came.
#[derive(Clone, Default)]
struct Fang {
    ids: [u32; 6],
    frames: [i32; 6],
    last: u32,
}
crate::canon_struct!(Fang { ids, last } time { frames });

pub(super) fn new(sim: &mut Sim, c: usize, key: &str, r: f64, ck: &str) -> bool {
    match key {
        // no passive; a kill never happens
        "oldmercspal" | "talkingstick" | "wastergreatsword" | "blackcliffslasher" | "whiteirongreatsword" => {}
        // all in `init`
        "akuoumaru" | "makhairaaquamarine" => {}
        "royalgreatsword" => royal(sim, c, r),
        "lithicblade" => {}
        "theunforged" => golden_majesty(sim, c, r),
        "ateaspoonoftranscendence" => {
            always(sim, c, "a-teaspoon-of-transcendence-atk", stats(&[(st::ATKP, 0.21 + 0.07 * r)]));
            sim.subscribe(Ev::EnemyHit, &format!("a-teaspoon-of-transcendence-on-charge-hit-{ck}"), (c, 0.12 + 0.04 * r), |sim, a, &(c, v)| {
                const BUFF: &str = "a-teaspoon-of-transcendence-stellar";
                let Some((_, tag::EXTRA)) = own(a, c) else { return };
                if !ready(sim, c, "a-teaspoon-of-transcendence-stack-icd", 12) {
                    return;
                }
                stack(sim, c, BUFF, 3);
                let m = Mod::react(BUFF, 300, (c, v), |sim, ai, &(c, v)| {
                    num(if has(STELLAR, ai.attack_tag) { v * count(sim, c) } else { 0.0 })
                });
                sim.add_mod(c, m.hitlag());
            });
        }
        "athousandblazingsuns" => {
            const BUFF: &str = "athousandblazingsuns-buff";
            on(sim, &[Ev::Skill, Ev::Burst], &format!("{ck}-athousandblazingsuns-cast"), (c, r), |sim, _, &(c, r)| {
                if !on_field(sim, c) || !ready(sim, c, "athousandblazingsuns-buff-icd", 600) {
                    return;
                }
                w(sim, c).n = 0;
                let m = Mod::stat(BUFF, 360, None, (c, r), |sim, &(c, r)| {
                    let k = if sim.blessed(c) { 1.75 } else { 1.0 };
                    Some(stats(&[(st::ATKP, (0.21 + 0.07 * r) * k), (st::CD, (0.15 + 0.05 * r) * k)]))
                });
                sim.add_mod(c, m.hitlag());
            });
            sim.subscribe(Ev::EnemyDamage, &format!("{ck}-athousandblazingsuns-damage"), c, |sim, a, &c| {
                let Args::Damage { atk, .. } = a else { return };
                if !on_field(sim, c) || atk.info.actor != c || !has(NA | CA, atk.info.attack_tag) {
                    return;
                }
                if matches!(atk.info.element, Element::Physical | Element::None) || w(sim, c).n >= 3 {
                    return;
                }
                if sim.status_active(c, BUFF) && ready(sim, c, "athousandblazingsuns-extend-icd", 60) {
                    w(sim, c).n += 1;
                    sim.extend_status(c, BUFF, 120);
                }
            });
            sim.subscribe(Ev::CharacterSwap, &format!("thousand-blazing-suns-{ck}-swap"), c, |sim, a, &c| {
                let Args::Swap { prev, next } = a else { return };
                let (prev, next) = (*prev, *next);
                if prev == c && sim.status_active(c, BUFF) {
                    let f = sim.f;
                    w(sim, c).src = f;
                    suns_off_field(sim, c, f);
                } else if next == c {
                    w(sim, c).src = -1;
                }
            });
        }
        "beaconofthereedsea" => {
            let m = Mod::stat("beacon-of-the-reed-sea-hp", -1, Some(st::HPP), (c, 0.24 + 0.08 * r), |sim, &(c, v)| {
                (!sim.char_is_shielded(c)).then(|| stats(&[(st::HPP, v)]))
            });
            sim.add_mod(c, m);
            let m = stats(&[(st::ATKP, 0.15 + 0.05 * r)]);
            sim.subscribe(Ev::EnemyDamage, &format!("beacon-of-the-reed-sea-enemy-{ck}"), (c, m), |sim, a, &(c, m)| {
                let Some((_, t)) = own(a, c) else { return };
                if has(SKILL, t) {
                    timed(sim, c, "beacon-of-the-reed-sea-skill", 480, m);
                }
            });
            sim.subscribe(Ev::PlayerHpDrain, &format!("beacon-of-the-reed-sea-player-{ck}"), (c, m), |sim, a, &(c, m)| {
                let Args::Drain { char, share, external } = a else { return };
                if *char == c && **share > 0.0 && *external {
                    timed(sim, c, "beacon-of-the-reed-sea-damaged", 480, m);
                }
            });
        }
        "thebell" => {
            sim.subscribe(Ev::PlayerHpDrain, &format!("bell-{ck}"), (c, 0.17 + 0.03 * r), |sim, a, &(c, hp)| {
                let Args::Drain { share, external, .. } = a else { return };
                if !*external || **share <= 0.0 || !ready(sim, c, "bell-icd", 2700) {
                    return;
                }
                let shield = Shield {
                    owner: c,
                    target: c as i32,
                    typ: ShieldType::Bell,
                    name: "Bell",
                    src: sim.f,
                    ele: Element::None,
                    hp: sim.char_max_hp(c) * hp,
                    em_bonus: lit(0.0),
                    expires: sim.f + 600,
                };
                sim.add_shield(shield);
            });
            let m = Mod::stat("bell", -1, None, (c, 0.09 + 0.03 * r), |sim, &(c, v)| {
                sim.char_is_shielded(c).then(|| stats(&[(st::DMGP, v)]))
            });
            sim.add_mod(c, m);
        }
        "bloodtaintedgreatsword" => against(sim, c, "bloodtaintedgreatsword", Element::Pyro, Element::Electro, 0.09 + 0.03 * r),
        "debateclub" => {
            const EFFECT: &str = "debate-club-effect";
            sim.subscribe(Ev::Skill, &format!("debate-club-activation-{ck}"), c, |sim, _, &c| {
                if on_field(sim, c) {
                    sim.delete_mod(c, "debate-club-icd");
                    status(sim, c, EFFECT, 900);
                }
            });
            sim.subscribe(Ev::EnemyDamage, &format!("debate-club-proc-{ck}"), (c, 0.45 + 0.15 * r), |sim, a, &(c, mult)| {
                let Some((t, at)) = own(a, c) else { return };
                if on_field(sim, c) && sim.status_active(c, EFFECT) && has(NA | CA, at) && ready(sim, c, "debate-club-icd", 180) {
                    around(sim, proc_info(c, "Debate Club Proc", mult), t, 3.0, 1, vec![]);
                }
            });
        }
        "earthshaker" => {
            let v = 0.12 + 0.04 * r;
            let events = [
                (Ev::Overload, false),
                (Ev::Vaporize, false),
                (Ev::Melt, false),
                (Ev::SwirlPyro, false),
                (Ev::CrystallizePyro, false),
                (Ev::Burning, false),
                (Ev::Burgeon, true),
            ];
            for (e, cores) in events {
                sim.subscribe(e, &format!("earth-shaker-{ck}"), (c, v, cores), |sim, a, &(c, v, cores)| {
                    if cores || enemy_hit(a) {
                        dmg(sim, c, "earth-shaker", 480, SKILL, v);
                    }
                });
            }
        }
        "fangofthemountainking" => {
            let v = 0.1 + 0.025 * (r - 1.0);
            on(sim, &[Ev::Burning, Ev::Burgeon], &format!("fangofthemountainking-react-{ck}"), (c, v), |sim, a, &(c, v)| {
                // burning counts on enemies only; burgeon on dendro cores too
                if matches!(a, Args::Hit { target: TargetRef::Player, .. }) || !ready(sim, c, "fotmk-react-icd", 120) {
                    return;
                }
                fang(sim, c, v, 3);
            });
            sim.subscribe(Ev::EnemyDamage, &format!("fangofthemountainking-ondmg-{ck}"), (c, v), |sim, a, &(c, v)| {
                let Some((TargetRef::Enemy(_), t)) = own(a, c) else { return };
                if on_field(sim, c) && has(SKILL, t) && !sim.status_active(c, "fotmk-skill-icd") {
                    sim.add_status(c, "fotmk-skill-icd", 30, false);
                    fang(sim, c, v, 1);
                }
            });
        }
        "ferrousshadow" => {
            let m = Mod::attack("ferrousshadow", -1, (c, 0.25 + 0.05 * r, 0.65 + 0.05 * r), |sim, atk, _, &(c, v, hp)| {
                (atk.info.attack_tag == tag::EXTRA && sim.hp_ratio(c) <= hp).then(|| stats(&[(st::DMGP, v)]))
            });
            sim.add_mod(c, m);
        }
        "flameforgedinsight" => {
            let events = [
                Ev::ElectroCharged,
                Ev::LunarCharged,
                Ev::Bloom,
                Ev::LunarBloom,
                Ev::CrystallizeHydro,
                Ev::CrystallizePyro,
                Ev::CrystallizeElectro,
                Ev::CrystallizeCryo,
                Ev::LunarCrystallize,
            ];
            on(sim, &events, &format!("flameforgedinsight-{ck}"), (c, 9.0 + 3.0 * r, 45.0 + 15.0 * r), |sim, a, &(c, energy, em)| {
                if enemy_hit(a) && own(a, c).is_some() && ready(sim, c, "flame-forged-insight-icd", 900) {
                    sim.add_energy(c, "flameforgedinsight", energy);
                    timed(sim, c, "flame-forged-insight-buff", 900, stats(&[(st::EM, em)]));
                }
            });
        }
        "forestregalia" => leaf(sim, c, ck, "forestregalia-icd", "forest-sanctuary", st::EM, 45.0 + 15.0 * r),
        "forgedbythegoldenmelody" => {
            let kind = sim.chars[c].weapon.params.get("buff_type").copied().unwrap_or(0) % 3;
            w(sim, c).n = kind as i32;
            golden_melody(sim, c, r, false, 600);
            sim.queue_char_task(c, (c, r), |sim, &(c, r)| golden_melody_turns(sim, c, r), 600);
            let k = format!("forged-by-the-golden-melody-{ck}");
            on(sim, &[Ev::StellarConduct, Ev::StellarSwirl], &k, (c, r), |sim, a, &(c, r)| {
                if own(a, c).is_some() && ready(sim, c, "golden-melody-contrapuntal-icd", 720) {
                    golden_melody(sim, c, r, true, 720);
                }
            });
        }
        "fruitfulhook" => {
            attacks(sim, c, "fruitful-hook-cr", -1, PLUNGE, stats(&[(st::CR, 0.12 + 0.04 * r)]));
            sim.subscribe(Ev::EnemyDamage, &format!("fruitful-hook-{ck}"), (c, 0.12 + 0.04 * r), |sim, a, &(c, v)| {
                if let Some((_, tag::PLUNGE)) = own(a, c) {
                    dmg(sim, c, "fruitful-hook-dmg%", 600, NA | CA | PLUNGE, v);
                }
            });
        }
        "gestofthemightywolf" => {
            let m = Mod::stat("gest-of-the-mighty-wolf-atkspd", -1, Some(st::ATKSPD), (), |sim, _| {
                (sim.current_state() == AnimState::NormalAttack).then(|| stats(&[(st::ATKSPD, 0.1)]))
            });
            sim.add_mod(c, m);
            sim.subscribe(Ev::EnemyDamage, &format!("gest-of-the-mighty-wolf-on-normal-attack-{ck}"), (c, r), |sim, a, &(c, r)| {
                if matches!(own(a, c), Some((_, tag::NORMAL))) && on_field(sim, c) {
                    wolf_gest(sim, c, r, 1);
                }
            });
            sim.subscribe(Ev::StateChange, &format!("gest-of-the-mighty-wolf-on-charge-{ck}"), (c, r), |sim, a, &(c, r)| {
                let Args::StateChange { next: AnimState::ChargeAttack, segmented: false, .. } = a else { return };
                if on_field(sim, c) {
                    wolf_gest(sim, c, r, 2);
                }
            });
            sim.subscribe(Ev::Skill, &format!("gest-of-the-mighty-wolf-on-skill-{ck}"), (c, r), |sim, _, &(c, r)| {
                if on_field(sim, c) {
                    wolf_gest(sim, c, r, 2);
                }
            });
        }
        "masterkey" => moonsign_reactions(sim, c, "masterkey-em", &format!("masterkey-{ck}"), st::EM, 45.0 + 15.0 * r),
        "katsuragikirinagamasa" => nagamasa(sim, c, r, "nagamasa", &format!("nagamasa-{ck}"), "nagamasa-icd", "nagamasa-skill-dmg-buff"),
        "songofbrokenpines" => {
            always(sim, c, "pines-atk", stats(&[(st::ATKP, 0.12 + 0.04 * r)]));
            sim.subscribe(Ev::EnemyDamage, &format!("pines-{ck}"), (c, r), |sim, a, &(c, r)| {
                let Some((_, t)) = own(a, c) else { return };
                if !on_field(sim, c) || !has(NA | CA, t) || sim.status_active(c, "songofbrokenpines-cooldown") {
                    return;
                }
                if !ready(sim, c, "songofbrokenpines-icd", 18) {
                    return;
                }
                let s = w(sim, c);
                s.n += 1;
                if s.n == 4 {
                    s.n = 0;
                    status(sim, c, "songofbrokenpines-cooldown", 20 * 60);
                    for i in 0..sim.chars.len() {
                        let m = Mod::stat("pines-proc", 720, Some(st::ATKSPD), 0.09 + 0.03 * r, |sim, &v| {
                            (sim.current_state() == AnimState::NormalAttack).then(|| stats(&[(st::ATKSPD, v)]))
                        });
                        sim.add_mod(i, m.hitlag());
                        timed(sim, i, MILLENNIAL, 720, stats(&[(st::ATKP, 0.15 + 0.05 * r)]));
                    }
                }
            });
        }
        "portablepowersaw" => {
            const NAME: &str = "portable-power-saw";
            marks(sim, c, &format!("portable-power-saw-heal-{ck}"), NAME);
            let k = format!("portable-power-saw-roused-{ck}");
            on(sim, &[Ev::Burst, Ev::Skill], &k, (c, 30.0 + 10.0 * r, 1.5 + 0.5 * r), |sim, _, &(c, em, refund)| {
                let Some(n) = spend_marks(sim, c, NAME) else { return };
                timed(sim, c, "portable-power-saw-em", 600, stats(&[(st::EM, em * n)]));
                sim.queue_char_task(c, (c, refund * n), |sim, &(c, e)| sim.add_energy(c, "portable-power-saw-energy", e), 120);
            });
        }
        "prototypearchaic" => {
            sim.subscribe(Ev::EnemyDamage, &format!("prototype-archaic-{ck}"), (c, 1.8 + 0.6 * r), |sim, a, &(c, mult)| {
                let Some((t, at)) = own(a, c) else { return };
                if !on_field(sim, c) || sim.status_active(c, "prototype-archaic-icd") || !has(NA | CA, at) {
                    return;
                }
                if sim.roll("prototype-archaic", 0.5) {
                    status(sim, c, "prototype-archaic-icd", 900);
                    around(sim, proc_info(c, "Prototype Archaic Proc", mult), t, 3.0, 1, vec![]);
                }
            });
        }
        "rainslasher" => against(sim, c, "rainslasher", Element::Hydro, Element::Electro, 0.16 + 0.04 * r),
        "redhornstonethresher" => {
            always(sim, c, "redhorn-stonethrasher-def-boost", stats(&[(st::DEFP, 0.21 + 0.07 * r)]));
            sim.subscribe(Ev::EnemyHit, &format!("redhorn-{ck}"), (c, 0.3 + 0.1 * r), |sim, a, &(c, k)| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.actor == c && has(NA | CA, atk.info.attack_tag) {
                    atk.info.flat_dmg += sim.char_total_def(c, false) * k;
                }
            });
        }
        "luxurioussealord" => {
            dmg(sim, c, "luxurious-sea-lord", -1, BURST, 0.09 + 0.03 * r);
            sim.subscribe(Ev::EnemyDamage, &format!("sealord-{ck}"), (c, 0.75 + 0.25 * r), |sim, a, &(c, mult)| {
                let Some((t, tag::ELEMENTAL_BURST)) = own(a, c) else { return };
                if on_field(sim, c) && ready(sim, c, "sealord-icd", 900) {
                    around(sim, proc_info(c, "Luxurious Sea-Lord Proc", mult), t, 3.0, 1, vec![]);
                }
            });
        }
        "skyridergreatsword" => {
            sim.subscribe(Ev::EnemyDamage, &format!("skyrider-greatsword-{ck}"), (c, 0.05 + 0.01 * r), |sim, a, &(c, each)| {
                const BUFF: &str = "skyrider";
                let Some((_, t)) = own(a, c) else { return };
                if !on_field(sim, c) || !has(NA | CA, t) || !ready(sim, c, "skyrider-icd", 30) {
                    return;
                }
                let n = f64::from(stack(sim, c, BUFF, 4));
                timed(sim, c, BUFF, 360, stats(&[(st::ATKP, n * each)]));
            });
        }
        "skywardpride" => {
            const ACTIVE: &str = "skyward-pride-active";
            always(sim, c, "skyward pride", stats(&[(st::DMGP, 0.06 + 0.02 * r)]));
            let k = format!("skyward-pride-{ck}");
            sim.subscribe(Ev::Burst, &k, c, |sim, _, &c| {
                if on_field(sim, c) {
                    status(sim, c, ACTIVE, 1200);
                    w(sim, c).n = 0;
                }
            });
            sim.subscribe(Ev::EnemyDamage, &k, (c, 0.6 + 0.2 * r), |sim, a, &(c, mult)| {
                let Some((t, at)) = own(a, c) else { return };
                if !has(NA | CA, at) || !sim.status_active(c, ACTIVE) || w(sim, c).n >= 8 {
                    return;
                }
                w(sim, c).n += 1;
                let ap = sim.combat.box_on_target(Pos::Target(t), None, 0.1, 0.1);
                sim.queue_attack(proc_info(c, "Skyward Pride Proc", mult), ap, 0, 1, vec![]);
            });
        }
        "snowtombedstarsilver" => frost_proc(sim, c, "Starsilver Proc", &format!("starsilver-{ck}"), r, (0.65 + 0.15 * r, 1.6 + 0.4 * r)),
        "tidalshadow" => super::bow::when_healed(sim, c, &format!("tidalshadow-{ck}"), "tidal-shadow-atk-boost", st::ATKP, 0.18 + 0.06 * r),
        "ultimateoverlordsmegamagicsword" => {
            let n = sim.chars[c].weapon.params.get("melusines").copied().map_or(6, |n| n.min(6));
            let more = (n as f64 / 6.0).max(0.0);
            always(sim, c, "ultimateoverlordsmegamagicsword", stats(&[(st::ATKP, (0.09 + 0.03 * r) * (1.0 + more))]));
        }
        "verdict" => {
            const BUFF: &str = "verdict-skill-dmg";
            always(sim, c, "verdict-atk", stats(&[(st::ATKP, 0.15 + 0.05 * r)]));
            let k = format!("verdict-seal-{ck}");
            sim.subscribe(Ev::Shielded, &k, c, |sim, a, &c| {
                if matches!(a, Args::Shield(s) if s.typ == ShieldType::Crystallize) {
                    seal(sim, c);
                }
            });
            sim.subscribe(Ev::LunarCrystallize, &k, c, |sim, _, &c| {
                if ready(sim, c, "verdict-lcr-icd", 60) {
                    seal(sim, c);
                }
            });
            sim.subscribe(Ev::EnemyHit, &format!("verdict-onhit-{ck}"), (c, 0.135 + 0.045 * r), |sim, a, &(c, each)| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.actor != c || !has(SKILL, atk.info.attack_tag) || !sim.status_active(c, BUFF) {
                    return;
                }
                if ready(sim, c, "verdict-dmg-window", 12) {
                    let spend = |sim: &mut Sim, &c: &usize| {
                        sim.delete_mod(c, BUFF);
                        w(sim, c).n = 0;
                    };
                    sim.queue_char_task(c, c, spend, 12);
                }
                atk.snapshot.stats[st::DMGP] += num(each * count(sim, c));
            });
        }
        "whiteblind" => {
            sim.subscribe(Ev::EnemyDamage, &format!("whiteblind-{ck}"), (c, 0.045 + 0.015 * r), |sim, a, &(c, each)| {
                const BUFF: &str = "whiteblind";
                let Some((_, t)) = own(a, c) else { return };
                if !on_field(sim, c) || !has(NA | CA, t) || !ready(sim, c, "whiteblind-icd", 30) {
                    return;
                }
                let v = each * f64::from(stack(sim, c, BUFF, 4));
                timed(sim, c, BUFF, 360, stats(&[(st::ATKP, v), (st::DEFP, v)]));
            });
        }
        // the proc needs an enemy that is losing health
        "blazinglionfang" => {
            const ATK: &str = "blazing-lionfang-atk";
            // `on`: the bonus is there; `n` counts the swaps, `src` is the frame she left the field
            sim.add_mod(c, Mod::stat(ATK, -1, Some(st::ATKP), (c, 0.15 + 0.05 * r), |sim, &(c, v)| {
                sim.ext_ref::<W>(c).is_some_and(|s| s.on).then(|| stats(&[(st::ATKP, v)]))
            }));
            sim.subscribe(Ev::CharacterSwap, &format!("blazing-lionfang-swap-{ck}"), (c, 2.1 + 0.7 * r), |sim, a, &(c, mult)| {
                let Args::Swap { prev, next } = a else { return };
                let (prev, next, f) = (*prev, *next, sim.f);
                if prev == c && next != c {
                    lionfang_off_field(sim, c);
                    return;
                }
                if next != c || prev == c {
                    return;
                }
                let s = w(sim, c);
                s.on |= f - s.src >= 300;
                s.n += 1;
                let (n, buffed) = (s.n, s.on);
                let end = |sim: &mut Sim, &(c, n): &(usize, i32)| {
                    if w(sim, c).n == n && on_field(sim, c) {
                        w(sim, c).on = false;
                    }
                };
                sim.add_task((c, n), end, 600);
                if buffed && ready(sim, c, "blazing-lionfang-icd", 840) {
                    let mut ai = proc_info(c, "Blazing Lionfang", mult);
                    ai.durability = 0.0;
                    let ap = sim.combat.circle_on_target(Pos::Target(TargetRef::Player), None, 3.0);
                    sim.queue_attack(ai, ap, 0, 1, vec![]);
                }
            });
        }
        "torrentsofspring" => {
            sim.add_mod(c, Mod::stat("torrents-of-spring-atk", -1, Some(st::ATKP), (c, 0.12 + 0.04 * r), |sim, &(c, v)| {
                let k = if spring_enhanced(sim, c) { 2.0 } else { 1.0 };
                Some(stats(&[(st::ATKP, v * k)]))
            }));
            sim.subscribe(Ev::EnemyHit, &format!("torrents-of-spring-hit-{ck}"), c, |sim, a, &c| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.actor != c {
                    return;
                }
                if atk.info.element == Element::Electro {
                    let enhanced = spring_enhanced(sim, c);
                    status(sim, c, SPRING_MEASURE, 900);
                    if enhanced {
                        status(sim, c, SPRING_BOOST, 900);
                    }
                }
                if atk.info.attack_tag == tag::DIRECT_STELLAR_CONDUCT {
                    spring_boost(sim, c);
                }
            });
            sim.subscribe(Ev::StellarConduct, &format!("torrents-of-spring-reaction-{ck}"), c, |sim, a, &c| {
                if own(a, c).is_some() {
                    spring_boost(sim, c);
                }
            });
        }
        "wolfsgravestone" => {
            always(sim, c, "wolf-flat", stats(&[(st::ATKP, 0.15 + 0.05 * r)]));
            sim.subscribe(Ev::EnemyDamage, &format!("wolf-on-hit-{ck}"), (c, 0.3 + 0.1 * r), |sim, a, &(c, v)| {
                let Some((TargetRef::Enemy(e), _)) = own(a, c) else { return };
                if sim.status_active(c, "wolf-icd") || !sim.enemy_hp_below(e, 0.3) {
                    return;
                }
                status(sim, c, "wolf-icd", 30 * 60);
                for i in 0..sim.chars.len() {
                    timed(sim, i, "wolf-proc", 12 * 60, stats(&[(st::ATKP, v)]));
                }
            });
        }
        _ => return false,
    }
    true
}

pub(super) fn init(sim: &mut Sim, c: usize, key: &str, r: f64, ck: &str) {
    match key {
        "blazinglionfang" if !on_field(sim, c) => lionfang_off_field(sim, c),
        // of several wielders in a party the strongest counts, so the first one gives the bonus for all
        "torrentsofspring" if !(0..c).any(|i| sim.chars[i].weapon.key == key) => {
            for i in 0..sim.chars.len() {
                let m = Mod::react("torrents-of-spring-team", -1, i, |sim, ai, &i| {
                    if !on_field(sim, i) || ai.attack_tag != tag::DIRECT_STELLAR_CONDUCT {
                        return num(0.0);
                    }
                    let of = |o: usize| {
                        let weapon = &sim.chars[o].weapon;
                        if weapon.key != "torrentsofspring" || !sim.status_active(o, SPRING_MEASURE) {
                            return 0.0;
                        }
                        (0.15 + 0.05 * weapon.refine as f64) * if spring_enhanced(sim, o) { 2.0 } else { 1.0 }
                    };
                    num((0..sim.chars.len()).map(of).fold(0.0, f64::max))
                });
                sim.add_mod(i, m);
            }
        }
        "akuoumaru" => wavebreaker(sim, c, r),
        "lithicblade" => lithic(sim, c, r),
        "makhairaaquamarine" => aquamarine(sim, c, 0.18 + 0.06 * r, crate::sim::event::name(&format!("aquamarine-{ck}"))),
        _ => {}
    }
}

const SPRING_MEASURE: &str = "torrents-of-spring-measure";
const SPRING_BOOST: &str = "torrents-of-spring-enhanced";

fn spring_enhanced(sim: &Sim, c: usize) -> bool {
    sim.status_active(c, SPRING_MEASURE) && sim.status_active(c, SPRING_BOOST)
}

/// The boost lasts as long as the measure that it strengthens.
fn spring_boost(sim: &mut Sim, c: usize) {
    let left = sim.mod_duration(c, SPRING_MEASURE);
    if left > 0 {
        status(sim, c, SPRING_BOOST, left);
    }
}

/// Five seconds off the field bring the bonus of the Blazing Lion Fang.
fn lionfang_off_field(sim: &mut Sim, c: usize) {
    let f = sim.f;
    let s = w(sim, c);
    (s.src, s.n) = (f, s.n + 1);
    let n = s.n;
    let on = |sim: &mut Sim, &(c, n): &(usize, i32)| {
        if w(sim, c).n == n && !on_field(sim, c) {
            w(sim, c).on = true;
        }
    };
    sim.add_task((c, n), on, 300);
}

fn suns_off_field(sim: &mut Sim, c: usize, src: i32) {
    if w(sim, c).src != src {
        return;
    }
    if sim.blessed(c) && !sim.extend_status(c, "athousandblazingsuns-buff", 18) {
        return;
    }
    sim.add_task((c, src), |sim, &(c, src)| suns_off_field(sim, c, src), 18);
}

/// The attack that the Aquamarine gives comes from the wielder's mastery, counted every ten seconds.
fn aquamarine(sim: &mut Sim, c: usize, k: f64, team: &'static str) {
    let own = sim.non_extra_stat(c, st::EM) * k;
    for i in 0..sim.chars.len() {
        let mut m = zero_stats();
        m[st::ATK] = if i == c { own } else { own * 0.3 };
        let key = if i == c { "aquamarine" } else { team };
        sim.add_mod(i, Mod::new(key, 720, Kind::Stat { stat: Some(st::ATK), extra: true, amount: stat_fn(m, |_, &m| Some(m)) }).hitlag());
    }
    sim.queue_char_task(c, (c, k, team), |sim, &(c, k, team)| aquamarine(sim, c, k, team), 600);
}

/// `n` stacks of the Canopy's Favor, each lasting six seconds on its own.
fn fang(sim: &mut Sim, c: usize, v: f64, n: usize) {
    for _ in 0..n {
        let f = sim.f;
        let s = sim.ext::<Fang>(c);
        let mut slot = 0;
        for i in 0..6 {
            if s.ids[i] == 0 {
                slot = i;
                break;
            }
            if s.frames[i] < s.frames[slot] {
                slot = i;
            }
        }
        s.last += 1;
        let id = s.last;
        (s.ids[slot], s.frames[slot]) = (id, f);
        let gone = |sim: &mut Sim, &(c, slot, id): &(usize, usize, u32)| {
            let s = sim.ext::<Fang>(c);
            if s.ids[slot] == id {
                s.ids[slot] = 0;
            }
        };
        sim.queue_char_task(c, (c, slot, id), gone, 360);
    }
    let m = Mod::attack("canopy-favor", 360, (c, v), |sim, atk, _, &(c, v)| {
        if !has(SKILL | BURST, atk.info.attack_tag) {
            return None;
        }
        let n = sim.ext_ref::<Fang>(c).map_or(0, |s| s.ids.iter().filter(|&&i| i != 0).count());
        Some(stats(&[(st::DMGP, v * n as f64)]))
    });
    sim.add_mod(c, m.hitlag());
}

/// The leaf of the Sanctuary that drops after a dendro reaction and is picked up by whoever is on the field.
pub(super) fn leaf(sim: &mut Sim, c: usize, ck: &str, icd: &'static str, buff: &'static str, stat: usize, v: f64) {
    let delay = sim.chars[c].weapon.params.get("pickup_delay").copied().unwrap_or(0) as i32;
    let events = [
        (Ev::Burning, false),
        (Ev::Quicken, false),
        (Ev::Aggravate, false),
        (Ev::Spread, false),
        (Ev::Bloom, false),
        (Ev::LunarBloom, false),
        (Ev::Hyperbloom, true),
        (Ev::Burgeon, true),
    ];
    for (e, cores) in events {
        sim.subscribe(e, &format!("{buff}-{ck}"), (c, delay, (icd, buff, stat, v), cores), |sim, a, &(c, delay, (icd, buff, stat, v), cores)| {
            if (!cores && !enemy_hit(a)) || own(a, c).is_none() || !ready(sim, c, icd, 1200) || delay <= 0 {
                return;
            }
            let pick = |sim: &mut Sim, &(buff, stat, v): &(&'static str, usize, f64)| {
                let i = sim.player.active;
                timed(sim, i, buff, 720, stats(&[(stat, v)]));
            };
            sim.add_task((buff, stat, v), pick, delay);
        });
    }
}

fn golden_melody(sim: &mut Sim, c: usize, r: f64, contrapuntal: bool, dur: i32) {
    let names = if contrapuntal {
        ["golden-melody-contrapuntal-atk", "golden-melody-contrapuntal-em", "golden-melody-contrapuntal-stellar"]
    } else {
        ["golden-melody-atk", "golden-melody-em", "golden-melody-stellar"]
    };
    match w(sim, c).n {
        0 => timed(sim, c, names[0], dur, stats(&[(st::ATKP, 0.135 + 0.045 * r)])),
        1 => timed(sim, c, names[1], dur, stats(&[(st::EM, 90.0 + 30.0 * r)])),
        _ => react(sim, c, names[2], dur, STELLAR, 0.21 + 0.07 * r),
    }
}

fn golden_melody_turns(sim: &mut Sim, c: usize, r: f64) {
    let s = w(sim, c);
    s.n = (s.n + 1) % 3;
    golden_melody(sim, c, r, false, 600);
    sim.queue_char_task(c, (c, r), |sim, &(c, r)| golden_melody_turns(sim, c, r), 600);
}

fn wolf_gest(sim: &mut Sim, c: usize, r: f64, add: i32) {
    const BUFF: &str = "gest-of-the-mighty-wolf-stacks";
    let on = sim.status_active(c, BUFF);
    let s = w(sim, c);
    s.n = (if on { s.n } else { 0 } + add).min(4);
    let m = Mod::stat(BUFF, 240, None, (c, 0.055 + 0.02 * r), |sim, &(c, each)| {
        let v = each * count(sim, c);
        Some(stats(&[(st::DMGP, v), (st::CD, if sim.hexerei_count() >= 2 { v } else { 0.0 })]))
    });
    sim.add_mod(c, m);
}

/// The Nagamasa and the Kitain spear: the skill hits harder and gives energy back over time.
pub(super) fn nagamasa(sim: &mut Sim, c: usize, r: f64, source: &'static str, key: &str, icd: &'static str, buff: &str) {
    dmg(sim, c, buff, -1, SKILL, 0.045 + 0.015 * r);
    sim.subscribe(Ev::EnemyDamage, key, (c, 2.5 + 0.5 * r, source, icd), |sim, a, &(c, regen, source, icd)| {
        let Some((_, t)) = own(a, c) else { return };
        if !has(SKILL, t) || !ready(sim, c, icd, 600) {
            return;
        }
        sim.add_energy(c, source, -3.0);
        for i in [120, 240, 360] {
            sim.queue_char_task(c, (c, regen, source), |sim, &(c, e, source)| sim.add_energy(c, source, e), i);
        }
    });
}

/// Another mark of the Verdict, up to two.
fn seal(sim: &mut Sim, c: usize) {
    stack(sim, c, "verdict-skill-dmg", 2);
    status(sim, c, "verdict-skill-dmg", 900);
}
