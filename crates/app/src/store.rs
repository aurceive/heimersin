//! Где лежат варианты. Рекорды — в `rotations`, только для чтения. Свои — в `saved`: обычные конфиги gcsim, в первых
//! строках имя и последняя оценка. Недоделанный вариант (пустой отряд, часть кругов, лишние роллы) конфигом не записать:
//! у него в файле ещё строка `# черновик:` со всем, что было на странице.

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::meta::hero_name;
use crate::model::{Model, SLOTS};

const DRAFT: &str = "# черновик:";

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rating {
    pub mean: f64,
    pub se: f64,
    pub lag: (i32, i32),
}

#[derive(Clone, Debug, Serialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub mine: bool,
    pub heroes: Vec<String>,
    pub dry: bool,
    pub rating: Option<Rating>,
    /// Когда изменён, секунды с 1970 года.
    pub time: u64,
    pub model: Model,
}

pub struct Store {
    pub root: PathBuf,
}

fn time(p: &Path) -> u64 {
    p.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
}

/// Число вида «253 317 ± 185» после `score -rot 6 — ` в первых строках рекорда.
fn header(text: &str) -> Option<Rating> {
    let l = text.lines().take_while(|l| l.starts_with('#')).find_map(|l| l.split_once("score -rot 6 — ").map(|x| x.1))?;
    let (a, b) = l.split_once('±')?;
    let num = |s: &str| s.chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse::<f64>().ok();
    Some(Rating { mean: num(a)?, se: num(b.trim_start().split(' ').next()?)?, lag: (0, 10) })
}

impl Store {
    fn mine(&self) -> PathBuf {
        self.root.join("saved")
    }

    /// Путь по номеру из списка; номер приходит со страницы, поэтому лишнее в нём не допускается.
    fn path(&self, id: &str) -> Result<PathBuf, String> {
        let bad = || format!("нет варианта «{id}»");
        let ok = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        let (kind, rest) = id.split_once(':').ok_or_else(bad)?;
        match (kind, rest.split_once('/')) {
            ("record", Some((q, f))) if ok(q) && ok(f) => Ok(self.root.join("rotations").join(q).join(format!("{f}.txt"))),
            ("mine", None) if ok(rest) => Ok(self.mine().join(format!("{rest}.txt"))),
            _ => Err(bad()),
        }
    }

    pub fn get(&self, id: &str) -> Result<Entry, String> {
        let p = self.path(id)?;
        let text = std::fs::read_to_string(&p).map_err(|_| format!("нет варианта «{id}»"))?;
        let mine = id.starts_with("mine:");
        let line = |k: &str| text.lines().take(4).find_map(|l| l.strip_prefix(k)).map(|s| s.trim().to_string());
        let model = match line(DRAFT).filter(|_| mine) {
            Some(s) => serde_json::from_str(&s).map_err(|e| format!("черновик не читается: {e}"))?,
            None => Model::parse(&text)?,
        };
        let names = |m: &Model| m.heroes.iter().map(|h| hero_name(&h.key)).collect::<Vec<_>>().join(", ");
        let name = if mine { line("# имя:").unwrap_or_else(|| names(&model)) } else if model.dry { "Рекорд без энергии".into() } else { "Рекорд".into() };
        let rating = if mine { line("# оценка:").and_then(|s| serde_json::from_str(&s).ok()) } else { header(&text) };
        Ok(Entry { id: id.into(), name, mine, heroes: model.heroes.iter().map(|h| h.key.clone()).collect(), dry: model.dry, rating, time: time(&p), model })
    }

    /// Все варианты; испорченный файл не прячет остальные, а попадает в `bad`.
    pub fn list(&self) -> (Vec<Entry>, Vec<String>) {
        let mut ids = vec![];
        let files = |d: PathBuf| std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).collect::<Vec<_>>();
        let stem = |p: &Path| p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
        for q in ["user", "varka", "flins", "sandrone", "mitya", "mizuki", "asya", "valeriy"] {
            for f in ["best", "no-energy"] {
                if self.root.join("rotations").join(q).join(format!("{f}.txt")).exists() {
                    ids.push(format!("record:{q}/{f}"));
                }
            }
        }
        let mut own: Vec<(u64, String)> = files(self.mine()).iter().filter(|p| p.extension().is_some_and(|x| x == "txt")).map(|p| (time(p), format!("mine:{}", stem(p)))).collect();
        own.sort_by(|a, b| b.cmp(a));
        ids.extend(own.into_iter().map(|x| x.1));
        let (mut good, mut bad) = (vec![], vec![]);
        for id in ids {
            match self.get(&id) {
                Ok(e) => good.push(e),
                Err(e) => bad.push(format!("{id}: {e}")),
            }
        }
        (good, bad)
    }

    /// Записать свой вариант; без `id` — новый. Рекорды не меняются.
    pub fn save(&self, id: Option<&str>, name: &str, model: &Model, rating: Option<Rating>) -> Result<String, String> {
        if model.heroes.len() > SLOTS {
            return Err("в отряде не больше четырёх героев".into());
        }
        // круги с условиями конфиг хранит развёрнутыми, поэтому и они — черновиком, как написаны
        let plain = model.text().ok().filter(|t| !model.circles.iter().any(|c| c.contains(['{', '}'])) && Model::parse(t).is_ok_and(|m| m == *model));
        let text = match plain {
            Some(t) => t,
            None => format!("{DRAFT} {}\n{}", serde_json::to_string(model).map_err(|e| e.to_string())?, model.head().unwrap_or_default()),
        };
        std::fs::create_dir_all(self.mine()).map_err(|e| e.to_string())?;
        let id = match id {
            Some(i) if i.starts_with("mine:") => i.to_string(),
            Some(_) => return Err("рекорд менять нельзя: сохраните как свой вариант".into()),
            None => {
                let now = std::time::SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
                (0..).map(|k| format!("mine:v{now}-{k}")).find(|i| self.path(i).is_ok_and(|p| !p.exists())).expect("a free name")
            }
        };
        let p = self.path(&id)?;
        let name: String = name.chars().filter(|c| !c.is_control()).take(120).collect();
        let mut out = format!("# имя: {}\n", name.trim());
        if let Some(r) = rating {
            out += &format!("# оценка: {}\n", serde_json::to_string(&r).map_err(|e| e.to_string())?);
        }
        // сначала рядом: обрыв записи не портит прежний файл
        let tmp = p.with_extension("tmp");
        std::fs::write(&tmp, out + &text).and_then(|()| std::fs::rename(&tmp, &p)).map_err(|e| format!("не записалось: {e}"))?;
        Ok(id)
    }

    /// Убрать свой вариант в `saved/trash`: оттуда его можно вернуть руками.
    pub fn remove(&self, id: &str) -> Result<(), String> {
        if !id.starts_with("mine:") {
            return Err("рекорд удалить нельзя".into());
        }
        let p = self.path(id)?;
        let bin = self.mine().join("trash");
        std::fs::create_dir_all(&bin).and_then(|()| std::fs::rename(&p, bin.join(p.file_name().expect("a name")))).map_err(|e| format!("не удалилось: {e}"))
    }
}
