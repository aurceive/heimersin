"""Совместный поиск ротации и сборки (docs/search/joint-search.md).

    python tools/search/joint.py папка начало.txt -er имя=k,имя=k [-turns 2] [-s 120] [-width 12] [-fixed | -pick 4] [-threads 10] [-rolls 24,64]

Порядок — как у людей: ротация, потом энергия, потом остальные статы.
1. Артефакты под начало при заданном ВЭ (`artsearch -er`).
2. Круги ротации под эту сборку (`rounds`): случайная энергия на представителях 64 раскладов, а с
   `-fixed` — строгая: быстрее, но выигрыш часто теряется на срывах.
3. Артефакты при случайной энергии, ВЭ теперь свободно.
Шаги 2–3 повторяются `-turns` раз или пока растёт среднее на 300 проверочных раскладах. Начало —
конфиг, где после `active` каждая строка — один круг. Лучшая пара — `папка/best.txt`. `-rolls` — на
скольких раскладах подбираются артефакты и ротация: без энергии от врагов бой почти не случаен, хватает 1,2.

Поиск ведётся на одних раскладах, выбирается по другим; окончательную оценку снимать в gcsim.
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
ap.add_argument("-er", default="")
ap.add_argument("-turns", type=int, default=2)
ap.add_argument("-s", default="120")
ap.add_argument("-width", default="12")
ap.add_argument("-fixed", action="store_true")
ap.add_argument("-pick", default="4")
ap.add_argument("-threads", default="10")
ap.add_argument("-rolls", default="24,64")
a = ap.parse_args()
root = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
os.makedirs(a.dir, exist_ok=True)
t0 = time.time()


def run(name, *args):
    exe = os.path.join(root, "target", "release", name + (".exe" if os.name == "nt" else ""))
    r = subprocess.run([exe, *args], capture_output=True, text=True, encoding="utf8", env={**os.environ, "RAYON_NUM_THREADS": a.threads})
    if r.returncode:
        sys.exit(f"{name} {' '.join(args)}\n{r.stdout}{r.stderr}")
    return r.stdout


def score(p):
    m = re.search(r"случайная энергия: (-?[\d.]+|-inf) ± (\S+?)[;,]", run("score", "-rot", "6", p))
    return float(m[1]), m[2]


def arts(src, out, *er):
    text = run("artsearch", src, "-energy", "480,720," + a.rolls.split(",")[0], "-check", "0", "-o", out, *er)
    return " | ".join(x.strip() for x in text.split("лучшая:")[1].split("\n")[1:5])


def say(what, p, note=""):
    v, e = score(p)
    print(f"[{time.time() - t0:4.0f} с] {what}: {v:.0f} ± {e} {note}", flush=True)
    return v


f = lambda n: os.path.join(a.dir, n)
shutil.copy(a.start, f("cur.txt"))
best = say("начало", f("cur.txt"))
shutil.copy(f("cur.txt"), f("best.txt"))
b = arts(f("cur.txt"), f("a0.txt"), *(["-er", a.er] if a.er else []))
say(f"сборка при ВЭ {a.er}", f("a0.txt"), b)
cur = f("a0.txt")
for k in range(1, a.turns + 1):
    run("rounds", cur, "-o", f(f"r{k}"), *(["-fixed"] if a.fixed else ["-energy", "480,720," + a.rolls.split(",")[1], "-pick", a.pick]), "-nowait", "-width", a.width, "-s", a.s)
    say(f"круг {k}, ротация", f(f"r{k}.txt"))
    b = arts(f(f"r{k}.txt"), f(f"a{k}.txt"))
    v = say(f"круг {k}, сборка", f(f"a{k}.txt"), b)
    cur = f(f"a{k}.txt")
    if v > best:
        best = v
        shutil.copy(cur, f("best.txt"))
    elif k > 1:
        break
print(f"лучшая: {best:.0f}")
