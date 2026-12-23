"""Пересборка ротации из кругов разных поисков (docs/search/no-energy.md).

    python tools/search/mix.py папка начало.txt [ещё-ротация.txt | круги.pool]… [-turns 3] [-s 60]
        [-beam 40] [-rolls 1,2,1] [-threads 10] [-width 12]

`rounds` правит круги по одному. Когда энергии мало, этого не хватает: взрыв в одном круге отнимает её у
следующего, и менять надо несколько кругов сразу. Шаги, пока растёт:
1. `space -beam`: ротация собирается пучком из всех кругов, которые нашли поиски (файлы `.pool` и ротации);
2. `artsearch`: артефакты под неё;
3. `rounds`: правка кругов; новые круги — снова в общий набор.
Первым пучком круги первого места идут в первый слой, остальные — в любой из других.
`-rolls` — раскладов у артефактов, у правки и у пучка. Лучшая пара по 300 проверочным раскладам — `папка/best.txt`.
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
ap.add_argument("start")
ap.add_argument("pools", nargs="*")
ap.add_argument("-turns", type=int, default=3)
ap.add_argument("-s", default="60")
ap.add_argument("-beam", default="40")
ap.add_argument("-rolls", default="1,2,1")
ap.add_argument("-threads", default="10")
ap.add_argument("-width", default="12")
a = ap.parse_intermixed_args()
here = os.path.dirname(os.path.abspath(__file__))
os.makedirs(a.dir, exist_ok=True)
t0 = time.time()
arts, edit, beam = a.rolls.split(",")


def run(name, *args):
    exe = os.path.join(here, "..", "..", "target", "release", name + (".exe" if os.name == "nt" else ""))
    r = subprocess.run([exe, *args], capture_output=True, text=True, encoding="utf8", env={**os.environ, "RAYON_NUM_THREADS": a.threads})
    if r.returncode:
        sys.exit(f"{name} {' '.join(args)}\n{r.stdout}{r.stderr}")
    return r.stdout


f = lambda n: os.path.join(a.dir, n)
best, cur, pools = float("-inf"), a.start, [a.start, *a.pools]


def take(what, p):
    """Оценка на проверочных раскладах; лучшее остаётся."""
    global best, cur
    m = re.search(r"случайная энергия: (-?[\d.]+|-inf) ± (\S+?)[;,]", run("score", "-rot", "6", p))
    v = float(m[1])
    print(f"[{time.time() - t0:4.0f} с] {what}: {v:.0f} ± {m[2]}{'  *' if v > best else ''}", flush=True)
    if v > best:
        best, cur = v, p
        shutil.copy(p, f("best.txt"))


take("начало", a.start)
for k in range(1, a.turns + 1):
    was = best
    subprocess.run([sys.executable, os.path.join(here, "pool_space.py"), f("space.txt"), *pools], check=True, capture_output=True)
    run("space", cur, f("space.txt"), "-o", f(f"s{k}"), "-energy", f"480,720,{beam}", "-beam", a.beam, "-look", "1")
    take(f"пересборка {k}", f(f"s{k}.txt"))
    run("artsearch", cur, "-energy", f"480,720,{arts}", "-check", "0", "-o", f(f"a{k}.txt"))
    take(f"сборка {k}", f(f"a{k}.txt"))
    run("rounds", cur, "-o", f(f"r{k}"), "-energy", f"480,720,{edit}", "-pick", "3", "-nowait", "-width", a.width, "-s", a.s)
    take(f"правка кругов {k}", f(f"r{k}.txt"))
    pools += [f(f"s{k}.txt"), f(f"r{k}.txt"), f(f"r{k}.pool")]
    if best <= was:
        break
print(f"лучшая: {best:.0f}")
