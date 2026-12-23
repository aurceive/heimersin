"""Оружие и сеты на энергию: замена у одного героя, сетка по ВЭ и криту, бой в gcsim (docs/search/no-energy.md).

    python tools/search/gear_energy.py ротация.txt папка/.build/gcsimref.exe [потоков]

Взрывы в ротации должны быть по готовности (`dry.py -ready`): gcsim ждёт энергию без предела. Это быстрый
отсев: план взрывов под новое оружие не меняется, поэтому и плюсам, и небольшим минусам верить нельзя, пока
замену не проверит `energy`. Героев не из трёх отрядов добавить в `W`.
"""
import json, os, re, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
sys.stdout.reconfigure(encoding="utf-8")
tpl, G = sys.argv[1:3]
thr = int(sys.argv[3]) if len(sys.argv) > 3 else 10
text = open(tpl, encoding="utf8").read()
ROLL = {"hp": 253.94, "hp%": .0496, "atk": 16.54, "atk%": .0496, "def": 19.68, "def%": .062, "em": 19.82, "er": .0551, "cr": .0331, "cd": .0662}
W = {"jadevista": ["favoniuswarbow", "sacrificialbow"], "evenstar": ["favoniuscodex", "sacrificialfragments"], "sacjade": ["favoniuscodex", "sacrificialfragments"],
     "ttds": ["favoniuscodex", "sacrificialfragments"], "oathsworneye": ["favoniuscodex", "sacrificialfragments"], "echoesoftheheart": ["favoniuscodex", "sacrificialfragments"],
     "deathmatch": ["favoniuslance"], "bladeofatonement": ["favoniusgreatsword", "sacrificialgreatsword"], "serpentspine": ["favoniusgreatsword", "sacrificialgreatsword"],
     "exaiphanesblade": ["favoniussword", "sacrificialsword"], "wolffang": ["favoniussword", "sacrificialsword"]}

def play(t, n):
    with tempfile.TemporaryDirectory() as d:
        p = os.path.join(d, "c.txt"); open(p, "w", encoding="utf8").write(t)
        try:
            r = subprocess.run([G, "mean", "-n", str(n), "-seed0", "9000", "-meancrit", p], capture_output=True, text=True, timeout=40, env={**os.environ, "GOMAXPROCS": "1"})
            return json.loads(r.stdout.strip().splitlines()[-1])["dps"]
        except Exception:
            return 0.0

def variants(t, who):
    ls = t.split("\n"); i, j = [k for k, l in enumerate(ls) if l.startswith(who + " add stats")]
    cur = {k: int(v.split("*")[1]) - 2 for k, v in (x.split("=") for x in ls[j].split("add stats")[1].split(";")[0].split())}
    main = [x.split("=")[0] for x in ls[i].split("add stats")[1].split(";")[0].split()]
    cap = {k: 2 * (5 - main.count(k)) for k in ROLL}
    out = [(dict(cur), t)]
    for er in (0, 2, 4, 6, 8, 10):
        for cr in (0, 4, 7, 10):
            f = dict.fromkeys(ROLL, 0); f["er"], f["cr"] = min(er, cap["er"]), min(cr, cap["cr"])
            left = 20 - sum(f.values())
            for k in ("cd", "em", "atk%", "atk", "hp%") if who == "sucrose" else ("cd", "hp%", "atk%", "atk", "em") if who == "columbina" else ("cd", "atk%", "atk", "em"):
                x = min(left, cap[k]); f[k] += x; left -= x
            q = list(ls); q[j] = f"{who} add stats " + " ".join(f"{k}={ROLL[k]}*{2 + n}" for k, n in f.items()) + ";"
            out.append((f, "\n".join(q)))
    return out

with ThreadPoolExecutor(thr) as ex:
    base = play(text, 60); print(f"{tpl}: нынешнее {base:.0f}", flush=True)
    for who, w in re.findall(r'(?m)^(\w+) add weapon="(\w+)"', text):
        opts = [("нынешнее " + w, text)] + [(x, re.sub(rf'{who} add weapon="\w+" refine=\d( lvl=90/90)?[^;]*;', f'{who} add weapon="{x}" refine=5 lvl=90/90;', text)) for x in W[w]]
        opts += [(s, re.sub(rf'{who} add set="\w+" count=4', f'{who} add set="{s}" count=4', text)) for s in ("theexile", "emblemofseveredfate")]
        jobs = [(n, *v) for n, t in opts for v in variants(t, who)]
        r = list(ex.map(lambda x: play(x[2], 6), jobs))
        for n, _ in opts:
            v, k = max((r[i], i) for i in range(len(jobs)) if jobs[i][0] == n)
            f = jobs[k][1]; e = play(jobs[k][2], 60)
            print(f"  {who:10} {n:32} {100 * (e / base - 1):+6.2f} %  " + " ".join(f"{a}+{b}" for a, b in f.items() if b), flush=True)
