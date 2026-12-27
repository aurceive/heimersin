//! Nightsoul: the points of Natlan heroes, their Nightsoul's Blessing and the bursts that everyone's elemental
//! damage sets off.

use super::Sim;
use super::character::{KResult, Value};
use super::data::At;
use super::event::{Args, Ev};
use super::types::{Element, TargetRef};

/// Status of a hero in Nightsoul's Blessing.
pub const BLESSING: &str = "nightsoul-blessing";
const BURST_ICD: &str = "nightsoul-burst-icd";

#[derive(Clone, Default)]
struct Nightsoul {
    points: f64,
    /// When the blessing that runs now began: the end of an older one means nothing.
    from: i32,
}

crate::canon_struct!(Nightsoul { points } time { from });

impl Sim {
    pub fn nightsoul(&self, c: usize) -> f64 {
        self.ext_ref::<Nightsoul>(c).map_or(0.0, |n| n.points)
    }

    pub fn blessed(&self, c: usize) -> bool {
        self.status_active(c, BLESSING)
    }

    /// Enters the blessing with this many points for `dur` frames; the kit's `blessing_ends` ends it.
    pub fn enter_blessing(&mut self, c: usize, points: f64, dur: i32) {
        let from = self.f;
        *self.ext::<Nightsoul>(c) = Nightsoul { points, from };
        self.add_status(c, BLESSING, dur, true);
        let end = |sim: &mut Sim, &(c, At(from)): &(usize, At)| {
            if sim.ext::<Nightsoul>(c).from == from {
                sim.chars[c].kit.blessing_ends(sim, c);
            }
        };
        self.queue_char_task(c, (c, At(from)), end, dur);
    }

    pub fn exit_blessing(&mut self, c: usize) {
        self.ext::<Nightsoul>(c).from = -1;
        self.delete_mod(c, BLESSING);
    }

    /// Adds points up to the limit; a negative number spends them. Returns how much has really changed.
    pub fn change_nightsoul(&mut self, c: usize, by: f64, max: f64) -> f64 {
        let n = self.ext::<Nightsoul>(c);
        let was = n.points;
        n.points = (was + by).clamp(0.0, max);
        let changed = (n.points - was).abs();
        let ev = if by < 0.0 { Ev::NightsoulConsume } else { Ev::NightsoulGenerate };
        self.emit(ev, &mut Args::Nightsoul { char: c, amount: changed });
        changed
    }

    /// `.nightsoul.state`, `.nightsoul.points` and `.nightsoul.duration` in rotations.
    pub fn nightsoul_condition(&self, c: usize, fields: &[String]) -> KResult<Value> {
        match fields.get(1).map(String::as_str) {
            Some("state") => Ok(Value::Bool(self.blessed(c))),
            Some("points") => Ok(Value::Float(self.nightsoul(c))),
            Some("duration") => Ok(Value::Int(self.chars[c].status_duration(BLESSING, self.f) as i64)),
            _ => Err(format!("invalid nightsoul condition: .{}.{}", self.chars[c].key, fields.join("."))),
        }
    }

    /// Nightsoul Burst: elemental damage by anyone, the more often the more heroes of Natlan there are.
    pub(super) fn setup_nightsoul_burst(&mut self) {
        let natlan = self.chars.iter().filter(|c| super::kits::from_natlan(&c.key)).count();
        if natlan == 0 {
            return;
        }
        let every = [18, 12, 9, 9][natlan - 1] * 60;
        self.subscribe(Ev::EnemyDamage, "nightsoul-burst", every, |sim, a, &every| {
            let Args::Damage { target: TargetRef::Enemy(_), atk, .. } = a else { return };
            use Element::*;
            if sim.status_duration(BURST_ICD) > 0 || !matches!(atk.info.element, Electro | Pyro | Cryo | Hydro | Dendro | Anemo | Geo) {
                return;
            }
            sim.emit(Ev::NightsoulBurst, &mut Args::None);
            sim.add_global_status(BURST_ICD, every);
        });
    }
}
