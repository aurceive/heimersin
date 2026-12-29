//! Nightsoul: the points of Natlan characters, their Nightsoul's Blessing and the bursts that everyone's elemental
//! damage sets off.

use super::Sim;
use super::character::{KResult, Value};
use super::data::At;
use super::event::{Args, Ev};
use super::types::{Element, TargetRef};

/// Status of a character in Nightsoul's Blessing.
pub const BLESSING: &str = "nightsoul-blessing";
const BURST_ICD: &str = "nightsoul-burst-icd";

#[derive(Clone, Default)]
struct Nightsoul {
    points: f64,
    /// When the blessing that runs now ends, −1 without one: the end of an older one means nothing.
    ends: i32,
    /// The time is up, but the animation holds the blessing until it changes.
    held: bool,
}

crate::canon_struct!(Nightsoul { points, held } time { ends });

impl Sim {
    pub fn nightsoul(&self, c: usize) -> f64 {
        self.ext_ref::<Nightsoul>(c).map_or(0.0, |n| n.points)
    }

    pub fn blessed(&self, c: usize) -> bool {
        self.status_active(c, BLESSING)
    }

    pub fn blessing_left(&self, c: usize) -> i32 {
        self.chars[c].status_duration(BLESSING, self.f)
    }

    /// Enters the blessing with this many points for `dur` frames (−1: until the kit ends it); the kit's `blessing_ends` ends it.
    pub fn enter_blessing(&mut self, c: usize, points: f64, dur: i32) {
        self.ext::<Nightsoul>(c).points = points;
        self.add_status(c, BLESSING, dur, true);
        if dur > 0 {
            self.set_blessing_time(c, dur);
        }
    }

    /// The blessing ends in `dur` frames from now, whatever was left of it.
    pub fn set_blessing_time(&mut self, c: usize, dur: i32) {
        if self.blessing_left(c) != dur {
            self.add_status(c, BLESSING, dur, true);
        }
        let ends = self.f + dur;
        let n = self.ext::<Nightsoul>(c);
        (n.ends, n.held) = (ends, false);
        self.queue_char_task(c, (c, At(ends)), |sim, &(c, At(ends))| sim.blessing_time_is_up(c, ends), dur);
    }

    fn blessing_time_is_up(&mut self, c: usize, ends: i32) {
        if self.ext::<Nightsoul>(c).ends != ends {
            return;
        }
        let kit = self.chars[c].kit;
        if !kit.blessing_holds(self.current_state()) || self.player.active != c {
            kit.blessing_ends(self, c);
            return;
        }
        self.ext::<Nightsoul>(c).held = true;
        self.add_status(c, BLESSING, -1, false);
        self.subscribe(Ev::StateChange, &format!("nightsoul-delay-{}", self.chars[c].key.clone()), c, |sim, _, &c| {
            if sim.ext::<Nightsoul>(c).held {
                sim.chars[c].kit.blessing_ends(sim, c);
            }
            let key = format!("nightsoul-delay-{}", sim.chars[c].key);
            sim.unsubscribe(Ev::StateChange, &key);
        });
    }

    pub fn exit_blessing(&mut self, c: usize) {
        let n = self.ext::<Nightsoul>(c);
        (n.ends, n.held) = (-1, false);
        self.delete_mod(c, BLESSING);
    }

    /// Takes all points away without counting them as spent.
    pub fn clear_nightsoul(&mut self, c: usize) {
        self.ext::<Nightsoul>(c).points = 0.0;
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
            Some("duration") => Ok(Value::Int(self.blessing_left(c) as i64)),
            _ => Err(format!("invalid nightsoul condition: .{}.{}", self.chars[c].key, fields.join("."))),
        }
    }

    /// Nightsoul Burst: elemental damage by anyone, the more often the more characters of Natlan there are.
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
