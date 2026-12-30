//! Очередь отложенных задач: задача выполняется в кадре `at`; при равных кадрах — в порядке
//! добавления. Задача — функция без захвата и её данные ([`super::data`]).

use std::cmp::Ordering;
use std::collections::BinaryHeap;
use super::Sim;
use super::data::{Canon, Words};
use super::rotation::Cause;

crate::fn_kind!(
    /// Отложенная задача.
    TaskObj, TaskFn, task, fn(sim: &mut Sim)
);

#[derive(Clone)]
struct Task {
    at: i32,
    id: u64,
    f: TaskFn,
    /// Действие, от которого пошла задача ([`super::rotation`]); вне вида.
    cause: Cause,
}

impl PartialEq for Task {
    fn eq(&self, o: &Self) -> bool {
        self.at == o.at && self.id == o.id
    }
}
impl Eq for Task {}
impl PartialOrd for Task {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Task {
    /// Обратный порядок: [`BinaryHeap`] отдаёт наибольший, а нужен самый ранний.
    fn cmp(&self, o: &Self) -> Ordering {
        (o.at, o.id).cmp(&(self.at, self.id))
    }
}

#[derive(Clone, Default)]
pub struct Queue {
    heap: BinaryHeap<Task>,
    counter: u64,
}

impl Queue {
    pub fn add(&mut self, now: i32, f: TaskFn, delay: i32, cause: Cause) {
        self.heap.push(Task { at: now + delay, id: self.counter, f, cause });
        self.counter += 1;
    }
    /// Следующая задача, срок которой наступил к кадру `now`, и её причина.
    pub fn pop_due(&mut self, now: i32) -> Option<(TaskFn, Cause)> {
        if self.heap.peek().is_some_and(|t| t.at <= now) {
            return self.heap.pop().map(|t| (t.f, t.cause));
        }
        None
    }
    /// Сдвигает все задачи на `delay` кадров (заморозка от хитлага).
    pub fn extend(&mut self, delay: i32) {
        if delay == 0 {
            return;
        }
        let mut v = std::mem::take(&mut self.heap).into_vec();
        for t in v.iter_mut() {
            t.at += delay;
        }
        self.heap = v.into();
    }
    /// Кадр следующей задачи, срок которой наступил к кадру `now`.
    pub fn peek_due(&self, now: i32) -> Option<i32> {
        self.heap.peek().filter(|t| t.at <= now).map(|t| t.at)
    }
    /// Сколько задач ждут кадра `at`.
    pub fn count_at(&self, at: i32) -> usize {
        self.heap.iter().filter(|t| t.at == at).count()
    }
    pub fn len(&self) -> usize {
        self.heap.len()
    }
    pub fn is_empty(&self) -> bool {
        self.heap.is_empty()
    }
}

impl Canon for Queue {
    /// Задачи в порядке выполнения: кадр и сама задача; номера добавления не входят, только порядок.
    fn canon(&self, w: &mut Words) {
        let mut v: Vec<&Task> = self.heap.iter().collect();
        v.sort_by_key(|t| (t.at, t.id));
        w.word(v.len() as u64);
        for t in v {
            w.time(t.at as i64);
            t.f.canon(w);
        }
    }
}
