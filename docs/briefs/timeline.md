# Brief: the fight timeline as a tool

For task У8 of the backlog, 2026-12-30. Written by `design-lead`, checked and corrected by the thread that ordered it, accepted by the design thread. **Approved by the user on 2026-12-30: all six steps.** One round opens first. Play, full screen and named stacks stay out.

The pictures and the script named below are not in the repository: they are in the project's files, `interface/timeline`.

**In one line:** first make the timeline tell the truth about the whole fight, then put damage and energy into each character's lane, then let every mark answer "what is this and why". Waits and the enemy come after that. "Play" and full screen are not worth building now.

**What it stands on**

- Our page in a browser: all 28 Base teams (the first rotation of each), the Rotation tab of an own team, 1440 and 375 px, both themes.
- Stellar Optimizer (SO) was **not run**: only the user's screenshot (`stellar-timeline.png`) and the text of `docs/stellar-pages.md`. What is said about play, selection and drag there comes from the text.
- A mock-up of steps 1 and 2 with real data and no interaction: `cmp1.png` (dark; now, one round, SO's scale), `cmp2.png` (light, and the team with the most hits), `after-phone.png`. The editor now: `edit-view.png`. Script: `proto.js`.

## 1. Problem

Whose task: someone reading a Base rotation to learn or judge it (backlog С7), and someone editing their own who asks "what did my change do, and why is it not better?"

1. **The button "2–6" shows round 2 only, and often the others were played differently.** In 17 of 28 teams rounds 2–6 differ in skills or bursts (18 if a changed order counts). In 12 of 28 somebody's burst from rounds 3–6 is missing from that view: in `columbina-illuga-linnea-zibai` Columbina bursts in rounds 3 and 5, and "2–6" shows only her E. Cause: rounds are grouped by equal text, and `plain()` in `edit.js` takes `burst?` for unconditional. This is a wrong statement, not a missing feature.
2. **Damage dealt off the field cannot be seen by character.** It is 5–73 % of a team's damage, about 38 % in a typical one. Lanes show only presses; damage is one mixed histogram behind a button.
3. **Related things are far apart.** Opened, the block grows from 248 to 958 px, and energy is in another row than the presses of its character.
4. **In the editor the timeline is out of sight:** at 1440×900 it starts at y = 832, under "How often to burst". It redraws by itself 1.7 s after a key press.
5. **Waits are drawn as actions.** A block lasts until the next press: the same N of Xingqiu is 0.35 s in one round and 0.75 s in another, with nothing said.

## 2. Decision

**One line for the whole fight, opened on one round, with a strip of all six above it.** On SO's scale (about 22 px a second, 2.3 rounds on the screen) only 72 of our 150 blocks keep a letter; with one round on the screen all 150 do. The strip gives the overview that SO's screenshot does not show. Chrome DevTools does the same: overview above, detail below, a selection that fills a summary.

```
Wide
Fight timeline    [Round | Two rounds | Whole fight]          23.2 s · 147,000 DPS in this round
Whole fight |1 ..:|.. |[2 .:|:.:]|3 ◆ .:|. |4 ..:|. |5 ◆ .:|. |6 ..:|. |   damage; ◆ = differs
            | 25 s        30 s        35 s        40 s        45 s
Nahida      | [ Q ][E]                                                presses
2.5 %       |      ' |      |      |       |      |                   hits, height = damage
            | ▇▁▁▁▁▂▂▂▂▃▃▃▃▄▄▄▄▅▅▅▅▅▅▆▆▆▆▇▇                           energy
Columbina, Lauma, Nefer: the same, 76 px each
▸ Enemy: element and reactions                                         (step 6)
▸ Bonuses: 11, by who gives them                                       (step 6)
------------------------------------------------------------------------------
Nefer · Charged attack · round 2, 34.1–35.2 s · damage · hits · bonuses (step 3)

Phone, 375 px
|1|[2]|3◆|4|5◆|6|      strip, always the full width
(o)| [Q][E]    '  |    portraits stay, lanes scroll sideways, 30 px a second
(o)|    [E][ Q ]  |    four lanes and the strip: 377 px high
[Nefer · C · 34.1 s · 38,200            ^]   the panel sticks to the bottom of the screen
```

- Press a round in the strip: the view goes there. Scroll sideways for the rest.
- Drag along the time axis: DPS of that stretch, in every scale.
- Press a block, a hit or a bonus: the panel explains it.
- On the Rotation tab the timeline stands right under the rounds, above "How often to burst".

Made of `.lanes`, `.lane`, `.seg`, `face`, `tint` and today's energy line, stretch and table of hits. The button "Show damage and bonuses of the round" goes away.

| English | Russian |
| --- | --- |
| Fight timeline | Бой по времени |
| Round / Two rounds / Whole fight | Круг / Два круга / Весь бой |
| Differs from round 2: Columbina bursts | Отличается от круга 2: Коломбина со взрывом |
| Drag along the time to see the DPS of a stretch | Проведите по времени, чтобы узнать DPS отрезка |
| Set off by this press | Вызвано этим нажатием |
| Waiting: skill cooldown, 0.4 s | Ожидание: откат навыка, 0,4 с |
| Element on the enemy / Reactions / Bonuses | Стихия на враге / Реакции / Бонусы |
| Skipped in rounds 2, 4, 6: no energy | Пропущено в кругах 2, 4, 6: нет энергии |

Add "fight timeline" and "wait" to `docs/terms.md`.

**Honesty.** The timeline is one fight with an average delay, the number in the header a mean of many: 142,236 and 140,598 for Nefer. Every DPS on the timeline says "in this fight" / «в этом бою».

## 3. The functions of SO

| SO | Ours now | The question it answers | Verdict |
| --- | --- | --- | --- |
| Whole fight on one scrolling line, rounds marked | one round, "2–6" is wrong for many teams | Is every round the same? | **Differently:** strip plus one round |
| Bursts marked above | none | Who bursts when? | **Differently:** bursts are blocks in the lanes; the strip marks rounds that differ |
| Hits in the lane, also off the field | mixed histogram, hidden | Who deals damage while others act? | **Take**, height = damage |
| Energy under each character | separate rows, hidden | Will the burst be ready? | **Take**, always on |
| Energy switch | none | | **No:** the line takes 16 px |
| Labels of lasting damage | none | Which ability is this? | **Differently:** in the panel; on SO's picture they are cut off |
| Waits and swaps with reason and time | hidden inside blocks | Where do I lose time? | **Take**, step 5 |
| Select an action: hits, bonuses | tooltip only | Why is this hit big or small? | **Take**, step 3 |
| Drag for the DPS of a stretch | yes, on the hidden histogram | How strong is the burst window? | **Take:** move to the axis |
| Element on the enemy, reactions | none | Why was there no reaction, who triggers? | **Take**, folded |
| Bonuses by who gives them | list by share of damage | Is the burst inside the bonus? | **Differently:** by giver, and keep our share of damage |
| Stack levels with numbers | none | When is it at full strength? | **Differently:** height = what the bonus gives at each hit |
| Stats of all four at any moment | none | What are the stats now? | **Differently:** stats of the attacker at the chosen hit; between hits they are not recorded |
| Play in real time | none | How does it feel to play? | **No:** a moving line shows neither the game nor its sound. Back to it if a user asks for practice |
| Full screen | none | More room? | **Not now:** we use the full width already |
| Download every hit | table (CSV) | Check in a spreadsheet | **Keep ours** |
| Frame data, editing timings | none | Is the engine right? | **No:** refused in `interface.md` |

**Where we can be better:** an overview with the rounds that differ; the share of damage of each bonus; the whole damage a press set off; the link from a condition in the text to the rounds where it did not fire.

## 4. Steps

One pull request each, useful alone. First wrong statements, then what every reader sees, then what an editor asks. New engine data comes only when there is a place to show it. If only two are ever built, build 1 and 2. If the user mostly edits, 5 may go before 4.

**1. The whole fight, truthfully. Built 2026-12-30. Medium. Data: in the answer today.** The strip, one scrolling line, three scales, marks on rounds that differ, the timeline moved up on the Rotation tab. Existing details follow the round in view.
- `columbina-illuga-linnea-zibai`: Columbina's burst in rounds 3 and 5 is 1 action away, both rounds are marked with the reason in words. `columbina-lauma-nahida-nefer`: rounds 3–6 have no mark.
- Opens on round 2, with a letter on every block of the Nefer team.
- Rotation tab at 1440×900 with two round cards: all four lanes visible without scrolling the page.
- An edit keeps the scale and the place. At 375 px only the lanes scroll sideways.

**2. Damage and energy in the lane of their character. Built 2026-12-30. Medium. Data: in the answer today.** Who deals damage while others act and whose energy is late, with 0 actions instead of 1.
- Hits after a character leaves the field stand in their lane. Four lanes and the strip take at most 400 px; the histogram and the separate energy rows are gone.
- Dragging the axis gives DPS, seconds and shares "in this fight"; the same works from the keyboard.
- `bennett-fischl-xiangling-xingqiu` (1,186 hits) scrolls smoothly.
- Bonuses stay in one fold below.

**3. Press anything and see why. Built 2026-12-30. Medium. Data: in the trace, not passed on** (element, reactions, stats at a hit, what each bonus gave, the press behind a hit). For a block: the damage it set off, wherever it landed, and what was dealt while it was played. For a hit: ability, damage, element, reaction, stats, bonuses with amounts. For a bonus: the hits it boosted, the rest dimmed.
- One action from a block to its hits and bonuses.
- "Set off by" is not "belongs to": Xingqiu's rain swords come from the attack of Fischl that called them. The panel names both; a hit without a known press says so.
- Left and Right go to the neighbouring action, Up and Down to another character, Escape closes and returns the focus; the lanes are one Tab stop.
- Close hits can be chosen from a list in the panel, so nobody has to press a mark of 2 px.
- The first timeline appears at most 0.3 s later than now (about 0.9 s).
- Built differently: with a hit chosen, the arrows go through hits. The recorder knew only 9 of the stats a bonus can give and nothing of what lowers the enemy's resistance, so the list of bonuses got longer: every element, HP, DEF, Viridescent Venerer, Deepwood Memories and the like. A bonus counts for a hit only if that hit uses the stat.

**4. The text and the timeline are one thing. Built 2026-12-30. Medium to large. Data: the engine now tells which action of the text every press is.** Press a chip and its blocks light up in every round; press a block and its chip does. A conditional chip says where it did not fire.
- For `burst?` the chip names the rounds where it was skipped.
- After an edit the old timeline stays, marked "Calculating…"; the new one keeps the selection if that action still exists.
- The difference is told in words: "Round 2: 0.4 s shorter than before the edit".
- Works for Blocks; in Stellar and gcsl text the text of the round is marked.
- Built differently: a press on a chip does not move the page; the reason and a way to the timeline stand under the keys, and the panel leads back to the rotation. A chip also says why its action was skipped, as far as the page knows: not enough energy and how much there was, not ready, or a condition. What a condition looked at is not recorded.

**5. Where time is lost. Built 2026-12-30. Medium to large. Data: collected by the recorder of the engine.** Blocks end when the action ends, the rest is a hatched gap with its reason; every round has a total: "Waiting: 1.3 s, mostly skill cooldown".
- Block + gap = time to the next press. Every gap over 0.1 s has a reason in words, or honestly "unknown".
- The random input delay is not called a wait. It is the empty space between two blocks, the same everywhere.
- Built differently: a switch has a grey block of its own, from its press until the next press is possible, with the letter of what the character does by themselves on entering. Otherwise block + gap left about 0.3 s, and 1 s with Danica, empty and unexplained.
- The round's waiting and its main reason stand in the line above the lanes; all reasons, round by round, below them.
- Built differently: a stance that allows only some actions, such as Mizuki's, is told apart from waiting, for the character may fight in it by themselves.

**6. The enemy and true bonuses. Built 2026-12-30. Large. Data: recorded by the engine while it plays the shown fight.** A fold with the element on the enemy and reactions; bonuses by giver, with exact spans and a height that grows with the bonus.
- Each heading has its count; both folds are closed on a phone.
- A bonus nobody hits under is visible and marked "no hits under it". The share of damage stays, and orders bonuses inside a group.
- The remaining strength of the element is not drawn: the screen says only when it is there.
- Built differently: both folds are closed everywhere until they are opened, so that the panel stays close to the lanes. A bonus that hits had no use for says so instead of "no hits under it". A bonus
  that acts the whole round without a change has a thin bar. The numbers in the folds are of what is in view, like the line above the lanes.

## 5. For the user to decide

1. **What opens first: one round or two, as in SO?** Proposal: one. Every block stays readable and the strip shows the rest. The price: a burst used every second round is only a mark until pressed. "Two rounds" is one press away.
2. **Are named stacks ("Veil 3") worth hooks in about 29 characters and a dozen weapons?** Proposal: not now, the height of the bonus shows when it is full. Later only for characters whose stacks players count.

## 6. States

Loading: a placeholder of the final height; while editing, the old timeline stays. Error: what failed, and the old timeline marked as old. Fewer than six rounds: "The fight stopped in round 4". No burst in the rotation: no energy line, same height of the lane. A burst that is written but never came: the line stays, because it shows why. An empty stretch: "0 DPS". No reactions: "none".

## 7. Accepted as a whole when

- What Columbina does in round 5: 1 action (today impossible). Who deals the damage at second 40: 0 actions after going to that round. Why this hit is big: 1–2.
- No task of `docs/scenarios.md` got longer; "read a round of a rotation" and "find where a rotation loses time" are added.
- Both themes, both languages, 375 px.

## 8. Not now, and rejected

- **Not now:** play, full screen, dragging blocks to edit, two rotations on one axis (good, after step 4), named stacks, stats between hits, talent icons in blocks.
- **SO's layout as it is:** half of our letters disappear and there is no overview.
- **Only fixing the grouping of round buttons:** small, but some teams get five nearly equal buttons and energy is still cut between rounds. Worth doing at once **if step 1 does not start soon**.
- **Taller blocks with icons:** the user called it only slightly better, and it answers no question.

## 9. What was checked in the code and the engine

- Repeated by a second script: the differences of rounds 2–6 (section 1, point 1). Not repeated: shares off the field, pixel sizes, the 1.7 s.
- The press behind a hit is recorded (`cause`): 503 of 503 hits for Nefer, 1,035 of 1,070 for National (24 of Guoba and 11 of overload have none).
- Element on the enemy: correct spans were rebuilt from the trace of the Nefer fight.
- Waits: the engine raises an event with the reason (swap, skill, burst, energy, stamina, dash) and nobody collects it. Waiting for an animation has no event.
- Exact spans of bonuses: the recorder made 3,719 entries for Nefer and 1,571 for National, so they must be merged before going to the page.
- Step 4: the lexer keeps only the line of a word and the tree of the program keeps no place. It has to be carried to the press without changing any fight or the states the search compares.
- Not known: that Xingqiu's extra 0.40 s is a wait (inferred from equal actions of different length); how smoothly a real phone scrolls; whether the Russian labels fit.
