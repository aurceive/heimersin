#!/usr/bin/env python3
"""Numbers of the game for reading a character showcase from Enka.Network (crates/app/ui/enka.js).

Writes crates/app/ui/ids.js: which character an avatar number is with the numbers of its three talents in our order (attack,
skill, burst), and which set a set number is. Ours come from crates/base/data/catalog.json, the talents' from the open tables
of Enka.Network. Run it after new characters or sets are added to the catalog: python3 tools/enka.py
"""
import json
import urllib.request
from pathlib import Path

root = Path(__file__).resolve().parent.parent
TABLE = "https://raw.githubusercontent.com/EnkaNetwork/API-docs/master/store/gi/avatars.json"

catalog = json.loads((root / "crates/base/data/catalog.json").read_text(encoding="utf-8"))
with urllib.request.urlopen(urllib.request.Request(TABLE, headers={"User-Agent": "genshin-team-calculator"}), timeout=60) as r:
    table = json.load(r)

characters, missing = {}, []
for x in sorted(catalog["characters"], key=lambda x: x["enka"]):
    avatar = x["enka"].split("-")[0]
    # only the Traveler has a talent set for every element
    traveler = x["key"].startswith(("aether", "lumine"))
    number = x["enka"] if traveler else avatar
    order = (table.get(x["enka"]) or table.get(avatar) or {}).get("SkillOrder", [])
    if len(order) != 3:
        missing.append(x["key"])
        continue
    key = "traveler" + x["key"].removeprefix("aether").removeprefix("lumine") if traveler else x["key"]
    characters[number] = [key, *order]
sets = {x["enka"]: x["key"] for x in sorted(catalog["sets"], key=lambda x: x["enka"])}

lines = [
    "'use strict';",
    "// Made by tools/enka.py, do not edit. Numbers of the game for reading a character showcase (enka.js).",
    "",
    "/** By avatar, for the Traveler with the talent set: [character, attack, skill, burst]. */",
    "const AVATARS = {",
    *(f"  '{n}': {json.dumps(v)}," for n, v in characters.items()),
    "};",
    "/** Artifact sets. */",
    "const RELICS = {",
    *(f"  {n}: '{k}'," for n, k in sets.items()),
    "};",
    "",
]
(root / "crates/app/ui/ids.js").write_text("\n".join(lines), encoding="utf-8", newline="\n")
print(f"{len(characters)} characters, {len(sets)} sets; without talents: {', '.join(missing) or 'none'}")
