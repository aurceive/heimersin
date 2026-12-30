//! Коломбина (гидро, катализатор): навык с тиками и «притяжением», которое копится от лунных реакций и
//! бьёт лунным ударом; взрыв усиливает лунные реакции отряда.

use crate::num::{Num, lit, num};
use std::collections::BTreeMap;

use super::{PLAYER, abil_info, attack_info_windup, normal_cancel, one_stat, pt, set, table};
use crate::sim::bloom::LUNAR_BLOOM_ENABLE_KEY;
use crate::sim::action::{ActionInfo, Frames};
use crate::sim::character::{KResult, Kit};
use crate::sim::combat::{AttackInfo, AttackPattern, CbFn, cb};
use crate::sim::data::At;
use crate::sim::event::{Args, Ev};
use crate::sim::geo::LUNAR_CRYSTALLIZE_ENABLE_KEY;
use crate::sim::mods::Mod;
use crate::sim::react::{LUNAR_EXTRA_KEY, LUNAR_CHARGE_ENABLE_KEY};
use crate::sim::shield::{Shield, ShieldType};
use crate::sim::tables::{columbina as t, icd};
use crate::sim::types::{Action, AnimState, Element, Params, StrikeType, TargetKind, st, tag, zero_stats};
use crate::sim::{Sim, SimResult};

pub struct Columbina;

/// Lunar reactions her gravity distinguishes.
#[derive(Clone, Copy, PartialEq)]
enum Lunar {
    Charged,
    Bloom,
    Crystallize,
}

const LUNARS: [Lunar; 3] = [Lunar::Charged, Lunar::Bloom, Lunar::Crystallize];

crate::canon_enum!(Lunar);

#[derive(Clone, Default)]
struct State {
    skill_src: i32,
    burst_src: i32,
    /// Gravity by the lunar reaction it came from.
    gravity: [f64; 3],
    counting: bool,
    /// The last lunar reaction: gravity grows for it.
    reacted: Option<Lunar>,
    /// Moonridge dew of the burst given in the current 18 seconds.
    dew: i64,
    a1_stacks: i64,
    area: Option<AttackPattern>,
}

crate::canon_struct!(State { gravity, counting, reacted, dew, a1_stacks, area } time { skill_src, burst_src });

const SKILL_KEY: &str = "columbina-skill";
const GRAVITY_KEY: &str = "columbina-gravity";
const PARTICLE_ICD_KEY: &str = "columbina-particle-icd";
const BURST_KEY: &str = "columbina-q";
const BURST_BUFF_KEY: &str = "columbina-q-buff";
const A1_KEY: &str = "columbina-a1";
const C1_ICD_KEY: &str = "columbina-c1-icd";
const C2_KEY: &str = "columbina-c2";
/// How much the constellations elevate everyone's lunar damage, by their number.
const ELEVATION: [f64; 7] = [0.0, 0.015, 0.085, 0.1, 0.115, 0.13, 0.20];
const C2_BUFFS: [&str; 3] = ["columbina-c2-lc", "columbina-c2-lb", "columbina-c2-lcr"];
const C4_ICD_KEY: &str = "columbina-c4-icd";
const C6_BUFFS: [&str; 3] = ["columbina-c6-lc", "columbina-c6-lb", "columbina-c6-lcr"];
const DEW_ICD_KEY: &str = "moonridge-dew-icd";
const DEW_TIMER_KEY: &str = "moonridge-dew-timer";
const ATTACK_HITMARKS: [i32; 3] = [23, 20, 41];
const CHARGE_HITMARK: i32 = 57;

fn attack_frames() -> [Frames; 3] {
    let f = |hit, all, attack, charge| set(set(normal_cancel(hit, all), Action::Attack, attack), Action::Charge, charge);
    [f(23, 36, 24, 24), f(20, 37, 20, 33), f(41, 76, 74, 71)]
}

pub fn new(sim: &mut Sim, c: usize, _p: &BTreeMap<String, i64>) -> SimResult<()> {
    let ch = &mut sim.chars[c];
    ch.energy_max = 60.0;
    ch.normal_hit_num = 3;
    ch.burst_con = 5;
    ch.skill_con = 3;
    ch.moonsign = 1;
    ch.body = super::body("columbina");
    ch.state = Box::new(State::default());
    Ok(())
}

