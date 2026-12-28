# User scenarios

The tasks a user comes to the site with, and what each one costs today. A change to the interface
must not make a task longer without saying so in the pull request. When a change makes one shorter
or adds a new task, update this file in the same pull request.

## How they were measured

- 2026-12-28, 1440×900, dark theme, mouse.
- heimersin: the live site built from `main` at `ba498e2`. The Rotation tab was walked with the fix
  for `beginRotation` applied (see below).
- Stellar Optimizer 1.126.2, run from source with the Vite dev server.
- Both had the same made-up inventory: 23 characters, 37 weapons, 260 artifacts. The team was
  Flins C0, Ineffa C1, Columbina C0, Sucrose C2.
- An action is one click, tap or file choice. Scrolling and typing are not counted.
- "Read from the screen" means the controls were seen but the task was not clicked to the end.

## Tasks

| # | Task | Starts on | heimersin | Stellar |
|---|---|---|---|---|
| 1 | Load an inventory file | first visit | 4: Settings, Import, choose the file, Save | not measured (Settings, Database, Upload, file or paste, Update database) |
| 2 | Make a team of four owned characters | any page | 7: My teams, Build from scratch, four characters, Done | 7: Teams, Create team, four characters, Done |
| 3 | See team DPS with a ready rotation | the new team | 2: Rotation, a rotation from the Base | 3: Team optimize, a template, Use this rotation |
| 4 | See team DPS with **your own** gear | the new team | 11: task 3, then "Use my build" in each of four menus, then "Calculate with C0" | 3: the same as task 3, equipped gear is used |
| 5 | Pick the best artifacts and put them on | a team with a DPS | 4: More, Pick my artifacts, Pick, Put into the team | 3: Optimize gear, Start, Equip |
| 6 | Change a character's weapon | the team page | 2: the weapon, the new one (read from the screen after the first) | 3: the character's tab, the weapon, the new one (read from the screen after the second) |
| 7 | Show artifacts of one set | Artifacts | 2: Set, the set | 2: the set field, the set (read from the screen) |
| 8 | Narrow them by main stat | Artifacts | 2: Filters, the stat (read from the screen after the first) | 3: Filters, Main stats, the stat (read from the screen after the first) |
| 9 | Share a team | the team page | 2: the link button, Copy a link to the team | 2: Export team, Copy to clipboard |
| 10 | Find the best known team with a character | any page | 3: Base, Characters in the team, the character | no rotation base |

Not measured: what to farm for a character, and comparing two variants of one team.

## Where heimersin loses

1. **Own gear is not the default** (task 4). A new team uses the builds of the Base even when the
   inventory has the characters' gear. This is the largest gap: 11 actions against 3.
2. **An unsupported constellation hides the DPS** (task 4). With Ineffa at C1 the number disappears
   until the user presses "Calculate with C0".
3. **Picking artifacts is slow** (task 5). One search took about 92 s here and 5.6 s in Stellar.
   The engines and the conditions differ, so the DPS found is not comparable, and the times are only
   a rough guide. #51, which changes this search, was merged while these
   measurements were being taken, so measure the time again.
4. **The result of the search shows one character at a time** (task 5). Stellar shows all four, with
   the gear and the roll quality, on one screen.
5. **The inventory is only partly usable.** 18 of the 23 owned characters are offered for a team, and
   the search knows 7 of the 37 weapons.

## Where heimersin is ahead

- A ready rotation is one action shorter (task 3), and the Base of compared teams has no counterpart
  (task 10).
- The team page is dense: four characters, their gear, stats and the rotation on one screen.

## Bug found while measuring

On a team without a rotation the Rotation tab was empty, and after a reload the page showed
"Something went wrong": `beginRotation` in `ui/rotation.js` referred to `importConfig`, which does
not exist. It now calls `importHere`.
