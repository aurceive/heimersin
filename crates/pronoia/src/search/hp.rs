//! The HP of an enemy that lives exactly as long as the fight.
//!
//! Some effects work only while the enemy has much HP or little. The enemy of our fights never dies, so here it gets the
//! HP that makes the fight end with it: the mean damage of the team over all fights of the measure. The damage depends on
//! the HP through those effects, so this is an equation, and it is solved without playing everything again:
//!
//! - a fight knows for which HP it would go the same way ([`ananke::sim::enemy::SamePools`]); while the new HP is among
//!   them, its damage is already right;
//! - the others are played again from a copy taken shortly before the threshold.
//!
//! A team without such effects needs one pass. The HP found repeats the number in one pass: [`Measure::hp`].
//! Measured on 2027-01-02: docs/search/enemy-hp.md.

use super::measure::{Measure, Outcome, Stats, best_end};
use ananke::sim::SimResult;
use ananke::sim::enemy::Hp;
use ananke::sim::eval::Fight;
use ananke::sim::run::Step;
use rayon::prelude::*;

/// Fights for the first guess. They are played again with the others, so a short measure goes without them.
const PILOTS: usize = 8;
/// The copy is taken when the enemy is this close to a threshold, as a share of the damage it takes.
const NEAR: f64 = 0.97;
/// Passes after the first one. Two or three were enough everywhere.
const PASSES: usize = 12;

struct Played {
    /// `None`: the fight ended with an error.
    out: Option<Outcome>,
    /// The damage by every end of the last round.
    damage: Vec<f64>,
    same: (f64, f64),
    before: Option<Box<Fight>>,
}

impl Played {
    fn fits(&self, hp: f64) -> bool {
        self.same.0 < hp && hp <= self.same.1
    }
}

/// Every enemy has the same pool, so the fight is the same while it is the same for each.
fn same(f: &Fight) -> (f64, f64) {
    f.sim.combat.enemies.iter().map(|e| e.same_pools.get()).fold((0.0, f64::INFINITY), |a, b| (b.0.max(a.0), b.1.min(a.1)))
}

fn play(m: &Measure, mut f: Fight, hp: f64) -> Played {
    f.sim.flags.enemy_hp = Hp::Pool(hp);
    let mut before = None;
    let mut run = || -> SimResult<()> {
        while f.to_boundary()? == Step::Frame && f.sim.f < m.d {
            if before.is_none() && same(&f).0 >= NEAR * hp {
                before = Some(Box::new(f.clone()));
            }
            f.frame()?;
        }
        Ok(())
    };
    let ok = run().is_ok();
    Played { out: ok.then(|| m.value(&f)), damage: f.sim.results().iter().map(|e| e.1).collect(), same: same(&f), before }
}

/// The HP that equals the mean damage, and the fights with it.
fn settle(m: &Measure, roots: &[Fight], guess: f64) -> (f64, Vec<Played>) {
    let mut hp = guess;
    let mut all: Vec<Played> = roots.par_iter().map(|g| play(m, g.clone(), hp)).collect();
    for _ in 0..PASSES {
        let outs: Vec<_> = all.iter().filter_map(|p| p.out.map(|o| o.dps)).collect();
        if outs.len() < all.len() || outs.is_empty() {
            break;
        }
        let end = best_end(&outs).0;
        hp = all.iter().map(|p| p.damage[end.min(p.damage.len() - 1)]).sum::<f64>() / all.len() as f64;
        if all.iter().all(|p| p.fits(hp)) {
            break;
        }
        all.par_iter_mut().zip(roots).filter(|(p, _)| !p.fits(hp)).for_each(|(p, g)| {
            let from = p.before.take().filter(|b| same(b).0 < hp && hp <= same(b).1);
            let next = play(m, from.as_deref().unwrap_or(g).clone(), hp);
            // the copy stays good for another pass
            *p = Played { before: next.before.or(from), ..next };
        });
    }
    (hp, all)
}

/// The measure `m` with the HP of the enemy equal to the mean damage of the config `src`, and the DPS in it.
///
/// `guess`: the HP known from a close build or rotation; it saves a part of the work and changes the answer only where the
/// equation has several, by hundredths of a percent.
pub fn own(m: &Measure, src: &str, guess: Option<f64>) -> SimResult<(Measure, Stats)> {
    let m = Measure { hp: Hp::Pool(f64::INFINITY), ..m.clone() };
    let roots = m.roots(&m.fight(src)?);
    let guess = guess.unwrap_or_else(|| if roots.len() < 3 * PILOTS { f64::INFINITY } else { settle(&m, &roots[..PILOTS], f64::INFINITY).0 });
    let (hp, all) = settle(&m, &roots, guess);
    Ok((Measure { hp: Hp::Pool(hp), ..m.clone() }, m.stats_of(all.into_iter().map(|p| p.out).collect())))
}

/// The DPS of a config in the conditions of `m`. An enemy with a pool gets its own HP for every config, [`own`], and the pool
/// of `m` is the guess; so two configs are compared each with an enemy that lives as long as its fight.
pub fn stats(m: &Measure, src: &str) -> SimResult<Stats> {
    match m.hp {
        Hp::Full => Ok(m.stats(&m.fight(src)?)),
        Hp::Pool(x) => Ok(own(m, src, x.is_finite().then_some(x))?.1),
    }
}

/// Something in the team looks at the HP of the enemy: seen in one fight.
pub fn matters(m: &Measure, src: &str) -> SimResult<bool> {
    let m = Measure { hp: Hp::Pool(f64::INFINITY), ..m.clone() };
    let f = m.roots(&m.fight(src)?).swap_remove(0);
    Ok(play(&m, f, f64::INFINITY).same != (0.0, f64::INFINITY))
}
