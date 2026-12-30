# Nine kinds of knowledge

Read this when you write or move a document.

They differ in what makes a line out of date. Think of an oven: we want an oven, we chose a brick one with one door, we know how ovens are
built, we know the laws of heat, we read how hot this wood burns, we test-fire, we built the oven, it bakes
bread, and we remember why it has one door. The names are rare on purpose: as tags they do not collide
with the words of the code. The user calls them Интенция, Прохайресис, Органон, Номос, Эмпирика, Пейра, Эргон,
Карпос, Рацио.

| Kind | What it is | Goes out of date when |
| --- | --- | --- |
| **Intention** | what we want to make and what it should be like: goals and tasks | we want something else |
| **Prohairesis** | what we chose to reach a goal: a solution, a condition, a standard | a better way is found, or the goal changes |
| **Organon** | how to act: methods, pipeline, instructions, roles, design principles | a better way is found |
| **Nomos** | general statements about how things work: the laws of a rotation | an experiment refutes it |
| **Empirics** | what we found out about the world outside: frames, scalings, game mechanics, how other programs behave | a better source appears, or the game changes |
| **Peira** | our own experiments and measurements: what was run, under what conditions, what came out | the record never; its use ends when the engine or the conditions change |
| **Ergon** | what we made: the engines, the search, the site | we change it |
| **Karpos** | what our ergon produces for its user: rotations found, builds, the DPS of a team | the engine, the game data or the conditions change |
| **Rationale** | why a choice was made, what was considered and rejected | never: it is a dated record, a new choice adds a new one |

Where two kinds are easy to confuse:

- **Intention, ergon or karpos.** Intention is the oven we want, ergon the oven that stands, karpos the bread. "A site
  where people add their rotations" is intention; a rotation found and its DPS are karpos, not a goal.
- **Intention or prohairesis.** Ask "if we found a better way, would we give this up without wanting anything else?". If yes, it is
  prohairesis. "Rotations are not fragile" is intention, the random delay before every action is prohairesis. How important or
  how lasting the choice is does not matter: the standard for artifacts is prohairesis too.
- **Prohairesis or organon.** Prohairesis is about the thing we make, organon about how we work. "A list is a window of tiles" is
  prohairesis; "before making a feature, ask when a user needs it" is organon.
- **Prohairesis or ergon.** Chosen or already made: a decision exists before it is built and can be replaced while the old one still runs.
- **Prohairesis or rationale.** What was chosen, and why.
- **Nomos or organon.** Ask "is it true?" or "is it a good way?". "A burst in one round takes energy from
  the next" is nomos. "Choose the period first, then the casts" is organon.
- **Organon or ergon.** If it can be told without naming our program, it is organon. How `solve` divides its
  work is ergon.
- **Empirics or peira.** Empirics is about something that exists without us, peira about a run we set up
  in our own programs. A comparison with gcsim is peira; what it teaches about gcsim or the game is empirics.
- **Peira or karpos.** Karpos is the result someone uses, peira a run made to learn something. The speed and
  quality of a search are peira.
- **Peira or nomos.** The numbers are peira, the general conclusion from them is nomos.
- **Peira or rationale.** The numbers are peira, the choice made because of them is rationale.

**The version of the game is not the version of ananke.** The game itself has versions (7.4 v2), and empirics always speaks about one of
them: a new version of the game does not make the old line false, it stays true for its own. Empirics can also be corrected while the
game stays the same. The version of ananke belongs to ergon. Karpos depends on all of these.

Rules:

- The kinds are for written knowledge. Code and tests stay where they are.
- A kind is not a folder: a folder is a topic, and one topic can have several kinds.
- **Karpos** lives only in the base and in `rotations`, with its conditions and engine version. Other
  documents link to it.
- **Peira** always has a date and its conditions. It may keep an old DPS as evidence, but does not call it
  the current record.
- **Prohairesis** names the goal it serves. A decision whose goal nobody can name is a reason to ask the user.
- **Rationale** stays beside what it explains, under its own heading or a line that starts with "Why",
  with a date. It gets its own document only when it is long. Do not rewrite it when the choice changes:
  add the new one and say that the old one is replaced.
- A new document holds one kind, with its rationale if needed. The old mixed ones were split on 2026-12-29;
  if a document mixes kinds again, split it. The list by kind is in [README.md](README.md).
