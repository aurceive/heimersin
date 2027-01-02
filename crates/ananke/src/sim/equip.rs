//! Оружие и сеты артефактов.

use crate::num::{Num, num};
use std::collections::BTreeMap;

use super::types::WeaponClass;
use super::event::{Args, Ev, REACTION_EVENTS};
use super::mods::{Kind, Mod, stat_fn};
use super::shield::ShieldType;
use super::react::{POLESTAR_FIELD_KEY, STELLAR_CONDUCT_SHRED_KEY, SUPERCONDUCT_SHRED_KEY};
use super::combat::{AttackInfo, Pos};
use super::kits::{add_stack, hit, stacks};
use super::data::{At, Data};
use super::types::{Action, Element, Stats, TargetKind, TargetRef, st, tag, zero_stats};
use super::{Sim, SimResult, weapons};

/// Всё оружие, которое умеет ананке.
pub const WEAPONS: [&str; 255] = [
    "jadevista", "favoniuswarbow", "echoesoftheheart", "wintersheavyheart", "oathsworneye", "thrillingtalesofdragonslayers", "sacrificialjade",
    "wanderingevenstar", "favoniuscodex", "sacrificialfragments", "dawningfrost", "thewidsith", "deathmatch", "favoniuslance", "prospectorsshovel",
    "bladeofatonement", "serpentspine", "favoniusgreatsword", "mailedflower", "exaiphanesblade", "wolffang", "favoniussword", "sacrificialsword",
    "newbough", "primordialjadecutter", "primordialjadewingedspear", "fracturedhalo", "nocturnescurtaincall", "dullblade", "apprenticesnotes",
    "thecatch", "thestringless", "xiphosmoonlight", "engulfinglightning", "staffofhoma", "dragonsbane", "whitetassel",
    "splendoroftranquilwaters", "festeringdesire", "fleuvecendreferryman", "magicguide", "mappamare", "fruitoffulfillment", "ironsting", "cinnabarspindle",
    "blackmarrowlantern", "footprintoftherainbow", "songofthevigil", "balladofthefjords", "covenantoffrostandsnow",
    "fluteofezpitzal", "sequenceofsolitude", "missivewindspear", "crimsonmoonssemblance", "starcallerswatch", "peakpatrolsong",
    "alleyhunter", "amosbow", "aquasimulacra", "astralvulturescrimsonplumage", "blackcliffwarbow", "breezebornerefrain", "chainbreaker",
    "cloudforged", "compoundbow", "thedaybreakchronicles", "elegyfortheend", "endoftheline", "thefirstgreatmagic", "flowerwreathedfeathers",
    "goldenfrostboundoath", "hamayumi", "silvershowerheartstrings", "huntersbow", "hunterspath", "ibispiercer", "kingssquire", "messenger",
    "mitternachtswaltz", "mouunsmoon", "polarstar", "predator", "prototypecrescent", "rainbowserpentsrainbow", "rangegauge", "ravenbow", "recurvebow",
    "royalbow", "rust", "sacrificialbow", "scionoftheblazingsun", "seasonedhuntersbow", "sharpshootersoath", "skywardharp", "slingshot", "snarehook",
    "songofstillness", "thunderingpulse", "fadingtwilight", "theviridescenthunt", "windblumeode", "angelosheptades", "ashgravendrinkinghorn",
    "athousandfloatingdreams", "balladoftheboundlessblue", "blackcliffagate", "cashflowsupervision", "clashofkings", "cranesechoingcall",
    "dodocotales", "emeraldorb", "tomeoftheeternalflow", "etherlightspindlelute", "flowingpurity", "frostbearer", "hakushinring", "jadefallssplendor",
    "kagurasverity", "hymnofthemaelstrom", "memoryofdust", "everlastingmoonglow", "nightweaverslookingglass", "otherworldlystory", "eyeofperception",
    "pocketgrimoire", "lostprayertothesacredwinds", "prototypeamber", "reliquaryoftruth", "ringofyaxche", "royalgrimoire", "skywardatlas",
    "solarpearl", "starsealededict", "sunnymorningsleepin", "surfsup", "tulaytullahsremembrance", "twinnephrite", "vividnotions", "waveridingwhirl",
    "wineandsong", "akuoumaru", "makhairaaquamarine", "ateaspoonoftranscendence", "athousandblazingsuns", "beaconofthereedsea", "thebell",
    "blackcliffslasher", "bloodtaintedgreatsword", "debateclub", "earthshaker", "fangofthemountainking", "ferrousshadow", "flameforgedinsight",
    "forestregalia", "forgedbythegoldenmelody", "fruitfulhook", "gestofthemightywolf", "lithicblade", "masterkey", "katsuragikirinagamasa",
    "oldmercspal", "songofbrokenpines", "portablepowersaw", "prototypearchaic", "rainslasher", "redhornstonethresher", "royalgreatsword",
    "sacrificialgreatsword", "luxurioussealord", "skyridergreatsword", "skywardpride", "snowtombedstarsilver", "talkingstick", "tidalshadow",
    "ultimateoverlordsmegamagicsword", "theunforged", "verdict", "wastergreatsword", "whiteblind", "whiteirongreatsword", "wolfsgravestone",
    "beginnersprotector", "blackcliffpole", "blacktassel", "bloodsoakedruins", "calamityqueller", "crescentpike", "dialoguesofthedesertsages",
    "disasterandremorse", "dragonspinespear", "frostbreath", "halberd", "ironpoint", "kitaincrossspear", "lithicspear", "lumidouceelegy",
    "moonpiercer", "mountainbracingbolt", "prospectorsdrill", "prototypestarglitter", "rightfulreward", "royalspear", "sacrificersstaff",
    "staffofthescarletsands", "skywardspine", "symphonistofscents", "tamayurateinoohanashi", "vortexvanquisher", "wavebreakersfin", "absolution",
    "thealleyflash", "amenomakageuchi", "aquilafavonia", "athameartis", "azurelight", "beyondthechrysalis", "blackclifflongsword", "theblacksword",
    "calamityofeshu", "coolsteel", "darkironsword", "thedockhandsassistant", "emberwell", "filletblade", "finaleofthedeep", "theflute",
    "lightoffoliarincision", "freedomsworn", "harangeppakufutsu", "harbingerofdawn", "hereticsmoltenblade", "kagotsurubeisshin", "keyofkhajnisut",
    "lightbearingmoonshard", "lionsroar", "mistsplitterreforged", "moonweaversdawn", "prototyperancour", "royallongsword", "sapwoodblade",
    "serenityscall", "silverlight", "silversword", "skyridersword", "skywardblade", "sturdybone", "summitshaper", "swordofdescension",
    "swordofnarzissenkreuz", "toukaboushigure", "travelershandysword", "urakumisugiri", "whitelakefrostfeather", "blazinglionfang", "torrentsofspring",
];

/// Все сеты.
pub const SETS: [&str; 34] = [
    "disenchantmentindeepshadow", "epochaladvent", "adaycarvedfromrisingwinds", "noblesseoblige", "viridescentvenerer", "celestialgift",
    "nightoftheskysunveiling", "aubadeofmorningstarandmoon", "silkenmoonsserenade", "tenacityofthemillelith", "heartofthefurnace",
    "wandererstroupe", "scarletproof", "instructor", "emblemofseveredfate", "goldentroupe", "crimsonwitchofflames",
    "marechausseehunter", "shimenawasreminiscence", "deepwoodmemories", "gildeddreams", "flowerofparadiselost", "archaicpetra",
    "huskofopulentdreams", "heartofdepth", "gladiatorsfinale", "fragmentofharmonicwhimsy", "scrolloftheheroofcindercity", "obsidiancodex",
    "finaleofthedeepgalleries", "unfinishedreverie",
    "blizzardstrayer",
    "longnightsoath",
    "paleflame",
];

/// Класс оружия. gcsim его не сверяет с героем, а в игре чужое оружие не надеть, поэтому сверяет
/// мера поиска ([`super::measure`]).
pub fn weapon_class(key: &str) -> Option<WeaponClass> {
    Some(match key {
        "jadevista" | "favoniuswarbow" | "thestringless" | "covenantoffrostandsnow" | "sequenceofsolitude" => WeaponClass::Bow,
        "echoesoftheheart" | "wintersheavyheart" | "oathsworneye" | "thrillingtalesofdragonslayers" | "sacrificialjade"
        | "wanderingevenstar" | "favoniuscodex" | "sacrificialfragments" | "dawningfrost" | "thewidsith" | "nocturnescurtaincall" | "apprenticesnotes"
        | "magicguide" | "mappamare" | "fruitoffulfillment" | "blackmarrowlantern" | "starcallerswatch" => WeaponClass::Catalyst,
        "deathmatch" | "favoniuslance" | "prospectorsshovel" | "primordialjadewingedspear" | "fracturedhalo" | "thecatch" | "engulfinglightning"
        | "staffofhoma" | "dragonsbane" | "whitetassel" | "footprintoftherainbow" | "songofthevigil" | "balladofthefjords" | "missivewindspear" | "crimsonmoonssemblance" => WeaponClass::Spear,
        "bladeofatonement" | "serpentspine" | "favoniusgreatsword" | "mailedflower" => WeaponClass::Claymore,
        "exaiphanesblade" | "wolffang" | "favoniussword" | "sacrificialsword" | "newbough" | "primordialjadecutter" | "dullblade" | "xiphosmoonlight"
        | "splendoroftranquilwaters" | "festeringdesire" | "fleuvecendreferryman" | "ironsting" | "cinnabarspindle" | "fluteofezpitzal" | "peakpatrolsong" => WeaponClass::Sword,
        _ => return weapons::class(key),
    })
}