fn st_of(sim: &mut Sim, c: usize) -> &mut State {
    sim.kit_state::<State>(c)
}

fn state(sim: &Sim, c: usize) -> &State {
    sim.kit_state_ref::<State>(c)
}

fn hydro(c: usize, abil: &str, attack_tag: u8, mult: f64) -> AttackInfo {
    AttackInfo {
        actor: c,
        abil: abil.into(),
        attack_tag,
        icd_tag: icd::TAG_NONE,
        icd_group: icd::GROUP_DEFAULT,
        strike_type: StrikeType::Default,
        element: Element::Hydro,
        durability: 25.0,
        mult: num(mult),
        ..Default::default()
    }
}

/// Раз в 3 кадра копится полединицы притяжения, пока идёт навык и недавно была лунная реакция.
fn accumulate(sim: &mut Sim, c: usize) {
    if !sim.status_active(c, GRAVITY_KEY) || !sim.status_active(c, SKILL_KEY) {
        st_of(sim, c).counting = false;
        return;
    }
    let rate = if sim.chars[c].cons >= 2 { 1.34 } else { 1.0 };
    let s = st_of(sim, c);
    s.counting = true;
    if let Some(k) = s.reacted {
        s.gravity[k as usize] += 10.0 * 0.05 * rate;
    }
    if s.gravity.iter().sum::<f64>() >= 60.0 {
        let k = heaviest(sim, c);
        st_of(sim, c).gravity = [0.0; 3];
        interference(sim, c, k);
    }
    let again = |sim: &mut Sim, &c: &usize| {
        sim.lives_by(Some(c), SKILL_KEY);
        accumulate(sim, c)
    };
    sim.queue_char_task(c, c, again, 3);
}

/// The reaction with the most gravity; without any, the one the party has more characters for.
fn heaviest(sim: &Sim, c: usize) -> Lunar {
    let gravity = state(sim, c).gravity;
    let characters = [Element::Electro, Element::Dendro, Element::Geo].map(|e| sim.chars.iter().filter(|x| x.element == e).count() as f64);
    let of = if gravity.iter().any(|&g| g > 0.0) { gravity } else { characters };
    // of equal ones, the first
    LUNARS[(1..3).fold(0, |best, i| if of[i] > of[best] { i } else { best })]
}

fn direct(c: usize, abil: &str, kind: Lunar, mult: f64) -> AttackInfo {
    let (tag, element) = match kind {
        Lunar::Charged => (tag::DIRECT_LUNAR_CHARGED, Element::Electro),
        Lunar::Bloom => (tag::DIRECT_LUNAR_BLOOM, Element::Dendro),
        Lunar::Crystallize => (tag::DIRECT_LUNAR_CRYSTALLIZE, Element::Geo),
    };
    let mut ai = hydro(c, abil, tag, mult);
    ai.element = element;
    ai.durability = 0.0;
    ai.use_hp = true;
    ai.ignore_def_percent = 1.0;
    ai
}

