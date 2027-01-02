//! The whole app: a config survives the round trip, and the real server answers as it should.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use pronoia::search::measure::Measure;
use heimersin_app::eval;
use heimersin_app::model::Model;
use serde_json::{Value, json};

fn project() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn records() -> Vec<(String, String)> {
    let dirs = std::fs::read_dir(project().join("rotations")).unwrap().flatten().map(|d| d.path());
    let files = dirs.flat_map(|d| ["best.txt", "no-energy.txt"].map(|f| d.join(f))).filter(|p| p.exists());
    files.map(|p| (p.display().to_string(), std::fs::read_to_string(&p).unwrap())).collect()
}

/// A record parsed and rebuilt is the same fight on every roll.
#[test]
fn records_survive_the_round_trip() {
    let all = records();
    assert_eq!(all.len(), 35);
    for (p, src) in all {
        let m = Model::parse(&src).unwrap_or_else(|e| panic!("{p}: {e}"));
        let text = m.text().unwrap();
        assert_eq!(Model::parse(&text).unwrap(), m, "{p}");
        assert!(m.has_rotation(), "{p}");
        assert_eq!(m.dry, p.contains("no-energy"), "{p}");
        let c = Measure::new(14400, 6).check(6);
        let play = |s: &str| c.stats(&c.fight(s).unwrap()).each;
        assert_eq!(play(&src), play(&text), "{p}");
    }
}

/// A round with a condition or a loop stays as it is written, and an action "if ready" works inside it.
#[test]
fn conditions_survive_the_round_trip() {
    let (_, src) = records().into_iter().find(|r| Path::new(&r.0).ends_with("user/best.txt")).unwrap();
    let mut m = Model::parse(&src).unwrap();
    for r in &mut m.rounds {
        *r = format!("{r}; while .yaemiko.skill.cd > 600 {{ wait(1); }} if .yaemiko.burst.ready {{ yaemiko burst; }} else {{ yaemiko skill?, attack:1; }} odette burst?0.5; if .danica.burst.ready?1 {{ danica burst; }} else {{ danica attack:1; }}");
    }
    let text = m.text().unwrap();
    assert!(!text.contains('?') && text.contains("f() + 30") && text.contains("f() + 60"), "{text}");
    assert_eq!(Model::parse(&text).unwrap(), m);
    let c = Measure::new(14400, 6).check(2);
    c.stats(&c.fight(&text).unwrap());
}

/// `skill?20` is played as soon as the skill is ready, and after the time it is skipped; a character off the field comes out to wait.
#[test]
fn an_action_waits_to_be_ready() {
    let (_, src) = records().into_iter().find(|r| Path::new(&r.0).ends_with("user/best.txt")).unwrap();
    let mut m = Model::parse(&src).unwrap();
    let mut played = |wait: &str| {
        m.rounds = vec![format!("danica skill; odette attack:1; danica skill?{wait}; yaemiko skill; anastasya attack:1"); 6];
        let c = Measure::new(14400, 6);
        c.rounds(&m.text().unwrap()).unwrap()
    };
    let [skip, second, long, longer] = ["", "1", "20", "40"].map(|w| played(w).join("; "));
    let casts = |s: &str| s.matches("danica skill").count();
    assert!(casts(&skip) < casts(&second) && casts(&second) < casts(&long), "{skip}\n{second}\n{long}");
    // the limit is only a limit
    assert_eq!(long, longer);
}

