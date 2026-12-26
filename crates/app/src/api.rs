//! Что умеет сервер: адрес и JSON — в ответ JSON.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::eval::{self, Task};
use crate::http::{Request, Response};
use crate::jobs::{Jobs, Order};
use crate::meta;
use crate::model::Model;
use crate::store::{Rating, Store};

pub struct App {
    pub store: Arc<Store>,
    pub jobs: Jobs,
    /// Уже посчитанное: вариант и условия → ответ.
    seen: Mutex<HashMap<String, Value>>,
    /// База ротаций и когда прочитан её файл: после `base fill` она перечитывается сама.
    base: Mutex<(Option<std::time::SystemTime>, Arc<base::data::Base>)>,
    /// Правка страницы: читать её файлы с диска, а не из программы.
    pub dev: bool,
}

#[derive(Deserialize)]
struct Save {
    id: Option<String>,
    name: String,
    model: Model,
    rating: Option<Rating>,
}

fn from<T: for<'a> Deserialize<'a>>(body: &str) -> Result<T, String> {
    serde_json::from_str(body).map_err(|e| format!("непонятный запрос: {e}"))
}

impl App {
    pub fn new(store: Store, dev: bool) -> App {
        let store = Arc::new(store);
        App { jobs: Jobs::new(store.clone()), store, seen: Mutex::default(), base: Mutex::default(), dev }
    }

    fn base(&self) -> Result<Arc<base::data::Base>, String> {
        let p = self.store.root.join("base/base.json");
        let time = p.metadata().and_then(|m| m.modified()).ok();
        let mut b = self.base.lock().unwrap_or_else(|e| e.into_inner());
        if b.0.is_none() || b.0 != time {
            *b = (time, Arc::new(base::data::Base::read(&p)?));
        }
        Ok(b.1.clone())
    }

    fn eval(&self, t: Task) -> Result<Value, String> {
        if t.items.is_empty() || t.items.len() > 8 {
            return Err("за раз — от одного до восьми вариантов".into());
        }
        if t.lag.0 < 0 || t.lag.1 < t.lag.0 || t.lag.1 > 60 {
            return Err("задержка — от 0 до 60 кадров".into());
        }
        let key = |m: &Model| serde_json::to_string(&(m, t.lag, t.rolls, t.detail)).unwrap_or_default();
        let lock = || self.seen.lock().unwrap_or_else(|e| e.into_inner());
        let mut out: Vec<Option<Value>> = t.items.iter().map(|m| lock().get(&key(m)).cloned()).collect();
        let todo: Vec<usize> = (0..out.len()).filter(|&i| out[i].is_none()).collect();
        if !todo.is_empty() {
            // во время поиска оценке остаются два потока
            let threads = if self.jobs.running() { 2 } else { std::thread::available_parallelism().map_or(2, |n| n.get()).saturating_sub(2).clamp(1, 10) };
            let some = Task { items: todo.iter().map(|&i| t.items[i].clone()).collect(), ..t.clone() };
            let v = eval::run(&some, threads, Duration::from_secs(90))?;
            let mut s = lock();
            if s.len() > 200 {
                s.clear();
            }
            for (i, x) in todo.into_iter().zip(v) {
                s.insert(key(&t.items[i]), x.clone());
                out[i] = Some(x);
            }
        }
        Ok(json!(out))
    }

    fn api(&self, q: &Request) -> Result<Value, String> {
        let (path, arg) = q.path.split_once('?').unwrap_or((&q.path, ""));
        match (q.method.as_str(), path) {
            ("GET", "/api/ping") => Ok(json!({"app": "heimersin"})),
            ("GET", "/api/meta") => Ok(meta::meta()),
            ("GET", "/api/squads") => Ok(json!(self.base()?.summary())),
            ("GET", "/api/squad") => {
                let b = self.base()?.squad(arg.strip_prefix("id=").unwrap_or(""));
                if b.rotations.is_empty() { Err("такого отряда в базе нет".into()) } else { Ok(json!(b)) }
            }
            ("GET", "/api/variants") => {
                let (v, bad) = self.store.list();
                Ok(json!({"items": v, "bad": bad}))
            }
            ("GET", "/api/variant") => Ok(json!(self.store.get(arg.strip_prefix("id=").unwrap_or(""))?)),
            ("GET", "/api/job") => Ok(self.jobs.state()),
            ("POST", "/api/save") => {
                let s: Save = from(&q.body)?;
                Ok(json!({"id": self.store.save(s.id.as_deref(), &s.name, &s.model, s.rating)?}))
            }
            ("POST", "/api/remove") => {
                let v: Value = from(&q.body)?;
                self.store.remove(v["id"].as_str().unwrap_or(""))?;
                Ok(json!({}))
            }
            ("POST", "/api/parse") => {
                let v: Value = from(&q.body)?;
                Ok(json!(Model::parse(v["text"].as_str().unwrap_or(""))?))
            }
            ("POST", "/api/text") => Ok(json!({"text": from::<Model>(&q.body)?.text()?})),
            ("POST", "/api/eval") => self.eval(from(&q.body)?),
            ("POST", "/api/job/start") => {
                self.jobs.start(from::<Order>(&q.body)?)?;
                Ok(self.jobs.state())
            }
            ("POST", "/api/job/stop") => {
                self.jobs.stop();
                Ok(self.jobs.state())
            }
            _ => Err("нет такого адреса".into()),
        }
    }

    pub fn answer(&self, q: Request) -> Response {
        const HTML: &str = "text/html; charset=utf-8";
        const JSON: &str = "application/json; charset=utf-8";
        let page = |name: &str, kind: &'static str, own: &'static str| {
            let disk = self.dev.then(|| std::fs::read(self.store.root.join("crates/app/ui").join(name)).ok()).flatten();
            Response::new(200, kind, disk.unwrap_or_else(|| own.as_bytes().to_vec()))
        };
        match q.path.split('?').next().unwrap_or("") {
            "/" => page("index.html", HTML, include_str!("../ui/index.html")),
            "/base.js" => page("base.js", "text/javascript; charset=utf-8", include_str!("../ui/base.js")),
            "/base.css" => page("base.css", "text/css; charset=utf-8", include_str!("../ui/base.css")),
            // прежняя страница: редактор, поиск и лента, пока им нет места на новой
            "/old" => page("old.html", HTML, include_str!("../ui/old.html")),
            "/app.js" => page("app.js", "text/javascript; charset=utf-8", include_str!("../ui/app.js")),
            "/style.css" => page("style.css", "text/css; charset=utf-8", include_str!("../ui/style.css")),
            "/icon.svg" => page("icon.svg", "image/svg+xml", include_str!("../ui/icon.svg")),
            p if p.starts_with("/api/") => {
                // ошибка в разборе чужого текста не должна ронять ответ
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.api(&q))).unwrap_or_else(|_| Err("внутренняя ошибка сервера, подробности — в его окне".into()));
                match r {
                    Ok(v) => Response::new(200, JSON, v.to_string()),
                    Err(e) => Response::new(400, JSON, json!({"error": e}).to_string()),
                }
            }
            _ => Response::new(404, "text/plain; charset=utf-8", "нет такой страницы"),
        }
    }
}