fn interference(sim: &mut Sim, c: usize, kind: Lunar) {
    let lvl = sim.chars[c].talent_skill() as usize;
    let (name, mult, hits, r, travel): (_, _, &[i32], _, _) = match kind {
        Lunar::Charged => ("Gravity Interference (Lunar-Charged)", t::SKILL_LC[lvl], &[43], 6.0, 0),
        Lunar::Bloom => ("Gravity Interference (Lunar-Bloom)", t::SKILL_LB[lvl], &[51, 56, 62, 71, 82], 0.5, 20),
        Lunar::Crystallize => ("Gravity Interference (Lunar-Crystallize)", t::SKILL_LCR[lvl], &[43], 6.0, 0),
    };
    let ai = direct(c, name, kind, mult);
    let ap = sim.combat.circle_on_target(sim.primary(), None, r);
    if sim.chars[c].ascension >= 1 {
        let on = sim.status_active(c, A1_KEY);
        let s = st_of(sim, c);
        s.a1_stacks = if on { (s.a1_stacks + 1).min(3) } else { 1 };
        let m = Mod::stat(A1_KEY, 10 * 60, Some(st::CR), c, |sim, &c| {
            let mut m = zero_stats();
            m[st::CR] = num(0.05 * state(sim, c).a1_stacks as f64);
            Some(m)
        });
        sim.add_mod(c, m.hitlag());
    }
    let (cons, gleam) = (sim.chars[c].cons, sim.moonsign_level() >= 2);
    if cons >= 1 && gleam && kind == Lunar::Charged {
        sim.add_energy(sim.player.active, "columbina-c1", 6.0);
    }
    if cons >= 1 && kind == Lunar::Crystallize {
        let (hp, src) = (0.12 * sim.char_max_hp(c), sim.f);
        sim.add_shield(Shield {
            owner: c,
            target: c as i32,
            typ: ShieldType::ColumbinaC1,
            name: "Rainsea Shield",
            src,
            ele: Element::Hydro,
            hp,
            em_bonus: lit(0.0),
            expires: src + 8 * 60,
        });
    }
    if cons >= 2 {
        let mut m = zero_stats();
        m[st::HPP] = num(0.4);
        sim.add_mod(c, Mod::stat_const(C2_KEY, 8 * 60, Some(st::HPP), m));
        for i in (0..sim.chars.len()).filter(|_| gleam) {
            let (stat, share) = [(st::ATK, 0.01), (st::EM, 0.0035), (st::DEF, 0.01)][kind as usize];
            let m = Mod::stat(C2_BUFFS[kind as usize], 8 * 60, Some(stat), (c, i, stat, share), |sim, &(c, i, stat, share)| {
                (sim.player.active == i).then(|| one_stat(stat, share * sim.char_max_hp(c)))
            });
            for other in LUNARS.into_iter().filter(|&k| k != kind) {
                sim.delete_mod(i, C2_BUFFS[other as usize]);
            }
            sim.add_mod(i, m);
        }
    }
    for &h in hits {
        sim.queue_char_task(
            c,
            (c, ai.clone(), ap.clone(), travel),
            |sim, (c, ai, ap, travel)| {
                let mut ai = ai.clone();
                ai.flat_dmg = c4(sim, *c, ai.attack_tag);
                sim.queue_attack(ai, ap.clone(), 0, *travel, vec![]);
            },
            h,
        );
    }
}

/// C4: energy with every hit of the interference, and once in 15 seconds one of them is stronger.
fn c4(sim: &mut Sim, c: usize, attack_tag: u8) -> Num {
    if sim.chars[c].cons < 4 {
        return lit(0.0);
    }
    sim.add_energy(c, "columbina-c4", 4.0);
    if sim.status_active(c, C4_ICD_KEY) {
        return lit(0.0);
    }
    sim.add_status(c, C4_ICD_KEY, 15 * 60, true);
    sim.char_max_hp(c) * if attack_tag == tag::DIRECT_LUNAR_BLOOM { 0.025 } else { 0.125 }
}

/// C6: a lunar reaction under the burst gives crit damage to the elements it is made of.
fn c6(sim: &mut Sim, c: usize, kind: Lunar) {
    if sim.chars[c].cons < 6 || !sim.status_active(c, BURST_BUFF_KEY) {
        return;
    }
    for i in 0..sim.chars.len() {
        let of = [Element::Electro, Element::Dendro, Element::Geo][kind as usize];
        let m = Mod::attack(C6_BUFFS[kind as usize], 8 * 60, of, |_, atk, _, &of| {
            (atk.info.element == of || atk.info.element == Element::Hydro).then(|| one_stat(st::CD, 0.8))
        });
        sim.add_mod(i, m.hitlag());
    }
}

fn a4_dew(sim: &mut Sim, c: usize) {
    if !sim.status_active(c, BURST_BUFF_KEY) || sim.status_active(c, DEW_ICD_KEY) || state(sim, c).dew >= 3 {
        return;
    }
    sim.add_status(c, DEW_ICD_KEY, 3, true);
    st_of(sim, c).dew += 1;
    sim.player.dew.add_moonridge();
    if !sim.status_active(c, DEW_TIMER_KEY) {
        sim.add_status(c, DEW_TIMER_KEY, 18 * 60, true);
        sim.queue_char_task(c, c, |sim, &c| st_of(sim, c).dew = 0, 18 * 60);
    }
}

fn gravity_from_reaction(sim: &mut Sim, c: usize) {
    sim.add_status(c, GRAVITY_KEY, 120, false);
    if !state(sim, c).counting {
        accumulate(sim, c);
    }
}

