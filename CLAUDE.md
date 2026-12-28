# Heimersin

Genshin Impact damage engines and the web app on top of them. `crates/ananke` is the
simulator, `crates/pronoia` the optimizer, `crates/app/ui` the page, `crates/web` the site.
The map of the repository is in [README.md](README.md).

## Language

- Everything written to the repository is in English: commit messages, pull request titles and
  descriptions, code comments, new documents. Much of `docs/` is still Russian; that is old text.
- The interface is English first, Russian second. Write English in the code as `T('…')` and add
  the Russian translation to `crates/app/ui/i18n.js`.

## Product

- The product is the site ([docs/site.md](docs/site.md)). The local app is for development, so
  every feature must work on the site: a new `/api/…` address also needs an answer in `ui/site.js`.
- A new file in `crates/app/ui` must be listed in `index.html`, in `crates/app/src/api.rs` and in
  `tools/site.mjs`.
- The page is plain JavaScript with no build step and no dependencies. Keep it that way.
- Stellar Optimizer is the reference for look and convenience. It is AGPL-3.0: take layout, sizes
  and behavior, never its code, images or long texts.

## Checks

- Tests: `python tools/test.py` (or `python tools/test.py heimersin` for the app alone).
- See the app: `heimersin -dev` serves `crates/app/ui` from disk. The site: `npx wrangler dev`.

## Interface work

1. Read [docs/design.md](docs/design.md) before changing the page.
2. Find the user tasks you touch in [docs/scenarios.md](docs/scenarios.md). A change must not add
   steps to any of them without saying so in the pull request.
3. Before saying it is done, look at the changed screens in a browser at 1440 px and 375 px, in
   both themes, and go through them with the keyboard. Say what you did not check.
4. When the user corrects something about the interface, add the rule and its reason to
   `docs/design.md` in the same change.

## Models

Use Sonnet 5.6 (`claude-sonnet-5-6`) for tasks it handles well.
