# How work is organized

## Six kinds of knowledge

They differ in what makes a line out of date. Think of an oven: we want bread, we know how ovens are
built, we know how fire behaves, we built an oven, it bakes bread, and we remember why it has one door.

| Kind | What it is | Goes out of date when |
| --- | --- | --- |
| **Intention** | the goal, the task, the conditions we chose | we want something else |
| **Organon** | how to turn an intention into a synthesis: theory of rotations, methods of search, pipeline, instructions, roles | a better way is found, or a check refutes it |
| **Empirics** | frames, scalings, game mechanics, how other programs behave | a better source or measurement appears |
| **Synthesis** | what we made: the engines, the search, the site | we change it |
| **Ergon** | what our synthesis produces: rotations found, builds, the DPS of a team | the engine, the game data or the conditions change |
| **Rationale** | why a choice was made, what was tried and rejected | never: it is a dated record, a new choice adds a new one |

- The kinds are for written knowledge. Code and tests stay where they are.
- A kind is not a folder. **Rationale** stays beside what it explains, under its own heading or a line that
  starts with "Why", with a date. It gets its own document only when it is long. Do not rewrite it when
  the choice changes: add the new one and say that the old one is replaced.
- **Ergon** lives only in the base and in `rotations`, with its conditions and engine version. Other
  documents link to it. An old number may stay in a rationale as evidence, with its date.
- Speed and quality of a search describe the oven, not the bread: they are synthesis.
- The theory of rotations is organon. The game facts under it are empirics, and the numbers our engine gave
  while it was being tested are evidence, so they are rationale.
- A comparison with gcsim checks our synthesis. What it teaches about gcsim or the game is empirics.
- A new document holds one kind, with its rationale if needed. An old mixed one is split when someone is
  changing it anyway. The list by kind is in [README.md](README.md).

## Where a rule lives

| What | Where |
| --- | --- |
| What every task needs | [CLAUDE.md](../CLAUDE.md), one screen at most |
| How the interface looks and behaves | [design.md](design.md) |
| What users do and how many actions it takes | [scenarios.md](scenarios.md) |
| How one part is built | the document of that part, or a comment in its code |
| Comparison with other programs | [interface.md](interface.md) and the documents it links to |
| Who reviews and by what criteria | [.claude/agents](../.claude/agents) |
| Skills taken from others | [.claude/skills](../.claude/skills/README.md) |

One fact lives in one place; other places link to it. A general document holds principles. A function
name, a pixel value or a dated measurement belongs next to what it describes, where it will be noticed
when it changes.

## A visible change to the interface

1. Know which user task it serves.
2. Build it. The skills help where they fit: `ui-research` before building something new,
   `frontend-design` for its look, `break-ui` and `web-interface-guidelines` to check it.
3. Go through the screen checklist in [design.md](design.md).
4. For a new screen or a changed user task, run the `interface-reviewer` agent on the running app:
   the address, the screens and the task, without the story of how it was made. Fix what it calls
   blockers and important, and check again. Two rounds at most; what is left goes into the pull request.

A small fix needs only the checklist items it touches.

## The user's taste

A light habit, not a procedure:

- A remark is a strong hint about a real problem, not proof of the solution. If it contradicts a
  measurement, another principle or what users need, say so before writing it down.
- "Decided" in a document ("Решено") means chosen at that time. It can be reopened when there is a reason.
- When a remark would also apply to other screens, add it to [design.md](design.md) as a principle
  with its reason, or sharpen the line that is already there. A remark about one place is just fixed.
- When a large visual choice is really open, two or three different variants can be shown first.
  If the direction is clear, build it.

## Keeping this in order

One thread of the project looks after these files: it removes what is outdated or too particular,
updates the skills and changes the process when it gets in the way. Other threads fix a wrong line
when they meet it.
