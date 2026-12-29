# What one rotation is

The definition the whole project counts by. The measurements that led to it: [theory-tests.md](theory-tests.md), «Проверка определения ротации».

**The word has two meanings.** "The rotation" of a team is the program of all its actions. "One rotation" is a part of the fight, of which there are
six. This document is about the second; where they could be confused, the part is called a **round**.

## Definition

A fight is a sequence of performed actions. Skipped actions do not count.

1. **A cast** is a performed skill or burst. A cast that happens by itself counts too, such as Danica's skill when she comes on the field.
2. **A turn** is everything a character does on the field from swap to swap.
3. **One round** is the shortest row of whole turns in which every character of the team has made at least one cast. The next round starts with the next turn.

**One character alone** never swaps, so the round is from cast to cast: the shortest row of actions that had both the skill and the burst. The next starts with the next
cast. A skill alone is not enough: the round would be shorter than the cooldown of the burst, and the energy of the start would last for the whole fight.

**The count is unambiguous.** Every round closes as early as possible, so no other division gives more of them; and only actions count, so loops, functions and
conditions of the program do not matter.

## Equal rounds

Decided by the user on 2026-12-26. A program is six records of a round, one record is exactly one round.

- **The second to the sixth are the same letter by letter.** The first may differ: in it the energy is full and nothing is active yet.
- **What is played may still differ,** because actions "if ready" look at the fight: `burst?` is a burst if it is ready, `skill?` a skill if it is ready.
- **Why:** such a rotation is easier to write down and to play, and "if ready" covers most of what different rounds were for.
- **If one record closes two rounds,** the program would end on the third record, and it does not count as a rotation.

## The end of a fight

**The last round lasts as long as the second, the third, the fourth or the fifth** in the same fight, to a frame, whichever gives the most DPS. The end of the fifth plus this length is the end.

- **Which of the four** is chosen once for a rotation with its build, by the mean over all fights: "as long as round three", not "as long as the luckiest round of this fight".
- **The actions ended earlier:** the fight waits, hits continue to land.
- **The actions go on longer:** the damage after the end does not count.
- **With random energy** every fight has its own length. A fight that stopped without energy counts whole.
- **The result is DPS:** the damage divided by the length.

### Why the best one, and what it costs

Decided by the user on 2026-12-29. Before that it was the mean of the second to the fifth.

- **The mean could be shorter than any usual round.** Neuvillette's second round lasts 14 s and the others 26 s; the mean of 23 s cut the last one short and gave 0.9 % too much.
- **Chosen in every fight apart, it would pay for luck.** The delays make equal rounds differ by a few frames, and the best of four is always a little lucky: +0.1 to +0.2 % for almost every rotation of the base.
  Chosen once for all fights, it changes nothing where the rounds are equal (within 0.03 %).
- **It can still be gamed a little.** If "burst if ready" makes one round shorter than the rest, the last one is cut at that length after its strongest part. Of the 54 rotations of the base this gives Arlecchino 1.6 %,
  a former one of Flins 1.2 % and Nilou 0.7 % over the old rule, the others 0.5 % at most. Searches of 45 s under the new rule found at most 1.9 %, and for Nilou one that is 0.3 % worse by the old rule and 0.2 % better by the new one.
  The old rule was gamed too: a search under it made one round of 15 s among rounds of 25 s for 0.5 %.
- **What bounds it:** the second to the sixth are the same letter by letter, so nothing can be saved up for the end; only actions "if ready" make rounds differ, and only one round of six is cut.

Measured on 2026-12-29 on 300 rolls: the base with the enemy of level 100, the searches with level 105.

Comparisons with gcsim use `score -notail`: both end with the last action, because gcsim has no such rule. The proofs (`prove`) and `score -hits` still
use an older rule: count the hits of the last actions, 2 s at most.

## Why a cast of everyone

- **It agrees with authors.** On 2 123 configs of the KQM database whose number of rounds the author wrote down, the count is the same in 90.3 %. In most of the rest the author calls two full
  rounds of 12–14 s one rotation.
- **It is decided at once.** Rules like "every ability used three times or more" err less, but need the whole fight: one extra press changes the count.
- **It is hard to cheat with short rounds.** For user no rounds under 16 s worked at all, and the best length was the cooldown of the bursts. A team where everyone has a
  short skill should be checked again.

## Where it is in the code

- `crates/ananke/src/sim/rotation.rs`: the count of rounds and the end of the fight.
- `crates/pronoia/src/search/measure.rs`: the common measure of all search programs.
- `score -rot 6 config.txt`: the result of a given rotation.

**Not made:** the end of the fight in `exact`, which stops with an error. A fight where somebody never casts has no rounds at all.
