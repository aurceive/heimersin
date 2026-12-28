"""Отбор оружия и сетов в gcsim: каждая замена у одного героя, потом подгонка его статов (docs/search/joint-search.md).

    python tools/search/gear.py ротация.txt -gcsim папка/.build -sources weapon_sources_ru.yaml -who имя [-top 12] [-o папка]

Нужен до переноса в ananke: gcsim знает всё оружие и все сеты. `-gcsim` — папка с `gcsimref.exe` и
исходниками `engine`; `-sources` — источники оружия из gcsim-rostering. Доступность и пробуждение — по
docs/v1.md. Сначала все варианты играются со старыми статами и с короной крит. шанса вместо крит. урона
(и наоборот), потом `-top` лучших получают свои статы подъёмом по роллам и основным статам. ВЭ не
меняется. Без подгонки статов отбор врёт: сет с крит. шансом при старых роллах терял 5 % вместо 0,9 %.
Класс оружия берётся по нынешнему: gcsim чужое оружие не отвергает.
"""
import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

sys.stdout.reconfigure(encoding="utf-8")
ap = argparse.ArgumentParser()
ap.add_argument("rotation")
ap.add_argument("-gcsim", required=True)
ap.add_argument("-sources", required=True)
ap.add_argument("-who", required=True)
ap.add_argument("-top", type=int, default=12)
ap.add_argument("-threads", type=int, default=10)
ap.add_argument("-o")
a = ap.parse_args()
root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
weapons = json.load(open(os.path.join(root, "crates/ananke/data/gcsim-data.json"), encoding="utf8"))["weapons"]
engine = os.path.join(a.gcsim, "engine", "internal")
found = (re.match(r"(\w+): (\[.*\])", l) for l in open(a.sources, encoding="utf8"))
sources = {m[1]: json.loads(m[2]) for m in found if m}
ROLL = {"hp": 253.94, "hp%": 0.0496, "atk": 16.54, "atk%": 0.0496, "def": 19.68, "def%": 0.062, "em": 19.82, "er": 0.0551, "cr": 0.0331, "cd": 0.0662}
MAIN = {"hp%": 0.466, "atk%": 0.466, "def%": 0.583, "em": 186.5, "er": 0.518, "cr": 0.311, "cd": 0.622, "electro%": 0.466, "cryo%": 0.466, "pyro%": 0.466, "hydro%": 0.466, "anemo%": 0.466, "geo%": 0.466, "dendro%": 0.466, "phys%": 0.583}


def keys(folder):
    out = set()
    for d, _, files in os.walk(os.path.join(engine, folder)):
        for f in files:
            if f.endswith(".go"):
                out |= {k.lower() for k in re.findall(r"Register(?:Weapon|Set)Func\(\s*keys\.(\w+)", open(os.path.join(d, f), encoding="utf8").read())}
    return sorted(out)


def refine(k):
    """Пробуждение по базовой линии; None — недоступно."""
    if k == "exaiphanesblade":
        return 5
    if k not in weapons or weapons[k]["rarity"] == 5 or k in ("swordofdescension", "predator"):
        return None
    if weapons[k]["rarity"] <= 3:
        return 5
    s = set(sources.get(k, []))
    if not s:
        return None
    if k in ("moonweaversdawn", "kagotsurubeisshin"):
        return 2 if k == "moonweaversdawn" else 1
    return 5 if s & {"Стандартная молитва", "Магазин Паймон", "Ковка", "Рыбалка", "Ивент", "Квесты"} else 1


def play(text, n):
    with tempfile.TemporaryDirectory() as d:
        p = os.path.join(d, "c.txt")
        open(p, "w", encoding="utf8").write(text)
        cmd = [os.path.join(a.gcsim, "gcsimref.exe"), "mean", "-n", str(n), "-seed0", "9000", "-meancrit", p]
        r = subprocess.run(cmd, capture_output=True, text=True, encoding="utf8", env={**os.environ, "GOMAXPROCS": "1"})
    try:
        return json.loads(r.stdout.strip().splitlines()[-1])["dps"]
    except (IndexError, ValueError):
        return 0.0  # ротация с этим вариантом не играется


def stats(t):
    m = [l.split("add stats")[1].split(";")[0].split() for l in t.split("\n") if l.startswith(a.who + " add stats")]
    main = [x.split("=")[0] for x in m[0]][2:]
    free = dict.fromkeys(ROLL, 0)
    for x in m[1]:
        k, v = x.split("=")
        free[k] = int(v.split("*")[1]) - 2
    return main, free


