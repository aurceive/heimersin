//! Персонаж в бою: общая часть (статы, модификаторы, энергия, хитлаг, перезарядки, свои
//! отложенные задачи) и набор умений [`Kit`], у каждого персонажа свой.

use std::any::Any;
use std::collections::BTreeMap;

use super::data::Canon as _;

use super::action::ActionInfo;
use super::combat::{AttackEvent, AttackInfo, Particle, Snapshot};
use super::event::{Args, Ev};
use super::mods::{self, Kind, Mod};
use super::task::{Queue, TaskFn};
use super::types::{
    Action, END_ACTION, Element, Failure, Params, Stats, TargetRef, WeaponClass, max_hp, st, tag, total_atk,
    total_def,
};
use super::Sim;
use crate::num::{Num, Real, lit, num};

/// Значение условия `.char.x` из gcsl.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value {
    Bool(bool),
    Int(i64),
    Float(f64),
}

/// Состояние умений персонажа (своё у каждого набора).
pub trait KitState: Any + Send + Sync {
    fn clone_box(&self) -> Box<dyn KitState>;
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
    /// Канонический вид: имя типа и поля.
    fn canon_state(&self, w: &mut super::data::Words);
}

impl<T: Any + Clone + Send + Sync + super::data::Canon> KitState for T {
    fn clone_box(&self) -> Box<dyn KitState> {
        Box::new(self.clone())
    }
    fn canon_state(&self, w: &mut super::data::Words) {
        std::any::type_name::<T>().canon(w);
        self.canon(w);
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl Clone for Box<dyn KitState> {
    fn clone(&self) -> Self {
        (**self).clone_box()
    }
}

pub type KResult<T> = Result<T, String>;

/// Умения персонажа. Значения по умолчанию — общие правила (шаблон персонажа gcsim).
pub trait Kit: Send + Sync {
    fn init(&self, _sim: &mut Sim, _c: usize) -> KResult<()> {
        Ok(())
    }
    fn attack(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        Err(format!("{}: action attack not implemented", sim.chars[c].key))
    }
    fn aimed(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        Err(format!("{}: action aimed not implemented", sim.chars[c].key))
    }
    fn charge(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        Err(format!("{}: action charge not implemented", sim.chars[c].key))
    }
    fn high_plunge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        super::kits::falls::plunge(self, sim, c, p, true)
    }
    fn low_plunge(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        super::kits::falls::plunge(self, sim, c, p, false)
    }
    /// The plunge after the high jump of Xianyun.
    fn fall(&self, sim: &mut Sim, c: usize, p: &Params, high: bool) -> KResult<ActionInfo> {
        super::kits::falls::plain(sim, c, p, high)
    }
    fn skill(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        Err(format!("{}: action skill not implemented", sim.chars[c].key))
    }
    fn burst(&self, sim: &mut Sim, c: usize, _p: &Params) -> KResult<ActionInfo> {
        Err(format!("{}: action burst not implemented", sim.chars[c].key))
    }
    fn dash(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        Ok(sim.default_dash(c, p))
    }
    fn jump(&self, sim: &mut Sim, c: usize, p: &Params) -> KResult<ActionInfo> {
        sim.default_jump(c, p)
    }
    fn walk(&self, _sim: &mut Sim, _c: usize, p: &Params) -> KResult<ActionInfo> {
        let f = p.get("f").copied().unwrap_or(1) as i32;
        Ok(ActionInfo::new(f, |_, _, &f| f, f, f, super::types::AnimState::Walk))
    }
    fn action_stam(&self, sim: &Sim, c: usize, a: Action, _p: &Params) -> f64 {
        sim.default_action_stam(c, a)
    }
    fn action_ready(&self, sim: &mut Sim, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        sim.default_action_ready(c, a, p)
    }
    /// The series of normal attacks doesn't start anew after another action.
    fn keeps_series(&self, _sim: &Sim, _c: usize) -> bool {
        false
    }
    /// Others can heal the character.
    fn takes_healing(&self) -> bool {
        true
    }
    /// Healing by others turns into this part of it as a Bond of Life now.
    fn heals_into_debt(&self, _sim: &Sim, _c: usize) -> Option<f64> {
        None
    }
    /// The Nightsoul's Blessing cannot end during this animation of the character on the field.
    fn blessing_holds(&self, _s: super::types::AnimState) -> bool {
        false
    }
    /// The time of the Nightsoul's Blessing is up.
    fn blessing_ends(&self, sim: &mut Sim, c: usize) {
        sim.exit_blessing(c);
    }
    fn next_queue_item_is_valid(&self, sim: &Sim, c: usize, _k: usize, a: Action, _p: &Params) -> KResult<()> {
        sim.default_next_queue_item_is_valid(c, a)
    }
    fn snapshot(&self, sim: &mut Sim, c: usize, ai: &mut AttackInfo) -> Snapshot {
        sim.default_snapshot(c, ai)
    }
    fn condition(&self, sim: &Sim, c: usize, fields: &[String]) -> KResult<Value> {
        Err(format!("invalid character condition: .{}.{}", sim.chars[c].key, fields.join(".")))
    }
    fn animation_start_delay(&self, _sim: &Sim, _c: usize, _k: &str) -> i32 {
        0
    }
    /// Чья перезарядка у действия для внешних вопросов (условия, сброс и сокращение извне):
    /// у Одетты навык во время повторного каста — это особый навык.
    fn cd_action(&self, _sim: &Sim, _c: usize, a: Action) -> Action {
        a
    }
    /// What resets or shortens the cooldown of this action does the same to another one.
    fn cd_twin(&self, _a: Action) -> Option<Action> {
        None
    }
}

/// Телосложение (длины рывка и прыжка).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Body {
    Boy,
    Girl,
    Male,
    Lady,
    Loli,
}

