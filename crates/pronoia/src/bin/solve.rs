//! Ротация с нуля: по отряду и сборке, без готового примера (docs/search/solve.md).
//!
//! `solve отряд.txt [-carry герой] [-s секунд] [-seed n] [-o out] [-from ротация.txt] [-lag от,до] [-walk] [-loud]`. Из файла
//! берётся только сборка — всё до `active`. Лучшая ротация сразу пишется в `out.txt`: остановленный на полпути поиск не
//! пропадает даром. Последние шаги — защита от редких срывов, чистка и проверка — идут после `-s`, ещё до 12 % времени.
//! `-from` — начать с готовой, а не строить (можно несколько).
//! `-lag` — другая задержка перед действиями.
//! `-walk` — разрешить шаг после атаки и тем, у кого он в gcsim не измерен.
//! `-loud` — о каждом задании, а не только об удачах.

use std::time::Instant;

use pronoia::search::solve::solve;
use pronoia::search::worker::Task;

fn main() {
    ananke::init_threads();
    let (mut files, mut out, mut secs, mut seed, mut loud) = (vec![], None::<String>, 60.0f64, 1u64, false);
    let mut t = Task::new("");
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut val = || args.next().unwrap_or_else(|| panic!("{a} needs a value"));
        match a.as_str() {
            "-o" => out = Some(val()),
            "-s" => secs = val().parse().expect("-s"),
            "-carry" => t.carry = Some(val()),
            "-seed" => seed = val().parse().expect("-seed"),
            "-from" => t.ready.push(std::fs::read_to_string(val()).expect("read a start")),
            "-lag" => t.lag = val().split_once(',').and_then(|(x, y)| Some((x.trim().parse().ok()?, y.trim().parse().ok()?))).expect("-lag от,до"),
            "-walk" => t.walk = true,
            "-loud" => loud = true,
            _ => files.push(a),
        }
    }
    t.src = std::fs::read_to_string(&files[0]).expect("read config");
    let begun = Instant::now();
    let keep = |f: &str| {
        if let Some(o) = &out {
            let (now, next) = (format!("{o}.txt"), format!("{o}.part"));
            let _ = std::fs::write(&next, f).and_then(|()| std::fs::rename(&next, &now));
        }
    };
    match solve(&t, secs, seed, rayon::current_num_threads(), loud, &|l| println!("{l}"), &keep) {
        Ok(a) => {
            keep(&a.file);
            let (m, e) = a.sure.unwrap_or((0.0, 0.0));
            println!("[{:5.1} с] итог, ошибка {e:.0}, другие 300 раскладов {m:.0}", begun.elapsed().as_secs_f64());
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