/// A condition on `round` plays the same as rounds written apart, and a written config is read back as it was.
#[test]
fn conditions_know_the_round() {
    let (_, src) = records().into_iter().find(|r| Path::new(&r.0).ends_with("user/best.txt")).unwrap();
    let base = Model::parse(&src).unwrap();
    let round = "danica skill; odette attack:1; yaemiko skill; anastasya attack:1";
    let played = |rounds: Vec<String>| {
        let m = Model { rounds, ..base.clone() };
        let text = m.text().unwrap();
        (Measure::new(14400, 6).rounds(&text).unwrap(), text, m)
    };
    for (when, on) in [("is_even(round) == 0", [1, 3, 5].as_slice()), ("is_even(round)", &[2, 4, 6]), ("round == 1 || round == 4", &[1, 4])] {
        let (one, text, m) = played(vec![format!("{round}; if {when} {{ anastasya attack:2; }}"); 6]);
        let (apart, plain, _) = played((1..=6).map(|i| if on.contains(&i) { format!("{round}, attack:2") } else { round.to_string() }).collect());
        let flat = |v: Vec<String>| v.join("|").replace("attack:1, attack:2", "attack:3");
        assert_eq!(flat(one), flat(apart), "{when}");
        assert!(text.contains("let round = 1; ") && !plain.contains("round ="), "{text}");
        assert_eq!(Model::parse(&text).unwrap(), m);
    }
    let first = Model { rounds: vec!["if .danica.skill.ready && (round == 1 || round == 4) { danica skill; } odette attack:1; yaemiko skill; anastasya attack:1".into(); 6], ..base.clone() };
    assert!(first.text().unwrap().contains("active danica;"));
}

/// A program with a loop becomes six rounds, and mistakes are explained.
#[test]
fn loops_become_rounds_and_mistakes_are_told() {
    let (_, src) = records().into_iter().find(|r| Path::new(&r.0).ends_with("user/best.txt")).unwrap();
    let m = Model::parse(&src).unwrap();
    let head = m.head().unwrap();
    let looped = format!("{head}active yae;\nfor let i = 0; i < 6; i = i + 1 {{\n  yae skill:3; odette skill:2; danica skill, burst; tsaritsa skill[hold=1], attack:3, burst, attack:5;\n}}\n");
    let x = Model::parse(&looped).unwrap();
    assert_eq!(x.rounds.len(), 6);
    assert!(x.rounds[0].starts_with("yaemiko skill, skill, skill; odette skill, skill; danica skill, burst; anastasya"), "{}", x.rounds[0]);
    let wrong = |f: &dyn Fn(&mut Model)| {
        let mut y = m.clone();
        f(&mut y);
        y.text().unwrap_err()
    };
    assert!(wrong(&|y| y.characters[0].free[0] += 1).contains("21"));
    assert!(wrong(&|y| drop(y.rounds.pop())).contains("6"));
    assert!(wrong(&|y| y.characters[1].key = y.characters[0].key.clone()).contains("дважды"));
    assert!(wrong(&|y| y.characters[1].weapon = "x\" refine=1;\nwhile 1 {}".into()).contains("недопустимое"));
    assert!(Model::parse("yae char lvl=90/90 cons=0 talent=1,1,1;").is_err());
}

/// Every bonus in the records has a source named in both languages, and one value range wherever it is shown.
#[test]
fn every_bonus_has_a_source() {
    let task = |m: Model| eval::Task { items: vec![m], lag: (0, 10), rolls: 2, detail: true };
    let mut lunar = 0;
    for (p, src) in records() {
        let m = Model::parse(&src).unwrap();
        let d = eval::score(&m, &task(m.clone())).unwrap().detail.unwrap();
        // the set strengthens lunar reactions only while its CRIT Rate lasts, also for those of the team who make none
        let spans = |id: &str| d["ribbon"]["buffs"].as_array().unwrap().iter().find(|b| b["id"] == id).map(|b| b["spans"].as_array().unwrap().len());
        if let Some(n) = spans("gleaming-moon-intent-cr") {
            assert_eq!(spans("gleaming-moon-intent-reaction"), Some(n), "{p}");
            lunar += 1;
        }
        for b in d["ribbon"]["buffs"].as_array().unwrap() {
            assert!(b["en"].as_str().is_some_and(|n| n.is_ascii()), "{p}: {b}");
            for x in d["buffs"].as_array().unwrap().iter().filter(|x| x["id"] == b["id"]) {
                assert_eq!((&x["range"], &x["give"]), (&b["range"], &b["give"]), "{p}");
            }
            assert!(b["name"].as_str().is_some_and(|n| n.chars().any(|c| c >= 'А') || n.starts_with("Epochal")), "{p}: {b}");
        }
    }
    assert!(lunar > 0);
}

