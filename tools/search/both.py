"""Ротация и артефакты по очереди, пока растёт (docs/search/wide.md).

    python tools/search/both.py папка начало.txt [-turns 4] [-s 240] [-threads 9] [-energy от,до,k] [-ready] [-rolls 24]

Круг: артефакты под ротацию (`artsearch`, ВЭ свободно), потом ротация под артефакты (`wide.py` на `-s` секунд).
Лучшая пара — `папка/best.txt`. `-rolls` — на скольких раскладах подбираются артефакты.
Без случайности здесь считать нельзя: на одном раскладе энергия выходит впритык, и пара user «без энергии»,
подобранная так, вместо 284 790 дала на 300 раскладах 277 026.
"""
import argparse
import os
import re
import shutil
import subprocess
import sys

sys.stdout.reconfigure(encoding="utf-8")
ap = argparse.ArgumentParser()
ap.add_argument("dir")
ap.add_argument("start")
ap.add_argument("-turns", type=int, default=4)
ap.add_argument("-s", default="240")
ap.add_argument("-threads", default="9")
ap.add_argument("-energy", default="")
ap.add_argument("-ready", action="store_true")
ap.add_argument("-rolls", default="24")
a = ap.parse_args()
here = os.path.dirname(os.path.abspath(__file__))
exe = lambda n: os.path.join(here, "..", "..", "target", "release", n + (".exe" if os.name == "nt" else ""))
os.makedirs(a.dir, exist_ok=True)
best = os.path.join(a.dir, "best.txt")
how = ["-energy", a.energy] if a.energy else []
span = ",".join((a.energy or "480,720").split(",")[:2])
env = {**os.environ, "RAYON_NUM_THREADS": a.threads, "ANANKE_MEM_GB": "5"}


def score(p):
    t = subprocess.run([exe("score"), "-rot", "6", *how, p], capture_output=True, text=True, encoding="utf8", env=env).stdout
    m = re.search(r"случайная энергия: (-?[\d.]+)", t) or re.search(r"([\d.]+) DPS", t)
    return float(m[1]) if m else 0.0


shutil.copy(a.start, best)
now = score(best)
print(f"начало {now:.0f}", flush=True)
for k in range(1, a.turns + 1):
    was = now
    art = os.path.join(a.dir, f"a{k}.txt")
    subprocess.run([exe("artsearch"), best, "-energy", f"{span},{a.rolls}", "-check", "0", "-o", art], capture_output=True, env=env)
    v = score(art) if os.path.exists(art) else 0.0
    if v > now * (1 + 1e-6):
        shutil.copy(art, best)
        now = v
    print(f"круг {k}, артефакты: {v:.0f}", flush=True)
    d = os.path.join(a.dir, f"r{k}")
    keys = [*how, *(["-ready"] if a.ready else [])]
    subprocess.run([sys.executable, os.path.join(here, "wide.py"), d, best, "-s", a.s, "-threads", a.threads, *keys], capture_output=True, env=env)
    v = score(os.path.join(d, "best.txt"))
    if v > now * (1 + 1e-6):
        shutil.copy(os.path.join(d, "best.txt"), best)
        now = v
    print(f"круг {k}, ротация: {v:.0f}", flush=True)
    if now <= was * (1 + 1e-5):
        break
print(f"итог {now:.0f}")
