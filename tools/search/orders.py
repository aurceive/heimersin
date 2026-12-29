"""Все порядки поддержек, каждый со своими взрывами, ВЭ, артефактами и ротацией (docs/search/wide.md).

    python tools/search/orders.py папка начало.txt [-carry имя] [-threads 9] [-energy от,до,k] [-top 3] [-skip порядок,…]

Порядок выходов, взрывы и ВЭ связаны: кто получит чужие частицы, решает порядок, а менять их по одному не выгодно.
Для каждого порядка поддержек (носитель — последним) круги начала пересобираются, взрыв добавляется каждому в
каждый круг, `energy` решает, где он останется и сколько на него ВЭ, `artsearch` подбирает остальное. Лучшие
`-top` порядков получают ротацию пучком (`wide -tail`) и ещё раз артефакты. Лучшая пара — `папка/best.txt`.
"""
import argparse
import itertools
import os
import re
import shutil
import subprocess
import sys
import time

sys.stdout.reconfigure(encoding="utf-8")
ap = argparse.ArgumentParser()
ap.add_argument("dir")
ap.add_argument("start")
ap.add_argument("-carry", default="")
ap.add_argument("-threads", default="9")
ap.add_argument("-energy", default="480,720")
ap.add_argument("-top", type=int, default=3)
a = ap.parse_args()
root = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
os.makedirs(a.dir, exist_ok=True)
t0 = time.time()
f = lambda n: os.path.join(a.dir, n)
SHORT = {"anastasya": "tsaritsa", "yaemiko": "yae"}


def run(name, *args, wait=300):
    exe = os.path.join(root, "target", "release", name + (".exe" if os.name == "nt" else ""))
    try:
        r = subprocess.run([exe, *args], capture_output=True, text=True, encoding="utf8", timeout=wait, env={**os.environ, "RAYON_NUM_THREADS": a.threads, "ANANKE_MEM_GB": "5"})
    except subprocess.TimeoutExpired:
        return ""
    return r.stdout if r.returncode == 0 else ""


def score(p):
    if not os.path.exists(p):
        return 0.0
    m = re.search(r"случайная энергия: (-?[\d.]+)", run("score", "-rot", "6", "-energy", a.energy + ",300", p))
    return float(m[1]) if m else 0.0


say = lambda x: print(f"[{time.time() - t0:4.0f} с] {x}", flush=True)
text = open(a.start, encoding="utf8").read()
i = text.index("\nactive") + 1
head, lines = text[:i], [l.strip().rstrip(";") for l in text[i:].split("\n")[1:] if l.strip()]
circles = []
for l in lines:
    c = {}
    for e in l.split("; "):
        if " " in e:
            w, x = e.split(" ", 1)
            c.setdefault(w, []).extend(x.split(", "))
    circles.append(c)
characters = list(dict.fromkeys(w for c in circles for w in c))
size = lambda w: sum(len(c.get(w, [])) for c in circles)
carry = a.carry or max(characters, key=size)
team = [w for w in characters if w != carry]
for c in circles:
    for w in team:
        v = c.setdefault(w, ["skill"])
        if not any(x.startswith("burst") for x in v):
            q = max((n for n, x in enumerate(v) if x.startswith("skill")), default=len(v) - 1)
            v.insert(q + 1, "burst")
found = []
for order in itertools.permutations(team):
    tag = "-".join(w[:3] for w in order)
    p = f(tag + ".txt")
    body = "\n".join("; ".join(f"{w} {', '.join(c[w])}" for w in (*order, carry) if w in c) + ";" for c in circles)
    open(p, "w", encoding="utf8", newline="\n").write(f"{head}active {order[0]};\n{body}\n")
    run("energy", p, "-o", f(tag + "-e"), "-energy", a.energy + ",8", "-check", "0", "-starts", "2", "-keep", "1")
    e = f(tag + "-e1.txt")
    if not os.path.exists(e):
        say(f"{tag}: энергия не подобралась")
        continue
    run("artsearch", e, "-energy", a.energy + ",12", "-check", "0", "-o", f(tag + "-a.txt"))
    v = score(f(tag + "-a.txt"))
    say(f"{tag}: взрывы, ВЭ и артефакты — {v:.0f}")
    found.append((v, tag))
best = score(a.start)
shutil.copy(a.start, f("best.txt"))
say(f"начало {best:.0f}")
for v, tag in sorted(found, reverse=True)[: a.top]:
    cur = f(tag + "-a.txt")
    for n, ahead in enumerate(("9", "1", "9")):
        run("wide", cur, "-o", f(f"{tag}-r{n}"), "-tail", "-ahead", ahead, "-width", "6", "-part", "3", "-bin", "40", "-rot", "6", "-s", "1", "-energy", a.energy + ",64")
        x = score(f(f"{tag}-r{n}.txt"))
        if x > v:
            v, cur = x, f(f"{tag}-r{n}.txt")
            run("artsearch", cur, "-energy", a.energy + ",16", "-check", "0", "-o", f(f"{tag}-b{n}.txt"))
            y = score(f(f"{tag}-b{n}.txt"))
            if y > v:
                v, cur = y, f(f"{tag}-b{n}.txt")
    say(f"{tag}: с ротацией — {v:.0f}{'  ЛУЧШЕ' if v > best else ''}")
    if v > best:
        best = v
        shutil.copy(cur, f("best.txt"))
say(f"итог {best:.0f}")