/// So have those that no record uses.
#[test]
fn other_bonuses_have_a_source() {
    for (id, name) in [("vvhydro", "Viridescent Venerer (4)"), ("superconduct-phys-shred", "Superconduct"), ("anemo-res-cd", "Anemo Resonance"), ("flins-c2-res", "Flins, C2"), ("amos", "Amos' Bow"), ("nocturne-hp", "Nocturne's Curtain Call"), ("ning-screen", "Ningguang, A4")] {
        assert_eq!(heimersin_app::meta::source_en(id).as_deref(), Some(name));
    }
}

/// An effect that every new cast prolongs is explained by the last cast, not by the first one of the fight.
#[test]
fn renewed_effects_belong_to_the_last_cast() {
    let task = |m: Model| eval::Task { items: vec![m], lag: (0, 10), rolls: 2, detail: true };
    let mut seen = 0;
    for (p, src) in records() {
        let m = Model::parse(&src).unwrap();
        let d = eval::score(&m, &task(m.clone())).unwrap().detail.unwrap();
        let (r, line) = (&d["ribbon"], d["line"].as_array().unwrap());
        for (h, w) in r["hits"].as_array().unwrap().iter().zip(r["why"].as_array().unwrap()) {
            let name = r["abils"][h[2].as_u64().unwrap() as usize].as_str().unwrap();
            if name != "Skill (DoT)" && name != "Prism Surge" && name != "lunarcharged" && !name.starts_with("Gravity Interference") {
                continue;
            }
            let Some(press) = line.iter().find(|x| x["id"] == w[0]) else { continue };
            seen += 1;
            assert!(h[0].as_i64().unwrap() - press["f"].as_i64().unwrap() < 28 * 60, "{p}: {name} at {} by {press}", h[0]);
        }
    }
    assert!(seen > 100);
}

/// A team of one to four is an ordinary variant: it plays and survives the round trip.
#[test]
fn smaller_teams_are_played_too() {
    let (_, src) = records().into_iter().find(|r| Path::new(&r.0).ends_with("flins/best.txt")).unwrap();
    let mut m = Model::parse(&src).unwrap();
    assert!(m.fits());
    let c = Measure::new(14400, 6).check(4);
    for n in [3, 2, 1] {
        let gone = m.characters.pop().unwrap().key;
        assert!(!m.fits(), "{gone} is still in the rotation");
        let own = |e: &str| e.trim().split(' ').next() != Some(gone.as_str());
        m.rounds = m.rounds.iter().map(|c| c.split(';').filter(|e| own(e)).map(str::trim).collect::<Vec<_>>().join("; ").replace("burst?", "burst").replace("burst", "burst?")).collect();
        if n == 1 {
            let k = &m.characters[0].key;
            m.rounds = vec![format!("{k} skill, attack:5, skill, attack:5, burst?, attack:5"); 6];
        }
        assert!(m.fits());
        let text = m.text().unwrap();
        // two turns with nobody left in between are read as one: go on with what was read
        let again = Model::parse(&text).unwrap();
        assert_eq!((&again.characters, again.rounds.len()), (&m.characters, 6), "{n}");
        assert_eq!(Model::parse(&again.text().unwrap()).unwrap(), again, "{n}");
        m = again;
        let s = c.stats(&c.fight(&text).unwrap());
        // one character cannot charge six bursts with this rotation; ananke's own tests cover its round count
        assert!(s.mean > 1000.0 && (s.whole > 0 || n == 1), "{n}: {s:?}");
    }
    m.characters.clear();
    assert!(m.text().unwrap_err().contains("от одного до четырёх"));
}

