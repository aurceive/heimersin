# The main number of an own team says what it stands for

Backlog У1 and У2. Written by the `design-lead` agent on 2026-12-30 from the site built from `e22fc5e`; the Russian wordings are proposals.
Two pull requests: A (small) first, then B (medium). The one that builds the last part deletes this file.

## 1. Problem

- **A ready rotation (task 3).** The label says 148,224 and the team (Flins, Ineffa, Columbina, Sucrose, no inventory) shows 134,454. Only the rotation is taken; Columbina joined with the
  build of her best team, while this calculation has another set. With the calculation's own builds the site gives exactly 148,224. In 24 of the 28 teams of the Base some build differs, and
  21 lose more than 5 %. The worst, Columbina, Lauma, Nahida and Nefer with 140,598, is shown as unplayable.
- **Picked artifacts (task 5).** On a team copied from the Base the window said 36,419 → 49,128, +34.9 %; the header then said a red −66.9 %, against the build of the Base at the start of the visit. What it is
  compared with is named only in a tooltip, which a phone does not have. A team from scratch started empty and never gets a comparison.
- **Substitutes.** Ineffa is C1 and counted as C0. After changing one flower the note about it is gone, although she is still C0. "Use builds from the Base" disappears after a full pick by the same
  check. A weapon the simulator lacks is replaced without a mark on the card. The cause: substitutes are looked for only while the character has exactly what they wear.

## 2. Decision

**A. Substitutes stay visible**

- The note and "Use builds from the Base" depend on what is counted now, worn or picked. A gap leaves the note only when it is really gone: "no artifacts" goes after a pick, C0 for C1 stays.
- The substitute is marked where it stands, on the team page and the character's page, in the existing small dim text and `tag`; the reason stays in the note:
  - weapon card: "instead of your {weapon}" / «вместо вашего: {оружие}»;
  - constellation: "C0, yours is C1" / «C0, у вас C1».
- Theoretical characters get neither.

**B1. A ready rotation brings its builds**

- For "The same team", characters who still have the untouched build they joined with take their build from that calculation. Linked and edited characters keep theirs.
- If the team has several rotations, no builds change, because they are shared by all of them.
- The line under the number says beforehand what will happen:
  - all builds come: "With these builds" / «С этими сборками»;
  - some or none come: "With the builds of the Base; yours stay: Flins, Ineffa" / «Со сборками Базы; ваши останутся: …»;
  - another team: "With Yelan; Sucrose takes her turns" / «С Е Лань; её ходы получит Сахароза». Only the rotation is taken. Word it so that no gender is needed.
- Afterwards a message with Undo: "Builds came with the rotation: Columbina" / «Вместе с ротацией взяты сборки: Коломбина». One Undo returns both.

**B2. The percentage names its baseline**

- By default it compares with the version before the last change that affects the fight, so after "Put into the team" it repeats the window. Changes made to the inventory from this page count too. Typing in one
  field is one change, as in Undo.
- It stands on its own line under the number, on wide screens and phones:

```
              49,128 ± 43 DPS   ↶ ↷ ⋮
 +34.9 % · before the change 36,419 ▾
```

- The line is a button that opens the usual menu (`openMenu`), each entry with its DPS:
  - "Before the last change" / «До последнего изменения»;
  - "Start of this visit" / «Начало захода»;
  - "This version from now on" / «Дальше с этой версией» (moved here from ⋮).
- The choice holds for the visit, and its name is always in the line: "start of the visit 148,224" / «начало захода 148 224», "chosen version …" / «выбранная версия …».
- "Back to the start of this visit" stays in ⋮.

## 3. States

- **Calculating:** the old percentage is not shown beside a new number. The line keeps its height, so the page does not jump.
- **Nothing to compare with** (first playable version, unplayable baseline, after a reload): no percentage. If a start of the visit exists, it can still be chosen.
- **Difference within the error:** dim, as now.
- **After Undo:** the line shows what it showed for that version before.

## 4. Accepted when

**A**

1. Flins, Ineffa, Columbina, Sucrose from the test inventory (`tools/ui`): after changing Ineffa's flower, and after a whole pick, the note still names Ineffa and C1, and "Use builds from the Base" is still there.
2. With an unknown weapon on Ineffa in the inventory, both pages say on the weapon card what it replaces. After "Theoretical" the mark and the note are gone.

**B**

3. Without an inventory, the same team made from scratch: pressing 148,224 gives 148,224. One Undo returns the empty rotation and Columbina's earlier build. Columbina, Lauma, Nahida, Nefer gives 140,598.
4. With the inventory, the same press changes no linked character, and the line said so before the press. A team with two rotations keeps its builds.
5. Copy from the Base, "From my inventory", pick, "Put into the team": the header shows the window's percentage and "before the change" with the window's "Now". "Start of this visit" is 2 actions away.
6. A team from scratch shows a named comparison after its first change that affects the fight.
7. The baseline is readable without hovering at 375 px, in English and Russian, with no horizontal scroll. Tasks 3, 4 and 5 of [scenarios.md](../scenarios.md) keep 2, 2 and 3 actions.

## 5. Not now

- A mark for substitutes on the cards of My teams, where the number also stands as if exact.
- Builds for rotations of a team with another character; better builds for characters when they join a team; a history of versions.

## 6. Rejected

- **Only explaining the 134,454:** honest, but the user pressed 148,224 and would have to copy the team from the Base to get it.
- **Keeping the start of the visit as the default and only naming it:** it still answers a successful pick with a red number.
- **Resetting the start after a big change:** the user cannot guess when that happens.

The cost: someone making many small edits needs two actions once to see the running total again.
