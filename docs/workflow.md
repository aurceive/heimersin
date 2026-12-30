# How work is organized

How documents are divided by kind: [knowledge.md](knowledge.md).

## Where a rule lives

| What | Where |
| --- | --- |
| What every task needs | [CLAUDE.md](../CLAUDE.md), one screen at most |
| Which kind of knowledge a document holds | [knowledge.md](knowledge.md) |
| How the interface looks and behaves | [design.md](design.md) |
| What users do and how many actions it takes | [scenarios.md](scenarios.md) |
| How one part is built | the document of that part, or a comment in its code |
| Comparison with other programs | [interface.md](interface.md) and the documents it links to |
| Who decides on the interface, who reviews it, by what criteria | [.claude/agents](../.claude/agents) |
| How one planned change should work, until it is built | `docs/briefs` |
| Skills taken from others | [.claude/skills](../.claude/skills/README.md) |

One fact lives in one place; other places link to it. A general document holds principles. A function
name, a pixel value or a dated measurement belongs next to what it describes, where it will be noticed
when it changes.

## Who does what in the interface

| Role | Decides or checks | When |
| --- | --- | --- |
| `design-lead`, an agent on Opus | what to change, in what order and how it should work | **inspection:** when the next work on the interface is chosen, or after several changes to one part; **brief:** before a new screen or a reworked user task |
| the author, any thread | how to build it | |
| `interface-reviewer`, an agent on Sonnet | whether the finished change works and matches the brief | before the pull request |

- Neither agent edits files or sees the reasoning of the author. The thread that called `design-lead` repeats its main findings before writing them to [backlog.md](backlog.md): agents of this kind report some things that are not so.
- A brief is kept in `docs/briefs` until it is built. The pull request that finishes it deletes it and says where it departed from it and why.
- An inspection costs 15–20 minutes and about 180 thousand tokens, so it is not run for every change.
- What the user says goes above what the lead says. A choice that changes what the product is goes to the user.

Why two roles: on 2026-12-30 both were given the site as it was before #89. Of the two problems the user had met there, the reviewer saw one (progress without an end) and called it minor. The lead on Opus saw both and
that stopping loses the result, the lead on Sonnet did not see that the pick was hidden in a menu. One run each, and the instructions of the lead were written knowing these problems, so this is a hint and not a proof.

## A visible change to the interface

1. Ask in what situation a user needs it, and which user task it serves. For a new screen or a reworked task, take a brief from `design-lead`, unless there is one.
2. Build it. The skills help where they fit: `ui-research` before building something new,
   `frontend-design` for its look, `break-ui` and `web-interface-guidelines` to check it.
3. Go through the screen checklist in [design.md](design.md).
4. For a new screen or a changed user task, run the `interface-reviewer` agent on the running app:
   the address, the screens, the task and the brief if there is one, without the story of how it was made. Fix what it calls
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

Every instruction assumes that the model would get something wrong without it. Models change, so such lines go out of
date even when they are true:

- Add a rule after the same mistake has happened twice, or when the user decides something that cannot be seen in the code.
- When the main model changes, go through `CLAUDE.md`, this file, the agents and the skills. For each line ask whether the
  new model would do this anyway; if in doubt, run the same task with and without it.
- Do not remove what is a decision and not help for the model: the languages, the product, the user's taste.

Why (2026-12-30): in a [study of such files](https://arxiv.org/abs/2602.11988) those written by developers did not raise success
reliably and cost up to 19% more. It used older models and only Python, so it is a reason to keep the files short,
not to delete them. Ours load about a thousand tokens into every thread (`CLAUDE.md` and the descriptions of skills and agents).

One thread of the project looks after these files: it removes what is outdated or too particular,
updates the skills and changes the process when it gets in the way. Other threads fix a wrong line
when they meet it.
