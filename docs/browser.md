# Counting in the browser

Ananke and pronoia are built for the browser (WebAssembly). The calculations of the base ([base.md](base.md)), the editor and the search on the
[site](site.md) work on this module, without a server.

## How it is made

`crates/web` is the module: questions and answers are lines of JSON. Every thread of the browser has its own copy. In the search one is the
chief and the others are workers; all the logic is in `pronoia` ([search/solve.md](search/solve.md)), the page only passes messages
(`crates/app/ui/search.js`) and replaces threads that failed. The strongest team ([search/teams.md](search/teams.md)) is many small searches, so there
every thread is both the chief and the worker of its own team (`crates/app/ui/strongest.js`).

- **The numbers are the same to the last bit** as in the program.
- **A failure in a fight** stops only its own thread. The rest go on.
- **Threads:** all cores but two, ten at most.

**Traps.** The module has no clock: `Instant` stops the program in the browser, so the page tells the time. `usize` is 32 bits in the browser and 64 in
the program: a random choice made from it sends the search another way. Take the remainder from `u64`.

## Trying it apart from the site

The target `wasm32-unknown-unknown` is needed (`rustup target add wasm32-unknown-unknown`).

```sh
sh tools/web.sh
python -m http.server 4777 --bind 127.0.0.1 --directory target/web
```

Open <http://127.0.0.1:4777/>, paste the build of a team and press «Искать». The page is `crates/web/page`.

## Measurements

2026-12-25, 6 cores and 12 threads, Chromium 156. Records and numbers of DPS are of that day.

| What | Program | Browser | Times longer |
| --- | ---: | ---: | ---: |
| One fight of user, one thread | 2.0 ms | 3.2–3.6 ms | 1.6–1.8 |
| 300 fights of user, 10 threads | 0.13 s | 0.22 s | 1.6 |
| 10 descents of the search at once, user | 6.3 s | 9.9–10.1 s | 1.6 |

- **Size** with the search: 3.3 MB, compressed 0.76 MB. Ten threads start in 0.2 s.
- **Memory:** 9–15 MB per thread. The limit of the browser is about 4 GB per thread.
- **Vector instructions** (SIMD) hardly help, 0–6 %.

**The search from nothing,** a minute and 8–12 s more for the last steps, 10 threads, one run per team:

| Team | Browser | Record | Share |
| --- | ---: | ---: | ---: |
| user | 251 756 ± 198 | 253 317 | 99.4 % |
| Varka | 123 449 ± 61 | 124 027 | 99.5 % |
| Mizuki | 157 952 ± 365 | 160 107 | 98.7 % |

**Not known:** phones and other browsers were not measured; how much a browser slows a tab in the background was not either.
