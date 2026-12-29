# heimersin

Damage engines for Genshin Impact and a site on top of them: a shared base of rotations, your own teams, and a search
for better rotations and artifacts. The site is <https://heimersin.aurceive.workers.dev>.

- **ananke** is the simulator. It plays a fight from a gcsim config, and can also return the damage as a formula of the build.
- **pronoia** is the optimizer. With ananke it searches for the best rotation and build. Its answers are the best found,
  not proven, except for one small case ([docs/proof/proof.md](docs/proof/proof.md)).

What exists, how solid it is and what is missing: [docs/overview.md](docs/overview.md).

## Where things are

| Folder | What is inside |
| --- | --- |
| [docs](docs/README.md) | Documents, listed by kind of knowledge |
| [base](docs/base.md) | The shared base of rotations and calculations |
| [rotations](rotations/README.md) | Rotation and build files, one folder per squad |
| [tools](tools/README.md) | Scripts and the list of all programs |
| [crates/ananke](crates/ananke) | The simulator: `src/sim` is the fight, `src/gcsl` the config language, `tests` the references from gcsim |
| [crates/ananke-journal](crates/ananke-journal) | The same sources built so that they record the damage formula ([docs/journal.md](docs/journal.md)) |
| [crates/pronoia](crates/pronoia) | The search: `src/search` and its programs in `src/bin` |
| [crates/base](crates/base) | Records, rules and calculations of the base |
| [crates/app](crates/app) | The page (`ui`) and the local server for development |
| [crates/web](crates/web) | The WebAssembly module and the small server code of the site |

## Build and test

Rust (stable) and Python 3 are needed.

```sh
python tools/test.py            # everything
python tools/test.py ananke     # one crate
```

Programs take up to 10 threads (`RAYON_NUM_THREADS`; by default two fewer than the machine has) and up to 5.5 GB of
heap. At the limit a program stops with `memory limit reached`; `ANANKE_MEM_GB` changes the limit.

The app on your own computer: [docs/app.md](docs/app.md). The site: [docs/site.md](docs/site.md).

## License

None yet: the code is not for distribution, all rights are reserved.
