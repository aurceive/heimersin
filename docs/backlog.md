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
| У3 | "Who else could play" and "What to pull for" show the best so far, the time left, and keep it after Stop. Now Stop throws everything away, and a full run takes over two minutes | nothing calculated is lost by stopping |
| У4 | Weapons are chosen by what they do to the team's damage, as artifacts are ("Order by team damage"); the catalog shows ATK and the second stat | both windows of weapons have the order |
| У5 | "Pick my artifacts" is the main button even for a visitor without artifacts, who can only import there | without artifacts the main button is one that works |
| У6 | Small: a press on the weapon of a team card does nothing (task 6 has one action more) | |
| У7 | On the cards of My teams a number counted with substitutes stands as if exact | it is marked there too |
| У8 | **The timeline as a tool, not a picture** (the user, 2026-12-30: "a huge task", first of all about functions). Six steps, one pull request each: [briefs/timeline.md](briefs/timeline.md). The first one also repairs a wrong statement: "2–6" shows round 2 only | the brief says |

## Map of the site

The rules, the map to reach and the order: [briefs/site-map.md](briefs/site-map.md). Proposed on 2026-12-30; М1 is a bug and does not wait for the answer.

| № | Task | Done when |
| --- | --- | --- |
| М1 | The cards of a team just built lead to `#edit/new/<character>`, an empty editor, though the team is saved. The tabs above are right | every link follows the saved team, and `#edit/new` of a saved team forwards to it |
| М2 | Filters and the text of a search in the lists are not in the address | reload keeps them, a link shows the same list, Back does not step through every letter |
| М3 | A character has no address; owners in Weapons and Artifacts lead to "Who wears it" | `#characters/<key>` opens the window, Back closes it, every mention outside a team leads there |
| М4 | Own teams stand fifth in the navigation, after three lists; on a phone they are out of sight | Base, My teams, Search, then the inventory; on a phone the inventory is one item |
| М5 | Search has nothing to start and forgets its runs on reload. With У3; needs a brief | one rule for all long calculations, and a list of runs with their teams |
| М6 | A team of the Base and an own one have different tabs | the same tabs in the same order, copying keeps the tab |
| М7 | A copy of a Base team shows "Calculate" where the Base already has rankings | the numbers of the Base are there at once and marked as its own |
| М8 | Weapons shows only owned ones, though [pages.md](pages.md) promises a catalog; no way from a weapon to those who play it | Mine / All, and the teams of the Base in the weapon's window |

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
