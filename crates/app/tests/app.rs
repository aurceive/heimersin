//! Приложение целиком: конфиг не меняется от перевода туда и обратно, а настоящий сервер отвечает как надо.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use pronoia::search::measure::Measure;
use heimersin_app::eval;
use heimersin_app::meta;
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

/// Рекорд, разобранный и собранный заново, — тот же бой в каждом раскладе.
#[test]
fn records_survive_the_round_trip() {
    let all = records();
    assert_eq!(all.len(), 13);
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

/// Программа с циклом превращается в шесть кругов, а ошибки объясняются.
#[test]
fn loops_become_circles_and_mistakes_are_told() {
    let (_, src) = records().into_iter().find(|r| r.0.contains("user") && r.0.ends_with("best.txt")).unwrap();
    let m = Model::parse(&src).unwrap();
    let head = m.head().unwrap();
    let looped = format!("{head}active yae;\nfor let i = 0; i < 6; i = i + 1 {{\n  yae skill:3; odette skill:2; danica skill, burst; tsaritsa skill[hold=1], attack:3, burst, attack:5;\n}}\n");
    let x = Model::parse(&looped).unwrap();
    assert_eq!(x.circles.len(), 6);
    assert!(x.circles[0].starts_with("yaemiko skill, skill, skill; odette skill, skill; danica skill, burst; anastasya"), "{}", x.circles[0]);
    let wrong = |f: &dyn Fn(&mut Model)| {
        let mut y = m.clone();
        f(&mut y);
        y.text().unwrap_err()
    };
    assert!(wrong(&|y| y.heroes[0].free[0] += 1).contains("21"));
    assert!(wrong(&|y| drop(y.circles.pop())).contains("6"));
    assert!(wrong(&|y| y.heroes[1].key = y.heroes[0].key.clone()).contains("дважды"));
    assert!(wrong(&|y| y.heroes[1].weapon = "x\" refine=1;\nwhile 1 {}".into()).contains("недопустимое"));
    assert!(Model::parse("yae char lvl=90/90 cons=0 talent=1,1,1;").is_err());
}

/// У каждой прибавки в рекордах назван источник, по-русски.
#[test]
fn every_bonus_has_a_source() {
    let task = |m: Model| eval::Task { items: vec![m], lag: (0, 10), rolls: 2, detail: true };
    for (p, src) in records() {
        let m = Model::parse(&src).unwrap();
        let d = eval::score(&m, &task(m.clone())).unwrap().detail.unwrap();
        for b in d["ribbon"]["buffs"].as_array().unwrap() {
            assert!(b["name"].as_str().is_some_and(|n| n.chars().any(|c| c >= 'А') || n.starts_with("Epochal")), "{p}: {b}");
        }
    }
}

/// Отряд любого размера от одного до четырёх — обычный вариант: он играется и переводится туда и обратно.
#[test]
fn smaller_squads_are_played_too() {
    let (_, src) = records().into_iter().find(|r| r.0.contains("flins") && r.0.ends_with("best.txt")).unwrap();
    let mut m = Model::parse(&src).unwrap();
    assert!(m.fits());
    let c = Measure::new(14400, 6).check(4);
    for n in [3, 2, 1] {
        let gone = m.heroes.pop().unwrap().key;
        assert!(!m.fits(), "в ротации остался {gone}");
        let own = |e: &str| e.trim().split(' ').next() != Some(gone.as_str());
        m.circles = m.circles.iter().map(|c| c.split(';').filter(|e| own(e)).map(str::trim).collect::<Vec<_>>().join("; ").replace("burst?", "burst").replace("burst", "burst?")).collect();
        if n == 1 {
            let k = &m.heroes[0].key;
            m.circles = vec![format!("{k} skill, attack:5, skill, attack:5, burst?, attack:5"); 6];
        }
        assert!(m.fits());
        let text = m.text().unwrap();
        // два выхода, между которыми никого не осталось, читаются как один: дальше — то, что прочитано
        let again = Model::parse(&text).unwrap();
        assert_eq!((&again.heroes, again.circles.len()), (&m.heroes, 6), "{n}");
        assert_eq!(Model::parse(&again.text().unwrap()).unwrap(), again, "{n}");
        m = again;
        let s = c.stats(&c.fight(&text).unwrap());
        // одному на шесть взрывов энергии такой ротацией не набрать; счёт его кругов проверяет ананке
        assert!(s.mean > 1000.0 && (s.whole > 0 || n == 1), "{n}: {s:?}");
    }
    m.heroes.clear();
    assert!(m.text().unwrap_err().contains("от одного до четырёх"));
}

/// Страница предупреждает ровно о тех парах стихий, на которых бой обрывается. Научится ананке реакции — тест напомнит
/// убрать её из списка.
#[test]
fn the_page_knows_which_elements_clash() {
    let mut own: std::collections::BTreeMap<&str, heimersin_app::model::Hero> = Default::default();
    for h in records().iter().flat_map(|r| Model::parse(&r.1).unwrap().heroes) {
        // взрыв и навык каждого вешают свою стихию
        if let Some(e) = [("nicole", "pyro"), ("odette", "cryo"), ("yaemiko", "electro"), ("columbina", "hydro"), ("sucrose", "anemo")].iter().find(|x| x.0 == h.key) {
            own.insert(e.1, h);
        }
    }
    assert_eq!(own.len(), 5);
    let all: Vec<_> = own.iter().collect();
    for (i, (a, x)) in all.iter().enumerate() {
        for (b, y) in &all[i + 1..] {
            let (x, y) = ((*x).clone(), (*y).clone());
            let one = |k: &str| format!("{k} skill, burst?, attack:5");
            let m = Model { circles: vec![format!("{}; {}", one(&x.key), one(&y.key)); 6], heroes: vec![x, y], dry: false };
            let c = Measure::new(14400, 6);
            let played = std::panic::catch_unwind(|| c.play(&mut c.fight(&m.text().unwrap()).unwrap()).is_ok()).unwrap_or(false);
            let known = meta::CLASHES.iter().any(|c| [(c.0, c.1), (c.1, c.0)].contains(&(**a, **b)));
            assert_eq!(played, !known, "{a} и {b}");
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
    /// Настоящая программа со своей папкой: рекорды проекта — копией, своё — во временной.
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
        panic!("сервер не поднялся");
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
    assert!(s.get("/app.js").1.len() > 1000);
    assert_eq!(s.get("/../Cargo.toml").0, 404);
    // чужой адрес и чужая страница
    assert_eq!(s.raw("GET / HTTP/1.1\r\nHost: evil.example\r\n\r\n").0, 403);
    let bad = |h: &str| s.raw(&format!("POST /api/remove HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n{h}\r\nContent-Length: 2\r\n\r\n{{}}", s.port)).0;
    assert_eq!(bad("Content-Type: text/plain"), 403);
    assert_eq!(bad("Content-Type: application/json\r\nOrigin: http://evil.example"), 403);

    let v: Value = serde_json::from_str(&s.get("/api/variants").1).unwrap();
    assert_eq!(v["bad"], json!([]));
    let e = &v["items"][0];
    assert_eq!(e["id"], "record:user/best");
    let model = e["model"].clone();

    // оценка совпадает с числом в файле рекорда: те же проверочные расклады
    let r = s.post("/api/eval", &json!({"items": [model], "lag": [0, 10], "rolls": 300, "detail": true})).unwrap();
    let mean = r[0]["mean"].as_f64().unwrap();
    assert!((mean - e["rating"]["mean"].as_f64().unwrap()).abs() < 1.0, "{mean}");
    let d = &r[0]["detail"];
    let sum: f64 = d["heroes"].as_object().unwrap().values().map(|x| x.as_f64().unwrap()).sum();
    assert!((sum - 1.0).abs() < 1e-9);
    assert_eq!(d["closed"].as_array().unwrap().len(), 5);
    // лента: урон ударов — это урон боя без случайности, сроки прибавок идут по порядку, доли — от нуля до единицы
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

    // бесконечный цикл и ошибка не роняют сервер
    let mut wrong = model.clone();
    wrong["circles"][2] = json!("danica fly");
    let r = s.post("/api/eval", &json!({"items": [wrong], "lag": [0, 10], "rolls": 5, "detail": false}));
    assert!(r.is_err() || r.unwrap()[0]["error"].is_string());

    // круг с условием gcsl считается как есть
    let mut own = model.clone();
    own["circles"][5] = json!(format!("{}; if 1 > 0 {{ anastasya attack; }}", model["circles"][5].as_str().unwrap()));
    let r = s.post("/api/eval", &json!({"items": [own], "lag": [0, 10], "rolls": 5, "detail": false})).unwrap();
    assert!(r[0]["mean"].as_f64().unwrap() > 100_000.0, "{r}");

    // недоделанное сохраняется как есть: чужой герой в круге, пустой круг, лишний ролл, условие, никого в отряде
    let keep = |f: &dyn Fn(&mut Value)| {
        let mut m = model.clone();
        f(&mut m);
        let id = s.post("/api/save", &json!({"name": "черновик", "model": m})).unwrap()["id"].as_str().unwrap().to_string();
        let got: Value = serde_json::from_str(&s.get(&format!("/api/variant?id={id}")).1).unwrap();
        assert_eq!((&got["model"], &got["name"]), (&m, &json!("черновик")));
        std::fs::remove_file(s.root.join("saved").join(format!("{}.txt", &id[5..]))).unwrap();
    };
    keep(&|m| drop(m["heroes"].as_array_mut().unwrap().remove(1)));
    keep(&|m| m["circles"][3] = json!(""));
    keep(&|m| m["heroes"][0]["free"][0] = json!(9));
    keep(&|m| m["circles"][0] = json!("while 1 { danica attack; }"));
    keep(&|m| m["heroes"] = json!([]));

    // свой вариант: записать, переписать, убрать; рекорд не трогается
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
    assert!(s.post("/api/job/start", &json!({"model": model, "name": "x", "minutes": 0, "gear": false, "scratch": false, "lag": [0, 10]})).is_err());
}

/// База: список отрядов, отряд целиком, и её расчёт «взятый себе» — обычный вариант редактора с тем же числом.
#[test]
fn the_base_is_served_and_can_be_taken() {
    let s = Server::new();
    std::fs::create_dir_all(s.root.join("base")).unwrap();
    std::fs::copy(project().join("base/base.json"), s.root.join("base/base.json")).unwrap();
    let get = |p: &str| serde_json::from_str::<Value>(&s.get(p).1).unwrap();
    assert!(s.get("/").1.contains("/base.js") && s.get("/old").1.contains("/app.js"));
    let all = get("/api/squads");
    assert_eq!(all.as_array().unwrap().len(), 7);
    // путешественник в составе — без близнеца
    assert!(all.as_array().unwrap().iter().any(|x| x["heroes"].as_array().unwrap().contains(&json!("travelercryo"))));
    let best = |x: &Value| x["best"].as_array().unwrap().iter().find(|b| b["energy"] == "usual").unwrap()["mean"].as_f64().unwrap();
    let id = all[0]["id"].as_str().unwrap();
    let q = get(&format!("/api/squad?id={id}"));
    let calcs = q["calcs"].as_array().unwrap();
    let c = calcs.iter().find(|c| c["energy"] == "usual" && c["mean"].as_f64().unwrap() == best(&all[0])).unwrap();
    let r = q["rotations"].as_array().unwrap().iter().find(|r| r["id"] == c["rotation"]).unwrap();
    let model = json!({"heroes": c["heroes"], "circles": r["circles"], "dry": false});
    let mine = s.post("/api/save", &json!({"id": null, "name": "из базы", "model": model, "rating": {"mean": c["mean"], "se": c["se"], "lag": [0, 10]}})).unwrap();
    assert_eq!(get(&format!("/api/variant?id={}", mine["id"].as_str().unwrap()))["model"], model);
    let v = s.post("/api/eval", &json!({"items": [model], "lag": [0, 10], "rolls": 300, "detail": false})).unwrap();
    assert_eq!(v[0]["mean"], c["mean"]);
    assert_eq!(s.get("/api/squad?id=nobody").0, 400);
    // справочник знает всех героев игры, а не только тех, что умеет ананке
    let meta = get("/api/meta");
    assert!(meta["everyone"].as_array().unwrap().len() > 100);
    assert!(meta["everyone"].as_array().unwrap().iter().any(|x| x["key"] == "yaemiko" && x["cons"] == 1));
}

/// Картинки раздаются из `ui/img`, а выйти из этой папки адресом нельзя.
#[test]
fn pictures_are_served_only_from_their_folder() {
    let s = Server::new();
    let dir = s.root.join("crates/app/ui/img/heroes");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("odette.webp"), "картинка").unwrap();
    std::fs::write(s.root.join("crates/app/ui/secret.webp"), "чужое").unwrap();
    let meta: Value = serde_json::from_str(&s.get("/api/meta").1).unwrap();
    assert_eq!(meta["img"], json!({"heroes": ["odette"], "weapons": []}));
    assert_eq!(s.get("/img/heroes/odette.webp"), (200, "картинка".into()));
    for p in ["/img/heroes/nobody.webp", "/img/../secret.webp", "/img/heroes/../../secret.webp", "/img/heroes/%2e%2e.webp", "/img/heroes"] {
        assert_eq!(s.get(p).0, 404, "{p}");
    }
}

/// Расчёт со страницы: верный попадает в базу один раз, подправленный и чужой версии — нет.
#[test]
fn a_calc_from_the_page_is_checked() {
    let s = Server::new();
    std::fs::create_dir_all(s.root.join("base")).unwrap();
    std::fs::copy(project().join("base/base.json"), s.root.join("base/base.json")).unwrap();
    let b = base::data::Base::read(&project().join("base/base.json")).unwrap();
    let r = b.rotations.iter().find(|r| r.squad == "durin-nicole-prune-varka").unwrap();
    let known: Vec<_> = b.calcs.iter().filter(|c| c.rotation == r.id).collect();
    let job = base::plan::next(&known, base::rules::Energy::Usual, &Default::default(), 1).remove(0);
    let good = json!(base::count::count(r, &r.with(&job.heroes, job.energy), "вы").unwrap());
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
    x["heroes"][0]["free"][6] = json!(12);
    assert!(s.post("/api/calc", &x).is_err(), "сборка не та, что в номере");
    assert!(!file.exists());
    assert_eq!(s.post("/api/calc", &good).unwrap()["new"], true);
    assert_eq!(s.post("/api/calc", &good).unwrap()["new"], false);
    assert_eq!(base::data::Base::read(&file).unwrap().calcs.len(), 1);
    let all = s.get("/api/squad?id=durin-nicole-prune-varka").1;
    assert!(all.contains(good["id"].as_str().unwrap()), "и сразу видна на странице");
}