#[derive(Debug, Clone)]
pub struct WeaponProfile {
    pub key: String,
    pub class: WeaponClass,
    pub refine: i64,
    pub level: i64,
    pub max_level: i64,
    pub params: BTreeMap<String, i64>,
}

#[derive(Clone)]
pub struct Char {
    pub index: usize,
    pub key: String,
    pub element: Element,
    pub level: i64,
    pub max_level: i64,
    pub cons: i64,
    pub ascension: i64,
    /// Обычная атака, навык, взрыв.
    pub talents: [i64; 3],
    pub weapon: WeaponProfile,
    pub body: Body,
    pub normal_con: i64,
    pub skill_con: i64,
    pub burst_con: i64,
    pub moonsign: i64,
    pub is_hexerei: bool,
    pub sets: BTreeMap<String, i64>,
    pub particle_delay: i32,
    pub energy: Num,
    pub energy_max: f64,
    pub normal_hit_num: i64,
    pub normal_counter: i64,
    pub tags: BTreeMap<String, i64>,
    pub base_stats: Stats,
    pub mods: Vec<Mod>,
    pub remaining_dash_cd: i32,
    pub dash_lockout: bool,
    pub sealed: bool,
    pub time_passed: i32,
    pub frozen_frames: i32,
    pub queue: Queue,
    cd_started: [i32; END_ACTION],
    cd_gen: [u64; END_ACTION],
    cd_queue: [Vec<i32>; END_ACTION],
    charges: [i32; END_ACTION],
    extra_charges: [i32; END_ACTION],
    /// HP as a share of the max.
    pub hp_ratio: Num,
    /// Not at full HP.
    pub hurt: bool,
    /// Bond of Life as a share of the max HP: healing clears it before it restores HP.
    pub hp_debt: Num,
    pub kit: &'static dyn Kit,
    pub state: Box<dyn KitState>,
    /// Состояния оружия и сетов.
    pub ext: Vec<Box<dyn KitState>>,
}

