//! Атаки: описание удара, снимок статов, форма, отложенное применение по целям; цели и гаджеты.

use std::collections::BTreeMap;

use super::event::{Args, Ev};
use super::geom::{self, Circle, Point, Rect, Shape, DEFAULT_DIR};
use super::types::{Durability, Element, Stats, StrikeType, TargetKind, TargetRef, zero_stats};
use super::Sim;
use crate::num::{Num, lit};
use crate::sim::tables::icd;

/// Частица энергии.
#[derive(Debug, Clone)]
pub struct Particle {
    pub source: String,
    pub num: f64,
    pub ele: Element,
}

#[derive(Debug, Clone, Default)]
pub struct AttackInfo {
    pub actor: usize,
    pub damage_src: i32,
    pub abil: String,
    pub attack_tag: u8,
    pub additional_tags: Vec<u8>,
    pub poise_dmg: f64,
    pub icd_tag: u16,
    pub icd_group: u16,
    pub element: Element,
    pub durability: Durability,
    pub no_impulse: bool,
    pub hit_weak_point: bool,
    pub base_dmg_bonus: Num,
    pub elevation: Num,
    pub mult: Num,
    pub strike_type: StrikeType,
    pub use_def: bool,
    pub use_hp: bool,
    pub use_em: bool,
    pub flat_dmg: Num,
    pub ignore_def_percent: f64,
    pub ignore_infusion: bool,
    pub amped: bool,
    pub amp_mult: f64,
    pub amp_type: &'static str,
    pub catalyzed: bool,
    pub catalyzed_type: &'static str,
    pub source_is_sim: bool,
    pub hitlag_halt_frames: f64,
    pub hitlag_factor: f64,
    pub can_be_defense_halted: bool,
    pub is_deployable: bool,
    pub hitlag_on_headshot_only: bool,
}

impl Default for Element {
    fn default() -> Self {
        Element::None
    }
}

#[derive(Debug, Clone)]
pub struct Snapshot {
    pub stats: Stats,
    pub char_lvl: i64,
    pub source_frame: i32,
}

impl Default for Snapshot {
    fn default() -> Self {
        Snapshot { stats: zero_stats(), char_lvl: 0, source_frame: 0 }
    }
}

/// Результат удара для обратных вызовов. Был ли крит — [`Sim::hit_crit`]: при среднем крите
/// исход разыгрывается, только когда его спрашивают, и `damage` здесь — среднее.
pub struct AttackCb<'a> {
    pub target: TargetRef,
    pub atk: &'a AttackEvent,
    pub damage: Num,
}

/// The group of Lohen's normal and charged attacks, which gcsim does not have: every other hit, six times in five
/// seconds.
pub const GROUP_LOHEN: u16 = icd::ICD_RESET.len() as u16;
const LOHEN_ELE: &[f64] = &[1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0];

/// Frames until the counter starts anew, and what the hits of the group apply and deal in turn.
fn icd_rule(grp: u16) -> (i32, &'static [f64], &'static [f64]) {
    match grp {
        GROUP_LOHEN => (300, LOHEN_ELE, &[1.0]),
        _ => (icd::ICD_RESET[grp as usize], icd::ICD_ELE[grp as usize], icd::ICD_DMG[grp as usize]),
    }
}

/// Крит удара: известен или пока только средний (вероятность и критический урон).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Crit {
    Known(bool),
    Mean { p: Num, cd: Num },
}

impl super::data::Canon for Crit {
    fn canon(&self, w: &mut super::data::Words) {
        match *self {
            Crit::Known(c) => (0u64, c).canon(w),
            Crit::Mean { p, cd } => (1u64, p, cd).canon(w),
        }
    }
}

/// Удар, который сейчас обрабатывается: подписки на урон и обратные вызовы атаки.
#[derive(Clone, Debug)]
pub struct Hit {
    pub enemy: usize,
    pub crit: Crit,
    pub damage: Num,
}

