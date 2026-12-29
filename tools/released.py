#!/usr/bin/env python3
"""The order in which the game got its characters, weapons and artifact sets, newest first: the page lists them this way.

Writes crates/app/ui/released.js. Characters come with a date from gi.yatta.moe; weapons and sets with the version of the game
from the open tables of genshin-db, or from the change log of gi.yatta.moe if they are not there yet. Within one version the
rarer comes first, then the later number. Run it after the catalog grows: python3 tools/released.py
"""
import json
import urllib.request
from pathlib import Path

root = Path(__file__).resolve().parent.parent
YATTA = "https://gi.yatta.moe/api/v2"
VERSIONS = "https://raw.githubusercontent.com/theBowja/genshin-db/main/src/data/version"


def get(url):
    with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0"}), timeout=60) as r:
        return json.load(r)


catalog = json.loads((root / "crates/base/data/catalog.json").read_text(encoding="utf-8"))
people = get(f"{YATTA}/en/avatar")["data"]["items"]
log = get(f"{YATTA}/static/changelog")["data"]
unknown = []


def character(x):
    """The Traveler has a date for every element; the twins got it together."""
    number = x["enka"].split("-")[0]
    v = people.get(f"{number}-{x['element']}") or people.get(number) or {}
    if not v.get("release"):
        unknown.append(x["key"])
    return v.get("release") or float("inf"), x["rarity"], int(number)


def thing(part, table):
    logged = {i: [int(v[0]), int(v[1:])] for v, x in log.items() for i in x["items"].get(part, [])}

    def order(x):
        v = [int(n) for n in table[x["key"]].split(".")] if x["key"] in table else logged.get(x["enka"])
        if not v:
            unknown.append(x["key"])
        return v or [99, 0], x.get("rarity", 0), int(x["enka"])
    return order


def newest(items, order):
    keys = [x["key"] for x in sorted(items, key=order, reverse=True)]
    # one Traveler for both twins, as in the lists of the page
    keys = ["traveler" + k.removeprefix("aether").removeprefix("lumine") if k.startswith(("aether", "lumine")) and k not in ("aether", "lumine") else k for k in keys]
    return list(dict.fromkeys(keys))


lists = {
    "characters": newest(catalog["characters"], character),
    "weapons": newest(catalog["weapons"], thing("weapon", get(f"{VERSIONS}/weapons.json"))),
    "sets": newest(catalog["sets"], thing("reliquary", get(f"{VERSIONS}/artifacts.json"))),
}
lines = [
    "'use strict';",
    "// Made by tools/released.py, do not edit. Everything from the newest to the oldest.",
    "",
    "const RELEASED = [",
    *(line for name, keys in lists.items() for line in (f"  // {name}", *("  " + " ".join(f"'{k}'," for k in keys[i:i + 8]) for i in range(0, len(keys), 8)))),
    "];",
    "",
]
(root / "crates/app/ui/released.js").write_text("\n".join(lines), encoding="utf-8", newline="\n")
print(", ".join(f"{len(v)} {k}" for k, v in lists.items()) + f"; release unknown, listed first: {', '.join(unknown) or 'none'}")
