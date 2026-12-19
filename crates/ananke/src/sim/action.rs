//! Анимация действия: сколько кадров до следующего действия, когда можно ставить новое в очередь,
//! отложенные по времени анимации эффекты; ход времени анимации останавливает хитлаг.

use std::sync::Arc;

use super::task::TaskFn;
use super::types::{Action, AnimState};
use super::Sim;

pub type FramesFn = Arc<dyn Fn(&Sim, Action) -> i32 + Send + Sync>;
pub type PausedFn = Arc<dyn Fn(&Sim) -> bool + Send + Sync>;
pub type RemovedFn = Arc<dyn Fn(&mut Sim, AnimState) + Send + Sync>;
pub type NormalizedFn = Arc<dyn Fn(Action) -> bool + Send + Sync>;

#[derive(Clone)]
pub struct ActionInfo {
    pub frames: FramesFn,
    pub animation_length: i32,
    pub can_queue_after: i32,
    pub segmented: bool,
    pub state: AnimState,
    pub paused: Option<PausedFn>,
    pub on_removed: Option<RemovedFn>,
    pub time_passed: f64,
    pub normalized_time_passed: f64,
    pub use_normalized_time: Option<NormalizedFn>,
    queued: Vec<(TaskFn, f64)>,
    serial: u64,
}

impl ActionInfo {
    pub fn new(
        frames: impl Fn(&Sim, Action) -> i32 + Send + Sync + 'static,
        animation_length: i32,
        can_queue_after: i32,
        state: AnimState,
    ) -> ActionInfo {
        ActionInfo {
            frames: Arc::new(frames),
            animation_length,
            can_queue_after,
            segmented: false,
            state,
            paused: None,
            on_removed: None,
            time_passed: 0.0,
            normalized_time_passed: 0.0,
            use_normalized_time: None,
            queued: Vec::new(),
            serial: 0,
        }
    }
    /// По таблице кадров отмены: `table[next]`.
    pub fn from_table(table: Frames, animation_length: i32, can_queue_after: i32, state: AnimState) -> ActionInfo {
        ActionInfo::new(move |_, a| table[a as usize], animation_length, can_queue_after, state)
    }
    /// Эффект через `delay` кадров времени анимации.
    pub fn queue_action(&mut self, f: impl Fn(&mut Sim) + Send + Sync + 'static, delay: i32) {
        self.queued.push((Arc::new(f), delay as f64));
    }
    pub fn can_queue_next(&self) -> bool {
        self.time_passed >= self.can_queue_after as f64
    }
    fn can_use(&self, sim: &Sim, next: Action) -> bool {
        if let Some(u) = &self.use_normalized_time {
            if u(next) {
                return self.normalized_time_passed >= (self.frames)(sim, next) as f64;
            }
        }
        if let Some(p) = &self.paused {
            if p(sim) {
                return false;
            }
        }
        self.time_passed >= (self.frames)(sim, next) as f64
    }
}

/// Кадры отмены по следующему действию (индекс — [`Action`]).
pub type Frames = [i32; super::types::END_ACTION];

/// Таблица отмены, где все действия ждут `n` кадров.
pub fn frames_all(n: i32) -> Frames {
    [n; super::types::END_ACTION]
}

#[derive(Clone)]
pub struct Animation {
    pub char: usize,
    pub started: i32,
    pub last_act: Action,
    pub info: Option<ActionInfo>,
    pub state: AnimState,
    pub state_expiry: i32,
    serial: u64,
}

impl Default for Animation {
    fn default() -> Self {
        Animation {
            char: 0,
            started: 0,
            last_act: Action::Invalid,
            info: None,
            state: AnimState::Idle,
            state_expiry: 0,
            serial: 0,
        }
    }
}

impl Sim {
    pub fn is_animation_locked(&self, next: Action) -> bool {
        match &self.player.ani.info {
            None => false,
            Some(i) => !i.can_use(self, next),
        }
    }
    pub fn can_queue_next_action(&self) -> bool {
        self.player.ani.info.as_ref().is_none_or(|i| i.can_queue_next())
    }
    pub fn current_state(&self) -> AnimState {
        if self.player.ani.info.is_none() {
            return AnimState::Idle;
        }
        self.player.ani.state
    }
    pub fn current_state_start(&self) -> i32 {
        self.player.ani.started
    }

    pub fn set_action_used(&mut self, char: usize, act: Action, mut info: ActionInfo) {
        if let Some(old) = &self.player.ani.info {
            if let Some(r) = old.on_removed.clone() {
                r(self, info.state);
            }
        }
        let a = &mut self.player.ani;
        a.serial += 1;
        info.serial = a.serial;
        a.char = char;
        a.started = self.f;
        let prev = a.state;
        let (next, seg, len) = (info.state, info.segmented, info.animation_length);
        a.info = Some(info);
        self.emit(super::event::Ev::StateChange, &mut super::event::Args::StateChange { prev, next, segmented: seg });
        let a = &mut self.player.ani;
        a.state = next;
        a.state_expiry = self.f + len;
        a.last_act = act;
    }

    pub(super) fn animation_tick(&mut self) {
        let Some(info) = self.player.ani.info.as_mut() else { return };
        info.normalized_time_passed += 1.0;
        let paused = info.paused.clone();
        let serial = info.serial;
        let mut advance = true;
        if let Some(p) = paused {
            // проверка паузы читает состояние персонажа; сама анимация не меняется
            advance = !p(self);
        }
        let info = self.player.ani.info.as_mut().unwrap();
        if advance {
            info.time_passed += 1.0;
        }
        let tp = info.time_passed;
        let len = info.animation_length;
        let on_removed = info.on_removed.clone();
        let queued = std::mem::take(&mut info.queued);
        let mut rest = Vec::new();
        if !queued.is_empty() {
            for (f, delay) in queued {
                if delay <= tp {
                    f(self);
                } else {
                    rest.push((f, delay));
                }
            }
        }
        // эффекты могли сменить анимацию; оставшиеся живут, только пока она та же
        if let Some(i) = self.player.ani.info.as_mut() {
            if i.serial == serial {
                rest.append(&mut i.queued);
                i.queued = rest;
            }
        }
        if tp > len as f64 {
            if let Some(r) = on_removed {
                r(self, AnimState::Idle);
            }
            let prev = self.player.ani.state;
            self.emit(
                super::event::Ev::StateChange,
                &mut super::event::Args::StateChange { prev, next: AnimState::Idle, segmented: false },
            );
            let a = &mut self.player.ani;
            a.state = AnimState::Idle;
            a.started = self.f;
            a.info = None;
        }
    }
}
