# Brief: one skeleton for both kinds of teams, and the Base's rankings in a copy

For М6 and М7 of the [backlog](../backlog.md), step 5 of the [map](site-map.md) (rules 2 and 3). 2026-12-30, by `design-lead`. When a step is built, its result moves to `pages.md` and leaves this file.

Accepted by the design thread on 2026-12-30, within the map the user accepted. Repeated by it: a copy made from a character's tab opens on Team; the four questions begin at y = 1586; 27 of 28 teams have rankings for all four characters; the Base is counted by engine version 6 and the site plays version 7. The tabs on a phone are its correction.

**In one line:** both kinds of teams get Team | characters | Rotation | Analysis. A copy keeps the tab, and the Base's rankings stand in the copy, marked, for as long as they are true of it.

[S] seen on the running site at PR 107, [D] counted from the files in `data/team`, [C] read in the code only. Times were measured on a shared machine.

## 1. Problem

Whose task: someone who found a team in the Base, copies it, and asks "what if I do not have this weapon?"

1. **The tabs differ.** The Base has Team, characters, Calculations; an own team has Team, characters, Rotation. `#base/<team>/rotation` silently opens Team. [S]
2. **Copying loses the place.** A copy made from a character's tab opens on Team, and so does "Open mine". [S]
3. **The copy forgets what the Base knows.** In the Base, Nahida's tab lists 14 weapons and 33 sets. In the copy the same place has two empty blocks with "Calculate", which took 25 s and 15 s. [S]
4. **Questions are buried.** In a copy of the Nefer team "What raises the team's damage" begins at y = 1586 at 1440 px, and at y = 3556 on a phone. [S]
5. **In the Base the rotation is hard to read.** Its full text is behind a press on a row at y ≈ 1550. [S]

### Do the Base's rankings fit a copy? Yes, but they answer another question

| Checked | Result |
| --- | --- |
| Teams whose best rotation (normal energy, baseline constellations) has rankings for all four characters | **27 of 28**. The exception is `faruzan-odette-travelercryo-yumemizukimizuki`, whose best rotation has no swaps [D] |
| All 54 rotations, normal energy, baseline | 30 for all four, 9 for some, 12 have no swaps, 3 have no playable number [D] |
| The same with energy from zero | 10 for all, 5 for some; nearly all the rest cannot be played [D] |
| Other constellations | 8 playable views with normal energy: 2 for all, 1 for some, 5 with no swaps [D] |
| Conditions | every build has talents 10/10/10 and level 90 [D]; a copy takes rotation, energy, constellations and builds unchanged [C] |
| Engine versions | 60 builds of 20 teams replayed on version 7: at most **0.46 %** apart [S]. The other 8 teams were not replayed |

Two differences must be said on the screen:

- **The Base fits stats again for every swap; "Calculate" keeps them.** For Nahida (2.5 % of the damage) the two agree within 0.2 points. For Nefer (71 %) sets differ by about 4 points: Flower of Paradise Lost is −12.4 % in the Base and −16.9 % in the own ranking. [S]
- **The Base tries only weapons of its baseline:** 14 of 56 catalysts. Nefer's best one, Reliquary of Truth R1 at +11.7 %, is not among them [S], so "Calculate" must stay.

## 2. Decision

```
<- Nefer, Base No. 1  (share)  [Team][o Nefer][o Columbina][o Nahida][o Lauma][Rotation][Analysis]   140,362
                                                                                    ± 160  undo redo ...
Team      Rotation [No. 2 v]   actions / four members / timeline / the Base: list of rotations
Character build / What to replace it with / short timeline
Rotation  conditions / rounds / timeline / own: How often to burst
Analysis  +-- What raises the team's damage --+  +-- What to pull for ----+
  (own)   +-- How good the artifacts are -----+  +-- Who else could play -+
Analysis  +-- What is calculated -------------+  +-- Calculate more ------+
  (Base)  +-- Ask about this team ------------+  +-- How it was calculated+
```

### What stands where

| Block | Now: Base | Now: own | Then: both |
| --- | --- | --- | --- |
| Members, shares of damage, full timeline | Team | Team | **Team**, unchanged: task 20 stays at 1 action |
| Choice of a rotation | row above all tabs; list on Team | Rotation | **Team** in both. Own: a select in the row of actions, only with two or more rotations. The buttons on Rotation stay |
| Energy, constellations | row above all tabs | energy and delay on Rotation; constellations per character | unchanged |
| Pick my artifacts, Find a better rotation, source, note, "In the Base" | search as an icon | Team | unchanged |
| Rounds of the rotation | behind a press in the list | Rotation, editable | **Rotation**. Base: the same blocks, read only, with "Copy config" |
| Timeline on Rotation | – | under the rounds | under the rounds in both |
| How often to burst | – | Rotation | **Rotation**, own only: a press rewrites the rounds beside it |
| Rankings of weapons and sets | character, all 33 sets at full length | character | **character**, one name for both, 8 rows and "Show all" |
| What to farm and level | – | character | **character**, own only |
| Who can replace them (other Base teams) | character | – | character, Base only |
| Short timeline | – | character | **character** in both |
| What raises the damage, What to pull for, Who else could play, How good the artifacts are | – | foot of Team | **Analysis** |
| What is calculated, Calculate more, How this number was calculated | Calculations | – | **Analysis** of the Base |

