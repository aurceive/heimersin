//! Ход боя: очередь действий от программы ротации, ожидание готовности, выполнение, пропуск
//! кадров до возможности поставить следующее; кадр боя; энергия от врага и от обычных атак.

use super::combat::Particle;
use super::event::{Args, Ev};
use super::player::NotReady;
use super::types::{Action, Element, Params, WeaponClass, tag};
use super::{Sim, SimResult};

/// Действие от программы ротации.
#[derive(Debug, Clone)]
pub struct ActionEval {
    pub char: usize,
    pub action: Action,
    pub param: Params,
}

#[derive(Clone, Default)]
pub struct RunState {
    queue: Vec<ActionEval>,
    queued_at: i32,
    pre_action_delay: i32,
    pub no_more_actions: bool,
    /// Бой ждёт следующего действия от программы.
    pub awaiting: bool,
    pub ended: bool,
}

#[derive(Clone, Copy)]
enum State {
    Queue,
    ReadyCheck,
    ExecuteDelay,
    Execute,
    SkipUntilCanQueue,
}

const MAX_CHARS: usize = 4;
const CLASSES: usize = 5;

/// Шанс энергии от обычных и заряженных атак (gcsim: по персонажу и классу оружия).
#[derive(Clone, Default)]
pub struct HitEnergy {
    current: [[f64; CLASSES]; MAX_CHARS],
    summed: [[f64; CLASSES]; MAX_CHARS],
    icd: i32,
}

impl HitEnergy {
    fn reset(&mut self) {
        for c in self.current.iter_mut() {
            *c = [0.0; CLASSES];
            c[WeaponClass::Sword as usize] = 0.10;
        }
    }
}

impl Sim {
    pub(super) fn setup_hit_energy(&mut self) {
        self.hit_energy.reset();
        self.subscribe(Ev::EnemyDamage, "random-energy-restore-on-hit", (), |sim, args, _| {
            let Args::Damage { atk, .. } = args else { return };
            if atk.info.attack_tag != tag::NORMAL && atk.info.attack_tag != tag::EXTRA {
                return;
            }
            if sim.hit_energy.icd > sim.f {
                return;
            }
            let c = atk.info.actor;
            let class = sim.chars[c].weapon.class as usize;
            let chance = sim.hit_energy.current[c][class];
            let miss = if sim.flags.expected_hit_energy {
                sim.hit_energy.summed[c][class] += chance;
                sim.hit_energy.summed[c][class] < 1.0
            } else {
                unimplemented!("random hit energy: ananke branches on it")
            };
            if miss {
                const INC: [f64; CLASSES] = [0.05, 0.10, 0.04, 0.05, 0.10];
                sim.hit_energy.current[c][class] += INC[class];
                return;
            }
            sim.add_energy(c, "na-ca-on-hit", 1.0);
            sim.hit_energy.icd = sim.f + 12;
            sim.hit_energy.current[c][class] = 0.0;
            sim.hit_energy.summed[c][class] = 0.0;
            if class == WeaponClass::Sword as usize {
                sim.hit_energy.current[c][class] = 0.10;
            }
        });
        self.subscribe(Ev::CharacterSwap, "random-energy-restore-on-hit-swap", (), |sim, _, _| {
            sim.hit_energy.reset();
        });
    }

    /// Следующий кадр; `true` — бой окончен.
    fn next_frame(&mut self) -> SimResult<bool> {
        self.f += 1;
        self.combat_tick();
        self.player_tick();
        loop {
            let now = self.f;
            let Some(t) = self.tasks.pop_due(now) else { break };
            t.call(self);
        }
        let e = &self.energy;
        if e.active && (e.once || (self.f - self.last_energy_drop) as i64 >= e.start) {
            self.handle_energy();
        }
        self.emit0(Ev::Tick);
        Ok(self.stop_check())
    }

    fn handle_energy(&mut self) {
        let e = self.energy.clone();
        if e.once {
            self.energy.active = false;
            let p = Particle { source: "enemy".into(), num: e.amount as f64, ele: Element::None };
            self.add_task(p, |sim, p| sim.distribute_particle(p), e.start as i32);
            return;
        }
        if (self.f - self.last_energy_drop) as i64 >= e.start {
            let span = e.end - e.start;
            if span != 1 {
                unimplemented!("random enemy energy intervals: ananke branches on them");
            }
            let f = 0;
            self.last_energy_drop = self.f + f;
            let p = Particle { source: "drop".into(), num: e.amount as f64, ele: Element::None };
            self.add_task(p, |sim, p| sim.distribute_particle(p), f);
        }
    }

    fn stop_check(&self) -> bool {
        if self.flags.damage_mode {
            if self.run.no_more_actions {
                return true;
            }
            return self.combat.enemies.iter().all(|e| !e.base.alive);
        }
        self.f == (self.duration * 60.0) as i32
    }

    /// Начало боя: первый кадр.
    pub fn start(&mut self) -> SimResult<()> {
        if self.duration == 0.0 {
            self.duration = 90.0;
        }
        let next = self.advance(1, State::Queue)?;
        self.run_states(next)
    }

    /// Следующее действие программы; бой идёт, пока не понадобится ещё одно или не кончится.
    pub fn exec_action(&mut self, next: Option<ActionEval>) -> SimResult<()> {
        self.run.awaiting = false;
        let s = self.queue_action(next)?;
        self.run_states(s)
    }

