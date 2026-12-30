//! A fast look at a team without a search for its rotation: which of tens of thousands of teams are worth one
//! (docs/search/teams.md).
//!
//! The character on the field and everyone else play a simple round: skills and bursts when ready, then attacks. [`rough`] only
//! goes over the orders of the supports, [`close`] also fits a few numbers of the best rounds one after another. Every fight is
//! half as long as usual and without chance, so the numbers are good for comparing teams and for nothing else.

use super::measure::Measure;
use super::plan::{self, Carry, Exit, Plan, Planner, Round, cancels};
use super::worker::ROUNDS;
use super::acts;
use ananke::sim::types::Element;

/// A simple round of a team.
#[derive(Clone, Debug)]
pub struct Look {
    pub dps: f64,
    /// Who is on the field most of the time, and what share of the damage everyone deals, by place in the team.
    pub carry: usize,
    pub shares: Vec<f64>,
    /// The whole config with this round, for the search to start from.
    pub file: String,
}

impl Look {
    /// Nobody on the team deals more damage than `who`.
    pub fn leads(&self, who: usize) -> bool {
        self.shares.iter().all(|x| *x <= self.shares[who])
    }
}

/// How long the character on the field attacks, frames.
const FIELD: i32 = 600;

struct Scout {
    q: Planner,
    whole: Planner,
}

impl Scout {
    /// `head` is the build of the team, everything before `active`.
    fn new(head: &str) -> Result<Scout, String> {
        let m = Measure::new(2400 * ROUNDS as i32, ROUNDS as u32);
        let first = head.lines().find_map(|l| l.split_once(" char ").map(|x| x.0)).ok_or("the build has no characters")?;
        let any = m.fight(&format!("{head}active {first};\n"))?;
        let chars = &any.sim.chars;
        let vortex = any.sim.custom.contains_key("stellar-swirl-enabled") && chars.iter().any(|c| c.element == Element::Anemo);
        let make = |m| Planner {
            head: head.into(),
            names: chars.iter().map(|c| c.key.clone()).collect(),
            hits: chars.iter().map(|c| c.normal_hit_num as usize).collect(),
            m,
            wide: false,
            exits: 1,
            rolls: 0,
            keep: true,
            laps: 1,
            walk: false,
            vortex,
            longest: i32::MAX,
            brief: true,
        };
        Ok(Scout { q: make(Measure { rot: ROUNDS as u32 / 2, ..m.clone() }), whole: make(m) })
    }

    fn play(&self, p: &Plan) -> Option<(f64, Vec<f64>)> {
        let m = &self.q.m;
        let mut g = m.roots(&m.fight(&self.q.program(p)).ok()?).into_iter().next()?;
        m.play(&mut g).ok()?;
        let v = m.value(&g);
        if !v.whole || g.sim.dropped > 0 {
            return None;
        }
        // whoever deals no damage may be missing at the end of the list
        let mut by: Vec<f64> = g.sim.char_damage.clone();
        by.resize(self.q.names.len(), 0.0);
        let all = by.iter().sum::<f64>().max(1.0);
        Some((v.dps.into_iter().fold(f64::MIN, f64::max), by.iter().map(|d| d / all).collect()))
    }

    /// Every order of the supports of every character in `carries`, the best first.
    fn orders(&self, carries: &[usize]) -> Vec<(Look, Plan)> {
        let n = self.q.names.len();
        let mut v = vec![];
        for &carry in carries {
            for order in plan::orders(&(0..n).filter(|&x| x != carry).collect::<Vec<_>>()) {
                let exit = Exit { skills: 1, burst: 1, attack: 0, wait: false };
                let slots = order.into_iter().chain([carry]).map(|c| (c, exit.clone())).collect();
                let main = Carry { hits: self.q.hits[carry], cancel: 0, skill: 1, burst: 1, first: 0, extra: 0, field: FIELD };
                let p = Plan { carry, half: vec![Round { slots, main }] };
                if let Some((dps, shares)) = self.play(&p) {
                    v.push((Look { dps, carry, shares, file: String::new() }, p));
                }
            }
        }
        v.sort_by(|a, b| b.0.dps.total_cmp(&a.0.dps));
        v
    }

