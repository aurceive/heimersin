# A rotation from nothing in a minute

How the search for a rotation works now. The program is `solve`, together with artifacts `tools/search/pair.py`; the same code runs on the site
([browser.md](../browser.md)). The measurements behind it: [solve-tests.md](solve-tests.md). The earlier way: [wide.md](wide.md).

- **It needs no example,** only a build of the squad.
- **A minute gave 99.4 % of the known record on average** over six squads, the worst of 12 runs 95.9 % (Mitya). Measured on 2026-12-25, before equal rounds.
- **It is a heuristic.** Runs differ by 1–3 %, and none proves anything. Several runs of a minute with different seeds are better than one long run.

## How it works

A rotation is six rounds, and the second to the sixth are the same ([rotation.md](../theory/rotation.md)). So an edit is one of three kinds: in all rounds, in all but the first, only in the first. Every character has two actions
"if ready": `burst?` and `skill?`. The other actions of a character are in `crates/pronoia/src/search/acts.rs`.

**The chief** (`search/chief.rs`) gives out tasks and keeps what was found. **The workers** (`search/worker.rs`) do them: one task, one thread, no shared memory, files or clock. So the program runs workers in its own threads
(`search/solve.rs`) and the page in the threads of the browser.

| Task | What it does |
| --- | --- |
| **Build** | a round for one order of supports from a few numbers: casts, the combo, the field time of the carry ([build-rotation.md](../theory/build-rotation.md)). Variants play half of the fight first, the best tenth plays all of it. The two best orders get short rounds too |
| **Climb** | edits of all rounds at once, without chance. An edit inserts, removes or replaces an action or moves a piece |
| **Descent** | the same and edits of the first round, on four rolls of energy and delays |
| **Shake** | a few random edits, a short descent, pieces taken from other finds; if it came close, a full descent |
| **Check, cleaning** | rare failures among 1 000 rolls, useless actions, the result on 300 rolls |

**Who gets the time:**

1. The first third goes to the starts: one climb each, then up to six for the better ones.
2. Then the best rotations in pieces of 7 s: six at first, one at the end. Several threads work on the same one with different edits and rolls.
3. Whoever reached a peak gets shakes.

**Luck must be confirmed.** The best of fifteen hundred edits on four fights is often just lucky. So an edit is accepted only if it is also better on 48 other rolls by more than its error.

**A program with fewer than six rounds is worth nothing.** Without this rule cleaning removed an action that a round needed, and the short fight looked better.

## Why it works

**An edit of one round often does not pay, the same edit in all rounds does.** If the carry ends one round 20 frames earlier, the saved time goes to waiting for a cooldown in the next. All rounds have to become shorter. Earlier searches (`rounds`, `wide`) edited
rounds one by one and stopped there.

## Lessons

- **The search first finds the place where the data are more generous than the game.** It found "shot, step, shot" for Anastasya, where the step was never measured, and an early cancel of her fifth attack. A fast combo that repeats in a new record is a reason to check it in the
  game. The step after a normal attack is forbidden to characters for whom it was not measured (`acts::walks`); `-walk` brings it back.
- **A weapon with a random reset** (`sacrificialfragments`) deceives the part of the search that has no chance. Better not to start with it.
- **Trying likely edits first** is faster and ends on worse peaks, so the order is random.
- **The number of shakes matters, their kind does not.**

## What it does not do

- **Weapons and sets:** `pair.py` chooses artifacts, the rest is from the file. `roster` changes weapons and sets for a ready rotation ([journal.md](../journal.md)).
- **Two turns of a support in a start,** and short rounds for orders other than the two best.
- **Starts for unusual carries.** Mizuki does not attack in her dream, and the builder knows only combos of attacks.
- **Memory between runs:** every run builds the starts again, 6–12 s.

What is planned: [backlog.md](../backlog.md), "Pronoia".

## Commands

```sh
target/release/solve rotations/varka/best.txt -carry varka -s 60 -o out/varka
python tools/search/pair.py out rotations/mitya/base.txt -carry mitya -turns 3 -s 60
```

Only the build is taken from the file. `-seed` is another start of chance, `-from file` starts from a ready rotation, `-loud` reports every task.
