# Tools

Scripts run from the root of the project with Python 3 (`landscape.py` also needs numpy, `images.py` Pillow). Programs in Rust are built by `cargo build --release` into `target/release`.
How to run each is written at the beginning of its file.

## Every day

| What | Command |
| --- | --- |
| Tests | `python tools/test.py`, or with a crate name for a part of them |
| The site without a server | `site.sh`, `site.mjs`: built into `target/site` ([docs/site.md](../docs/site.md)) |
| Looking at the site in a browser from a script | `ui/open.js`: opens it with a made-up inventory, `ui/inventory.json` |
| The search in the browser apart from the site | `web.sh`: built into `target/web` ([docs/browser.md](../docs/browser.md)) |
| A rotation from nothing with artifacts | `search/pair.py` ([docs/search/solve.md](../docs/search/solve.md)) |

## Data of the page

Run them when the catalog `crates/base/data/catalog.json` grows ([docs/porting.md](../docs/porting.md)).

| Script | What it writes |
| --- | --- |
| `images.py` | portraits, icons of talents, weapons and artifacts |
| `stats.py` | stats of characters, weapons and sets for showing what the user owns |
| `enka.py` | numbers of the game for import by UID |
| `released.py` | the order of release for the lists |

## Folders

| Folder | What is inside |
| --- | --- |
| [gcsim](gcsim) | **Tables** from gcsim: `gen_gcsim.py`, `gen_tables.py`, `gen_falls.py`. **Comparison** with the original gcsim, hit by hit: `upstream/compare.py`, `upstream/make.sh`, `upstream/upstream.patch`. Comparison with the former reference: `ref.sh`, `kit.sh`, `tracediff.sh`, `tracerand.sh`, `trace_diff.py`. `lag.py` writes a rotation with an explicit random delay before every action, so that gcsim counts in our conditions |
| [stellar](stellar) | `add_character.py`: numbers of a character that gcsim lacks |
| [search](search) | `pair.py` and, in gcsim, `gear.py`, `gear_energy.py`: a choice of weapons and sets; `dry.py`: a config for the conditions without energy. The rest are earlier ways, below |
| [study](study) | `laws.py`, `definition.py`: the theory against the KQM database; `landscape.py`, `space_pool.py`: the space of rotations; `relief.py`: the relief and a page with charts; `decompose.py`: damage by contributions of buffs (input: `ledger`); `foresee.py`: the order of edits without a fight (input: `foresee`); `experiments`: patches for measurements, not in the working code |
| [proof](proof) | the proof for Prune + Sucrose: `prove.py`, the prices and the best rotations |

**Earlier ways in `search`,** which `solve` has overtaken: `joint.py`, `wide.py`, `both.py`, `jump.py`, `lean.py`, `orders.py`, `mix.py`, `pool_space.py`. They and the programs `wide`, `rounds`, `construct`, `align`, `seqpolish`, `seqsearch` do
not keep the rounds equal, as is required now ([rotation.md](../docs/theory/rotation.md)). `solve build.txt -from found.txt` or `polish` evens out what they find.

## Programs

| Task | Programs |
| --- | --- |
| **The base** | `base` ([docs/base.md](../docs/base.md)) |
| **The app** | `heimersin` ([docs/app.md](../docs/app.md)) |
| **A rotation** | `solve`: from nothing in a minute; `polish`: improves a ready one; `wide`, `rounds`: a beam and edits of rounds; `construct`: by the steps of the theory; `align`: by lines of buffs |
| **A rotation from pieces** | `genpieces`, `cycles`, `seqpolish`, `seqsearch` |
| **A build** | `artsearch`: artifacts; `ranking`: weapons and sets, one change at a time; `suit`: which rotation to play after a swap; `substats`: the best substats of one character for a list of configs, under any roll standard, by the rules of gcsim ([ranking/varka.py](ranking/varka.py) makes such a list); `energy`: bursts and energy recharge |
| **Measuring** | `score`: DPS; `exact`: the exact mean over all branches; `cover`, `ledger`, `effects`: buffs and contributions; `space`: a small space of rotations; `relief`: the relief; `foresee`: data for judging without a fight |
| **Checking** | `trace`, `gcsimcheck`: comparison with gcsim; `journal`: the damage formula against the fight; `bench`: speed; `prove`: the proof |

`exact`, `effects`, `trace`, `gcsimcheck` and `bench` are from the crate `ananke`, `base` from `base`, `heimersin` from `app`, the others from `pronoia`.
