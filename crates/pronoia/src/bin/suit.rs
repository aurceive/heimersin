//! Which rotation to play after a swap of gear or constellations ([`pronoia::search::steady`]).
//!
//! `suit old.txt new.txt [-from other.txt ...] [-s seconds] [-hp] [-o out.txt]`: `old.txt` has the rotation, `new.txt` the build after
//! the swap, `-from` are other rotations of the team with the characters in the same order. `-s` is the time of the search
//! if the swap can change the rotation, 25 by default, 0 for none. `-hp`: the enemy has as much HP as the team deals (docs/v1.md,
//! "The HP of the enemy").

use ananke::sim::enemy::Hp;
use pronoia::search::hp::stats;
use pronoia::search::measure::Measure;
use pronoia::search::steady::{suit, suit_own_hp, with_rotation};

fn main() -> Result<(), String> {
    ananke::init_threads();
    let mut hp = Hp::Full;
    let (mut files, mut known, mut secs, mut out) = (vec![], vec![], 25.0, None);
    let mut args = std::env::args().skip(1);
    let read = |p: &str| std::fs::read_to_string(p).map_err(|e| format!("{p}: {e}"));
    while let Some(a) = args.next() {
        let mut val = || args.next().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "-from" => known.push(read(&val()?)?),
            "-hp" => hp = Hp::Pool(f64::INFINITY),
            "-s" => secs = val()?.parse().map_err(|_| "-s needs seconds")?,
            "-o" => out = Some(val()?),
            _ => files.push(read(&a)?),
        }
    }
    let [old, new] = files.as_slice() else { return Err("suit old.txt new.txt [-from other.txt ...] [-s seconds] [-o out.txt]".into()) };
    let go = if hp == Hp::Full { suit } else { suit_own_hp };
    let (text, how) = go(old, new, &known, secs, rayon::current_num_threads())?;
    let m = Measure { hp, ..Measure::new(30000, 6).energy(480, 720, 300, pronoia::search::measure::CHECK_SEED) };
    let see = |t: &str| stats(&m, t).map_err(|e| e.to_string());
    let was = see(&with_rotation(new, old).ok_or("no rotation in the config")?)?;
    let now = see(&text)?;
    let (d, e) = now.versus(&was);
    println!("{how:?}: {:.0} DPS, {d:+.2} ± {e:.2}% to the old rotation", now.mean);
    if let Some(o) = out {
        std::fs::write(&o, text).map_err(|e| format!("{o}: {e}"))?;
    }
    Ok(())
}