fn particle_cb(c: usize) -> Option<CbFn> {
    cb(c, |sim, a, &c| {
        if a.target.kind() != TargetKind::Enemy || sim.status_active(c, PARTICLE_ICD_KEY) {
            return;
        }
        sim.add_status(c, PARTICLE_ICD_KEY, 180, false);
        let n = if sim.roll("columbina-particle", 0.67) { 1.0 } else { 2.0 };
        let d = sim.chars[c].particle_delay;
        sim.queue_particle("columbina", n, Element::Hydro, d);
    })
}

fn skill_tick(sim: &mut Sim, c: usize, src: i32) {
    if state(sim, c).skill_src != src || !sim.status_active(c, SKILL_KEY) {
        return;
    }
    sim.lives_by(Some(c), SKILL_KEY);
    let mut ai = hydro(c, "Skill (DoT)", tag::ELEMENTAL_ART, t::SKILL_DOT[sim.chars[c].talent_skill() as usize]);
    ai.use_hp = true;
    let r = if sim.moonsign_level() >= 2 { 6.0 } else { 4.0 };
    let ap = sim.combat.circle_on_target(PLAYER, None, r);
    sim.queue_attack(ai, ap, 0, 0, vec![particle_cb(c)]);
    sim.add_task((c, At(src)), |sim, &(c, At(src))| skill_tick(sim, c, src), 117);
}

fn burst_buff(sim: &mut Sim, c: usize, src: i32) {
    let s = state(sim, c);
    if s.burst_src != src || !s.area.as_ref().is_some_and(|a| sim.combat.player.within(a)) {
        return;
    }
    let v = t::BURST_BUFF[sim.chars[c].talent_burst() as usize];
    for i in 0..sim.chars.len() {
        let m = Mod::react(BURST_BUFF_KEY, 72, v, |_, ai, &v| if tag::is_lunar(ai.attack_tag) { num(v) } else { num(0.0) });
        sim.add_mod(i, m.hitlag());
    }
}

/// Charged attack that spends dew.
fn moondew_cleanse(sim: &mut Sim, c: usize) -> ActionInfo {
    let windup = match sim.current_state() {
        AnimState::ChargeAttack => 3,
        AnimState::NormalAttack => -5,
        _ => 12,
    };
    let ai = direct(c, "Moondew Cleanse", Lunar::Bloom, t::CHARGE_LB[sim.chars[c].talent_attack() as usize]);
    let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 3.3);
    for h in [50, 58, 80] {
        sim.queue_attack(ai.clone(), ap.clone(), h + windup, h + windup, vec![]);
    }
    const SPENT: i32 = 43;
    sim.queue_char_task(c, (), |sim, _| _ = sim.player.dew.spend(1), SPENT + windup);
    use Action::*;
    let f = table(124, &[(Attack, 82), (Charge, 80), (Skill, SPENT), (Burst, SPENT), (Dash, SPENT), (Jump, SPENT), (Swap, SPENT)]);
    ActionInfo::new(f, |sim, a, f| if a == Charge && sim.player.dew.total() == 0 { 89 } else { f[a as usize] }, 124, SPENT, AnimState::ChargeAttack)
}

