//! Замер: сколько состояний слоя точного обхода всех ротаций не доминируются другими при
//! оптимистичном сравнении «по всем числам сразу». Сравнение — не строгое (удары в пути, ауры,
//! текущее действие забыты), это верхняя оценка силы доминирования в модели ресурсов.
//!
//! `pareto config.txt -f 60,90,120,150 [-core] [-m 10]`
//!
//! Координаты (больше — лучше): урон пути, энергия, минус откаты навыка и взрыва, остаток
//! каждого модификатора и статуса, значения `custom` и меток персонажей, остаток модификаторов
//! противника, выносливость. Категория — активный персонаж (и номер обычной атаки, с `-combo`).

use std::collections::BTreeMap;

use ananke::sim::choose::{Free, layer_at};
use ananke::sim::eval::Fight;
use ananke::sim::types::Action;

fn coords(x: &Fight, g: f64, combo: bool) -> (Vec<i64>, BTreeMap<String, f64>) {
    let s = &x.sim;
    let f = s.f;
    let mut cat = vec![s.player.active as i64];
    let mut v = BTreeMap::new();
    v.insert("damage".to_string(), g);
    v.insert("stam".to_string(), s.player.stam);
    let left = |e: i32, dur: i32| -> f64 { if dur < 0 { 1e6 } else { (e - f).max(0) as f64 } };
    for (i, c) in s.chars.iter().enumerate() {
        if combo {
            cat.push(c.normal_counter);
        }
        v.insert(format!("{i}.energy"), c.energy);
        v.insert(format!("{i}.skill"), -(c.cooldown(Action::Skill, f).max(0) as f64));
        v.insert(format!("{i}.burst"), -(c.cooldown(Action::Burst, f).max(0) as f64));
        for m in c.mods.iter() {
            v.insert(format!("{i}.mod.{}", m.key), left(m.expiry(), m.dur));
        }
        for (k, t) in c.tags.iter() {
            v.insert(format!("{i}.tag.{k}"), *t as f64);
        }
    }
    for (k, t) in s.status.iter() {
        v.insert(format!("status.{k}"), left(*t, 0));
    }
    for (k, t) in s.custom.iter() {
        v.insert(format!("custom.{k}"), *t);
    }
    for (j, e) in s.combat.enemies.iter().enumerate() {
        for m in e.mods.iter() {
            v.insert(format!("e{j}.mod.{}", m.key), left(m.expiry(), m.dur));
        }
    }
    (cat, v)
}

fn main() {
    ananke::init_threads();
    let (mut frames, mut every, mut core, mut combo, mut file) = (vec![60, 90, 120], 10, false, false, None);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-f" => frames = args.next().expect("-f").split(',').map(|x| x.parse().expect("frame")).collect(),
            "-m" => every = args.next().and_then(|x| x.parse().ok()).expect("-m"),
            "-core" => core = true,
            "-combo" => combo = true,
            _ => file = Some(a),
        }
    }
    let src = std::fs::read_to_string(file.expect("config")).expect("read config");
    let flags = ananke::sim::Flags { mean_crit: true, expected_hit_energy: true, ..Default::default() };
    println!("кадр | состояний | не доминируются | категорий");
    for fr in frames {
        let mut fight = ananke::sim::trace::new_fight_with(&src, false, flags.clone()).expect("fight");
        fight.free = Some(Free { horizon: 1 << 30, core, allow: 0 });
        let layer = layer_at(fight, every, fr).expect("layer");
        let pts: Vec<(Vec<i64>, BTreeMap<String, f64>)> = layer.iter().map(|(x, g)| coords(x, *g, combo)).collect();
        let mut keys: Vec<String> = pts.iter().flat_map(|p| p.1.keys().cloned()).collect();
        keys.sort();
        keys.dedup();
        // отсутствующая координата — худшее значение (нет баффа, нет стаков)
        let vecs: Vec<(Vec<i64>, Vec<f64>)> = pts
            .iter()
            .map(|(c, m)| (c.clone(), keys.iter().map(|k| m.get(k).copied().unwrap_or(if k.ends_with(".skill") || k.ends_with(".burst") { 0.0 } else { 0.0 })).collect()))
            .collect();
        let mut order: Vec<usize> = (0..vecs.len()).collect();
        order.sort_by(|&a, &b| vecs[b].1[0].partial_cmp(&vecs[a].1[0]).unwrap().then(a.cmp(&b)));
        let dom = |a: &(Vec<i64>, Vec<f64>), b: &(Vec<i64>, Vec<f64>)| a.0 == b.0 && a.1.iter().zip(&b.1).all(|(x, y)| x >= y);
        let mut front: Vec<usize> = Vec::new();
        for &i in order.iter() {
            if !front.iter().any(|&j| dom(&vecs[j], &vecs[i])) {
                front.push(i);
            }
        }
        let mut cats: Vec<&Vec<i64>> = vecs.iter().map(|x| &x.0).collect();
        cats.sort();
        cats.dedup();
        println!("{fr} | {} | {} | {} (координат {})", vecs.len(), front.len(), cats.len(), keys.len());
    }
}
