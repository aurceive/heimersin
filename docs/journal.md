# The damage journal

The fight is played once, and the damage for other stats is counted by a formula, without a new fight. Measured on 2026-12-26 and 2026-12-27.

## In short

- **The formula equals the fight to the last bit.** Nine rotations of six teams, 300 random builds each: about 36 thousand answers were compared with
  new fights, no difference.
- **It is 40–200 times faster than a fight:** 9–18 µs per roll of chance against 1.5–2.4 ms; 50 µs for Mizuki.
- **If the course of the fight could change, the formula says "I don't know"** and names the stat. Then a new fight is needed.
- **The usual ananke has not changed:** same speed, same output to the byte.

## How it works

**A number remembers how it was made.** Everything derived from stats has the type `Num`. In the usual build of ananke it is `f64`. The
crate `ananke-journal` is built from the same sources, but there `Num` writes every operation to a tape. After the fight only what the damage depends on
is taken from the tape.

**Comparisons become guards.** When the fight asks "is the energy full", the journal remembers the answer. The formula is right while all such
answers are the same.

So the rules of damage are not written twice. Symbolic numbers inside the fight were once rejected because they would slow the search
([proof/closed-paths.md](proof/closed-paths.md)); here the search has its own build and does not see them.

| Where | What |
| --- | --- |
| `crates/ananke/src/num.rs` | the type `Num` and the rules for kits ([porting.md](porting.md)) |
| `crates/ananke/src/journal` | the tape, the guards, the formula |
| `crates/ananke/src/journal/table.rs` | one short formula for all rolls |
| `crates/pronoia/src/search/journal.rs` | the formulas of all rolls of a rotation |
| `crates/pronoia/src/bin/journal.rs` | comparison with the fight: `journal config.txt -near` |
| `crates/pronoia/tests/journal.rs` | the same in tests, on six teams |

**Several ends.** The last round may be as long as any of the second to the fifth ([rotation.md](theory/rotation.md#the-end-of-a-fight)), so a formula gives the damage by each
of the four ends in one pass. Which one counts is decided by the mean over all rolls.

## What the course of a fight depends on

Main stats and substats were changed, weapons and sets were not.

| Stat | Where |
| --- | --- |
| **Energy recharge** | every team, most often Danica's |
| **Crit rate of whoever holds Favonius** | Mitya (Valeriy), Mizuki (Faruzan): a crit decides whether the energy comes |
| **Almost all stats of three characters** | Mizuki, 6 cases of 2 400: in a common stellar swirl the holder of Favonius is the main one or not |

With energy recharge and that crit rate fixed the formula answered in 14 394 cases of 14 400. With any energy recharge it answers seldom:
5 % of cases for user, 77 % for Flins. So energy recharge is tried separately, with a record for every set of it. Recording 300 rolls takes 0.25–0.5 s.

## Choosing stats: `artsearch`

A move is one roll from substat to substat, or another main stat.

- **Derivatives of the formula** show which roll is better. The 16 best moves are counted exactly first, the rest only if none of those helps.
- **Another energy recharge is another record,** but the rolls whose course did not change are reused. This made the ranking four times faster
  with the same accuracy.
- **Check:** the old way, where every build plays fights (`-fights`), started from six such builds and found nothing better.

## Ranking: `ranking rotation.txt`

It changes a weapon or a set of one character and chooses the stats of the whole team again. Chosen on 32 rolls, reported on 300 others.

| Team | Changes | Time |
| --- | ---: | ---: |
| user | 57 | 20 s |
| Varka | 64 | 17 s |
| Flins | 44 | 8 s |
| Sandrone | 59 | 16 s |
| Mitya | 65 | 12 s |
| Mizuki, weapons only | 17 | 32 s |

- **Every change is a new record,** not a record with the buffs of all weapons at once as at Stellar Optimizer. It takes a fraction of a second, and it works for weapons that
  change the course of the fight, such as Favonius and the sacrificial ones.
- **One thing changes at a time.** Combinations are tried by `base more` and "Calculate more" ([base.md](base.md)).
- **The rotation stays the same,** it is not rebuilt for the new weapon.
- **The result is a local optimum,** not a proven limit.

## Artifacts from the inventory

`crates/pronoia/src/search/pick.rs` chooses five pieces for one character. The rotation, the weapon and the sets are given.

- **Prices.** The derivatives say what a unit of each stat is worth in DPS. By them the list of the best fives with the needed sets is built exactly, the formula counts
  them, and the best gives new prices. At the end changes of one and two pieces are tried.
- **Energy recharge has no price:** it only decides whether a burst is ready. So the list is built for several prices of it, and fives with another course
  are played.
- **Check:** for five characters of four teams with inventories of 20 pieces the answer equals a full search (`tests/pick.rs`). On a big inventory
  it is a local optimum.

The page goes through the team (`crates/app/ui/pick.js`): one character at a time, all sets of four and pairs of two; one pass starts from what is worn, another from
nothing. A team with a choice of sets takes about two minutes on two threads, with the present sets about ten seconds.

**It does not** level pieces to +20 (they count as they are), and does not look for a rotation to fit the artifacts.

## One formula for all rolls

Hits differ between rolls mostly in numbers, and their factors are common. So the formulas are folded into a table: a row is a number times a set of
factors, and hits with the same set share a row.

- **What is the same is decided by the record of operations,** not by equal values on trial builds.
- **Guards are not rebuilt.** The table says "I don't know" exactly when the formulas do.
- **The damage differs only by rounding,** at most 10⁻¹⁴ in trials. The table only screens; what is closer than 10⁻¹⁰ is decided by the
  formulas, so the answers are the same to the bit.
- **Stats that do not change become numbers,** and most guards disappear.
- **It is built after 24 builds of one record** and only if it is at least six times shorter. For Hu Tao, Nahida and Mizuki it is not.

One build on 300 rolls, one thread: 1–4 µs instead of 1.5–4.2 ms for user, Varka, Sandrone, national and Raiden; 43–68 µs for Flins, Yelan and Zibai.
The whole choice gains much less, because recording and checking take most of the time:

| What | Times faster |
| --- | ---: |
| `artsearch -starts 3`: user, Sandrone | 1.8 and 1.6 |
| Artifacts from the inventory: Varka, Flins | 3.6 and 1.5 |
| The same, user: Danica, Anastasya | 1.3 |
| The same, Mizuki, Hu Tao | 0.9, a little slower |
| `ranking -weapons`: user, Flins | 1.03 and 1.04, within noise |

## Not possible

- **Energy from HP lost by the enemy** is forbidden in the journal: it depends on damage. Our conditions do not have it.
