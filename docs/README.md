# Documents

Start with the [overview](overview.md): what exists, what is proven, what is missing.

The documents are grouped by what kind of knowledge they mostly hold; [workflow.md](workflow.md#eight-kinds-of-knowledge)
explains the eight kinds. Many older documents mix them: the last column says what else is inside.

## Intention: what we want

| Document | About | Also holds |
| --- | --- | --- |
| [product.md](product.md) | What the app is for, its parts, what is still to decide | rationale |
| [scenarios.md](scenarios.md) | The tasks of a user | ergon: how many actions each takes now |
| [pages.md](pages.md) | The structure of the pages | rationale: the variants and the choice |
| [v1.md](v1.md) | The task of the optimizer: input, variables, goal | rationale |
| [theory/rotation.md](theory/rotation.md) | What we count as one rotation | rationale; ergon: where it is in the code |
| [search/lag.md](search/lag.md) | The condition of a random delay before actions | peira: what it costs; ergon: what it changed in the search |
| [search/no-energy.md](search/no-energy.md) | The conditions without energy | peira; nomos: how the rotation changes |
| [backlog.md](backlog.md) | Tasks and decisions | rationale |
| [questions.md](questions.md) | Open questions about the optimizer | |

## Organon: how we act

| Document | About | Also holds |
| --- | --- | --- |
| [CLAUDE.md](../CLAUDE.md), [workflow.md](workflow.md) | Rules of work, roles, skills | |
| [design.md](design.md) | Principles of the interface and the screen checklist | |

How to build a rotation by hand is a section of [theory/rotation-theory.md](theory/rotation-theory.md), and the
rules for porting a new character are a section of [journal.md](journal.md).

## Nomos: how things work

| Document | About | Also holds |
| --- | --- | --- |
| [theory/rotation-theory.md](theory/rotation-theory.md) | The laws of a rotation | organon: how to build one; peira: how the laws were tested |
| [theory/rotation-space.md](theory/rotation-space.md) | How the space of rotations is arranged | peira |

## Empirics: what is true regardless of us

| Document | About | Also holds |
| --- | --- | --- |
| [registry.md](registry.md) | Differences between gcsim and the game, assumptions of the model | ergon: our debts; rationale: what we keep and why |
| [characters](characters/README.md) | Mechanics of single characters | |
| [stellar-optimizer.md](stellar-optimizer.md), [stellar-pages.md](stellar-pages.md) | How another program works | rationale: what to take from it |

## Peira: what we tried and measured

| Document | About | Also holds |
| --- | --- | --- |
| [proof/proof-lessons.md](proof/proof-lessons.md) | What the proof taught the search | nomos |
| [theory/relief.md](theory/relief.md) | The relief of the space of rotations | nomos |
| [theory/lines.md](theory/lines.md) | Buffs and damage as lines | nomos; ergon: the `align` tool |
| [theory/no-fights.md](theory/no-fights.md) | Judging rotations without a fight | nomos |
| [search/joint-search.md](search/joint-search.md) | Searching for a rotation and a build together | ergon: the earlier search |
| [search/wide.md](search/wide.md) | A beam search over the whole fight | ergon: the earlier search |

## Ergon: what we made

| Document | About | Also holds |
| --- | --- | --- |
| [overview.md](overview.md) | The state of the project and its criticism | karpos: old results |
| [architecture.md](architecture.md) | How the engines are built | rationale |
| [journal.md](journal.md) | Damage as a formula | organon: rules for new characters |
| [search/solve.md](search/solve.md) | The search: a rotation from scratch in a minute | nomos: why it works; peira |
| [search/human-method.md](search/human-method.md) | An earlier search, from pieces | organon: how people do it; peira |
| [browser.md](browser.md) | The engines in the browser | peira |
| [site.md](site.md) | The site: what works, how it is built and published | |
| [app.md](app.md) | The local app for development | |
| [base.md](base.md) | How the base of rotations works and checks a record | |
| [tools](../tools/README.md) | Scripts and programs | |
| [interface.md](interface.md) | Our screens next to other programs | empirics: what the others do; rationale: what we left out |

## Karpos: what it produces

| Document | About | Also holds |
| --- | --- | --- |
| [rotations](../rotations/README.md), `base/base.json` | The rotations found and their numbers | |
| [squads.md](squads.md) | Ported teams and their first results, older than the current ones | ergon: what was ported; peira |
| [proof/proof.md](proof/proof.md) | The proven best rotation of one pair | ergon: how it was proven; peira: how it was checked |

## Rationale: why it is so

Mostly it stays beside what it explains. These documents hold little else.

| Document | About | Also holds |
| --- | --- | --- |
| [architecture-options.md](architecture-options.md) | Variants of the engines and why this one | peira |
| [proof/closed-paths.md](proof/closed-paths.md) | Ways to a proof that were tried and closed | peira |
| [progress.md](progress.md) | The log of one long session | peira |

Finished studies with full tables, and removed code: [archive](archive/README.md).
