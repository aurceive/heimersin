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
| Phantasm → swap | 68 | seen (second sheet) |
| Phantasm → skill, burst, dash, jump | 10, right after her first hit | PR; the user also knows from play that the burst cuts it as a dash does |
| Skill | hit 24, cooldown 22; normal 26, burst 26, dash 37, jump 38, walk 34, swap 24 | seen |
| Burst | hits 101 and 145, energy 7; swap 118 and everything else about 119 | seen |

The second hit of the burst therefore lands 27 frames after the earliest swap.

A Performance that is cut before frame 25 loses her own second hit; the shades finish theirs.

## Where this differs from the pull request

| What | Here | PR | Why |
| --- | --- | --- | --- |
| Phantasm → swap | 68 | 10 | On the second recording the party icons stay grey for 68 frames. In the first sheet the cell says 0, as do the cells it has not filled |
| Hits of the shades | 25, 33, 57 | 29, 37, 61 | The present sheet |
| Phantasm → charged attack | 65 | 65 and a windup of 20 | The 65 already counts the windup |
| Charged attack after the skill or a dash | with the windup | without, for a plain one | The present sheet |
| Skill → burst | 26 | 38 | The present sheet |

## Waiting for dew

`charge[hold=N]`, `CA[hold=N]` in the short notation, without dew in the Shadow Dance slithers for up to N frames, 150 at most, and performs as soon as a
dew comes. Slithering takes 18.15 stamina a second and picks up Seeds of Deceit. With dew at once it is the same as `charge`.

**A4 is in doubt.** For 5 s after a Lunar-Bloom of the party slithering gathers dew faster. By the pull request, and here, the addition is 10 % for every 100 of
Elemental Mastery above 500, 50 % at most, and nothing at 500 or less. The text of the talent speaks of additional dew that Elemental Mastery strengthens, and another
implementation reads it as double speed that grows to 2.5 times. **A recording settles it:** slither with a known Elemental Mastery right
after a Lunar-Bloom and count the frames of one dew. It takes 146 without A4; with a mastery of 1000 it is about 97 by our reading and about 58 by the other.

## Seeds of Deceit

For 15 s after the skill Dendro Cores become seeds. A seed lives 12 s. Seeds and cores share five places, and the oldest goes. So with Nilou no Bountiful Core
appears in those 15 s.

## Not measured

- Every action after a Phantasm Performance except the three in the table and the swap: the sheet marks them "x".
- Radii: estimates.
