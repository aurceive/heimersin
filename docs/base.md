# The base of rotations

What is stored, how a number is checked and how the base is filled. What it is for: [product.md](product.md).

## In short

- **Two things are stored:** rotations and calculations. A team is the set of characters of its rotations and has no record of its own.
- **The program checks the conditions.** What does not fit them does not get in.
- **Every number can be repeated to the last bit.**
- **Now it holds** 29 teams, 58 rotations and 9 846 calculations: Nefer's 892, with Nahida or with Nilou, by engine version 9 (2027-01-02), the rest by version 6 (2026-12-29). Version 7 changed
  their numbers by chance only, see below, and versions 8 and 9 changed Nefer alone.
- **Numbers are not kept up to date** (2027-01-02). A calculation is true for the engine version and the conditions written in it. When the engine or a search changes, what is
  already in the base stays; nobody has to count it again. Nor does every team need every number: what is not counted says so on the page. A number known to be wrong is counted again or taken out.
- **It is a file of the project,** `base/base.json`; the site is built from it.

## Records

| Record | Fields |
| --- | --- |
| **Rotation** | id, team, author, day, characters by place, the text of six rounds |
| **Calculation** | id, rotation, energy (usual or none), gear, stats and constellations of the characters, engine and version, version of the game ([game-versions.md](game-versions.md)), DPS with its error, the worst fight, in how many fights all rounds came together, the exact bits of the number, who counted |

**One rotation, one record.** The id is made from the actions. Other spaces, short names, `attack:3` instead of three attacks or other
places of the characters give the same rotation, and it is not added twice. The first author stays.

**Places are stored all the same:** Anastasya's seals are written by the number of a place. In the id a seal is named by the character, so
moving characters does not change it.

**The Traveler** is `travelercryo` in the team, without a twin, and Aether or Lumine in the rotation and the gear.

**"Cannot be played" is an answer too:** the calculation is stored with a DPS of zero.

## Conditions

`base rules config.txt` says whether a config fits, and if not, why. The conditions are in [v1.md](v1.md), the check is
`crates/base/src/rules.rs`.

| What | How it must be |
| --- | --- |
| Levels, talents | 90, 90, 10/10/10 |
| Weapon | from the list of available ones, with its refinement; single ones once per team |
| Sets | 4, 2 + 2, 2 or nothing |
| Artifacts | KQMS: 20 free rolls within limits |
| Enemy, energy, rules of the fight | standard |
| Rotation | six rounds, the second to the sixth the same, one round per record |
| **Constellations** | any: another constellation is another level of the team, not a violation |

## Commands

The program is `target/release/base` (`cargo build --release -p base`).