/// Characters of any two elements ananke has can fight together: it knows every reaction between them.
#[test]
fn any_two_elements_fight_together() {
    let mut own: std::collections::BTreeMap<&str, heimersin_app::model::Character> = Default::default();
    for h in records().iter().flat_map(|r| Model::parse(&r.1).unwrap().characters) {
        // everyone's burst and skill apply their own element
        if let Some(e) = [("nicole", "pyro"), ("odette", "cryo"), ("yaemiko", "electro"), ("columbina", "hydro"), ("sucrose", "anemo")].iter().find(|x| x.0 == h.key) {
            own.insert(e.1, h);
        }
    }
    assert_eq!(own.len(), 5);
    let all: Vec<_> = own.into_values().collect();
    for (i, x) in all.iter().enumerate() {
        for y in &all[i + 1..] {
            let one = |k: &str| format!("{k} skill, burst?, attack:5");
            let m = Model { rounds: vec![format!("{}; {}", one(&x.key), one(&y.key)); 6], characters: vec![x.clone(), y.clone()], dry: false, hp: false, game: None, rotations: vec![] };
            let c = Measure::new(14400, 6);
            c.play(&mut c.fight(&m.text().unwrap()).unwrap()).unwrap_or_else(|e| panic!("{} and {}: {e}", x.key, y.key));
        }
    }
}