crate::fn_kind!(
    /// Обратный вызов атаки (после попадания).
    CbObj, CbFn, cb_fn, fn(sim: &mut Sim, a: &AttackCb<'_>)
);

/// Обратный вызов атаки: функция без захвата и её данные.
pub fn cb<D: super::data::Data>(d: D, f: fn(&mut Sim, &AttackCb<'_>, &D)) -> Option<CbFn> {
    Some(cb_fn(d, f))
}

#[derive(Debug, Clone)]
pub struct AttackPattern {
    pub shape: Shape,
    /// Пропускаемые виды целей: враги, игрок, гаджеты.
    pub skip: [bool; 3],
    pub ignored: Vec<i32>,
}

impl AttackPattern {
    pub fn skips(&self, k: TargetKind) -> bool {
        self.skip[k as usize]
    }
}

#[derive(Clone)]
pub struct AttackEvent {
    pub info: AttackInfo,
    pub pattern: AttackPattern,
    pub snapshot: Snapshot,
    pub source_frame: i32,
    pub callbacks: Vec<CbFn>,
    pub reacted: bool,
}

/// Откуда считается положение формы: цель (со своим направлением) или точка.
#[derive(Debug, Clone, Copy)]
pub enum Pos {
    Target(TargetRef),
    Point(Point),
}

/// Общая часть цели: хитбокс, ключ, метки, жизнь, направление, счётчики ICD.
#[derive(Debug, Clone)]
pub struct TargetBase {
    pub key: i32,
    pub hitbox: Circle,
    pub tags: BTreeMap<String, i64>,
    pub alive: bool,
    pub direction: Point,
    pub icd_on_timer: BTreeMap<(usize, u16, u16), bool>,
    pub icd_counter: BTreeMap<(usize, u16, u16), usize>,
    pub icd_dmg_on_timer: BTreeMap<(usize, u16, u16), bool>,
    pub icd_dmg_counter: BTreeMap<(usize, u16, u16), usize>,
}

impl TargetBase {
    pub fn new(p: Point, r: f64) -> TargetBase {
        TargetBase {
            key: 0,
            hitbox: Circle::new(p, r, DEFAULT_DIR, 360.0),
            tags: BTreeMap::new(),
            alive: true,
            direction: DEFAULT_DIR,
            icd_on_timer: BTreeMap::new(),
            icd_counter: BTreeMap::new(),
            icd_dmg_on_timer: BTreeMap::new(),
            icd_dmg_counter: BTreeMap::new(),
        }
    }
    pub fn pos(&self) -> Point {
        self.hitbox.center
    }
    pub fn will_land(&self, a: &AttackPattern) -> bool {
        if !self.alive || a.ignored.contains(&self.key) {
            return false;
        }
        match &a.shape {
            Shape::Circle(c) => self.hitbox.intersect_circle(c),
            Shape::Rect(r) => r.intersect_circle(&self.hitbox),
            Shape::Single(k) => *k == self.key,
        }
    }
    pub fn within(&self, a: &AttackPattern) -> bool {
        a.shape.point_in(self.pos())
    }
}

/// Гаджет: живёт `duration` кадров, раз в `think_interval` кадров думает.
#[derive(Clone)]
pub struct Gadget {
    pub base: TargetBase,
    pub src: i32,
    pub typ: GadgetTyp,
    pub on_kill: Option<GadgetFn>,
    pub on_expiry: Option<GadgetFn>,
    pub on_think: Option<GadgetFn>,
    /// Игрок касается гаджета (он всегда рядом) — начиная с кадра `touch_from`.
    pub on_touch: Option<GadgetFn>,
    pub touch_from: i32,
    pub think_interval: i32,
    pub duration: i32,
    pub since_last_think: i32,
    /// Своё состояние гаджета (форма поля и т. п.).
    pub area: Option<AttackPattern>,
    /// Element on the gadget. It does not decay: the kit puts it on and takes it off.
    pub aura: Option<Box<super::react::Reactable>>,
    /// A hit landed on the gadget; without it hits pass through.
    pub on_hit: Option<GadgetHitFn>,
    /// The action that put it on the field.
    pub(super) cause: super::rotation::Cause,
}

crate::fn_kind!(
    /// Обработчик гаджета (ключ гаджета).
    GadgetObj, GadgetFn, gadget_fn, fn(sim: &mut Sim, key: i32)
);

crate::fn_kind!(GadgetHitObj, GadgetHitFn, gadget_hit_fn, fn(sim: &mut Sim, key: i32, atk: &mut AttackEvent));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GadgetTyp {
    PolestarField,
    StellarVortex,
    /// The same vortex under the song of Vodyanitsa.
    WanderingVortex,
    YumemiSnack,
    Guoba,
    DendroCore,
    SourcewaterDroplet,
    SourcewaterDropletSigewinne,
    GrinMalkinHat,
    Yuegui,
    BaronBunny,
    LeaLotus,
    BogglecatBox,
}

impl GadgetTyp {
    /// A Sourcewater Droplet, whoever has left it.
    pub fn is_droplet(self) -> bool {
        matches!(self, GadgetTyp::SourcewaterDroplet | GadgetTyp::SourcewaterDropletSigewinne)
    }
}

impl Gadget {
    pub fn new(sim: &Sim, p: Point, r: f64, typ: GadgetTyp) -> Gadget {
        Gadget {
            base: TargetBase::new(p, r),
            src: sim.f,
            typ,
            on_kill: None,
            on_expiry: None,
            on_think: None,
            on_touch: None,
            touch_from: 0,
            think_interval: 0,
            duration: 0,
            since_last_think: 0,
            area: None,
            aura: None,
            on_hit: None,
            cause: sim.end.cause,
        }
    }
    pub fn limit(typ: GadgetTyp) -> usize {
        match typ {
            GadgetTyp::PolestarField | GadgetTyp::StellarVortex | GadgetTyp::WanderingVortex | GadgetTyp::YumemiSnack | GadgetTyp::Guoba | GadgetTyp::GrinMalkinHat | GadgetTyp::Yuegui | GadgetTyp::BaronBunny | GadgetTyp::BogglecatBox => 0,
            GadgetTyp::LeaLotus => 1,
            GadgetTyp::DendroCore => 5,
            GadgetTyp::SourcewaterDroplet | GadgetTyp::SourcewaterDropletSigewinne => 12,
        }
    }
}

#[derive(Clone)]
pub struct Combat {
    pub player: TargetBase,
    /// Element on the player (self infusion).
    pub player_aura: super::react::Reactable,
    pub enemies: Vec<super::enemy::Enemy>,
    pub gadgets: Vec<Option<Gadget>>,
    pub default_target: i32,
    pub total_damage: Num,
    gccount: i32,
    keycount: i32,
}

impl Combat {
    pub fn new(player_pos: Point, r: f64) -> Combat {
        Combat {
            player: TargetBase::new(player_pos, r),
            player_aura: Default::default(),
            enemies: Vec::new(),
            gadgets: Vec::new(),
            default_target: 0,
            total_damage: lit(0.0),
            gccount: 0,
            keycount: 1,
        }
    }
    pub fn next_key(&mut self) -> i32 {
        self.keycount += 1;
        self.keycount - 1
    }
    pub fn gadget(&self, key: i32) -> Option<&Gadget> {
        self.gadgets.iter().flatten().find(|g| g.base.key == key)
    }
    pub fn gadget_mut(&mut self, key: i32) -> Option<&mut Gadget> {
        self.gadgets.iter_mut().flatten().find(|g| g.base.key == key)
    }
    pub fn base(&self, t: TargetRef) -> Option<&TargetBase> {
        match t {
            TargetRef::Player => Some(&self.player),
            TargetRef::Enemy(i) => self.enemies.get(i).map(|e| &e.base),
            TargetRef::Gadget(k) => self.gadget(k).map(|g| &g.base),
        }
    }
    pub fn base_mut(&mut self, t: TargetRef) -> Option<&mut TargetBase> {
        match t {
            TargetRef::Player => Some(&mut self.player),
            TargetRef::Enemy(i) => self.enemies.get_mut(i).map(|e| &mut e.base),
            TargetRef::Gadget(k) => self.gadget_mut(k).map(|g| &mut g.base),
        }
    }
    pub fn key_of(&self, t: TargetRef) -> i32 {
        self.base(t).map(|b| b.key).unwrap_or(-1)
    }
    pub fn pos_of(&self, p: Pos) -> Point {
        match p {
            Pos::Point(p) => p,
            Pos::Target(t) => self.base(t).map(|b| b.pos()).unwrap_or_default(),
        }
    }
    /// Направление, в котором цель смотрела бы на точку (у врагов — всегда вперёд).
    fn temp_direction(&self, t: TargetRef, trg: Point) -> Point {
        match t {
            TargetRef::Enemy(_) => DEFAULT_DIR,
            _ => geom::calc_direction(self.pos_of(Pos::Target(t)), trg),
        }
    }
    fn center_and_dir(&self, src: Pos, center: Pos, offset: Option<Point>) -> (Point, Point) {
        let c = self.pos_of(center);
        let mut dir = DEFAULT_DIR;
        if let Pos::Target(s) = src {
            dir = self.base(s).map(|b| b.direction).unwrap_or(DEFAULT_DIR);
            let same = matches!(center, Pos::Target(t) if self.key_of(t) == self.key_of(s));
            if !same {
                dir = self.temp_direction(s, c);
            }
        }
        match offset {
            Some(off) if !(off.x == 0.0 && off.y == 0.0) => (geom::offset_point(c, off, dir), dir),
            _ => (c, dir),
        }
    }
    pub fn circle_hit(&self, src: Pos, center: Pos, offset: Option<Point>, r: f64) -> AttackPattern {
        self.circle_hit_fan(src, center, offset, r, 360.0)
    }
    pub fn circle_hit_fan(&self, src: Pos, center: Pos, offset: Option<Point>, r: f64, fan: f64) -> AttackPattern {
        let (c, dir) = self.center_and_dir(src, center, offset);
        AttackPattern {
            shape: Shape::Circle(Circle::new(c, r, dir, fan)),
            skip: [false, true, false],
            ignored: Vec::new(),
        }
    }
    pub fn circle_on_target(&self, trg: Pos, offset: Option<Point>, r: f64) -> AttackPattern {
        self.circle_hit(trg, trg, offset, r)
    }
    pub fn circle_on_target_fan(&self, trg: Pos, offset: Option<Point>, r: f64, fan: f64) -> AttackPattern {
        self.circle_hit_fan(trg, trg, offset, r, fan)
    }
    pub fn box_hit(&self, src: Pos, center: Pos, offset: Option<Point>, w: f64, h: f64) -> AttackPattern {
        let (c, dir) = self.center_and_dir(src, center, offset);
        AttackPattern { shape: Shape::Rect(Rect::new(c, w, h, dir)), skip: [false, true, false], ignored: Vec::new() }
    }
    pub fn box_on_target(&self, trg: Pos, offset: Option<Point>, w: f64, h: f64) -> AttackPattern {
        self.box_hit(trg, trg, offset, w, h)
    }
    pub fn single_target(&self, key: i32) -> AttackPattern {
        AttackPattern { shape: Shape::Single(key), skip: [false, true, false], ignored: Vec::new() }
    }
    pub fn primary_target(&self) -> TargetRef {
        let i = self
            .enemies
            .iter()
            .position(|e| e.base.key == self.default_target)
            .expect("default target does not exist?!");
        TargetRef::Enemy(i)
    }
    /// Враги, чей центр в области; без сортировки.
    pub fn enemies_within(&self, a: &AttackPattern) -> Vec<usize> {
        (0..self.enemies.len())
            .filter(|&i| self.enemies[i].base.alive && self.enemies[i].base.within(a))
            .collect()
    }
    fn enemies_sorted(&self, a: &AttackPattern, skip_pattern: bool) -> Vec<usize> {
        let o = a.shape.pos();
        let mut v: Vec<(usize, f64)> = (0..self.enemies.len())
            .filter(|&i| self.enemies[i].base.alive && (skip_pattern || self.enemies[i].base.within(a)))
            .map(|i| (i, o.sub(self.enemies[i].base.pos()).mag2()))
            .collect();
        v.sort_by(|x, y| x.1.partial_cmp(&y.1).unwrap());
        v.into_iter().map(|x| x.0).collect()
    }
    pub fn closest_enemy(&self, p: Point) -> Option<usize> {
        let a = self.circle_on_target(Pos::Point(p), None, 1.0);
        self.enemies_sorted(&a, true).first().copied()
    }
    pub fn closest_enemy_within(&self, a: &AttackPattern) -> Option<usize> {
        self.enemies_sorted(a, false).first().copied()
    }
    pub fn closest_enemies_within(&self, a: &AttackPattern) -> Vec<usize> {
        self.enemies_sorted(a, false)
    }
}

impl Sim {
    /// Ставит атаку со снимком статов через `snap_delay` кадров (меньше 0 — без снимка) и
    /// применением через `dmg_delay`.
    pub fn queue_attack(
        &mut self,
        info: AttackInfo,
        pattern: AttackPattern,
        snap_delay: i32,
        dmg_delay: i32,
        cbs: Vec<Option<CbFn>>,
    ) {
        assert!(dmg_delay >= snap_delay, "dmgDelay cannot be less than snapshotDelay");
        assert!(dmg_delay >= 0, "dmgDelay cannot be less than 0");
        let ae = AttackEvent {
            info,
            pattern,
            snapshot: Snapshot::default(),
            source_frame: self.f,
            callbacks: cbs.into_iter().flatten().collect(),
            reacted: false,
        };
        if snap_delay < 0 {
            self.queue_dmg(ae, dmg_delay);
        } else if snap_delay == 0 {
            let mut ae = ae;
            self.generate_snapshot(&mut ae);
            self.queue_dmg(ae, dmg_delay);
        } else {
            self.add_task(
                (ae, dmg_delay - snap_delay),
                |sim, (ae, d)| {
                    let mut ae = ae.clone();
                    sim.generate_snapshot(&mut ae);
                    sim.queue_dmg(ae, *d);
                },
                snap_delay,
            );
        }
    }
    pub fn queue_attack_with_snap(
        &mut self,
        info: AttackInfo,
        snap: Snapshot,
        pattern: AttackPattern,
        dmg_delay: i32,
        cbs: Vec<Option<CbFn>>,
    ) {
        assert!(dmg_delay >= 0, "dmgDelay cannot be less than 0");
        let ae = AttackEvent {
            info,
            pattern,
            snapshot: snap,
            source_frame: self.f,
            callbacks: cbs.into_iter().flatten().collect(),
            reacted: false,
        };
        self.queue_dmg(ae, dmg_delay);
    }
    pub fn queue_attack_event(&mut self, ae: AttackEvent, delay: i32) {
        self.queue_dmg(ae, delay);
    }
    fn generate_snapshot(&mut self, ae: &mut AttackEvent) {
        ae.snapshot = self.snapshot(ae.info.actor, &mut ae.info);
    }
    fn queue_dmg(&mut self, ae: AttackEvent, delay: i32) {
        if delay == 0 {
            let mut ae = ae;
            self.apply_attack(&mut ae);
            return;
        }
        self.add_task(
            ae,
            |sim, ae| {
                let mut ae = ae.clone();
                sim.apply_attack(&mut ae);
            },
            delay,
        );
    }

    pub fn apply_attack(&mut self, a: &mut AttackEvent) -> Num {
        self.emit(Ev::ApplyAttack, &mut Args::Attack(a));
        let mut total = lit(0.0);
        let mut landed = false;
        if !a.pattern.skips(TargetKind::Player) && self.combat.player.will_land(&a.pattern) {
            let mut cpy = a.clone();
            self.player_handle_attack(&mut cpy);
        }
        if !a.pattern.skips(TargetKind::Enemy) {
            for i in 0..self.combat.enemies.len() {
                if !self.combat.enemies[i].base.alive {
                    continue;
                }
                if !self.combat.enemies[i].base.will_land(&a.pattern) {
                    continue;
                }
                let mut cpy = a.clone();
                total += self.enemy_handle_attack(i, &mut cpy);
                landed = true;
            }
        }
        if !a.pattern.skips(TargetKind::Gadget) {
            for i in 0..self.combat.gadgets.len() {
                let Some(g) = &self.combat.gadgets[i] else { continue };
                if let Some(f) = g.on_hit.clone().filter(|_| g.base.will_land(&a.pattern)) {
                    let key = g.base.key;
                    f.call(self, key, &mut a.clone());
                }
            }
        }
        if self.flags.enable_hitlag && landed && !a.info.is_deployable {
            let mut dur = a.info.hitlag_halt_frames;
            if self.flags.def_halt && a.info.can_be_defense_halted {
                dur += 3.6;
            }
            if dur > 0.0 {
                self.apply_hitlag(a.info.actor, a.info.hitlag_factor, dur);
            }
        }
        total
    }

    /// A hit on the player: only the party's own reactions do it, and nothing but their flat damage counts.
    fn player_handle_attack(&mut self, atk: &mut AttackEvent) {
        self.emit(Ev::PlayerHit, &mut Args::Hit { target: TargetRef::Player, atk });
        assert!(atk.info.mult == 0.0 && atk.info.ignore_def_percent >= 1.0, "only reactions may hit the player");
        let c = self.player.active;
        let grp = self.group_tag_damage_mult(TargetRef::Player, atk.info.icd_tag, atk.info.icd_group, atk.info.actor);
        if grp > 0.0 {
            let mut damage = atk.info.flat_dmg * grp;
            if self.char_is_shielded(c) {
                damage = self.damage_shields(c, damage, atk.info.element);
            }
            if damage > 0.0 {
                self.drain_by_damage(c, damage / self.char_max_hp(c));
            }
        }
        self.apply_attack_mods(atk.info.actor, atk, TargetRef::Player);
    }

    pub fn add_gadget(&mut self, mut g: Gadget) -> i32 {
        let lim = Gadget::limit(g.typ);
        if lim > 0 {
            let mut oldest: Option<usize> = None;
            let mut f = i32::MAX;
            let mut count = 0;
            for (i, v) in self.combat.gadgets.iter().enumerate() {
                let Some(v) = v else { continue };
                if v.typ != g.typ {
                    continue;
                }
                count += 1;
                if v.src < f {
                    f = v.src;
                    oldest = Some(i);
                }
            }
            if count == lim {
                let key = self.combat.gadgets[oldest.unwrap()].as_ref().unwrap().base.key;
                self.kill_gadget(key);
            }
        }
        let key = self.combat.next_key();
        g.base.key = key;
        self.combat.gadgets.push(Some(g));
        key
    }
    pub fn remove_gadget(&mut self, key: i32) {
        for g in self.combat.gadgets.iter_mut() {
            if g.as_ref().is_some_and(|g| g.base.key == key) {
                *g = None;
            }
        }
    }
    pub fn kill_gadget(&mut self, key: i32) {
        let Some(g) = self.combat.gadget_mut(key) else { return };
        g.base.alive = false;
        let on_kill = g.on_kill.clone();
        if let Some(f) = on_kill {
            f.call(self, key);
        }
        self.remove_gadget(key);
    }

    pub(super) fn combat_tick(&mut self) {
        // касания: до хода врагов; у поля и вихря их нет
        for i in 0..self.combat.gadgets.len() {
            let Some(g) = self.combat.gadgets.get(i).and_then(|g| g.as_ref()) else { continue };
            if self.f >= g.touch_from {
                if let Some(f) = g.on_touch.clone() {
                    let (key, cause) = (g.base.key, g.cause);
                    self.by_gadget(cause, key, &f);
                }
            }
        }
        if self.combat.player_aura.any() {
            self.react_tick(TargetRef::Player);
        }
        for i in 0..self.combat.enemies.len() {
            self.enemy_tick(i);
        }
        let mut i = 0;
        while i < self.combat.gadgets.len() {
            if let Some(key) = self.combat.gadgets[i].as_ref().map(|g| g.base.key) {
                self.gadget_tick(key);
            }
            i += 1;
        }
        self.combat.gccount += 1;
        if self.combat.gccount > 100 {
            self.combat.gadgets.retain(|g| g.is_some());
            self.combat.gccount = 0;
        }
    }

    /// What a gadget does by itself is explained by the action that put it there. For the end of the fight it grows from no action.
    fn by_gadget(&mut self, cause: super::rotation::Cause, key: i32, f: &GadgetFn) {
        let cause = super::rotation::Cause { by: cause.by, ..self.end.cause };
        self.caused(cause, |sim| f.call(sim, key));
    }

    fn gadget_tick(&mut self, key: i32) {
        let Some(g) = self.combat.gadget_mut(key) else { return };
        let cause = g.cause;
        let mut think = None;
        if g.on_think.is_some() && g.think_interval > 0 {
            if g.since_last_think < g.think_interval {
                g.since_last_think += 1;
            }
            if g.since_last_think == g.think_interval {
                think = g.on_think.clone();
                g.since_last_think = 0;
            }
        }
        if let Some(f) = think {
            self.by_gadget(cause, key, &f);
        }
        let Some(g) = self.combat.gadget_mut(key) else { return };
        if g.duration != -1 && g.duration > 0 {
            g.duration -= 1;
            if g.duration == 0 {
                let exp = g.on_expiry.clone();
                if let Some(f) = exp {
                    self.by_gadget(cause, key, &f);
                }
                self.remove_gadget(key);
            }
        }
    }

    /// Множитель урона по счётчику ICD (урон некоторых групп падает с повторами).
    pub fn group_tag_damage_mult(&mut self, t: TargetRef, tag: u16, grp: u16, char: usize) -> f64 {
        let k = (char, tag, grp);
        let base = self.combat.base_mut(t).unwrap();
        if !base.icd_dmg_on_timer.get(&k).copied().unwrap_or(false) {
            base.icd_dmg_on_timer.insert(k, true);
            self.add_task(
                (t, k),
                |sim, &(t, k)| {
                    if let Some(b) = sim.combat.base_mut(t) {
                        b.icd_dmg_counter.insert(k, 0);
                        b.icd_dmg_on_timer.insert(k, false);
                    }
                },
                icd_rule(grp).0 - 1,
            );
        }
        let base = self.combat.base_mut(t).unwrap();
        let c = base.icd_dmg_counter.entry(k).or_insert(0);
        let val = *c;
        *c += 1;
        let seq = icd_rule(grp).2;
        if val < seq.len() { seq[val] } else { seq[seq.len() - 1] }
    }

    /// Множитель нанесения стихии по счётчику ICD (0 — стихия не наносится).
    pub fn will_apply_ele(&mut self, t: TargetRef, tag: u16, grp: u16, char: usize) -> f64 {
        if tag == icd::TAG_NONE {
            return 1.0;
        }
        let k = (char, tag, grp);
        let base = self.combat.base_mut(t).unwrap();
        if !base.icd_on_timer.get(&k).copied().unwrap_or(false) {
            base.icd_on_timer.insert(k, true);
            self.add_task(
                (t, k),
                |sim, &(t, k)| {
                    if let Some(b) = sim.combat.base_mut(t) {
                        b.icd_counter.insert(k, 0);
                        b.icd_on_timer.insert(k, false);
                    }
                },
                icd_rule(grp).0 - 1,
            );
        }
        let base = self.combat.base_mut(t).unwrap();
        let c = base.icd_counter.entry(k).or_insert(0);
        let val = *c;
        *c += 1;
        let seq = icd_rule(grp).1;
        if val < seq.len() { seq[val] } else { seq[seq.len() - 1] }
    }

    pub fn queue_particle(&mut self, src: &str, num: f64, ele: Element, delay: i32) {
        let p = Particle { source: src.to_string(), num, ele };
        if delay == 0 {
            self.distribute_particle(&p);
            return;
        }
        assert!(delay > 0, "queue particle called with delay < 0");
        self.add_task(p, |sim, p| sim.distribute_particle(p), delay);
    }

    /// The first of pyro, hydro, electro and cryo found on something in the area: enemies first, then
    /// gadgets, then the player.
    pub fn absorb_check(&self, area: &AttackPattern) -> Option<Element> {
        self.absorb_check_in(area, [Element::Pyro, Element::Hydro, Element::Electro, Element::Cryo])
    }

    /// The same with another order of the elements.
    pub fn absorb_check_in(&self, area: &AttackPattern, order: impl IntoIterator<Item = Element>) -> Option<Element> {
        let c = &self.combat;
        order.into_iter().find(|&e| {
            c.enemies.iter().any(|x| x.base.will_land(area) && x.aura.aura_contains(e))
                || c.gadgets.iter().flatten().any(|g| g.aura.as_ref().is_some_and(|a| a.aura_contains(e)) && g.base.will_land(area))
                || c.player_aura.aura_contains(e) && c.player.will_land(area)
        })
    }

    pub fn set_player_pos(&mut self, p: Point) {
        self.combat.player.hitbox.set_pos(p);
    }
    pub fn player_dir_to_closest_enemy(&mut self) {
        let src = self.combat.player.pos();
        self.combat.player.direction = match self.combat.closest_enemy(src) {
            None => DEFAULT_DIR,
            Some(i) => geom::calc_direction(src, self.combat.enemies[i].base.pos()),
        };
    }
}

crate::canon_struct!(Particle { source, num, ele });
crate::canon_struct!(Snapshot { stats, char_lvl } time { source_frame });
crate::canon_struct!(AttackPattern { shape, skip, ignored });
crate::canon_struct!(AttackEvent { info, pattern, snapshot, callbacks, reacted } time { source_frame });
crate::canon_struct!(AttackInfo {
    actor,
    damage_src,
    abil,
    attack_tag,
    additional_tags,
    poise_dmg,
    icd_tag,
    icd_group,
    element,
    durability,
    no_impulse,
    hit_weak_point,
    base_dmg_bonus,
    elevation,
    mult,
    strike_type,
    use_def,
    use_hp,
    use_em,
    flat_dmg,
    ignore_def_percent,
    ignore_infusion,
    amped,
    amp_mult,
    amp_type,
    catalyzed,
    catalyzed_type,
    source_is_sim,
    hitlag_halt_frames,
    hitlag_factor,
    can_be_defense_halted,
    is_deployable,
    hitlag_on_headshot_only,
});

impl crate::sim::data::Canon for Pos {
    fn canon(&self, w: &mut crate::sim::data::Words) {
        match self {
            Pos::Target(t) => {
                w.word(0);
                t.canon(w);
            }
            Pos::Point(p) => {
                w.word(1);
                p.canon(w);
            }
        }
    }
}

crate::canon_struct!(TargetBase {
    key,
    hitbox,
    tags,
    alive,
    direction,
    icd_on_timer,
    icd_counter,
    icd_dmg_on_timer,
    icd_dmg_counter,
});
crate::canon_enum!(GadgetTyp);
crate::canon_struct!(Gadget { base, typ, on_kill, on_expiry, on_think, on_touch, think_interval, duration, since_last_think, area, aura, on_hit, cause } time { src, touch_from });
/// Пустые места в списке объектов и счётчик их уборки на ход боя не влияют (объект ищется по
/// ключу, порядок живых тот же), поэтому в вид не входят.
impl crate::sim::data::Canon for Combat {
    fn canon(&self, w: &mut crate::sim::data::Words) {
        let Combat { player, player_aura, enemies, gadgets, default_target, total_damage, gccount: _, keycount } = self;
        (player, player_aura, enemies).canon(w);
        let live: Vec<&Gadget> = gadgets.iter().flatten().collect();
        live.canon(w);
        (default_target, total_damage, keycount).canon(w);
    }
}
