"""The weapon ranking of Varka with Durin, Nicole and Prune: configs and jobs for `substats` (crates/pronoia/src/bin/substats.rs).

The team and the five rotations are those of the KQM database: njtKNFbRrPfc, wKLWtf6bHRq8, BFKQFG6JTNcF, Db8w8Hcnbcrj and
KFq9TgbqjWzL. Their scripts choose the combo by the constellation and the weapon, which ananke does not read, so every
combo is written out here. Their talents are at 9; here they are at 10, the present standard of KQM.

    python tools/ranking/varka.py weapons DIR    writes DIR/weapons.json: every weapon, rotation and main stats
    substats DIR/weapons.json -check 60 -delay 0 > DIR/weapons.out
    python tools/ranking/varka.py rest DIR       writes DIR/best.json and DIR/other.json from it
    substats DIR/best.json > DIR/best.out        the best main stats again, on more fights and with the delay
    substats DIR/other.json -check 200 -delay 0 > DIR/other.out
    python tools/ranking/varka_report.py DIR     writes DIR/varka.xlsx
"""
import json
import os
import re
import sys

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
HEAD = """options swap_delay=12 iteration=1000;
varka char lvl={level} cons={cons} talent={talents};
varka add weapon="{weapon}" refine={refine} lvl=90/90{params};
{sets}prune char lvl=90/90 cons=6 talent=10,10,10;
prune add weapon="oathsworneye" refine=5 lvl=90/90;
prune add set="vv" count=4;
prune add stats hp=4780 atk=311 atk%=0.466 atk%=0.466 atk%=0.466;
prune add stats def%=0.062*2 def=19.68*2 hp=253.94*2 hp%=0.0496*2 atk=16.54*2 atk%=0.0496*2 er=0.0551*12 em=19.82*2 cr=0.0331*10 cd=0.0662*4;
nicole char lvl=90/90 cons=0 talent=10,10,10;
nicole add weapon="ttds" refine=5 lvl=90/90;
nicole add set="cg" count=4;
nicole add stats hp=4780 atk=311 atk%=0.466 atk%=0.466 atk%=0.466;
nicole add stats def%=0.062*2 def=19.68*2 hp=253.94*2 hp%=0.0496*2 atk=16.54*8 atk%=0.0496*6 er=0.0551*12 em=19.82*2 cr=0.0331*2 cd=0.0662*2;
durin char lvl=90/90 cons=0 talent=10,10,10;
durin add weapon="wolffang" refine=1 lvl=90/90;
{durin}target lvl=100 resist=0.1 radius=2 pos=0,2.4 hp=999999999;
energy every interval=480,720 amount=1;
active varka;
for let i=0; i<6; i=i+1 {{
  durin skill:2, burst;
  prune skill, burst;
  nicole skill, burst;
  varka skill;
{combo}}}
"""
# Durin: as in the KQM database, and with Noblesse Oblige
DURIN = {
    "risingwinds": """durin add set="risingwinds" count=4;
durin add stats hp=4780 atk=311 atk%=0.466 pyro%=0.466 cd=0.622;
durin add stats def%=0.062*2 def=19.68*2 hp=253.94*2 hp%=0.0496*2 atk=16.54*2 atk%=0.0496*2 er=0.0551*7 em=19.82*2 cr=0.0331*12 cd=0.0662*7;
""",
    "noblesse": """durin add set="noblesseoblige" count=4;
durin add stats hp=4780 atk=311 atk%=0.466 pyro%=0.466 cr=0.311;
durin add stats def%=0.062*2 def=19.68*2 hp=253.94*2 hp%=0.0496*2 atk=16.54*2 atk%=0.0496*2 er=0.0551*5 em=19.82*2 cr=0.0331*9 cd=0.0662*12;
""",
}
SETS = 'varka add set="risingwinds" count=4;\n'
MAINS = [["atk%", g, c] for g in ("pyro%", "atk%") for c in ("cd", "cr")]
KQMS = dict(fixed=2, total=20, cap=10)
SIGNATURE = "gestofthemightywolf"
# limited four-stars and the quest reward (Blazing Lion Fang) are counted at R1 and R5, the others at R5
LIMITED = ("blackcliffslasher royalgreatsword serpentspine lithicblade makhairaaquamarine akuoumaru talkingstick portablepowersaw "
           "fruitfulhook forgedbythegoldenmelody").split()

CW3 = "N1CW N1CW N1CW "
# By rotation: combos at C0 and at C1, each in the order (usual ending, ending for the signature weapon).
# N2CW: two attacks, a charged attack and a step; E: the special skill; d5: a wait of 5 frames.
COMBOS = {
    1: (["N4CW N1E " + CW3 + "N1E N1C"], ["N4E N1E " + CW3 + "N1E N1C"]),
    2: (["N2CW N2CW N2E N2CW N2E N1C d5 d5", "N2CW N2CW N2E N2CW N2E N1CW N1"],
        ["N2E N2CW N2E N2CW N2E N1C d5 d5", "N2E N2CW N2E N2CW N2E N1CW N1"]),
    3: (["N1CW N4E N4E N1CW N2C", "N1CW N4E N4E N1CW N2C d5"],
        ["N1E N4E N4E N1CW N2C d3", "N1E N4E N4E N1CW N2C d3 d5"]),
    4: (["N5E N4E N1CW N1CW N1 d10", "N5E N4E N1CW N1CW N1C"],
        ["N1E N4E N4E N1CW N1CW N1", "N1E N4E N4E N1CW N1CW N1C"]),
    5: ([CW3 + "N2E " + CW3 + "N1E N1"], [CW3 + "N2E " + CW3 + "N1E N1"]),
}


