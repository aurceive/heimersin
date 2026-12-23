"""Улучшение ротации пучком по всему бою (docs/search/wide.md): режимы по кругу, пока растёт проверка.

    python tools/search/wide.py папка начало.txt [-s 600] [-threads 9] [-energy от,до,k | -fixed] [-ready]

Режимы: доигрывание до конца боя (надёжно), на один и на два круга вперёд (смелее), правка кругов (`rounds`)
и разведка — без случайности, то есть быстро и широко, но с заниженным восстановлением энергии: так у ротации
появляется запас. Разведка начинает и с лучшей, и с того, что нашла сама.
Каждый начинает с лучшей ротации; она меняется, только если на 300 раскладах, которых поиск не видел, стало
лучше. Лучшая — `папка/best.txt`, журнал — `папка/log.txt`.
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
ap.add_argument("-s", type=float, default=600)
ap.add_argument("-threads", default="9")
ap.add_argument("-energy", default="")
ap.add_argument("-fixed", action="store_true")
ap.add_argument("-ready", action="store_true")
ap.add_argument("-width", type=int, default=10)
ap.add_argument("-scout", default="")
ap.add_argument("-steps", type=int, default=3)
a = ap.parse_args()
root = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
os.makedirs(a.dir, exist_ok=True)
best, t0 = os.path.join(a.dir, "best.txt"), time.time()
shutil.copy(a.start, best)
how = ["-fixed"] if a.fixed else ["-energy", a.energy] if a.energy else []


def run(name, *args, wait=400):
    exe = os.path.join(root, "target", "release", name + (".exe" if os.name == "nt" else ""))
    env = {**os.environ, "RAYON_NUM_THREADS": a.threads, "ANANKE_MEM_GB": "5"}
    try:
        r = subprocess.run([exe, *args], capture_output=True, text=True, encoding="utf8", env=env, timeout=wait)
    except subprocess.TimeoutExpired:
        return ""
    return r.stdout if r.returncode == 0 else ""


def score(p):
    text = run("score", "-rot", "6", *how, p)
    m = re.search(r"случайная энергия: (-?[\d.]+)", text) or re.search(r"([\d.]+) DPS", text)
    return float(m[1]) if m else 0.0


def say(text):
    line = f"[{time.time() - t0:5.0f} с] {text}"
    print(line, flush=True)
    with open(os.path.join(a.dir, "log.txt"), "a", encoding="utf8") as f:
        f.write(line + "\n")


w = a.width
MODES = [
    ("до конца", "wide", ["-tail", "-ahead", "9", "-width", str(w), "-part", "4"]),
    ("один круг", "wide", ["-tail", "-ahead", "1", "-width", str(w * 3 // 2), "-part", "5"]),
    ("два круга", "wide", ["-tail", "-ahead", "2", "-width", str(w), "-part", "3"]),
    ("правка кругов", "rounds", ["-s", "50", "-pick", "4", "-width", "12"]),
    ("до конца, шире", "wide", ["-tail", "-ahead", "9", "-width", str(w * 2), "-part", "4", "-pick", "3"]),
    ("один круг, мелко", "wide", ["-tail", "-ahead", "1", "-width", str(w), "-part", "4", "-bin", "15"]),
]


def explore(src, er, ahead, width, step=1):
    """Поиск без случайности, когда у каждого на `er` меньше восстановления энергии."""
    text = open(src, encoding="utf8").read()
    head, body = text[: text.index("\nactive") + 1], text[text.index("\nactive") + 1 :]
    names = re.findall(r"^(\w+) char ", head, re.M)
    cut = "".join(f"{n} add stats er={-er};\n" for n in names)
    start, out = os.path.join(a.dir, "low.txt"), os.path.join(a.dir, "low-out")
    open(start, "w", encoding="utf8", newline="\n").write(head + cut + body)
    if os.path.exists(out + ".txt"):
        os.remove(out + ".txt")
    run("wide", start, "-o", out, "-tail", "-ahead", str(ahead), "-width", str(width), "-part", "8", "-bin", "30", "-rot", "6", "-fixed", "-s", "1", *more, *(["-repeat"] if step % 2 == 0 else []))
    if not os.path.exists(out + ".txt"):
        return None
    found = open(out + ".txt", encoding="utf8").read()
    to = os.path.join(a.dir, f"scout-{er}-{ahead}.txt")
    open(to, "w", encoding="utf8", newline="\n").write(head + found[found.index("\nactive") + 1 :])
    return to


more = ["-ready"] if a.ready else []
now = score(best)
say(f"начало {now:.0f}")
idle, k = 0, 0
if a.scout:
    # разведка: цепочки от лучшей при разном запасе энергии
    for er in map(float, a.scout.split(",")):
        src, seen = best, 0.0
        for step in range(a.steps):
            # через раз — со сменой всех следующих кругов сразу
            to = explore(src, er, 9 if step % 2 == 0 else 1 + step // 2 % 2, 2 * w if step % 2 == 0 else 4 * w, step)
            if to is None:
                break
            v = score(to)
            say(f"разведка, энергии меньше на {er:.0%}, шаг {step + 1}: {v:.0f}")
            if v > now * (1 + 1e-6):
                shutil.copy(to, best)
                now = v
            if v <= seen:
                break
            src, seen = to, v
while time.time() - t0 < a.s and idle < len(MODES):
    name, exe, args = MODES[k % len(MODES)]
    k += 1
    out = os.path.join(a.dir, "try")
    if os.path.exists(out + ".txt"):
        os.remove(out + ".txt")
    base = ["-rot", "6", *how, *more]
    text = run(exe, best, "-o", out, *args, *base, *(["-s", "1", "-bin", "30"] if exe == "wide" and "-bin" not in args else ["-s", "1"] if exe == "wide" else []))
    if not os.path.exists(out + ".txt"):
        say(f"{name}: ничего")
        idle += 1
        continue
    v = score(out + ".txt")
    if v > now * (1 + 1e-6):
        shutil.copy(out + ".txt", best)
        say(f"{name}: {now:.0f} → {v:.0f}")
        now, idle = v, 0
    else:
        say(f"{name}: {v:.0f}, не лучше")
        idle += 1
say(f"итог {now:.0f}")
