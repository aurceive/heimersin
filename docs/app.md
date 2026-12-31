# The local app

The pages of the site on your own computer, for development and checking. **The product is the site** ([site.md](site.md)), so a new feature must work
there; nothing is made only for the app.

## Start

```powershell
heimersin
```

- **It works from any folder:** it starts the server and opens <http://127.0.0.1:4774/>. If the server already runs, it only opens the page.
- **To stop:** `Ctrl+C` in its window, or close the window.
- **To update** after changes in the project: `heimersin update`, a few minutes. A running server stays on the old version until it is restarted.
- **To bring the command back** if it is lost: `.\heimersin.cmd install` from the folder of the project.

| Flag | What it does |
| --- | --- |
| `-port 4774` | another port |
| `-quiet` | does not open the browser |
| `-dev` | takes the page from `crates/app/ui`, not from the program: for editing |

## How it behaves

**DPS** is the mean of 300 check rolls, the same number as `score -rot 6` gives, under the conditions of [v1.md](v1.md). An own team can change them.

**The search** starts with "Find a better rotation" and runs in the browser ([browser.md](browser.md)), so the tab must stay open. It changes the rotation and
the rolls of standard artifacts, not weapons, sets or artifacts from the inventory. Every improvement is written to "My teams" at once. One search runs at a time.

**The fight timeline** shows one fight without chance, with the average delay before every action, so its numbers differ a little from the DPS of the team, a mean of many. A round is marked
when its skills or bursts are not those of round 2; normal attacks and dashes are not compared. The bars of hits grow with the square root of the damage: with equal steps one great hit flattens all the others.
It opens on round 2 alone, with the strip of the whole fight above it: at the scale where 2.3 rounds fit on the screen only half of the blocks keep a letter. A character has a line of energy if
the rotation asks for their burst, also when it never came, because the line shows why. The first timeline must not appear more than 0.3 s later for what is added to it.

A press, a hit or a bonus can be chosen; the panel under the lanes (`why.js`) says what it did and why. The numbers come from the recorder of the engine (`attach_ledger`): the stats are those
of the moment the hit took them, not of the moment it landed, and a bonus is listed only if the hit uses what it gives. "Set off by" is the press that began the chain, not the owner of the
hit: Xingqiu's rain swords come from the attack of whoever is on the field. A lunar reaction is made of the damage of several characters, so it has no stats of its own. An effect that a new cast prolongs belongs to the last cast that did so.

**Find damage** lights up every hit of one kind in the lanes and in the strip of the whole fight, and its numbers are of the whole fight too. The kind is the one the game counts the hit as (`kind` in
`eval.rs`), not the key that was pressed: most of Nefer's charged attacks are Lunar-Bloom damage. A reaction that makes a hit stronger, such as Vaporize, is a separate list, so a hit stands in both.

The lanes and the strip follow the mouse while the button is held (`byDrag`); a drag along the time measures a stretch. A finger scrolls the lanes by itself.

A block ends when the animation of its action allows the next press; the time from there to the press is a gap with its reasons (`lost` in `line`, `waitsOf`). The input delay is told apart (`delay`): it is the space between two blocks.
An animation whose length a kit changes while it plays, as Sandrone's beam, counts until it lets the press through.
A switch has a grey block of its own, or the time after its press would look like an empty hole. A stance that allows only some actions, such as Mizuki's, is told apart from waiting: the character may
fight in it by themselves.

The keys of a rotation and the blocks of its timeline light up each other (`link.js`): the engine tells for every press which action of the text it is, counted from the start (`place` in `line`).
The page counts the same way (`placesOf`), so a change of how `attack:3` or `burst?` is unfolded has to be made in both.

