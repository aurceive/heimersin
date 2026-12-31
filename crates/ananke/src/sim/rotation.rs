//! Счёт ротаций боя по выполненным действиям (определение — docs/theory/rotation.md).
//!
//! **Каст** — выполненный навык или взрыв, нажатый или сработавший сам (вход Даники). **Выход** —
//! время героя на поле от смены до смены. **Одна ротация** — кратчайший ряд целых выходов подряд,
//! за который каждый герой отряда сделал хотя бы один каст; следующая начинается со следующего
//! выхода.
//!
//! **Один герой в отряде** не меняется, и выход у него один на весь бой. Его ротация — от каста до каста: кратчайший
//! ряд действий, где были и навык, и взрыв; следующая начинается со следующего каста.

use crate::num::{Num, Real};
use std::collections::HashSet;
use std::hash::{Hash, Hasher};

use super::Sim;
use super::data::{Canon, Words};
use super::run::ActionEval;
use super::types::Action;

#[derive(Clone, Default)]
pub struct Rotations {
    /// Бой кончается вместе с ротацией под этим номером; 0 — без предела.
    pub limit: u32,
    /// Кадры, на которых ротации закрылись (смена после закрывающего выхода).
    pub closed: Vec<i32>,
    /// Герои, у которых в текущей ротации уже был каст; у одиночки — его касты: 1 — навык, 2 — взрыв.
    pub seen: u32,
}

/// В вид счёт входит, только когда от него зависит конец боя.
impl Canon for Rotations {
    fn canon(&self, w: &mut Words) {
        if self.limit > 0 {
            w.word(self.limit as u64);
            w.word(self.closed.len() as u64);
            w.word(self.seen as u64);
        }
    }
}

impl Sim {
    /// В текущей ротации уже есть всё, что нужно.
    pub fn all_cast(&self) -> bool {
        self.rotations.seen == (1u32 << self.chars.len().max(2)) - 1
    }
    /// Герой сделал каст: навык или взрыв.
    pub(super) fn count_cast(&mut self, c: usize, burst: bool) {
        if self.chars.len() == 1 {
            self.close();
            self.rotations.seen |= 1 << burst as u32;
        } else {
            self.rotations.seen |= 1 << c;
        }
    }
    /// Выход кончился сменой.
    pub(super) fn count_exit(&mut self) {
        self.close();
    }
    fn close(&mut self) {
        if self.all_cast() {
            self.rotations.closed.push(self.f);
            self.rotations.seen = 0;
        }
    }
    /// Сколько ротаций в бою к этому моменту; идущая считается, если в ней уже все сделали каст.
    pub fn rotation_count(&self) -> u32 {
        self.rotations.closed.len() as u32 + self.all_cast() as u32
    }
    /// Действие открыло бы ротацию сверх предела: вместо него бой кончается.
    pub(super) fn beyond_limit(&self, a: &ActionEval) -> bool {
        let opens = if self.chars.len() == 1 { matches!(a.action, Action::Skill | Action::Burst) } else { a.action == Action::Swap && a.char != self.player.active };
        opens && self.rotations.limit > 0 && self.rotation_count() >= self.rotations.limit
    }
}

/// Сколько кадров самое большее бой ждёт урона после последнего действия по правилу т1.
pub const TAIL_CAP: i32 = 120;

/// How many lengths the last rotation may have at most: those of the second to the fifth.
pub const ENDS: usize = 4;

/// Чем кончается бой в n ротаций (docs/theory/rotation.md, "The end of a fight").
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Tail {
    /// Последним действием, как в gcsim.
    #[default]
    None,
    /// Правило т1: урон после последнего действия досчитывается, пока каждый вид урона каждого действия не нанёс урон
    /// хотя бы раз, но не дольше [`TAIL_CAP`]. **Вид урона** — действие, герой и название атаки. Действие — причина
    /// всего, что из него выросло: его задач, их задач и урона. Момент конца — последний первый удар вида после
    /// последнего действия.
    Hits,
    /// The last rotation lasts as long as one of the second to the fifth (or to the second-to-last, if there are fewer) in
    /// the same fight, whichever gives the highest DPS. Damage after that moment does not count; if the actions end earlier,
    /// the fight waits. Needs a limit ([`Rotations::limit`]) of at least three rotations; with a smaller one the fight ends
    /// with the last action.
    Best,
}

