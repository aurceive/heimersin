//! Background search: rotation (`solve`) and artifacts (`artsearch`) in turn, as in `tools/search/pair.py`. Only what is
//! better on the check rolls is kept, and every improvement is saved at once: stopping loses nothing.

use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::eval::{self, Task};
use crate::model::Model;
use crate::store::{Rating, Store};

/// Threads for the search; two more are left for evaluation from the page.
const THREADS: usize = 8;
const LOG: usize = 300;

/// A message for the page: an English template and its values, `["Pass {0}: artifacts", 2]`. The page translates it.
type Say = Vec<Value>;

#[derive(Clone, Deserialize)]
pub struct Order {
    pub model: Model,
    pub name: String,
    pub minutes: f64,
    /// Fit artifacts too.
    pub gear: bool,
    /// Also search from scratch; otherwise only from the current rotation.
    pub scratch: bool,
    /// The main on-field character; empty means try everyone.
    pub carry: Option<String>,
    pub lag: (i32, i32),
    /// The user's variant without a rotation to write the result to; empty means a new one.
    #[serde(default)]
    pub into: Option<String>,
}

#[derive(Clone, Default, Serialize)]
pub struct State {
    pub running: bool,
    pub name: String,
    pub heroes: Vec<String>,
    pub dry: bool,
    pub lag: (i32, i32),
    pub step: Say,
    pub minutes: f64,
    /// Time since the start, s.
    pub elapsed: f64,
    pub start: Option<Rating>,
    pub best: Option<Rating>,
    /// When each best DPS was reached, and its value.
    pub points: Vec<(f64, f64)>,
    pub log: Vec<Note>,
    /// Where the best one was saved.
    pub saved: Option<String>,
    /// How it ended.
    pub end: Say,
}

/// One attempt: what was tried and what came of it.
#[derive(Clone, Default, Serialize)]
pub struct Note {
    /// Time since the start, s.
    pub at: f64,
    pub what: Say,
    pub mean: Option<f64>,
    pub better: bool,
    /// Why there is no result.
    pub error: Option<Say>,
}

#[derive(Default)]
struct Shared {
    state: State,
    begun: Option<Instant>,
    stop: bool,
    child: Option<Child>,
}

#[derive(Clone)]
pub struct Jobs {
    shared: Arc<Mutex<Shared>>,
    store: Arc<Store>,
}

struct Worker {
    jobs: Jobs,
    order: Order,
    dir: PathBuf,
    best: Option<(Model, Rating)>,
}

impl Jobs {
    pub fn new(store: Arc<Store>) -> Jobs {
        Jobs { shared: Arc::default(), store }
    }

    fn with<R>(&self, f: impl FnOnce(&mut Shared) -> R) -> R {
        f(&mut self.shared.lock().unwrap_or_else(|e| e.into_inner()))
    }

    pub fn running(&self) -> bool {
        self.with(|s| s.state.running)
    }

    pub fn state(&self) -> Value {
        self.with(|s| {
            if let (true, Some(t)) = (s.state.running, s.begun) {
                s.state.elapsed = t.elapsed().as_secs_f64();
            }
            json!(s.state)
        })
    }

