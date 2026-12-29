//! Расчёт: ротация со сборкой → DPS. Одинаковые ротация, сборка, условия и версия ананке дают одно и то же число до
//! бита, поэтому чужой расчёт можно проверить повтором.

use pronoia::search::measure::{CHECK_SEED, Measure, Stats};

use crate::data::{Calc, Rotation};
use crate::model::{Model, ROUNDS};
use crate::rules::{Energy, level};

pub const ENGINE: &str = "ananke";
/// Расклады каждого расчёта: одни для всех.
pub const ROLLS: u32 = 300;

/// Мера базы (docs/v1.md, "Measure"): ровно шесть кругов, случайные энергия и задержка, проверочные расклады.
pub fn measure() -> Measure {
    Measure::new(2400 * ROUNDS as i32 + 600, ROUNDS as u32).energy(480, 720, ROLLS, CHECK_SEED)
}

/// Записать готовую оценку расчётом.
pub fn calc(r: &Rotation, m: &Model, s: &Stats, by: &str) -> Calc {
    Calc {
        id: Calc::id(&r.id, m, ENGINE, ananke::VERSION),
        rotation: r.id.clone(),
        energy: Energy::of(m),
        level: level(m),
        characters: m.characters.clone(),
        engine: ENGINE.into(),
        version: ananke::VERSION,
        game: m.game.unwrap_or(ananke::game::CURRENT),
        rolls: s.each.len() as u32,
        mean: s.mean,
        se: s.se,
        min: s.min,
        whole: s.whole as u32,
        exact: format!("{:016x}", s.mean.to_bits()),
        by: by.into(),
    }
}

/// Сыграть и записать; `Err` — боя не вышло: ананке не знает героя, созвездия или реакции.
pub fn count(r: &Rotation, m: &Model, by: &str) -> Result<Calc, String> {
    if measure().crowded(&m.text()?)? {
        return Err("в одной строке ротации больше одного круга: каждый герой делает каст дважды".into());
    }
    play(r, m, by)
}

/// The same for a build of a known rotation. With other gear a line may hold more than one round: then the build does
/// not play this rotation, and that is an answer too.
pub fn play(r: &Rotation, m: &Model, by: &str) -> Result<Calc, String> {
    let k = measure();
    let text = m.text()?;
    if k.crowded(&text)? {
        return Ok(calc(r, m, &Stats { mean: 0.0, se: 0.0, min: 0.0, each: vec![0.0; ROLLS as usize], end: 0, whole: 0 }, by));
    }
    let s = k.stats(&k.fight(&text)?);
    // не ротация на шесть кругов, если их нет хотя бы в половине раскладов: это тоже ответ, «не играется»
    let s = if s.mean.is_finite() && 2 * s.whole >= s.each.len() { s } else { Stats { mean: 0.0, se: 0.0, min: 0.0, ..s } };
    Ok(calc(r, m, &s, by))
}

/// Повторить расчёт: то же ли число.
pub fn repeat(r: &Rotation, c: &Calc) -> Result<bool, String> {
    if (c.engine.as_str(), c.version) != (ENGINE, ananke::VERSION) {
        return Err(format!("посчитано {} версии {}, а здесь {ENGINE} версии {}", c.engine, c.version, ananke::VERSION));
    }
    Ok(play(r, &c.model(r), &c.by)?.exact == c.exact)
}
