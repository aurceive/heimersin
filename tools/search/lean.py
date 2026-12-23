"""Меньше или больше ВЭ вместе с новой ротацией (docs/search/wide.md).

    python tools/search/lean.py папка начало.txt -er имя=k,имя=k [-by 1,2,3] [-s 90] [-threads 9] [-energy от,до,k | -fixed] [-ready]

Сборка при малом ВЭ проигрывает, пока ротация старая, а ротация не меняется, пока ВЭ старое. Здесь меняется то и
другое: у одного героя ВЭ становится на `-by` роллов меньше (и на столько же больше), остальные статы подбираются
(`artsearch -er`), потом ротация (`wide -tail` со случайной энергией, до конца боя и на круг вперёд) и ещё раз
сборка, уже со свободным ВЭ. `-er` — нынешние свободные роллы ВЭ тех, кого менять. Лучшая — `папка/best.txt`.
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
ap.add_argument("-er", required=True)
ap.add_argument("-by", default="1,2,3")
ap.add_argument("-threads", default="9")
ap.add_argument("-energy", default="")
ap.add_argument("-fixed", action="store_true")
ap.add_argument("-ready", action="store_true")
ap.add_argument("-width", default="6")
a = ap.parse_args()
root = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
os.makedirs(a.dir, exist_ok=True)
t0 = time.time()
how = ["-fixed"] if a.fixed else ["-energy", a.energy] if a.energy else []
rolls = ["-energy", "480,720,1"] if a.fixed else ["-energy", (a.energy or "480,720,24")]


def run(name, *args):
    exe = os.path.join(root, "target", "release", name + (".exe" if os.name == "nt" else ""))
    r = subprocess.run([exe, *args], capture_output=True, text=True, encoding="utf8", env={**os.environ, "RAYON_NUM_THREADS": a.threads, "ANANKE_MEM_GB": "5"})
    return r.stdout if r.returncode == 0 else ""


def score(p):
    text = run("score", "-rot", "6", *how, p)
    m = re.search(r"случайная энергия: (-?[\d.]+)", text) or re.search(r"([\d.]+) DPS", text)
    return float(m[1]) if m else 0.0


f = lambda n: os.path.join(a.dir, n)
er = {k: int(v) for k, v in (x.split("=") for x in a.er.split(","))}
best = score(a.start)
shutil.copy(a.start, f("best.txt"))
print(f"начало {best:.0f}", flush=True)
for who in er:
    for by in [s * int(k) for k in a.by.split(",") for s in (-1, 1)]:
        now = {**er, who: er[who] + by}
        if not 0 <= now[who] <= 10:
            continue
        tag = f"{who}{by:+d}"
        src = f(tag + "-a.txt")
        run("artsearch", a.start, *rolls, "-check", "0", "-o", src, "-er", ",".join(f"{k}={v}" for k, v in now.items()))
        if not os.path.exists(src):
            continue
        v0, cur, v = score(src), src, 0.0
        v = v0
        for n, ahead in enumerate(("9", "1")):
            out = f(f"{tag}-r{n}")
            run("wide", cur, "-o", out, "-tail", "-ahead", ahead, "-width", a.width, "-part", "3", "-bin", "40", "-rot", "6", "-s", "1", *how, *(["-ready"] if a.ready else []))
            if os.path.exists(out + ".txt"):
                x = score(out + ".txt")
                if x > v:
                    v, cur = x, out + ".txt"
        free = f(tag + "-b.txt")
        run("artsearch", cur, *rolls, "-check", "0", "-o", free)
        w = score(free) if os.path.exists(free) else 0.0
        if w > v:
            v, cur = w, free
        print(f"[{time.time() - t0:4.0f} с] {tag}: сборка {v0:.0f}, с ротацией и сборкой {v:.0f}{'  ЛУЧШЕ' if v > best else ''}", flush=True)
        if v > best:
            best = v
            shutil.copy(cur, f("best.txt"))
print(f"итог {best:.0f}")
