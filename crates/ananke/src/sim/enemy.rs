//! Враг: здоровье, сопротивления, модификаторы, хитлаг, аура и формула урона.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use super::combat::{AttackCb, AttackEvent, Crit, Hit, Particle, TargetBase};
use super::event::{Args, Ev};
use super::geom::Point;
use super::mods::{self, Kind, Mod};
use super::react::Reactable;
use super::task::{Queue, TaskFn};
use super::types::{AuraMod, Element, TargetRef, ZERO_DUR, max_hp, st, tag, total_atk, total_def};
use super::Sim;
use crate::num::{Num, Real, lit, num};
use crate::sim::tables::icd;

/// The HP of an enemy that never dies.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Hp {
    /// What the config gives the target. The standard conditions give so much that it always stays full.
    #[default]
    Full,
    /// The enemy has this much and keeps fighting after losing it. The whole damage of the same fight makes a fight that
    /// ends with the enemy (`search/hp.rs` in pronoia).
    Pool(f64),
}

/// It decides nothing by itself, only through the effects.
impl super::data::Canon for Hp {
    fn canon(&self, _: &mut super::data::Words) {}
}

/// The pools, above `lo` and up to `hi`, for which the fight so far would go the same way to the bit: every question
/// about the HP of the enemy has the same answer. Atomic only because effects ask through `&Sim`; a fight is played by one
/// thread at a time.
pub struct SamePools {
    lo: AtomicU64,
    hi: AtomicU64,
}

impl Default for SamePools {
    fn default() -> SamePools {
        SamePools { lo: AtomicU64::new(0f64.to_bits()), hi: AtomicU64::new(f64::INFINITY.to_bits()) }
    }
}

impl Clone for SamePools {
    fn clone(&self) -> SamePools {
        let (lo, hi) = self.get();
        SamePools { lo: AtomicU64::new(lo.to_bits()), hi: AtomicU64::new(hi.to_bits()) }
    }
}

impl super::data::Canon for SamePools {
    fn canon(&self, _: &mut super::data::Words) {}
}

impl SamePools {
    pub fn get(&self) -> (f64, f64) {
        (f64::from_bits(self.lo.load(Relaxed)), f64::from_bits(self.hi.load(Relaxed)))
    }
    pub fn has(&self, hp: f64) -> bool {
        let (lo, hi) = self.get();
        lo < hp && hp <= hi
    }
    fn note(&self, edge: f64, below: bool) {
        let (lo, hi) = self.get();
        if below {
            self.hi.store(hi.min(edge).to_bits(), Relaxed);
        } else {
            self.lo.store(lo.max(edge).to_bits(), Relaxed);
        }
    }
}

#[derive(Clone)]
pub struct HpDrop {
    pub drop_id: i64,
    pub hp_percent: f64,
}

#[derive(Clone)]
pub struct Enemy {
    pub base: TargetBase,
    pub aura: Reactable,
    pub level: i64,
    pub resists: BTreeMap<Element, f64>,
    pub hp: f64,
    pub max_hp: f64,
    pub damage_taken: f64,
    pub last_particle_drop: i64,
    pub particle_drop_index: usize,
    pub particle_drops: Option<Vec<HpDrop>>,
    pub particle_threshold: f64,
    pub particle_count: f64,
    pub particle_element: Element,
    pub mods: Vec<Mod>,
    pub frozen_frames: i32,
    pub queue: Queue,
    pub same_pools: SamePools,
}

impl Enemy {
    pub fn new(pos: Point, r: f64, level: i64, resists: BTreeMap<Element, f64>, hp: f64, freeze_resist: f64) -> Enemy {
        let mut aura = Reactable::new();
        aura.freeze_resist = freeze_resist;
        Enemy {
            base: TargetBase::new(pos, r),
            aura,
            level,
            resists,
            hp,
            max_hp: hp,
            damage_taken: 0.0,
            last_particle_drop: 0,
            particle_drop_index: 0,
            particle_drops: None,
            particle_threshold: 0.0,
            particle_count: 0.0,
            particle_element: Element::None,
            mods: Vec::new(),
            frozen_frames: 0,
            queue: Queue::default(),
            same_pools: SamePools::default(),
        }
    }
    pub fn status_active(&self, key: &str, f: i32) -> bool {
        mods::find_active(&self.mods, key, f).is_some()
    }
}