    pub fn start(&self, mut o: Order) -> Result<(), String> {
        o.model.head()?;
        if !(0.1..=600.0).contains(&o.minutes) {
            return Err("the search time must be from a few seconds to 10 hours".into());
        }
        if o.lag.0 < 0 || o.lag.1 < o.lag.0 || o.lag.1 > 60 {
            return Err("the delay must be from 0 to 60 frames".into());
        }
        if o.carry.as_ref().is_some_and(|c| !o.model.heroes.iter().any(|h| h.key == *c)) {
            return Err("the main character is not on this team".into());
        }
        if !o.model.fits() {
            o.model.circles.clear();
        }
        o.scratch |= !o.model.has_rotation();
        if o.model.has_rotation() || o.into.as_ref().is_some_and(|i| self.store.get(i).is_ok_and(|e| e.model.fits())) {
            o.into = None;
        }
        self.with(|s| {
            if s.state.running {
                return Err("a search is already running: wait for it or stop it".to_string());
            }
            *s = Shared { state: State { running: true, name: o.name.clone(), heroes: o.model.heroes.iter().map(|h| h.key.clone()).collect(), dry: o.model.dry, lag: o.lag, minutes: o.minutes, step: vec![json!("Starting")], ..Default::default() }, begun: Some(Instant::now()), ..Default::default() };
            Ok(())
        })?;
        let jobs = self.clone();
        std::thread::spawn(move || {
            let dir = jobs.store.root.join(".app").join("work").join(format!("{}", std::process::id()));
            let mut w = Worker { jobs: jobs.clone(), order: o, dir: dir.clone(), best: None };
            let end = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| w.run())) {
                Ok(Ok(())) => None,
                Ok(Err(e)) => Some(e),
                Err(_) => Some("The search stopped because of an internal error".into()),
            };
            let _ = std::fs::remove_dir_all(&dir);
            jobs.with(|s| {
                s.state.elapsed = s.begun.map_or(0.0, |t| t.elapsed().as_secs_f64());
                s.state.running = false;
                s.state.step = vec![];
                s.state.end = vec![json!(end.unwrap_or_else(|| if s.stop && s.state.best.is_none() { "Stopped before the first rotation was found" } else if s.stop { "Stopped" } else { "Time is up" }.into()))];
                s.child = None;
            });
        });
        Ok(())
    }

    pub fn stop(&self) {
        self.with(|s| {
            s.stop = s.state.running;
            if let Some(c) = s.child.as_mut() {
                let _ = c.kill();
            }
        });
    }
}

impl Worker {
    fn log(&self, note: Note) {
        let at = self.elapsed();
        self.jobs.with(|s| {
            s.state.log.push(Note { at, ..note });
            let n = s.state.log.len().saturating_sub(LOG);
            s.state.log.drain(..n);
        });
    }

    fn elapsed(&self) -> f64 {
        self.jobs.with(|s| s.begun.map_or(0.0, |t| t.elapsed().as_secs_f64()))
    }

    fn over(&self) -> bool {
        self.jobs.with(|s| s.stop) || self.elapsed() >= self.order.minutes * 60.0
    }

