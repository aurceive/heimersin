# The structure of the pages

What pages there are and why they are divided this way. How they should look and behave: [design.md](design.md). How the structure was chosen
and what other variants there were: [archive/pages-choice.md](archive/pages-choice.md).

## Two halves

**The Base is shared, the rest is the user's own.** There is no switch "theory / mine" for the whole site: shared things live in the Base, own things in their
sections, and direct buttons lead across. Shared things have their own color.

| Section | Address | What is there |
| --- | --- | --- |
| **Base** | `#base` | teams of the base with their best DPS, filtered by character |
| A team of the base | `#base/<team>/<tab>` | tabs: Team, one per character, Rotation, Analysis, the same as in an own team. Rotation reads the rounds and copies the config. Analysis has what to pull for, what is calculated, "Calculate more" and "Copy and ask". Copying, "Open mine" and "Open in the Base" keep the tab |
| **My teams** | `#own` | own teams in three groups by their [kind](#kinds-of-teams); variants of one kind on the same characters are one stack |
| An own team | `#edit/<variant>/<tab>` | tabs: Team, one per character, Rotation, Analysis. Rotations are kept on Rotation and, when there are several, one is chosen there or on Team. Analysis has the questions about the whole team: what raises its damage, what to pull for, how good the artifacts are, who else could play |
| **Search** | `#search` | the two searches and the [list of their runs](#runs) |
| A strongest team | `#search/team?who=<characters>&main=<one of them>&level=<level>` | the best teams of owned characters around the chosen ones, with rotations ([search/teams.md](search/teams.md)) |
| A better rotation | `#search/rotation/<run>` | one run: its team, the result, the attempts. It exists only in the browser that made it |
| **Characters** | `#characters` | the whole catalog, own characters marked |
| **Weapons** | `#weapons` | the whole catalog, own copies marked; "Mine" lists the copies |
| **Artifacts** | `#artifacts` | the inventory |

Settings are a menu in the header: theme, language, import, export and a backup.

**"What to replace it with" in an own team** ranks weapons, sets and main stats by the damage of the team. For a theoretical character the
stats are fitted to each row (24 rolls of chance, then the usual 300 fights), the teammates stay as they are; "Fit stats when calculating" turns
that off for weapons and sets. Real artifacts are never changed, so a character who wears them has the weapons only.

**The Base's rankings stand in an own team.** A character's tab has the Base's weapons and sets at once, marked "From the Base", when the rotation,
energy, delay, constellations, talents, levels, upgrades and the gear of all four are those of one calculation of the Base. It is matched by
content, so a team built by hand gets them too and no origin is stored. Only differences in percent are shown, and a press puts on the whole build
of the row, teammates included. "Calculate" stays beside the list; its answer takes the place and the Base's list folds under it. Where the
conditions differ there is no list but a line that says what differs, with "Open in the Base". Where only somebody's gear differs, the list of the
nearest calculation is folded, a line names who differs, its rows cannot be pressed, and "Calculate" is the main button. Weapons outside the baseline stand in the same list ([base.md](base.md#trials)). The list stays when the engine is newer
than the calculation (the builds replayed differ by less than half a percent) and names the version that counted it.

**A shared team has a page of its own** (`#take/<code>`, the link made by "Share"): the characters with their gear, the rotations drawn as in the
Base, and "Copy to My teams". The team is in the address itself, so nothing is stored until it is copied. Characters and weapons lead to their windows.

**Every name leads to its home.** A weapon of a team leads to its window; a character of the team, to their tab in it; anybody else, to their page.

**The header of an own team** keeps its seven tabs in sight. Where they do not fit, the characters who are not open show their portrait alone; on a phone
every character does, and Team, Rotation and Analysis are named under their icons. "Duplicate" and "Delete" are in "More". A copy made from the Base
has no own artifacts, so "How good the artifacts are" appears once a character wears pieces of the inventory.

**The menu goes Base, My teams, Search, then the inventory:** Characters, Weapons, Artifacts. Own teams and the search come before the things teams are
made of, as most tasks are done in a team. Up to 1100 px wide the inventory is one item, "Inventory", which opens the list looked at last; the three lists are
tabs above each of them.

**A weapon's window has an address** (`#weapons/<key>`) and behaves as a character's does. It holds the own copies, each with its level,
refinement, wearer and lock changed right there, a button to add one, and the teams of the Base that have the weapon in their best build (other
calculated builds are not looked at). Leading here: a card in either view of "Weapons", the weapon on a card of a team of the Base, the weapon in the
ranking of a character of a Base team, "Weapon page" in a character's window. Inside an own team a press on a weapon still changes it.

**The lists keep their search, filters and order in the address** (`#weapons?q=sky&star=5`): a reload keeps them and a link shows the same list.
Only what differs from the start is written. Changing them replaces the address, so Back leaves the list at once. The menu and the back buttons of
a team lead to a list as it was left; any other link without them shows the whole list. The view (cards or rows) and the open filter panel are
preferences and stay out of the address.

**Back returns and closes.** From a team, Back and the arrow of the page return to the same place of the Base and of My teams. A window without an
address, such as that of an artifact, is closed by Back and the page stays. Back does not lead to a team deleted in the same visit: the list stands there.

**A team that is being counted says so in My teams.** After a change the card shows "Calculating…" until the new number is there, then the number.

**A character's window has an address** (`#characters/<key>`), for any character, owned or not; opening it adds nothing to the inventory. It stands
over the page it was opened from, which stays as it was: Back or closing returns there, with its filters and scroll. Opened by the address alone,
as after a reload, it stands over the list of characters, and closing still goes back to where it was opened from. Every mention of a character
outside a team leads here: a character's card, the owner of a weapon or an artifact (giving the thing to another is a button beside). Inside a team a portrait
leads to the character in that team, and one button there leads here. A card of a team in a list counts as the team: its portraits lead there too.

## Rules of the map

Accepted by the user on 2026-12-30. A flaw of the map is a place that breaks one of them, so a new page is checked against them.

1. **A thing has one home, and every mention leads there.** A character, a team, a weapon and a run each have one place with an address. A
   portrait or a name that cannot be pressed, or that opens something else, is a flaw. Exception: inside a team a portrait leads to the
   character of that team, and from there one link leads to the character's own page.
2. **What you look at decides where things stand; who owns it decides only what can be changed.** The same kind of page has the same tabs in the
   same order in the Base and in My teams.
3. **A question can be asked where it arises, and its answer lives in one place.** Several entrances, one form, one result.
4. **All long calculations behave the same.** They go on when the page is left, are seen in the header, keep the best found after Stop and
   after a reload, and remember what they were started from.
5. **What you see is in the address:** the open thing, the tab and the filters. Reload keeps it, a link shows it to another person, Back closes a window.

Not to be built: a home page (the Base does its work, for people without an account too) and a section for theorycrafters or a switch
"theory / mine". The flaws of the map are not fixed one by one from a list, because they come back with every new page while the cause stays.

**Addresses lead somewhere or are corrected.** An unknown page becomes the Base and an unknown tab the Team tab, with the address changed. The title of
a browser tab names what is open: a team with its tab, a run with its team.

## Long calculations

**What is calculated is not thrown away.** The questions about one team, such as "Who else could play", and the search for the strongest team share one behavior:

- **While it runs** it shows how much is done, about how long is left, the best so far and Stop. Another page can be opened: it goes on, and its team shows it on return.
- **Stop** keeps everything found and says how much was tried. **Continue** does only the rest. A strongest team can go on once its teams have been looked at, which is
  the first of its long parts.
- **A reload or closing the page** asks first. Results are written every few seconds; afterwards the answer says that it was interrupted and offers
  Continue. Nothing starts by itself.
- **An answer belongs to the team.** The last one to each question is kept in this browser for the 20 teams used last, long lists cut to the best 24. When the browser has no
  space, the oldest answers go first, never teams or the inventory.
- **"Pick my artifacts" goes on behind its closed window.** The sign in the header leads back to the team and opens the window, also at the end. The window offers the last pick of
  the team while the team, the inventory and the simulator are the same, also after a reload. If the team has changed while it went, the found pieces are
  counted again on the team as it is now, and the answer says so.
- **An answer for something else stays and says so:** the team, the inventory or the simulator has changed since. Such numbers are not continued, only counted again.

**One line for all of them**, because each takes all the threads. Nothing is refused:

- **One calculation goes at a time.** The next one says "Next in line", starts by itself and can be cancelled until then. Search lists what waits
  and what is paused. After a reload nothing in the line starts.
- **What is asked in place goes before the runs**, for nobody waits 16 minutes for a 7-second answer: the questions about a team, "Pick my artifacts", "Order by team damage",
  "Compare teams". The run (a strongest team, a better rotation, "Calculate more" of the Base) pauses together with its clock, so its time limit stays whole. It finishes the
  pieces in work first, so both may go for up to 9 s.
- **A team's own DPS and its timeline never wait.**
- **The sign before Settings** shows what goes now: a ring, the name, the time left, "+1" for those waiting; up to 1100 px wide without the name. A press leads there. A run that has ended is "done" there until it
  is opened, and so is a pick; one that was stopped is not mentioned.

The code: `crates/app/ui/line.js` is the line and the sign, `answers.js` the questions about a team, `pick.js` the pick, `runs.js` the list of runs; `strongest.js` and `search.js` keep their own runs.

### Runs

A *run* makes a new team or rotation and is started to be left. Everything else asks about one team, and its answer lives beside its question, not in this list.

- **The order:** what runs, what waits, then the newest. A row leads to the run and has Stop, "Do not start" or Continue.
- **The same question again renews its row.** For a rotation the question is the team with its gear, conditions and rotation; what the earlier search has found is where the new one begins.
- **20 runs are kept in this browser.** The oldest ended one makes room; the teams it has saved stay in My teams. The five newest strongest teams keep 40 teams each, the earlier ones 12.
- **A gain no larger than its error is "within the error"**, both over the start and over the last best. Such a rotation is not saved to My teams by itself; the page of the run
  offers to save it.
- **"×" removes a run, with Undo.** Saved teams stay.
- **A run says what has changed since:** the simulator, the inventory, a deleted team. A run of an earlier simulator is not continued, only searched for again.

## Kinds of teams

A team of the Base is shared. In an own team **every character has a source**, and the kind of the team follows from its characters:

| Kind | Its characters | What happens when the inventory changes |
| --- | --- | --- |
| **From the inventory** | all linked | the team changes with it |
| **Mixed** | some linked | the linked ones change, the others stay |
| **Theoretical** | none linked | nothing |

- **A linked character** has the level, constellation, talents, weapon and artifacts of the inventory: what they wear, or owned things picked for this
  team. A change on their page is a change of the inventory. Picked things stay picked when they are leveled.
- **A theoretical character** is a free copy: nothing on their page touches the inventory.
- **The source settles by itself:** a character who joins a team with their gear from the inventory is linked, and one who gets something the user does not own stops being
  linked, with a message and Undo. The switch is for choosing otherwise: a character set to "Theoretical" is never linked by itself.
- **Following replaces the build:** after a change of the inventory the earlier build of a linked character is not kept. So teams saved without a
  source, such as all from before 2026-12-29, stay theoretical until their owner links them. Links and team files carry no source, a backup does.

Why the source is of a character and not of a team: the user wanted linked and theoretical teams, then saw that a mixed one is a kind of its own
(2026-12-29). One rule for a character gives all three kinds without a rule for each. The details of the mixed kind are a first proposal.

## What it stands on

Decided on 2026-12-26 with the user:

- **The model for the look and the set of pages is Stellar Optimizer,** our addition is the shared base. It is the model until we can make
  something better that suits us more; for the look, being recognizable counts too (the user, 2026-12-29).
- **An own team is a workbench:** viewing and editing are one page. Every change is saved and the damage follows; "Undo" goes back. A direction with exceptions:
  rotations, artifacts and several targets are easier to edit as a document, as in Genshin Optimizer (the user, 2026-12-29).
- **Pages take the whole width of the screen.**
- **Theorycrafters without an account of their own are as welcome as players.** The Base is the first page and works without anything of yours.
- **Own does not mean owned.** A team can be made of any characters and weapons, and what you do not have is marked.
- **One catalog, not two:** "Characters" and "Weapons" show everything with a filter for what is yours.

## Where the data live

| Place | What is there |
| --- | --- |
| **Browser** | characters, weapons, artifacts, own teams, builds, drafts, results of "Calculate more" on the site, the last answers about each team and the last 20 runs of the searches |
| **Files of the project** | the shared base |
| **Server** | nothing yet; later published rotations, calculations and users |
| **A file of the user** | a copy or a move to another computer: GOOD for the inventory, "Back up everything" for all |

In the local app own teams are files in `saved` ([app.md](app.md)).

The cost: clearing the browser deletes everything of the user's, so the page reminds about a copy.

## Open

- **Teams on the same characters with different roles** are one team in the Base now (backlog, С6).
- **Where users' rotations will stand** beside those of the search: with the stage of users.
