//! Attacks that answer to normal attacks of the active character (Xingqiu's burst, Fischl's C6): one at the
//! start of a normal attack, then one every `every` frames while normal attacks go on.

use crate::sim::Sim;
use crate::sim::data::{At, Canon, Words};
use crate::sim::event::{Args, Ev};
use crate::sim::types::AnimState;

pub struct Watcher {
    /// Works while this status of the owner is on.
    pub status: &'static str,
    /// Status of the owner that forbids a new attack.
    pub icd: Option<&'static str>,
    /// Which of the active character's start delays to wait for.
    pub delay: &'static str,
    pub every: i32,
    /// The period runs on the active character's time, not on the owner's.
    pub on_active: bool,
    pub fire: fn(&mut Sim, usize),
}

#[derive(Clone, Copy)]
struct Def(&'static Watcher);

impl Canon for Def {
    fn canon(&self, w: &mut Words) {
        self.0.status.canon(w);
    }
}

#[derive(Clone, Default)]
struct Ticks {
    src: i32,
}

crate::canon_struct!(Ticks {} time { src });

pub fn watch(sim: &mut Sim, c: usize, w: &'static Watcher) {
    sim.subscribe(Ev::StateChange, w.status, (c, Def(w)), |sim, a, &(c, w)| {
        let Args::StateChange { next: AnimState::NormalAttack, .. } = a else { return };
        let delay = start_delay(sim, w.0);
        if delay > 0 {
            sim.add_task((c, w), |sim, &(c, w)| start(sim, c, w), delay);
        } else {
            start(sim, c, w);
        }
    });
}

fn start_delay(sim: &Sim, w: &Watcher) -> i32 {
    let a = sim.player.active;
    sim.chars[a].kit.animation_start_delay(sim, a, w.delay)
}

fn start(sim: &mut Sim, c: usize, w: Def) {
    if !sim.status_active(c, w.0.status) || w.0.icd.is_some_and(|k| sim.status_active(c, k)) {
        return;
    }
    (w.0.fire)(sim, c);
    let src = sim.f;
    sim.ext::<Ticks>(c).src = src;
    queue(sim, c, w, src);
}

fn queue(sim: &mut Sim, c: usize, w: Def, src: i32) {
    let on = if w.0.on_active { sim.player.active } else { c };
    sim.queue_char_task(on, (c, w, At(src)), |sim, &(c, w, At(src))| tick(sim, c, w, src), w.0.every);
}

fn tick(sim: &mut Sim, c: usize, w: Def, src: i32) {
    if !sim.status_active(c, w.0.status) || sim.ext::<Ticks>(c).src != src || sim.current_state() != AnimState::NormalAttack {
        return;
    }
    // the first attack of the chain has just begun: its own start will fire
    let a = sim.player.active;
    if sim.chars[a].normal_counter == 1 && sim.f - sim.current_state_start() < start_delay(sim, w.0) {
        return;
    }
    (w.0.fire)(sim, c);
    queue(sim, c, w, src);
}
