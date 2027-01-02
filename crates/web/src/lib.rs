//! Поиск и расчёты в браузере: ананке, пронойя и правила базы одним модулем WebAssembly (docs/browser.md).
//!
//! Общение со страницей — строками JSON: вопрос [`Ask`], ответ — JSON или `{"error": …}`. У каждого потока браузера свой
//! экземпляр модуля. Один из них — распорядитель (`lead`, `next`, `done`), остальные — работники (`work`). Часы — от
//! страницы.

use std::cell::RefCell;

use base::data::{Base, Calc, Rotation};
use base::rules::{Energy, Level};
use heimersin_app::{eval, meta, model::{Character, Model}};
use pronoia::build::{Art, TeamConfig};
use pronoia::search::chief::{Chief, Order};
use pronoia::search::fit::{Scorer, climb_among};
use pronoia::search::measure::{Measure, SEARCH_SEED};
use pronoia::search::{pick, scout};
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
    Count { rotation: Rotation, characters: Vec<base::model::Character>, energy: Energy, by: String },
    /// Score variants and break their fights down, as the server does (`/api/eval`).
    Eval(eval::Task),
    /// A variant as a gcsim config (`/api/text`).
    Text(Model),
    /// The variant in a gcsim config (`/api/parse`).
    Parse(String),
    /// Refit the artifact stats of a team to its rotation, as `artsearch` does; with `who` only those of one character, and with
    /// `hold` the main stats stay.
    Refit { model: Model, lag: (i32, i32), #[serde(default)] who: Option<String>, #[serde(default)] hold: bool },
    /// The best artifacts for one character of the model out of `items`; the sets are those the model says. `most` is how
    /// many fives to play at every step when the formula cannot tell.
    Pick { model: Model, lag: (i32, i32), who: String, items: Vec<pick::Item>, #[serde(default)] start: Option<pick::Five>, most: usize },
    /// A fast look at teams of characters out of `pool`, each a list of numbers: is a team worth a search? `main` is the place of
    /// the one who has to be on the field and deal the most. The answers go in the order of the teams, `null` for one that
    /// cannot be played so. With `tops` the rounds are fitted from that many orders, and the configs come too.
    Scout { pool: Vec<Character>, teams: Vec<Vec<usize>>, #[serde(default)] main: Option<usize>, #[serde(default)] tops: usize },
    /// Everything the site without a server gives out ready-made: the reference, the team list and every team
    /// (`tools/site.mjs`).
    Site(Base),
}

#[derive(Default)]
pub struct State {
    worker: Option<Worker>,
    chief: Option<Chief>,
    ready: usize,
}

/// The fights artifacts are chosen on: energy from enemies and attacks is random, as in the search.
fn fights(lag: (i32, i32)) -> Measure {
    Measure::new(14400, 6).lag(lag.0, lag.1).energy(480, 720, 24, SEARCH_SEED)
}

/// The best stats the climb finds for this rotation.
fn refit(m: &Model, lag: (i32, i32), who: Option<&str>, hold: bool) -> Result<Model, String> {
    let src = m.text()?;
    let fights = eval::conditions(fights(lag), m, &src)?;
    let (mut team, mut arts) = TeamConfig::mixed(&src);
    for (i, h) in m.characters.iter().enumerate().filter(|(_, h)| who.is_some_and(|w| h.key != w)) {
        team.fixed[i].get_or_insert(format!("{} stays", h.key));
    }
    let mains = |a: &Art| (a.sands, a.goblet, a.circlet);
    let from: Vec<_> = arts.iter().map(mains).collect();
    climb_among(&Scorer::new(&fights, &team, &arts)?, &mut arts, &|c, a| !hold || mains(a) == from[c]);
    let mut x = Model { hp: m.hp, ..Model::parse(&team.text(&arts))? };
    // real artifacts stay, together with the standard ones kept beside them, and so does whoever is not fitted
    for (x, h) in x.characters.iter_mut().zip(&m.characters).filter(|(_, h)| h.own.is_some() || who.is_some_and(|w| h.key != w)) {
        *x = h.clone();
    }
    Ok(x)
}

/// One team of [`Ask::Scout`]. A team that cannot be played is no reason to leave out the others.
fn scout(pool: &[Character], team: &[usize], main: Option<usize>, tops: usize) -> Option<Value> {
    let characters = team.iter().map(|&i| pool.get(i).cloned()).collect::<Option<Vec<_>>>()?;
    if main.is_some_and(|c| c >= characters.len()) {
        return None;
    }
    let head = Model { characters, rounds: vec![], dry: false, hp: false, game: None, rotations: vec![] }.head().ok()?;
    let looks = if tops > 0 { scout::close(&head, main, tops).ok()? } else { vec![scout::rough(&head, main).ok()??] };
    let l = looks.first()?;
    let files: Vec<&String> = looks.iter().map(|l| &l.file).filter(|f| !f.is_empty()).collect();
    Some(json!({"dps": l.dps, "carry": l.carry, "shares": l.shares, "files": files}))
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
            Ask::Next(now) => {
                let c = self.chief.as_mut().ok_or(none)?;
                match c.next(now) {
                    // the time ran out before any rotation was found: no answer will come to end the search
                    None if c.over() => json!({"over": true}),
                    o => json!(o),
                }
            }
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
            Ask::Count { rotation, characters, energy, by } => json!(base::count::count(&rotation, &rotation.with(&characters, energy), &by)?),
            Ask::Eval(t) => json!(t.items.iter().map(|m| eval::score(m, &t).map_or_else(|e| json!({"error": e}), |s| json!(s))).collect::<Vec<_>>()),
            Ask::Text(m) => json!({"text": m.text()?}),
            Ask::Parse(t) => json!(Model::parse(&t)?),
            Ask::Refit { model, lag, who, hold } => json!(refit(&model, lag, who.as_deref(), hold)?),
            Ask::Pick { model, lag, who, items, start, most } => {
                let h = model.characters.iter().find(|h| h.key == who).ok_or(format!("{who}: no such character"))?;
                let need: Vec<(String, usize)> = h.sets.iter().map(|p| (p.key.clone(), p.count.clamp(0, 5) as usize)).collect();
                let src = model.text()?;
                json!(pick::pick(&eval::conditions(fights(lag), &model, &src)?, &src, &who, &need, &items, start, most)?)
            }
            Ask::Scout { pool, teams, main, tops } => json!(teams.iter().map(|t| scout(&pool, t, main, tops)).collect::<Vec<_>>()),
            Ask::Site(b) => {
                let mut about = meta::meta();
                (about["engine"], about["version"]) = (json!(base::count::ENGINE), json!(ananke::VERSION));
                let teams: serde_json::Map<String, Value> = b.teams().into_iter().map(|id| (id.to_string(), json!(b.team(id)))).collect();
                json!({"meta": about, "teams": b.summary(), "team": teams})
            }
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

    /// The site without a server: ready-made data covers the whole base, and a fight gives the number the base would hold.
    #[test]
    fn the_site_needs_no_server() {
        let ask = |v: Value| -> Value { serde_json::from_str(&reply(&v.to_string(), &|| 0.0)).unwrap() };
        let all: Value = serde_json::from_str(include_str!("../../../base/base.json")).unwrap();
        let v = ask(json!({"site": all}));
        assert_eq!((&v["meta"]["engine"], &v["meta"]["version"]), (&json!("ananke"), &json!(ananke::VERSION)));
        let (mut rotations, mut calcs) = (0, 0);
        for s in v["teams"].as_array().unwrap() {
            let d = &v["team"][s["id"].as_str().unwrap()];
            rotations += d["rotations"].as_array().unwrap().len();
            calcs += d["calcs"].as_array().unwrap().len();
        }
        assert_eq!((rotations, calcs), (all["rotations"].as_array().unwrap().len(), all["calcs"].as_array().unwrap().len()));

        let c = all["calcs"].as_array().unwrap().iter().find(|c| c["energy"] == "usual" && c["whole"] == c["rolls"]).unwrap();
        let r = all["rotations"].as_array().unwrap().iter().find(|r| r["id"] == c["rotation"]).unwrap();
        let model = json!({"characters": c["characters"], "rounds": r["rounds"], "dry": false});
        let got = ask(json!({"eval": {"items": [model], "lag": [0, 10], "rolls": 300, "detail": true}}));
        // the same number as the base would write today; the stored one may be by an earlier version of the engine
        let (rotation, calc): (Rotation, Calc) = (serde_json::from_value(r.clone()).unwrap(), serde_json::from_value(c.clone()).unwrap());
        assert_eq!(got[0]["mean"], json!(base::count::play(&rotation, &calc.model(&rotation), "").unwrap().mean));
        assert!(got[0]["detail"]["line"].as_array().is_some_and(|l| !l.is_empty()));
        let text = ask(json!({"text": model}))["text"].clone();
        assert!(text.as_str().unwrap().contains("active "));
        assert_eq!(ask(json!({"parse": text})), model);

        // other stats for the same rotation; weapons, sets and rounds stay
        let mut worse = model.clone();
        worse["characters"][0]["free"] = json!([0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let i = pronoia::kqms::sub("er").unwrap() as usize;
        for (k, n) in [(i, 10), (pronoia::kqms::sub("def").unwrap() as usize, 10)] {
            worse["characters"][0]["free"][k] = json!(n);
        }
        let fit = ask(json!({"refit": {"model": worse, "lag": [0, 10]}}));
        assert_eq!((&fit["rounds"], &fit["characters"][0]["weapon"], &fit["characters"][0]["sets"]), (&model["rounds"], &model["characters"][0]["weapon"], &model["characters"][0]["sets"]));
        let both = ask(json!({"eval": {"items": [worse, fit], "lag": [0, 10], "rolls": 100, "detail": false}}));
        assert!(both[1]["mean"].as_f64() > both[0]["mean"].as_f64(), "{both}");
        // one character, with other main stats that stay
        let who = worse["characters"][0]["key"].clone();
        worse["characters"][0]["sands"] = json!("er");
        worse["characters"][0]["free"] = json!([2, 2, 2, 2, 2, 2, 2, 2, 2, 2]);
        let one = ask(json!({"refit": {"model": worse, "lag": [0, 10], "who": who, "hold": true}}));
        assert_eq!(one["characters"][1], worse["characters"][1]);
        assert_eq!(one["characters"][0]["sands"], "er");
        assert_ne!(one["characters"][0]["free"], worse["characters"][0]["free"], "{one}");
    }

    /// Real artifacts and levels: they survive a config, change the damage, and refitting touches only the others.
    #[test]
    fn real_artifacts_are_played_as_they_are() {
        let ask = |v: Value| -> Value { serde_json::from_str(&reply(&v.to_string(), &|| 0.0)).unwrap() };
        let std = ask(json!({"parse": include_str!("../../ananke/tests/fight/pair-even.txt")}));
        assert!(std["error"].is_null(), "{std}");
        assert!(std["characters"][0].get("own").is_none() && std["characters"][0].get("level").is_none(), "{std}");
        let mut real = std.clone();
        real["characters"][0]["own"] = json!({"hp": 4780.0, "atk": 311.0, "atk%": 0.932, "cr": 0.402, "cd": 0.81, "er": 0.12});
        real["characters"][0]["level"] = json!([80, 90]);
        real["characters"][0]["arm"] = json!([70, 70]);
        let text = ask(json!({"text": real}))["text"].clone();
        let back = ask(json!({"parse": text}));
        for k in ["own", "level", "arm", "weapon", "sets", "cons"] {
            assert_eq!(back["characters"][0][k], real["characters"][0][k], "{k}");
        }
        assert_eq!((&back["characters"][1], &back["rounds"]), (&std["characters"][1], &std["rounds"]));
        let mean = |m: &Value| ask(json!({"eval": {"items": [m], "lag": [0, 10], "rolls": 50, "detail": false}}))[0]["mean"].as_f64().unwrap();
        let mut low = real.clone();
        low["characters"][0]["own"]["cd"] = json!(0.1);
        let mut young = real.clone();
        young["characters"][0]["level"] = json!([60, 60]);
        assert!(mean(&real) > mean(&low) && mean(&real) > mean(&young));
        let fit = ask(json!({"refit": {"model": real, "lag": [0, 10]}}));
        assert_eq!(fit["characters"][0], real["characters"][0]);
        assert!(mean(&fit) >= mean(&real));
        // no artifacts at all is a build too, and unknown stats are refused
        real["characters"][0]["own"] = json!({});
        assert!(mean(&real) > 0.0);
        real["characters"][0]["own"] = json!({"hp=1; options": 1.0});
        assert!(ask(json!({"text": real}))["error"].is_string());
        // the Base takes standard builds only
        assert!(base::rules::check(text.as_str().unwrap()).is_err_and(|e| e.iter().any(|p| p.contains("KQMS")) && e.iter().any(|p| p.contains("80"))));
    }

    /// An own team may ask for an enemy whose HP runs out: only what looks at the HP changes, and nothing without the switch.
    #[test]
    fn the_hp_of_the_enemy_is_a_choice() {
        let ask = |v: Value| -> Value { serde_json::from_str(&reply(&v.to_string(), &|| 0.0)).unwrap() };
        let plain = ask(json!({"parse": include_str!("../../ananke/tests/fight/pair-even.txt")}));
        assert!(plain.get("hp").is_none(), "{plain}");
        let eval = |m: &Value| ask(json!({"eval": {"items": [m], "lag": [0, 10], "rolls": 50, "detail": true}}))[0].clone();
        let with = |m: &Value| {
            let mut m = m.clone();
            m["hp"] = json!(true);
            m
        };
        // nothing in this team looks at it: the same answer
        assert_eq!(eval(&with(&plain)), eval(&plain));
        let mut wolf = ask(json!({"parse": include_str!("../../../rotations/mavuika/best.txt")}));
        let who = wolf["characters"].as_array_mut().unwrap().iter_mut().find(|h| h["key"] == "mavuika").unwrap();
        (who["weapon"], who["params"]) = (json!("wolfsgravestone"), json!({}));
        let (full, real) = (eval(&wolf), eval(&with(&wolf)));
        assert!(full.get("hp").is_none() && real["mean"].as_f64() > full["mean"].as_f64(), "{} {}", full["mean"], real["mean"]);
        // as much HP as the team deals in a fight
        let damage = real["mean"].as_f64().unwrap() * real["seconds"].as_f64().unwrap();
        assert!((real["hp"].as_f64().unwrap() / damage - 1.0).abs() < 0.01, "{} {damage}", real["hp"]);
        // the fitted model keeps the choice, and the Base does not take it
        assert_eq!(ask(json!({"refit": {"model": with(&plain), "lag": [0, 10]}}))["hp"], true);
        let m: Model = serde_json::from_value(with(&plain)).unwrap();
        let said = |m: &Model| base::rules::problems(m).len();
        assert_eq!(said(&m), said(&Model { hp: false, ..m.clone() }) + 1);
    }

    /// Picking from an inventory: the answer keeps the sets, and playing it gives the promised damage.
    #[test]
    fn artifacts_out_of_an_inventory() {
        let ask = |v: Value| -> Value { serde_json::from_str(&reply(&v.to_string(), &|| 0.0)).unwrap() };
        let mut model = ask(json!({"parse": include_str!("../../../rotations/flins/best.txt")}));
        let (who, set) = (model["characters"][0]["key"].clone(), "noblesseoblige");
        model["characters"][0]["sets"] = json!([{"key": set, "count": 4}]);
        let mains = [json!({"hp": 4780.0}), json!({"atk": 311.0}), json!({"atk%": 0.466}), json!({"atk%": 0.466}), json!({"cr": 0.311})];
        let items: Vec<Value> = (0..20)
            .map(|i| {
                let mut stats = mains[i % 5].clone();
                stats["cd"] = json!(0.05 * (i / 5) as f64);
                stats["er"] = json!(0.15);
                json!({"slot": i % 5, "set": if i < 15 { set } else { "other" }, "stats": stats})
            })
            .collect();
        let got = ask(json!({"pick": {"model": model, "lag": [0, 10], "who": who, "items": items, "most": 12}}));
        // CRIT DMG only grows with the number, and one piece may be of another set
        let five: Vec<u64> = got["five"].as_array().unwrap_or_else(|| panic!("{got}")).iter().map(|x| x.as_u64().unwrap()).collect();
        assert!(five.iter().enumerate().all(|(s, i)| *i as usize % 5 == s), "{got}");
        assert_eq!((five.iter().filter(|i| **i >= 15).count(), five.iter().filter(|i| **i >= 10).count()), (1, 5), "{got}");
        model["characters"][0]["sets"] = json!([{"key": "instructor", "count": 4}]);
        assert!(ask(json!({"pick": {"model": model, "lag": [0, 10], "who": who, "items": items, "most": 12}})).is_null());
    }

    /// Choosing among teams: the numbers of the characters, a team that cannot be made, and a start for the search.
    #[test]
    fn a_look_at_many_teams() {
        let ask = |v: Value| -> Value { serde_json::from_str(&reply(&v.to_string(), &|| 0.0)).unwrap() };
        let flins = ask(json!({"parse": include_str!("../../../rotations/flins/best.txt")}));
        let pool = &flins["characters"];
        let far = ask(json!({"scout": {"pool": pool, "teams": [[0, 1, 2, 3], [0, 1], [0, 0], [0, 9]]}}));
        assert!(far[0]["dps"].as_f64() > far[1]["dps"].as_f64() && far[0]["files"] == json!([]), "{far}");
        assert!(far[2].is_null() && far[3].is_null(), "{far}");
        let near = ask(json!({"scout": {"pool": pool, "teams": [[0, 1, 2, 3]], "main": 0, "tops": 2}}));
        assert!(near[0]["dps"].as_f64() > Some(0.0) && near[0]["files"].as_array().is_some_and(|f| f.len() == 2), "{near}");
        assert_eq!(near[0]["carry"], 0);
    }

    /// A search whose time ran out before the first rotation says so instead of keeping the page waiting.
    #[test]
    fn a_search_without_time_ends() {
        let ask = |v: Value| -> Value { serde_json::from_str(&reply(&v.to_string(), &|| 0.0)).unwrap() };
        ask(json!({"task": {"src": include_str!("../../ananke/tests/fight/pair-even.txt"), "carry": null, "ready": [], "lag": [0, 0], "walk": false}}));
        ask(json!({"lead": {"secs": 1.0, "seed": 1, "threads": 1}}));
        assert_eq!(ask(json!({"next": 2.0})), json!({"over": true}));
    }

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
