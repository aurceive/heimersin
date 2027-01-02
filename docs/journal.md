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
- **The rotation stays the same,** it is not rebuilt for the new weapon; [`suit`](#another-rotation-after-a-swap-suit) does that.
- **The result is a local optimum,** not a proven limit.

## Another rotation after a swap: `suit`

`suit old.txt new.txt [-from other.txt …] [-s seconds]` gives the rotation for a build after a swap of a weapon, a set or a constellation. Code:
`crates/pronoia/src/search/steady.rs`. The ranking and the base do not use it yet.

1. **A swap that cannot change the rotation keeps it.** Marked are weapons whose bonus lasts the whole fight and C3 and C5, which raise the level of a talent,
   without the characters whose level decides energy, cooldowns or durations. Both the old item and the new one must be marked: leaving Favonius changes the fight.
   Four fights then check that this team has the same course with both.
2. **Any other swap takes the best of the known rotations** of the team.
3. **Then a short search** from them, if asked for. Its rotation is taken only if it is better on other rolls. If it gains more than 5 %, the swap broke the known
   rotations, and a second search starts from nothing: for Hu Tao at C0 five searches of 20–40 s from the broken rotation gave from 53,500 to 69,600 DPS, two from
   nothing 67,000 and 69,200.

**Why marks and not only the comparison of courses.** With Xiangling at C0 instead of C6 the old rotation takes the same course, but another one is better: her burst is
shorter.

**What a kept rotation costs.** One search of 25 s for each swap, 4 threads, stats not chosen again, 2027-01-02. The gain of the new rotation, and next to it the gain of the same search without a swap:

| Swap | Gain | Without the swap |
| --- | ---: | ---: |
| Hu Tao C1 → C0: charged attacks cost stamina | +99 %, up to +108 % in other runs | 0 % |
| Xiangling C6 → C0 | +6.4 % | +2.2 % |
| Sucrose C6 → C0 | +3.7 % | +0.1 % |
| Xingqiu: Sacrificial Sword → Favonius | +3.4 % | +2.2 % |
| Sucrose: Wandering Evenstar → Sacrificial Fragments | +1.7 % | +0.1 % |
| Varka C1; his signature; Hu Tao: Dragon's Bane → White Tassel, Marechaussee Hunter → Crimson Witch | 0.5 % at most | 0 % |
| Xiangling: Dragon's Bane → Deathmatch | +2.2 % | +2.2 % |

Runs of the search differ by 1–3 %, so only the first rows say something by themselves.

**Not marked on purpose:** the other constellations and all sets. Reading them one by one would save roughly an hour of counting for the whole base, once.

## Artifacts from the inventory

`crates/pronoia/src/search/pick.rs` chooses five pieces for one character. The rotation, the weapon and the sets are given.

- **Prices.** The derivatives say what a unit of each stat is worth in DPS. By them the list of the best fives with the needed sets is built exactly, the formula counts
  them, and the best gives new prices. At the end changes of one and two pieces are tried.
- **Energy recharge has no price and no required amount:** it only decides whether a burst is ready. So the most damage is found for every amount of it: a curve,
  built exactly by the prices of the other stats. Builds along the whole curve are played, then those around the best one. CRIT Rate of whoever holds Favonius is treated alike.
- **Check:** for five characters of four teams with inventories of 20 pieces the answer equals a full search (`tests/pick.rs`). On a big inventory
  it is a local optimum.

The page goes through the team (`crates/app/ui/pick.js`): one character at a time, all sets of four and pairs of two; one pass starts from what is worn, another from
nothing. Then several characters change at once: someone takes the best pieces whoever has them, or wears another amount of energy, and the rest are fitted to that.
It ends when no such change helps or the time is up. The best team so far is checked in 300 fights and shown at once, so stopping loses nothing.

**Why several at once.** Measured on 2026-12-29, the present sets, made-up inventories of 250 good pieces, 1,000 fights each. Mizuki is a rotation with `burst?` and loops
(`crates/pronoia/tests/mizuki-loops.txt`); the second one has Elegy for the End instead of Favonius for Anastasya, so energy is short.

| Rotation, inventory | One by one | Several at once |
| --- | ---: | ---: |
| Mizuki, 1–5 | 148,228; 142,632; 149,722; 148,852; 147,400 | 148,228; 146,657; 151,388; 149,318; 147,265 |
| Mizuki without Favonius, 1–2 | 171,588; 166,295 | 173,674; 171,056 |
| Mitya, 1 | 99,801 | 99,363 |
| user, 1 | 260,774 | 264,011 |

The two losses come from choosing on 24 fights; the numbers are from before the page began to keep the best by 300 fights. For Mizuki 1–3 about a dozen climbs from random
builds found nothing better. With four threads it took 10–50 s instead of 2–8 s.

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

## With the HP of the enemy

If the enemy has HP ([v1.md](v1.md#the-hp-of-the-enemy)), a record keeps every answer to "is the enemy below 30 %" as it was: with other stats
the threshold stays at the same hit. For builds up to 12 % weaker this was wrong by 0.005 % at most.

## Not possible

- **Energy from HP lost by the enemy** is forbidden in the journal: it depends on damage. Our conditions do not have it.
