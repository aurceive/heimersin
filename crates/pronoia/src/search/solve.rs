//! Поиск с нуля потоками программы: распорядитель один, работников — сколько потоков. В браузере то же делает страница.

use std::sync::{Condvar, Mutex};
use std::time::Instant;

use super::chief::Chief;
use super::worker::{Done, Task, Worker};

/// Чем кончилось: ротация файлом gcsim и среднее с ошибкой на проверочных раскладах.
#[derive(Clone, Debug)]
pub struct Answer {
    pub file: String,
    pub sure: Option<(f64, f64)>,
}

/// `say` — ход поиска строками, `keep` — лучшая ротация на сейчас, файлом.
pub fn solve(task: &Task, secs: f64, seed: u64, threads: usize, loud: bool, say: &(dyn Fn(&str) + Sync), keep: &(dyn Fn(&str) + Sync)) -> Result<Answer, String> {
    let begun = Instant::now();
    let now = || begun.elapsed().as_secs_f64();
    let first = Worker::new(task)?;
    let chief = Mutex::new(Chief::new(&first, task.ready.len(), threads, secs, seed));
    chief.lock().expect("chief").loud = loud;
    let bell = Condvar::new();
    let one = || -> Result<(), String> {
        let mut w = Worker::new(task)?;
        let mut c = chief.lock().expect("chief");
        loop {
            if c.over() {
                bell.notify_all();
                return Ok(());
            }
            let Some(o) = c.next(now()) else {
                // нечего делать: до чужого ответа или до конца времени
                c = bell.wait_timeout(c, std::time::Duration::from_millis(200)).expect("chief").0;
                continue;
            };
            drop(c);
            let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| w.run(&o.job, &|| now() >= o.until)));
            let bad = got.is_err();
            c = chief.lock().expect("chief");
            let was = c.best.as_ref().map(|b| b.0.clone());
            c.done(o.id, got.unwrap_or(Done::Nothing), now());
            c.said.drain(..).for_each(|l| say(&l));
            if let Some((r, _)) = c.best.as_ref().filter(|b| was.as_ref() != Some(&b.0)) {
                keep(&w.file(r));
            }
            bell.notify_all();
            if bad {
                drop(c);
                w = Worker::new(task)?;
                c = chief.lock().expect("chief");
            }
        }
    };
    let ends: Vec<Result<(), String>> = std::thread::scope(|s| {
        // пачки внутри задания идут на его же потоке
        let go = || rayon::ThreadPoolBuilder::new().num_threads(1).build().map_err(|e| e.to_string())?.install(one);
        let v: Vec<_> = (0..threads.max(1)).map(|_| s.spawn(go)).collect();
        v.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("поток поиска упал".into()))).collect()
    });
    ends.into_iter().collect::<Result<(), String>>()?;
    let c = chief.into_inner().expect("chief");
    let (rot, _) = c.best.as_ref().ok_or("ни одна ротация не сыгралась")?;
    Ok(Answer { file: first.file(rot), sure: c.sure })
}