impl Sim {
    /// The enemy has less than `share` of its HP. Every effect that looks at the HP of an enemy asks here.
    ///
    /// The journal keeps the answers as they were: with other stats the threshold stays at the same hit.
    pub fn enemy_hp_below(&self, i: usize, share: f64) -> bool {
        let e = &self.combat.enemies[i];
        match self.flags.enemy_hp {
            Hp::Full => e.hp / e.max_hp < share,
            Hp::Pool(hp) => {
                // 1 - taken / hp < share
                let edge = e.damage_taken / (1.0 - share);
                let below = hp < edge;
                e.same_pools.note(edge, below);
                below
            }
        }
    }

    pub fn enemy_add_status(&mut self, i: usize, key: &str, dur: i32, hitlag: bool) {
        let f = self.f;
        mods::add(&mut self.combat.enemies[i].mods, Mod::status(key, dur, hitlag, f), f);
        self.note_set(None, key, dur);
    }
    pub fn enemy_delete_status(&mut self, i: usize, key: &str) {
        mods::delete(&mut self.combat.enemies[i].mods, key);
    }
    pub fn enemy_add_resist_mod(&mut self, i: usize, key: &str, dur: i32, hitlag: bool, ele: Element, value: f64) {
        let f = self.f;
        let mut m = Mod::new(key, dur, Kind::Resist { ele, value });
        m.hitlag = hitlag;
        m.set_expiry(f);
        mods::add(&mut self.combat.enemies[i].mods, m, f);
        self.note_set(None, key, dur);
    }
    pub fn enemy_add_def_mod(&mut self, i: usize, key: &str, dur: i32, hitlag: bool, value: f64) {
        let f = self.f;
        let mut m = Mod::new(key, dur, Kind::Def { value });
        m.hitlag = hitlag;
        m.set_expiry(f);
        mods::add(&mut self.combat.enemies[i].mods, m, f);
        self.note_set(None, key, dur);
    }

    pub fn queue_enemy_task(&mut self, i: usize, f: TaskFn, delay: i32) {
        if delay == 0 {
            f.call(self);
            return;
        }
        let now = self.f;
        self.combat.enemies[i].queue.add(now, f, delay, self.end.cause);
    }

    pub(super) fn enemy_tick(&mut self, i: usize) {
        let e = &mut self.combat.enemies[i];
        if e.frozen_frames > 0 {
            e.frozen_frames -= 1;
            self.enemy_queue_run(i);
            return;
        }
        self.enemy_queue_run(i);
        self.react_tick(TargetRef::Enemy(i));
    }

    fn enemy_queue_run(&mut self, i: usize) {
        loop {
            let now = self.f;
            let Some((t, cause)) = self.combat.enemies[i].queue.pop_due(now) else { break };
            self.caused(cause, |sim| t.call(sim));
        }
    }

    pub fn enemy_apply_hitlag(&mut self, i: usize, factor: f64, dur: f64) {
        let f = self.f;
        let e = &mut self.combat.enemies[i];
        let new = (dur * (1.0 - factor)).ceil() as i32;
        let old = e.frozen_frames;
        e.frozen_frames = new.max(e.frozen_frames);
        let ext = e.frozen_frames - old;
        mods::extend_hitlag(&mut e.mods, ext, f);
        e.queue.extend(ext);
    }

    pub(super) fn enemy_handle_attack(&mut self, i: usize, atk: &mut AttackEvent) -> Num {
        let t = TargetRef::Enemy(i);
        let mut grp = 1.0;
        if !atk.info.source_is_sim {
            grp = self.group_tag_damage_mult(t, atk.info.icd_tag, atk.info.icd_group, atk.info.actor);
        }
        if grp > 0.0 {
            self.emit(Ev::EnemyHit, &mut Args::Hit { target: t, atk });
        }
        if !atk.info.source_is_sim {
            self.apply_attack_mods(atk.info.actor, atk, t);
        }
        let (dmg, crit) = self.enemy_attack(i, atk, grp);
        let atk = atk.clone();
        self.add_task(
            (i, atk, dmg, crit),
            |sim, (i, atk, dmg, crit)| {
                let (i, dmg, crit) = (*i, *dmg, *crit);
                let t = TargetRef::Enemy(i);
                let actual = sim.enemy_apply_damage(i, atk, dmg);
                sim.combat.total_damage += actual;
                let who = atk.info.actor;
                if sim.char_damage.len() <= who {
                    sim.char_damage.resize(who + 1, lit(0.0));
                }
                sim.char_damage[who] += actual;
                if !atk.info.source_is_sim {
                    sim.count_hit(who, &atk.info.abil);
                }
                sim.hits.push(Hit { enemy: i, crit, damage: actual });
                sim.emit(Ev::EnemyDamage, &mut Args::Damage { target: t, atk, amount: actual });
                let cbr = AttackCb { target: t, atk, damage: actual };
                for f in atk.callbacks.iter() {
                    f.call(sim, &cbr);
                }
                sim.hits.pop();
            },
            0,
        );
        dmg
    }

