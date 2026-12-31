//! Ход боя: очередь действий от программы ротации, ожидание готовности, выполнение, пропуск
//! кадров до возможности поставить следующее; кадр боя; энергия от врага и от обычных атак.

use super::combat::Particle;
use super::event::{Args, Ev};
use super::player::NotReady;
use super::types::{Action, Element, Params, WeaponClass, tag};
use super::{Sim, SimResult};

/// Действие от программы ротации.
#[derive(Debug, Clone, PartialEq)]
pub struct ActionEval {
    pub char: usize,
    pub action: Action,
    pub param: Params,
    pub place: Place,
}

crate::canon_struct!(ActionEval { char, action, param, place });

/// Which action of the program's text this is, counted from 0; `attack:3` counts as three. It changes nothing in a fight, so states and
/// actions that differ only in it are the same.
#[derive(Debug, Clone, Copy, Default)]
pub struct Place(pub Option<u32>);

impl PartialEq for Place {
    fn eq(&self, _: &Place) -> bool {
        true
    }
}

impl super::data::Canon for Place {
    fn canon(&self, _: &mut super::data::Words) {}
}

/// Состояние хода боя между кадрами: очередь, фаза и нужен ли кадр перед ней.
#[derive(Clone, Default)]
pub struct RunState {
    queue: Vec<ActionEval>,
    queued_at: i32,
    pre_action_delay: i32,
    pub no_more_actions: bool,
    phase: Phase,
    /// Перед фазой нужен следующий кадр.
    frame_due: bool,
    pub ended: bool,
}

/// Фаза хода боя (как состояния цикла gcsim).
#[derive(Clone, Copy, Default, Debug)]
pub enum Phase {
    #[default]
    Queue,
    /// Бой ждёт следующего действия от программы.
    Await,
    ReadyCheck,
    ExecuteDelay,
    Execute,
    SkipUntilCanQueue,
    /// Ещё `left` кадров, потом `then` (очередь или проверка готовности).
    Advance { left: i32, ready_check: bool },
}

/// Что делать дальше: фаза сразу, фаза после кадра, ждать действия.
enum Flow {
    Next(Phase),
    Frame(Phase),
    Await,
}

/// Где остановился ход боя.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    /// Граница кадра: дальше нужен [`Sim::frame`].
    Frame,
    /// Нужно следующее действие: [`Sim::input`].
    Await,
    End,
}

type F = SimResult<Flow>;

const MAX_CHARS: usize = 4;
const CLASSES: usize = 5;