impl Char {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        key: String,
        element: Element,
        level: i64,
        max_level: i64,
        cons: i64,
        talents: [i64; 3],
        weapon: WeaponProfile,
        base_stats: Stats,
        kit: &'static dyn Kit,
    ) -> Char {
        Char {
            index: 0,
            key,
            element,
            level,
            max_level,
            cons,
            ascension: 0,
            talents,
            weapon,
            body: Body::Girl,
            normal_con: -1,
            skill_con: -1,
            burst_con: -1,
            moonsign: 0,
            is_hexerei: false,
            sets: BTreeMap::new(),
            particle_delay: 100,
            energy: lit(0.0),
            energy_max: 0.0,
            normal_hit_num: 0,
            normal_counter: 0,
            tags: BTreeMap::new(),
            base_stats,
            mods: Vec::new(),
            remaining_dash_cd: 0,
            dash_lockout: false,
            sealed: false,
            time_passed: 0,
            frozen_frames: 0,
            queue: Queue::default(),
            cd_started: [0; END_ACTION],
            cd_gen: [0; END_ACTION],
            cd_queue: Default::default(),
            charges: [1; END_ACTION],
            extra_charges: [0; END_ACTION],
            hp_ratio: lit(0.0),
            hurt: false,
            hp_debt: lit(0.0),
            kit,
            state: Box::new(()),
            ext: Vec::new(),
        }
    }
    pub fn tag(&self, k: &str) -> i64 {
        self.tags.get(k).copied().unwrap_or(0)
    }
    pub fn set_tag(&mut self, k: &str, v: i64) {
        self.tags.insert(k.to_string(), v);
    }
    pub fn status_active(&self, key: &str, f: i32) -> bool {
        mods::find_active(&self.mods, key, f).is_some()
    }
    pub fn status_expiry(&self, key: &str) -> i32 {
        mods::find(&self.mods, key).map(|i| self.mods[i].expiry()).unwrap_or(0)
    }
    pub fn status_duration(&self, key: &str, f: i32) -> i32 {
        match mods::find(&self.mods, key) {
            Some(i) if self.mods[i].expiry() > f => self.mods[i].expiry() - f,
            _ => 0,
        }
    }
    pub fn paused(&self) -> bool {
        self.frozen_frames > 0
    }
    fn cons_check(&self) {
        let unset = [self.normal_con, self.skill_con, self.burst_con].iter().filter(|&&v| v < 0).count();
        assert!(unset == 1, "cons not set properly for {}", self.key);
    }
    pub fn talent_attack(&self) -> i64 {
        self.cons_check();
        let mut add = -1;
        if self.tag("childe-talent-passive") > 0 {
            add += 1;
        }
        if self.normal_con > 0 && self.cons >= self.normal_con {
            add += 3;
        }
        self.talents[0] + add.min(4)
    }
    pub fn talent_skill(&self) -> i64 {
        self.cons_check();
        let mut add = -1;
        if self.tag("skirk-talent-passive") > 0 {
            add += 1;
        }
        if self.tag("lohen-high-spirits") > 0 {
            add += 1;
        }
        if self.skill_con > 0 && self.cons >= self.skill_con {
            add += 3;
        }
        self.talents[1] + add.min(4)
    }
    pub fn talent_burst(&self) -> i64 {
        self.cons_check();
        let mut add = -1;
        if self.burst_con > 0 && self.cons >= self.burst_con {
            add += 3;
        }
        self.talents[2] + add.min(4)
    }
    pub fn charges(&self, a: Action) -> i32 {
        self.charges[a as usize]
    }
    pub fn cooldown(&self, a: Action, f: i32) -> i32 {
        let q = &self.cd_queue[a as usize];
        if q.is_empty() {
            return 0;
        }
        self.cd_started[a as usize] + q[0] - f
    }
    pub fn reset_normal_counter(&mut self) {
        self.normal_counter = 0;
    }
    pub fn advance_normal_index(&mut self) {
        self.normal_counter += 1;
        if self.normal_counter == self.normal_hit_num {
            self.normal_counter = 0;
        }
    }
    pub fn next_normal_counter(&self) -> i64 {
        self.normal_counter + 1
    }
}

