//! Ростер отряда: `ranking ротация.txt [-weapons | -sets] [-who имя] [-rolls 32] [-check 300] [-hp] [-o папка]`.
//!
//! Каждая замена оружия или сета у одного героя, статы всего отряда после неё подбираются заново. Подбор — на `-rolls`
//! раскладах, числа в таблице — на `-check` других. По умолчанию и оружие, и сеты; `-o` — записать конфиги строк.
//!
//! `-hp`: the enemy of every row has as much HP as its team deals (docs/v1.md, "The HP of the enemy").
//!
//! `ranking ротация.txt -climb итог.txt` — подъём по снаряжению: лучшая замена принимается, и всё считается заново, пока
//! замены помогают.

use std::time::Instant;

use ananke::sim::enemy::Hp;
use pronoia::gear;
use pronoia::search::hp::stats;
use pronoia::search::measure::{CHECK_SEED, Measure, SEARCH_SEED};
use pronoia::search::ranking::{changes, gear_up, ranking};

fn main() {
    ananke::init_threads();
    let (mut only, mut who, mut rolls, mut check, mut out) = (None::<String>, None::<String>, 32u32, 300u32, None::<String>);
    let (mut climb, mut hp) = (None::<String>, Hp::Full);
    let mut files = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-weapons" | "-sets" => only = Some(a),
            "-who" => who = args.next(),
            "-rolls" => rolls = args.next().and_then(|x| x.parse().ok()).expect("-rolls"),
            "-check" => check = args.next().and_then(|x| x.parse().ok()).expect("-check"),
            "-o" => out = args.next(),
            "-hp" => hp = Hp::Pool(f64::INFINITY),
            "-climb" => climb = args.next(),
            _ => files.push(a),
        }
    }
    for p in files {
        let src = std::fs::read_to_string(&p).expect("read rotation");
        let names = gear::characters(&src);
        let m = Measure { hp, ..Measure::new(30000, 6).energy(480, 720, rolls, SEARCH_SEED) };
        let c = Measure { hp, ..Measure::new(30000, 6).energy(480, 720, check, CHECK_SEED) };
        if let Some(to) = &climb {
            let t = Instant::now();
            let text = gear_up(&src, &m, &mut |n, r| {
                let v = r.check.as_ref().map_or("не играется".into(), |s| format!("{:.0} ± {:.0}", s.mean, s.se));
                match &r.change {
                    Some(x) => println!("  {}: {} {}, {v}; из {n} замен, {:.0} с", names[x.who], x.what, x.key, t.elapsed().as_secs_f64()),
                    None => println!("  снаряжение как есть: {v}"),
                }
            })
            .expect("climb");
            std::fs::write(to, &text).expect("write -climb");
            let s = stats(&c, &text).expect("fight");
            println!("{p} → {to}: {:.0} ± {:.0}, {:.0} с", s.mean, s.se, t.elapsed().as_secs_f64());
            continue;
        }
        let mut list = changes(&src, only.as_deref() != Some("-sets"), only.as_deref() != Some("-weapons"));
        if let Some(w) = &who {
            list.retain(|x| names[x.who] == *w);
        }
        let t = Instant::now();
        let rows = ranking(&src, list, &m, &c).expect("ranking");
        let base = rows[0].check.as_ref().expect("the rotation itself does not play").clone();
        println!("{p}: замен {}, {:.1} с; как в конфиге {:.0} ± {:.0}", rows.len() - 1, t.elapsed().as_secs_f64(), base.mean, base.se);
        for (i, r) in rows.iter().enumerate() {
            let Some(x) = &r.change else { continue };
            let what = if x.refine > 0 { format!("{} R{}", x.key, x.refine) } else { x.key.to_string() };
            match &r.check {
                Some(s) => {
                    let (d, e) = s.versus(&base);
                    let whole = if s.whole < s.each.len() { format!(", все круги в {} из {}", s.whole, s.each.len()) } else { String::new() };
                    println!("  {:<12} {what:<34} {:>7.0}  {d:+6.2} ± {e:.2} %{whole}", names[x.who], s.mean);
                }
                None => println!("  {:<12} {what:<34} не играется", names[x.who]),
            }
            if let Some(dir) = &out {
                std::fs::create_dir_all(dir).expect("-o");
                std::fs::write(format!("{dir}/{i:02}-{}-{}.txt", names[x.who], x.key), &r.text).expect("write");
            }
        }
    }
}
