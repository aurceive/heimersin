"""Characters that gcsim does not have: their numbers from Stellar Optimizer go to the data and the tables of ananke.

    python tools/stellar/add_character.py path/to/stellar-optimizer Name...

Base stats go to crates/ananke/data/gcsim-names.json and gcsim-data.json, talent multipliers to
crates/ananke/src/sim/tables/<name>.rs. After a new export from gcsim, run it again.
"""
import json
import os
import struct
import sys

root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "crates", "ananke")
MAX_LEVELS = [20, 40, 50, 60, 70, 80, 90]
STATS = {"hp": "base_hp", "def": "base_def", "atk": "base_atk", "critRate_": "cr", "critDMG_": "cd", "eleMas": "em", "enerRech_": "er"}
STATS |= {f"{e}_dmg_": f"{e}%" for e in ("pyro", "hydro", "cryo", "electro", "anemo", "geo", "dendro")}
STATS |= {f"{s}_": f"{s}%" for s in ("hp", "atk", "def")}


def bits(x):
    return struct.pack(">d", x).hex()


def insert(d, key, value):
    d[key] = value
    for k in sorted(d):
        d[k] = d.pop(k)


def change(name, f):
    p = os.path.join(root, "data", name)
    text = open(p, encoding="utf8").read()
    d = json.loads(text)
    f(d)
    open(p, "w", encoding="utf8", newline="\n").write(json.dumps(d, ensure_ascii=False, indent="\t") + "\n" * text.endswith("\n"))


for name in sys.argv[2:]:
    key = name.lower()
    folder = os.path.join(sys.argv[1], "engine", "packages", "data", "stats", "Data", "Characters", name)
    x = json.load(open(os.path.join(folder, "data.json"), encoding="utf8"))
    curves = {"4": ("32", "22"), "5": ("31", "21")}[str(x["rarity"])]
    base = {c["key"]: c["base"] for c in x["lvlCurves"]}
    bonus = x["ascensionBonus"]
    promo = []
    for i, level in enumerate(MAX_LEVELS):
        props = [[STATS[s], bits(bonus[s][i])] for s in [*("hp", "def", "atk"), *(s for s in bonus if s not in ("hp", "def", "atk"))] if bonus[s][i]]
        promo.append({"max_level": level, "props": props or None})
    character = {"atk_curve": curves[0], "base_atk": bits(base["atk"]), "base_def": bits(base["def"]), "base_hp": bits(base["hp"]), "def_curve": curves[1],
            "em": bits(float(x["baseStats"].get("eleMas", 0))), "hp_curve": curves[1], "promo": promo, "rarity": x["rarity"]}
    change("gcsim-data.json", lambda d: insert(d["chars"], key, character))
    change("gcsim-names.json", lambda d: (insert(d["char_elements"], key, x["ele"]), insert(d["chars"], key, key)))

    talents = json.load(open(os.path.join(folder, "skillParam.json"), encoding="utf8"))
    out = [f"// Made by tools/stellar/add_character.py from the data of Stellar Optimizer; do not edit.\n\n//! Talent numbers of {name}, in the order of the game: by number, then by talent level minus one.\n"]
    for part in ("auto", "skill", "burst"):
        rows = ["&[" + ", ".join(str(float(v)) for v in row) + "]" for row in talents[part]]
        out.append(f"\npub const {part.upper()}: &[&[f64]] = &[" + ", ".join(rows) + "];\n")
    open(os.path.join(root, "src", "sim", "tables", key + ".rs"), "w", encoding="utf8", newline="\n").write("".join(out))
    p = os.path.join(root, "src", "sim", "tables", "mod.rs")
    t = open(p, encoding="utf8").read()
    if f"pub mod {key};" not in t:
        open(p, "w", encoding="utf8", newline="\n").write(t.rstrip() + f"\npub mod {key};\n")
