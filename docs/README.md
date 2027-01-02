# Documents

Start with the [overview](overview.md): what exists, what is proven, what is missing.

The documents are grouped by the kind of knowledge they hold; [knowledge.md](knowledge.md) explains the nine kinds. The reasons for a
choice stay beside the choice. The documents about the present state were checked against the code and the data on 2026-12-29. Old measurements were not run again.
Older documents are in Russian.

## Intention: what we want to make

| Document | About |
| --- | --- |
| [product.md](product.md) | The goals of the app |
| [scenarios.md](scenarios.md) | The tasks of a user, and how many actions each takes |
| [backlog.md](backlog.md) | Tasks, open questions, what is put off |

## Prohairesis: what we chose

| Document | About |
| --- | --- |
| [decisions.md](decisions.md) | What was decided about the app, and which goal it serves |
| [pages.md](pages.md) | The structure of the pages |
| [game-versions.md](game-versions.md) | Versions of the game, upgrades of characters, and how they differ from the engine version |
| [v1.md](v1.md) | The conditions of the fight, the builds and the measure |
| [theory/rotation.md](theory/rotation.md) | What we count as one rotation |

## Organon: how we act

| Document | About |
| --- | --- |
| [CLAUDE.md](../CLAUDE.md), [workflow.md](workflow.md) | Rules of work, roles, skills |
| [knowledge.md](knowledge.md) | The nine kinds of knowledge and how to tell them apart |
| [design.md](design.md) | Principles of the interface and the screen checklist |
| [porting.md](porting.md) | Adding a character, a weapon or a set |
| [terms.md](terms.md) | One name for each thing, in English and Russian |
| [theory/build-rotation.md](theory/build-rotation.md) | How to build a rotation |

## Nomos: how things work

| Document | About |
| --- | --- |
| [theory/rotation-theory.md](theory/rotation-theory.md) | The laws of a rotation |

## Empirics: what is true regardless of us

| Document | About |
| --- | --- |
| [registry.md](registry.md) | Which sources we trust, errors of gcsim, assumptions of the model, what ananke does not do |
| [characters](characters/README.md) | Mechanics of single characters; [ported.md](characters/ported.md): what every ported character was compared with |
| [stellar-optimizer.md](stellar-optimizer.md), [stellar-pages.md](stellar-pages.md) | How Stellar Optimizer works and what pages it has, 2026-12-26 |
| [interface.md](interface.md) | The interface next to other programs: differences, what we do not take, tasks compared |

## Peira: what we tried and measured

Dated records. They are true for the conditions of their day; what is used now is in the documents above and below.

| Document | About |
| --- | --- |
| [search/solve-tests.md](search/solve-tests.md) | Measurements of the present search |
| [search/teams.md](search/teams.md) | The strongest team out of the owned characters: the steps and what each one loses |
| [search/lag.md](search/lag.md) | The random delay: what it cost and changed |
| [search/enemy-hp.md](search/enemy-hp.md) | The HP of an enemy that never dies: ways to choose it, their errors and cost |
| [search/no-energy.md](search/no-energy.md) | The search without energy |
| [search/joint-search.md](search/joint-search.md), [search/wide.md](search/wide.md), [search/human-method.md](search/human-method.md) | Earlier searches: rotation and build together, a beam, pieces |
| [theory/theory-tests.md](theory/theory-tests.md) | How the laws and the definition of a rotation were checked |
| [theory/rotation-space.md](theory/rotation-space.md), [theory/relief.md](theory/relief.md) | The space of rotations and its relief |
| [theory/lines.md](theory/lines.md), [theory/no-fights.md](theory/no-fights.md) | Buffs as lines; judging rotations without a fight |
| [proof/proof-lessons.md](proof/proof-lessons.md) | What the proof taught the search |

## Ergon: what we made

| Document | About |
| --- | --- |
| [overview.md](overview.md) | The state of the project and its criticism |
| [architecture.md](architecture.md) | How the engines are built |
| [journal.md](journal.md) | Damage as a formula, choosing stats, ranking weapons and sets, artifacts from the inventory |
| [search/solve.md](search/solve.md) | The search: a rotation from nothing in a minute |
| [base.md](base.md) | The base of rotations: records, conditions, commands |
| [site.md](site.md) | The site: how it is built and published |
| [browser.md](browser.md) | The engines in the browser |
| [app.md](app.md) | The local app for development |
| [tools](../tools/README.md) | Scripts and programs |

## Karpos: what it produces

| Document | About |
| --- | --- |
| [rotations](../rotations/README.md), `base/base.json` | The rotations found and their numbers |
| [teams.md](teams.md) | How the found rotations are played |
| [proof/proof.md](proof/proof.md) | The proven best rotation of one pair |

## Rationale: why it is so

Only what is too long to stay beside its choice.

| Document | About |
| --- | --- |
| [architecture-options.md](architecture-options.md) | Variants of the engines and why this one, 2026-12-25 |
| [proof/closed-paths.md](proof/closed-paths.md) | Ways to a proof that were tried and closed |

Finished studies, earlier states of documents and removed code: [archive](archive/README.md).