| Command | What it does | When |
| --- | --- | --- |
| `base fill [-own] [folder …]` | collects rotations from `rotations`, counts them and their rankings; what is recorded is kept. `-own`: without rankings | a new team or rotation |
| `base more [team …]` | tries the gear that the best build of each team has not been tried with, one change at a time | ananke has learned a weapon or a set |
| `base trials [-new] [-short] [team …]` | counts the [trials](#trials); `-new` leaves out teams that have them | a new team |
| `base pulls [-new] [team …]` | counts the [pulls](#pulls); `-new` as above | a new team, after `base trials` |
| `base raises [-new] [team …]` | counts what [levels and artifacts](#levels-and-artifacts) are worth; `-new` as above | a new team, after `base trials` |
| `base best team [-dry]` | prints the config of the best calculation of a team; `-dry`: without energy | |
| `base recount [team …]` | counts the records of older engine versions again with the same builds | only when asked for |
| `base merge` | repeats what was counted on the local page (`base/added.json`) and moves it to the base | |
| `base check` | repeats everything and compares the bits | |
| `base rules config.txt …` | checks conditions | |

**A team is named** by the keys of its characters in alphabetical order with a dash between them, such as `anastasya-danica-odette-yaemiko`. Only `base fill` takes the names of folders.

A new folder in `rotations` must be added to `TEAMS` in `crates/base/src/bin/base.rs`, and `DAY` there is the day its rotations get.

**The engine version.** `ananke::VERSION` goes up when the same rotation with the same build gives another number. The test
`numbers_repeat` repeats two calculations of every team and fails when that happens unnoticed. Calculations of an earlier version are
played too, and the test prints those that are more than five errors away, but it does not fail: nobody has to count them again.

**Version 7 (2026-12-30).** The random delays go by the character's name and not by the slot in the team. Before, a team in another
order was played on other delays, and its DPS moved by up to 0.6 %. The rules of the fight are the same, so the numbers of version 6 are
as true as before, but they do not repeat to the last bit.

## "Calculate more" on the page

The Calculations tab counts missing builds in the browser, on all cores but two and ten at most.

- **Order:** single changes from the best build, weapons before sets. Then combinations of what alone lost
  no more than 3 % to the best (`crates/base/src/plan.rs`).
- **Stats are picked anew for every build** and kept only if they are better on the check rolls.
- **On the site** the results stay in that browser. **In the local app** the server checks the rotation, conditions, id, bits and version and
  writes to `base/added.json`.

## Trials

What a team would do outside the conditions above, in `base/trials.json`. The DPS of a team, the lists of teams and the rankings of sets do not know about them, or
teams could not be compared: one would have a five-star weapon and another would not.

- **Weapons:** everything of the character's class that ananke plays and the Base does not rank. Four and five stars at R1 and R5, three stars at R5. The stats of the whole team are fitted
  again, as in the ranking.
- **Main stats:** other sands, goblets and circlets in the best build, with this character's substats fitted to each choice. Every stat is tried alone, then the three best of each artifact
  together. Eight are kept. They are found on 32 rolls, so the order of rows a few tenths of a percent apart means little.
- **Around what:** the best build of the team at the baseline, with usual energy, in its rotation. Each weapon is then played with the other known rotations of the team too, with the same stats, and the page shows the best;
  no new rotation is searched for. A rotation more than 4 % behind on 32 rolls is not played on all of them.
- **By the same measure,** so a row can be compared with the calculations: 300 check rolls, the delay, the level 105 enemy. The number of `tools/ranking`, which follows gcsim without the delay,
  is another.
- **Time:** two to nine minutes for a team on four threads (2027-01-02). Teams whose fights depend on their stats all the time, as with Hu Tao or Furina, would take an hour. For them `-short`
  fits only the character who changes the weapon, and the whole team for the ten best weapons and for those that look broken. The rest are marked `alone` and may be worth a little more.

Twenty-one of the 29 teams have them; the page says so for the others.

The code is `crates/base/src/trials.rs`. The trials keep the build they were counted around and its DPS, and stay when the team gets a better one.

## Pulls

What one to six five-star copies give a team, in `base/pulls.json`; counted by `base pulls` after the trials and from the same build. Apart from the DPS of the team, as the trials are.

- **Alone:** every constellation of every five-star character, with all before it. Five-star weapons at R1 and R5 come from the trials. The stats of the whole team are fitted again.
- **Together:** the product of the separate gains picks three sets for each number of copies, and these are played. A pair that is worth much only together can be missed.
- **Rotation:** every build tries the known rotations of the team. For the best set of each number of copies a new one is searched for 12 seconds (`suit` in `crates/pronoia/src/search/steady.rs`). Another rotation takes the place of the usual one only when it gives 1 % more.
- **Missing:** constellations ananke refuses are listed in `lacking`, and the page names them.
- **Time:** about three minutes for a team on four threads.

Thirteen teams have them. The code is `crates/base/src/pulls.rs`.

## Levels and artifacts

What talents, levels and artifacts are worth, in `base/raises.json`; counted by `base raises` after the trials and from the same build, with one thing changed and the other stats as they are.

- **Talents** at 1, 6, 8 and 9 instead of 10, each alone. **Levels** of the character at 70, 80, 95 and 100, of the weapon at 70 and 80.
- **One more average roll** of every substat but flat HP, ATK and DEF.
- **Artifacts:** casual, good and great ones, 10, 20 and 30 free rolls, as in an own team. Five rolls at a time go where they add the most on 32 rolls of chance; also with 5 and 10 rolls of energy recharge placed first.
- **Zero** means that the rotation cannot be played, such as when a low talent gives too little energy.

Three teams have them. The code is `crates/base/src/raises.rs`.

## Not made

- Publishing by users: the base grows only through the project.