"How good the artifacts are" was not in the map. It goes to Analysis because it compares the whole team and changes nothing.

**Ask about this team** (Base, Analysis) names the four questions and has one button, "Copy and ask": it copies the team and opens the copy on Analysis. Otherwise the same tab would look empty of questions in the Base.

### Moving between the two

- "Copy to My teams", "Open mine" and "Open in the Base" keep the tab. "Open in the Base" also keeps the rotation if the Base has it.
- A character's tab leads to the same character. The Traveler has different keys in the Base and in a build (`travelercryo`, `lumine`), so this must be matched.
- Copying from a card in the list opens Team.

### The header with seven tabs

- **1440 px.** A seventh tab pushes the DPS to a second line in both languages (seen by adding one). So Duplicate and Delete move into "More", and the error stands under the number, as in the Base. If the tabs still do not fit, characters that are not open show only their portrait.
- **375 px.** Seven tabs overflow by 13–19 px. They become one row of cells 46 px high: the four characters about 38 px wide with the portrait only, and Team, Rotation and Analysis sharing the rest, about 57 px each, with the name under the icon. At 12 px semibold the longest names, "Ротация" and "Analysis", take 50 px. Two unnamed icons next to each other would not be understood.
- Analysis gets its own icon: `tune`, today's icon of Calculations.

### Old addresses

| Address | Leads to |
| --- | --- |
| `#base/<team>/calc` | `#base/<team>/analysis`, keeping `?r=&e=&l=` |
| `#base/<team>/rotation` | the Rotation tab |
| `#edit/<id>`, `/<character>`, `/rotation` | the same as now |
| Links from a running calculation to its question | the Analysis tab for the four moved questions |

### The Base's rankings in an own team (М7)

The match is by content and not by where the team came from. So a team built by hand with a rotation of the Base gets the rankings too, and no origin has to be stored.

| Case | When | What is shown |
| --- | --- | --- |
| **Fits** | same characters, levels, constellations, talents, upgrades, rounds, energy, delay 0–10, and the gear of all four equals one build of the Base | the list at once, with the chip "From the Base" in the Base's color; rows can be pressed |
| **Other gear** | all the same except somebody's gear | the list folded: "The Base's ranking, for its own gear. Different here: Nahida, Lauma". Rows cannot be pressed |
| **Does not apply** | rounds, energy, delay, levels, constellations, talents or upgrades differ | no list. One line with the reason: "The Base has a ranking for another rotation", and "Open in the Base" |
| **Nothing there** | other characters, or this rotation has no swaps in the Base | today's empty block with "Calculate" |

- **Only differences in percent,** against the build worn now. The Base's 140,598 beside the page's 140,362 for the same build would look like an error.
- **A press puts on the whole build of that row,** teammates included. In 94 % of rows only the ranked weapon or set differs, but in half of them the teammates' stats were fitted again as well [D]. The message says who changed and offers Undo. The team still "fits", and "now" moves to that row.
- **"Calculate" stays beside it.** Its answer takes the place, and the Base's list folds under it. The two are never put in one order.
- **An older engine does not hide the Base's list,** unlike the user's own answers in [search.md](search.md): the rules of the fight are the same, and the measured difference is under half a percent. The line under the list names the version until the Base is counted again (Т12). If an engine changes the rules, this has to be decided anew.
- "Mine" also filters the Base's weapons.

| English | Russian |
| --- | --- |
| Analysis | Анализ |
| What to replace it with | Чем заменить |
| From the Base | Из Базы |
| Baseline weapons only: {0} of {1}. Stats are fitted again for each. | Только оружие базовой линии: {0} из {1}. Характеристики подобраны заново для каждого. |
| A press puts on the whole build | Нажатие надевает всю сборку |
| Calculate all {0} | Посчитать все: {0} |
| Calculate with these stats | Посчитать с этими характеристиками |
| The Base's ranking, for its own gear. Different here: {0} | Рейтинг Базы для её снаряжения. Здесь другое: {0} |
| The Base has a ranking for another rotation | В Базе есть рейтинг для другой ротации |
| The Base has a ranking for other constellations | В Базе есть рейтинг для других созвездий |
| Ask about this team / Copy and ask | Спросить об этом отряде / Взять себе и спросить |

