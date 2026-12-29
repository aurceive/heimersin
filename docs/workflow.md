# How work is organized

## Four kinds of knowledge

They differ in what can prove a line wrong.

| Kind | What it is | Changes when |
| --- | --- | --- |
| **Intention** | the goal, the task, what we want | we want something else |
| **Organon** | the method that turns an intention into a synthesis: pipeline, process, instructions, roles, engines | a better way is found |
| **Empirics** | frames, scalings, game mechanics, how other programs behave | a better source or measurement appears |
| **Synthesis** | the result: the site, the base, rotations, their numbers | it is made again |

- The kinds are for written knowledge. Code and tests stay where they are.
- **Reasons and rejected options** stay beside what they justify: why we want it with the intention, why
  we do it this way with the method. If a reason rests on a fact, link the fact.
- **Measured numbers:** would it still be true if our programs disappeared? Then it is empirics, such as a
  frame count or a mistake in gcsim. Otherwise it is synthesis, such as the DPS of a team or the speed of a
  search. It needs its conditions and version, lives in one place, and other documents link to it.
- A law of rotations found with our engine is empirics too, but its numbers depend on the engine: say
  under what conditions they were measured.
- A comparison with gcsim is a check of our synthesis. What it teaches about gcsim or the game is empirics.
- A new document holds one kind. An old mixed one is split when someone is changing it anyway. The list by
  kind is in [README.md](README.md).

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
