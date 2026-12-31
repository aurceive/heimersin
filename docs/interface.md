# The interface next to other programs

The model for the look and the set of pages is Stellar Optimizer ([pages.md](pages.md)). What it has, page by page: [stellar-pages.md](stellar-pages.md).
Its screens were gone through on 2026-12-26 and 2026-12-27, and everything suitable was carried over; the full list with what was done about each point is
[in the archive](archive/interface-2026-12-27.md). Genshin Optimizer was not studied separately: Stellar grew out of it.

**Code and pictures.** Stellar is AGPL-3.0, so we take layout, sizes and behavior and write our own code. Icons are drawn anew. Pictures of the game come from open sources by `tools/images.py`, not
from Stellar.

## Where we differ on purpose

| Ours | Why |
| --- | --- |
| A shared base of rotations, reachable from a character and a team | it is the product ([product.md](product.md)); others have none |
| Every number of damage is played in 300 fights, not taken from one fight with expected values | rare failures of energy are seen |
| "Mine / All" in lists, and how many characters of a team you have | the catalog is one for everybody |
| Crit value beside the value of rolls; the list is ordered by it | players compare artifacts by it |
| On a replacement every card shows how the stats change | fewer steps to compare |
| Descriptions of weapon passives and set bonuses are a link to gi.yatta.moe | they are texts of the game and do not belong in an open repository |
| The timeline shows one round under a strip of the whole fight, not one long line | every block stays readable, and rounds played differently are marked |
| Bonuses on the timeline stand by who gives them, with their share of the damage; the height is the amount, not a number of stacks | they show when a bonus is full and what it is worth |

Stats in the window of a character and in a build are shown without passives and four-piece bonuses.

## What we do not take, and why

- **Manual switches of bonuses, reactions and stacks, Enemy, Extra buffs:** the simulator counts all this, and the conditions of the Base are the same for all.
- **Minimum energy recharge and lower limits of stats, a calculator of energy:** energy is a part of every fight.
- **Frame data, Add attacks, typing in ready stats:** our numbers come from the simulator, there is nowhere to put them.
- **Theoretical rolls by sliders, a random artifact:** free rolls do the first, an inventory does not need the second.
- **Playing the timeline in real time, full screen, names of stacks on it:** a moving line shows neither the game nor its sound, and the timeline has the full width already. Named stacks need
  work in about 29 characters and a dozen weapons; the height of the bar shows when the bonus is full. The user agreed on 2026-12-30. Return to playing if users ask for practice.
- **The number of threads, CPU or GPU:** the page decides.
- **Reviews, a list of versions, support of the author, format documentation:** they belong to their site.
- **The archive, resin, server time, experience books:** reference pages do not help to build teams.
- **Several inventories:** one and a backup are enough.
- **Reading artifacts from screenshots:** it needs a large library, and scanners and import by UID do the same.

## How two estimates are made

- **A "good piece"** for comparison: the same set and main stat, +20, eight average rolls in the four most useful stats (3, 3, 1, 1).
- **A piece that is not leveled** counts as its average: the remaining upgrades are spread equally over its lines, a line that is not open yet is not counted.

## User tasks compared

Measured on 2026-12-28 at 1440×900 with a mouse, on the site built from `ba498e2` and on Stellar
Optimizer 1.126.2, run from source. Both had the same made-up inventory: 23 characters, 37 weapons,
260 artifacts. The team was Flins C0, Ineffa C1, Columbina C0, Sucrose C2. The tasks are those of
[scenarios.md](scenarios.md). "Read" means the controls were seen but the task was not clicked to the end.

| # | Task | heimersin | Stellar |
|---|---|---|---|
| 1 | Load an inventory file | 4: Settings, Import, choose the file, Save | not measured (Settings, Database, Upload, file or paste, Update database) |
| 2 | Make a team of four owned characters | 7: My teams, Build from scratch, four characters, Done | 7: Teams, Create team, four characters, Done |
| 3 | See team DPS with a ready rotation | 2: Rotation, a rotation from the Base | 3: Team optimize, a template, Use this rotation |
| 4 | See team DPS with **your own** gear | 2: the same as task 3, the gear worn in the inventory is used (was 11) | 3: the same as task 3, equipped gear is used |
| 5 | Pick the best artifacts and put them on | 4: More, Pick my artifacts, Pick, Put into the team | 3: Optimize gear, Start, Equip |
| 6 | Change a character's weapon | 2: the weapon, the new one (read after the first) | 3: the character's tab, the weapon, the new one (read after the second) |
| 7 | Show artifacts of one set | 2: Set, the set | 2: the set field, the set (read) |
| 8 | Narrow them by main stat | 2: Filters, the stat (read after the first) | 3: Filters, Main stats, the stat (read after the first) |
| 9 | Share a team | 2: the link button, Copy a link to the team | 2: Export team, Copy to clipboard |
| 10 | Find the best known team with a character | 3: Base, Characters in the team, the character | no rotation base |

Task 4 was counted again after own gear became the default.

- **Slower here:** one artifact search took about 92 s against 5.6 s. The engines and conditions
  differ, so this is a rough guide, and #51 has changed the search since: measure again.
- **Less visible here:** the result of that search shows one character at a time, Stellar shows all four
  with gear and roll quality.
- **Less usable here then:** 18 of the 23 owned characters were offered for a team, and the search knew
  7 of the 37 weapons. Most characters and weapons have been added to the simulator since: measure again.
- **Better here:** a ready rotation is one action shorter, and the Base has no counterpart.