impl Sim {
    pub fn kit_state<T: 'static>(&mut self, c: usize) -> &mut T {
        (*self.chars[c].state).as_any_mut().downcast_mut::<T>().expect("kit state type")
    }
    pub fn kit_state_ref<T: 'static>(&self, c: usize) -> &T {
        (*self.chars[c].state).as_any().downcast_ref::<T>().expect("kit state type")
    }
    /// Состояние оружия или сета персонажа; создаётся при первом обращении.
    pub fn ext<T: KitState + Clone + Default>(&mut self, c: usize) -> &mut T {
        let ext = &mut self.chars[c].ext;
        let i = match ext.iter().position(|b| (**b).as_any().is::<T>()) {
            Some(i) => i,
            None => {
                ext.push(Box::new(T::default()));
                ext.len() - 1
            }
        };
        (*ext[i]).as_any_mut().downcast_mut::<T>().unwrap()
    }
    pub fn ext_ref<T: KitState + Clone + Default>(&self, c: usize) -> Option<&T> {
        self.chars[c].ext.iter().find_map(|b| (**b).as_any().downcast_ref::<T>())
    }

    // --- модификаторы ---

    pub fn add_status(&mut self, c: usize, key: &str, dur: i32, hitlag: bool) {
        let f = self.f;
        mods::add(&mut self.chars[c].mods, Mod::status(key, dur, hitlag, f), f);
        self.note_set(Some(c), key, dur);
    }
    /// Добавляет модификатор статов, атаки, перезарядки или реакций; срок — от текущего кадра.
    pub fn add_mod(&mut self, c: usize, mut m: Mod) {
        let f = self.f;
        m.set_expiry(f);
        if self.trace.is_some() {
            self.note_set(Some(c), &m.key, m.dur);
        }
        mods::add(&mut self.chars[c].mods, m, f);
    }
    pub fn add_stat_mod(&mut self, c: usize, m: Mod) {
        self.add_mod(c, m);
    }
    pub fn delete_mod(&mut self, c: usize, key: &str) {
        mods::delete(&mut self.chars[c].mods, key);
    }
    pub fn status_active(&self, c: usize, key: &str) -> bool {
        self.chars[c].status_active(key, self.f)
    }
    /// Сколько кадров ещё действует модификатор с ключом; 0 — не действует.
    pub fn mod_duration(&self, c: usize, key: &str) -> i32 {
        let ch = &self.chars[c];
        mods::find_active(&ch.mods, key, self.f).map_or(0, |i| (ch.mods[i].expiry() - self.f).max(0))
    }
    /// Сколько в отряде героев ведьминого круга.
    pub fn hexerei_count(&self) -> usize {
        self.chars.iter().filter(|c| c.is_hexerei).count()
    }
    pub fn extend_status(&mut self, c: usize, key: &str, ext: i32) -> bool {
        let f = self.f;
        match mods::find_active(&self.chars[c].mods, key, f) {
            Some(i) => {
                self.chars[c].mods[i].extend(ext);
                true
            }
            None => false,
        }
    }

    /// Статы со всеми действующими модификаторами; истёкшие модификаторы статов удаляются.
    pub fn char_stats(&mut self, c: usize) -> Stats {
        let f = self.f;
        let ended = |m: &Mod| matches!(m.kind, Kind::Stat { .. }) && m.expiry() <= f && m.expiry() != -1;
        let mut stats = self.chars[c].base_stats;
        let mut any = false;
        for m in &self.chars[c].mods {
            if ended(m) {
                any = true;
                continue;
            }
            if let Kind::Stat { amount, .. } = &m.kind {
                if let Some(a) = amount.call(self) {
                    for (s, v) in stats.iter_mut().zip(a.iter()) {
                        *s += *v;
                    }
                }
            }
        }
        if any {
            self.chars[c].mods.retain(|m| !ended(m));
        }
        stats
    }
    /// Один стат с действующими модификаторами (без удаления истёкших).
    pub fn char_stat(&self, c: usize, s: usize) -> Num {
        let ch = &self.chars[c];
        let mut v = ch.base_stats[s];
        for m in ch.mods.iter() {
            if let Kind::Stat { stat, amount, .. } = &m.kind {
                if stat.is_some_and(|x| x != s) {
                    continue;
                }
                if m.active(self.f) {
                    if let Some(a) = amount.call(self) {
                        v += a[s];
                    }
                }
            }
        }
        v
    }
    pub fn non_extra_stat(&self, c: usize, s: usize) -> Num {
        let ch = &self.chars[c];
        let mut v = ch.base_stats[s];
        for m in ch.mods.iter() {
            if let Kind::Stat { stat, extra, amount } = &m.kind {
                if stat.is_some_and(|x| x != s) || *extra {
                    continue;
                }
                if m.active(self.f) {
                    if let Some(a) = amount.call(self) {
                        v += a[s];
                    }
                }
            }
        }
        v
    }
    pub fn select_stat(&self, c: usize, non_extra: bool, which: &[usize]) -> Stats {
        let ch = &self.chars[c];
        let mut out = super::types::zero_stats();
        for &k in which {
            out[k] += ch.base_stats[k];
        }
        for m in ch.mods.iter() {
            if let Kind::Stat { stat, extra, amount } = &m.kind {
                if stat.is_some_and(|x| !which.contains(&x)) {
                    continue;
                }
                if non_extra && *extra {
                    continue;
                }
                if m.active(self.f) {
                    if let Some(a) = amount.call(self) {
                        for &k in which {
                            out[k] += a[k];
                        }
                    }
                }
            }
        }
        out
    }
    pub fn char_max_hp(&self, c: usize) -> Num {
        max_hp(&self.select_stat(c, false, &[st::BASE_HP, st::HPP, st::HP]))
    }
    pub fn char_total_atk(&self, c: usize) -> Num {
        total_atk(&self.select_stat(c, false, &[st::BASE_ATK, st::ATKP, st::ATK]))
    }
    pub fn char_total_def(&self, c: usize, non_extra: bool) -> Num {
        total_def(&self.select_stat(c, non_extra, &[st::BASE_DEF, st::DEFP, st::DEF]))
    }

    pub fn snapshot(&mut self, c: usize, ai: &mut AttackInfo) -> Snapshot {
        let kit = self.chars[c].kit;
        kit.snapshot(self, c, ai)
    }
    pub fn default_snapshot(&mut self, c: usize, ai: &mut AttackInfo) -> Snapshot {
        let mut s = Snapshot { stats: super::types::zero_stats(), char_lvl: self.chars[c].level, source_frame: self.f };
        s.stats = self.char_stats(c);
        self.note_snapshot(c);
        if !ai.ignore_infusion {
            let inf = self.infused(c, ai.attack_tag);
            if inf != Element::None {
                ai.element = inf;
            }
        }
        s
    }

    /// Модификаторы атаки: прибавки к снимку статов удара по цели `t`.
    pub fn apply_attack_mods(&mut self, c: usize, a: &mut AttackEvent, t: TargetRef) {
        if tag::is_reaction(a.info.attack_tag) && !tag::is_direct(a.info.attack_tag) {
            return;
        }
        self.note_attack(a, t);
        let f = self.f;
        let ended = |m: &Mod| matches!(m.kind, Kind::Attack(_)) && m.expiry() <= f && m.expiry() != -1;
        let mut any = false;
        for m in &self.chars[c].mods {
            if ended(m) {
                any = true;
                continue;
            }
            if let Kind::Attack(amount) = &m.kind {
                if let Some(v) = amount.call(self, a, t) {
                    for (s, x) in a.snapshot.stats.iter_mut().zip(v.iter()) {
                        *s += *x;
                    }
                }
            }
        }
        if any {
            self.chars[c].mods.retain(|m| !ended(m));
        }
    }

    pub fn react_bonus(&mut self, c: usize, ai: &AttackInfo) -> Num {
        let f = self.f;
        let mut amt = lit(0.0);
        let ended = |m: &Mod| matches!(m.kind, Kind::ReactBonus(_)) && !m.active(f);
        let mut any = false;
        for m in &self.chars[c].mods {
            if ended(m) {
                any = true;
                continue;
            }
            if let Kind::ReactBonus(amount) = &m.kind {
                amt += amount.call(self, ai);
            }
        }
        if any {
            self.chars[c].mods.retain(|m| !ended(m));
        }
        amt
    }

    pub fn cd_reduction(&mut self, c: usize, a: Action, dur: i32) -> i32 {
        let f = self.f;
        let mut cd = 1.0;
        let n = self.chars[c].mods.len();
        let mut keep = Vec::with_capacity(n);
        for i in 0..n {
            let m = &self.chars[c].mods[i];
            if let Kind::Cooldown(amount) = &m.kind {
                if !m.active(f) {
                    keep.push(false);
                    continue;
                }
                let amount = amount.clone();
                cd += amount.call(self, a);
            }
            keep.push(true);
        }
        let mut it = keep.into_iter();
        self.chars[c].mods.retain(|_| it.next().unwrap());
        (dur as f64 * cd) as i32
    }

    // --- энергия ---

    pub fn add_energy(&mut self, c: usize, src: &str, e: f64) {
        if self.edist.is_some() {
            self.dist_add(c, e, true);
            self.emit(Ev::EnergyChange, &mut Args::Energy { char: c, pre: f64::NAN, change: e, src, particle: false });
            return;
        }
        let ch = &mut self.chars[c];
        let pre = ch.energy.val();
        ch.energy = (ch.energy + e).min(ch.energy_max).max(0.0);
        self.note_energy(c, e, false);
        self.emit(Ev::EnergyChange, &mut Args::Energy { char: c, pre, change: e, src, particle: false });
    }
    pub fn consume_energy(&mut self, c: usize, delay: i32) {
        let amt = self.chars[c].energy_max;
        self.consume_energy_partial(c, delay, amt);
    }
    pub fn consume_energy_partial(&mut self, c: usize, delay: i32, amount: f64) {
        fn consume(sim: &mut Sim, &(c, amount): &(usize, f64)) {
            if sim.edist.is_some() {
                sim.dist_consume(c, amount);
                sim.emit(Ev::EnergyBurst, &mut Args::EnergyBurst { char: c, pre: f64::NAN, cost: amount });
                return;
            }
            let pre = sim.chars[c].energy.val();
            sim.chars[c].energy = (sim.chars[c].energy - amount).max(0.0);
            sim.note_energy(c, -amount, false);
            sim.emit(Ev::EnergyBurst, &mut Args::EnergyBurst { char: c, pre, cost: amount });
        }
        if delay == 0 {
            consume(self, &(c, amount));
        } else {
            self.add_task((c, amount), consume, delay);
        }
    }
    pub fn receive_particle(&mut self, c: usize, p: &Particle, active: bool, party: usize) {
        let amt = self.particle_energy(c, p, active, party) * (1.0 - self.flags.energy_cut);
        if self.edist.is_some() {
            let amt = amt.val();
            self.dist_add(c, amt, false);
            self.emit(Ev::EnergyChange, &mut Args::Energy { char: c, pre: f64::NAN, change: amt, src: &p.source, particle: true });
            return;
        }
        let ch = &mut self.chars[c];
        let pre = ch.energy.val();
        ch.energy = (ch.energy + amt).min(ch.energy_max);
        self.note_energy(c, amt.val(), true);
        self.emit(Ev::EnergyChange, &mut Args::Energy { char: c, pre, change: amt.val(), src: &p.source, particle: true });
    }

    /// Энергия персонажа от частицы: по стихии, полю и ER в этот момент.
    pub fn particle_energy(&self, c: usize, p: &Particle, active: bool, party: usize) -> Num {
        let mut r = 1.0;
        if !active {
            r = 1.0 - 0.1 * party as f64;
        }
        let mut amt = if p.ele == self.chars[c].element {
            3.0
        } else if p.ele == Element::None {
            2.0
        } else {
            1.0
        };
        amt *= r;
        let er = self.char_stat(c, st::ER);
        num(amt) * er * p.num
    }

    // --- хитлаг и свои задачи персонажа ---

    /// Задача персонажа: её время останавливает хитлаг персонажа. Функция без захвата и её данные.
    pub fn queue_char_task<D: super::data::Data>(&mut self, c: usize, d: D, f: fn(&mut Sim, &D), delay: i32) {
        if delay == 0 {
            f(self, &d);
            return;
        }
        let now = self.f;
        self.chars[c].queue.add(now, super::task::task(d, f), delay, self.end.cause);
    }
    pub fn queue_char_task_fn(&mut self, c: usize, f: TaskFn, delay: i32) {
        if delay == 0 {
            f.call(self);
            return;
        }
        let now = self.f;
        self.chars[c].queue.add(now, f, delay, self.end.cause);
    }
    pub(super) fn char_tick(&mut self, c: usize) {
        let ch = &mut self.chars[c];
        if ch.frozen_frames > 0 {
            ch.frozen_frames -= 1;
        } else {
            ch.time_passed += 1;
        }
        loop {
            let now = self.f;
            let Some((t, cause)) = self.chars[c].queue.pop_due(now) else { break };
            self.caused(cause, |sim| t.call(sim));
        }
    }
    pub fn char_apply_hitlag(&mut self, c: usize, factor: f64, dur: f64) {
        let f = self.f;
        let ch = &mut self.chars[c];
        let new = (dur * (1.0 - factor)).ceil() as i32;
        let old = ch.frozen_frames;
        ch.frozen_frames = new.max(ch.frozen_frames);
        let ext = ch.frozen_frames - old;
        mods::extend_hitlag(&mut ch.mods, ext, f);
        ch.queue.extend(ext);
    }

    // --- перезарядки (шаблон) ---

    pub fn set_cd(&mut self, c: usize, a: Action, dur: i32) {
        let modified = self.cd_reduction(c, a, dur);
        let ch = &mut self.chars[c];
        ch.cd_queue[a as usize].push(modified);
        if ch.cd_queue[a as usize].len() == 1 {
            self.start_cd_worker(c, a);
        }
        let ch = &mut self.chars[c];
        ch.charges[a as usize] -= 1;
        assert!(ch.charges[a as usize] >= 0, "unexpected charges less than 0: {} {a:?}", ch.key);
    }
    pub fn set_cd_with_delay(&mut self, c: usize, a: Action, dur: i32, delay: i32) {
        if delay == 0 {
            self.set_cd(c, a, dur);
            return;
        }
        self.add_task((c, a, dur), |sim, &(c, a, dur)| sim.set_cd(c, a, dur), delay);
    }
    pub fn set_num_charges(&mut self, c: usize, a: Action, num: i32) {
        self.chars[c].extra_charges[a as usize] = num - 1;
        self.chars[c].charges[a as usize] = num;
    }
    fn start_cd_worker(&mut self, c: usize, a: Action) {
        let ai = a as usize;
        let ch = &mut self.chars[c];
        if ch.cd_queue[ai].is_empty() {
            return;
        }
        ch.cd_started[ai] = self.f;
        ch.cd_gen[ai] += 1;
        let serial = ch.cd_gen[ai];
        let delay = ch.cd_queue[ai][0];
        self.add_task(
            (c, a, serial),
            |sim, &(c, a, serial)| {
                let ai = a as usize;
                let ch = &mut sim.chars[c];
                if ch.cd_gen[ai] != serial {
                    return;
                }
                assert!(!ch.cd_queue[ai].is_empty(), "cd queue is empty");
                ch.charges[ai] += 1;
                ch.cd_queue[ai].remove(0);
                assert!(ch.charges[ai] <= 1 + ch.extra_charges[ai], "charges > max");
                if !ch.cd_queue[ai].is_empty() {
                    sim.start_cd_worker(c, a);
                }
            },
            delay,
        );
    }
    pub fn reset_action_cooldown(&mut self, c: usize, a: Action) {
        let ai = a as usize;
        let ch = &mut self.chars[c];
        if ch.charges[ai] == 1 + ch.extra_charges[ai] {
            return;
        }
        ch.charges[ai] += 1;
        ch.cd_queue[ai].remove(0);
        ch.cd_started[ai] = self.f;
        ch.cd_gen[ai] += 1;
        if !ch.cd_queue[ai].is_empty() {
            self.start_cd_worker(c, a);
        }
    }
    /// Идущая перезарядка начинается заново с длиной `dur`; зарядов столько же.
    pub fn discard_action_cooldown(&mut self, c: usize, a: Action, dur: i32) {
        let ai = a as usize;
        let ch = &self.chars[c];
        if ch.charges[ai] == 1 + ch.extra_charges[ai] || ch.cd_queue[ai].is_empty() {
            return;
        }
        let modified = self.cd_reduction(c, a, dur);
        let f = self.f;
        let ch = &mut self.chars[c];
        ch.cd_queue[ai].remove(0);
        ch.cd_started[ai] = f;
        ch.cd_gen[ai] += 1;
        ch.cd_queue[ai].push(modified);
        self.start_cd_worker(c, a);
    }
    /// Заряды действия без оглядки на набор умений.
    pub fn raw_charges(&self, c: usize, a: Action) -> i32 {
        self.chars[c].charges[a as usize]
    }
    pub fn reduce_action_cooldown(&mut self, c: usize, a: Action, v: i32) {
        let ai = a as usize;
        let ch = &mut self.chars[c];
        if ch.charges[ai] == 1 + ch.extra_charges[ai] {
            return;
        }
        let remain = ch.cd_started[ai] + ch.cd_queue[ai][0] - self.f;
        if v >= remain {
            self.reset_action_cooldown(c, a);
            return;
        }
        ch.cd_queue[ai][0] = remain - v;
        self.start_cd_worker(c, a);
    }

    /// Перезарядка, заряды, сброс и сокращение — как их видят другие (через набор умений).
    pub fn char_cooldown(&self, c: usize, a: Action) -> i32 {
        let a = self.chars[c].kit.cd_action(self, c, a);
        self.chars[c].cooldown(a, self.f)
    }
    pub fn char_charges(&self, c: usize, a: Action) -> i32 {
        let a = self.chars[c].kit.cd_action(self, c, a);
        self.chars[c].charges(a)
    }
    pub fn char_reset_cd(&mut self, c: usize, a: Action) {
        let a = self.chars[c].kit.cd_action(self, c, a);
        self.reset_action_cooldown(c, a);
        if let Some(b) = self.chars[c].kit.cd_twin(a) {
            self.reset_action_cooldown(c, b);
        }
    }
    pub fn char_reduce_cd(&mut self, c: usize, a: Action, v: i32) {
        let a = self.chars[c].kit.cd_action(self, c, a);
        self.reduce_action_cooldown(c, a, v);
        if let Some(b) = self.chars[c].kit.cd_twin(a) {
            self.reduce_action_cooldown(c, b, v);
        }
    }

    pub fn default_action_ready(&mut self, c: usize, a: Action, p: &Params) -> (bool, Failure) {
        if a == Action::Burst && !self.flags.ignore_burst_energy {
            // при распределении энергия ветвит бой — только если она решает: без зарядов взрыв
            // не готов всё равно, и меняется лишь причина (её никто не читает) — тогда без ветви
            let decides = self.edist.is_none() || self.chars[c].charges[a as usize] > 0;
            let full = if decides { self.energy_full(c) } else { self.energy_maybe_full(c) };
            if !full {
                return (false, Failure::InsufficientEnergy);
            }
        }
        let ch = &self.chars[c];
        match a {
            Action::Burst => {
                if ch.charges[a as usize] <= 0 {
                    return (false, Failure::BurstCd);
                }
            }
            Action::Skill => {
                if ch.charges[a as usize] <= 0 {
                    return (false, Failure::SkillCd);
                }
            }
            Action::Charge => {
                if self.player.stam < self.abil_stam_cost(c, a, p) {
                    return (false, Failure::InsufficientStamina);
                }
            }
            Action::Dash => {
                if self.player.stam < self.abil_stam_cost(c, a, p) {
                    return (false, Failure::InsufficientStamina);
                }
                let pl = &self.player;
                if pl.active == c && pl.dash_lockout && pl.dash_cd_expiration > self.f {
                    return (false, Failure::DashCd);
                }
                if pl.active != c && ch.dash_lockout && ch.remaining_dash_cd > 0 {
                    return (false, Failure::DashCd);
                }
            }
            _ => {}
        }
        (true, Failure::None)
    }
    pub fn default_action_stam(&self, c: usize, a: Action) -> f64 {
        match a {
            Action::Charge => match self.chars[c].weapon.class {
                WeaponClass::Sword => 20.0,
                WeaponClass::Spear => 25.0,
                WeaponClass::Catalyst => 50.0,
                _ => 0.0,
            },
            Action::Dash => 18.0,
            _ => 0.0,
        }
    }
    pub fn default_next_queue_item_is_valid(&self, c: usize, a: Action) -> KResult<()> {
        if a == Action::Charge
            && matches!(self.chars[c].weapon.class, WeaponClass::Sword | WeaponClass::Spear)
            && self.chars[self.player.active].normal_counter == 0
        {
            return Err("need to use attack right before charge".into());
        }
        Ok(())
    }
}

