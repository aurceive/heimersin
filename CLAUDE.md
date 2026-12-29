# Heimersin

Genshin Impact damage engines and the web app on top of them. The map of the repository is in
[README.md](README.md), the list of documents in [docs/README.md](docs/README.md).

This file holds only what every task needs. Details live in the document or the code they belong to.

## Language

- Everything written to the repository is in English: commits, pull requests, comments, new
  documents. The Russian part of `docs/` is old text.
- One thing has one name, listed in [docs/terms.md](docs/terms.md).
- The interface is English first, Russian second, other languages third. The first two must be
  complete.

## Product

- The product is the site ([docs/site.md](docs/site.md)). The local app is for development, so every
  feature must work on the site.
- The page is plain JavaScript with no build step and no dependencies. Keep it that way.
- From other programs take ideas, layout and behavior, never code, images or long texts.

## Work

- The user's decisions and instructions, old ones included, are not law; the user asks for skepticism.
  When there is a reason to doubt one, say so with the evidence and propose an alternative. Without
  a reason, follow it.
- Interface: follow [docs/design.md](docs/design.md) and do not make the tasks in
  [docs/scenarios.md](docs/scenarios.md) longer without saying so.
- Tests: `python tools/test.py`, or with a crate name for a part of them.
- Say "done" only about what you have checked in this change, and say what you did not check.
- How the rules, the reviewer and the skills fit together: [docs/workflow.md](docs/workflow.md).

## Models

Use Sonnet 5.6 (`claude-sonnet-5-6`) for tasks it handles well.