    /// Программа кончилась: бой идёт до конца без действий.
    pub fn finish(&mut self) -> SimResult<()> {
        if self.run.ended {
            return Ok(());
        }
        self.run.awaiting = false;
        let s = self.queue_action(None)?;
        self.run_states(s)?;
        self.emit0(Ev::SimEndedSuccessfully);
        Ok(())
    }

    fn advance(&mut self, n: i32, next: State) -> SimResult<Option<State>> {
        for _ in 0..n {
            if self.next_frame()? {
                self.run.ended = true;
                return Ok(None);
            }
        }
        Ok(Some(next))
    }

    fn run_states(&mut self, mut s: Option<State>) -> SimResult<()> {
        while let Some(st) = s {
            s = match st {
                State::Queue => self.queue_phase()?,
                State::ReadyCheck => self.ready_check_phase()?,
                State::ExecuteDelay => self.execute_delay()?,
                State::Execute => self.execute_phase()?,
                State::SkipUntilCanQueue => self.skip_until_can_queue()?,
            };
        }
        Ok(())
    }

    fn queue_phase(&mut self) -> SimResult<Option<State>> {
        while self.run.no_more_actions {
            if self.next_frame()? {
                self.run.ended = true;
                return Ok(None);
            }
        }
        self.run.awaiting = true;
        Ok(None)
    }

    fn queue_action(&mut self, next: Option<ActionEval>) -> SimResult<Option<State>> {
        let Some(next) = next else {
            self.run.no_more_actions = true;
            return self.advance(1, State::Queue);
        };
        match next.action {
            Action::Wait => {
                let skip = next.param.get("f").copied().unwrap_or(0) as i32;
                return self.handle_wait(skip);
            }
            Action::Delay => {
                self.run.pre_action_delay += next.param.get("f").copied().unwrap_or(0) as i32;
                return Ok(Some(State::Queue));
            }
            _ => {}
        }
        if next.char != self.player.active && next.action != Action::Swap {
            return Err(format!(
                "internal error: requested next char {} is not active and next action is not swap",
                self.chars[next.char].key
            ));
        }
        self.run.queue.push(next);
        self.run.queued_at = self.f;
        Ok(Some(State::ReadyCheck))
    }

    fn pop_queue(&mut self) -> usize {
        if !self.run.queue.is_empty() {
            self.run.queue.remove(0);
        }
        self.run.queue.len()
    }

    fn drop_action(&mut self) -> SimResult<Option<State>> {
        if self.pop_queue() > 0 {
            return Ok(Some(State::ReadyCheck));
        }
        Ok(Some(State::Queue))
    }

    fn handle_wait(&mut self, skip: i32) -> SimResult<Option<State>> {
        if self.pop_queue() > 0 {
            return self.advance(skip, State::ReadyCheck);
        }
        self.advance(skip, State::Queue)
    }

    fn ready_check_phase(&mut self) -> SimResult<Option<State>> {
        loop {
            let q = self.run.queue.first().cloned().ok_or("unexpected queue length is 0")?;
            let active = self.player.active;
            let kit = self.chars[active].kit;
            if let Err(e) = kit.next_queue_item_is_valid(self, active, q.char, q.action, &q.param) {
                if self.flags.skip_invalid {
                    return self.drop_action();
                }
                return Err(format!("{}: {e}", self.chars[active].key));
            }
            match self.ready_check(q.action, q.char, &q.param) {
                Ok(()) | Err(NotReady::Noop) => return Ok(Some(State::Execute)),
                Err(NotReady::Action) | Err(NotReady::Player) => {}
                Err(NotReady::Err(e)) => {
                    if self.flags.skip_invalid {
                        return self.drop_action();
                    }
                    return Err(e);
                }
            }
            let l = self.flags.skip_waiting_after;
            if l > 0 && self.f - self.run.queued_at >= l {
                return self.drop_action();
            }
            if self.next_frame()? {
                self.run.ended = true;
                return Ok(None);
            }
        }
    }

    fn execute_delay(&mut self) -> SimResult<Option<State>> {
        while self.run.pre_action_delay > 0 {
            if !self.chars[self.player.active].paused() {
                self.run.pre_action_delay -= 1;
            }
            if self.next_frame()? {
                self.run.ended = true;
                return Ok(None);
            }
        }
        Ok(Some(State::ReadyCheck))
    }

    fn execute_phase(&mut self) -> SimResult<Option<State>> {
        let q = self.run.queue.first().cloned().ok_or("unexpected queue length is 0")?;
        if self.run.pre_action_delay > 0 {
            return Ok(Some(State::ExecuteDelay));
        }
        match self.exec(q.action, q.char, &q.param) {
            Ok(()) => {}
            Err(NotReady::Noop) => {
                if self.pop_queue() > 0 {
                    return Ok(Some(State::ReadyCheck));
                }
                return Ok(Some(State::Queue));
            }
            Err(e) => {
                if self.flags.skip_invalid {
                    return self.drop_action();
                }
                return Err(format!(
                    "error encountered on {} executing {}: {e:?}",
                    self.chars[q.char].key,
                    q.action.name()
                ));
            }
        }
        if self.pop_queue() > 0 {
            return Ok(Some(State::ReadyCheck));
        }
        Ok(Some(State::SkipUntilCanQueue))
    }

    fn skip_until_can_queue(&mut self) -> SimResult<Option<State>> {
        while !self.can_queue_next_action() {
            if self.next_frame()? {
                self.run.ended = true;
                return Ok(None);
            }
        }
        Ok(Some(State::Queue))
    }
}