New in `terms.md`: Analysis, «Анализ» (not Calculations, «Расчёты»).

## 3. Steps, one pull request each

Step 1 goes after step 2 of [search.md](search.md): both change the questions and their links.

**Step 1. Analysis in an own team** (medium).

1. The tabs are Team, characters, Rotation, Analysis. The four questions stand only on Analysis, in two columns at 1440 px and one at 375 px.
2. At 1440×900 the headings of all questions are visible without scrolling before anything is calculated.
3. The header is one line at 1440 px for the Nefer team in English and the Sandrone team in Russian. At 375 px all seven tabs are visible without sideways scroll, and Team, Rotation and Analysis are named, in both languages.
4. A question started on Analysis goes on when the tab changes, and the link "Another calculation is running" leads to it.
5. With two rotations, another one is chosen on Team in 2 actions. With one rotation there is no select.
6. The answers of all four questions, filled, fit half the width at 1440 px; one that does not takes the full width.

**Step 2. The same skeleton in the Base, and the tab is kept** (medium).

1. The Base has the same tabs in the same order. `/calc` leads to Analysis with its query kept.
2. The full text of the chosen rotation is 1 action from Team, and nothing on it can be edited.
3. Copy from Team, a character, Rotation and Analysis opens the same tab. Checked also with the Traveler.
4. "Open mine" and "Open in the Base" keep the tab.
5. "Calculate more" still shows its progress on Analysis and in the header.
6. A character's tab shows 8 weapons and 8 sets, with "Show all".

**Step 3. The Base's rankings in a copy** (medium to large).

1. Copy the Nefer team from Nefer's tab: both lists are there with 0 further actions, marked "From the Base", with 14 weapons and 33 sets.
2. The same holds for the best rotation of 27 teams. The Mizuki team shows "Calculate".
3. Press Blackmarrow Lantern: the list said −3.5 %, and the header agrees within 0.5 points. "now" moves; one Undo brings everything back.
4. Change one action of a round, the energy or a constellation: the list goes and the line names the reason. Undo brings it back.
5. "Calculate all 56" gives the user's own answer; the Base's stays folded under it.

**Step 4. The Base's list for other gear** (small).

1. After "From my inventory" with the same constellations and levels, or one changed roll, the list is folded and names who differs.
2. Its rows cannot be pressed, and the main button is "Calculate".

Until step 4, other gear gets the line and the link of "Does not apply".

## 4. States

- **Loading:** the Base's file of a team is about 19 KB packed (at most 47). The block keeps the height of eight rows meanwhile. "Calculate" works at once.
- **The file did not load:** "The Base did not answer" with "Try again"; "Calculate" works.
- **Empty:** Analysis of a team without a rotation says "These questions need a rotation" and leads to Rotation. A new team without characters has only Team.
- **Running, stopped, interrupted, stale:** as in [search.md](search.md). A stopped own ranking stands above the folded list of the Base.
- **Base, a rotation that cannot be played:** Rotation shows the rounds and the reason; Analysis shows what is calculated.
- **Phone:** the two lists stand one under the other, weapons first.

## 5. What gets longer, and what shorter

- **Longer:** the four questions, 1 press instead of a long scroll (accepted with the map). Duplicate and Delete, 2 actions instead of 1.
- **Shorter:** a ranking in a copy, 0 actions instead of 1 and 15–25 s. The rotation's text in the Base, 1 press and no long scroll. Copying from a character, 1 action less.
- No task of `scenarios.md` changes its count. Add "see what to replace a weapon with in a copy of a Base team".

## 6. Not now

- Five-star weapons in the Base's rankings; the Base on the conditions of an own team (Р5).
- Asking the four questions in the Base without a copy.
- "How this number was calculated" for own teams.

## 7. Rejected

- **Putting the Base's numbers in as the user's own answer:** for the main character they differ by over 4 points, because stats are fitted again.
- **One list of both:** two questions in one order.
- **Calculating by itself after copying:** 40 s of work per character for something mostly known.
- **Hiding the Base's list after any change of gear:** most copies soon get the user's gear, and the order is still a hint.
- **Moving the timeline off Team:** task 20 would take 2 actions.
- **Rankings on Analysis:** a press changes the gear, which stands on the character's tab.

## 8. What was not checked

- "Who else could play", "What to pull for" and "How good the artifacts are" were not seen filled in half the width.
- The repaired one-line header at 1440 px and the uneven cells at 375 px were not drawn, only measured.
- Pressing a row of the Base was not built. The 0.46 % comes from replaying stored builds.
- How well the Base's order holds for other gear was not measured; that is why its rows cannot be pressed there.
- Own against Base rankings were compared for two characters of one team.
