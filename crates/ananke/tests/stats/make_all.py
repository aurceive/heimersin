"""Builds all.json: every character of the gcsim data at several levels, each with a weapon,
so that every weapon also comes at several levels.

    python make_all.py ../../data/gcsim-data.json > all.json

The reference is made by gcsim: gcsimref stats all.json > all-gcsim.jsonl.
"""
import json
import sys

LEVELS = ["1/20", "20/20", "20/40", "45/50", "60/70", "80/90", "90/90"]
EXTRA = ["100/100", "95/100", "1/1"]

data = json.load(open(sys.argv[1], encoding="utf-8"))
chars = sorted(data["chars"])
weapons = sorted(data["weapons"])
entries = []
n = 0
for i, c in enumerate(chars):
    levels = LEVELS + (EXTRA if i % 10 == 0 else [])
    for k, lvl in enumerate(levels):
        w = weapons[n % len(weapons)]
        wl = LEVELS[(n // len(weapons) + k) % len(LEVELS)]
        n += 1
        cfg = (
            f"{c} char lvl={lvl} cons=0 talent=9,9,9;\n"
            f'{c} add weapon="{w}" refine=1 lvl={wl};\n'
            f"{c} add stats hp=4780 atk=311 atk%=0.466 cr=0.311 em=40 er=0.1;\n"
            "target lvl=100 resist=0.1;\n"
            f"active {c};\n"
        )
        entries.append({"_id": f"{c}-{lvl}-{w}-{wl}", "config": cfg})
json.dump(entries, sys.stdout, indent=1)
sys.stdout.write("\n")
