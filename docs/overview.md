# Overview

The state of the project on 2026-12-29: what exists, how solid it is, what is missing. The numbers of rotations are in
the [base](base.md), plans in [backlog.md](backlog.md). The criticism written on 2026-12-22, with its measurements, is
in the [archive](archive/overview-2026-12-22.md).

## What exists

| Part | State |
| --- | --- |
| **Site** | The Base, own teams, inventory, artifact picking and rotation search, all calculated in the browser ([site.md](site.md)) |
| **Base** | 28 teams, 55 rotations, 9 303 calculations by engine versions 6 and 8 ([base.md](base.md)) |
| **ananke** | 131 characters, 253 weapons and 34 sets with their four-piece bonus ([architecture.md](architecture.md)) |
| **Damage formula** | Made from the fight itself and equal to it to the last bit ([journal.md](journal.md)) |
| **Rotation search** | From nothing in a minute, the same code on the site ([search/solve.md](search/solve.md)) |
| **Proof** | The best rotation is proven for one pair without reactions ([proof/proof.md](proof/proof.md)) |

Not made: sign-in and publishing by users, proof for large teams, conditions of private teams.

## How solid it is

**Checked independently**

- Fights of ported characters match the original gcsim hit by hit. Kachina, Nefer, Vesna and Lohen are not in gcsim, and it
  treats Mitya differently from the game: they have no such reference ([characters/ported.md](characters/ported.md)).
- The formula and the browser module give the same numbers as the ordinary fight.
- Every number of the base can be repeated to the last bit.

**The best found, not proven**

- Every rotation and build of the base. Two runs of the search from nothing differ by 1–3 %.
- Weapons and sets were mostly tried one at a time, with the rotation staying the same.
- On the pair with a known answer the search from nothing stopped 2.5 % below it. For large teams the gap is unknown.

**Known to differ from the game**

- The whole list is in [registry.md](registry.md): one enemy that never dies and never attacks, particles always caught
  after the same time, animation frames measured by other people.
- The random delay of 0–10 frames before every action is a choice, not a measurement of a real player
  ([search/lag.md](search/lag.md)).

## Weak places

1. **The search finds mistakes of the model first.** An animation that is too short or a status that lasts too long turns into a
   record. A repeated fast trick in a new best rotation is a reason to check it in the game.
2. **Rotations are not always clean.** Actions that only fill a wait stay in them. Stellar Optimizer is still better here
   ([backlog.md](backlog.md), И7).
3. **The files in `rotations` can be behind the base.** "Calculate more" improves builds in the base only.
4. **The earlier searches still lie in the code.** `wide`, `rounds`, `construct`, `seqsearch` and others do not keep rounds
   equal; they are used for studies only ([tools](../tools/README.md)).