impl super::data::Canon for Box<dyn KitState> {
    fn canon(&self, w: &mut super::data::Words) {
        (**self).canon_state(w);
    }
}

crate::canon_enum!(Body);
crate::canon_struct!(WeaponProfile { key, class, refine, level, max_level, params });

impl super::data::Canon for Char {
    fn canon(&self, w: &mut super::data::Words) {
        let Char {
            index,
            key,
            element,
            level,
            max_level,
            cons,
            ascension,
            talents,
            weapon,
            body,
            normal_con,
            skill_con,
            burst_con,
            moonsign,
            is_hexerei,
            sets,
            particle_delay,
            energy,
            energy_max,
            normal_hit_num,
            normal_counter,
            tags,
            base_stats,
            mods,
            remaining_dash_cd,
            dash_lockout,
            sealed,
            time_passed,
            frozen_frames,
            queue,
            cd_started,
            cd_gen,
            cd_queue,
            charges,
            extra_charges,
            hp_ratio,
            hurt,
            hp_debt,
            kit,
            state,
            ext,
        } = self;
        (index, key, element, level, max_level, cons, ascension).canon(w);
        (talents, weapon, body, normal_con, skill_con, burst_con, moonsign).canon(w);
        (is_hexerei, sets, particle_delay, energy_max, normal_hit_num, normal_counter).canon(w);
        energy.canon(w);
        (tags, base_stats, mods, remaining_dash_cd, dash_lockout, sealed).canon(w);
        w.stamp(*time_passed as i64);
        // начало перезарядки важно, только пока она идёт
        for (t, q) in cd_started.iter().zip(cd_queue.iter()) {
            if q.is_empty() {
                w.word(0);
            } else {
                w.word(1);
                w.stamp(*t as i64);
            }
        }
        (frozen_frames, queue, cd_gen, cd_queue, charges, extra_charges).canon(w);
        (hp_ratio, hurt, hp_debt, state, ext).canon(w);
        w.word(*kit as *const dyn Kit as *const () as usize as u64);
    }
}
