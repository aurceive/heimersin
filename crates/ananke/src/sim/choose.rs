//! Свободный выбор действий: узел решения в обходе ветвей.
//!
//! Бой без программы ротации: когда бою нужно действие, выбирает оракул бросков
//! ([`super::Oracle`]) среди допустимых действий. Обход ([`super::explore`]) перебирает все
//! выборы, как исходы бросков, — получается граф состояний сразу по всем ротациям. Вероятность
//! ветви выбор не меняет (вес исхода 1): это узел максимума, а не среднего.
//!
//! Игрок видит, готов ли взрыв: в распределении энергии готовность читается до выбора, и
//! выбор делается уже в своей ветви.
//!
//! Допустимо действие активного персонажа или смена на другого, которое выполняется сразу или
//! после ожидания анимации и отката смены, но не после ожидания перезарядки или энергии.

use super::eval::Fight;
use super::player::NotReady;
use super::run::{ActionEval, Step};
use super::types::{Action, Params};
use super::{Oracle, Sim, SimResult};

/// Свободный выбор: решения до кадра `horizon`, потом действий больше нет.
#[derive(Clone, Copy, Debug)]
pub struct Free {
    pub horizon: i32,
    /// Только обычная атака, навык (и с удержанием), взрыв и смена — без заряженной, прицела,
    /// рывка и прыжка.
    pub core: bool,
}

crate::canon_struct!(Free { horizon, core });

/// Сколько кадров действие может ждать анимации или отката смены.
const WAIT_LIMIT: i32 = 120;

/// Действия на выбор: все виды действий активного персонажа и смена на каждого другого.
fn candidates(sim: &Sim, core: bool) -> Vec<ActionEval> {
    let a = sim.player.active;
    let mut v = Vec::new();
    let all = [Action::Attack, Action::Charge, Action::Skill, Action::Burst, Action::Aim, Action::Dash, Action::Jump];
    for act in all.into_iter().filter(|x| !core || matches!(x, Action::Attack | Action::Skill | Action::Burst)) {
        v.push(ActionEval { char: a, action: act, param: Params::new() });
    }
    v.push(ActionEval { char: a, action: Action::Skill, param: Params::from([("hold".to_string(), 1)]) });
    for c in 0..sim.chars.len() {
        if c != a {
            v.push(ActionEval { char: c, action: Action::Swap, param: Params::new() });
        }
    }
    v
}

/// Действие выполнится: готово сейчас (или ждёт только анимацию и откат смены), выполняется
/// без ошибки и не пустое.
fn possible(sim: &Sim, x: &ActionEval) -> bool {
    let mut g = sim.clone();
    g.oracle = Some(Oracle::new(Vec::new()));
    g.flags.skip_invalid = false;
    g.flags.skip_waiting_after = 0;
    match g.ready_check(x.action, x.char, &x.param) {
        Ok(()) | Err(NotReady::Player) => {}
        Err(NotReady::Action) if x.action == Action::Swap => {}
        _ => return false,
    }
    let f0 = g.f;
    if g.input(Some(x.clone())).is_err() {
        return false;
    }
    loop {
        match g.run_phases() {
            Err(_) => return false,
            // снова нужно действие в том же кадре: действие пустое
            Ok(Step::Await) => return g.f > f0,
            Ok(Step::End) => return true,
            Ok(Step::Frame) => {
                if !g.waiting_ready() {
                    return true;
                }
                if g.f - f0 >= WAIT_LIMIT || g.frame().is_err() {
                    return false;
                }
            }
        }
    }
}

impl Fight {
    /// Следующее действие при свободном выборе.
    pub(super) fn choose(&mut self) -> SimResult<Option<ActionEval>> {
        let fr = self.free.expect("free choice");
        if self.sim.f >= fr.horizon {
            return Ok(None);
        }
        let a = self.sim.player.active;
        if self.sim.edist.is_some() {
            // игрок видит готовность взрыва
            let _ = self.sim.energy_full(a);
        }
        let ok: Vec<ActionEval> = candidates(&self.sim, fr.core).into_iter().filter(|x| possible(&self.sim, x)).collect();
        if ok.is_empty() {
            return Err(format!("frame {}: no action is possible", self.sim.f));
        }
        let k = self.sim.draw(&vec![1.0; ok.len()]);
        Ok(Some(ok[k].clone()))
    }
}
