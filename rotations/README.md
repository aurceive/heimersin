# Rotations

Configs of gcsim: the build of a squad and its rotation, one line after `active` is one round. The numbers are in the first lines of each file: the DPS on 300 rolls and, if it was done,
the comparison with gcsim. Newer files have no such lines, their numbers are in the base.

**The base can be ahead.** These files are the start; "Calculate more" and `base more` find better gear and write it to the [base](../docs/base.md) only. `base best anastasya-danica-odette-yaemiko` prints the config of
the best calculation ([docs/base.md](../docs/base.md) says how squads are named).

How the squads play: [docs/squads.md](../docs/squads.md). How to look for new ones: [docs/search/solve.md](../docs/search/solve.md).

| File in a folder | What it is |
| --- | --- |
| `best.txt` | the best found pair of a rotation and a build in the usual conditions |
| `no-energy.txt` | the same without energy: empty at the start, nothing from enemies ([no-energy.md](../docs/search/no-energy.md)) |
| `base.txt` | the build the search started from. For user, Varka and Flins it is in `crates/ananke/tests/fight` |
| `history` | former records; the first lines of each say what changed since |

There are 29 folders for 28 squads: [mitya](mitya) and [valeriy](valeriy) are one squad on two levels, with Valeriy C0 and C6.
The names of the folders are used only by `base fill`. The proven pair Prune + Sucrose is beside its prices, in [tools/proof](../tools/proof).

## Names in `history`

Do not compare their numbers with new ones: the conditions were different.

| Name | What it is |
| --- | --- |
| `no-lag*.txt` | before the random delay (2026-12-25). With the delay they lose 11 to 39 % |
| `2026-12-25*.txt` | before 26 December. For user with the frames of Anastasya from gcsim, for Varka and Flins with talents of level 9 |
| `2026-12-26-uneven*.txt` | with different rounds, before the rule of equal ones ([rotation.md](../docs/theory/rotation.md)) |
| `2026-12-26-second*.txt` | a second rotation found from nothing, weaker than the best |
| `2026-12-26-version-3*.txt` | found before the correction of Mizuki and Mitya; the numbers are by the corrected simulator |
| `2026-12-27-version-4*.txt` | by the former numbers of Sandrone and Alyosha ([Г16](../docs/characters/ported.md)) |
| `2026-12-26-roster.txt` | Mizuki before the new rule of the end of a fight |
| other `2026-12-26*.txt` | the same rotation with the gear before the roster |

## Only for user

| Folder | What it is |
| --- | --- |
| [history](user/history) | former best ones, the measure is checked by them: `t1` → `free` → `robust` → `fixed` → `er` → `rounds` → `early-n5`. In them the fifth attack of Anastasya is cancelled earlier than the game allows. `walk` and `blind` have a step after a shot, which does not work in the game |
| [pieces](user/pieces) | pieces: `hand` by hand, `short` and `search` chosen by the search, `carry` and `exits` for checking the laws |
| [space](user/space) | small spaces of rotations for the program `space` |