    /// A program next to the server. `false`: stopped or failed.
    fn run_tool(&self, name: &str, args: &[String]) -> Result<bool, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name(format!("{name}{}", std::env::consts::EXE_SUFFIX));
        let mut p = Command::new(&exe)
            .args(args)
            .env("RAYON_NUM_THREADS", THREADS.to_string())
            .env("ANANKE_MEM_GB", "4")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("could not start {}: {e}", exe.display()))?;
        let (out, mut err) = (p.stdout.take().expect("piped"), p.stderr.take().expect("piped"));
        let bad = std::thread::spawn(move || {
            let mut s = String::new();
            let _ = err.read_to_string(&mut s);
            s
        });
        // a stop may have come while the program was starting
        let stopped = self.jobs.with(|s| {
            if s.stop {
                let _ = p.kill();
            }
            s.child = Some(p);
            s.stop
        });
        if !stopped {
            // its output must be read, or the program would wait
            BufReader::new(out).lines().map_while(Result::ok).for_each(drop);
        }
        let child = self.jobs.with(|s| s.child.take());
        let done = child.is_some_and(|mut c| c.wait().is_ok_and(|s| s.success()));
        let bad = bad.join().unwrap_or_default();
        if !done && !self.jobs.with(|s| s.stop) {
            self.log(Note { what: self.jobs.with(|s| s.state.step.clone()), error: Some(vec![json!("{0} failed: {1}"), json!(name), json!(bad.trim().lines().take(3).collect::<Vec<_>>().join(" "))]), ..Default::default() });
        }
        Ok(done)
    }

    /// Evaluate; keep and record it if better.
    fn take(&mut self, m: Model, what: Say) -> Result<bool, String> {
        let t = Task { items: vec![m.clone()], lag: self.order.lag, rolls: 300, detail: false };
        let v = eval::run(&t, THREADS, Duration::from_secs(120))?;
        let v = &v[0];
        if let Some(e) = v["error"].as_str() {
            self.log(Note { what, error: Some(vec![json!(e)]), ..Default::default() });
            return Ok(false);
        }
        let r = Rating { mean: v["mean"].as_f64().unwrap_or(0.0), se: v["se"].as_f64().unwrap_or(0.0), lag: self.order.lag };
        if self.best.is_some() && v["skipped"].as_u64().unwrap_or(0) > 0 {
            self.log(Note { what, mean: Some(r.mean), error: Some(vec![json!("some action cannot be played in some fights")]), ..Default::default() });
            return Ok(false);
        }
        let better = self.best.as_ref().is_none_or(|b| r.mean > b.1.mean * (1.0 + 1e-6));
        self.log(Note { what, mean: Some(r.mean), better, ..Default::default() });
        if better {
            self.best = Some((m, r));
            let at = self.elapsed();
            self.jobs.with(|s| {
                s.state.best = Some(r);
                s.state.points.push((at, r.mean));
            });
        }
        Ok(better)
    }

    fn save(&self) -> Result<(), String> {
        let Some((m, r)) = &self.best else { return Ok(()) };
        let old = self.jobs.with(|s| s.state.saved.clone()).or_else(|| self.order.into.clone());
        let id = self.jobs.store.save(old.as_deref(), &self.order.name, m, Some(*r))?;
        self.jobs.with(|s| s.state.saved = Some(id));
        Ok(())
    }

    fn step(&self, what: &Say) {
        self.jobs.with(|s| s.state.step = what.clone());
    }

    fn found(&mut self, file: &Path, what: Say) -> Result<(), String> {
        let Ok(text) = std::fs::read_to_string(file) else { return Ok(()) };
        if self.take(Model::parse(&text)?, what)? {
            self.save()?;
        }
        Ok(())
    }

    fn run(&mut self) -> Result<(), String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let at = |n: &str| self.dir.join(n).to_string_lossy().into_owned();
        let (start, now, out) = (at("start.txt"), at("best.txt"), at("out"));
        let write = |p: &str, m: &Model| std::fs::write(p, m.text()?).map_err(|e| e.to_string());
        let mut o = self.order.clone();
        write(&start, &o.model)?;
        if o.model.has_rotation() {
            let what = vec![json!("Current rotation")];
            self.step(&what);
            self.take(o.model.clone(), what)?;
            let r = self.best.as_ref().map(|b| b.1);
            self.jobs.with(|s| s.state.start = r);
        }
        let lag = format!("{},{}", o.lag.0, o.lag.1);
        let file = PathBuf::from(format!("{out}.txt"));
        for k in 1.. {
            // shorter slices when time is short, or one attempt would use it all
            let secs = |w: &Worker| (o.minutes * 60.0 - w.elapsed()).clamp(15.0, 50.0).round();
            let common = |w: &Worker| ["-s".into(), secs(w).to_string(), "-seed".into(), (k * 7).to_string(), "-lag".into(), lag.clone(), "-o".into(), out.clone()];
            if self.over() {
                return Ok(());
            }
            if o.scratch {
                let what = vec![json!("Pass {0}: from scratch"), json!(k)];
                self.step(&what);
                let mut a = vec![start.clone()];
                a.extend(o.carry.iter().flat_map(|c| ["-carry".to_string(), c.clone()]));
                a.extend(common(self));
                let _ = std::fs::remove_file(&file);
                // even after a stop: solve saves its best along the way
                self.run_tool("solve", &a)?;
                self.found(&file, what)?;
            }
            if self.over() {
                return Ok(());
            }
            if let Some((m, _)) = &self.best {
                write(&now, m)?;
                let what = vec![json!("Pass {0}: improving the best one"), json!(k)];
                self.step(&what);
                let mut a = vec![now.clone(), "-from".into(), now.clone()];
                a.extend(common(self));
                let _ = std::fs::remove_file(&file);
                // an unplayable rotation is no starting point
                o.scratch |= !self.run_tool("solve", &a)?;
                self.found(&file, what)?;
            } else if k >= 3 {
                return Err("No rotation could be played in three attempts: check the team and the gear".into());
            }
            if self.over() {
                return Ok(());
            }
            if let (true, Some((m, _))) = (o.gear, &self.best) {
                write(&now, m)?;
                // the next rotation is built for the new gear
                let what = vec![json!("Pass {0}: artifacts"), json!(k)];
                self.step(&what);
                let _ = std::fs::remove_file(&file);
                let a = [now.as_str(), "-energy", "480,720,24", "-check", "0", "-lag", &lag, "-o", &format!("{out}.txt")].map(String::from);
                if self.run_tool("artsearch", &a)? {
                    self.found(&file, what)?;
                    if let Some((m, _)) = &self.best {
                        write(&start, m)?;
                    }
                }
            }
        }
        Ok(())
    }
}
