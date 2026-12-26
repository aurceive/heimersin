"""Weapon stats for the interface: base ATK and the second stat at any level, into `crates/app/ui/arms.js`.

    python tools/weapons.py

The simulator has its own tables and only for the weapons it supports; this file is for showing what the user owns.
The numbers come from gi.yatta.moe, which takes them from the game files.
"""
import concurrent.futures as cf, json, pathlib, sys, urllib.request

root = pathlib.Path(__file__).resolve().parent.parent
catalog = json.loads((root / "crates/base/data/catalog.json").read_text(encoding="utf-8"))
SUB = {"ATTACK_PERCENT": "atk_", "HP_PERCENT": "hp_", "DEFENSE_PERCENT": "def_", "ELEMENT_MASTERY": "eleMas", "CHARGE_EFFICIENCY": "enerRech_", "CRITICAL": "critRate_", "CRITICAL_HURT": "critDMG_", "PHYSICAL_ADD_HURT": "physical_dmg_"}


def get(path):
    url = "https://gi.yatta.moe/api/v2/" + path
    return json.loads(urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0"}), timeout=30).read())["data"]


def one(x):
    try:
        up = get("en/weapon/" + x["enka"])["upgrade"]
    except Exception as e:
        return x["key"], None, str(e)
    atk, *sub = [(p["propType"].replace("FIGHT_PROP_", ""), p.get("initValue", 0), p["type"]) for p in up["prop"]]
    steps = [round(p.get("addProps", {}).get("FIGHT_PROP_BASE_ATTACK", 0), 1) for p in up["promote"]]
    return x["key"], (atk, sub[0] if sub and sub[0][1] else None, steps), None


curves = get("static/weaponCurve")
with cf.ThreadPoolExecutor(8) as ex:
    got = list(ex.map(one, catalog["weapons"]))
bad = [f"{k}: {why}" for k, v, why in got if why]
used = sorted({c for _, v, _ in got if v for c in [v[0][2]] + ([v[1][2]] if v[1] else [])})
# every weapon of a class and rarity gains the same ATK with ascensions, so the steps are kept once too
steps = sorted({tuple(v[2]) for _, v, _ in got if v})
lines = [f"  {k}: " + json.dumps([round(v[0][1], 3), used.index(v[0][2]), steps.index(tuple(v[2]))] + ([SUB[v[1][0]], round(v[1][1], 4), used.index(v[1][2])] if v[1] else []), separators=(",", ":")) for k, v, _ in sorted(got) if v]
table = lambda rows: ",\n".join("  " + json.dumps(r, separators=(",", ":")) for r in rows)
(root / "crates/app/ui/arms.js").write_text(f"""'use strict';
// Made by tools/weapons.py: do not edit by hand.
// [base ATK, its curve, its ascension steps, second stat, its value, its curve]
const ARM_STATS = {{
{chr(10).join(x + "," for x in lines)}
}};
/** Growth by level from 1 to 90. */
const ARM_CURVES = [
{table([[round(curves[str(l)]["curveInfos"][c], 3) for l in range(1, 91)] for c in used])}
];
/** ATK added by ascension, from none to the sixth. */
const ARM_STEPS = [
{table(steps)}
];
""", encoding="utf-8", newline="\n")
print(f"weapons: {len(lines)} of {len(got)}", *bad, sep="\n")
sys.exit(bool(bad))