def script(combo):
    out = ""
    for t in combo.split():
        if t[0] == "d":
            out += f"  delay({t[1:]});\n"
            continue
        out += "  varka attack" + (f":{t[1]}" if t[1] != "1" else "")
        out += {"E": ", skill", "CW": ", charge, walk", "C": ", charge", "": ""}[t[2:]] + ";\n"
    return out


def config(rotation, cons, ending, weapon, refine, talents="10,10,10", level="90/90", sets=SETS, durin="risingwinds"):
    return HEAD.format(cons=cons, weapon=weapon, refine=refine, talents=talents, level=level, sets=sets, durin=DURIN[durin],
                       params=" +params=[stacks=5]" if weapon == "serpentspine" else "", combo=script(COMBOS[rotation][cons][ending]))


def claymores():
    """Every claymore from three stars up: the catalog entry and the refinement."""
    catalog = json.load(open(os.path.join(ROOT, "crates/base/data/catalog.json"), encoding="utf8"))
    for w in catalog["weapons"]:
        if w["weapon"] == "claymore" and w["rarity"] >= 3:
            for r in [1] if w["rarity"] == 5 else [1, 5] if w["key"] in LIMITED or w["key"] == "blazinglionfang" else [5]:
                yield w, r


def job(id, mains, rolls=KQMS, **about):
    return dict(id=id, config=config(**about), mains=mains, **rolls)


def ending(rotation, cons, weapon):
    return 1 if weapon == SIGNATURE and len(COMBOS[rotation][cons]) > 1 else 0


def read(path):
    return [json.loads(line) for line in open(path, encoding="utf8")]


def best_mains(folder):
    """By constellation, weapon, refinement and rotation: the best main stats and their rolls."""
    best = {}
    for d in read(os.path.join(folder, "weapons.out")):
        *key, mains = d["id"]
        key = tuple(key)
        if key not in best or d["plain"]["dps"] > best[key][0]:
            best[key] = (d["plain"]["dps"], mains, d["free"])
    return best


ROLLS = {"kqms": KQMS, "m3": dict(fixed=0, total=28, cap=12), "high": dict(fixed=1, total=30, cap=12), "hyper": dict(fixed=0, total=40, cap=15)}
TALENTS = (["1,1,1", "6,6,6", "8,8,8", "9,9,9", "10,10,10"] + [f"{i},6,6" for i in range(7, 11)] + [f"6,{i},6" for i in range(7, 11)]
           + [f"6,6,{i}" for i in range(7, 11)])
LEVELS = [("80/80", "8,8,8"), ("80/90", "10,10,10"), ("90/90", "10,10,10"), ("95/95", "10,10,10"), ("100/100", "10,10,10")]
SUBS = ["HP", "HP%", "ATK", "ATK%", "DEF", "DEF%", "EM", "ER", "CR", "CD"]


def four(key):
    return f'varka add set="{key}" count=4;\n'


def two(a, b):
    return f'varka add set="{a}" count=2;\nvarka add set="{b}" count=2;\n'


def other(best):
    """Roll standards, talents, levels, substats and sets, in rotation 1 with the two weapons that matter most."""
    source = open(os.path.join(ROOT, "crates/pronoia/src/gear.rs"), encoding="utf8").read()
    keys = re.findall(r'"(\w+)"', re.search(r"pub const SETS.*?\];", source, re.S).group(0))
    sets = {k: four(k) for k in keys}
    for a, b in (("gladiatorsfinale", "crimsonwitchofflames"), ("adaycarvedfromrisingwinds", "crimsonwitchofflames"), ("adaycarvedfromrisingwinds", "gladiatorsfinale")):
        sets[a + " " + b] = two(a, b)
    for cons in (0, 1):
        for weapon in ("serpentspine", SIGNATURE):
            about = dict(rotation=1, cons=cons, ending=0, weapon=weapon, refine=1)
            _, mains, free = best[cons, weapon, 1, 1]
            at = ["atk%", *mains.split()]
            for name, rolls in ROLLS.items():
                for m in MAINS:
                    yield job(["growth", cons, weapon, name, " ".join(m[1:])], m, rolls, **about)
            for t in TALENTS:
                yield job(["talents", cons, weapon, t, mains], at, **about, talents=t)
            for level, t in LEVELS:
                yield job(["levels", cons, weapon, level, mains], at, **about, level=level, talents=t)
            for i in range(-1, 10):
                more = [n + (k == i) for k, n in enumerate(free)]
                yield job(["substats", cons, weapon, "+" + SUBS[i] if i >= 0 else "", mains], at, **about) | {"free": more}
            for name, lines in sets.items():
                for m in MAINS:
                    yield job(["sets", cons, weapon, name, " ".join(m[1:])], m, **about, sets=lines)


def main():
    what, folder = sys.argv[1:3]

    def write(name, jobs):
        jobs = list(jobs)
        json.dump(jobs, open(os.path.join(folder, name), "w", encoding="utf8"))
        print(name, len(jobs))

    if what == "weapons":
        write("weapons.json", (job([c, w["key"], r, rotation, " ".join(m[1:])], m, rotation=rotation, cons=c, ending=ending(rotation, c, w["key"]), weapon=w["key"], refine=r)
                               for c in (0, 1) for w, r in claymores() for rotation in COMBOS for m in MAINS))
    else:
        best = best_mains(folder)
        write("best.json", (job([*k, mains], ["atk%", *mains.split()], rotation=k[3], cons=k[0], ending=ending(k[3], k[0], k[1]), weapon=k[1], refine=k[2]) | {"free": free}
                            for k, (_, mains, free) in best.items()))
        write("other.json", other(best))


if __name__ == "__main__":
    main()
