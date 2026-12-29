//! Fights against the original gcsim, hit by hit: every hit, every energy change and every character's HP on the same frame and with the
//! same number. All `tests/upstream/NAME-ROLL.ref` are checked against `tests/upstream/NAME.txt`; they are written by
//! tools/gcsim/upstream/make.sh. ROLL is what every random roll is equal to in both simulators.

use ananke::sim::trace::trace_config_rand;
use std::path::Path;

/// Frame, kind and who, value.
type Line = (i64, String, f64);

/// gcsim stops here, ananke plays on.
const LAST: i64 = 36000;

fn reference(text: &str) -> Vec<Line> {
    text.lines()
        .map(|l| {
            let (frame, rest) = l.split_once(' ').unwrap();
            let (who, value) = rest.rsplit_once(' ').unwrap();
            (frame.parse().unwrap(), who.to_string(), value.parse().unwrap())
        })
        .collect()
}

fn ours(lines: &[String]) -> Vec<Line> {
    let number = |v: &serde_json::Value| f64::from_bits(u64::from_str_radix(v.as_str().unwrap(), 16).unwrap());
    lines
        .iter()
        .filter_map(|l| {
            let d: serde_json::Value = serde_json::from_str(l).unwrap();
            let (f, char) = (d["f"].as_i64()?, d["char"].as_str().unwrap_or(""));
            match d["ev"].as_str()? {
                "damage" => Some((f, format!("damage {char}|{}", d["abil"].as_str().unwrap()), number(&d["dmg"]))),
                "energy" => Some((f, format!("energy {char}"), number(&d["change"]))),
                "hp" => Some((f, format!("hp {char}"), number(&d["ratio"]))),
                _ => None,
            }
        })
        .collect()
}

fn check(dir: &Path, stem: &str) -> Result<(), String> {
    let (name, roll) = stem.rsplit_once('-').unwrap();
    let cfg = std::fs::read_to_string(dir.join(format!("{name}.txt"))).unwrap();
    let (lines, res) = trace_config_rand(&cfg, roll.parse().unwrap());
    let mut want = reference(&std::fs::read_to_string(dir.join(format!("{stem}.ref"))).unwrap());
    let mut have = ours(&lines);
    for v in [&mut want, &mut have] {
        v.retain(|x| x.0 < LAST);
        v.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)).then(a.2.total_cmp(&b.2)));
    }
    let same = |a: &Line, b: &Line| (a.0, &a.1) == (b.0, &b.1) && (a.2 - b.2).abs() <= 1e-5 * a.2.abs().max(1.0);
    if let Some(i) = (0..want.len().max(have.len())).find(|&i| !matches!((want.get(i), have.get(i)), (Some(a), Some(b)) if same(a, b))) {
        return Err(format!(
            "{stem}: line {} (gcsim {}, ananke {}, {res:?})\n  gcsim:  {:?}\n  ananke: {:?}",
            i + 1,
            want.len(),
            have.len(),
            want.get(i),
            have.get(i)
        ));
    }
    res.map_err(|e| format!("{stem}: {e}"))
}

#[test]
fn fights_match_the_original_gcsim() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/upstream");
    let mut stems: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|f| Some(f.unwrap().file_name().to_str()?.strip_suffix(".ref")?.to_string()))
        .collect();
    stems.sort();
    assert!(!stems.is_empty());
    let bad: Vec<String> = stems.iter().filter_map(|s| check(&dir, s).err()).collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
