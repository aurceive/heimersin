# Nefer

Where her frames and mechanics come from, where the sources differ and what nobody has measured. The kit is
`crates/ananke/src/sim/kits/nefer.rs`.

## Sources

- **Frames:** the [sheet](https://docs.google.com/spreadsheets/d/1JMqNGKIXK8KM_rpP3eu8lYFnjYbIuX45f_QqxSBsTYY) counted by caramielle from a
  [recording](https://youtu.be/QeYtpxgiZeo); the swap after a Phantasm Performance is from the
  [sheet](https://docs.google.com/spreadsheets/d/1VpqRMv7FHPayKm9PBbazJs6gL2pr4Ka2F-EI0VgkpDQ) by nekorul with its [recording](https://youtu.be/rPlOnZsbiu8).
- **Mechanics:** the open pull request [genshinsim/gcsim#3285](https://github.com/genshinsim/gcsim/pull/3285) and the notes of its author, made in the game.
- **Multipliers:** Stellar Optimizer. Its frames are marked there as estimates and are not used.

## Frames

"Seen" is counted in a sheet, "PR" is taken from the pull request, "inferred" is ours.

| What | Frames | From |
| --- | --- | --- |
| Windup of a charged attack | 20; none after a normal attack, a charged attack or the burst, whose own frames count it | seen |
| Charged attack, after the windup | hit 24; normal 29, charged 48, walk 71, swap 28 | seen |
| Charged attack → skill, burst, dash, jump | 48 | inferred from charged → charged |
| Phantasm Performance, after the windup | dew 9; hits 10, 25, 33, 57, 57; normal 69, charged 65, walk 105 | seen |
| Phantasm → swap | 68 | seen (second sheet); on the recordings of the user the icons are grey for 74 to 76 frames in five of six, hitlag included, and for 60 in one, why is not known. This is the lock of the game, not the moment of a key press |
| Phantasm → burst, dash, jump | 10, right after her first hit | PR; the user also knows from play that the burst cuts it as a dash does |
| Phantasm → skill | 105, the whole animation | the user's play (2027-01-02): the skill does nothing until the animation is over, but it works after a dash that cuts it. The exact frame is inferred: the animation is taken as the 105 of the walk |
| Skill | hit 24, cooldown 22; normal 26, burst 26, dash 37, jump 38, walk 34, swap 24 | seen |
| Burst | hits 101 and 145, energy 7; swap 118 and everything else about 119 | seen |

The second hit of the burst therefore lands 27 frames after the earliest swap.

A Performance that is cut before frame 25 loses her own second hit; the shades finish theirs.

## Where this differs from the pull request

| What | Here | PR | Why |
| --- | --- | --- | --- |
| Phantasm → swap | 68 | 10 | On the second recording the party icons stay grey for 68 frames. In the first sheet the cell says 0, as do the cells it has not filled |
| Hits of the shades | 25, 33, 57 | 29, 37, 61 | The present sheet |
| Phantasm → skill | 105 | 10 without slithering, 106 after it | The user cannot cut it with the skill in the game |
| Phantasm → charged attack | 65 | 65 and a windup of 20 | The 65 already counts the windup |
| Charged attack after the skill or a dash | with the windup | without, for a plain one | The present sheet |
| Skill → burst | 26 | 38 | The present sheet |
| A4 while slithering | 0.5 to 0.75 of the usual speed, also after the usual gathering | 0 to 0.5 | Measured, see below |

## Waiting for dew

`hCA` in the short notation is `charge[hold=150]`; another length is written `CA[hold=N]`. Without dew in the Shadow Dance she slithers for up to N frames, 150 at most, and performs as soon as a
dew comes. Slithering takes 18.15 stamina a second and picks up Seeds of Deceit. With dew at once it is the same as `charge`.

**A4 gathers dew by itself, next to the usual gathering.** It works while she slithers in the Shadow Dance without dew, for 5 s after a Lunar-Bloom of the party. Its speed is
half that of the usual gathering, plus 10 % of that for every 100 of Elemental Mastery above 500, 50 % at most: 0.5 to 0.75. Both fill the same dew. The usual
gathering, one dew in 146 frames, lasts 149 frames after a Lunar-Bloom; after that A4 goes on alone.

**Measured** on four recordings of the user (2026-12-31, 60 frames a second, Nefer C0), by the height of the filled part of the moon in the dew bar. The third and
the fourth show Elemental Mastery:

| Gathering | Speed on the first two | Mastery 914 | Mastery 361 |
| --- | --- | --- | --- |
| Usual | 1 (6.0 to 6.2 frames for a row of pixels) | 1 (6.0 to 6.2) | 1 (6.1) |
| A4 alone, after the usual one was over | 0.70 to 0.71, mastery not shown | 0.70; the formula gives 0.707 | 0.50 (12.3); the formula gives 0.5 |
| Both | 1.7 to 1.8 | 1.67 to 1.68 at 874; the formula gives 1.69 | 1.49 to 1.51 at 291 to 321; the formula gives 1.5 |

- **They add up,** and A4 works without the usual gathering.
- **It stops 5 s after the Lunar-Bloom** although she slithers on.
- **It is not limited to half a dew:** from one Lunar-Bloom it gave about 0.9 of a dew over two slithers, so with the usual gathering she performed twice.
- **The pull request does not fit:** it gives 0.41 at a mastery of 914 and nothing at 361. Neither does a base speed of 1, as the text of the talent can be read: 1.41 and 1.
- **Not measured:** the limit at a mastery of 1000. Whether it grows evenly, as here, or by whole hundreds cannot be told at 914: 0.707 or 0.70.

## Seeds of Deceit

For 15 s after the skill Dendro Cores become seeds. A seed lives 12 s. Seeds and cores share five places, and the oldest goes. So with Nilou no Bountiful Core
appears in those 15 s.

## Not measured

- Every action after a Phantasm Performance except the three in the table and the swap: the sheet has no numbers for them.
- The exact frame of Phantasm → skill. None of the four recordings has the skill right after a Performance. One would settle it: 60 frames a second, a charge of the
  skill ready, and the skill pressed again and again from the start of the Performance until it comes out.
- Radii: estimates.
