# Brief: the map of the site

**Accepted by the user on 2026-12-30.** What stands on the site now is in [pages.md](../pages.md). When a step is built,
its result moves there and leaves this file; the last step deletes it. The tasks are М9–М14 in the [backlog](../backlog.md#map-of-the-site).

## Problem

The user: the map of the site, that is the graph of pages and functions, needs a huge number of big and small changes, and a system for them.

The site is divided by lists of things (characters, weapons, artifacts), while people come with a question about a character or a team. 13 of
the 18 tasks in [scenarios.md](../scenarios.md) are done in an own team. Most small flaws of the map come from five causes, so the causes are
fixed first and each gives a rule by which the small ones are found.

## Rules of the map

1. **A thing has one home, and every mention leads there.** A character, a team, a weapon and a run each have one place with an address. A
   portrait or a name that cannot be pressed, or that opens something else, is a flaw. Exception: inside a team a portrait leads to the
   character of that team, and from there one link leads to the character's own page.
2. **What you look at decides where things stand; who owns it decides only what can be changed.** The same kind of page has the same tabs in the
   same order in the Base and in My teams.
3. **A question can be asked where it arises, and its answer lives in one place.** Several entrances, one form, one result.
4. **All long calculations behave the same.** They go on when the page is left, are seen in the header, keep the best found after Stop and
   after a reload, and remember what they were started from.
5. **What you see is in the address:** the open thing, the tab and the filters. Reload keeps it, a link shows it to another person, Back closes a window.

## The map to reach

```
Base               #base?<filters>
  Team             Team | each character | Rotation | Analysis      read only, "Copy to My teams" keeps the tab
My teams           #own?<filters>
  Team             the same tabs, everything can be changed
Search             #search
  Ask              Strongest team | Better rotation
  Runs             running and finished: the team it came from, the result
------------------ inventory; one item, "Inventory", on a phone, with three tabs inside
Characters         the whole catalog, Mine / All
  Character        #characters/<key>: build, teams (mine, then the Base), Strongest team, New team
Weapons            the whole catalog, Mine / All
  Weapon           #weapons/<key>: own copies, who wears them, Base teams that use it
Artifacts          own ones
  Artifact         a window
Settings           language, theme, import, export, backup
```

- **Analysis** holds what is asked about a finished team. In an own team: What raises the team's damage, Who else could play, What to pull for. In
  the Base: today's Calculations.
- **The choice of a rotation** stands on the Team tab of both kinds of teams.
- A character, a weapon and an artifact stay windows over their list; the first two get an address. A page of their own would lose the place in the list.

## What each mention does

| Mention | Now | Should lead to |
| --- | --- | --- |
| Team in a run of the search | nothing | the team it was started from |

A card of a team in a list counts as inside the team (2026-12-30): its portrait leads to that character of that team, and from there one button
leads to the character's page. Portraits take about half of a card, and a press on a card is meant to open the team.

## Order

Each step is useful alone. A wrong thing goes first, then what makes later steps cheaper.

| Step | Task | Size |
| --- | --- | --- |
| 1 | М1, the links of a new team led to an empty editor: fixed in #97 | small |
| 4 | М5 Search as a place for questions and runs: built, see [Long calculations](../pages.md#long-calculations) | large |
| 5 | М6 one skeleton for both kinds of teams; М7 rankings of the Base in an own team: built, see [pages](../pages.md#where-things-are) | large |
| 6 | A walk through the whole map by the five rules: done, what it found is М9–М14 of the [backlog](../backlog.md#map-of-the-site) | medium |

"Strongest team" is a tab of Search, which is its place here, and a character's window leads to it. My teams has a button to it too.

## What gets longer

- What raises the damage, Who else could play and What to pull for move from the foot of the Team tab to a tab: one press instead of scrolling.

## Rejected

- **A home page, as in Stellar Optimizer:** the Base does its work, for people without an account too.
- **A section for theorycrafters or a switch "theory / mine":** refused before with the user, and nothing here speaks for it.
- **Fixing the flaws one by one from a list:** they come back with every new page, because the causes stay.

## What this stands on

The site was built from `8aa4bf5` and walked with the made-up inventory at 1440×900, by `design-lead` and separately by the design thread.
Seen by both: the links of a new team, the character's window without an address, the owner's name, filters lost on reload, the empty Weapons page, different tabs. Seen by
`design-lead` only: Search after a reload, the numbers of the Base missing in a copy, the width of the navigation on a phone. Not walked: a
shared link, Compare, many own teams.

Walked again at PR 116, after the steps were built, by `design-lead` with an inventory at 1440 px and without one at 375 px. The design thread repeated the main findings: the place in
the list lost on Back, Back leaving the page under a window, the old DPS in My teams, the weapon of a Base team. Not walked: a strongest team to its end, Compare, the light theme,
mixed teams, import from a showcase, many own teams.
