//! Что умеет сервер: адрес и JSON — в ответ JSON.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};

use base::data::{Base, Calc};

use crate::eval::{self, Task};
use crate::http::{Request, Response};
use crate::jobs::{Jobs, Order};
use crate::meta;
use crate::model::Model;
use crate::store::{Rating, Store};

type Times = [Option<std::time::SystemTime>; 2];

pub struct App {
    pub store: Arc<Store>,
    pub jobs: Jobs,
    /// Уже посчитанное: вариант и условия → ответ.
    seen: Mutex<HashMap<String, Value>>,
    /// База ротаций и когда прочитан её файл: после `base fill` она перечитывается сама.
    base: Mutex<(Times, Arc<Base>)>,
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

    fn base(&self) -> Result<Arc<Base>, String> {
        let mut b = self.base.lock().unwrap_or_else(|e| e.into_inner());
        self.fresh(&mut b)?;
        Ok(b.1.clone())
    }

    /// База из файлов проекта: общая и то, что досчитано здесь. Перечитывается, если файлы изменились.
    fn fresh(&self, b: &mut (Times, Arc<Base>)) -> Result<(), String> {
        let [main, added] = self.files();
        let time = |p: &std::path::Path| p.metadata().and_then(|m| m.modified()).ok();
        let now = [time(&main), time(&added)];
        if b.0[0].is_none() || b.0 != now {
            let mut all = Base::read(&main)?;
            if added.exists() {
                all.merge(Base::read(&added)?);
            }
            *b = (now, Arc::new(all));
        }
        Ok(())
    }

    fn files(&self) -> [std::path::PathBuf; 2] {
        ["base/base.json", "base/added.json"].map(|f| self.store.root.join(f))
    }

    /// Принять расчёт со страницы: ротация известна, условия соблюдены, номер и биты сходятся, движок — этот.
    fn add_calc(&self, c: Calc) -> Result<Value, String> {
        let mut b = self.base.lock().unwrap_or_else(|e| e.into_inner());
        self.fresh(&mut b)?;
        let r = b.1.rotations.iter().find(|r| r.id == c.rotation).ok_or("такой ротации в базе нет")?;
        c.check(r)?;
        if (c.engine.as_str(), c.version) != (base::count::ENGINE, ananke::VERSION) {
            return Err(format!("расчёт сделан {} версии {}, обновите страницу", c.engine, c.version));
        }
        let [_, added] = self.files();
        let mut own = if added.exists() { Base::read(&added)? } else { Base::default() };
        let new = !b.1.calcs.iter().any(|x| x.id == c.id) && own.add_calc(c.clone());
        if new {
            own.write(&added)?;
            Arc::make_mut(&mut b.1).add_calc(c);
            let [main, added] = self.files();
            b.0 = [main, added].map(|p| p.metadata().and_then(|m| m.modified()).ok());
        }
        Ok(json!({"new": new}))
    }

    /// Модуль расчётов: рабочая версия — в `.app`, для правки — свежая сборка `tools/web.sh`.
    fn engine(&self) -> Option<Vec<u8>> {
        let own = self.store.root.join(".app/engine.wasm");
        let dev = self.store.root.join("target/web/web.wasm");
        let order = if self.dev { [dev, own] } else { [own, dev] };
        order.iter().find_map(|p| std::fs::read(p).ok())
    }

    /// Какие картинки есть: портреты и оружие из игры лежат файлами в `ui/img`, без них страница показывает буквы.
    fn pictures(&self, group: &str) -> Vec<String> {
        let dir = self.store.root.join("crates/app/ui/img").join(group);
        let mut v: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|f| f.file_name().to_str()?.strip_suffix(".webp").map(String::from)).collect();
        v.sort();
        v
    }

    /// Картинка по адресу `группа/ключ.webp`; в адресе — только буквы и цифры, чтобы не выйти из папки.
    fn picture(&self, path: &str) -> Option<Vec<u8>> {
        let (group, key) = path.strip_suffix(".webp")?.split_once('/')?;
        let plain = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric());
        (plain(group) && plain(key)).then(|| std::fs::read(self.store.root.join("crates/app/ui/img").join(group).join(format!("{key}.webp"))).ok())?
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
            ("GET", "/api/meta") => {
                let mut m = meta::meta();
                m["img"] = json!({"heroes": self.pictures("heroes"), "weapons": self.pictures("weapons")});
                Ok(m)
            }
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
            ("POST", "/api/calc") => self.add_calc(from(&q.body)?),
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
            "/count.js" => page("count.js", "text/javascript; charset=utf-8", include_str!("../ui/count.js")),
            // модуль расчётов и его поток — общие с пробой в crates/web
            "/engine.js" => page("../../web/page/engine.js", "text/javascript; charset=utf-8", include_str!("../../web/page/engine.js")),
            "/worker.js" => page("../../web/page/worker.js", "text/javascript; charset=utf-8", include_str!("../../web/page/worker.js")),
            "/engine.wasm" => match self.engine() {
                Some(b) => Response::new(200, "application/wasm", b),
                None => Response::new(404, "text/plain; charset=utf-8", "модуль расчётов не собран: heimersin update"),
            },
            "/base.css" => page("base.css", "text/css; charset=utf-8", include_str!("../ui/base.css")),
            // прежняя страница: редактор, поиск и лента, пока им нет места на новой
            "/old" => page("old.html", HTML, include_str!("../ui/old.html")),
            "/app.js" => page("app.js", "text/javascript; charset=utf-8", include_str!("../ui/app.js")),
            "/style.css" => page("style.css", "text/css; charset=utf-8", include_str!("../ui/style.css")),
            "/icon.svg" => page("icon.svg", "image/svg+xml", include_str!("../ui/icon.svg")),
            p if p.starts_with("/img/") => match self.picture(&p[5..]) {
                Some(b) => Response::new(200, "image/webp", b),
                None => Response::new(404, "text/plain; charset=utf-8", "нет такой картинки"),
            },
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
