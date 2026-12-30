//! Игрок: активный персонаж, смена, выносливость, рывок, выполнение действий.

use super::action::{ActionInfo, Animation, frames_all};
use super::character::KResult;
use super::combat::Particle;
use super::event::{Args, Ev};
use super::types::{Action, AnimState, Element, Failure, Params};
use super::Sim;

pub const MAX_STAM: f64 = 240.0;
const STAM_CD_FRAMES: i32 = 90;
const SWAP_CD_FRAMES: i32 = 60;

/// While a character has it, their jump is high (Xianyun).
pub const XIANYUN_JUMP_KEY: &str = "xianyun-airborne-buff";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Airborne {
    Grounded,
    Xiao,
    Venti,
    Kazuha,
    Xianyun,
    StellarSwirl,
}

#[derive(Clone)]
pub struct LastAction {
    pub used_at: i32,
    pub typ: Action,
    pub param: Params,
    pub char: usize,
}

/// Почему действие нельзя выполнить сейчас.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotReady {
    /// Персонаж ещё в анимации.
    Player,
    /// Действие не готово (перезарядка, энергия, выносливость).
    Action,
    Noop,
    Err(String),
}

#[derive(Clone)]
pub struct Player {
    pub active: usize,
    pub stam: f64,
    pub last_stam_use: i32,
    pub airborne: Airborne,
    pub swap_cd: i32,
    pub swap_icd: i32,
    pub dash_cd_expiration: i32,
    pub dash_lockout: bool,
    pub last_action: LastAction,
    pub swap_delay: i32,
    pub ani: Animation,
    /// Прибавки к расходу выносливости: ключ, срок (−1 — бессрочно), доля.
    pub stam_mods: Vec<(String, i32, f64)>,
    /// The same, but only for dashes.
    pub dash_stam_mods: Vec<(String, i32, f64)>,
    /// Weapon infusion of each character.
    pub infusion: [Option<Infusion>; super::react::MAX_CHARS],
    pub dew: super::bloom::Dew,
}

/// Weapon infusion: attacks with these tags take the element.
#[derive(Clone, PartialEq)]
pub struct Infusion {
    pub key: &'static str,
    pub ele: Element,
    pub tags: &'static [u8],
    /// Not whole: hitlag extends it by a fraction of a frame.
    pub expiry: f64,
    pub overridable: bool,
}

impl crate::sim::data::Canon for Infusion {
    fn canon(&self, w: &mut crate::sim::data::Words) {
        let Infusion { key, ele, tags, expiry, overridable } = self;
        (key, ele, overridable).canon(w);
        tags.iter().for_each(|t| t.canon(w));
        w.until(expiry.ceil() as i64);
        expiry.fract().canon(w);
    }
}

impl Player {
    pub fn new(swap_delay: i32) -> Player {
        Player {
            active: 0,
            stam: MAX_STAM,
            last_stam_use: 0,
            airborne: Airborne::Grounded,
            swap_cd: 0,
            swap_icd: SWAP_CD_FRAMES,
            dash_cd_expiration: 0,
            dash_lockout: false,
            last_action: LastAction { used_at: 0, typ: Action::Invalid, param: Params::new(), char: 0 },
            swap_delay,
            ani: Animation::default(),
            stam_mods: Vec::new(),
            dash_stam_mods: Vec::new(),
            infusion: Default::default(),
            dew: Default::default(),
        }
    }
}

impl Sim {
    pub fn char_index(&self, key: &str) -> Option<usize> {
        self.chars.iter().position(|c| c.key == key)
    }

    pub fn stam_percent_mod(&self, a: Action) -> f64 {
        let mut amt = 0.0;
        let dash: &[_] = if a == Action::Dash { &self.player.dash_stam_mods } else { &[] };
        for (_, expiry, v) in self.player.stam_mods.iter().chain(dash) {
            if *expiry > self.f || *expiry == -1 {
                amt += v;
            }
        }
        amt
    }
    /// A change of the price of every action in stamina until frame `until`; the same key replaces the old one.
    pub fn set_stam_mod(&mut self, key: &str, until: i32, share: f64) {
        self.player.stam_mods.retain(|m| m.0 != key);
        self.player.stam_mods.push((key.into(), until, share));
    }
    pub fn abil_stam_cost(&self, c: usize, a: Action, p: &Params) -> f64 {
        let r = (1.0 + self.stam_percent_mod(a)).max(0.0);
        let kit = self.chars[c].kit;
        r * kit.action_stam(self, c, a, p)
    }
    pub fn restore_stam(&mut self, amount: f64) {
        self.player.stam = (self.player.stam + amount).min(MAX_STAM);
    }
    pub fn use_stam(&mut self, amount: f64, a: Action) {
        self.player.stam -= amount;
        if self.player.stam < 0.0 {
            self.player.stam = 0.0;
        }
        self.player.last_stam_use = self.f;
        self.emit(Ev::StamUse, &mut Args::StamUse(a));
    }