pub fn new_weapon(sim: &mut Sim, c: usize, key: &str) -> SimResult<()> {
    let r = sim.chars[c].weapon.refine as f64;
    let ck = sim.chars[c].key.clone();
    match key {
        // всё в Init
        "jadevista" | "xiphosmoonlight" => {}
        "thecatch" => {
            let mut m = one_stat(st::DMGP, 0.12 + 0.04 * r);
            m[st::CR] = num(0.045 + 0.015 * r);
            sim.add_mod(c, Mod::attack("the-catch", -1, m, |_, atk, _, &m| (atk.info.attack_tag == tag::ELEMENTAL_BURST).then_some(m)));
        }
        "thestringless" => {
            let m = one_stat(st::DMGP, 0.18 + 0.06 * r);
            let on = Mod::attack("stringless", -1, m, |_, atk, _, &m| (is_skill(atk.info.attack_tag) || atk.info.attack_tag == tag::ELEMENTAL_BURST).then_some(m));
            sim.add_mod(c, on);
        }
        "engulfinglightning" => {
            let m = Mod::stat("engulfing-lightning", -1, Some(st::ATKP), (c, 0.21 + 0.07 * r, 0.7 + 0.1 * r), |sim, &(c, k, max)| {
                Some(one_stat(st::ATKP, ((sim.non_extra_stat(c, st::ER) - 1.0).max(0.0) * k).min(max)))
            });
            sim.add_stat_mod(c, m);
            let er = one_stat(st::ER, 0.25 + 0.05 * r);
            sim.subscribe(Ev::Burst, &format!("engulfing-{ck}"), (c, er), |sim, _, &(c, er)| {
                if sim.player.active == c {
                    sim.add_stat_mod(c, Mod::stat_const("engulfing-er", 720, Some(st::ER), er).hitlag());
                }
            });
        }
        "staffofhoma" => {
            sim.add_stat_mod(c, Mod::stat_const("homa-hp", -1, Some(st::HPP), one_stat(st::HPP, 0.15 + 0.05 * r)));
            // more attack at half HP and below
            let amount = stat_fn((c, 0.006 + 0.002 * r, 0.008 + 0.002 * r), |sim, &(c, k, low)| {
                let k = if !sim.hp_above(c, 0.5) { k + low } else { k };
                Some(one_stat(st::ATK, sim.char_max_hp(c) * k))
            });
            sim.add_mod(c, Mod::new("homa-atk-buff", -1, Kind::Stat { stat: Some(st::ATK), extra: true, amount }));
        }
        "blackmarrowlantern" => {
            let m = Mod::react("blackmarrow-lantern", -1, 0.09 + 0.03 * r, |sim, ai, &k| {
                num(match ai.attack_tag {
                    tag::BLOOM => 4.0 * k,
                    tag::DIRECT_LUNAR_BLOOM => if sim.moonsign_level() >= 2 { 2.0 * k } else { k },
                    _ => 0.0,
                })
            });
            sim.add_mod(c, m);
        }
        "dragonsbane" => {
            let m = one_stat(st::DMGP, 0.16 + 0.04 * r);
            let on = Mod::attack("dragonbane", -1, m, |sim, _, t, &m| {
                (matches!(t, TargetRef::Enemy(_)) && (sim.aura_contains(t, Element::Hydro) || sim.aura_contains(t, Element::Pyro))).then_some(m)
            });
            sim.add_mod(c, on);
        }
        "magicguide" => {
            let m = one_stat(st::DMGP, 0.09 + 0.03 * r);
            let on = Mod::attack("magic-guide", -1, m, |sim, _, t, &m| {
                let wet = matches!(t, TargetRef::Enemy(_)) && [Element::Hydro, Element::Electro, Element::Cryo].into_iter().any(|e| sim.aura_contains(t, e));
                wet.then_some(m)
            });
            sim.add_mod(c, on);
        }
        "mappamare" => {
            const KEY: &str = "mappa-mare";
            subscribe_reactions(sim, &format!("{KEY}-{ck}"), (c, 0.06 + 0.02 * r), |sim, a, &(c, bonus)| {
                if !reacted_by(a, c) || sim.player.active != c {
                    return;
                }
                let stacks = if sim.status_active(c, KEY) { 2.0 } else { 1.0 };
                let mut m = zero_stats();
                for s in [st::PYROP, st::HYDROP, st::CRYOP, st::ELECTROP, st::ANEMOP, st::GEOP, st::DENDROP] {
                    m[s] = num(bonus * stacks);
                }
                sim.add_mod(c, Mod::stat_const(KEY, 600, None, m).hitlag());
            });
        }
        "fruitoffulfillment" => {
            let buff = Mod::stat("fruitoffulfillment", -1, None, (c, 21.0 + 3.0 * r), |sim, &(c, em)| {
                let n = sim.ext_ref::<Fruit>(c).map_or(0, |s| s.stacks) as f64;
                let mut m = one_stat(st::EM, em * n);
                m[st::ATKP] = num(-0.05 * n);
                Some(m)
            });
            sim.add_mod(c, buff);
            subscribe_reactions(sim, &format!("fruitoffulfillment-{ck}"), c, |sim, a, &c| {
                const ICD: &str = "fruitoffulfillment-icd";
                if !reacted_by(a, c) || sim.status_active(c, ICD) {
                    return;
                }
                sim.add_status(c, ICD, 18, true);
                let src = sim.f;
                let s = sim.ext::<Fruit>(c);
                (s.stacks, s.last) = ((s.stacks + 1).min(5), src);
                fruit_loses(sim, c, src);
            });
        }
        "sequenceofsolitude" => {
            sim.subscribe(Ev::EnemyDamage, &format!("solitude-{ck}"), (c, 0.3 + 0.1 * r), |sim, a, &(c, share)| {
                const ICD: &str = "sequence-of-solitude-icd";
                let Args::Damage { target, atk, .. } = a else { return };
                if atk.info.actor != c || sim.player.active != c || sim.status_active(c, ICD) {
                    return;
                }
                sim.add_status(c, ICD, 15 * 60, true);
                let mut ai = hit(c, "Sequence of Solitude Proc", tag::WEAPON_SKILL, Element::Physical, 0.0);
                ai.durability = 100.0;
                ai.flat_dmg = sim.char_max_hp(c) * share;
                let ap = sim.combat.circle_on_target(Pos::Target(*target), None, 3.0);
                sim.queue_attack(ai, ap, 0, 1, vec![]);
            });
        }
        "missivewindspear" => {
            for (ev, _) in REACTION_EVENTS {
                sim.subscribe(ev, &format!("missive-{ck}"), (c, r), |sim, a, &(c, r)| {
                    if matches!(a, Args::Hit { atk, .. } if atk.info.actor == c) && sim.player.active == c {
                        let mut m = one_stat(st::ATKP, 0.09 + 0.03 * r);
                        m[st::EM] = num(36.0 + 12.0 * r);
                        sim.add_mod(c, Mod::stat_const("missive", 600, None, m).hitlag());
                    }
                });
            }
        }
        "crimsonmoonssemblance" => {
            // as in gcsim, a charged attack of whoever is on the field while it is the wielder
            sim.subscribe(Ev::EnemyHit, &format!("crimsonmoonssemblance-{ck}"), c, |sim, a, &c| {
                const ICD: &str = "crimsonmoonssemblance-icd";
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.attack_tag == tag::EXTRA && sim.player.active == c && !sim.status_active(c, ICD) {
                    sim.add_status(c, ICD, 14 * 60, true);
                    sim.change_debt(c, num(0.25));
                }
            });
            let m = Mod::stat("crimsonmoonssemblance-bonus", -1, Some(st::DMGP), (c, r), |sim, &(c, r)| {
                let debt = sim.chars[c].hp_debt;
                let some = if debt > 0.0 { 0.08 + 0.04 * r } else { 0.0 };
                Some(one_stat(st::DMGP, some + if debt >= 0.3 { 0.16 + 0.08 * r } else { 0.0 }))
            });
            sim.add_mod(c, m.hitlag());
        }
        "starcallerswatch" => {
            const BUFF: &str = "starcallerswatch-buff";
            sim.add_mod(c, Mod::stat_const("starcallerswatch-em", -1, None, one_stat(st::EM, 75.0 + 25.0 * r)));
            sim.subscribe(Ev::Shielded, &format!("starcallerswatch-onshielded-{ck}"), (c, 0.21 + 0.07 * r), |sim, a, &(c, bonus)| {
                const ICD: &str = "starcallerswatch-icd";
                if !matches!(a, Args::Shield(s) if s.owner == c) || sim.player.active != c || sim.status_active(c, ICD) {
                    return;
                }
                sim.add_status(c, ICD, 14 * 60, true);
                let from = sim.f;
                sim.ext::<Watch>(c).from = from;
                let end = |sim: &mut Sim, &(c, At(from)): &(usize, At)| {
                    if sim.ext::<Watch>(c).from == from {
                        (0..sim.chars.len()).for_each(|i| sim.delete_mod(i, BUFF));
                    }
                };
                sim.queue_char_task(c, (c, At(from)), end, 15 * 60);
                for i in 0..sim.chars.len() {
                    let m = Mod::attack(BUFF, -1, (i, bonus), |sim, _, _, &(i, bonus)| {
                        (sim.player.active == i).then(|| one_stat(st::DMGP, bonus))
                    });
                    sim.add_mod(i, m);
                }
            });
        }
        "peakpatrolsong" => {
            sim.subscribe(Ev::EnemyDamage, &format!("peakpatrolsong-hit-{ck}"), (c, r), |sim, a, &(c, r)| {
                const BUFF: &str = "peakpatrolsong-buff";
                const ICD: &str = "peakpatrolsong-buff-icd";
                fn elements(v: Num) -> Stats {
                    let mut m = zero_stats();
                    (st::PYROP..=st::DENDROP).filter(|&k| k != st::PHYP).for_each(|k| m[k] = v);
                    m
                }
                let Args::Damage { atk, .. } = a else { return };
                if atk.info.actor != c || !matches!(atk.info.attack_tag, tag::NORMAL | tag::PLUNGE) || sim.status_active(c, ICD) {
                    return;
                }
                let on = sim.status_active(c, BUFF);
                let s = sim.ext::<Peak>(c);
                s.stacks = if on { (s.stacks + 1).min(2) } else { 1 };
                let stacks = s.stacks as f64;
                let mut m = elements(num((0.075 + 0.025 * r) * stacks));
                m[st::DEFP] = num((0.06 + 0.02 * r) * stacks);
                sim.add_mod(c, Mod::stat_const(BUFF, 360, None, m).hitlag());
                if stacks == 2.0 {
                    let team = ((0.06 + 0.02 * r) * sim.char_total_def(c, true) / 1000.0).min(0.192 + 0.064 * r);
                    for i in 0..sim.chars.len() {
                        sim.add_mod(i, Mod::stat_const("peakpatrolsong-team-buff", 900, None, elements(team)).hitlag());
                    }
                }
                sim.add_status(c, ICD, 6, true);
            });
        }
        "ironsting" => {
            const KEY: &str = "ironsting";
            sim.subscribe(Ev::EnemyDamage, &format!("{KEY}-{ck}"), (c, 0.045 + 0.015 * r), |sim, a, &(c, bonus)| {
                const ICD: &str = "ironsting-icd";
                let Args::Damage { atk, .. } = a else { return };
                if atk.info.actor != c || sim.player.active != c || atk.info.element == Element::Physical || sim.status_active(c, ICD) {
                    return;
                }
                sim.add_status(c, ICD, 60, true);
                let stacks = if sim.status_active(c, KEY) { 2.0 } else { 1.0 };
                sim.add_mod(c, Mod::stat_const(KEY, 360, None, one_stat(st::DMGP, bonus * stacks)).hitlag());
            });
        }
        "cinnabarspindle" => {
            sim.subscribe(Ev::EnemyHit, &format!("cinnabar-{ck}"), (c, 0.3 + 0.1 * r), |sim, a, &(c, share)| {
                const ICD: &str = "cinnabar-icd";
                const ON: &str = "cinnabar-buff-active";
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.actor != c || !is_skill(atk.info.attack_tag) || sim.status_active(c, ICD) {
                    return;
                }
                // everything that hits within a tenth of a second gets the bonus
                if !sim.status_active(c, ON) {
                    sim.queue_char_task(c, c, |sim, &c| sim.add_status(c, ICD, 90, false), 6);
                    sim.add_status(c, ON, 6, false);
                }
                atk.info.flat_dmg += sim.char_total_def(c, false) * share;
            });
        }
        "footprintoftherainbow" | "fluteofezpitzal" | "covenantoffrostandsnow" => {
            /// The key of the bonus, how long it lasts and the stat.
            const BUFFS: [(&str, i32, usize); 3] =
                [("footprint-def", 900, st::DEFP), ("flute-of-ezpitzal-def-boost", 900, st::DEFP), ("covenant-of-frost-and-snow-em", 720, st::EM)];
            let which = ["footprintoftherainbow", "fluteofezpitzal", "covenantoffrostandsnow"].into_iter().position(|k| k == key).expect("one of these");
            let v = if which == 2 { 90.0 + 30.0 * r } else { 0.12 + 0.04 * r };
            sim.subscribe(Ev::Skill, &format!("{}-{ck}", BUFFS[which].0), (c, which, v), |sim, _, &(c, which, v)| {
                if sim.player.active == c {
                    let (name, dur, stat) = BUFFS[which];
                    sim.add_stat_mod(c, Mod::stat_const(name, dur, Some(stat), one_stat(stat, v)).hitlag());
                }
            });
        }
        "songofthevigil" => {
            for (e, _) in REACTION_EVENTS {
                sim.subscribe(e, &format!("song-of-the-vigil-on-reaction-{ck}"), (c, 3.0 + r), |sim, a, &(c, energy)| {
                    const ICD: &str = "song-of-the-vigil-energy-icd";
                    if matches!(a, Args::Hit { atk, .. } if atk.info.actor == c) && !sim.status_active(c, ICD) {
                        sim.add_status(c, ICD, 9 * 60, true);
                        sim.add_energy(c, "song-of-the-vigil-energy", energy);
                    }
                });
            }
            let m = one_stat(st::ATKP, 0.15 + 0.05 * r);
            for e in [Ev::StellarConduct, Ev::StellarSwirl] {
                sim.subscribe(e, &format!("song-of-the-vigil-on-stellar-{ck}"), (c, m), |sim, a, &(c, m)| {
                    if matches!(a, Args::Hit { atk, .. } if atk.info.actor == c) {
                        sim.add_stat_mod(c, Mod::stat_const("song-of-the-vigil-atk", 12 * 60, Some(st::ATKP), m).hitlag());
                    }
                });
            }
        }
        // needs three elements in the party, which is known only when everyone is here
        "balladofthefjords" => {}
        "whitetassel" => {
            let m = one_stat(st::DMGP, 0.18 + 0.06 * r);
            sim.add_mod(c, Mod::attack("whitetassel", -1, m, |_, atk, _, &m| (atk.info.attack_tag == tag::NORMAL).then_some(m)));
        }
        "festeringdesire" => {
            let mut m = one_stat(st::DMGP, 0.12 + 0.04 * r);
            m[st::CR] = num(0.045 + 0.015 * r);
            sim.add_mod(c, Mod::attack("festering", -1, m, |_, atk, _, &m| is_skill(atk.info.attack_tag).then_some(m)));
        }
        "fleuvecendreferryman" => {
            let m = one_stat(st::CR, 0.06 + 0.02 * r);
            sim.add_mod(c, Mod::attack("fleuvecendreferryman-cr", -1, m, |_, atk, _, &m| is_skill(atk.info.attack_tag).then_some(m)));
            let er = one_stat(st::ER, 0.12 + 0.04 * r);
            sim.subscribe(Ev::Skill, &format!("fleuvecendreferryman-{ck}"), (c, er), |sim, _, &(c, er)| {
                if sim.player.active == c {
                    sim.add_stat_mod(c, Mod::stat_const("fleuvecendreferryman-er", 300, Some(st::ER), er).hitlag());
                }
            });
        }
        "splendoroftranquilwaters" => {
            // the holder's HP changes strengthen the skill, those of the others — max HP
            const SKILL: &str = "splendoroftranquilwaters-skill-buff";
            const HP: &str = "splendoroftranquilwaters-hp-buff";
            for ev in [Ev::PlayerHpDrain, Ev::Heal] {
                sim.subscribe(ev, &format!("splendoroftranquilwaters-{ck}"), (c, r), |sim, a, &(c, r)| {
                    let Some(who) = whose_hp_changed(a) else { return };
                    let (buff, icd, max) = if who == c { (SKILL, "splendoroftranquilwaters-skill-buff-icd", 3) } else { (HP, "splendoroftranquilwaters-hp-icd", 2) };
                    if sim.status_active(c, icd) {
                        return;
                    }
                    let on = sim.status_active(c, buff);
                    let s = sim.ext::<Splendor>(c);
                    let n = if who == c { &mut s.skill } else { &mut s.hp };
                    *n = if on { (*n + 1).min(max) } else { 1 };
                    let n = *n as f64;
                    sim.add_status(c, icd, 12, true);
                    if who == c {
                        let m = one_stat(st::DMGP, (0.06 + 0.02 * r) * n);
                        sim.add_mod(c, Mod::attack(buff, 360, m, |_, atk, _, &m| is_skill(atk.info.attack_tag).then_some(m)).hitlag());
                    } else {
                        sim.add_stat_mod(c, Mod::stat_const(buff, 360, Some(st::HPP), one_stat(st::HPP, (0.105 + 0.035 * r) * n)).hitlag());
                    }
                });
            }
        }
        "echoesoftheheart" => {
            let mut em = zero_stats();
            em[st::EM] = num(45.0 + r * 15.0);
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
                let m = Mod::react("echoes-of-the-heart-stellar", 12 * 60, bonus, |_, ai, &b| if tag::is_stellar(ai.attack_tag) { num(b) } else { num(0.0) });
                sim.add_mod(c, m.hitlag());
            };
            let k = format!("echoes-of-the-heart-on-stellar-{ck}");
            sim.subscribe(Ev::StellarConduct, &k, (c, bonus), on_stellar);
            sim.subscribe(Ev::StellarSwirl, &k, (c, bonus), on_stellar);
        }
        "wintersheavyheart" => {
            // «Сияние: звёздный отблеск» у носителя: поле Полярной звезды или звёздное рассеивание
            fn glimmer(sim: &Sim, c: usize) -> bool {
                sim.status_active(c, POLESTAR_FIELD_KEY) || sim.status_active(c, "stellar-swirl")
            }
            fn count(sim: &Sim, e: &[Element]) -> f64 {
                sim.chars.iter().filter(|x| e.contains(&x.element)).count().min(4) as f64
            }
            sim.add_mod(
                c,
                Mod::stat("winters-heavy-heart", -1, Some(st::ATKP), (c, 0.036 + r * 0.012), |sim, &(c, k)| {
                    let mut m = zero_stats();
                    m[st::ATKP] = if glimmer(sim, c) { num(0.0) } else { num(k * count(sim, &[Element::Electro])) };
                    Some(m)
                }),
            );
            sim.add_mod(
                c,
                Mod::stat("winters-heavy-heart-em", -1, Some(st::EM), (c, r), |sim, &(c, r)| {
                    let mut m = zero_stats();
                    m[st::EM] = if glimmer(sim, c) {
                        num((15.0 + r * 5.0) * count(sim, &[Element::Cryo, Element::Electro]))
                    } else {
                        num((18.0 + r * 6.0) * count(sim, &[Element::Cryo]))
                    };
                    Some(m)
                }),
            );
            sim.add_mod(
                c,
                Mod::react("winters-heavy-heart-react", -1, (c, 0.045 + r * 0.015), |sim, ai, &(c, k)| {
                    if tag::is_stellar(ai.attack_tag) && glimmer(sim, c) { num(k * count(sim, &[Element::Cryo, Element::Electro])) } else { num(0.0) }
                }),
            );
        }
        "bladeofatonement" => {
            let mut em = zero_stats();
            em[st::EM] = num(48.0 + r * 16.0);
            subscribe_reactions(sim, &format!("blade-of-atonement-on-reaction-{ck}"), (c, em), |sim, a, &(c, em)| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.actor == c {
                    sim.add_mod(c, Mod::stat_const("blade-of-atonement-em", 12 * 60, Some(st::EM), em).hitlag());
                }
            });
            let mut atkp = zero_stats();
            atkp[st::ATKP] = num(0.12 + r * 0.04);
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
                let (atkp, energy) = if r >= 3.0 { (r * 0.08, 5.0) } else { (0.12 + r * 0.04, 3.0) };
                sim.subscribe(Ev::EnemyHit, &format!("exaiphanes-blade-on-hit-{ck}"), (c, atkp, energy), |sim, a, &(c, atkp, energy)| {
                    const ICD: &str = "exaiphanes-blade-icd";
                    let Args::Hit { atk, .. } = a else { return };
                    if atk.info.actor != c || sim.status_active(c, ICD) {
                        return;
                    }
                    sim.add_status(c, ICD, 300, true);
                    let mut m = zero_stats();
                    m[st::ATKP] = num(atkp);
                    sim.add_mod(c, Mod::stat_const("exaiphanes-blade-atk", 480, Some(st::ATKP), m).hitlag());
                    sim.add_energy(c, "exaiphanes-blade", energy);
                });
                if r >= 2.0 {
                    let mut m = zero_stats();
                    m[st::CD] = num(7.0 * 0.06);
                    sim.add_mod(c, Mod::stat_const("exaiphanes-blade-cd", -1, Some(st::CD), m));
                }
            }
        }
        // до трёх побегов за удары в течение 12 с после навыка; в звёздном отблеске каждый даёт больше
        "newbough" => {
            const BUFF: &str = "newbough-verdant";
            const WINDOW: &str = "newbough-skill";
            const ICD: &str = "newbough-icd";
            fn glimmer(sim: &Sim, c: usize) -> bool {
                sim.status_active(c, POLESTAR_FIELD_KEY) || sim.status_active(c, "stellar-swirl")
            }
            sim.subscribe(Ev::Skill, &format!("newbough-skill-{ck}"), c, |sim, _, &c| {
                if sim.player.active == c {
                    sim.add_status(c, WINDOW, 720, true);
                }
            });
            // a hit that adds a stack already gets it, and refreshes all of them
            sim.subscribe(Ev::EnemyHit, &format!("newbough-verdant-{ck}"), (c, r), |sim, a, &(c, r)| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.actor != c || !sim.status_active(c, WINDOW) || sim.status_active(c, ICD) {
                    return;
                }
                let fresh = !sim.status_active(c, BUFF);
                let b = sim.ext::<Bough>(c);
                b.stacks = if fresh { 1.0 } else { (b.stacks + 1.0).min(3.0) };
                let stats = Mod::stat(BUFF, 360, None, (c, r), |sim, &(c, r)| {
                    let n = sim.ext_ref::<Bough>(c).map_or(0.0, |b| b.stacks);
                    let mut m = zero_stats();
                    if glimmer(sim, c) {
                        m[st::ATKP] = num((0.045 + 0.015 * r) * n);
                    } else {
                        m[st::ATKP] = num((0.03 + 0.01 * r) * n);
                        m[st::EM] = num((15.0 + 5.0 * r) * n);
                    }
                    Some(m)
                });
                sim.add_mod(c, stats.hitlag());
                let stellar = Mod::react("newbough-verdant-stellar", 360, (c, r), |sim, ai, &(c, r)| {
                    let n = sim.ext_ref::<Bough>(c).map_or(0.0, |b| b.stacks);
                    if tag::is_stellar(ai.attack_tag) && glimmer(sim, c) { num((0.06 + 0.02 * r) * n) } else { num(0.0) }
                });
                sim.add_mod(c, stellar.hitlag());
                sim.add_status(c, ICD, 60, true);
            });
        }
        "serpentspine" => {
            // клинок за каждые 4 с на поле; урона по игроку нет, поэтому стаки не теряются
            let n = sim.chars[c].weapon.params.get("stacks").copied().unwrap_or(0).min(5);
            sim.ext::<Spine>(c).stacks = n;
            fn check(sim: &mut Sim, c: usize) {
                if sim.player.active == c {
                    let s = sim.ext::<Spine>(c);
                    s.stacks = (s.stacks + 1).min(5);
                }
                sim.queue_char_task(c, c, |sim, &c| check(sim, c), 240);
            }
            sim.queue_char_task(c, c, |sim, &c| check(sim, c), 240);
            let m = Mod::stat("spine", -1, None, (c, 0.05 + r * 0.01), |sim, &(c, k)| {
                let n = sim.ext_ref::<Spine>(c).map_or(0, |s| s.stacks);
                let mut m = zero_stats();
                m[st::DMGP] = num(n as f64 * k);
                (n > 0).then_some(m)
            });
            sim.add_mod(c, m);
        }
        // всё в init_weapon
        "wanderingevenstar" => {}
        "deathmatch" => {
            // с двумя врагами рядом прибавка другая; враг в боях один
            let mut m = zero_stats();
            m[st::ATKP] = num(0.18 + 0.06 * r);
            sim.add_mod(c, Mod::stat("deathmatch", -1, None, m, |sim, m| {
                if sim.combat.enemies.len() > 1 {
                    unimplemented!("deathmatch with several enemies");
                }
                Some(*m)
            }));
        }
        "sacrificialjade" => {
            let on = sim.chars[c].weapon.params.get("stacks") == Some(&1);
            *sim.ext::<Jade>(c) = Jade { on, last_swap: -1 };
            let m = Mod::stat("sacrificial-jade", -1, None, (c, r), |sim, &(c, r)| {
                let mut m = zero_stats();
                if sim.ext_ref::<Jade>(c).is_some_and(|j| j.on) {
                    m[st::HPP] = num(0.24 + 0.08 * r);
                    m[st::EM] = num(30.0 + 10.0 * r);
                }
                Some(m)
            });
            sim.add_mod(c, m);
            sim.subscribe(Ev::CharacterSwap, &format!("sacrificial-jade-{ck}"), c, |sim, a, &c| {
                let Args::Swap { prev, next } = a else { return };
                if *prev == c {
                    jade_wait(sim, c, true);
                } else if *next == c {
                    jade_wait(sim, c, false);
                }
            });
        }
        "oathsworneye" => {
            let mut m = zero_stats();
            m[st::ER] = num(0.18 + 0.06 * r);
            sim.subscribe(Ev::Skill, &format!("oathsworn-{ck}"), (c, m), |sim, _, &(c, m)| {
                if sim.player.active == c {
                    sim.add_mod(c, Mod::stat_const("oathsworn", 10 * 60, None, m).hitlag());
                }
            });
        }
        "thrillingtalesofdragonslayers" => {
            const ICD: &str = "ttds-icd";
            let mut m = zero_stats();
            m[st::ATKP] = num(0.18 + r * 0.06);
            sim.subscribe(Ev::CharacterSwap, &format!("ttds-swap-{ck}"), (c, m), |sim, a, &(c, m)| {
                let Args::Swap { prev, next } = a else { return };
                let (prev, next) = (*prev, *next);
                // последняя секунда отката не мешает, если носитель вышел на поле
                if next == c && sim.mod_duration(c, ICD) < 60 {
                    sim.delete_mod(c, ICD);
                }
                if prev != c || sim.status_active(c, ICD) {
                    return;
                }
                sim.add_status(c, ICD, 21 * 60, true);
                let on = sim.player.active;
                if !sim.status_active(on, "ttds") {
                    sim.add_mod(on, Mod::stat_const("ttds", 600, Some(st::ATKP), m).hitlag());
                }
            });
        }
        "favoniuscodex" | "favoniuslance" | "favoniusgreatsword" | "favoniussword" | "favoniuswarbow" => {
            const ICD: &str = "favonius-cd";
            let (prob, cd) = (0.5 + r * 0.1, 810 - r as i32 * 90);
            sim.subscribe(Ev::EnemyDamage, &format!("favo-{ck}"), (c, prob, cd), |sim, a, &(c, prob, cd)| {
                let Args::Damage { atk, amount, .. } = a else { return };
                if *amount == 0.0 || atk.info.actor != c || sim.player.active != c || sim.status_active(c, ICD) {
                    return;
                }
                if !sim.crit_proc("favonius", prob) {
                    return;
                }
                let (src, d) = (format!("favonius-{}", sim.chars[c].key), sim.chars[c].particle_delay);
                sim.queue_particle(&src, 3.0, Element::None, d);
                sim.add_status(c, ICD, cd, true);
            });
        }
        // мастерство после урона заряженной атакой и после урона навыком, на поле
        "dawningfrost" => {
            let em = |x: f64| {
                let mut m = zero_stats();
                m[st::EM] = num(x);
                m
            };
            let (ca, skill) = (em(54.0 + r * 18.0), em(36.0 + r * 12.0));
            sim.subscribe(Ev::EnemyDamage, &format!("dawning-frost-{ck}-ondamage"), (c, ca, skill), |sim, a, &(c, ca, skill)| {
                let Args::Damage { atk, .. } = a else { return };
                if atk.info.actor != c || sim.player.active != c {
                    return;
                }
                match atk.info.attack_tag {
                    tag::EXTRA => sim.add_mod(c, Mod::stat_const("dawning-frost-ca", 600, None, ca).hitlag()),
                    tag::ELEMENTAL_ART | tag::ELEMENTAL_ART_HOLD => sim.add_mod(c, Mod::stat_const("dawning-frost-skill", 600, None, skill).hitlag()),
                    _ => {}
                }
            });
        }
        // при выходе на поле раз в 30 с — одна из трёх песен наугад
        "thewidsith" => {
            const ICD: &str = "widsith-icd";
            sim.subscribe(Ev::CharacterSwap, &format!("width-{ck}"), (c, r), |sim, a, &(c, r)| {
                let Args::Swap { next, .. } = a else { return };
                if *next != c || sim.status_active(c, ICD) {
                    return;
                }
                sim.add_status(c, ICD, 1800, true);
                let mut m = zero_stats();
                match sim.roll_intn(3) {
                    0 => m[st::EM] = num(180.0 + r * 60.0),
                    1 => {
                        for s in [st::PYROP, st::HYDROP, st::CRYOP, st::ELECTROP, st::ANEMOP, st::GEOP, st::DENDROP] {
                            m[s] = num(0.36 + r * 0.12);
                        }
                    }
                    _ => m[st::ATKP] = num(0.45 + r * 0.15),
                }
                sim.add_mod(c, Mod::stat_const("widsith", 600, None, m).hitlag());
            });
        }
        // после реакции или урона навыка на поле
        "mailedflower" => {
            let mut m = zero_stats();
            m[st::ATKP] = num(0.09 + r * 0.03);
            m[st::EM] = num(36.0 + r * 12.0);
            fn buff(sim: &mut Sim, c: usize, m: Stats) {
                if sim.player.active == c {
                    sim.add_mod(c, Mod::stat_const("mailedflower", 8 * 60, None, m).hitlag());
                }
            }
            sim.subscribe(Ev::EnemyDamage, &format!("mailedflower-skill-{ck}"), (c, m), |sim, a, &(c, m)| {
                let Args::Damage { atk, .. } = a else { return };
                if atk.info.actor == c && matches!(atk.info.attack_tag, tag::ELEMENTAL_ART | tag::ELEMENTAL_ART_HOLD) {
                    buff(sim, c, m);
                }
            });
            subscribe_reactions(sim, &format!("mailedflower-{ck}"), (c, m), |sim, a, &(c, m)| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.actor == c {
                    buff(sim, c, m);
                }
            });
        }
        "prospectorsshovel" => {
            let m = Mod::react("prospectors-shovel", -1, 0.09 + 0.03 * r, |sim, ai, &k| match ai.attack_tag {
                tag::EC => num(4.0 * k),
                tag::REACTION_LUNAR_CHARGE | tag::DIRECT_LUNAR_CHARGED => num(k * if sim.moonsign_level() >= 2 { 2.0 } else { 1.0 }),
                _ => num(0.0),
            });
            sim.add_mod(c, m);
        }
        // урон навыка на поле с шансом сбрасывает откат навыка
        "sacrificialfragments" | "sacrificialsword" | "sacrificialbow" | "sacrificialgreatsword" => {
            const ICD: &str = "sacrificial-cd";
            let k = r as i32;
            let (prob, cd) = (0.3 + r * 0.1, 60 * if k >= 4 { 19 - (k - 4) * 3 } else { 34 - k * 4 });
            sim.subscribe(Ev::EnemyDamage, &format!("sac-{ck}"), (c, prob, cd), |sim, a, &(c, prob, cd)| {
                let Args::Damage { atk, amount, .. } = a else { return };
                if atk.info.actor != c || sim.player.active != c || atk.info.attack_tag != tag::ELEMENTAL_ART || sim.status_active(c, ICD) {
                    return;
                }
                if sim.char_cooldown(c, Action::Skill) == 0 || *amount == 0.0 || !sim.roll("sacrificial", prob) {
                    return;
                }
                sim.char_reset_cd(c, Action::Skill);
                sim.add_status(c, ICD, cd, true);
            });
        }
        "wolffang" => {
            let m = Mod::attack("wolf-fang", -1, 0.12 + 0.04 * r, |_, atk, _, &k| {
                let mut m = zero_stats();
                m[st::DMGP] = num(k);
                (fang_tag(atk.info.attack_tag, false) || fang_tag(atk.info.attack_tag, true)).then_some(m)
            });
            sim.add_mod(c, m);
            for (name, burst) in [("wolf-fang-skill", false), ("wolf-fang-burst", true)] {
                sim.subscribe(Ev::EnemyDamage, &format!("{name}-{ck}"), (c, burst, 0.015 + 0.005 * r), |sim, a, &(c, burst, cr)| {
                    let Args::Damage { atk, .. } = a else { return };
                    if atk.info.actor != c || sim.player.active != c || !fang_tag(atk.info.attack_tag, burst) {
                        return;
                    }
                    let name = if burst { "wolf-fang-burst" } else { "wolf-fang-skill" };
                    let icd = format!("{name}-icd");
                    if sim.status_active(c, &icd) {
                        return;
                    }
                    sim.add_status(c, &icd, 6, true);
                    let on = sim.status_active(c, name);
                    let n = &mut sim.ext::<WolfFang>(c).stacks[burst as usize];
                    *n = if on { (*n + 1).min(4) } else { 1 };
                    let m = Mod::attack(name, 10 * 60, (c, burst, cr), |sim, atk, _, &(c, burst, cr)| {
                        if !fang_tag(atk.info.attack_tag, burst) {
                            return None;
                        }
                        let mut m = zero_stats();
                        m[st::CR] = num(cr * sim.ext_ref::<WolfFang>(c)?.stacks[burst as usize] as f64);
                        Some(m)
                    });
                    sim.add_mod(c, m.hitlag());
                });
            }
        }
        // no passive
        "dullblade" | "apprenticesnotes" => {}
        "primordialjadecutter" => {
            sim.add_mod(c, Mod::stat_const("jade-cutter-hp", -1, Some(st::HPP), one_stat(st::HPP, 0.15 + 0.05 * r)));
            let atk = Mod::stat("jade-cutter-atk", -1, Some(st::ATK), (c, 0.009 + 0.003 * r), |sim, &(c, k)| {
                let mut m = zero_stats();
                m[st::ATK] = k * sim.char_max_hp(c);
                Some(m)
            });
            sim.add_mod(c, atk);
        }
        // up to seven stacks for hits on the field, all refreshed together; a full set adds damage
        "primordialjadewingedspear" => {
            const BUFF: &str = "jade-spear";
            const ICD: &str = "jade-spear-icd";
            sim.subscribe(Ev::EnemyDamage, &format!("jade-spear-{ck}"), (c, r), |sim, a, &(c, r)| {
                let Args::Damage { atk, .. } = a else { return };
                if atk.info.actor != c || sim.player.active != c || sim.status_active(c, ICD) {
                    return;
                }
                sim.add_status(c, ICD, 18, true);
                let on = sim.mod_duration(c, BUFF) > 0;
                let s = sim.ext::<JadeSpear>(c);
                s.stacks = if on { (s.stacks + 1).min(7) } else { 1 };
                let m = Mod::stat(BUFF, 6 * 60, None, (c, r), |sim, &(c, r)| {
                    let n = sim.ext_ref::<JadeSpear>(c)?.stacks;
                    let mut m = zero_stats();
                    m[st::ATKP] = num(n as f64 * (0.025 + 0.007 * r));
                    m[st::DMGP] = num(if n == 7 { 0.09 + 0.03 * r } else { 0.0 });
                    Some(m)
                });
                sim.add_mod(c, m.hitlag());
            });
        }
        // attack after a skill or a burst; a shield made meanwhile strengthens the team's Lunar-Charged
        "fracturedhalo" => {
            const ATK: &str = "fractured-halo-atk";
            const EDICT: &str = "fractured-halo-edict";
            for ev in [Ev::Skill, Ev::Burst] {
                sim.subscribe(ev, &format!("fractured-halo-{ck}"), (c, 0.18 + 0.06 * r), |sim, _, &(c, k)| {
                    if sim.player.active == c {
                        sim.add_mod(c, Mod::stat_const(ATK, 20 * 60, Some(st::ATKP), one_stat(st::ATKP, k)).hitlag());
                    }
                });
            }
            sim.subscribe(Ev::Shielded, &format!("fractured-halo-shield-{ck}"), c, |sim, a, &c| {
                let Args::Shield(s) = a else { return };
                if s.owner == c && sim.mod_duration(c, ATK) > 0 {
                    sim.add_status(c, EDICT, 20 * 60, true);
                }
            });
            // the bonus itself goes to everyone, once the whole team is there: `init_weapon`
        }
        // hp, energy and crit damage of lunar reactions after a lunar reaction or its damage, off the field too
        "nocturnescurtaincall" => {
            const WINE: &str = "nocturne-wine";
            const ICD: &str = "nocturne-energy-icd";
            sim.add_mod(c, Mod::stat_const("nocturne-hp", -1, Some(st::HPP), one_stat(st::HPP, 0.08 + 0.02 * r)));
            fn wine(sim: &mut Sim, c: usize, r: f64) {
                sim.add_mod(c, Mod::stat_const(WINE, 12 * 60, Some(st::HPP), one_stat(st::HPP, 0.12 + 0.02 * r)).hitlag());
                if !sim.status_active(c, ICD) {
                    sim.add_status(c, ICD, 18 * 60, true);
                    sim.add_energy(c, "nocturne", 13.0 + r);
                }
            }
            for ev in [Ev::LunarCharged, Ev::LunarBloom, Ev::LunarCrystallize] {
                sim.subscribe(ev, &format!("nocturne-reaction-{ck}"), (c, r), |sim, a, &(c, r)| {
                    let Args::Hit { atk, .. } = a else { return };
                    if atk.info.actor == c {
                        wine(sim, c, r);
                    }
                });
            }
            sim.subscribe(Ev::EnemyDamage, &format!("nocturne-damage-{ck}"), (c, r), |sim, a, &(c, r)| {
                let Args::Damage { atk, .. } = a else { return };
                if atk.info.actor == c && tag::is_lunar(atk.info.attack_tag) {
                    wine(sim, c, r);
                }
            });
            let cd = 0.4 + 0.2 * r;
            sim.add_mod(c, Mod::attack("nocturne-cd", -1, (c, cd), |sim, atk, _, &(c, cd)| {
                (tag::is_lunar_direct(atk.info.attack_tag) && sim.mod_duration(c, WINE) > 0).then(|| one_stat(st::CD, cd))
            }));
            // attack mods do not reach the damage that several characters share
            sim.subscribe(Ev::SpecialReactionAttack, &format!("nocturne-cd-{ck}"), (c, cd), |sim, a, &(c, cd)| {
                let Args::Hit { atk, .. } = a else { return };
                if atk.info.actor == c && tag::is_lunar_react(atk.info.attack_tag) && sim.mod_duration(c, WINE) > 0 {
                    atk.snapshot.stats[st::CD] += cd;
                }
            });
        }
        _ if weapons::new(sim, c, key) => {}
        _ => return Err(format!("weapon {key} is not implemented yet")),
    }
    debug_assert!(weapon_class(key).is_some(), "{key}: add its class");
    Ok(())
}

