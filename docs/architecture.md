# How the engines are built

The task is in [v1.md](v1.md), the state in [overview.md](overview.md). Why it is built this way:
[architecture-options.md](architecture-options.md). The first plan with all details: [archive/architecture.md](archive/architecture.md).

## Parts

| Crate | Gets | Gives |
| --- | --- | --- |
| **ananke** | a gcsim config: team, rotation, conditions | the fight hit by hit |
| **ananke-journal** | the same | the same, and the damage as a formula of the stats ([journal.md](journal.md)) |
| **pronoia** | a team and the rules of its build | the best found rotation, artifacts, weapons and sets |
| **base** | rotations and builds | checked records of the [base](base.md) |
| **app**, **web** | | the page, the local server, the browser module ([site.md](site.md), [app.md](app.md)) |

Everything about the fight lives in ananke, everything about trying variants in pronoia.

## ananke

**Language.** `src/gcsl` parses and runs the language of gcsim: lexer, tree, constant folding, bytecode and a virtual
machine. All 6 064 configs of the KQM base are parsed as in gcsim. One deliberate difference: an unclosed bracket is
an error.

**Stats.** `src/stats.rs` gives base stats equal to gcsim bit by bit. The data are exports: `data/gcsim-names.json` and
`data/gcsim-data.json`.

**Characters and gear.** `src/sim/kits` has a file per character, `src/sim/equip.rs` and `src/sim/weapons` the weapons and sets,
`src/sim/tables` the generated multipliers. How to add one: [porting.md](porting.md).

**The fight is data.** Everything postponed (tasks, subscriptions, modifiers, callbacks) is a function without captures and
its data. Therefore:

- a fight can be copied at any frame and played on as the original;
- equal states have an equal canonical form, which lets branches be merged;
- `Fight::to_boundary` goes to the edge of a frame, `frame` makes one, `run` plays to the end.

**Where actions come from:** the program of the config, a plan of pieces (`sim/pieces.rs`) or free choice (`sim/choose.rs`).

**Rounds** are counted by `sim/rotation.rs`; the definition is in [theory/rotation.md](theory/rotation.md).

**What ananke cannot do stops the fight with a message.** It never counts approximately in silence.

**Two modes.** To compare with gcsim it repeats gcsim. For everything else the rules of the game win where they are known
([registry.md](registry.md)).

## Chance

The search and the base use the **average over prepared rolls** (`pronoia`, `search/measure.rs`): each roll fixes the delay
before every action, the energy from the enemy and from attacks, and other random events. The search and the final
check use different rolls. 300 rolls give an error of about 0.05–0.2 %.

Critical hits are counted by their mean, and rolled only where an effect depends on them.

`exact` is another way: it walks through every branch and merges equal states. It does not finish a team fight with
the usual energy and does not know the delay, so it is only for checks without them.

## pronoia

| Place | What it does |
| --- | --- |
| `search/chief.rs`, `search/worker.rs` | the rotation search: the chief gives out tasks, workers play them ([search/solve.md](search/solve.md)) |
| `search/fit.rs`, `search/journal.rs` | artifact stats by the formula |
| `search/ranking.rs` | other weapons and sets |
| `search/steady.rs` | the rotation after a swap: kept, known or searched |
| `search/pick.rs` | artifacts from an inventory |
| `src/bin` | programs; the list is in [tools](../tools/README.md) |

The chief and the workers have no threads, files or clocks of their own. This is why the same code runs in the program
and in the browser.

## Checks

- `crates/ananke/tests/upstream`: characters and weapons against the original gcsim, every hit, energy change and HP.
- `crates/ananke/tests/fight`: older byte-by-byte logs.
- `crates/pronoia/tests/journal.rs`: the formula against new fights.
- `crates/base/tests`: two calculations of every team repeat to the last bit. If they do not, `ananke::VERSION` must go up.

## Why our own engine

Confirmed 2026-12-25. The search needs to continue a fight from any place, to copy it in microseconds, to play by the rules of
the game where gcsim differs, and to run in a browser. gcsim stays the reference. It is under AGPL-3.0: numbers
and rules of the mechanics are taken from it, code is neither copied nor translated.
