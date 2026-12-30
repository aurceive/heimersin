# Tasks

What is still to do. Finished tasks are removed: they are in the history of the repository and in the documents of their topics.
The goals are in [product.md](product.md), the decisions in [decisions.md](decisions.md). The letters of the numbers are Russian, from the first list; code
and pull requests refer to them.

## Needs the user

| № | Question | Proposal |
| --- | --- | --- |
| В9 | Rules for rebalancing stats on own teams | will be told when it comes to them |

## Order

| Stage | What it gives | State |
| --- | --- | --- |
| Pages, damage formula, base for reading | the site as it is | done |
| **Ranking and own teams** | everything about a team on your own conditions | mostly done, the rest is below |
| **Users** | sign-in, publishing, checking calculations of others | not started |
| **Lapik** | proven best artifacts from the inventory | a quick pick without proof works |
| **More teams in the base** | every character ananke plays has a team | all the time, in parallel |

## Base

| № | Task | Done when |
| --- | --- | --- |
| С6 | Not urgent: different teams of the base on the same characters, by the main one | |
| С7 | In the Base, show a rotation better than by the text of a config behind a wide button (the user, 2026-12-29). The editor of an own team already draws turns with portraits; Stellar Optimizer has a line colored by character and a live timeline ([stellar-pages.md](stellar-pages.md#writer)) | a rotation of the Base can be read without knowing the config language |
| Д7 | Confirm picked stats on other rolls: for Mizuki a fit to 32 rolls lost 0.4 % on the check | a pick never makes the check worse |
| Д8 | Teams for new characters. 28 teams are in the base, ananke plays 131 characters | |
| Д9 | Write the source and refinement of the available weapons that ananke has learned but `gear.rs` does not list ([v1.md](v1.md)) | the Base accepts them |
| Д10 | Four-star sets in the search and the ranking | |

## Interface

Found by the `design-lead` agent on 2026-12-30, in order of importance. A brief says how it should work and when it is done; without one, ask for it first if the work is more than small.

| № | Task | Done when |
| --- | --- | --- |
| У4 | Weapons are chosen by what they do to the team's damage, as artifacts are ("Order by team damage"); the catalog shows ATK and the second stat | both windows of weapons have the order |
| У5 | "Pick my artifacts" is the main button even for a visitor without artifacts, who can only import there | without artifacts the main button is one that works |
| У6 | Small: a press on the weapon of a team card does nothing (task 6 has one action more) | |
| У7 | On the cards of My teams a number counted with substitutes stands as if exact | it is marked there too |
| У9 | "Who else could play" for "Anastasya, Base No. 1" says "could not play" for 151 of 152 variants. Possibly `playMany` in `builds.js` drops those that finish less than half of the fights, though they deal damage; not checked | the cause is known and is said instead of "could not play" |
| У10 | Small: a strongest team does not say "Your inventory has changed since" when a character has lost all their artifacts, only when some: `wearMine` keeps the earlier ones | it says so |
| У8 | **The timeline as a tool, not a picture** (the user, 2026-12-30: "a huge task", first of all about functions). Six steps, one pull request each: [briefs/timeline.md](briefs/timeline.md). The first one also repairs a wrong statement: "2–6" shows round 2 only | the brief says |

## Map of the site

The rules, the map to reach and the order: [briefs/site-map.md](briefs/site-map.md), accepted by the user on 2026-12-30. Its steps are built.
What is left was found by a walk through the whole site by the five rules on 2026-12-30, in order of importance.

| № | Task | Done when |
| --- | --- | --- |
| М9 | **Back.** From a team it returns to the top of the list: `#base` scrolled to 850 comes back at 0, on a phone past ten cards again. Over a window without an address (an artifact, "Choose a team", "Pick my artifacts") it leaves the page behind the window. After deleting a team it opens "No such team" | Back and the page's own arrow return to the same place of the Base and My teams; Back closes any window and stays on the page; Back never leads to a team just deleted |
| М10 | **After a quick edit My teams shows the old DPS as current.** Change a refinement and go to `#own` at once: the card keeps 148,224 until the list is opened again, then 144,869 | the card says that it is being calculated and redraws itself |
| М11 | **Names that lead nowhere** (rule 1): the weapon on the Team and character tabs of a Base team; the characters found by "Who else could play"; names at the left of the timeline, portraits in the rounds and the table "What is calculated" of a Base team; the four characters on the page of a rotation run | each leads to its home: a weapon to its window, a character outside the team to theirs, a member of the team to their tab |
| М12 | **The page of a shared team** (`#take/…`) is outside the map: nothing on it can be pressed, the rotation is raw text, `pages.md` does not list it | characters and weapons lead to their windows, the rotation is drawn with the read-only blocks of the Base, the page is in `pages.md` |
| М13 | **Titles, addresses, one name.** A tab is called "Team Base28", all tabs of a team and all rotation runs share one title. `#nope` shows the Base under a wrong address, `#base/<team>/nope` the Team tab, a broken `%` says "URI malformed" with no way out. In Russian «база» and «База» meet on one page | no counter in titles, a team's tab and a run's team are named; an unknown page becomes `#base`, an unknown tab Team, with the address corrected; «База» with a capital everywhere, with a line in `terms.md` |
| М14 | Small: 45 px of empty space under the DPS row of an own team at 375 and 900 px; on a phone the DPS stands at the left in the Base and at the right in an own team; `#characters` without an inventory is ordered by level; `#artifacts?who=nope` keeps an unknown name; the questions in "Ask about this team" look like links | |

## Own teams

| № | Task | Done when |
| --- | --- | --- |
| Р4 | Rotations for other constellations: edit the main one instead of searching from nothing | Yae C0 from the rotation of Yae C1 |
| Р5 | Ranking and rotations of the base on the conditions of an own team | one switch changes the numbers and the order |

## Users

| № | Task | Done when |
| --- | --- | --- |
| П1 | Sign-in by a code from an email, nickname, a service that sends letters | one can sign in and change the nickname |
| П2 | Publishing a rotation, its author, hiding and removing it | everyone sees it |
| П3 | Repeating the calculations of others on another computer | a number that does not repeat is removed |
| П4 | Old numbers after a new engine version | marked, and counted again on request |
| П5 | Protection from mass writing and junk | before publishing opens |

## Lapik

| № | Task | Done when |
| --- | --- | --- |
| Л1 | The formula in the form that the solver of lapik understands | the damage equals the fight |
| Л2 | Proven artifacts for the whole team with a chosen rotation and energy recharge | the answer is confirmed by a fight |

## Accuracy of the game

| № | Task | State |
| --- | --- | --- |
| Т1 | Danica: by the logs of Stellar Optimizer the swap after her burst is possible on frame 101 and not 113 | compare and decide |
| Т2 | Anastasya's seals: "Doom" («Рок») ends 14 s after them in the game and never in ananke ([registry.md](registry.md), А16) | check whether rotations use it |
| Т3 | A delay by the kind of press instead of 0–10 for all: repeating a button is almost free, alternating is expensive | needs a recording of real play or the table of Stellar Optimizer |
| Т4 | A step after a normal attack of Mitya, Faruzan and Yelan | not measured, so the search does not use it |
| Т11 | Beidou's Witch's Revelation and Albedo's Hexerei: ananke plays both without these upgrades ([game-versions.md](game-versions.md)) | not started |
| Т10 | Talent tables of 13 older characters from the present gcsim: more digits, a difference of up to 0.007 % | before the base is counted again (Т12) |
| Т12 | Count the base again: its numbers are by engine version 6, the engine is at 7 | `base recount`, together with Т10; put off on 2026-12-30. The records in `rotations` too |

## Pronoia

| № | Task |
| --- | --- |
| И1 | Build the starts once per team: every run spends 6–12 s on them |
| И2 | Remember which edits help and try them more often. Here it made the descent faster and the peaks worse; at Stellar Optimizer it works |
| И3 | Cryo resonance of the user team: it covered 46 % of the damage, the ceiling was +6.1 % (2026-12-25) |
| И4 | "The burst waits for its cooldown but not for energy": there is no such action |
| И5 | Mitya and Mizuki: their runs differ the most, by 2–3 % |
| И6 | The search without energy from nothing has not been measured since it was rebuilt |
| И7 | **Cleaner rotations, as at Stellar Optimizer.** Play its rotations here and ours there for a few teams, find what exactly is cleaner, then decide what to change ([stellar-optimizer.md](stellar-optimizer.md)) |
| И8 | **The strongest team in theory:** the same page for characters one does not own. It needs a build for every character first: about 50 have one in the Base ([search/teams.md](search/teams.md)) |

## Put off

Not thrown away, but the base does not need it now.

- **Proof:** constellations and a third character ([proof/proof.md](proof/proof.md)); a limit inside a space of pieces. Open there: the tolerance
  for equality (proposal: 10⁻⁹ relative) and whether a log of cuts is enough or a machine-checked proof is needed (proposal: a log).
- **The exact mean over all branches.** With the random delay it is useless for the search.
- **Theory:** laws 1, 4 and 5 on the full set of pieces and on the new frames of Anastasya; what to check next is in
  [theory/rotation-theory.md](theory/rotation-theory.md).
- **Gear of two characters changed at once** on the teams of the project, and all orders of supports without energy ([search/wide.md](search/wide.md)).
- **Lines of buffs** as a source of variants for the search ([theory/lines.md](theory/lines.md)).
- **Screening orders of casts** in addition to shakes, for weak starts ([theory/no-fights.md](theory/no-fights.md)).
- **A faster fight:** a state built for one team. Try on one team first.