def with_stats(t, main, free):
    lines = t.split("\n")
    i, j = [k for k, l in enumerate(lines) if l.startswith(a.who + " add stats")]
    lines[i] = f"{a.who} add stats hp=4780 atk=311 " + " ".join(f"{k}={MAIN[k]}" for k in main) + ";"
    lines[j] = f"{a.who} add stats " + " ".join(f"{k}={ROLL[k]}*{2 + n}" for k, n in free.items()) + ";"
    return "\n".join(lines)


cap = lambda main, k: 2 * (5 - main.count(k) - (k in ("hp", "atk")))


def moves(main, free):
    out = []
    for i in USE:
        for j in USE:
            if i != j and free[i] > 0 and free[j] < cap(main, j):
                out.append((main, {**free, i: free[i] - 1, j: free[j] + 1}))
    for s, opts in enumerate(OPTIONS):
        for o in opts:
            if o == main[s]:
                continue
            m = [*main[:s], o, *main[s + 1 :]]
            g = {k: min(v, cap(m, k)) for k, v in free.items()}
            extra = sum(free.values()) - sum(g.values())
            out += [(m, {**g, k: g[k] + extra}) for k in USE if g[k] + extra <= cap(m, k)][: None if extra else 1]
    return out


def crown(t):
    """Корона на другой крит, роллы — в противоположный."""
    main, free = stats(t)
    new = "cd" if main[2] == "cr" else "cr"
    m = [*main[:2], new]
    g = {k: min(v, cap(m, k)) for k, v in free.items()}
    extra = sum(free.values()) - sum(g.values())
    for k in ("cr" if new == "cd" else "cd", "atk%", "em", "atk"):
        d = min(extra, cap(m, k) - g[k])
        g[k] += d
        extra -= d
    return with_stats(t, m, g)


def climb(t, ex):
    cur = play(t, 2)
    while True:
        c = [with_stats(t, *x) for x in moves(*stats(t))]
        v = list(ex.map(lambda x: play(x, 2), c))
        k = max(range(len(v)), key=v.__getitem__)
        if v[k] <= cur * (1 + 1e-7):
            return t
        cur, t = v[k], c[k]


def used(t):
    """Статы, между которыми ходят роллы, и основные статы: HP — если герой им пользуется, кубок — его стихии."""
    main, free = stats(t)
    hp = ["hp%"] if free["hp%"] or "hp%" in main else []
    cup = [x for x in re.findall(r"([a-z]+%)=0\.466", t) if x not in ("atk%", "hp%")]
    ele = sorted({*cup, *([ELEMENT[a.who]] if a.who in ELEMENT else [])})
    flat = ["hp"] if hp else []
    return ["atk", "atk%", "em", "cr", "cd", *hp, *flat], [["atk%", "em", *hp], ["atk%", "em", *hp, *ele], ["cr", "cd", "atk%", "em", *hp]]