/// Подписка на все события реакций (от перегрузки до раскола).
fn subscribe_reactions<D: Data>(sim: &mut Sim, key: &str, d: D, f: fn(&mut Sim, &mut Args<'_>, &D)) {
    for (e, _) in REACTION_EVENTS {
        sim.subscribe(e, key, d.clone(), f);
    }
}

/// Whether character `c` triggered the reaction.
fn reacted_by(a: &Args<'_>, c: usize) -> bool {
    matches!(a, Args::Hit { atk, .. } if atk.info.actor == c)
}

/// Obsidian Codex: nightsoul points spent since the last buff.
#[derive(Clone, Default)]
struct Codex {
    spent: f64,
}
crate::canon_struct!(Codex { spent });

/// Peak Patrol Song.
#[derive(Clone, Default)]
struct Peak {
    stacks: i32,
}
crate::canon_struct!(Peak { stacks });

/// Starcaller's Watch: when the buff began.
#[derive(Clone, Default)]
struct Watch {
    from: i32,
}
crate::canon_struct!(Watch {} time { from });

/// The elements that every reaction joins, for the Scroll of the Hero of Cinder City.
const SCROLL_REACTIONS: [(Ev, [Option<Element>; 2]); 26] = {
    use Element::*;
    const fn two(a: Element, b: Element) -> [Option<Element>; 2] {
        [Some(a), Some(b)]
    }
    [
        (Ev::Overload, two(Electro, Pyro)),
        (Ev::Superconduct, two(Electro, Cryo)),
        (Ev::StellarConduct, two(Electro, Cryo)),
        (Ev::Melt, two(Pyro, Cryo)),
        (Ev::Vaporize, two(Pyro, Hydro)),
        (Ev::Frozen, two(Cryo, Hydro)),
        (Ev::ElectroCharged, two(Electro, Hydro)),
        (Ev::LunarCharged, two(Electro, Hydro)),
        (Ev::SwirlHydro, two(Anemo, Hydro)),
        (Ev::SwirlCryo, two(Anemo, Cryo)),
        (Ev::StellarSwirl, two(Anemo, Cryo)),
        (Ev::SwirlElectro, two(Anemo, Electro)),
        (Ev::SwirlPyro, two(Anemo, Pyro)),
        (Ev::CrystallizeHydro, two(Geo, Hydro)),
        (Ev::LunarCrystallize, two(Geo, Hydro)),
        (Ev::CrystallizeCryo, two(Geo, Cryo)),
        (Ev::CrystallizeElectro, two(Geo, Electro)),
        (Ev::CrystallizePyro, two(Geo, Pyro)),
        (Ev::Aggravate, two(Dendro, Electro)),
        (Ev::Spread, [Some(Dendro), Option::None]),
        (Ev::Quicken, two(Dendro, Electro)),
        (Ev::Bloom, two(Dendro, Hydro)),
        (Ev::LunarBloom, two(Dendro, Hydro)),
        (Ev::Hyperbloom, two(Dendro, Electro)),
        (Ev::Burgeon, two(Dendro, Pyro)),
        (Ev::Burning, two(Dendro, Pyro)),
    ]
};

/// The party's bonus to the elements of the reaction; the larger part needs the wearer's blessing.
fn scroll_buffs(sim: &mut Sim, c: usize, pair: [Option<Element>; 2]) {
    let blessed = sim.blessed(c);
    for i in 0..sim.chars.len() {
        for ele in pair.into_iter().flatten() {
            let stat = ele.dmg_stat().expect("a reaction joins elements");
            sim.add_mod(i, Mod::stat_const(&format!("scroll-4pc-{}", ele.name()), 900, Some(stat), one_stat(stat, 0.12)).hitlag());
            if blessed {
                sim.add_mod(i, Mod::stat_const(&format!("scroll-4pc-nightsoul-{}", ele.name()), 1200, Some(stat), one_stat(stat, 0.28)).hitlag());
            }
        }
    }
}

const OATH_KEY: &str = "longnightsoath-4pc";

/// Blizzard Strayer: CRIT Rate against a frozen enemy and against one under cryo.
fn cold_crit(sim: &Sim, t: TargetRef) -> Option<f64> {
    if t == TargetRef::Player {
        return None;
    }
    let on = |e| sim.aura_contains(t, e);
    if on(Element::Frozen) { Some(0.4) } else { on(Element::Cryo).then_some(0.2) }
}

/// Unfinished Reverie: tenths of the damage bonus, when a burning enemy was seen last, and when the number may change again.
#[derive(Clone, Default)]
struct Reverie {
    stacks: i32,
    burned: i32,
    next: i32,
}

crate::canon_struct!(Reverie { stacks } time { burned } until { next });

/// Twice a second: a burning enemy within 8 m brings the bonus back, six seconds without one wear it off.
fn look_for_burning(sim: &mut Sim, &c: &usize) {
    let near = sim.circle_on_player(None, 8.0);
    let burning = sim.combat.enemies_within(&near).into_iter().any(|e| sim.burning(e));
    let f = sim.f;
    let r = sim.ext::<Reverie>(c);
    if burning {
        r.burned = f;
    }
    let change = if burning { 1 } else if f - r.burned > 360 { -1 } else { 0 };
    if change != 0 && f >= r.next && (0..=5).contains(&(r.stacks + change)) {
        r.stacks += change;
        r.next = f + 61;
    }
    sim.queue_char_task(c, c, look_for_burning, 30);
}

/// Fruit of Fulfillment: stacks and the frame of the last one gained.
#[derive(Clone, Default)]
struct Fruit {
    stacks: i32,
    last: i32,
}
crate::canon_struct!(Fruit { stacks } time { last });

/// Every six seconds without a new stack take one away.
fn fruit_loses(sim: &mut Sim, c: usize, src: i32) {
    sim.queue_char_task(
        c,
        (c, At(src)),
        |sim, &(c, At(src))| {
            let s = sim.ext::<Fruit>(c);
            if s.last != src {
                return;
            }
            s.stacks -= 1;
            if s.stacks > 0 {
                fruit_loses(sim, c, src);
            }
        },
        360,
    );
}

/// Husk of Opulent Dreams: stacks, the frame of the last one gained and of the last leave.
#[derive(Clone, Default)]
struct Husk {
    stacks: i32,
    last: i32,
    last_swap: i32,
}
crate::canon_struct!(Husk { stacks } time { last, last_swap });

fn husk_gains(sim: &mut Sim, c: usize) {
    let f = sim.f;
    let s = sim.ext::<Husk>(c);
    s.stacks = (s.stacks + 1).min(4);
    s.last = f;
    husk_loses(sim, c, f);
}

/// Every six seconds without a new stack take one away.
fn husk_loses(sim: &mut Sim, c: usize, src: i32) {
    sim.queue_char_task(
        c,
        (c, At(src)),
        |sim, &(c, At(src))| {
            let s = sim.ext::<Husk>(c);
            if s.last != src {
                return;
            }
            s.stacks -= 1;
            if s.stacks > 0 {
                husk_loses(sim, c, src);
            }
        },
        360,
    );
}

/// Off the field a stack comes every three seconds.
fn husk_waits(sim: &mut Sim, c: usize, src: i32) {
    sim.add_task(
        (c, At(src)),
        |sim, &(c, At(src))| {
            if sim.player.active != c && sim.ext::<Husk>(c).last_swap == src {
                husk_waits(sim, c, src);
                husk_gains(sim, c);
            }
        },
        180,
    );
}

/// «Жертвенный нефрит»: прибавка действует; кадр последнего выхода или ухода.
#[derive(Clone, Default)]
struct Jade {
    on: bool,
    last_swap: i32,
}
crate::canon_struct!(Jade { on } time { last_swap });

/// Прибавка приходит через 5 с вне поля и уходит через 10 с на поле.
fn jade_wait(sim: &mut Sim, c: usize, off_field: bool) {
    let src = sim.f;
    sim.ext::<Jade>(c).last_swap = src;
    sim.add_task(
        (c, At(src), off_field),
        |sim, &(c, At(src), off)| {
            if sim.ext::<Jade>(c).last_swap == src && (sim.player.active != c) == off {
                sim.ext::<Jade>(c).on = off;
            }
        },
        if off_field { 5 * 60 } else { 10 * 60 },
    );
}

/// Every ten seconds: a share of the owner's mastery as another stat for 12 s, three tenths of it to the others.
fn mastery_share(sim: &mut Sim, c: usize, key: &'static str, stat: usize, share: f64) {
    let v = share * sim.non_extra_stat(c, st::EM);
    for i in std::iter::once(c).chain((0..sim.chars.len()).filter(|&i| i != c)).collect::<Vec<_>>() {
        let (key, v) = if i == c { (key.to_string(), v) } else { (format!("{key}-{}", sim.chars[c].key), v * 0.3) };
        let amount = stat_fn((stat, v), |_, &(stat, v)| Some(one_stat(stat, v)));
        sim.add_mod(i, Mod::new(&key, 12 * 60, Kind::Stat { stat: Some(stat), extra: true, amount }).hitlag());
    }
    sim.queue_char_task(c, (c, key, stat, share), |sim, &(c, key, stat, share)| mastery_share(sim, c, key, stat, share), 10 * 60);
}

#[derive(Clone, Default)]
struct JadeSpear {
    stacks: i64,
}
crate::canon_struct!(JadeSpear { stacks } time {});

/// Golden Troupe: whether the off-field bonus is on, and when the wearer came back.
#[derive(Clone, Default)]
struct Troupe {
    away: bool,
    came: i32,
}
crate::canon_struct!(Troupe { away } time { came });

/// Marechaussee Hunter: HP changes in a row.
#[derive(Clone, Default)]
struct Hunter {
    stacks: i32,
}
crate::canon_struct!(Hunter { stacks });

/// Stacks of `splendoroftranquilwaters`.
#[derive(Clone, Default)]
struct Splendor {
    skill: i32,
    hp: i32,
}
crate::canon_struct!(Splendor { skill, hp });

/// Flower of Paradise Lost: cores in a row.
#[derive(Clone, Default)]
struct Flower {
    stacks: i32,
}
crate::canon_struct!(Flower { stacks } time {});

/// Crimson Witch: skills used in a row.
#[derive(Clone, Default)]
struct Witch {
    stacks: i64,
}
crate::canon_struct!(Witch { stacks } time {});

/// Stacks of Fragment of Harmonic Whimsy.
#[derive(Clone, Default)]
struct Whimsy {
    stacks: i64,
}
crate::canon_struct!(Whimsy { stacks });
#[derive(Clone, Default)]
struct Spine {
    stacks: i64,
}
#[derive(Clone, Default)]
struct Bough {
    stacks: f64,
}
/// Стаки «Волчьего клыка»: за навык и за взрыв.
#[derive(Clone, Default)]
struct WolfFang {
    stacks: [i64; 2],
}
crate::canon_struct!(Spine { stacks });
crate::canon_struct!(Bough { stacks });
crate::canon_struct!(WolfFang { stacks });

fn fang_tag(t: u8, burst: bool) -> bool {
    if burst { t == tag::ELEMENTAL_BURST } else { t == tag::ELEMENTAL_ART || t == tag::ELEMENTAL_ART_HOLD }
}

/// Сет `epochaladvent` (4): искры и кадр последнего пополнения.
#[derive(Clone, Default)]
struct Epochal {
    spark: i64,
    src: i32,
}

crate::canon_struct!(Epochal { spark } time { src });

pub fn new_set(sim: &mut Sim, c: usize, key: &str, count: i64, _params: BTreeMap<String, i64>) -> SimResult<()> {
    let ck = sim.chars[c].key.clone();
    match key {
        "disenchantmentindeepshadow" | "deepshadow" => {
            if count < 2 {
                return Ok(());
            }
            let mut m2 = zero_stats();
            m2[st::ATKP] = num(0.18);
            sim.add_mod(c, Mod::stat_const("disenchantment-2pc", -1, Some(st::ATKP), m2));
            if count < 4 {
                return Ok(());
            }
            sim.add_mod(
                c,
                Mod::react("disenchantment-4pc-dmg", -1, (), |_, ai, _| match ai.attack_tag {
                    tag::SUPERCONDUCT => num(0.8),
                    tag::DIRECT_STELLAR_CONDUCT => num(0.4),
                    _ => num(0.0),
                }),
            );
            let mut cr = zero_stats();
            cr[st::CR] = num(0.16);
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
        "epochaladvent" => {
            if count < 2 {
                return Ok(());
            }
            let mut m = zero_stats();
            m[st::ATKP] = num(0.18);
            sim.add_mod(c, Mod::stat_const("epochal-2pc", -1, Some(st::ATKP), m));
            if count < 4 {
                return Ok(());
            }
            sim.ext::<Epochal>(c);
            sim.add_mod(
                c,
                Mod::attack("epochal-4pc", -1, c, |sim, atk, _, &c| {
                    if atk.info.element != Element::Cryo || sim.ext_ref::<Epochal>(c).is_none_or(|e| e.spark == 0) {
                        return None;
                    }
                    let mut m = zero_stats();
                    m[st::CR] = if tag::is_stellar(atk.info.attack_tag) { num(0.4) } else { num(0.2) };
                    Some(m)
                }),
            );
            fn tick(sim: &mut Sim, c: usize) {
                let src = sim.f;
                sim.ext::<Epochal>(c).src = src;
                queue(sim, c, src);
            }
            fn queue(sim: &mut Sim, c: usize, src: i32) {
                sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| lose(sim, c, src), 3 * 60);
            }
            // искра уходит раз в 3 с, пока носитель на поле; новое действие начинает отсчёт заново
            fn lose(sim: &mut Sim, c: usize, src: i32) {
                if sim.player.active != c || sim.ext::<Epochal>(c).src != src {
                    return;
                }
                let e = sim.ext::<Epochal>(c);
                e.spark -= 1;
                if e.spark > 0 {
                    queue(sim, c, src);
                }
            }
            let k = format!("epochal-4pc-{ck}");
            for ev in [Ev::Skill, Ev::Burst, Ev::Attack] {
                sim.subscribe(ev, &k, c, |sim, _, &c| {
                    if sim.player.active == c {
                        let e = sim.ext::<Epochal>(c);
                        e.spark = (e.spark + 1).min(2);
                        tick(sim, c);
                    }
                });
            }
            sim.subscribe(Ev::CharacterSwap, &k, c, |sim, a, &c| {
                let Args::Swap { next, .. } = a else { return };
                if *next == c && sim.ext::<Epochal>(c).spark > 0 {
                    tick(sim, c);
                }
            });
        }
        "adaycarvedfromrisingwinds" => {
            if count < 2 {
                return Ok(());
            }
            let mut m = zero_stats();
            m[st::ATKP] = num(0.18);
            sim.add_mod(c, Mod::stat_const("a-day-carved-from-rising-winds-2pc", -1, Some(st::ATKP), m));
            if count < 4 {
                return Ok(());
            }
            sim.subscribe(Ev::EnemyDamage, &format!("a-day-carved-from-rising-winds-4pc-{ck}"), c, |sim, a, &c| {
                let Args::Damage { target: TargetRef::Enemy(_), atk, .. } = a else { return };
                use tag::*;
                if atk.info.actor != c || !matches!(atk.info.attack_tag, NORMAL | EXTRA | ELEMENTAL_ART | ELEMENTAL_ART_HOLD | ELEMENTAL_BURST) {
                    return;
                }
                let mut m = zero_stats();
                m[st::ATKP] = num(0.25);
                sim.add_mod(c, Mod::stat_const("blessing-of-pastoral-winds", 6 * 60, Some(st::ATKP), m).hitlag());
                if sim.chars[c].is_hexerei {
                    let mut m = zero_stats();
                    m[st::CR] = num(0.2);
                    sim.add_mod(c, Mod::stat_const("resolve-of-pastoral-winds", 6 * 60, Some(st::CR), m).hitlag());
                }
            });
        }
        "noblesseoblige" => {
            if count >= 2 {
                let burst = Mod::attack("nob-2pc", -1, (), |_, atk, _, _| {
                    let mut m = zero_stats();
                    m[st::DMGP] = num(0.20);
                    (atk.info.attack_tag == tag::ELEMENTAL_BURST).then_some(m)
                });
                sim.add_mod(c, burst);
            }
            if count >= 4 {
                // the burst of some characters does not get the bonus it calls: gcsim gives it to them a frame later
                sim.subscribe(Ev::Burst, &format!("nob-4pc-{ck}"), c, |sim, _, &c| {
                    if sim.player.active != c {
                        return;
                    }
                    let mut m = zero_stats();
                    m[st::ATKP] = num(0.2);
                    for i in 0..sim.chars.len() {
                        let late = (i == c && matches!(sim.chars[c].key.as_str(), "luminecryo" | "ganyu" | "beidou" | "ningguang" | "sayu")) as i32;
                        sim.queue_char_task(i, (i, m), |sim, &(i, m)| sim.add_mod(i, Mod::stat_const("nob-4pc", 720, Some(st::ATKP), m).hitlag()), late);
                    }
                });
            }
        }
        "viridescentvenerer" => {
            if count >= 2 {
                let mut m = zero_stats();
                m[st::ANEMOP] = num(0.15);
                sim.add_mod(c, Mod::stat_const("vv-2pc", -1, Some(st::ANEMOP), m));
            }
            if count < 4 {
                return Ok(());
            }
            use tag::*;
            sim.add_mod(
                c,
                Mod::react("vv-4pc", -1, (), |_, ai, _| match ai.attack_tag {
                    _ if ai.amped || ai.catalyzed => num(0.0),
                    SWIRL_CRYO | SWIRL_ELECTRO | SWIRL_HYDRO | SWIRL_PYRO => num(0.6),
                    DIRECT_STELLAR_SWIRL | REACTION_STELLAR_SWIRL => num(0.2),
                    _ => num(0.0),
                }),
            );
            fn shred(sim: &mut Sim, e: usize, ele: Element) {
                sim.enemy_add_resist_mod(e, &format!("vv{}", ele.name()), 10 * 60, true, ele, -0.4);
            }
            for (ev, ele) in [
                (Ev::SwirlCryo, Element::Cryo),
                (Ev::StellarSwirl, Element::Cryo),
                (Ev::SwirlElectro, Element::Electro),
                (Ev::SwirlHydro, Element::Hydro),
                (Ev::SwirlPyro, Element::Pyro),
            ] {
                sim.subscribe(ev, &format!("vv-4pc-{ck}"), (c, ele), |sim, a, &(c, ele)| {
                    let Args::Hit { target: TargetRef::Enemy(e), atk } = a else { return };
                    if atk.info.actor == c && sim.player.active == c {
                        shred(sim, *e, ele);
                    }
                });
            }
            sim.subscribe(Ev::EnemyDamage, &format!("vv-4pc-secondary-{ck}"), c, |sim, a, &c| {
                let Args::Damage { target: TargetRef::Enemy(e), atk, .. } = a else { return };
                if atk.info.actor == c && sim.player.active == c && matches!(atk.info.attack_tag, SWIRL_CRYO | SWIRL_ELECTRO | SWIRL_HYDRO | SWIRL_PYRO) {
                    shred(sim, *e, atk.info.element);
                }
            });
        }
        "celestialgift" => {
            // четыре предмета — в init_sets: им нужен весь отряд
            if count >= 2 {
                let mut m = zero_stats();
                m[st::ER] = num(0.2);
                sim.add_mod(c, Mod::stat_const("celestialgift-2pc", -1, Some(st::ER), m));
            }
        }
        // лунные сеты — в init_sets: им нужен весь отряд
        "nightoftheskysunveiling" | "aubadeofmorningstarandmoon" | "silkenmoonsserenade" => {}
        "wandererstroupe" => {
            if count >= 2 {
                sim.add_mod(c, Mod::stat_const("wt-2pc", -1, Some(st::EM), one_stat(st::EM, 80.0)));
            }
            if count >= 4 && matches!(sim.chars[c].weapon.class, WeaponClass::Catalyst | WeaponClass::Bow) {
                sim.add_mod(
                    c,
                    Mod::attack("wt-4pc", -1, (), |_, atk, _, _| (atk.info.attack_tag == tag::EXTRA).then(|| one_stat(st::DMGP, 0.35))),
                );
            }
        }
        "deepwoodmemories" => {
            if count >= 2 {
                sim.add_mod(c, Mod::stat_const("dm-2pc", -1, Some(st::DENDROP), one_stat(st::DENDROP, 0.15)));
            }
            if count >= 4 {
                sim.subscribe(Ev::EnemyDamage, &format!("dm-4pc-{ck}"), c, |sim, a, &c| {
                    let Args::Damage { target: TargetRef::Enemy(i), atk, .. } = a else { return };
                    if atk.info.actor == c && (is_skill(atk.info.attack_tag) || atk.info.attack_tag == tag::ELEMENTAL_BURST) {
                        sim.enemy_add_resist_mod(*i, "dm-4pc", 8 * 60, true, Element::Dendro, -0.3);
                    }
                });
            }
        }
        "gildeddreams" => {
            if count >= 2 {
                sim.add_mod(c, Mod::stat_const("gd-2pc", -1, Some(st::EM), one_stat(st::EM, 80.0)));
            }
            if count >= 4 {
                subscribe_reactions(sim, &format!("gd-4pc-{ck}"), c, |sim, a, &c| {
                    const ICD: &str = "gd-4pc-icd";
                    if !reacted_by(a, c) || sim.status_active(c, ICD) {
                        return;
                    }
                    sim.add_status(c, ICD, 8 * 60, true);
                    let same = sim.chars.iter().filter(|x| x.element == sim.chars[c].element).count() - 1;
                    let other = sim.chars.len() - 1 - same;
                    let mut m = one_stat(st::EM, 50.0 * other as f64);
                    m[st::ATKP] = num(0.14 * same as f64);
                    sim.add_mod(c, Mod::stat_const("gd-4pc", 8 * 60, None, m).hitlag());
                });
            }
        }
        "flowerofparadiselost" => {
            /// Bonus to the damage of cores, by a quarter with every stack.
            fn bonus(ai: &AttackInfo, k: f64) -> Num {
                match ai.attack_tag {
                    tag::BLOOM | tag::HYPERBLOOM | tag::BURGEON => num(0.4 * k),
                    tag::DIRECT_LUNAR_BLOOM => num(0.1 * k),
                    _ => num(0.0),
                }
            }
            if count >= 2 {
                sim.add_mod(c, Mod::stat_const("flower-2pc", -1, Some(st::EM), one_stat(st::EM, 80.0)));
            }
            if count >= 4 {
                sim.add_mod(c, Mod::react("flower-4pc", -1, (), |_, ai, _| bonus(ai, 1.0)));
                for ev in [Ev::Bloom, Ev::Hyperbloom, Ev::Burgeon, Ev::LunarBloom] {
                    sim.subscribe(ev, &format!("flower-4pc-{ck}"), c, |sim, a, &c| {
                        const ICD: &str = "flower-4pc-icd";
                        const BUFF: &str = "flower-4pc-buff";
                        if !reacted_by(a, c) || sim.status_active(c, ICD) {
                            return;
                        }
                        sim.add_status(c, ICD, 60, true);
                        let on = sim.status_active(c, BUFF);
                        let s = sim.ext::<Flower>(c);
                        s.stacks = if on { (s.stacks + 1).min(4) } else { 1 };
                        let k = s.stacks as f64 * 0.25;
                        sim.add_mod(c, Mod::react(BUFF, 10 * 60, k, |_, ai, &k| bonus(ai, k)).hitlag());
                    });
                }
            }
        }
        "gladiatorsfinale" => {
            if count >= 2 {
                sim.add_mod(c, Mod::stat_const("glad-2pc", -1, Some(st::ATKP), one_stat(st::ATKP, 0.18)));
            }
            if count >= 4 && !matches!(sim.chars[c].weapon.class, WeaponClass::Catalyst | WeaponClass::Bow) {
                let m = Mod::attack("glad-4pc", -1, (), |_, atk, _, _| (atk.info.attack_tag == tag::NORMAL).then(|| one_stat(st::DMGP, 0.35)));
                sim.add_mod(c, m);
            }
        }
        "scrolloftheheroofcindercity" => {
            if count >= 2 {
                sim.subscribe(Ev::NightsoulBurst, &format!("scroll-2pc-{ck}"), c, |sim, _, &c| sim.add_energy(c, "scroll-2pc", 6.0));
            }
            if count >= 4 {
                let own = sim.chars[c].element;
                for (ev, pair) in SCROLL_REACTIONS {
                    if !pair.contains(&Some(own)) {
                        continue;
                    }
                    let on_core = matches!(ev, Ev::Hyperbloom | Ev::Burgeon);
                    sim.subscribe(ev, &format!("scroll-4pc-{ck}"), (c, pair, on_core), |sim, a, &(c, pair, on_core)| {
                        let Args::Hit { target, .. } = *a else { return };
                        let kind = if on_core { TargetKind::Gadget } else { TargetKind::Enemy };
                        if target.kind() == kind && reacted_by(a, c) {
                            scroll_buffs(sim, c, pair);
                        }
                    });
                }
            }
        }
        "finaleofthedeepgalleries" => {
            if count >= 2 {
                sim.add_mod(c, Mod::stat_const("deep-galleries-2pc", -1, Some(st::CRYOP), one_stat(st::CRYOP, 0.15)));
            }
            if count >= 4 {
                // without energy normal attacks and bursts are stronger, but each of them silences the other for a while
                const NO_NORMAL: &str = "deep-galleries-4pc-normal-debuff";
                const NO_BURST: &str = "deep-galleries-4pc-burst-debuff";
                let m = Mod::attack("deep-galleries-4pc", -1, c, |sim, atk, _, &c| {
                    let silenced = match atk.info.attack_tag {
                        tag::NORMAL => NO_NORMAL,
                        tag::ELEMENTAL_BURST => NO_BURST,
                        _ => return None,
                    };
                    (sim.chars[c].energy == 0.0 && !sim.status_active(c, silenced)).then(|| one_stat(st::DMGP, 0.6))
                });
                sim.add_mod(c, m);
                sim.subscribe(Ev::EnemyDamage, &format!("deep-galleries-4pc-{ck}"), c, |sim, a, &c| {
                    let Args::Damage { atk, .. } = a else { return };
                    match atk.info.attack_tag {
                        tag::NORMAL if atk.info.actor == c => sim.add_status(c, NO_BURST, 360, true),
                        tag::ELEMENTAL_BURST if atk.info.actor == c => sim.add_status(c, NO_NORMAL, 360, true),
                        _ => {}
                    }
                });
            }
        }
        "longnightsoath" => {
            if count >= 2 {
                sim.add_mod(c, Mod::attack("longnightsoath-2pc", -1, (), |_, ae, _, _| (ae.info.attack_tag == tag::PLUNGE).then(|| one_stat(st::DMGP, 0.25))));
            }
            if count >= 4 {
                sim.subscribe(Ev::EnemyDamage, &format!("longnightsoath-4pc-{}", sim.chars[c].key), c, |sim, a, &c| {
                    let Args::Damage { atk, .. } = a else { return };
                    if atk.info.actor != c || sim.player.active != c {
                        return;
                    }
                    let (icd, n) = match atk.info.attack_tag {
                        tag::PLUNGE => ("longnightsoath-icd-plunge", 1),
                        tag::EXTRA => ("longnightsoath-icd-charge", 2),
                        tag::ELEMENTAL_ART | tag::ELEMENTAL_ART_HOLD => ("longnightsoath-icd-skill", 2),
                        _ => return,
                    };
                    if sim.status_active(c, icd) {
                        return;
                    }
                    sim.add_status(c, icd, 60, true);
                    (0..n).for_each(|_| add_stack(sim, c, OATH_KEY, 5, 360));
                });
                let m = Mod::attack(OATH_KEY, -1, c, |sim, ae, _, &c| {
                    (ae.info.attack_tag == tag::PLUNGE).then(|| one_stat(st::DMGP, 0.15 * stacks(sim, c, OATH_KEY) as f64))
                });
                sim.add_mod(c, m);
            }
        }
        "blizzardstrayer" => {
            if count >= 2 {
                sim.add_mod(c, Mod::stat_const("bs-2pc", -1, Some(st::CRYOP), one_stat(st::CRYOP, 0.15)));
            }
            if count >= 4 {
                sim.add_mod(c, Mod::attack("bs-4pc", -1, (), |sim, _, t, _| cold_crit(sim, t).map(|cr| one_stat(st::CR, cr))));
                // the special reactions do not ask for the bonuses of an attack
                sim.subscribe(Ev::SpecialReactionAttack, &format!("bs-4pc-lunarcharge-{}", sim.chars[c].key), c, |sim, a, &c| {
                    let Args::Hit { target: t @ TargetRef::Enemy(_), atk } = a else { return };
                    if atk.info.actor == c {
                        atk.snapshot.stats[st::CR] += cold_crit(sim, *t).unwrap_or(0.0);
                    }
                });
            }
        }
        "unfinishedreverie" => {
            if count >= 2 {
                sim.add_mod(c, Mod::stat_const("unfinishedreverie-2pc", -1, Some(st::ATKP), one_stat(st::ATKP, 0.18)));
            }
            if count >= 4 {
                *sim.ext::<Reverie>(c) = Reverie { stacks: 5, burned: -1, next: 0 };
                let m = Mod::stat("unfinishedreverie-4pc", -1, None, c, |sim, &c| {
                    Some(one_stat(st::DMGP, 0.1 * sim.ext_ref::<Reverie>(c).map_or(0, |r| r.stacks) as f64))
                });
                sim.add_mod(c, m);
                sim.queue_char_task(c, c, look_for_burning, 30);
            }
        }
        "obsidiancodex" => {
            if count >= 2 {
                let m = Mod::stat("obsidiancodex-2pc", -1, None, c, |sim, &c| {
                    (sim.blessed(c) && sim.player.active == c).then(|| one_stat(st::DMGP, 0.15))
                });
                sim.add_mod(c, m);
            }
            if count >= 4 {
                sim.subscribe(Ev::NightsoulConsume, &format!("obsidiancodex-4pc-{ck}"), c, |sim, a, &c| {
                    const ICD: &str = "obsidiancodex-4pc-icd";
                    let Args::Nightsoul { char, amount } = *a else { return };
                    if char != c || sim.player.active != c || sim.status_active(c, ICD) {
                        return;
                    }
                    let spent = &mut sim.ext::<Codex>(c).spent;
                    *spent += amount;
                    if *spent < 1.0 {
                        return;
                    }
                    *spent = 0.0;
                    sim.add_status(c, ICD, 60, true);
                    sim.add_mod(c, Mod::stat_const("obsidiancodex-4pc", 360, None, one_stat(st::CR, 0.4)).hitlag());
                });
            }
        }
        "fragmentofharmonicwhimsy" => {
            if count >= 2 {
                sim.add_mod(c, Mod::stat_const("fragmentofharmonicwhimsy-2pc", -1, Some(st::ATKP), one_stat(st::ATKP, 0.18)));
            }
            if count >= 4 {
                sim.subscribe(Ev::HpDebt, &format!("fragmentofharmonicwhimsy-{ck}"), c, |sim, a, &c| {
                    const BUFF: &str = "fragmentofharmonicwhimsy-4pc";
                    if !matches!(a, Args::Debt { char, changed: true, .. } if *char == c) {
                        return;
                    }
                    let on = sim.status_active(c, BUFF);
                    let s = sim.ext::<Whimsy>(c);
                    s.stacks = if on { (s.stacks + 1).min(3) } else { 1 };
                    let m = one_stat(st::DMGP, 0.18 * s.stacks as f64);
                    sim.add_mod(c, Mod::stat_const(BUFF, 360, None, m).hitlag());
                });
            }
        }
        "heartofdepth" => {
            if count >= 2 {
                sim.add_mod(c, Mod::stat_const("hod-2pc", -1, Some(st::HYDROP), one_stat(st::HYDROP, 0.15)));
            }
            if count >= 4 {
                sim.subscribe(Ev::Skill, &format!("hod-4pc-{ck}"), c, |sim, _, &c| {
                    if sim.player.active == c {
                        let m = Mod::attack("hod-4pc", 900, (), |_, atk, _, _| {
                            matches!(atk.info.attack_tag, tag::NORMAL | tag::EXTRA).then(|| one_stat(st::DMGP, 0.3))
                        });
                        sim.add_mod(c, m.hitlag());
                    }
                });
            }
        }
        "archaicpetra" => {
            fn archaic(sim: &mut Sim, stat: usize) {
                for i in 0..sim.chars.len() {
                    sim.add_mod(i, Mod::stat_const("archaic-4pc", 600, None, one_stat(stat, 0.35)).hitlag());
                }
            }
            if count >= 2 {
                sim.add_mod(c, Mod::stat_const("archaic-2pc", -1, Some(st::GEOP), one_stat(st::GEOP, 0.15)));
            }
            if count >= 4 {
                sim.subscribe(Ev::Shielded, &format!("archaic-4pc-{ck}"), c, |sim, a, &c| {
                    let Args::Shield(s) = a else { return };
                    let Some(stat) = s.ele.dmg_stat().filter(|_| sim.player.active == c && s.typ == ShieldType::Crystallize) else { return };
                    archaic(sim, stat);
                });
                sim.subscribe(Ev::LunarCrystallize, &format!("archaic-4pc-{ck}"), c, |sim, _, &c| {
                    if sim.player.active == c {
                        archaic(sim, st::HYDROP);
                    }
                });
            }
        }
        "huskofopulentdreams" => {
            if count >= 2 {
                sim.add_mod(c, Mod::stat_const("husk-2pc", -1, Some(st::DEFP), one_stat(st::DEFP, 0.30)));
            }
            if count >= 4 {
                sim.ext::<Husk>(c).last_swap = -1;
                sim.subscribe(Ev::CharacterSwap, &format!("husk-4pc-off-field-gain-{ck}"), c, |sim, a, &c| {
                    if matches!(a, Args::Swap { prev, .. } if *prev == c) {
                        let f = sim.f;
                        sim.ext::<Husk>(c).last_swap = f;
                        husk_waits(sim, c, f);
                    }
                });
                sim.subscribe(Ev::EnemyDamage, &format!("husk-4pc-{ck}"), c, |sim, a, &c| {
                    const ICD: &str = "husk-4pc-stack-gain-icd";
                    let Args::Damage { atk, .. } = a else { return };
                    if sim.player.active != c || atk.info.actor != c || atk.info.element != Element::Geo || sim.status_active(c, ICD) {
                        return;
                    }
                    sim.add_status(c, ICD, 18, true);
                    husk_gains(sim, c);
                });
                sim.add_mod(
                    c,
                    Mod::stat("husk-4pc", -1, None, c, |sim, &c| {
                        let bonus = 0.06 * sim.ext_ref::<Husk>(c).map_or(0, |s| s.stacks) as f64;
                        let mut m = one_stat(st::DEFP, bonus);
                        m[st::GEOP] = num(bonus);
                        Some(m)
                    }),
                );
            }
        }
        "emblemofseveredfate" => {
            if count >= 2 {
                sim.add_mod(c, Mod::stat_const("emblem-2pc", -1, Some(st::ER), one_stat(st::ER, 0.2)));
            }
            if count >= 4 {
                let burst = Mod::attack("emblem-4pc", -1, c, |sim, atk, _, &c| {
                    (atk.info.attack_tag == tag::ELEMENTAL_BURST).then(|| one_stat(st::DMGP, (0.25 * sim.non_extra_stat(c, st::ER)).min(num(0.75))))
                });
                sim.add_mod(c, burst);
            }
        }
        "goldentroupe" => {
            if count >= 2 {
                sim.add_mod(c, Mod::attack("troupe-2pc", -1, (), |_, atk, _, _| is_skill(atk.info.attack_tag).then(|| one_stat(st::DMGP, 0.2))));
            }
            if count >= 4 {
                // twice as strong off the field and for two seconds after coming back
                sim.subscribe(Ev::CharacterSwap, &format!("troupe-4pc-{ck}"), c, |sim, a, &c| {
                    let Args::Swap { prev, next } = a else { return };
                    let f = sim.f;
                    let s = sim.ext::<Troupe>(c);
                    if *prev == c {
                        s.came = -1;
                        s.away = true;
                    } else if *next == c {
                        s.came = f;
                        let fade = |sim: &mut Sim, &(c, src): &(usize, At)| {
                            if sim.ext::<Troupe>(c).came == src.0 && sim.player.active == c {
                                sim.ext::<Troupe>(c).away = false;
                            }
                        };
                        sim.add_task((c, At(f)), fade, 120);
                    }
                });
                let skill = Mod::attack("troupe-4pc", -1, c, |sim, atk, _, &c| {
                    let away = sim.ext_ref::<Troupe>(c).is_some_and(|s| s.away);
                    is_skill(atk.info.attack_tag).then(|| one_stat(st::DMGP, if away { 0.5 } else { 0.25 }))
                });
                sim.add_mod(c, skill);
            }
        }
        "marechausseehunter" => {
            if count >= 2 {
                sim.add_mod(c, Mod::attack("mh-2pc", -1, (), |_, atk, _, _| matches!(atk.info.attack_tag, tag::NORMAL | tag::EXTRA).then(|| one_stat(st::DMGP, 0.15))));
            }
            if count >= 4 {
                const KEY: &str = "mh-4pc";
                for ev in [Ev::PlayerHpDrain, Ev::Heal] {
                    sim.subscribe(ev, &format!("{KEY}-{ck}"), c, |sim, a, &c| {
                        if whose_hp_changed(a) != Some(c) || sim.player.active != c {
                            return;
                        }
                        let on = sim.status_active(c, KEY);
                        let n = &mut sim.ext::<Hunter>(c).stacks;
                        *n = if on { (*n + 1).min(3) } else { 1 };
                        let cr = 0.12 * *n as f64;
                        sim.add_stat_mod(c, Mod::stat_const(KEY, 300, Some(st::CR), one_stat(st::CR, cr)).hitlag());
                    });
                }
            }
        }
        "shimenawasreminiscence" => {
            if count >= 2 {
                sim.add_stat_mod(c, Mod::stat_const("shim-2pc", -1, Some(st::ATKP), one_stat(st::ATKP, 0.18)));
            }
            if count >= 4 {
                // a skill at 15 energy and more spends it on normal, charged and plunge damage
                sim.subscribe(Ev::Skill, &format!("shim-4pc-{ck}"), c, |sim, _, &c| {
                    const ICD: &str = "shim-4pc-icd";
                    if sim.player.active != c || sim.chars[c].energy < 15.0 || sim.status_active(c, ICD) {
                        return;
                    }
                    sim.add_status(c, ICD, 600, true);
                    sim.add_task(c, |sim, &c| sim.add_energy(c, "shim-4pc", -15.0), 10);
                    let m = Mod::attack("shim-4pc", 600, (), |_, atk, _, _| {
                        matches!(atk.info.attack_tag, tag::NORMAL | tag::EXTRA | tag::PLUNGE).then(|| one_stat(st::DMGP, 0.5))
                    });
                    sim.add_mod(c, m.hitlag());
                });
            }
        }
        "crimsonwitchofflames" => {
            if count >= 2 {
                sim.add_mod(c, Mod::stat_const("crimson-2pc", -1, Some(st::PYROP), one_stat(st::PYROP, 0.15)));
            }
            if count >= 4 {
                const STACKS: &str = "crimson-4pc-stacks";
                sim.subscribe(Ev::Skill, &format!("{ck}-cw-4pc"), c, |sim, _, &c| {
                    if sim.player.active != c {
                        return;
                    }
                    let on = sim.status_active(c, STACKS);
                    let s = sim.ext::<Witch>(c);
                    s.stacks = if on { (s.stacks + 1).min(3) } else { 1 };
                    let m = one_stat(st::PYROP, 0.15 * 0.5 * s.stacks as f64);
                    sim.add_mod(c, Mod::stat_const(STACKS, 10 * 60, Some(st::PYROP), m).hitlag());
                });
                let react = Mod::react("crimson-4pc", -1, (), |_, ai, _| match ai.attack_tag {
                    tag::OVERLOAD | tag::BURNING | tag::BURGEON => num(0.4),
                    _ => num(if ai.amped { 0.15 } else { 0.0 }),
                });
                sim.add_mod(c, react);
            }
        }
        "scarletproof" => {
            if count >= 2 {
                sim.add_mod(c, Mod::stat_const("scarlet-proof-2pc", -1, Some(st::ATKP), one_stat(st::ATKP, 0.18)));
            }
            if count >= 4 {
                sim.subscribe(Ev::StellarSwirl, &format!("scarlet-proof-4pc-{ck}"), c, |sim, a, &c| {
                    let Args::Hit { atk, .. } = a else { return };
                    if atk.info.actor != c {
                        return;
                    }
                    sim.add_mod(c, Mod::stat_const("scarlet-proof-4pc-cr", 10 * 60, Some(st::CR), one_stat(st::CR, 0.16)).hitlag());
                    let bonus = Mod::react("scarlet-proof-4pc-dmg", 10 * 60, (), |_, ai, _| match ai.attack_tag {
                        tag::REACTION_STELLAR_SWIRL | tag::DIRECT_STELLAR_SWIRL => num(0.4),
                        _ => num(0.0),
                    });
                    sim.add_mod(c, bonus.hitlag());
                });
            }
        }
        "instructor" => {
            if count >= 2 {
                sim.add_mod(c, Mod::stat_const("instructor-2pc", -1, Some(st::EM), one_stat(st::EM, 80.0)));
            }
            if count >= 4 {
                // any reaction, but only while the wearer is on the field
                subscribe_reactions(sim, &format!("instructor-4pc-{ck}"), c, |sim, a, &c| {
                    let Args::Hit { atk, .. } = a else { return };
                    if atk.info.actor == c && sim.player.active == c {
                        for i in 0..sim.chars.len() {
                            sim.add_mod(i, Mod::stat_const("instructor-4pc", 8 * 60, Some(st::EM), one_stat(st::EM, 120.0)).hitlag());
                        }
                    }
                });
            }
        }
        "paleflame" => {
            if count >= 2 {
                sim.add_mod(c, Mod::stat_const("pf-2pc", -1, Some(st::PHYP), one_stat(st::PHYP, 0.25)));
            }
            if count >= 4 {
                sim.subscribe(Ev::EnemyDamage, &format!("pf4-{ck}"), c, |sim, a, &c| {
                    const KEY: &str = "pf-4pc";
                    const ICD: &str = "pf-4pc-icd";
                    let Args::Damage { atk, .. } = a else { return };
                    if atk.info.actor != c || sim.player.active != c || !is_skill(atk.info.attack_tag) || sim.status_active(c, ICD) {
                        return;
                    }
                    // the second hit in a row brings the second stack
                    let two = sim.status_active(c, KEY);
                    let mut m = one_stat(st::ATKP, if two { 0.18 } else { 0.09 });
                    if two {
                        m[st::PHYP] = num(0.25);
                    }
                    sim.add_status(c, ICD, 18, true);
                    sim.add_mod(c, Mod::stat_const(KEY, 420, None, m).hitlag());
                });
            }
        }
        "tenacityofthemillelith" | "tom" => {
            if count >= 2 {
                let mut m = zero_stats();
                m[st::HPP] = num(0.20);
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
                    m[st::ATKP] = num(0.2);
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
            m[st::ATKP] = num(0.18);
            sim.add_mod(c, Mod::stat_const("furnace-2pc", -1, Some(st::ATKP), m));
            if count < 4 {
                return Ok(());
            }
            fn add_buffs(sim: &mut Sim, c: usize) {
                let mut m = zero_stats();
                m[st::ATKP] = num(0.12);
                sim.add_mod(c, Mod::stat_const("furnace-4pc-atk", 12 * 60, Some(st::ATKP), m).hitlag());
                for i in 0..sim.chars.len() {
                    let b = Mod::react("furnace-4pc-react", 12 * 60, (), |_, ai, _| if tag::is_stellar(ai.attack_tag) { num(0.50) } else { num(0.0) });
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
    weapons::init(sim, c)?;
    match sim.chars[c].weapon.key.as_str() {
        "sacrificialjade" if sim.player.active != c => jade_wait(sim, c, true),
        "wanderingevenstar" => mastery_share(sim, c, "wanderingevenstar", st::ATK, 0.18 + 0.06 * sim.chars[c].weapon.refine as f64),
        "xiphosmoonlight" => mastery_share(sim, c, "xiphos", st::ER, 0.00027 + 0.00009 * sim.chars[c].weapon.refine as f64),
        "fracturedhalo" => {
            let k = 0.3 + 0.1 * sim.chars[c].weapon.refine as f64;
            for i in 0..sim.chars.len() {
                let m = Mod::react("fractured-halo-lunar", -1, (c, k), |sim, ai, &(c, k)| {
                    let charged = matches!(ai.attack_tag, tag::DIRECT_LUNAR_CHARGED | tag::REACTION_LUNAR_CHARGE);
                    num(if charged && sim.status_active(c, "fractured-halo-edict") { k } else { 0.0 })
                });
                sim.add_mod(i, m);
            }
        }
        _ => {}
    }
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
        m[st::EM] = num((48.0 + r * 16.0) * same.min(3) as f64);
        m[st::ATKP] = num((0.09 + r * 0.03) * different.min(3) as f64);
        sim.add_mod(c, Mod::stat_const("jade-vista", -1, None, m));
    }
    if sim.chars[c].weapon.key == "balladofthefjords" {
        let different = sim.chars.iter().enumerate().filter(|&(i, x)| !sim.chars[..i].iter().any(|y| y.element == x.element)).count();
        if different >= 3 {
            let em = 90.0 + 30.0 * sim.chars[c].weapon.refine as f64;
            sim.add_mod(c, Mod::stat_const("balladofthefjords", -1, Some(st::EM), one_stat(st::EM, em)));
        }
    }
    Ok(())
}

pub fn init_sets(sim: &mut Sim, c: usize) -> SimResult<()> {
    if sim.chars[c].sets.get("celestialgift").is_some_and(|&n| n >= 4) && sim.chars[c].is_hexerei {
        init_celestial_gift(sim, c);
    }
    for (k, n) in sim.chars[c].sets.clone() {
        match k.as_str() {
            "nightoftheskysunveiling" => init_night(sim, c, n),
            "aubadeofmorningstarandmoon" => init_aubade(sim, c, n),
            "silkenmoonsserenade" => init_silken_moon(sim, c, n),
            "goldentroupe" if n >= 4 => {
                let away = sim.player.active != c;
                sim.ext::<Troupe>(c).away = away;
            }
            "huskofopulentdreams" if n >= 4 && sim.player.active != c => husk_waits(sim, c, -1),
            _ => {}
        }
    }
    Ok(())
}

/// A bonus to one stat.
/// The character whose HP has really changed: healing at full HP does not count.
fn whose_hp_changed(a: &Args<'_>) -> Option<usize> {
    match *a {
        Args::Drain { char, ref share, .. } if **share > 0.0 => Some(char),
        Args::Heal { to, gained, .. } if gained > crate::sim::health::ROUNDING => Some(to),
        _ => None,
    }
}

pub fn one_stat(k: usize, v: impl Into<crate::num::Num>) -> Stats {
    let mut m = zero_stats();
    m[k] = v.into();
    m
}

fn is_skill(t: u8) -> bool {
    t == tag::ELEMENTAL_ART || t == tag::ELEMENTAL_ART_HOLD
}

/// Лунные реакции отряда сильнее на 10 %, пока у кого-то действует `key`.
fn lunar_while(sim: &mut Sim, name: &str, key: &'static str) {
    for i in 0..sim.chars.len() {
        let m = Mod::react(name, -1, key.to_string(), |sim, ai, key| {
            if tag::is_lunar(ai.attack_tag) && (0..sim.chars.len()).any(|i| sim.status_active(i, key)) { num(0.1) } else { num(0.0) }
        });
        sim.add_mod(i, m);
    }
}

fn init_night(sim: &mut Sim, c: usize, n: i64) {
    const CR: &str = "gleaming-moon-intent-cr";
    if n >= 2 {
        sim.add_mod(c, Mod::stat_const("skys-unveiling-2pc", -1, Some(st::EM), one_stat(st::EM, 80.0)));
    }
    if n < 4 {
        return;
    }
    let cr = [0.0, 0.15, 0.30][sim.moonsign_level().min(2) as usize];
    let key = format!("skys-unveiling-4pc-lc-{}", sim.chars[c].key);
    for ev in [Ev::LunarCrystallize, Ev::LunarCharged, Ev::LunarBloom] {
        sim.subscribe(ev, &key, (c, cr), |sim, a, &(c, cr)| {
            let Args::Hit { target: TargetRef::Enemy(_), .. } = a else { return };
            if sim.player.active == c {
                sim.add_mod(c, Mod::stat_const(CR, 4 * 60, Some(st::CR), one_stat(st::CR, cr)));
            }
        });
    }
    lunar_while(sim, "gleaming-moon-intent-reaction", CR);
}

fn init_aubade(sim: &mut Sim, c: usize, n: i64) {
    const ON: &str = "aubade-4pc-onfield";
    if n >= 2 {
        sim.add_mod(c, Mod::stat_const("aubade-2pc", -1, Some(st::EM), one_stat(st::EM, 80.0)));
    }
    if n < 4 {
        return;
    }
    let buff = if sim.moonsign_level() >= 2 { 0.2 + 0.4 } else { 0.2 };
    sim.subscribe(Ev::CharacterSwap, &format!("aubade-4pc-{}", sim.chars[c].key.clone()), c, |sim, a, &c| {
        let Args::Swap { prev, next } = a else { return };
        if *prev == c {
            sim.delete_mod(c, ON);
        } else if *next == c {
            sim.add_status(c, ON, 180, true);
        }
    });
    let m = Mod::react("aubade-4pc-dmg", -1, (c, buff), |sim, ai, &(c, v)| {
        let works = sim.player.active != c || sim.status_active(c, ON);
        if works && tag::is_lunar(ai.attack_tag) { num(v) } else { num(0.0) }
    });
    sim.add_mod(c, m);
}

fn init_silken_moon(sim: &mut Sim, c: usize, n: i64) {
    const EM: &str = "gleaming-moon-devotion-em";
    if n >= 2 {
        sim.add_mod(c, Mod::stat_const("silken-moon-2pc", -1, Some(st::ER), one_stat(st::ER, 0.2)));
    }
    let lvl = sim.moonsign_level();
    if n < 4 || lvl == 0 {
        return;
    }
    let em = if lvl == 1 { 60.0 } else { 120.0 };
    sim.subscribe(Ev::EnemyDamage, &format!("silken-moon-4pc-dmg-{}", sim.chars[c].key.clone()), (c, em), |sim, a, &(c, em)| {
        let Args::Damage { target: TargetRef::Enemy(_), atk, .. } = a else { return };
        if atk.info.actor != c || matches!(atk.info.element, Element::None | Element::Physical | Element::Frozen | Element::Quicken) {
            return;
        }
        for i in 0..sim.chars.len() {
            sim.add_mod(i, Mod::stat_const(EM, 8 * 60, Some(st::EM), one_stat(st::EM, em)));
        }
    });
    lunar_while(sim, "gleaming-moon-devotion-reaction", EM);
}

/// `celestialgift` (4): навык носителя даёт отряду урон его стихии, а в ведьмином круге — и стихии
/// активного героя, если её ещё нет.
fn init_celestial_gift(sim: &mut Sim, c: usize) {
    const HOLDER: &str = "celestialgift-4pc-holder";
    const ACTIVE: &str = "celestialgift-4pc-active";
    const ACTIVE_BUFF: &str = "celestialgift-4pc-active-buff";
    const DUR: i32 = 20 * 60;
    fn drop_active(sim: &mut Sim) {
        for i in 0..sim.chars.len() {
            sim.delete_mod(i, ACTIVE_BUFF);
        }
    }
    let secret = sim.hexerei_count() >= 2;
    let v = if secret { 0.4 } else { 0.2 };
    sim.subscribe(Ev::Skill, &format!("{HOLDER}-{}", sim.chars[c].key.clone()), (c, v), |sim, _, &(c, v)| {
        if sim.player.active != c {
            return;
        }
        sim.add_status(c, ACTIVE, DUR, true);
        let ele = sim.chars[c].element;
        if (0..sim.chars.len()).any(|i| i != c && sim.chars[i].element == ele && sim.status_active(i, HOLDER)) {
            return;
        }
        sim.add_status(c, HOLDER, DUR, true);
        let stat = ele.dmg_stat().expect("element");
        let mut m = zero_stats();
        m[stat] = num(v);
        for i in 0..sim.chars.len() {
            sim.add_mod(i, Mod::stat_const(&format!("{HOLDER}-{}", ele.name()), DUR, Some(stat), m).hitlag());
        }
        drop_active(sim);
    });
    if !secret {
        return;
    }
    // подписка одна на всех носителей
    sim.subscribe(Ev::CharacterSwap, ACTIVE, v, |sim, _, &v| {
        drop_active(sim);
        let left = (0..sim.chars.len()).map(|i| sim.mod_duration(i, ACTIVE)).max().unwrap_or(0);
        if left == 0 {
            return;
        }
        let ele = sim.chars[sim.player.active].element;
        if (0..sim.chars.len()).any(|i| sim.chars[i].element == ele && sim.status_active(i, HOLDER)) {
            return;
        }
        let stat = ele.dmg_stat().expect("element");
        for i in 0..sim.chars.len() {
            let m = Mod::stat(ACTIVE_BUFF, left, Some(stat), (stat, v), |sim, &(stat, v)| {
                let mut m = zero_stats();
                m[stat] = num(v);
                (0..sim.chars.len()).any(|i| sim.status_active(i, ACTIVE)).then_some(m)
            });
            sim.add_mod(i, m.hitlag());
        }
    });
}

#[cfg(all(test, not(feature = "journal")))]
mod tests {
    use super::*;
    use crate::sim::combat::{AttackEvent, AttackInfo};
    use crate::sim::eval::Fight;
    use crate::sim::run::Step;
    use crate::sim::trace::new_fight;

    const FLINS: &str = include_str!("../../tests/fight/flins.txt");

    fn with(src: &str, who: &str, weapon: &str) -> Fight {
        let start = format!("{who} add weapon=");
        let lines: Vec<String> = src.lines().map(|l| if l.starts_with(&start) { format!("{start}\"{weapon}\" refine=1 lvl=90/90;") } else { l.into() }).collect();
        assert!(lines.join("\n") != src);
        new_fight(&lines.join("\n"), false).unwrap()
    }
    fn with_set(src: &str, who: &str, set: &str) -> Fight {
        let start = format!("{who} add set=");
        let lines: Vec<String> = src.lines().map(|l| if l.starts_with(&start) { format!("{start}\"{set}\" count=4;") } else { l.into() }).collect();
        assert!(lines.join("\n") != src);
        new_fight(&lines.join("\n"), false).unwrap()
    }
    fn find(f: &Fight, key: &str) -> usize {
        f.sim.chars.iter().position(|c| c.key == key).unwrap()
    }
    /// Runs the fight and looks at every frame.
    fn watch(f: &mut Fight, mut see: impl FnMut(&Sim)) {
        while f.to_boundary().unwrap() == Step::Frame {
            see(&f.sim);
            f.frame().unwrap();
        }
    }
    fn near(a: f64, b: f64) {
        assert!((a / b - 1.0).abs() < 1e-9, "{} {b}", a);
    }

    #[test]
    fn jade_cutter_gives_attack_from_hp() {
        let f = with(include_str!("../../tests/fight/user.txt"), "odette", "primordialjadecutter");
        let c = find(&f, "odette");
        let b = f.sim.chars[c].base_stats;
        let hp = b[st::BASE_HP] * (1.0 + b[st::HPP] + 0.2) + b[st::HP];
        near(f.sim.non_extra_stat(c, st::ATK), b[st::ATK] + 0.012 * hp);
    }

    #[test]
    fn jade_spear_stacks_to_seven() {
        let mut f = with(FLINS, "flins", "primordialjadewingedspear");
        let c = find(&f, "flins");
        let mut seen = std::collections::BTreeSet::new();
        watch(&mut f, |sim| {
            let m = sim.chars[c].mods.iter().find(|m| m.active(sim.f) && m.key.to_string() == "jade-spear");
            let Some(Kind::Stat { amount, .. }) = m.map(|m| &m.kind) else { return };
            let s = amount.call(sim).unwrap();
            let n = (s[st::ATKP] / 0.032).round();
            assert!((s[st::ATKP] - 0.032 * n).abs() < 1e-9);
            assert!((s[st::DMGP] - if n == 7.0 { 0.12 } else { 0.0 }).abs() < 1e-9);
            seen.insert(n as i64);
        });
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), (1..=7).collect::<Vec<_>>());
    }

    #[test]
    fn fractured_halo_strengthens_lunar_charged_after_a_shield() {
        let mut f = with(FLINS, "ineffa", "fracturedhalo");
        let (c, other) = (find(&f, "ineffa"), find(&f, "flins"));
        let ai = |t| AttackInfo { actor: other, attack_tag: t, ..Default::default() };
        let (mut on, mut off) = (0, 0);
        watch(&mut f, |sim| {
            let mut s = sim.clone();
            let edict = sim.status_active(c, "fractured-halo-edict");
            s.chars[other].mods.retain(|m| m.key.to_string() == "fractured-halo-lunar");
            for (t, k) in [(tag::REACTION_LUNAR_CHARGE, 0.4), (tag::DIRECT_LUNAR_CHARGED, 0.4), (tag::DIRECT_LUNAR_BLOOM, 0.0)] {
                assert!((s.react_bonus(other, &ai(t)) - if edict { k } else { 0.0 }).abs() < 1e-9);
            }
            if edict { on += 1 } else { off += 1 }
        });
        assert!(on > 1000 && off > 0, "{on} {off}");
    }

    #[test]
    fn nocturne_gives_hp_energy_and_lunar_crit() {
        let mut f = with(FLINS, "columbina", "nocturnescurtaincall");
        let c = find(&f, "columbina");
        let (mut seen, mut energy) = ([0; 2], false);
        watch(&mut f, |sim| {
            let on = sim.mod_duration(c, "nocturne-wine") > 0;
            let mine: f64 = sim.chars[c].mods.iter().filter(|m| m.active(sim.f) && m.key.to_string().starts_with("nocturne")).filter_map(|m| if let Kind::Stat { amount, .. } = &m.kind { amount.call(sim).map(|s| s[st::HPP]) } else { None }).sum();
            assert!((mine - if on { 0.24 } else { 0.1 }).abs() < 1e-9);
            seen[on as usize] += 1;
            if sim.f % 50 == 0 {
                // both kinds of lunar damage crit harder, everything else does not
                let mut s = sim.clone();
                for (t, lunar) in [(tag::REACTION_LUNAR_CHARGE, true), (tag::DIRECT_LUNAR_CHARGED, true), (tag::ELEMENTAL_ART, false)] {
                    let info = AttackInfo { actor: c, attack_tag: t, ..Default::default() };
                    let target = TargetRef::Enemy(0);
                    let pattern = s.combat.single_target(s.combat.key_of(target));
                    let mut a = AttackEvent { info, pattern, snapshot: Default::default(), source_frame: s.f, callbacks: vec![], reacted: false };
                    s.apply_attack_mods(c, &mut a, target);
                    if tag::is_lunar_react(t) {
                        s.emit(Ev::SpecialReactionAttack, &mut Args::Hit { target, atk: &mut a });
                    }
                    assert!((a.snapshot.stats[st::CD] - if on && lunar { 0.6 } else { 0.0 }).abs() < 1e-9, "tag {t}");
                }
            }
            energy |= sim.status_active(c, "nocturne-energy-icd");
        });
        assert!(seen[0] > 0 && seen[1] > 1000 && energy, "{seen:?}");
    }

    #[test]
    fn wanderers_troupe_needs_a_catalyst_or_a_bow() {
        for (who, bonus) in [("sucrose", 0.35), ("flins", 0.0)] {
            let mut f = with_set(FLINS, who, "wandererstroupe");
            let c = find(&f, who);
            assert!(f.sim.chars[c].mods.iter().any(|m| m.key.to_string() == "wt-2pc"));
            f.sim.chars[c].mods.retain(|m| m.key.to_string() == "wt-4pc");
            for (t, k) in [(tag::EXTRA, bonus), (tag::NORMAL, 0.0)] {
                let info = AttackInfo { actor: c, attack_tag: t, ..Default::default() };
                let pattern = f.sim.combat.single_target(f.sim.combat.key_of(TargetRef::Enemy(0)));
                let mut a = AttackEvent { info, pattern, snapshot: Default::default(), source_frame: 0, callbacks: vec![], reacted: false };
                f.sim.apply_attack_mods(c, &mut a, TargetRef::Enemy(0));
                assert_eq!(a.snapshot.stats[st::DMGP], k, "{who}");
            }
        }
    }

    #[test]
    fn scarlet_proof_starts_with_the_wearers_stellar_swirl() {
        let mut f = with_set(include_str!("../../tests/upstream/mizuki.txt"), "mizuki", "scarletproof");
        let (c, other) = (find(&f, "yumemizukimizuki"), find(&f, "faruzan"));
        let ai = |t| AttackInfo { actor: c, attack_tag: t, ..Default::default() };
        let (mut on, mut off) = (0, 0);
        watch(&mut f, |sim| {
            let has = |i: usize, k: &str| sim.chars[i].mods.iter().any(|m| m.active(sim.f) && m.key.to_string() == k);
            let up = has(c, "scarlet-proof-4pc-dmg");
            assert_eq!(up, has(c, "scarlet-proof-4pc-cr"));
            assert!(!has(other, "scarlet-proof-4pc-dmg"));
            let mut s = sim.clone();
            s.chars[c].mods.retain(|m| m.key.to_string() == "scarlet-proof-4pc-dmg");
            for (t, k) in [(tag::REACTION_STELLAR_SWIRL, 0.4), (tag::DIRECT_STELLAR_SWIRL, 0.4), (tag::SWIRL_CRYO, 0.0)] {
                assert_eq!(s.react_bonus(c, &ai(t)), if up { k } else { 0.0 });
            }
            if up { on += 1 } else { off += 1 }
        });
        assert!(on > 0 && off > 0, "{on} {off}");
    }

    #[test]
    fn instructor_gives_mastery_to_everyone() {
        let mut f = with_set(FLINS, "flins", "instructor");
        let (n, c) = (f.sim.chars.len(), find(&f, "sucrose"));
        let mut seen = false;
        let mut gleam = 0.0;
        watch(&mut f, |sim| {
            let has: Vec<bool> = (0..n).map(|i| sim.chars[i].mods.iter().any(|m| m.active(sim.f) && m.key.to_string() == "instructor-4pc")).collect();
            seen |= has.iter().all(|x| *x);
            // Sucrose's blessing follows her mastery although Flins has used a skill since
            if sim.f == 387 {
                assert!(has[c]);
                gleam = sim.gleam;
                near(gleam, sim.non_extra_stat(c, st::EM) * 0.0225 / 100.0);
            }
        });
        assert!(seen && gleam > 0.0);
    }
}
