//! Очередь отложенных задач: задача выполняется в кадре `at`; при равных кадрах — в порядке
//! добавления. Задача — замыкание без ссылок на состояние: всё, что ей нужно, она читает из боя.

use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::sync::Arc;

use super::Sim;

pub type TaskFn = Arc<dyn Fn(&mut Sim) + Send + Sync>;

pub fn task(f: impl Fn(&mut Sim) + Send + Sync + 'static) -> TaskFn {
    Arc::new(f)
}

#[derive(Clone)]
struct Task {
    at: i32,
    id: u64,
    f: TaskFn,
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
    pub fn add(&mut self, now: i32, f: TaskFn, delay: i32) {
        self.heap.push(Task { at: now + delay, id: self.counter, f });
        self.counter += 1;
    }
    /// Следующая задача, срок которой наступил к кадру `now`.
    pub fn pop_due(&mut self, now: i32) -> Option<TaskFn> {
        if self.heap.peek().is_some_and(|t| t.at <= now) {
            return self.heap.pop().map(|t| t.f);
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
    pub fn len(&self) -> usize {
        self.heap.len()
    }
    pub fn is_empty(&self) -> bool {
        self.heap.is_empty()
    }
}
