//! Поиск и расчёты в браузере: ананке, пронойя и правила базы одним модулем WebAssembly (docs/browser.md).
//!
//! Общение со страницей — строками JSON: вопрос [`Ask`], ответ — JSON или `{"error": …}`. У каждого потока браузера свой
//! экземпляр модуля. Один из них — распорядитель (`lead`, `next`, `done`), остальные — работники (`work`). Часы — от
//! страницы.

use std::cell::RefCell;

use base::data::{Calc, Rotation};
use base::rules::{Energy, Level};
use pronoia::search::chief::{Chief, Order};
use pronoia::search::worker::{Done, Task, Worker};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ask {
    /// Отряд и условия: дальше экземпляр работает с ними.
    Task(Task),
    /// Стать распорядителем: время поиска, с, зерно и сколько работников.
    Lead { secs: f64, seed: u64, threads: usize },
    /// Следующее задание; `null` — пока нечего.
    Next(f64),
    Done { id: u32, got: Done, now: f64 },
    Work(Order),
    /// Какие сборки ротации считать дальше: её расчёты и условия.
    Plan { known: Vec<Calc>, energy: Energy, #[serde(default)] level: Level, most: usize },
    /// Посчитать сборку: подобрать статы и сыграть проверочные расклады. Ответ — расчёт для базы.
    Fit { rotation: Rotation, job: base::plan::Job, by: String },
    /// Посчитать как есть, без подбора.
    Count { rotation: Rotation, heroes: Vec<base::model::Hero>, energy: Energy, by: String },
}

#[derive(Default)]
pub struct State {
    worker: Option<Worker>,
    chief: Option<Chief>,
    ready: usize,
}

impl State {
    pub fn answer(&mut self, ask: Ask, clock: &dyn Fn() -> f64) -> Result<Value, String> {
        let none = "сначала нужен отряд";
        Ok(match ask {
            Ask::Task(t) => {
                self.worker = Some(Worker::new(&t)?);
                self.ready = t.ready.len();
                json!({})
            }
            Ask::Lead { secs, seed, threads } => {
                self.chief = Some(Chief::new(self.worker.as_ref().ok_or(none)?, self.ready, threads, secs, seed));
                json!({})
            }
            Ask::Next(now) => json!(self.chief.as_mut().ok_or(none)?.next(now)),
            Ask::Done { id, got, now } => {
                let (c, w) = (self.chief.as_mut().ok_or(none)?, self.worker.as_ref().ok_or(none)?);
                let was = c.best.as_ref().map(|b| b.0.clone());
                c.done(id, got, now);
                let best = c.best.as_ref().filter(|b| was.as_ref() != Some(&b.0));
                let mut v = json!({"over": c.over(), "best": best.map(|b| json!({"dps": b.1, "file": w.file(&b.0)}))});
                v["said"] = json!(c.said.drain(..).collect::<Vec<_>>());
                if c.over() {
                    v["end"] = json!({"file": c.best.as_ref().map(|b| w.file(&b.0)), "sure": c.sure});
                }
                v
            }
            Ask::Plan { known, energy, level, most } => json!(base::plan::next(&known.iter().collect::<Vec<_>>(), energy, &level, most)),
            Ask::Fit { rotation, job, by } => json!(base::plan::run(&rotation, &job, &by)?),
            Ask::Count { rotation, heroes, energy, by } => json!(base::count::count(&rotation, &rotation.with(&heroes, energy), &by)?),
            Ask::Work(o) => json!(self.worker.as_mut().ok_or(none)?.run(&o.job, &|| clock() >= o.until)),
        })
    }
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
    /// Последний ответ; после остановки модуля — почему он остановился.
    static OUT: RefCell<Vec<u8>> = const { RefCell::new(vec![]) };
}

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn reply(text: &str, clock: &dyn Fn() -> f64) -> String {
    let r = serde_json::from_str(text).map_err(|e| format!("непонятный вопрос: {e}")).and_then(|a| STATE.with(|s| s.borrow_mut().answer(a, clock)));
    r.unwrap_or_else(|e| json!({"error": e})).to_string()
}

#[cfg(target_arch = "wasm32")]
mod page {
    use super::*;

    #[link(wasm_import_module = "env")]
    unsafe extern "C" {
        /// Секунды от начала поиска.
        fn now() -> f64;
    }

    /// Место под вопрос: `n` байт. Освобождает его [`ask`].
    #[unsafe(no_mangle)]
    pub extern "C" fn room(n: usize) -> *mut u8 {
        Box::into_raw(vec![0u8; n].into_boxed_slice()) as *mut u8
    }

    /// Ответ на вопрос; его длина, сам он — по адресу [`out`].
    ///
    /// # Safety
    /// `p` и `n` — от [`room`], и вопрос в это место записан.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn ask(p: *mut u8, n: usize) -> usize {
        std::panic::set_hook(Box::new(|i| {
            let why = i.payload().downcast_ref::<String>().cloned().or_else(|| i.payload().downcast_ref::<&str>().map(|s| s.to_string()));
            OUT.with(|o| *o.borrow_mut() = why.unwrap_or_default().into_bytes());
        }));
        let text = unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(p, n)) };
        let r = reply(&String::from_utf8_lossy(&text), &|| unsafe { now() });
        OUT.with(|o| *o.borrow_mut() = r.into_bytes());
        out_len()
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn out() -> *const u8 {
        OUT.with(|o| o.borrow().as_ptr())
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn out_len() -> usize {
        OUT.with(|o| o.borrow().len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;


    /// Один поток, все сообщения строками, как в браузере: распорядитель и работник вместе находят ротацию.
    #[test]
    fn a_search_by_messages() {
        // часы идут от вопросов «пора ли кончать», а не сами: тест не зависит от скорости машины
        let time = std::cell::Cell::new(0.0);
        let tick = || {
            time.set(time.get() + 1.0);
            time.get()
        };
        let ask = |v: Value| -> Value {
            let r: Value = serde_json::from_str(&reply(&v.to_string(), &tick)).unwrap();
            assert!(r["error"].is_null(), "{r}");
            r
        };
        let src = include_str!("../../ananke/tests/fight/pair-even.txt");
        ask(json!({"task": {"src": src, "carry": "prune", "ready": [], "lag": [0, 0], "walk": false}}));
        ask(json!({"lead": {"secs": 100.0, "seed": 1, "threads": 1}}));
        let mut last = 0.0;
        for _ in 0..2000 {
            let o = ask(json!({"next": tick()}));
            assert!(!o.is_null(), "одному потоку всегда есть что делать");
            let got = ask(json!({"work": o}));
            let r = ask(json!({"done": {"id": o["id"], "got": got, "now": tick()}}));
            if let Some(d) = r["best"]["dps"].as_f64() {
                last = d;
            }
            if r["over"] == true {
                assert!(r["end"]["file"].as_str().unwrap().contains("active "));
                let sure = r["end"]["sure"][0].as_f64().unwrap();
                assert!(sure > 3300.0 && sure < 4400.0 && (sure / last - 1.0).abs() < 0.05, "{sure} {last}");
                return;
            }
        }
        panic!("поиск не кончился");
    }
}