impl Kit for Columbina {
    fn init(&self, sim: &mut Sim, c: usize) -> KResult<()> {
        for (ev, key, kind) in [
            (Ev::LunarCharged, "columbina-gravity-lc", Lunar::Charged),
            (Ev::LunarBloom, "columbina-gravity-lb", Lunar::Bloom),
            (Ev::LunarCrystallize, "columbina-gravity-lcr", Lunar::Crystallize),
        ] {
            sim.subscribe(ev, key, (c, kind), |sim, a, &(c, kind)| {
                let Args::Hit { target, .. } = a else { return };
                if target.kind() != TargetKind::Enemy {
                    return;
                }
                c6(sim, c, kind);
                if sim.status_active(c, SKILL_KEY) {
                    st_of(sim, c).reacted = Some(kind);
                    gravity_from_reaction(sim, c);
                }
            });
        }
        sim.subscribe(Ev::EnemyDamage, "columbina-gravity-on-dmg", c, |sim, a, &c| {
            let Args::Damage { atk, .. } = a else { return };
            if !tag::is_lunar(atk.info.attack_tag) || !sim.status_active(c, SKILL_KEY) {
                return;
            }
            gravity_from_reaction(sim, c);
            st_of(sim, c).reacted = Some(match atk.info.attack_tag {
                tag::DIRECT_LUNAR_BLOOM => Lunar::Bloom,
                tag::DIRECT_LUNAR_CRYSTALLIZE | tag::REACTION_LUNAR_CRYSTALLIZE => Lunar::Crystallize,
                _ => Lunar::Charged,
            });
        });
        if sim.chars[c].ascension >= 4 {
            for (ev, key) in [(Ev::LunarCharged, "columbina-a4-lc"), (Ev::LunarCrystallize, "columbina-a4-lcr")] {
                sim.subscribe(ev, key, c, |sim, a, &c| {
                    let Args::Hit { target, .. } = a else { return };
                    if target.kind() != TargetKind::Enemy {
                        return;
                    }
                    if sim.status_active(c, BURST_BUFF_KEY) {
                        sim.custom.insert(LUNAR_EXTRA_KEY.into(), 0.33);
                    } else {
                        sim.custom.remove(LUNAR_EXTRA_KEY);
                    }
                });
            }
            sim.subscribe(Ev::LunarBloom, "columbina-a4-lb", c, |sim, a, &c| {
                if matches!(a, Args::Hit { target, .. } if target.kind() == TargetKind::Enemy) {
                    a4_dew(sim, c);
                }
            });
        }
        sim.custom.insert(LUNAR_CHARGE_ENABLE_KEY.into(), 1.0);
        sim.custom.insert(LUNAR_BLOOM_ENABLE_KEY.into(), 1.0);
        sim.custom.insert(LUNAR_CRYSTALLIZE_ENABLE_KEY.into(), 1.0);
        if sim.chars[c].cons >= 6 {
            sim.subscribe(Ev::SpecialReactionAttack, "columbina-c6-reaction-attack", (), |sim, a, _| {
                let Args::Hit { atk, .. } = a else { return };
                let on = |k: Lunar| sim.status_active(atk.info.actor, C6_BUFFS[k as usize]);
                let buffed = match atk.info.element {
                    Element::Electro => on(Lunar::Charged),
                    Element::Hydro => LUNARS.into_iter().any(on),
                    Element::Geo => on(Lunar::Crystallize),
                    Element::Dendro => on(Lunar::Bloom),
                    _ => false,
                };
                if buffed {
                    atk.snapshot.stats[st::CD] += 0.8;
                }
            });
        }
        for (ev, key, direct) in [(Ev::EnemyHit, "columbina-lunar-bonus", true), (Ev::SpecialReactionAttack, "columbina-lunar-bonus-lunar-atk", false)] {
            sim.subscribe(ev, key, (c, direct), |sim, a, &(c, direct)| {
                let Args::Hit { atk, .. } = a else { return };
                let tag = atk.info.attack_tag;
                if if direct { tag::is_lunar_direct(tag) } else { tag::is_lunar_react(tag) } {
                    atk.info.elevation += ELEVATION[sim.chars[c].cons as usize];
                    atk.info.base_dmg_bonus += (sim.char_max_hp(c) / 1000.0 * 0.002).min(0.07);
                }
            });
        }
        Ok(())
    }

    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let n = sim.chars[c].normal_counter as usize;
        let windup = if n == 0 && matches!(sim.current_state(), AnimState::NormalAttack | AnimState::ChargeAttack) { 2 } else { 0 };
        let mut ai = hydro(c, &format!("Normal {n}"), tag::NORMAL, t::ATTACK[n][sim.chars[c].talent_attack() as usize]);
        ai.icd_tag = icd::TAG_NORMAL_ATTACK;
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, [1.0, 1.0, 2.5][n]);
        sim.queue_attack(ai, ap, ATTACK_HITMARKS[n] + windup, ATTACK_HITMARKS[n] + windup, vec![]);
        let r = attack_info_windup(sim, c, &attack_frames(), ATTACK_HITMARKS[n], windup);
        sim.chars[c].advance_normal_index();
        Ok(r)
    }

    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        if sim.player.dew.total() > 0 {
            return Ok(moondew_cleanse(sim, c));
        }
        let windup = match sim.current_state() {
            AnimState::ChargeAttack => 3,
            AnimState::NormalAttack => -2,
            _ => 15,
        };
        let ai = hydro(c, "Charge Attack", tag::EXTRA, t::CHARGE[sim.chars[c].talent_attack() as usize]);
        let ap = sim.combat.circle_hit(PLAYER, sim.primary(), None, 3.5);
        sim.queue_attack(ai, ap, CHARGE_HITMARK + windup, CHARGE_HITMARK + windup, vec![]);
        use Action::*;
        let h = CHARGE_HITMARK;
        let f = table(101, &[(Attack, 94), (Skill, h), (Burst, h), (Dash, h), (Jump, h), (Walk, 99), (Swap, h)]);
        Ok(abil_info(f, h, AnimState::ChargeAttack))
    }

    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        sim.queue_char_task(
            c,
            c,
            |sim, &c| {
                let mut ai = hydro(c, "Skill", tag::ELEMENTAL_ART, t::SKILL[sim.chars[c].talent_skill() as usize]);
                ai.use_hp = true;
                let ap = sim.combat.circle_on_target(PLAYER, None, 6.0);
                sim.queue_attack(ai, ap, 0, 0, vec![]);
                // повтор при действующем навыке тиков не сбивает
                if !sim.status_active(c, SKILL_KEY) {
                    let src = sim.f;
                    let s = st_of(sim, c);
                    s.gravity = [0.0; 3];
                    s.skill_src = src;
                    sim.queue_char_task(c, (c, At(src)), |sim, &(c, At(src))| skill_tick(sim, c, src), 117);
                }
                sim.add_status(c, SKILL_KEY, 25 * 60, true);
                if sim.chars[c].cons >= 1 && !sim.status_active(c, C1_ICD_KEY) {
                    sim.add_status(c, C1_ICD_KEY, 15 * 60, true);
                    let k = heaviest(sim, c);
                    interference(sim, c, k);
                }
            },
            21,
        );
        sim.set_cd_with_delay(c, Action::Skill, 17 * 60, 20);
        use Action::*;
        let f = table(41, &[(Charge, 40), (Skill, 28), (Burst, 28), (Dash, 27), (Jump, 32), (Swap, 26)]);
        Ok(abil_info(f, 26, AnimState::Skill))
    }

    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        let mut ai = hydro(c, "Burst", tag::ELEMENTAL_BURST, t::BURST[sim.chars[c].talent_burst() as usize]);
        ai.durability = 50.0;
        ai.use_hp = true;
        let ap = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.5)), 6.5);
        sim.queue_attack(ai, ap, 110, 110, vec![]);
        let area = sim.combat.circle_on_target(PLAYER, Some(pt(0.0, 0.5)), 20.0);
        st_of(sim, c).area = Some(area);
        sim.add_task(
            c,
            |sim, &c| {
                let src = sim.f;
                st_of(sim, c).burst_src = src;
                sim.add_global_status(BURST_KEY, 20 * 60);
                for i in (0..=20 * 60).step_by(48) {
                    sim.add_task((c, At(src)), |sim, &(c, At(src))| burst_buff(sim, c, src), i);
                }
            },
            86,
        );
        sim.consume_energy(c, 6);
        sim.set_cd(c, Action::Burst, 15 * 60);
        use Action::*;
        let f = table(131, &[(Charge, 130), (Skill, 122), (Dash, 122), (Jump, 124), (Swap, 122)]);
        Ok(abil_info(f, 122, AnimState::Burst))
    }

    fn jump(&self, sim: &mut Sim, _c: usize, _p: &Params) -> KResult<ActionInfo> {
        let f = if sim.current_state() == AnimState::Dash { 52 } else { 48 };
        Ok(abil_info(super::abil(f), f, AnimState::Jump))
    }

    fn action_stam(&self, sim: &Sim, c: usize, a: Action, _p: &Params) -> f64 {
        if a == Action::Charge && sim.player.dew.total() > 0 { 0.0 } else { sim.default_action_stam(c, a) }
    }

    fn animation_start_delay(&self, _sim: &Sim, _c: usize, k: &str) -> i32 {
        if k == "xingqiu-n0" || k == "yelan-n0" { 10 } else { 0 }
    }
}