struct Server {
    p: Child,
    port: u16,
    root: PathBuf,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.p.kill();
        let _ = self.p.wait();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl Server {
    /// The real program in its own temporary folder, with a copy of a project record.
    fn new() -> Server {
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let root = std::env::temp_dir().join(format!("heimersin-test-{}-{port}", std::process::id()));
        std::fs::create_dir_all(root.join("rotations/user")).unwrap();
        std::fs::copy(project().join("rotations/user/best.txt"), root.join("rotations/user/best.txt")).unwrap();
        let p = Command::new(env!("CARGO_BIN_EXE_heimersin")).args(["-quiet", "-port", &port.to_string()]).env("HEIMERSIN_ROOT", &root).stdout(Stdio::null()).spawn().unwrap();
        let s = Server { p, port, root };
        for _ in 0..200 {
            if TcpStream::connect(("127.0.0.1", port)).is_ok() {
                return s;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        panic!("the server did not start");
    }

    fn raw(&self, text: &str) -> (u16, String) {
        let mut s = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        s.write_all(text.as_bytes()).unwrap();
        let mut t = String::new();
        s.read_to_string(&mut t).unwrap();
        let (h, b) = t.split_once("\r\n\r\n").unwrap();
        (h.split(' ').nth(1).unwrap().parse().unwrap(), b.to_string())
    }

    fn get(&self, path: &str) -> (u16, String) {
        self.raw(&format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n", self.port))
    }

    fn post(&self, path: &str, v: &Value) -> Result<Value, String> {
        let b = v.to_string();
        let (c, t) = self.raw(&format!("POST {path} HTTP/1.1\r\nHost: localhost:{}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{b}", self.port, b.len()));
        let v: Value = serde_json::from_str(&t).unwrap();
        if c == 200 { Ok(v) } else { Err(v["error"].as_str().unwrap().into()) }
    }
}

#[test]
fn the_server_serves_only_its_page() {
    let s = Server::new();
    assert_eq!(s.get("/").0, 200);
    assert!(s.get("/search.js").1.len() > 1000);
    for f in ["pick", "lists", "gear", "team", "rotation", "desk", "builds", "share", "improve", "card", "rank", "trials", "ids", "enka", "icons", "stats"] {
        assert!(s.get(&format!("/{f}.js")).1.len() > 1000, "{f}");
    }
    assert_eq!(s.get("/../Cargo.toml").0, 404);
    // a foreign host and a foreign page
    assert_eq!(s.raw("GET / HTTP/1.1\r\nHost: evil.example\r\n\r\n").0, 403);
    let bad = |h: &str| s.raw(&format!("POST /api/remove HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n{h}\r\nContent-Length: 2\r\n\r\n{{}}", s.port)).0;
    assert_eq!(bad("Content-Type: text/plain"), 403);
    assert_eq!(bad("Content-Type: application/json\r\nOrigin: http://evil.example"), 403);

    let v: Value = serde_json::from_str(&s.get("/api/variants").1).unwrap();
    assert_eq!(v["bad"], json!([]));
    let e = &v["items"][0];
    assert_eq!(e["id"], "record:user/best");
    let model = e["model"].clone();

    // the rating matches the number in the record file; a record by an earlier version of the engine agrees within its error
    let r = s.post("/api/eval", &json!({"items": [model], "lag": [0, 10], "rolls": 300, "detail": true})).unwrap();
    let mean = r[0]["mean"].as_f64().unwrap();
    let error = r[0]["se"].as_f64().unwrap().hypot(e["rating"]["se"].as_f64().unwrap());
    assert!((mean - e["rating"]["mean"].as_f64().unwrap()).abs() < 5.0 * error, "{mean}");
    let d = &r[0]["detail"];
    let sum: f64 = d["characters"].as_object().unwrap().values().map(|x| x.as_f64().unwrap()).sum();
    assert!((sum - 1.0).abs() < 1e-9);
    assert_eq!(d["closed"].as_array().unwrap().len(), 5);
    // the ribbon: hit damage adds up to the fight without randomness, bonus spans are in order, shares are from 0 to 1
    let ribbon = &d["ribbon"];
    let sum: f64 = ribbon["hits"].as_array().unwrap().iter().map(|h| h[3].as_f64().unwrap()).sum();
    let calm = sum * 60.0 / d["end"].as_f64().unwrap();
    assert!((calm / d["calm"].as_f64().unwrap() - 1.0).abs() < 1e-3, "{calm} {}", d["calm"]);
    let buffs = ribbon["buffs"].as_array().unwrap();
    assert!(buffs.iter().any(|b| b["id"] == "danica-burst-buff" && !b["spans"].as_array().unwrap().is_empty()));
    for b in buffs {
        let t: Vec<i64> = b["spans"].as_array().unwrap().iter().flat_map(|s| [s[0].as_i64().unwrap(), s[1].as_i64().unwrap()]).collect();
        assert!(!t.is_empty() && t.is_sorted(), "{b}");
        assert!(b["by"].as_array().unwrap().iter().all(|x| (0.0..=1.0 + 1e-9).contains(&x.as_f64().unwrap())), "{b}");
    }

    // a hit is under every bonus that made it bigger, at its landing or when its stats were taken; bonuses are asked for every 6 frames
    let acts = |b: &Value, f: i64| b["spans"].as_array().unwrap().iter().any(|s| (s[0].as_i64().unwrap() - 6..=s[1].as_i64().unwrap() + 6).contains(&f));
    for (h, w) in ribbon["hits"].as_array().unwrap().iter().zip(ribbon["why"].as_array().unwrap()) {
        for g in w[4].as_array().unwrap() {
            let b = &buffs[ribbon["gives"][g.as_u64().unwrap() as usize][0].as_u64().unwrap() as usize];
            assert!([&h[0], &w[5]].iter().any(|f| acts(b, f.as_i64().unwrap())), "{h} {b}");
        }
    }
    // a bonus is given by someone of the team, or by the whole team; the steps of its growth are shares of its most
    let team: Vec<&Value> = ribbon["chars"].as_array().unwrap().iter().collect();
    assert!(buffs.iter().all(|b| b["from"].is_null() || team.contains(&&b["from"])));
    assert!(buffs.iter().any(|b| !b["from"].is_null()) && buffs.iter().any(|b| b["from"].is_null()));
    let steps: Vec<f64> = buffs.iter().flat_map(|b| b["grows"].as_array().unwrap()).map(|s| s[1].as_f64().unwrap()).collect();
    assert!(!steps.is_empty() && steps.iter().all(|x| *x > 0.0 && *x <= 1.0));
    // the enemy: electro and cryo come and go, and they react
    // the page looks for damage by its kind
    let kinds: std::collections::BTreeSet<&str> = ribbon["why"].as_array().unwrap().iter().map(|w| w[6].as_str().unwrap()).collect();
    assert!(kinds.contains("stellarconduct") && !kinds.contains("other"), "{kinds:?}");
    let on: Vec<&str> = ribbon["enemy"]["elements"].as_array().unwrap().iter().map(|e| e["id"].as_str().unwrap()).collect();
    assert!(on.contains(&"electro") && on.contains(&"cryo"), "{on:?}");
    assert!(ribbon["enemy"]["reactions"].as_array().unwrap().iter().any(|r| r[1] == "stellarconduct"));

    // every press of the text says which action of it is meant, in the order of the text within a round
    let places: Vec<u64> = d["line"].as_array().unwrap().iter().filter(|e| e["action"].is_string() && e["auto"] == false).map(|e| e["place"].as_u64().unwrap()).collect();
    assert!(places.is_sorted_by(|a, b| a < b), "{places:?}");

    // the time lost before a press has a reason and fits between the presses
    let mut before = 0;
    for e in d["line"].as_array().unwrap().iter().filter(|e| e["auto"] != true) {
        let (at, lost) = (e["at"].as_i64().or(e["f"].as_i64()).unwrap(), e["lost"].as_object().unwrap());
        assert!(lost.values().map(|n| n.as_i64().unwrap()).sum::<i64>() <= at - before, "{e}");
        assert!(!lost.contains_key("unknown"), "{e}");
        before = at;
    }

    // why each hit is so big: its press is one of the line, and what is left of the CRIT DMG without the bonuses is what the gear gives, always the same
    let list = |k: &str| ribbon[k].as_array().unwrap();
    assert_eq!(list("why").len(), list("hits").len());
    let presses: Vec<&Value> = d["line"].as_array().unwrap().iter().map(|e| &e["id"]).collect();
    let mut bare = std::collections::BTreeMap::new();
    for (h, w) in list("hits").iter().zip(list("why")) {
        assert!(w[0] == 0 || presses.contains(&&w[0]), "{w}");
        let Some(cd) = list("stats")[w[3].as_u64().unwrap() as usize]["cd"].as_f64() else { continue };
        let given: f64 = w[4].as_array().unwrap().iter().filter_map(|g| list("gives")[g.as_u64().unwrap() as usize][1]["cd"].as_f64()).sum();
        let own = *bare.entry(h[1].as_u64().unwrap()).or_insert(cd - given);
        assert!((cd - given - own).abs() < 1e-3, "{h} {w}");
    }
    assert!(bare.len() > 1);

    // an infinite loop or a mistake does not bring the server down
    let mut wrong = model.clone();
    wrong["rounds"][2] = json!("danica fly");
    let r = s.post("/api/eval", &json!({"items": [wrong], "lag": [0, 10], "rolls": 5, "detail": false}));
    assert!(r.is_err() || r.unwrap()[0]["error"].is_string());

    // a round with a gcsl condition is calculated as it is
    let mut own = model.clone();
    own["rounds"][5] = json!(format!("{}; if 1 > 0 {{ anastasya attack; }}", model["rounds"][5].as_str().unwrap()));
    let r = s.post("/api/eval", &json!({"items": [own], "lag": [0, 10], "rolls": 5, "detail": false})).unwrap();
    assert!(r[0]["mean"].as_f64().unwrap() > 100_000.0, "{r}");

    // unfinished variants are saved as they are: a stranger in a round, an empty round, an extra roll, a condition, no team
    let keep = |f: &dyn Fn(&mut Value)| {
        let mut m = model.clone();
        f(&mut m);
        let id = s.post("/api/save", &json!({"name": "черновик", "model": m})).unwrap()["id"].as_str().unwrap().to_string();
        let got: Value = serde_json::from_str(&s.get(&format!("/api/variant?id={id}")).1).unwrap();
        assert_eq!((&got["model"], &got["name"]), (&m, &json!("черновик")));
        std::fs::remove_file(s.root.join("saved").join(format!("{}.txt", &id[5..]))).unwrap();
    };
    keep(&|m| drop(m["characters"].as_array_mut().unwrap().remove(1)));
    keep(&|m| m["rounds"][3] = json!(""));
    keep(&|m| m["characters"][0]["free"][0] = json!(9));
    keep(&|m| m["rounds"][0] = json!("while 1 { danica attack; }"));
    keep(&|m| m["characters"] = json!([]));
    // and so are several rotations, one of them still empty
    keep(&|m| m["rotations"] = json!([{"name": "Ceremony", "rounds": m["rounds"]}, {"name": "Without it"}, {"name": "New", "rounds": []}]));
    // or one with changes that are not saved
    keep(&|m| m["rotations"] = json!([{"id": "n1", "name": "Ceremony", "saved": [m["rounds"][0]]}]));
    // a mixed team: one character linked to the inventory, with something picked for one character
    keep(&|m| {
        m["characters"][0]["linked"] = json!(true);
        m["characters"][1]["linked"] = json!(false);
        m["characters"][0]["picked"] = json!({"artifacts": ["GladiatorsFinale,flower,20,hp"]});
    });

    // the user's variant: save, overwrite, remove; the record is untouched
    let id = s.post("/api/save", &json!({"name": "проба\n# имя: хитрость", "model": model})).unwrap()["id"].as_str().unwrap().to_string();
    let again = s.post("/api/save", &json!({"id": id, "name": "новое имя", "model": model, "rating": {"mean": 1.5, "se": 0.5, "lag": [0, 10]}})).unwrap();
    assert_eq!(again["id"], id.as_str());
    let (_, t) = s.get(&format!("/api/variant?id={id}"));
    let got: Value = serde_json::from_str(&t).unwrap();
    assert_eq!((&got["name"], &got["rating"]["mean"], &got["model"]), (&json!("новое имя"), &json!(1.5), &model));
    assert!(s.post("/api/save", &json!({"id": "record:user/best", "name": "x", "model": model})).is_err());
    assert!(s.post("/api/remove", &json!({"id": "record:user/best"})).is_err());
    assert!(s.post("/api/remove", &json!({"id": "mine:../rotations/user/best"})).is_err());
    s.post("/api/remove", &json!({"id": id})).unwrap();
    assert_eq!(s.get(&format!("/api/variant?id={id}")).0, 400);
    assert_eq!(std::fs::read_dir(s.root.join("saved/trash")).unwrap().count(), 1);
}

/// The base: the team list, a whole team, and a copied calculation, which is an ordinary variant with the same number.
#[test]
fn the_base_is_served_and_can_be_taken() {
    let s = Server::new();
    std::fs::create_dir_all(s.root.join("base")).unwrap();
    std::fs::copy(project().join("base/base.json"), s.root.join("base/base.json")).unwrap();
    let get = |p: &str| serde_json::from_str::<Value>(&s.get(p).1).unwrap();
    assert!(s.get("/").1.contains("/base.js") && s.get("/old").1.contains("/base.js"));
    let all = get("/api/teams");
    assert_eq!(all.as_array().unwrap().len(), 29);
    // the Traveler in a team has no twin named
    assert!(all.as_array().unwrap().iter().any(|x| x["characters"].as_array().unwrap().contains(&json!("travelercryo"))));
    let best = |x: &Value| x["best"].as_array().unwrap().iter().find(|b| b["energy"] == "usual").unwrap()["mean"].as_f64().unwrap();
    let id = all[0]["id"].as_str().unwrap();
    let q = get(&format!("/api/team?id={id}"));
    let calcs = q["calcs"].as_array().unwrap();
    let c = calcs.iter().find(|c| c["energy"] == "usual" && c["mean"].as_f64().unwrap() == best(&all[0])).unwrap();
    let r = q["rotations"].as_array().unwrap().iter().find(|r| r["id"] == c["rotation"]).unwrap();
    let model = json!({"characters": c["characters"], "rounds": r["rounds"], "dry": false});
    let mine = s.post("/api/save", &json!({"id": null, "name": "from the base", "model": model, "rating": {"mean": c["mean"], "se": c["se"], "lag": [0, 10]}})).unwrap();
    assert_eq!(get(&format!("/api/variant?id={}", mine["id"].as_str().unwrap()))["model"], model);
    let v = s.post("/api/eval", &json!({"items": [model], "lag": [0, 10], "rolls": 300, "detail": false})).unwrap();
    // the same number as the base would write today; the stored one may be by an earlier version of the engine
    let (rotation, calc): (base::data::Rotation, base::data::Calc) = (serde_json::from_value(r.clone()).unwrap(), serde_json::from_value(c.clone()).unwrap());
    assert_eq!(v[0]["mean"], json!(base::count::play(&rotation, &calc.model(&rotation), "").unwrap().mean));
    assert_eq!(s.get("/api/team?id=nobody").0, 400);
    // the reference knows every character in the game, not only those ananke supports
    let meta = get("/api/meta");
    assert!(meta["everyone"].as_array().unwrap().len() > 100);
    assert!(meta["everyone"].as_array().unwrap().iter().any(|x| x["key"] == "yaemiko" && x["cons"] == 1));
    // every character has an English name, the interface's first language
    assert!(meta["everyone"].as_array().unwrap().iter().all(|x| x["en"].as_str().is_some_and(|n| !n.is_empty() && n.is_ascii())));
    assert!(meta["everyone"].as_array().unwrap().iter().any(|x| x["en"] == "Traveler (Cryo)"));
}

/// Pictures are served from `ui/img`, and no address can leave that folder.
#[test]
fn pictures_are_served_only_from_their_folder() {
    let s = Server::new();
    let dir = s.root.join("crates/app/ui/img/characters");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("odette.webp"), "picture").unwrap();
    std::fs::write(s.root.join("crates/app/ui/secret.webp"), "foreign").unwrap();
    let meta: Value = serde_json::from_str(&s.get("/api/meta").1).unwrap();
    assert_eq!(meta["img"], json!({"characters": ["odette"], "cards": [], "weapons": [], "sets": [], "talents": []}));
    assert_eq!(s.get("/img/characters/odette.webp"), (200, "picture".into()));
    for p in ["/img/characters/nobody.webp", "/img/../secret.webp", "/img/characters/../../secret.webp", "/img/characters/%2e%2e.webp", "/img/characters"] {
        assert_eq!(s.get(p).0, 404, "{p}");
    }
}

/// A calculation from the page: a correct one enters the base once; a tampered one or another version's does not.
#[test]
fn a_calc_from_the_page_is_checked() {
    let s = Server::new();
    std::fs::create_dir_all(s.root.join("base")).unwrap();
    std::fs::copy(project().join("base/base.json"), s.root.join("base/base.json")).unwrap();
    let b = base::data::Base::read(&project().join("base/base.json")).unwrap();
    let r = b.rotations.iter().find(|r| r.team == "durin-nicole-prune-varka").unwrap();
    let known: Vec<_> = b.calcs.iter().filter(|c| c.rotation == r.id).collect();
    let job = base::plan::next(&known, base::rules::Energy::Usual, &Default::default(), 1).remove(0);
    let good = json!(base::count::count(r, &r.with(&job.characters, job.energy), "вы").unwrap());
    let file = s.root.join("base/added.json");
    let with = |k: &str, v: Value| {
        let mut x = good.clone();
        x[k] = v;
        s.post("/api/calc", &x)
    };
    assert!(with("mean", json!(999_999.0)).is_err());
    assert!(with("rotation", json!("0000000000000000")).is_err());
    assert!(with("version", json!(ananke::VERSION - 1)).is_err());
    assert!(with("rolls", json!(10)).is_err());
    let mut x = good.clone();
    x["characters"][0]["free"][6] = json!(12);
    assert!(s.post("/api/calc", &x).is_err(), "the build does not match the id");
    assert!(!file.exists());
    assert_eq!(s.post("/api/calc", &good).unwrap()["new"], true);
    assert_eq!(s.post("/api/calc", &good).unwrap()["new"], false);
    assert_eq!(base::data::Base::read(&file).unwrap().calcs.len(), 1);
    let all = s.get("/api/team?id=durin-nicole-prune-varka").1;
    assert!(all.contains(good["id"].as_str().unwrap()), "and is on the page at once");
}