    pub fn ready_check(&mut self, t: Action, k: usize, p: &Params) -> Result<(), NotReady> {
        if self.is_animation_locked(t) {
            return Err(NotReady::Player);
        }
        let active = self.player.active;
        let kit = self.chars[active].kit;
        let (ok, reason) = kit.action_ready(self, active, t, p);
        if !ok {
            self.emit(Ev::ActionFailed, &mut Args::ActionFailed { char: active, action: t, params: p, failure: reason });
            return Err(NotReady::Action);
        }
        match t {
            Action::Charge => {
                if self.player.stam < self.abil_stam_cost(active, t, p) {
                    self.emit(
                        Ev::ActionFailed,
                        &mut Args::ActionFailed { char: active, action: t, params: p, failure: Failure::InsufficientStamina },
                    );
                    return Err(NotReady::Action);
                }
            }
            Action::Dash => {
                if self.player.stam < self.abil_stam_cost(active, t, p) {
                    self.emit(
                        Ev::ActionFailed,
                        &mut Args::ActionFailed { char: active, action: t, params: p, failure: Failure::InsufficientStamina },
                    );
                    return Err(NotReady::Action);
                }
                if self.player.dash_lockout && self.player.dash_cd_expiration > self.f {
                    self.emit(
                        Ev::ActionFailed,
                        &mut Args::ActionFailed { char: active, action: t, params: p, failure: Failure::DashCd },
                    );
                    return Err(NotReady::Action);
                }
            }
            Action::Swap => {
                if active == k {
                    return Ok(());
                }
                if self.player.swap_cd > 0 || self.chars[active].sealed {
                    self.emit(
                        Ev::ActionFailed,
                        &mut Args::ActionFailed { char: active, action: t, params: p, failure: Failure::SwapCd },
                    );
                    return Err(NotReady::Action);
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Выполняет действие активного персонажа (или смену на `k`).
    pub fn exec(&mut self, t: Action, k: usize, p: &Params) -> Result<(), NotReady> {
        self.end.actions += 1;
        let n = self.end.actions;
        self.caused(super::rotation::Cause { act: n, by: n }, |sim| sim.exec_action(t, k, p))
    }

    fn exec_action(&mut self, t: Action, k: usize, p: &Params) -> Result<(), NotReady> {
        let c = self.player.active;
        if self.player.airborne != super::player::Airborne::Grounded
            && t != Action::LowPlunge
            && t != Action::HighPlunge
        {
            return Err(NotReady::Err("player must use low_plunge or high_plunge while airborne".into()));
        }
        let kit = self.chars[c].kit;
        let r: KResult<()> = match t {
            Action::Charge => {
                let req = self.abil_stam_cost(c, t, p);
                self.use_stam(req, t);
                self.use_ability(t, p, |s, p| kit.charge(s, c, p))
            }
            Action::Dash => self.use_ability(t, p, |s, p| kit.dash(s, c, p)),
            Action::Jump => self.use_ability(t, p, |s, p| kit.jump(s, c, p)),
            Action::Walk => self.use_ability(t, p, |s, p| kit.walk(s, c, p)),
            Action::Aim => self.use_ability(t, p, |s, p| kit.aimed(s, c, p)),
            Action::Skill => self.use_ability(t, p, |s, p| kit.skill(s, c, p)),
            Action::Burst => self.use_ability(t, p, |s, p| kit.burst(s, c, p)),
            Action::Attack => self.use_ability(t, p, |s, p| kit.attack(s, c, p)),
            Action::HighPlunge => {
                let r = self.use_ability(t, p, |s, p| kit.high_plunge(s, c, p));
                self.player.airborne = Airborne::Grounded;
                r
            }
            Action::LowPlunge => {
                let r = self.use_ability(t, p, |s, p| kit.low_plunge(s, c, p));
                self.player.airborne = Airborne::Grounded;
                r
            }
            Action::Swap => {
                if c == k {
                    return Err(NotReady::Noop);
                }
                if self.player.swap_cd > 0 {
                    self.player.swap_cd = 0;
                }
                let d = self.player.swap_delay;
                let mut x = ActionInfo::from_table(frames_all(d), d, d, AnimState::Swap);
                x.queue_action(k, |sim, &k| sim.swap_to(k), d);
                self.set_action_used(c, t, x);
                self.player.last_action.typ = t;
                self.player.last_action.param = p.clone();
                self.player.last_action.char = c;
                Ok(())
            }
            _ => return Err(NotReady::Err(format!("invalid action: {}", t.name()))),
        };
        r.map_err(NotReady::Err)?;
        self.note_act(t, p, c, k);
        if t != Action::Attack {
            self.reset_all_normal_counter();
        }
        if let Some(&dist) = p.get("movement") {
            self.emit(Ev::Movement, &mut Args::Movement(dist as f64));
        }
        let active = self.player.active;
        if matches!(t, Action::Skill | Action::Burst) {
            self.count_cast(active, t == Action::Burst);
        }
        self.emit(Ev::ActionExec, &mut Args::Action { char: active, action: t, params: p });
        Ok(())
    }

    fn use_ability(
        &mut self,
        t: Action,
        p: &Params,
        f: impl FnOnce(&mut Sim, &Params) -> KResult<ActionInfo>,
    ) -> KResult<()> {
        let ev = match t {
            Action::Dash => Some(Ev::Dash),
            Action::Skill => Some(Ev::Skill),
            Action::Burst => Some(Ev::Burst),
            Action::Attack => Some(Ev::Attack),
            Action::Charge => Some(Ev::ChargeAttack),
            Action::LowPlunge | Action::HighPlunge => Some(Ev::Plunge),
            Action::Aim => Some(Ev::AimShoot),
            _ => None,
        };
        if let Some(e) = ev {
            self.emit0(e);
        }
        let mut info = f(self, p)?;
        let active = self.player.active;
        if info.paused.is_none() {
            info.paused = Some(super::action::paused_fn(active, |sim, &c| sim.chars[c].paused()));
        }
        self.set_action_used(active, t, info);
        self.player.last_action.typ = t;
        self.player.last_action.param = p.clone();
        self.player.last_action.char = active;
        Ok(())
    }

    fn swap_to(&mut self, to: usize) {
        let prev = self.player.active;
        self.count_exit();
        self.player.active = to;
        let f = self.f;
        if self.player.dash_cd_expiration > f {
            self.chars[prev].remaining_dash_cd = self.player.dash_cd_expiration - f;
            self.chars[prev].dash_lockout = self.player.dash_lockout;
        }
        self.player.dash_cd_expiration = f + self.chars[to].remaining_dash_cd;
        self.player.dash_lockout = self.chars[to].dash_lockout;
        self.chars[to].remaining_dash_cd = 0;
        self.player.swap_cd = self.player.swap_icd;
        self.reset_all_normal_counter();
        self.emit(Ev::CharacterSwap, &mut Args::Swap { prev, next: to });
    }

    pub fn reset_all_normal_counter(&mut self) {
        for c in 0..self.chars.len() {
            if !self.chars[c].kit.keeps_series(self, c) {
                self.chars[c].reset_normal_counter();
            }
        }
    }

    pub fn distribute_particle(&mut self, p: &Particle) {
        let n = self.chars.len();
        for i in 0..n {
            let active = self.player.active == i;
            self.receive_particle(i, p, active, n);
        }
        self.emit(Ev::ParticleReceived, &mut Args::Particle(p));
    }

    pub fn apply_hitlag(&mut self, c: usize, factor: f64, dur: f64) {
        if c != self.player.active {
            return;
        }
        self.char_apply_hitlag(c, factor, dur);
        let f = self.f as f64;
        if let Some(i) = self.player.infusion[c].as_mut().filter(|i| i.expiry >= f) {
            i.expiry += dur * (1.0 - factor);
        }
        if self.player.dash_cd_expiration > self.f {
            let ext = (dur * (1.0 - factor)).ceil() as i32;
            self.player.dash_cd_expiration += ext;
        }
    }

    /// Стихия наполнения оружия для метки атаки.
    pub fn infused(&self, c: usize, tag: u8) -> Element {
        match &self.player.infusion[c] {
            Some(i) if i.expiry > self.f as f64 && i.tags.contains(&tag) => i.ele,
            _ => Element::None,
        }
    }

    pub fn infuse_weapon(&mut self, c: usize, key: &'static str, ele: Element, dur: i32, tags: &'static [u8]) {
        let f = self.f as f64;
        if self.player.infusion[c].as_ref().is_some_and(|i| !i.overridable && i.expiry > f) {
            return;
        }
        self.player.infusion[c] = Some(Infusion { key, ele, tags, expiry: f + dur as f64, overridable: true });
    }

    pub(super) fn player_tick(&mut self) {
        let p = &mut self.player;
        if p.stam < MAX_STAM && self.f - p.last_stam_use > STAM_CD_FRAMES {
            p.stam += 25.0 / 60.0;
            if p.stam > MAX_STAM {
                p.stam = MAX_STAM;
            }
        }
        if p.swap_cd > 0 {
            p.swap_cd -= 1;
        }
        self.shields_tick();
        self.animation_tick();
        self.player.dew.tick(self.f);
        for c in 0..self.chars.len() {
            self.char_tick(c);
        }
    }

    // --- общие рывок и прыжок ---

    pub fn apply_dash_cd(&mut self) {
        if self.player.dash_cd_expiration > self.f {
            self.player.dash_lockout = true;
            self.player.dash_cd_expiration = self.f + 90;
        } else {
            self.player.dash_lockout = false;
            self.player.dash_cd_expiration = self.f + 48;
        }
    }
    pub fn queue_dash_stamina(&mut self, c: usize, p: &Params) {
        let p = p.clone();
        let len = self.dash_length(c);
        self.add_task((c, p), |sim, (c, p)| {
                let req = sim.abil_stam_cost(*c, Action::Dash, p);
                sim.use_stam(req, Action::Dash);
            },
            len - 1,
        );
    }
    pub fn dash_length(&self, c: usize) -> i32 {
        use super::character::Body;
        match self.chars[c].body {
            Body::Boy | Body::Loli => 21,
            Body::Male => 19,
            Body::Lady => 22,
            Body::Girl => 20,
        }
    }
    pub fn dash_to_jump_length(&self, c: usize) -> i32 {
        use super::character::Body;
        match self.chars[c].body {
            Body::Girl | Body::Loli => 4,
            Body::Boy => 2,
            _ => 3,
        }
    }
    pub fn default_dash(&mut self, c: usize, p: &Params) -> ActionInfo {
        self.apply_dash_cd();
        self.queue_dash_stamina(c, p);
        let length = self.dash_length(c);
        let jump = self.dash_to_jump_length(c);
        ActionInfo::new((jump, length), |_, a, &(jump, length)| if a == Action::Jump { jump } else { length }, length, jump, AnimState::Dash)
    }
    /// Прыжок с земли; удар в падении после него gcsim разрешает только под чужими баффами.
    pub fn default_jump(&mut self, c: usize, _p: &Params) -> KResult<ActionInfo> {
        use super::character::Body;
        use super::types::WeaponClass;
        let body = self.chars[c].body;
        let f = if self.player.last_action.typ == Action::Dash {
            if matches!(body, Body::Girl | Body::Boy) { 34 } else { 37 }
        } else {
            match body {
                Body::Boy | Body::Girl => 31,
                Body::Male => 28,
                Body::Lady => 32,
                Body::Loli => 29,
            }
        };
        let low = if matches!(self.chars[c].weapon.class, WeaponClass::Sword | WeaponClass::Spear) { 5 } else { 4 };
        // with Xianyun or after the blast of a stellar vortex the jump is high, and only a plunge can follow it
        let high = if self.status_active(c, XIANYUN_JUMP_KEY) {
            Airborne::Xianyun
        } else if self.status_duration(super::react::SSW_AIRBORNE_KEY) > 0 {
            self.add_global_status(super::react::SSW_AIRBORNE_KEY, 0);
            Airborne::StellarSwirl
        } else {
            Airborne::Grounded
        };
        if high != Airborne::Grounded {
            self.player.airborne = high;
            let f = |_: &Sim, a, &low: &i32| match a {
                Action::LowPlunge => low,
                Action::HighPlunge => low + 4,
                _ => 60,
            };
            return Ok(ActionInfo::new(low, f, 60, low, AnimState::Jump));
        }
        Ok(ActionInfo::new(f, |_, _, &f| f, 60, low, AnimState::Jump))
    }
}

crate::canon_enum!(Airborne);
crate::canon_struct!(LastAction { typ, param, char } time { used_at });
impl crate::sim::data::Canon for Player {
    fn canon(&self, w: &mut crate::sim::data::Words) {
        let Player {
            active,
            stam,
            last_stam_use,
            airborne,
            swap_cd,
            swap_icd,
            dash_cd_expiration,
            dash_lockout,
            last_action,
            swap_delay,
            ani,
            stam_mods,
            dash_stam_mods,
            infusion,
            dew,
        } = self;
        (active, stam, airborne, swap_cd, swap_icd, dash_lockout, last_action).canon(w);
        (swap_delay, ani).canon(w);
        w.time(*last_stam_use as i64);
        w.until(*dash_cd_expiration as i64);
        crate::sim::data::canon_expiring(stam_mods, w);
        crate::sim::data::canon_expiring(dash_stam_mods, w);
        infusion.iter().for_each(|i| i.canon(w));
        dew.canon(w);
    }
}