/// Шанс энергии от обычных и заряженных атак (gcsim: по персонажу и классу оружия).
#[derive(Clone, Default)]
pub struct HitEnergy {
    pub(crate) current: [[f64; CLASSES]; MAX_CHARS],
    pub(crate) summed: [[f64; CLASSES]; MAX_CHARS],
    pub(crate) icd: i32,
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
    /// Забыть то, что на дальнейший бой уже не влияет и только мешает слиянию равных ветвей:
    /// прошедшее ICD энергии от ударов (проверка — `icd > f`, а `f` растёт).
    pub fn forget_dead(&mut self) {
        if self.hit_energy.icd <= self.f {
            self.hit_energy.icd = 0;
        }
    }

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
            const INC: [f64; CLASSES] = [0.05, 0.10, 0.04, 0.05, 0.10];
            if sim.edist.is_some() {
                sim.dist_hit(c, INC[class]);
                return;
            }
            let chance = sim.hit_energy.current[c][class];
            let miss = if sim.flags.expected_hit_energy {
                sim.hit_energy.summed[c][class] += chance;
                sim.hit_energy.summed[c][class] < 1.0
            } else if let Some(r) = sim.energy_rolls.as_mut() {
                !r.chance(chance)
            } else {
                // промах в gcsim — `Rand.Float64() > chance`
                !sim.chance(chance)
            };
            if miss {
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
            if sim.edist.is_some() {
                sim.dist_reset_chances();
                return;
            }
            sim.hit_energy.reset();
        });
    }

    /// Следующий кадр; `true` — бой окончен.
    fn next_frame(&mut self) -> SimResult<bool> {
        self.f += 1;
        self.combat_tick();
        self.constructs_tick();
        self.player_tick();
        let drops = self.dist_drops();
        // при частицах противника в точках — сколько задач кадра уже выполнено, по кадру задачи
        let mut done: Vec<(i32, usize)> = Vec::new();
        loop {
            let now = self.f;
            if drops {
                let next = self.tasks.peek_due(now);
                let k = next.and_then(|at| done.iter().find(|x| x.0 == at)).map_or(0, |x| x.1);
                self.dist_deliver(next, k);
            }
            let Some(at) = self.tasks.peek_due(now) else { break };
            let (t, cause) = self.tasks.pop_due(now).unwrap();
            if drops {
                match done.iter_mut().find(|x| x.0 == at) {
                    Some(x) => x.1 += 1,
                    None => done.push((at, 1)),
                }
            }
            self.caused(cause, |sim| t.call(sim));
        }
        if drops {
            self.dist_energy_drop();
        } else {
            let e = &self.energy;
            if e.active && (e.once || (self.f - self.last_energy_drop) as i64 >= e.start) {
                self.handle_energy();
            }
        }
        self.emit0(Ev::Tick);
        if self.edist.is_some() {
            self.dist_normalize();
        }
        self.count_frame();
        self.note_frame();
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
            // `Rand.Intn(span)`: равновероятно 0..span
            let f = if span <= 1 {
                0
            } else if let Some(r) = self.energy_rolls.as_mut() {
                let x = r.offs[r.used as usize % r.offs.len()] as i32 % span as i32;
                r.used += 1;
                x
            } else {
                self.draw(&vec![1.0 / span as f64; span as usize]) as i32
            };
            self.last_energy_drop = self.f + f;
            let p = Particle { source: "drop".into(), num: e.amount as f64, ele: Element::None };
            self.add_task(p, |sim, p| sim.distribute_particle(p), f);
        }
    }

    fn stop_check(&self) -> bool {
        if self.flags.damage_mode {
            if self.run.no_more_actions {
                return self.tail_done();
            }
            return self.combat.enemies.iter().all(|e| !e.base.alive);
        }
        self.f == (self.duration * 60.0) as i32
    }

    /// Действие в очереди ждёт готовности.
    pub fn waiting_ready(&self) -> bool {
        matches!(self.run.phase, Phase::ReadyCheck)
    }

    /// Отложить начало боя на `k` кадров (до первого действия), для проверки вида со сдвигом.
    pub fn delay_start(&mut self, k: i32) {
        self.run.phase = Phase::Advance { left: 1 + k, ready_check: false };
    }

    /// Начало боя: дальше первый кадр, потом очередь.
    pub fn begin(&mut self) {
        if self.duration == 0.0 {
            self.duration = 90.0;
        }
        self.run.phase = Phase::Advance { left: 1, ready_check: false };
    }

    /// Фазы хода боя до границы кадра, до нужды в действии или до конца боя.
    pub fn run_phases(&mut self) -> SimResult<Step> {
        loop {
            if self.run.ended {
                return Ok(Step::End);
            }
            if self.run.frame_due {
                return Ok(Step::Frame);
            }
            let flow = match self.run.phase {
                Phase::Await => return Ok(Step::Await),
                Phase::Queue => self.queue_phase(),
                Phase::ReadyCheck => self.ready_check_phase()?,
                Phase::ExecuteDelay => self.execute_delay(),
                Phase::Execute => self.execute_phase()?,
                Phase::SkipUntilCanQueue => self.skip_until_can_queue(),
                Phase::Advance { left, ready_check } => {
                    if left == 0 {
                        Flow::Next(if ready_check { Phase::ReadyCheck } else { Phase::Queue })
                    } else {
                        Flow::Frame(Phase::Advance { left: left - 1, ready_check })
                    }
                }
            };
            self.apply(flow);
        }
    }

    fn apply(&mut self, flow: Flow) {
        match flow {
            Flow::Next(p) => self.run.phase = p,
            Flow::Frame(p) => {
                self.run.phase = p;
                self.run.frame_due = true;
            }
            Flow::Await => self.run.phase = Phase::Await,
        }
    }

    /// Кадр на границе, которой остановился [`Sim::run_phases`].
    pub fn frame(&mut self) -> SimResult<()> {
        debug_assert!(self.run.frame_due);
        self.run.frame_due = false;
        if self.next_frame()? {
            self.run.ended = true;
        }
        Ok(())
    }

    /// Следующее действие программы (`None` — программа кончилась).
    pub fn input(&mut self, next: Option<ActionEval>) -> SimResult<()> {
        debug_assert!(matches!(self.run.phase, Phase::Await));
        let flow = self.queue_action(next)?;
        self.apply(flow);
        Ok(())
    }

    fn queue_phase(&mut self) -> Flow {
        if self.run.no_more_actions {
            return Flow::Frame(Phase::Queue);
        }
        Flow::Await
    }

    fn queue_action(&mut self, next: Option<ActionEval>) -> F {
        let Some(next) = next else {
            self.run.no_more_actions = true;
            self.start_tail();
            return Ok(Flow::Frame(Phase::Queue));
        };
        match next.action {
            Action::Wait => {
                let skip = next.param.get("f").copied().unwrap_or(0) as i32;
                self.note_pause(skip);
                let ready_check = self.pop_queue() > 0;
                return Ok(Flow::Next(Phase::Advance { left: skip, ready_check }));
            }
            Action::Delay => {
                self.run.pre_action_delay += next.param.get("f").copied().unwrap_or(0) as i32;
                return Ok(Flow::Next(Phase::Queue));
            }
            _ => {}
        }
        if next.char != self.player.active && next.action != Action::Swap {
            return Err(format!(
                "internal error: requested next char {} is not active and next action is not swap",
                self.chars[next.char].key
            ));
        }
        // смена на того, кто уже на поле, — не нажатие
        if self.lag.span.1 > 0 && !(next.action == Action::Swap && next.char == self.player.active) {
            let round = self.rotations.closed.len() as u32;
            let name = super::Lag::name(&self.chars[next.char].key);
            self.run.pre_action_delay += self.lag.next(round, next.char, name, next.action as u32);
        }
        self.run.queue.push(next);
        self.run.queued_at = self.f;
        Ok(Flow::Next(Phase::ReadyCheck))
    }

    pub(super) fn run_first(&self) -> Option<Action> {
        self.run.queue.first().map(|q| q.action)
    }

    fn pop_queue(&mut self) -> usize {
        if !self.run.queue.is_empty() {
            self.run.queue.remove(0);
        }
        self.run.queue.len()
    }

    fn drop_action(&mut self) -> Flow {
        self.dropped += 1;
        if self.pop_queue() > 0 {
            return Flow::Next(Phase::ReadyCheck);
        }
        Flow::Next(Phase::Queue)
    }

    fn ready_check_phase(&mut self) -> F {
        let q = self.run.queue.first().cloned().ok_or("unexpected queue length is 0")?;
        let active = self.player.active;
        let kit = self.chars[active].kit;
        if let Err(e) = kit.next_queue_item_is_valid(self, active, q.char, q.action, &q.param) {
            if self.flags.skip_invalid {
                return Ok(self.drop_action());
            }
            return Err(format!("{}: {e}", self.chars[active].key));
        }
        match self.ready_check(q.action, q.char, &q.param) {
            Ok(()) | Err(NotReady::Noop) => return Ok(Flow::Next(Phase::Execute)),
            Err(NotReady::Action) | Err(NotReady::Player) => {}
            Err(NotReady::Err(e)) => {
                // в воздухе невозможно всё, кроме атаки в падении, и время не идёт: пропускать нечего; то же — когда
                // программа крутится на одних невозможных действиях
                if self.flags.skip_invalid && self.player.airborne == super::player::Airborne::Grounded && self.dropped < 500 {
                    return Ok(self.drop_action());
                }
                return Err(e);
            }
        }
        let l = self.flags.skip_waiting_after;
        if l > 0 && self.f - self.run.queued_at >= l {
            return Ok(self.drop_action());
        }
        self.waited += 1;
        self.note_idle(None);
        Ok(Flow::Frame(Phase::ReadyCheck))
    }

    fn execute_delay(&mut self) -> Flow {
        if self.run.pre_action_delay > 0 {
            if !self.chars[self.player.active].paused() {
                self.run.pre_action_delay -= 1;
            }
            self.note_idle(Some("delay"));
            return Flow::Frame(Phase::ExecuteDelay);
        }
        Flow::Next(Phase::ReadyCheck)
    }

    fn execute_phase(&mut self) -> F {
        let q = self.run.queue.first().cloned().ok_or("unexpected queue length is 0")?;
        if self.run.pre_action_delay > 0 {
            return Ok(Flow::Next(Phase::ExecuteDelay));
        }
        self.end.place = q.place;
        self.note_lost(q.action);
        match self.exec(q.action, q.char, &q.param) {
            Ok(()) => {}
            Err(NotReady::Noop) => {
                if self.pop_queue() > 0 {
                    return Ok(Flow::Next(Phase::ReadyCheck));
                }
                return Ok(Flow::Next(Phase::Queue));
            }
            Err(e) => {
                // в воздухе невозможно всё, кроме атаки в падении, и время не идёт: пропускать нечего; то же — когда
                // программа крутится на одних невозможных действиях
                if self.flags.skip_invalid && self.player.airborne == super::player::Airborne::Grounded && self.dropped < 500 {
                    return Ok(self.drop_action());
                }
                return Err(format!(
                    "error encountered on {} executing {}: {e:?}",
                    self.chars[q.char].key,
                    q.action.name()
                ));
            }
        }
        if self.pop_queue() > 0 {
            return Ok(Flow::Next(Phase::ReadyCheck));
        }
        Ok(Flow::Next(Phase::SkipUntilCanQueue))
    }

    fn skip_until_can_queue(&mut self) -> Flow {
        if !self.can_queue_next_action() {
            return Flow::Frame(Phase::SkipUntilCanQueue);
        }
        Flow::Next(Phase::Queue)
    }
}

crate::canon_struct!(RunState { queue, pre_action_delay, no_more_actions, phase, frame_due, ended } time { queued_at });
crate::canon_struct!(HitEnergy { current, summed } time {} until { icd });

impl crate::sim::data::Canon for Phase {
    fn canon(&self, w: &mut crate::sim::data::Words) {
        match *self {
            Phase::Queue => w.word(0),
            Phase::Await => w.word(1),
            Phase::ReadyCheck => w.word(2),
            Phase::ExecuteDelay => w.word(3),
            Phase::Execute => w.word(4),
            Phase::SkipUntilCanQueue => w.word(5),
            Phase::Advance { left, ready_check } => {
                w.word(6);
                w.word(left as u64);
                w.word(ready_check as u64);
            }
        }
    }
}