    fn enemy_attack(&mut self, i: usize, atk: &mut AttackEvent, grp: f64) -> (Num, Crit) {
        let t = TargetRef::Enemy(i);
        if self.combat.enemies[i].aura.aura_dur(AuraMod::Frozen) > ZERO_DUR {
            atk.info.no_impulse = true;
        }
        self.try_shatter(t, atk);
        if atk.info.durability > 0.0 {
            atk.info.durability *= self.will_apply_ele(t, atk.info.icd_tag, atk.info.icd_group, atk.info.actor);
            if atk.info.icd_tag == icd::TAG_BURNING_DAMAGE {
                // burning has one ICD for the whole party
                for c in (0..self.chars.len()).filter(|&c| c != atk.info.actor) {
                    atk.info.durability *= self.will_apply_ele(t, atk.info.icd_tag, atk.info.icd_group, c);
                }
            }
            if atk.info.durability > 0.0 && atk.info.element != Element::Physical {
                self.react(t, atk);
            }
        }
        let (damage, crit) = self.enemy_calc(i, atk, grp);
        if self.flags.enable_hitlag {
            let mut apply = true;
            if atk.info.hitlag_on_headshot_only {
                apply = atk.info.hit_weak_point;
            }
            let mut dur = atk.info.hitlag_halt_frames;
            if self.flags.def_halt && atk.info.can_be_defense_halted {
                dur += 3.6;
            }
            dur = dur.ceil();
            if apply && dur > 0.0 {
                self.enemy_apply_hitlag(i, atk.info.hitlag_factor, dur);
            }
        }
        let (count, ele) = self.try_hp_drop_particle(i);
        if count > 0.0 {
            let p = Particle { source: "hp_drop".into(), num: count, ele };
            self.add_task(p, |sim, p| sim.distribute_particle(p), 100);
        }
        (damage, crit)
    }

    fn try_hp_drop_particle(&mut self, i: usize) -> (f64, Element) {
        let e = &mut self.combat.enemies[i];
        if e.particle_drops.is_some() {
            unimplemented!("monster hp drops");
        }
        if e.particle_threshold <= 0.0 {
            return (0.0, Element::None);
        }
        assert!(!cfg!(feature = "journal"), "journal: energy from enemy HP depends on damage");
        let next = (e.damage_taken / e.particle_threshold) as i64;
        if next <= e.last_particle_drop {
            return (0.0, Element::None);
        }
        let count = next - e.last_particle_drop;
        e.last_particle_drop = next;
        (e.particle_count * count as f64, e.particle_element)
    }

    fn enemy_apply_damage(&mut self, i: usize, atk: &AttackEvent, damage: Num) -> Num {
        let e = &mut self.combat.enemies[i];
        // HP на урон не влияет: смерть целей не поддержана, энергии от HP в журнале нет
        let actual = damage.val().min(e.hp);
        e.hp -= actual;
        e.damage_taken += actual;
        if self.flags.damage_mode && self.combat.enemies[i].hp <= 0.0 {
            unimplemented!("enemy death");
        }
        if atk.info.durability > 0.0 && !atk.reacted && atk.info.element != Element::Physical {
            self.attach_or_refill(TargetRef::Enemy(i), atk);
        }
        damage
    }

    fn enemy_resist(&self, i: usize, ele: Element) -> f64 {
        let e = &self.combat.enemies[i];
        let mut r = e.resists.get(&ele).copied().unwrap_or(0.0);
        for m in e.mods.iter() {
            if let Kind::Resist { ele: me, value } = m.kind {
                if m.expiry() > self.f && me == ele {
                    r += value;
                }
            }
        }
        r
    }

    fn enemy_def_adj(&self, i: usize) -> f64 {
        let mut r = 0.0;
        for m in self.combat.enemies[i].mods.iter() {
            if let Kind::Def { value } = m.kind {
                if m.expiry() > self.f {
                    r += value;
                }
            }
        }
        r
    }

