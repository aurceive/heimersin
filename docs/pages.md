# The structure of the pages

What pages there are and why they are divided this way. How they should look and behave: [design.md](design.md). How the structure was chosen
and what other variants there were: [archive/pages-choice.md](archive/pages-choice.md).

## Two halves

**The Base is shared, the rest is the user's own.** There is no switch "theory / mine": shared things live in the Base, own things in their
sections, and direct buttons lead across. Shared things have their own color.

| Section | Address | What is there |
| --- | --- | --- |
| **Base** | `#base` | teams of the base with their best DPS, filtered by character |
| A team of the base | `#base/<team>/<tab>` | tabs: Team, one per character, Calculations |
| **Characters** | `#characters` | the whole catalog, own characters marked |
| **Weapons**, **Artifacts** | `#weapons`, `#artifacts` | the inventory |
| **My teams** | `#own` | own teams; variants on the same characters are one stack |
| An own team | `#edit/<variant>/<tab>` | tabs: Team, one per character, Rotation; several rotations can be kept there, one is chosen |
| **Search** | `#search` | the running search for a rotation |

Settings are a menu in the header: theme, language, import, export and a backup.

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
| **Browser** | characters, weapons, artifacts, own teams, builds, drafts, results of "Calculate more" on the site |
| **Files of the project** | the shared base |
| **Server** | nothing yet; later published rotations, calculations and users |
| **A file of the user** | a copy or a move to another computer: GOOD for the inventory, "Back up everything" for all |

In the local app own teams are files in `saved` ([app.md](app.md)).

The cost: clearing the browser deletes everything of the user's, so the page reminds about a copy.

## Open

- **Teams on the same characters with different roles** are one team in the Base now (backlog, С6).
- **Where users' rotations will stand** beside those of the search: with the stage of users.