**A rotation as text** is colored by `ink.js`: the field's own letters are clear and a colored copy lies over it, so both must have the same font and wrapping.
What it cannot read is underlined, by the same rules as in `stellar.js`. Turns and actions are dragged by `drag.js`, with a mouse or a pen: by touch a drag scrolls the page.
A press on a key under the rounds while the caret is in a text writes there (`typein.js`): as text and not through the tree, or the notes and spacing the user typed would be lost.
Every part of a rotation has a field of its own (`rotationField`). When parts are set apart or joined all is drawn anew, so the browser has nothing to undo there: Ctrl+Z in a field nobody typed in goes to the undo of the team.

**The reference** (`guide.js`) tells how a rotation is written and what a condition can ask. The words for each character are in `asks.js`, one line for a status or a number of the kit; bonuses come from the
fight on the screen, only those that end (`lasts` in `ribbon.buffs`), because the engine answers 0 for a status without an end. A new kit needs its lines there: `tools/asks_test.mjs` finds a status that is neither
there nor in its list of internal ones, and `crates/ananke/tests/asks.rs` asks the engine every line.

**The bonuses,** in a fold under the lanes, stand by who gives them: the character whose talent it is or who carries the weapon or the set. What nobody carries, such as a resonance, belongs to the
whole team. The engine watches them while it plays the shown fight (`attach_watch` in `trace.rs`), so their time does not depend on hits. Limits:

- a bonus is asked for its amount every 6 frames, so an edge may be off by 0.1 s;
- a bonus to attacks or reactions is asked about the attack it helped the most, found in the fights played for the shares; if it helps others differently, the height does not say so;
- the share is the damage of the round that the bonus strengthened, not what it added;
- many kits add a number counted from HP, DEF or mastery, and the engine keeps only the sum. From what stat it comes is a list by character in `eval.rs` (`flat_from`); a test fails when
  a kit adds such a number and is not there. A number from a teammate or a weapon is not traced to the stat it comes from;
- a bonus that no hit used is asked what it would give to an attack of any kind; if it gives nothing to any, the row says that its condition was not met.

**On the enemy,** in the other fold: when each element is on the first enemy, and every reaction. How strong the element is there is known but not shown.

**When a character is replaced,** the new one takes the turns of the old one: common actions stay, special ones are removed, bursts become "if ready". If someone is removed, the
editor says whose turns are missing and offers a fix. This works inside conditions and loops too; only a round with variables or functions is left as it is.

**An incomplete team** is counted by the same rules. Resonance needs four. One character has no swaps, and the round is from cast to cast that had both the skill and the burst
([theory/rotation.md](theory/rotation.md)).

**Unfinished work is saved as it is:** an empty team, a part of the rounds, extra rolls.

## Where things are

| Place | What is there |
| --- | --- |
| `saved` | own teams: usual gcsim configs with a name and a result in the first lines. Not in git. Unfinished ones and those with several rotations have a line `# черновик:` |
| `saved/trash` | deleted ones: a file can be moved back to `saved` |
| `.app` | the working version, `heimersin` and `engine.wasm`. Apart from `target`, so building the project does not disturb it |
| browser | unsaved edits; own characters, weapons and artifacts |

## How it is made

`crates/app`: the server is on the standard library, the page has no build step.

- **A result is counted by a separate process** (`heimersin eval`), 90 s at most. An error in the fight, an endless loop or a lack of memory does not stop the server.
- **The search and the calculations for the base run in the browser.**
- **Only this computer:** the server listens on 127.0.0.1 and refuses requests with another `Host` or `Origin`.
- **Translation both ways is exact:** a record taken apart by the page and put together again gives the same DPS in every fight (`tests/app.rs`).
- **The catalog** is `crates/base/data/catalog.json`: 138 characters, 256 weapons, 57 sets with their names, elements, types and rarity. The page marks what ananke does not know; a test compares the catalog
  with the simulator. A new thing has only to appear in ananke ([porting.md](porting.md)).

**A copied config gives another DPS in gcsim itself,** because gcsim has no random delay. `tools/gcsim/lag.py` adds it.