    pub(crate) fn base_value(atk: &AttackEvent) -> Num {
        let s = &atk.snapshot.stats;
        if atk.info.use_hp {
            max_hp(s)
        } else if atk.info.use_def {
            total_def(s)
        } else if atk.info.use_em {
            s[st::EM]
        } else {
            total_atk(s)
        }
    }

    pub(crate) fn def_res_mods(&self, i: usize, atk: &AttackEvent) -> (f64, f64) {
        let mut defadj = self.enemy_def_adj(i);
        if defadj > 0.9 {
            defadj = 0.9;
        }
        let def_ign = atk.info.ignore_def_percent.min(1.0);
        let lvl = atk.snapshot.char_lvl;
        let elvl = self.combat.enemies[i].level;
        let defmod =
            (lvl + 100) as f64 / ((lvl + 100) as f64 + (elvl + 100) as f64 * (1.0 + defadj) * (1.0 - def_ign));
        let res = self.enemy_resist(i, atk.info.element);
        let mut resmod = 1.0 - res / 2.0;
        if (0.0..0.75).contains(&res) {
            resmod = 1.0 - res;
        } else if res >= 0.75 {
            resmod = 1.0 / (4.0 * res + 1.0);
        }
        (defmod, resmod)
    }

    fn clamp_cr(atk: &mut AttackEvent) {
        let s = &mut atk.snapshot.stats;
        s[st::CR] = s[st::CR].max(0.0).min(1.0);
    }

    /// Крит: в режиме среднего — математическое ожидание, а исход крита откладывается. В gcsim
    /// бросок делается всегда, и от него зависят эффекты «при крите»; здесь его разыгрывает
    /// [`Sim::hit_crit`], когда исход спрашивают. Дальше урон только умножается на множители, не
    /// зависящие от крита, так что разыгранный урон восстанавливается из среднего.
    fn crit(&mut self, atk: &AttackEvent, damage: Num) -> (Num, Crit) {
        let s = &atk.snapshot.stats;
        if self.flags.mean_crit && !atk.info.hit_weak_point {
            let p = s[st::CR].clamp(0.0, 1.0);
            return (damage * (1.0 + p * s[st::CD]), Crit::Mean { p, cd: s[st::CD] });
        }
        let crit = atk.info.hit_weak_point || self.crit_roll(s[st::CR].pin());
        (if crit { damage * (1.0 + s[st::CD]) } else { damage }, Crit::Known(crit))
    }

    /// Был ли крит у удара, который сейчас обрабатывается (в подписке на урон по врагу или в
    /// обратном вызове атаки). При среднем крите исход разыгрывается здесь — ветвь боя через
    /// оракул, — и урон удара, урон боя и HP цели поправляются на разницу со средним.
    pub fn hit_crit(&mut self) -> bool {
        let Some(h) = self.hits.last().cloned() else {
            panic!("hit_crit outside of damage handling");
        };
        let Crit::Mean { p, cd } = h.crit else {
            let Crit::Known(c) = h.crit else { unreachable!() };
            return c;
        };
        let c = self.chance(p.pin());
        let base = h.damage / (1.0 + p * cd);
        let real = if c { base * (1.0 + cd) } else { base };
        let delta = real - h.damage;
        self.combat.total_damage += delta;
        let e = &mut self.combat.enemies[h.enemy];
        e.hp -= delta.val();
        e.damage_taken += delta.val();
        // разыгранный исход видят и остальные читатели этого удара
        let n = self.hits.len();
        self.hits[n - 1] = Hit { crit: Crit::Known(c), damage: real, ..h };
        c
    }

    /// Сработал ли эффект «при крите с шансом `prob`» у удара, который сейчас обрабатывается. При обходе
    /// ветвей крит разыгрывается вместе с уроном ([`Sim::hit_crit`]); иначе урон остаётся средним, а
    /// случайно только само срабатывание, как в gcsim с `-meancrit`.
    pub fn crit_proc(&mut self, key: &'static str, prob: f64) -> bool {
        match self.hits.last().expect("crit_proc outside of damage handling").crit {
            Crit::Mean { p, .. } if self.oracle.is_none() => match self.flags.fixed_rand {
                Some(_) => self.roll(key, p) && self.roll(key, prob),
                None => self.roll(key, p * prob),
            },
            _ => self.hit_crit() && self.roll(key, prob),
        }
    }

