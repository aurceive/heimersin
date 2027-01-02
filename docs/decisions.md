# What was chosen

The decisions about the app: ways that were chosen to reach the goals of [product.md](product.md). A decision is replaced when a better
way is found, and the goal stays. Decided with the user on 2026-12-26 unless another date is given; where a line says **proposed**, nobody
has decided it yet.

Other decisions stand with their topic: the conditions of the fight and the measure in [v1.md](v1.md), what one round is in
[theory/rotation.md](theory/rotation.md), the pages in [pages.md](pages.md). What is made: [overview.md](overview.md).

## Which goal a decision serves

| Goal | Decisions |
| --- | --- |
| A shared base that other people fill | sign-in by a code, publishing, repeating the numbers of others |
| Teams and characters can be compared | the same conditions for all: levels, artifacts by KQMS, one enemy, one measure |
| The numbers are about the most frequent and accessible case | the baseline of constellations, the list of available weapons |
| Rotations a person can play | the random delay before every action, equal rounds |
| The base covers the ways the game is played | two sets of conditions, usual energy and without energy |

The conditions are first choices, not the only possible ones: other artifact standards, enemies and measures may be added beside them
(the user, 2026-12-29).

## What it consists of

| Thing | What it is |
| --- | --- |
| **Character** | a way into the base: from a character to their teams, those with other constellations too |
| **Team** | a set of characters; the order does not matter: except with Chiori, whose skill gives the field to the next in line. Teams of fewer than four are allowed |
| **Level of a team** | its constellations: the baseline is the main level, others are additional |
| **Rotation** | a text of actions in the style of gcsim and its author; a team can have several |
| **Calculation** | a rotation + weapons, sets, stats and constellations → DPS, with the engine and its version |
| **Ranking** | for a character in a team: every weapon and the best that was counted with it |
| **Own team** | characters under any conditions of its owner; each is linked to the inventory or theoretical ([pages.md](pages.md#kinds-of-teams)) |
| **User** | an email to sign in with a code, a nickname to show |

## Shared teams

- **The conditions are the same for all** and are checked by the program: [v1.md](v1.md).
- **Constellations of the baseline:**

  | Who | Constellation |
  | --- | --- |
  | Four stars; the Traveler of any element | C6 |
  | Standard five stars: Jean, Diluc, Mona, Keqing, Qiqi, Tighnari, Dehya, Mizuki | C2 |
  | The event "To Temper Thyself and Journey Far" («Долгий путь совершенства»): the list is `EVENT` in `crates/base/src/rules.rs` | C1 |
  | Other five stars | C0 |

  The event list was compared on 2026-12-29 with two published lists of the cycle that lasts until 2027-01-25
  ([timesaver.gg](https://timesaver.gg/blog/genshin-temper-thyself-and-journey-far),
  [gamerguidebooks.com](https://gamerguidebooks.com/blog/genshin-impact-stella-fortuna-event/)): the same 34 characters, with the eight standard
  ones. The list grew in August 2026, so check it when a new cycle starts. When the event changes, the baseline of a character
  changes, and their earlier rotations move to an additional level.
- **Numbers come mostly from ananke.** Other engines are not ruled out, but numbers of different engines are not compared in one list.
- **A rotation can be published without a number** if ananke does not know a character yet (a trial decision).

## Links that are calculated, not written down

A trial decision: how a rotation depends on a weapon or a constellation is found by counting it.

- A rotation is stored once and counted with any weapon.
- "Cannot be played" is a result like DPS: six rounds did not come together.
- The level of constellations is a filter, not another team. Only the difference from the baseline is shown: "Yae C0".

**Why.** On three teams one weapon was changed 54 times in a rotation: 51 played as well as before, 3 did not play at all (Valeriy
without Favonius). Without Yae's C1 three rotations of one team all played, kept their order and lost about 16 %. Rotations built
around a sacrificial weapon were not among them: for those, compare with other rotations of the team.

**Not every swap is like that** (2027-01-02). Without her C1 Hu Tao keeps half of her damage in the old rotation, and a new one gives most of it back. So a swap
that is not marked as leaving the rotation alone is counted with the best known rotation, and after a short search if it is a constellation
([journal.md](journal.md#another-rotation-after-a-swap-suit)).

## The Traveler

One team per element, because players see one character. Aether and Lumine have different frames, so the twin is written in
the rotation and in the calculation. ananke now plays Lumine only.

## Calculations by users

- **Looking and counting need no sign-in.** Publishing will.
- **All combinations cannot be tried:** four characters with their weapons give about 50 000. So a ranking is the best of what was
  counted, and the page says how much that was. "Calculate more" takes the next portion: single changes first, then
  combinations of the best ones.
- **Trust (proposed).** The same rotation, build, rolls and engine version give the same number to the last bit. A new best number is
  marked "not confirmed" until another computer repeats it; if it does not repeat, it is removed. This checks a number, not that
  nothing better exists.
- **A new engine version** makes old numbers outdated: they stay with a mark until someone counts them again.

## Users

- Sign-in by a code sent to an email, no password.
- A nickname is only a label and can be changed; nobody but the owner sees the email.
- Own characters, gear and teams stay in the browser and in files, not on the server. This may be reopened.
- **Proposed:** a published rotation does not change, because calculations of others hang on it; an edit is a new rotation with a link to
  the old one. The same text in the same team is not added twice, the first author stays.

## Own teams

- **A rotation has three looks: blocks, the short notation, gcsl** (the user, 2026-12-29). Each is switched on and off by itself.
  Serves recognition and choice: people come with a notation they know. Only gcsl is stored; the short text is made from it, so spacing and notes in
  brackets are kept only until the round is changed elsewhere or the page is left. Its notation has no variables and functions, and a round with them is shown only as gcsl. What is read differently is said under the text.
- **Our notation has a name of its own, the short notation** (the user asked for one, 2026-12-31; the name is Claude's and easy to change). It began as that of Stellar Optimizer and now has waits, cooldowns
  and rounds that Stellar does not know. "Copy for Stellar" adapts a rotation: rounds that differ by their number are written in a row as one longer rotation, `Q?1` becomes `Q?`, a cooldown becomes
  a condition in braces, and what has no words there is named and not copied. The adapted text was not tried in Stellar Optimizer.
- **The letters of actions are not translated** (the user, 2026-12-31): E, Q, N, C, D, J, W, P, A are the same in every language, as on the keyboard and in the text. Only their full names are.
- **`hCA` is Nefer's charged attack that waits for dew** (the user, 2026-12-31), after `hE`. It is `charge[hold=150]`; `CA[hold=N]` still sets another length.
- **The short notation is the main one** (the user, 2026-12-31): it is on by default together with the blocks, the lists of rotations are written in it, a round
  is copied in it, and a pasted rotation can make a new team. The text made here has its repeats folded, `E 3[CA D] E 3[CA D]`, as the user asked;
  "Fold the repeats" does the same to a text typed by hand. An action "if ready" is never put into a repeat: `[Q? E]` means "both or none".
- **A rotation is one text for all six rounds, or a first round and a text for rounds 2–6** (the user, 2026-12-31). Nothing else can be written in the editor. What another set of rounds would
  mean for the search, the timeline and the measure has no answer yet and needs an analysis of all of them together. All 54 rotations of the Base had the second form on that day.
  Other sets still exist in old teams and in pasted configs. They are shown as they are and can only be joined, and are not copied as text.
- **What is not in every round asks for the number of the round** (the user, 2026-12-31): `N3(odd)`, `E(even)`, `[CA D](1,4)` and `{if odd: A | B}`. The brackets are a condition and stand after any action, pause,
  group or repeat; `?` only asks if the action is ready, so `E(odd)` waits for the cooldown and `E?(odd)` is skipped. `N3?(odd)` was rejected: `?` would mean two things. A cooldown stands in the same brackets, `N3(Nilou E>0.5)`. The rounds stay one text. They are numbered from 1, so
  round 1 is odd, as gcsim's usual `is_even(i)` with `i` from 0 also takes the first round. In gcsl it is `is_even(round) == 0` or `round == 1 || round == 4`; gcsl has no remainder, so "every 3rd" is a list.
  A whole config sets `round` before each round. `?` still asks for readiness: a burst not ready in round 4 is skipped and not moved to round 5. "How often to burst" writes the same conditions.
- **The fields of rounds are glued together, a thin line apart** (the user, 2026-12-31). The numbers of rounds stand beside the text and are no part of it. An empty line sets the first round
  apart, and Backspace at the start of the lower field joins them. One text with marks `1:` and `2-6:` was tried and rejected: a lost colon joined two rounds without a word.
- **`Q?1` waits up to a second, then skips** (the user, 2026-12-30). It works for a skill, a burst and a dash, in all three looks, with seconds or
  frames (`?20f`). The character comes out and waits on the field. Stellar would drop the whole action, so the copy for it has `Q?`.
  A copied gcsim config has it as plain gcsl. The search does not wait: it starts from `Q?`.
- **`Q?(Nilou E>0.5)` is played while another cooldown lasts** (the user, 2026-12-31): the burst is ready and the skill of Nilou has more than half a second left, so
  the burst fills time that the rotation would spend waiting. It works for a skill, a burst and a dash and asks for the cooldown of a skill or a burst, not for energy. The limit
  is in seconds or frames (`>30f`). In gcsl it is the ordinary `if .nefer.burst.ready && .nilou.skill.cd > 30 { nefer burst; }`, so nothing new is stored and gcsim plays it too.
  Such a burst is not always the better one: with Nilou, Lauma, Columbina and Nefer it gave 2.6 % over no burst of Nefer
  and the plain `Q?` lost 0.3 % when energy was short; with more energy recharge it gave 0.9 % and `Q?` 1.8 % (builds from `rotations`, 300 rolls, 2026-12-31).
- **A condition asks the fight, not the build.** "Sacrificial has fired" is offered in two forms: the skill is off cooldown now, or the weapon is resting
  after a reset (`.x.status.sacrificial-cd > 0`, 16 s at R5). The second can also see a reset late in the round before.
- **What a condition can ask is told in the words of the game, for the team on the screen** (the user, 2026-12-31: "I want to check how long the status of Nefer lasts
  that turns cores into seeds, but I do not know what to write and there is nowhere to look"). A window, not a page of documentation: the lines are for these four characters and this fight, and a press puts the
  condition into the text. `.status.` is the only spelling shown; `.mods.` means the same and keeps working. Actions have no labels of their own such as `#1` (the user rejected them).
- Compare rotations of the base under your own conditions.
- **An own team can keep several named rotations, and one of them is chosen** (2026-12-29). They share the characters, the gear, the energy and the
  input delay, and every one shows its DPS. All numbers of the team, its card and the copied config belong to the chosen one. A variant is still a
  copy of the whole team, for another gear. Why not variants for both: a change of gear had to be repeated in every copy.
- **A rotation is edited like a document: Save, Save as new, Discard** (the user, 2026-12-31), as the multi-targets in the user's fork of Genshin
  Optimizer. Changes are kept at once and outlive the page, and the saved version waits beside them. "Save as new" moves the changes to a new rotation. A rotation
  that comes whole to an empty place is saved as it comes. Unlike the fork: the DPS, links and the search use the changes at once, because the page exists to show what
  a change does; and nothing is asked on leaving or discarding, because nothing is lost and Discard can be undone.
- **The keys under the rounds write where the caret is, and drag into any place** (the user, 2026-12-31). A block dragged with Ctrl is copied; a drag also goes
  between the first round and the others. The short notation is called "Short notation" until a better name is found.
- **The comparison under the DPS follows what is saved** (the user, 2026-12-31). A rotation is compared with its saved version, however many edits ago that was. The
  gear has no saved version, so a change of it is compared with the team before it. The later of the two is shown, and Save begins anew: then nothing differs, and the line says
  "as saved". It was "before the last change", and after a save that was a half-typed text nobody had kept. The start of the visit and a chosen version are still in the menu.
- **Every rotation has its own Undo** (the user, 2026-12-31). Choosing, adding, naming, saving and deleting a rotation are no steps; a deleted one
  can be put back from "Add a rotation" until the team is left. The gear is shared, so its steps are
  taken back from any rotation, in the order of time. Why not a separate Undo for the gear: replacing a character rewrites the turns of all rotations. A rotation that
  was edited after that keeps its edits when the replacement is undone elsewhere, and only its turns go to the one who is back.
- A ranking on your own stats needs rules for how much stats are rebalanced when a weapon changes. The user will describe them (В9).
- **Lapik,** a separate solver, is to pick artifacts from the inventory for the whole team and prove that nothing is better. It needs
  only the damage formula ([journal.md](journal.md)). A quick pick without proof already works.

## Hosting

Cloudflare, free plan. Its reach in Russia is not a concern.
