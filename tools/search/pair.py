"""Сборка и ротация по очереди, с нуля (docs/search/solve.md).

    python tools/search/pair.py папка сборка.txt -carry герой [-turns 3] [-s 60] [-threads 10] [-rolls 24] [-seed 0]

Круг: ротация под нынешнюю сборку (`solve`: слепая и от нынешней лучшей), потом артефакты под ротацию (`artsearch`,
оружие и сеты — из файла). От ротации из файла поиск тоже начинает, даже если круги в ней разные. Остаётся только то, что лучше на 300 раскладах, которых поиск не видел. Лучшая пара —
`папка/best.txt`. Конец — когда круг ничего не дал или кончились `-turns`.
"""
import argparse
import os
import re
import shutil
import subprocess
import sys
import time

sys.stdout.reconfigure(encoding="utf-8")
ap = argparse.ArgumentParser()
ap.add_argument("dir")
ap.add_argument("build")
ap.add_argument("-carry", required=True)
ap.add_argument("-turns", type=int, default=3)
ap.add_argument("-s", type=int, default=60)
ap.add_argument("-threads", default="10")
ap.add_argument("-seed", type=int, default=0, help="сдвиг зёрен: другой запуск — другие находки")
ap.add_argument("-rolls", default="24")
a = ap.parse_args()
here = os.path.dirname(os.path.abspath(__file__))
exe = lambda n: os.path.join(here, "..", "..", "target", "release", n + (".exe" if os.name == "nt" else ""))
os.makedirs(a.dir, exist_ok=True)
at = lambda n: os.path.join(a.dir, n)
env = {**os.environ, "RAYON_NUM_THREADS": a.threads, "ANANKE_MEM_GB": "5"}
t0 = time.time()


def run(name, *args):
    r = subprocess.run([exe(name), *map(str, args)], capture_output=True, text=True, encoding="utf8", env=env)
    if r.returncode:
        print(r.stderr[-400:], flush=True)
    return r.stdout


def score(p):
    t = run("score", "-rot", 6, p) if os.path.exists(p) else ""
    m = re.search(r"случайная энергия: (-?[\d.]+)", t)
    return float(m[1]) if m else 0.0


now = 0.0


def take(p, what):
    global now
    v = score(p)
    better = v > now * (1 + 1e-6)
    print(f"[{time.time() - t0:5.0f} с] {what}: {v:.0f}{'' if better else ' — не лучше'}", flush=True)
    if better:
        shutil.copy(p, at("best.txt"))
        now = v
    return better


def program(p):
    """Circle lines after `active`."""
    l = open(p, encoding="utf8").read().splitlines()
    k = next((i for i, x in enumerate(l) if x.startswith("active")), len(l))
    return [x.strip() for x in l[k + 1 :] if x.strip()]


build = a.build
lines = program(build)
if len(lines) == 6 and len(set(lines[1:])) == 1:
    take(build, "как в файле")
elif lines:
    # the circles differ: nothing to compare with, but the search can still start from it
    run("solve", build, "-from", build, "-s", a.s, "-seed", a.seed + 1, "-o", at("e1"))
    take(at("e1.txt"), "ротация из файла с одинаковыми кругами")
for k in range(1, a.turns + 1):
    run("solve", build, "-carry", a.carry, "-s", a.s, "-seed", a.seed + k, "-o", at(f"b{k}"))
    any_ = take(at(f"b{k}.txt"), f"круг {k}, с нуля")
    if os.path.exists(at("best.txt")):
        run("solve", build, "-from", at("best.txt"), "-s", a.s, "-seed", a.seed + k, "-o", at(f"f{k}"))
        any_ |= take(at(f"f{k}.txt"), f"круг {k}, от лучшей")
    run("artsearch", at("best.txt"), "-energy", f"480,720,{a.rolls}", "-check", 0, "-o", at(f"a{k}.txt"))
    any_ |= take(at(f"a{k}.txt"), f"круг {k}, артефакты")
    build = at("best.txt")
    if not any_:
        break
print(f"итог {now:.0f} за {time.time() - t0:.0f} с")