/// Конец боя. В канонический вид ничего отсюда не входит, поэтому обход ветвей с хвостом не сочетается.
#[derive(Clone, Default)]
pub struct End {
    pub tail: Tail,
    /// Действие, от которого идёт то, что сейчас выполняется.
    pub(super) cause: Cause,
    pub(super) actions: u32,
    /// Where in the program the last action comes from.
    pub(super) place: super::run::Place,
    /// Хеши видов урона, которые уже были.
    seen: HashSet<u64>,
    /// В этом кадре пришёл первый удар какого-то вида.
    fresh: bool,
    /// Кадр последнего действия.
    last: Option<i32>,
    /// Конец боя, как он известен сейчас: кадр и урон к нему.
    at: (i32, Num),
    /// Under [`Tail::Best`]: the frames where the fight may end and the damage by each. Empty until the last
    /// rotation starts.
    ends: Vec<(i32, Num)>,
}

/// Номер действия-причины; 0 — ни от какого. В вид не входит: на ход боя он не влияет.
#[derive(Clone, Copy, Default)]
pub struct Cause {
    /// The action that everything grew from; the end of the fight looks at this one ([`Tail::Hits`]).
    pub act: u32,
    /// The action it is explained by. It differs from `act` in an effect that lives on because it was renewed: that belongs to the last
    /// action that renewed it ([`Sim::lives_by`]).
    pub by: u32,
}

impl Canon for Cause {
    fn canon(&self, _: &mut Words) {}
}

impl Sim {
    /// Выполняет `f` как следствие действия `cause`.
    pub(super) fn caused<R>(&mut self, cause: Cause, f: impl FnOnce(&mut Sim) -> R) -> R {
        let old = std::mem::replace(&mut self.end.cause, cause);
        let r = f(self);
        self.end.cause = old;
        r
    }
    /// Герой `c` нанёс урон атакой `abil`.
    pub(super) fn count_hit(&mut self, c: usize, abil: &str) {
        if self.end.tail != Tail::Hits || self.end.cause.act == 0 {
            return;
        }
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (self.end.cause.act, c, abil).hash(&mut h);
        self.end.fresh |= self.end.seen.insert(h.finish());
    }
    pub(super) fn start_tail(&mut self) {
        self.end.last = Some(self.f);
        if self.end.tail != Tail::Best {
            self.end.at = (self.f, self.combat.total_damage);
        }
    }
    /// The frames where the fight may end; empty if the last rotation has not started yet.
    fn possible_ends(&self) -> Vec<i32> {
        let n = self.rotations.limit as usize;
        let closed = &self.rotations.closed;
        if n < 3 || closed.len() < n - 1 {
            return vec![];
        }
        let last = closed[n - 2];
        closed[..n - 1].windows(2).take(ENDS).map(|w| last + w[1] - w[0]).collect()
    }
    /// Кадр кончился: если в нём был ожидаемый удар, конец боя — не раньше него.
    pub(super) fn count_frame(&mut self) {
        if self.end.tail == Tail::Best {
            if self.end.ends.is_empty() {
                self.end.ends = self.possible_ends().into_iter().map(|f| (f, self.combat.total_damage)).collect();
            }
            let (f, damage) = (self.f, self.combat.total_damage);
            self.end.ends.iter_mut().filter(|e| f <= e.0).for_each(|e| e.1 = damage);
            return;
        }
        if std::mem::take(&mut self.end.fresh) && self.end.last.is_some() {
            self.end.at = (self.f, self.combat.total_damage);
        }
    }
    pub(super) fn tail_done(&self) -> bool {
        let cap = match self.end.tail {
            Tail::None => return true,
            Tail::Hits => TAIL_CAP,
            Tail::Best => return self.end.ends.iter().all(|e| self.f >= e.0),
        };
        self.end.last.is_none_or(|l| self.f >= l + cap)
    }
    /// Длина боя и урон: с хвостом — к моменту конца по его правилу. Under [`Tail::Best`] the end that is the best in this
    /// fight; a rotation has one for all its fights (`Measure` in pronoia).
    pub fn result(&self) -> (i32, f64) {
        let dps = |e: &(i32, Num)| e.1.val() / e.0.max(1) as f64;
        let e = self.results().into_iter().reduce(|best, e| if dps(&e) > dps(&best) { e } else { best }).expect("at least one");
        (e.0, e.1.val())
    }
    /// The frames where the fight may end and the damage by each: one, or under [`Tail::Best`] one for every length the last
    /// rotation may have, in the order of the rotations they are taken from.
    pub fn results(&self) -> Vec<(i32, Num)> {
        match self.end.last {
            Some(_) if self.end.tail == Tail::Best && self.run.ended && !self.end.ends.is_empty() => self.end.ends.clone(),
            Some(_) if self.end.tail != Tail::Best && self.end.tail != Tail::None => vec![self.end.at],
            // a fight that did not finish its program or never reached the last rotation counts as a whole
            _ => vec![(self.f, self.combat.total_damage)],
        }
    }
}