ELEMENT = {"bennett": "pyro%", "xiangling": "pyro%", "xingqiu": "hydro%", "fischl": "electro%", "kaedeharakazuha": "anemo%", "kaeya": "cryo%", "raidenshogun": "electro%", "furina": "hydro%", "hutao": "pyro%", "nahida": "dendro%", "kukishinobu": "electro%", "albedo": "geo%", "zhongli": "geo%", "lauma": "dendro%", "illuga": "geo%", "linnea": "geo%", "zibai": "geo%", "yelan": "hydro%", "arlecchino": "pyro%", "citlali": "cryo%", "xilonen": "geo%", "mavuika": "pyro%", "neuvillette": "hydro%", "escoffier": "cryo%", "skirk": "cryo%", "iansan": "electro%", "chevreuse": "pyro%", "nilou": "hydro%", "sangonomiyakokomi": "hydro%", "emilie": "dendro%", "kinich": "dendro%", "ororon": "electro%", "baizhu": "hp%", "shenhe": "atk%", "kamisatoayaka": "cryo%", "varesa": "electro%", "mualani": "hydro%", "ganyu": "cryo%", "alhaitham": "dendro%", "yoimiya": "pyro%", "clorinde": "electro%", "navia": "geo%", "wriothesley": "cryo%", "kujousara": "electro%", "aino": "hydro%", "tighnari": "dendro%", "chiori": "geo%", "chasca": "atk%", "jahoda": "atk%", "dahlia": "hp%", "ifa": "em", "collei": "dendro%", "thoma": "pyro%", "lanyan": "anemo%", "lyney": "pyro%", "keqing": "electro%", "beidou": "electro%", "jean": "anemo%", "kamisatoayato": "hydro%", "mona": "hydro%", "xiao": "anemo%", "rosaria": "cryo%", "diona": "hp%", "chongyun": "cryo%", "ningguang": "geo%", "gorou": "geo%", "layla": "hp%", "yanfei": "pyro%", "sethos": "electro%", "barbara": "hp%", "dori": "hp%", "yunjin": "def%", "charlotte": "cryo%", "noelle": "geo%", "candace": "hydro%", "dehya": "pyro%", "lisa": "electro%", "gaming": "pyro%", "sayu": "anemo%", "razor": "electro%", "qiqi": "cryo%", "yaoyao": "hp%", "kirara": "dendro%", "kaveh": "dendro%", "amber": "pyro%", "luminedendro": "dendro%", "luminehydro": "hydro%", "luminepyro": "pyro%", "kachina": "geo%", "nefer": "dendro%", "diluc": "pyro%", "xinyan": "phys%", "freminet": "cryo%", "lynette": "anemo%", "mika": "phys%", "shikanoinheizou": "anemo%", "venti": "anemo%", "tartaglia": "hydro%", "klee": "pyro%", "eula": "phys%", "aratakiitto": "geo%", "cyno": "electro%", "wanderer": "anemo%", "aloy": "cryo%", "sigewinne": "hp%", "lumineanemo": "anemo%", "lumineelectro": "electro%", "luminegeo": "geo%", "xianyun": "atk%", "vodyanitsa": "hp%", "vesna": "anemo%", "lohen": "cryo%", "flins": "electro%", "ineffa": "electro%", "columbina": "hydro%", "sucrose": "anemo%", "varka": "anemo%", "prune": "anemo%", "nicole": "pyro%", "durin": "pyro%", "tsaritsa": "cryo%", "yae": "electro%", "danica": "cryo%", "odette": "cryo%", "sandrone": "cryo%", "mitya": "electro%", "valeriy": "electro%", "mizuki": "anemo%", "faruzan": "anemo%", "luminecryo": "cryo%"}
base = re.sub(r"energy every interval=\d+,\d+", "energy every interval=480,720", open(a.rotation, encoding="utf8").read())
USE, OPTIONS = used(base)
SHORT = {"ttds": "thrillingtalesofdragonslayers", "sacjade": "sacrificialjade", "evenstar": "wanderingevenstar"}
mine = re.search(rf'{a.who} add weapon="(\w+)"', base)[1]
mine = SHORT.get(mine, mine)
kind = next(c for c in os.listdir(os.path.join(engine, "weapons")) if os.path.isdir(os.path.join(engine, "weapons", c)) and mine in keys("weapons/" + c))
jobs = [(f"{k} R{refine(k)}", re.sub(rf'{a.who} add weapon="\w+" refine=\d', f'{a.who} add weapon="{k}" refine={refine(k)}', base)) for k in keys("weapons/" + kind) if refine(k)]
jobs += [(k, re.sub(rf'{a.who} add set="\w+" count=\d;', f'{a.who} add set="{k}" count=4;', base)) for k in keys("artifacts")]
with ThreadPoolExecutor(a.threads) as ex:
    b = play(base, 100)
    both = [x for _, t in jobs for x in (t, crown(t))]
    v = list(ex.map(lambda t: play(t, 3), both))
    print(f"{a.who}: {kind}, вариантов {len(jobs)}; нынешнее {b:.0f}")
    start = [(max(v[2 * i], v[2 * i + 1]), n, both[2 * i + (v[2 * i + 1] > v[2 * i])]) for i, (n, _) in enumerate(jobs)]
    for x, n, t in sorted(start, reverse=True)[: a.top]:
        t = climb(t, ex)
        main, free = stats(t)
        rolls = " ".join(f"{k}+{f}" for k, f in free.items() if f)
        print(f"  {n}: до подгонки {100 * (x / b - 1):+.1f} %, после {100 * (play(t, 100) / b - 1):+.2f} %; {'/'.join(main)} {rolls}", flush=True)
        if a.o:
            os.makedirs(a.o, exist_ok=True)
            open(os.path.join(a.o, f"{a.who}-{n.split()[0]}.txt"), "w", encoding="utf8", newline="\n").write(t)