    /// Fit the round: how the carry attacks, for how long, and what each support does. One number at a time.
    fn fit(&self, look: &mut Look, p: &mut Plan, fits: &dyn Fn(&Look) -> bool) {
        let c = p.carry;
        let mut test = |p: &mut Plan, f: &dyn Fn(&mut Round)| {
            let x = p.with(0, |r| f(r));
            if let Some((dps, shares)) = self.play(&x)
                && dps > look.dps
            {
                let new = Look { dps, shares, ..look.clone() };
                if fits(&new) {
                    (*look, *p) = (new, x);
                }
            }
        };
        let ends = cancels(&self.q.names[c]);
        for hits in (1..=self.q.hits[c]).rev() {
            for (cancel, end) in ends.iter().enumerate() {
                if self.q.vortex && end.contains(&"jump") || !acts::walks(&self.q.names[c]) && end.contains(&"walk") {
                    continue;
                }
                test(p, &|r| (r.main.hits, r.main.cancel) = (hits, cancel));
            }
        }
        for field in [200, 300, 400, 500, 750, 900] {
            test(p, &|r| r.main.field = field);
        }
        for i in 0..p.half[0].slots.len() - 1 {
            for (burst, wait) in [(1, true), (-1, false), (-1, true), (0, false)] {
                test(p, &|r| (r.slots[i].1.burst, r.slots[i].1.wait) = (burst, wait));
            }
            test(p, &|r| r.slots[i].1.attack = 1);
        }
    }
}

fn carries(n: usize, main: Option<usize>) -> Vec<usize> {
    main.map_or_else(|| (0..n).collect(), |c| vec![c])
}

/// The best simple round of the team `head`. With `main` this character is on the field, and rounds where somebody deals more
/// damage do not count. `None`: no such round can be played.
pub fn rough(head: &str, main: Option<usize>) -> Result<Option<Look>, String> {
    let s = Scout::new(head)?;
    Ok(s.orders(&carries(s.q.names.len(), main)).into_iter().map(|x| x.0).find(|l| main.is_none_or(|c| l.leads(c))))
}

/// The same with fitted rounds, from the `tops` best orders; the best first, with configs.
pub fn close(head: &str, main: Option<usize>, tops: usize) -> Result<Vec<Look>, String> {
    let s = Scout::new(head)?;
    let fits = |l: &Look| main.is_none_or(|c| l.leads(c));
    let mut v: Vec<(Look, Plan)> = s.orders(&carries(s.q.names.len(), main)).into_iter().filter(|x| fits(&x.0)).take(tops).collect();
    for (l, p) in &mut v {
        s.fit(l, p, &fits);
        l.file = s.whole.program(p);
    }
    v.sort_by(|a, b| b.0.dps.total_cmp(&a.0.dps));
    Ok(v.into_iter().map(|x| x.0).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn head() -> String {
        include_str!("../../../../rotations/flins/best.txt").lines().take_while(|l| !l.starts_with("active")).map(|l| format!("{l}\n")).collect()
    }

    #[test]
    fn a_closer_look_is_never_worse_and_can_be_played() {
        let head = head();
        let far = rough(&head, None).unwrap().expect("a round");
        let near = close(&head, None, 2).unwrap();
        assert!(near[0].dps >= far.dps, "{} {}", near[0].dps, far.dps);
        assert!((near[0].shares.iter().sum::<f64>() - 1.0).abs() < 1e-9);
        // the search can start from it: six rounds come together
        let m = Measure::new(2400 * ROUNDS as i32, ROUNDS as u32);
        assert_eq!(m.rounds(&near[0].file).unwrap().len(), ROUNDS);
    }

    #[test]
    fn the_main_one_is_on_the_field_and_deals_the_most() {
        let head = head();
        let names = Scout::new(&head).unwrap().q.names;
        let at = |k: &str| names.iter().position(|n| n == k).unwrap();
        let flins = close(&head, Some(at("flins")), 2).unwrap();
        assert!(flins.iter().all(|l| l.carry == at("flins") && l.leads(at("flins"))));
        // Sucrose with her support build leads no team
        assert!(rough(&head, Some(at("sucrose"))).unwrap().is_none());
    }
}
