//! What the server can do: an address and JSON in, JSON out.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};

use base::data::{Base, Calc};

use crate::eval::{self, Task};
use crate::http::{Request, Response};
use crate::meta;
use crate::model::Model;
use crate::store::{Rating, Store};

type Times = [Option<std::time::SystemTime>; 2];

pub struct App {
    pub store: Store,
    /// Results so far: variant and conditions → answer.
    seen: Mutex<HashMap<String, Value>>,
    /// The rotation base and the times of its files: after `base fill` it is reread by itself.
    base: Mutex<(Times, Arc<Base>)>,
    /// Page development: read its files from disk, not from the program.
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
    serde_json::from_str(body).map_err(|e| format!("cannot read the request: {e}"))
}

impl App {
    pub fn new(store: Store, dev: bool) -> App {
        App { store, seen: Mutex::default(), base: Mutex::default(), dev }
    }

    fn base(&self) -> Result<Arc<Base>, String> {
        let mut b = self.base.lock().unwrap_or_else(|e| e.into_inner());
        self.fresh(&mut b)?;
        Ok(b.1.clone())
    }

    /// The base from the project files: the shared one and what was calculated here. Reread when the files change.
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

    /// Accept a calculation from the page: known rotation, conditions kept, id and bits match, same engine.
    fn add_calc(&self, c: Calc) -> Result<Value, String> {
        let mut b = self.base.lock().unwrap_or_else(|e| e.into_inner());
        self.fresh(&mut b)?;
        let r = b.1.rotations.iter().find(|r| r.id == c.rotation).ok_or("No such rotation in the Base")?;
        c.check(r)?;
        if (c.engine.as_str(), c.version, c.game) != (base::count::ENGINE, ananke::VERSION, ananke::game::CURRENT) {
            return Err(format!("calculated by {} version {}, game {}: reload the page", c.engine, c.version, c.game));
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

    /// The calculation module: the installed one is in `.app`, for development it is the latest `tools/web.sh` build.
    fn engine(&self) -> Option<Vec<u8>> {
        let own = self.store.root.join(".app/engine.wasm");
        let dev = self.store.root.join("target/web/web.wasm");
        let order = if self.dev { [dev, own] } else { [own, dev] };
        order.iter().find_map(|p| std::fs::read(p).ok())
    }

    /// Which pictures exist: game portraits, weapons and artifacts are files in `ui/img`; without them the page shows letters.
    fn pictures(&self, group: &str) -> Vec<String> {
        let dir = self.store.root.join("crates/app/ui/img").join(group);
        let mut v: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|f| f.file_name().to_str()?.strip_suffix(".webp").map(String::from)).collect();
        v.sort();
        v
    }

    /// A picture at `group/key.webp`; only letters, digits and `_` are allowed, so the path cannot leave the folder.
    fn picture(&self, path: &str) -> Option<Vec<u8>> {
        let (group, key) = path.strip_suffix(".webp")?.split_once('/')?;
        let plain = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        (plain(group) && plain(key)).then(|| std::fs::read(self.store.root.join("crates/app/ui/img").join(group).join(format!("{key}.webp"))).ok())?
    }

    fn eval(&self, t: Task) -> Result<Value, String> {
        if t.items.is_empty() || t.items.len() > 8 {
            return Err("one to eight variants at a time".into());
        }
        if t.lag.0 < 0 || t.lag.1 < t.lag.0 || t.lag.1 > 60 {
            return Err("the delay must be from 0 to 60 frames".into());
        }
        let key = |m: &Model| serde_json::to_string(&(m, t.lag, t.rolls, t.detail)).unwrap_or_default();
        let lock = || self.seen.lock().unwrap_or_else(|e| e.into_inner());
        let mut out: Vec<Option<Value>> = t.items.iter().map(|m| lock().get(&key(m)).cloned()).collect();
        let todo: Vec<usize> = (0..out.len()).filter(|&i| out[i].is_none()).collect();
        if !todo.is_empty() {
            let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).saturating_sub(2).clamp(1, 10);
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
                m["img"] = json!({"characters": self.pictures("characters"), "cards": self.pictures("cards"), "weapons": self.pictures("weapons"), "sets": self.pictures("sets"), "talents": self.pictures("talents")});
                Ok(m)
            }
            ("GET", "/api/teams") => Ok(json!(self.base()?.summary())),
            ("GET", "/api/team") => {
                let b = self.base()?.team(arg.strip_prefix("id=").unwrap_or(""));
                if b.rotations.is_empty() { Err("No such team in the Base".into()) } else { Ok(json!(b)) }
            }
            ("GET", "/api/trials") => {
                let (file, id) = (|f: &str| self.store.root.join("base").join(f), arg.strip_prefix("id="));
                let mut t = json!(base::trials::read(&file("trials.json"))?.iter().find(|t| Some(t.team.as_str()) == id));
                if t.is_object() {
                    t["raises"] = json!(base::raises::read(&file("raises.json"))?.iter().find(|p| Some(p.team.as_str()) == id));
                    t["pulls"] = json!(base::pulls::read(&file("pulls.json"))?.iter().find(|p| Some(p.team.as_str()) == id));
                }
                Ok(t)
            }
            ("GET", "/api/variants") => {
                let (v, bad) = self.store.list();
                Ok(json!({"items": v, "bad": bad}))
            }
            ("GET", "/api/variant") => Ok(json!(self.store.get(arg.strip_prefix("id=").unwrap_or(""))?)),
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
            _ => Err("no such address".into()),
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
            // the previous page was at /old
            "/" | "/old" => page("index.html", HTML, include_str!("../ui/index.html")),
            "/base.js" => page("base.js", "text/javascript; charset=utf-8", include_str!("../ui/base.js")),
            "/old.js" => page("old.js", "text/javascript; charset=utf-8", include_str!("../ui/old.js")),
            "/i18n.js" => page("i18n.js", "text/javascript; charset=utf-8", include_str!("../ui/i18n.js")),
            "/edit.js" => page("edit.js", "text/javascript; charset=utf-8", include_str!("../ui/edit.js")),
            "/history.js" => page("history.js", "text/javascript; charset=utf-8", include_str!("../ui/history.js")),
            "/fight.js" => page("fight.js", "text/javascript; charset=utf-8", include_str!("../ui/fight.js")),
            "/ink.js" => page("ink.js", "text/javascript; charset=utf-8", include_str!("../ui/ink.js")),
            "/asks.js" => page("asks.js", "text/javascript; charset=utf-8", include_str!("../ui/asks.js")),
            "/typein.js" => page("typein.js", "text/javascript; charset=utf-8", include_str!("../ui/typein.js")),
            "/guide.js" => page("guide.js", "text/javascript; charset=utf-8", include_str!("../ui/guide.js")),
            "/drag.js" => page("drag.js", "text/javascript; charset=utf-8", include_str!("../ui/drag.js")),
            "/link.js" => page("link.js", "text/javascript; charset=utf-8", include_str!("../ui/link.js")),
            "/why.js" => page("why.js", "text/javascript; charset=utf-8", include_str!("../ui/why.js")),
            "/timeline.js" => page("timeline.js", "text/javascript; charset=utf-8", include_str!("../ui/timeline.js")),
            "/mine.js" => page("mine.js", "text/javascript; charset=utf-8", include_str!("../ui/mine.js")),
            "/linked.js" => page("linked.js", "text/javascript; charset=utf-8", include_str!("../ui/linked.js")),
            "/icons.js" => page("icons.js", "text/javascript; charset=utf-8", include_str!("../ui/icons.js")),
            "/stats.js" => page("stats.js", "text/javascript; charset=utf-8", include_str!("../ui/stats.js")),
            "/lists.js" => page("lists.js", "text/javascript; charset=utf-8", include_str!("../ui/lists.js")),
            "/gear.js" => page("gear.js", "text/javascript; charset=utf-8", include_str!("../ui/gear.js")),
            "/rotation.js" => page("rotation.js", "text/javascript; charset=utf-8", include_str!("../ui/rotation.js")),
            "/stellar.js" => page("stellar.js", "text/javascript; charset=utf-8", include_str!("../ui/stellar.js")),
            "/desk.js" => page("desk.js", "text/javascript; charset=utf-8", include_str!("../ui/desk.js")),
            "/runs.js" => page("runs.js", "text/javascript; charset=utf-8", include_str!("../ui/runs.js")),
            "/line.js" => page("line.js", "text/javascript; charset=utf-8", include_str!("../ui/line.js")),
            "/answers.js" => page("answers.js", "text/javascript; charset=utf-8", include_str!("../ui/answers.js")),
            "/builds.js" => page("builds.js", "text/javascript; charset=utf-8", include_str!("../ui/builds.js")),
            "/share.js" => page("share.js", "text/javascript; charset=utf-8", include_str!("../ui/share.js")),
            "/improve.js" => page("improve.js", "text/javascript; charset=utf-8", include_str!("../ui/improve.js")),
            "/card.js" => page("card.js", "text/javascript; charset=utf-8", include_str!("../ui/card.js")),
            "/rank.js" => page("rank.js", "text/javascript; charset=utf-8", include_str!("../ui/rank.js")),
            "/trials.js" => page("trials.js", "text/javascript; charset=utf-8", include_str!("../ui/trials.js")),
            "/released.js" => page("released.js", "text/javascript; charset=utf-8", include_str!("../ui/released.js")),
            "/ids.js" => page("ids.js", "text/javascript; charset=utf-8", include_str!("../ui/ids.js")),
            "/enka.js" => page("enka.js", "text/javascript; charset=utf-8", include_str!("../ui/enka.js")),
            "/team.js" => page("team.js", "text/javascript; charset=utf-8", include_str!("../ui/team.js")),
            "/pick.js" => page("pick.js", "text/javascript; charset=utf-8", include_str!("../ui/pick.js")),
            "/search.js" => page("search.js", "text/javascript; charset=utf-8", include_str!("../ui/search.js")),
            "/strongest.js" => page("strongest.js", "text/javascript; charset=utf-8", include_str!("../ui/strongest.js")),
            "/count.js" => page("count.js", "text/javascript; charset=utf-8", include_str!("../ui/count.js")),
            // the calculation module and its worker are shared with the prototype in crates/web
            "/engine.js" => page("../../web/page/engine.js", "text/javascript; charset=utf-8", include_str!("../../web/page/engine.js")),
            "/worker.js" => page("../../web/page/worker.js", "text/javascript; charset=utf-8", include_str!("../../web/page/worker.js")),
            "/engine.wasm" => match self.engine() {
                Some(b) => Response::new(200, "application/wasm", b),
                None => Response::new(404, "text/plain; charset=utf-8", "The calculation module is not built: run heimersin update"),
            },
            "/base.css" => page("base.css", "text/css; charset=utf-8", include_str!("../ui/base.css")),
            "/icon.svg" => page("icon.svg", "image/svg+xml", include_str!("../ui/icon.svg")),
            p if p.starts_with("/img/") => match self.picture(&p[5..]) {
                Some(b) => Response::new(200, "image/webp", b),
                None => Response::new(404, "text/plain; charset=utf-8", "no such picture"),
            },
            p if p.starts_with("/api/") => {
                // a failure while parsing foreign text must not lose the response
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.api(&q))).unwrap_or_else(|_| Err("Internal server error, see its window for details".into()));
                match r {
                    Ok(v) => Response::new(200, JSON, v.to_string()),
                    Err(e) => Response::new(400, JSON, json!({"error": e}).to_string()),
                }
            }
            _ => Response::new(404, "text/plain; charset=utf-8", "no such page"),
        }
    }
}
