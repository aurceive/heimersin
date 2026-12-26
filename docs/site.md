# The site

The Base for viewing, with calculations in the visitor's browser. It is static files on Cloudflare Workers, free plan: no server code, no database, no sign-in. **The site is the product; the local app ([app.md](app.md)) is for development and testing** (decided 2026-12-26), so every feature must work here.

## What works

| Feature | On the site |
| --- | --- |
| Base, characters, team pages | Same pages as in the app, data prepared at build time from `base/base.json` |
| Round timeline, copying a config | Calculated by the WebAssembly module in the browser; numbers match the app to the last bit |
| "Calculate more" | Runs in the browser; results stay in that browser |
| My teams | Copy from the Base, build, edit, delete; stored in that browser |
| Characters, weapons and artifacts you own | Imported from a GOOD file or marked by hand; stored in that browser, in the app too |
| Rotation search | Runs in the browser, in passes of rotation and artifact stats; the tab must stay open |

Clearing the browser's site data deletes the visitor's teams and calculations. Calculations by another engine version are not shown.

## How it is built

- `tools/site.sh` builds the module and calls `tools/site.mjs`, which puts everything in `target/site`. It installs Rust if there is none.
- `crates/app/ui/site.js` is added to the page only there. It answers the `/api/…` addresses that the app's server answers. **A page feature that uses a new address needs an answer in `site.js` too.**
- In `base.js`, `site` is true on the site. It only changes wording: nothing on the pages needs the server.

## Deployment

`wrangler.jsonc` holds all settings and runs `tools/site.sh` before a deploy. With the repository connected in Cloudflare (Workers & Pages → Create application → GitHub), every push to `main` rebuilds and publishes the site, so a recalculated Base gets there by itself. The Worker's name in Cloudflare must be `heimersin`, as in `wrangler.jsonc`. No tokens are kept in the repository.

Other branches are built too: Cloudflare puts a preview link in the pull request. If pushes stop starting builds, check that the Cloudflare Workers and Pages app on GitHub still has access to the repository.

View the site locally with `npx wrangler dev`; it needs Node and a POSIX shell (Git Bash on Windows).
