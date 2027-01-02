# Adding a character, a weapon or a set

The order of work and the rules. What differs from gcsim and why: [registry.md](registry.md); how a character works in
the game: [characters](characters/README.md).

## Order

1. **Sources.** The original [gcsim](https://github.com/genshinsim/gcsim) at commit `f9fe5f2da083` if it has the character; Stellar Optimizer if it does
   not. Take facts (frames, multipliers), not code.
2. **Tables.** They are generated, not written:

   | What | Command |
   | --- | --- |
   | Multipliers of talents | `python tools/gcsim/gen_tables.py <gcsim> <name>` |
   | ICD groups | `tools/gcsim/gen_gcsim.py` |
   | Plunges after the jump of Xianyun | `tools/gcsim/gen_falls.py` |
   | A character that gcsim lacks: base stats and multipliers | `python tools/stellar/add_character.py <stellar-optimizer> <Name>` |

3. **The kit** in `crates/ananke/src/sim/kits`, its name in `CHARACTERS` of `kits/mod.rs`; a weapon or a set in the files next to it.
4. **The comparison** (below) and a record in the registry: [ported.md](characters/ported.md) if everything matches, [registry.md](registry.md) if
   the difference is ours on purpose.
5. **The search:** the actions of the character in `moves` of `crates/pronoia/src/search/acts.rs`. If gcsim has no measured frames of a step after a normal attack,
   add the character to `walks`: otherwise the search uses a move that the game does not have.
6. **Weapons and sets for the base:** `WEAPONS` and `SETS` in `crates/pronoia/src/gear.rs`, with the source and the refinement
   ([v1.md](v1.md)). Then `base more`.
7. **The page** shows everything from `crates/base/data/catalog.json`. For something new there run `tools/images.py`, `stats.py`, `enka.py`
   and `released.py`.
8. **A team:** a config in `rotations/<name>/best.txt`, the name in `TEAMS` of `crates/base/src/bin/base.rs`, then `base fill <name>`.

If the game itself changed a character, a weapon or a set, follow [game-versions.md](game-versions.md#when-the-game-changes). If the numbers of an existing calculation changed for another reason, raise `ananke::VERSION`; the base is not counted again for that ([base.md](base.md)). A new character alone does not change them.

## Rules for the code

The fight must also work as a formula of the build ([journal.md](journal.md)), so:

1. **Keep everything calculated from stats as `Num`.** The compiler will not let you forget.
2. **Write a limit with `min` and `max`, not with `if`:** then it stays in the formula and does not become a guard.
3. **`pin()`** when the course of the fight depends on the number. **`val()`** only for output and for what does not touch damage, such as shields.
4. **Rounding that decides the course:** `num::round` and `num::floor`, not `pin()`: the formula holds while the integer is the same.

## Comparison

- **With gcsim, hit by hit:** `tools/gcsim/upstream/compare.py`; how to build the reference is at its top. References for the tests are written by
  `tools/gcsim/upstream/make.sh` into `crates/ananke/tests/upstream`. Play every action at least once, with several values of chance.
- **With the formula:** `journal config.txt -near`. "НЕ СОВПАЛО" must be 0. If the fight depends on HP (Furina, Hu Tao), random builds almost always take
  another course and there is nothing to check: run `-close` too.
- **Without gcsim** there is nothing to compare with. Write in the registry where the numbers are from and which frames are estimates.
