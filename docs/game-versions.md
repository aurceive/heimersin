# Versions of the game

How the project keeps apart three things that all sound like "a version". Asked for by the user and chosen on 2026-12-29.

| What | Belongs to | Example | Where |
| --- | --- | --- | --- |
| **Game version** | the game: what is true regardless of us | `7.3`, `7.4 v2` for the second build of a beta | one for the whole fight, `Game` in `crates/ananke/src/game.rs` |
| **Upgrade** | the game too, but both states exist at once: a character got it after their release, and a player opens it by a quest | Hexerei, Witch's Revelation | every character on their own, `UPGRADES` in the same file |
| **Engine version** | our program | `ananke::VERSION`, 6 | [base.md](base.md) |

Which one to change:

- the game changed a character, a weapon or a set → a new **game version**, the old numbers stay true for the old one;
- an old character got something new, and the player can have it or not → an **upgrade**;
- we read the same game better, or fixed an error → **engine version**, the old numbers were wrong.

## Upgrades

**Only what a character got after their release is an upgrade.** Hexerei of Durin, Varka, Nicole, Prune and Lohen is a part of their kit from the first
day. There is no other variant of them, so nothing turns it off, although the game puts a quest before it too.

| Key | Came in | Who got it later | Not made yet | Released with it |
| --- | --- | --- | --- | --- |
| `hexerei` | 6.2 | Klee, Venti, Mona, Fischl, Sucrose, Razor | Albedo | Durin, Varka, Nicole, Prune, Lohen |
| `revelation` | 6.7 | Yae Miko, Cyno, Wriothesley, Qiqi, Mizuki, Diona | Beidou | nobody |

- **In a config** a character is without an upgrade when their line says so: `mona char … +params=[hexerei=0]`. gcsim reads the same. Without
  the parameter the upgrade is on.
- **In a team** it is `off: ["hexerei"]` of the character.
- **On the page of an own team** there is one switch per upgrade, and it turns the upgrade on or off for everyone who got it later. A team without such
  characters has no switch. A character who joins later follows the team. Different states in one team come only from an imported config; the switch then
  shows how many have the upgrade.
- **In the base** everyone has every upgrade.
- **`hexerei=0` of those who were released with it** works only in ananke itself, for the comparison with gcsim. A team made from such a config, or saved
  with it, plays with Hexerei.
- Most of the gifts of Hexerei need two such characters on the team. If Sucrose is the only one, the switch changes nothing.

A new upgrade is a line in `UPGRADES` and a check of its parameter in the kits. The switch appears by itself.

## Game versions

- A fight is played by `CURRENT`, the newest released version, unless the config names another: `options game="7.4 v2";`. gcsim does not know this
  option, so it is written only when it is needed.
- `KNOWN` lists the versions whose data ananke has. Any other stops the fight.
- `CHANGES` lists what the versions changed: the key of a character, a weapon or a set, and the versions. What is not listed is the same in all of them.
- Every calculation of the base names its version (`game`). Those without the field are from 7.3.
- **A calculation goes out of date only if something of its own team changed.** After an update of Klee the numbers of teams without her stay in use.
  The others stay in the base and can still be repeated, but are not shown or compared with the new ones.

### When the game changes

1. Add the version to `KNOWN`: `Game::beta(7, 4, 2)` for a build of a beta, `Game::new(7, 4)` for a release. With a release raise `CURRENT`.
2. Add what changed to `CHANGES`; a new character gets `came`.
3. In the kit keep both numbers and ask which one is in force: `game::changed("danica", Game::beta(7, 4, 2), sim.game)`. A change that is not in `CHANGES`
   stops the program, so it cannot be forgotten.
4. `ananke::VERSION` stays: the old fights give the old numbers.

When a beta is released, the builds that no calculation uses can be removed together with their branches.

### Not made

- **Choosing the version on the page.** There is only one version so far. A config or a team file with a version keeps it.
- **Base stats that depend on the version.** They are read by the key of the character in `src/stats.rs`; make it with the first such change.
- **Counting the base again after a release** for the teams that changed: `base recount` repeats every calculation by its own version of the game.

## Why

2026-12-29. The user asked for a switch between variants of a character and for calculations "on version 7.4 v2", and then described it as a switch for the
team that turns an upgrade off for all its characters.

- **Two mechanisms, not one.** Hexerei and Witch's Revelation exist beside the state without them today, and a team can mix both. A build of a beta replaces
  the previous one for everybody. One list of versions per character would describe both badly.
- **Only later gifts.** At first the switch turned Hexerei off for everyone, and the example was Varka, Prune, Nicole and Durin. The user pointed out that
  for them it is innate. Who got it later is from the lists of changes of 6.2 and 6.7 on gi.yatta.moe: they name
  old characters beside the new ones.
- **State per character, switch per team.** The data can hold any mix, and the page asks one question.
- **The game version is apart from the engine version.** Otherwise every build of a beta would make 9 301 calculations out of date.