    /// What the hit being handled can deal and with what chance: one outcome, or two while the crit is not rolled.
    pub fn hit_outcomes(&self) -> Vec<(Num, Num)> {
        let h = self.hits.last().expect("hit_outcomes outside of damage handling");
        let Crit::Mean { p, cd } = h.crit else { return vec![(h.damage, num(1.0))] };
        let base = h.damage / (1.0 + p * cd);
        vec![(base, 1.0 - p), (base * (1.0 + cd), p)]
    }

    /// Урон удара, который сейчас обрабатывается: среднее, пока крит не разыгран.
    pub fn hit_damage(&self) -> Num {
        self.hits.last().expect("hit_damage outside of damage handling").damage
    }

    fn enemy_calc(&mut self, i: usize, atk: &mut AttackEvent, grp: f64) -> (Num, Crit) {
        if tag::is_direct(atk.info.attack_tag) {
            return self.enemy_calc_direct(i, atk, grp);
        }
        let mut dmg_bonus = lit(0.0);
        if !tag::is_reaction(atk.info.attack_tag) {
            let ele_per = atk.info.element.dmg_stat().map(|s| atk.snapshot.stats[s]).unwrap_or(num(0.0));
            dmg_bonus = ele_per + atk.snapshot.stats[st::DMGP];
        }
        let a = Self::base_value(atk);
        let base = atk.info.mult * a * (1.0 + atk.info.base_dmg_bonus) + atk.info.flat_dmg;
        let mut damage = base * (1.0 + dmg_bonus);
        Self::clamp_cr(atk);
        let (defmod, resmod) = self.def_res_mods(i, atk);
        damage *= defmod;
        damage *= resmod;
        let (mut damage, crit) = self.crit(atk, damage);
        if atk.info.amped {
            let em = atk.snapshot.stats[st::EM];
            let em_bonus = (2.78 * em) / (1400.0 + em);
            let react_bonus = self.react_bonus(atk.info.actor, &atk.info);
            damage *= atk.info.amp_mult * (1.0 + em_bonus + react_bonus);
        }
        damage *= grp;
        damage *= 1.0 + atk.info.elevation;
        (damage, crit)
    }

    fn enemy_calc_direct(&mut self, i: usize, atk: &mut AttackEvent, grp: f64) -> (Num, Crit) {
        let a = Self::base_value(atk);
        let mut damage = atk.info.mult * a * (1.0 + atk.info.base_dmg_bonus);
        let mult = match atk.info.attack_tag {
            tag::DIRECT_LUNAR_CHARGED => 3.0,
            tag::DIRECT_LUNAR_CRYSTALLIZE => 1.6,
            tag::DIRECT_STELLAR_CONDUCT => {
                let stacks = self.chars[atk.info.actor].tag(super::react::POLESTAR_FIELD_STACKS_KEY);
                super::react::STELLARCONDUCT_MULT[stacks as usize]
            }
            tag::DIRECT_STELLAR_SWIRL => 1.0 + self.custom(super::react::STELLAR_SWIRL_BONUS_MULT_KEY),
            _ => 1.0,
        };
        damage *= mult;
        let em = atk.snapshot.stats[st::EM];
        let em_bonus = (6.0 * em) / (2000.0 + em);
        let react_bonus = self.react_bonus(atk.info.actor, &atk.info);
        damage *= 1.0 + em_bonus + react_bonus;
        damage += atk.info.flat_dmg;
        let (defmod, resmod) = self.def_res_mods(i, atk);
        damage *= defmod;
        damage *= resmod;
        damage *= grp;
        damage *= 1.0 + atk.info.elevation;
        Self::clamp_cr(atk);
        self.crit(atk, damage)
    }

    /// Для обратных вызовов, которым нужен урон ударов по врагу без попадания в очередь.
    pub fn enemy_ref(&self, i: usize) -> &super::enemy::Enemy {
        &self.combat.enemies[i]
    }
}

pub fn _unused(_: &AttackCb) {}

crate::canon_struct!(HpDrop { drop_id, hp_percent });
crate::canon_struct!(Enemy {
    base,
    aura,
    level,
    resists,
    hp,
    max_hp,
    damage_taken,
    last_particle_drop,
    particle_drop_index,
    particle_drops,
    particle_threshold,
    particle_count,
    particle_element,
    mods,
    frozen_frames,
    queue,
    same_pools,
});
