"""Stats of all characters, weapons and sets for the interface, into `crates/app/ui/stats.js`.

    python tools/stats.py

The simulator has its own tables and only for what it supports; this file is for showing what the user owns.
The numbers come from gi.yatta.moe, which takes them from the game files.
"""
import concurrent.futures as cf, json, pathlib, re, sys, urllib.request

root = pathlib.Path(__file__).resolve().parent.parent
catalog = json.loads((root / "crates/base/data/catalog.json").read_text(encoding="utf-8"))
SUB = {"ATTACK_PERCENT": "atk_", "HP_PERCENT": "hp_", "DEFENSE_PERCENT": "def_", "ELEMENT_MASTERY": "eleMas", "CHARGE_EFFICIENCY": "enerRech_", "CRITICAL": "critRate_", "CRITICAL_HURT": "critDMG_", "HEAL_ADD": "heal_",
       "PHYSICAL_ADD_HURT": "physical_dmg_", "FIRE_ADD_HURT": "pyro_dmg_", "WATER_ADD_HURT": "hydro_dmg_", "ELEC_ADD_HURT": "electro_dmg_", "ICE_ADD_HURT": "cryo_dmg_", "WIND_ADD_HURT": "anemo_dmg_", "ROCK_ADD_HURT": "geo_dmg_", "GRASS_ADD_HURT": "dendro_dmg_"}
# two pieces of a set, when they simply add a stat
TWO = {"ATK": "atk_", "HP": "hp_", "Max HP": "hp_", "DEF": "def_", "Energy Recharge": "enerRech_", "Elemental Mastery": "eleMas", "Increases Elemental Mastery by": "eleMas", "CRIT Rate": "critRate_", "Character Healing Effectiveness": "heal_", "Healing Bonus": "heal_", "Physical DMG": "physical_dmg_"}
for e in ["pyro", "hydro", "electro", "cryo", "anemo", "geo", "dendro"]:
    TWO[f"{e.capitalize()} DMG Bonus"] = f"{e}_dmg_"


def get(path):
    url = "https://gi.yatta.moe/api/v2/" + path
    return json.loads(urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0"}), timeout=30).read())["data"]


def upgrade(kind, id):
    up = get(f"en/{kind}/{id}")["upgrade"]
    return [(p["propType"].replace("FIGHT_PROP_", ""), p.get("initValue", 0), p["type"]) for p in up["prop"]], [{k.replace("FIGHT_PROP_", ""): v for k, v in p.get("addProps", {}).items()} for p in up["promote"]]


def talents(id):
    """Names of the normal attack, the skill and the burst, in English and Russian."""
    def names(lang):
        t = get(f"{lang}/avatar/{id}")["talent"].values()
        return [x["name"] for x in [*[x for x in t if x["type"] == 0][:2], *[x for x in t if x["type"] == 1][:1]]]
    return list(zip(names("en"), names("ru")))


def named_talents(x):
    base = x["enka"].split("-")[0]
    return re.sub(r"^(aether|lumine)", "traveler", x["key"]), talents(f"{base}-{x['element']}" if x["key"].startswith("lumine") else base)


def load(job):
    kind, key, id = job
    try:
        return kind, key, upgrade(kind, id), None
    except Exception as e:
        return kind, key, None, str(e)


jobs = [("weapon", x["key"], x["enka"]) for x in catalog["weapons"]] + [("avatar", re.sub(r"^(aether|lumine)", "traveler", x["key"]), x["enka"].split("-")[0]) for x in catalog["characters"] if not x["key"].startswith("aether")]
with cf.ThreadPoolExecutor(8) as ex:
    got = list(ex.map(load, jobs))
    skills = dict(sorted(ex.map(named_talents, [x for x in catalog["characters"] if not x["key"].startswith("aether")])))
bad = [f"{k}: {why}" for _, k, _, why in got if why]
arms, characters = ({k: v for g, k, v, _ in sorted(got, key=lambda x: x[1]) if g == kind and v} for kind in ["weapon", "avatar"])

used = sorted({p[2] for v in arms.values() for p in v[0] if p[1]})
steps = sorted({tuple(round(s.get("BASE_ATTACK", 0), 1) for s in v[1]) for v in arms.values()})
curves, grown = get("static/weaponCurve"), get("static/avatarCurve")
grow = sorted({p[2] for v in characters.values() for p in v[0]})


def arm(v):
    (_, atk, c), *sub = v[0]
    line = [round(atk, 3), used.index(c), steps.index(tuple(round(s.get("BASE_ATTACK", 0), 1) for s in v[1]))]
    return line + ([SUB[sub[0][0]], round(sub[0][1], 4), used.index(sub[0][2])] if sub and sub[0][1] else [])


def person(v):
    by, last = {p[0]: p for p in v[0]}, v[1][-1]
    line = [x for s in ["BASE_HP", "BASE_ATTACK", "BASE_DEFENSE"] for x in (round(by[s][1], 3), grow.index(by[s][2]), round(last[s], 2))]
    own = next(((SUB[k], round(x, 4)) for k, x in last.items() if k in SUB), None)
    return line + list(own or [])


sets = {}
listed = get("en/reliquary")["items"]
for x in sorted(catalog["sets"], key=lambda x: x["key"]):
    text = next(iter((listed.get(x["enka"]) or {}).get("affixList", {}).values()), "")
    text = re.sub(r"^Gain a (\d+%) (.+?)\.?$", r"\2 \1", text.strip()).replace(" is increased by", "")
    m = re.fullmatch(r"(.+?) ?\+? ?(\d+)(%?)\.?", text)
    if m and m[1].strip() in TWO:
        sets[x["key"]] = [TWO[m[1].strip()], int(m[2])]
    else:
        print("not a plain stat:", x["key"], "|", text[:90])

rows = lambda t: "\n".join("  " + json.dumps(r, separators=(",", ":")) + "," for r in t)
named = lambda t: "\n".join(f"  {k}: {json.dumps(v, separators=(',', ':'), ensure_ascii=False)}," for k, v in t.items())
table = lambda src, names, top: rows([round(src[str(l)]["curveInfos"][c], 3) for l in range(1, top + 1)] for c in names)
top = max(int(l) for l in grown)
(root / "crates/app/ui/stats.js").write_text(f"""'use strict';
// Made by tools/stats.py: do not edit by hand.
/** [base ATK, its curve, its ascension steps, second stat, its value, its curve] */
const ARM_STATS = {{
{named({k: arm(v) for k, v in arms.items()})}
}};
/** Growth of weapons by level from 1 to 90. */
const ARM_CURVES = [
{table(curves, used, 90)}
];
/** ATK added by ascension, from none to the sixth. */
const ARM_STEPS = [
{rows(steps)}
];
/** [HP, its curve, added by all ascensions, the same for ATK and for DEF, ascension stat, its value] */
const CHARACTER_STATS = {{
{named({k: person(v) for k, v in characters.items()})}
}};
/** Names of the normal attack, the skill and the burst: [English, Russian] each. */
const CHARACTER_TALENTS = {{
{named(skills)}
}};
/** Growth of characters by level from 1. */
const CHARACTER_CURVES = [
{table(grown, grow, top)}
];
/** Two pieces of a set that simply add a stat. */
const SET_STATS = {{
{named(sets)}
}};
""", encoding="utf-8", newline="\n")
print(f"weapons: {len(arms)}, characters: {len(characters)}, sets: {len(sets)}, levels: {top}", *bad, sep="\n")
sys.exit(bool(bad))
