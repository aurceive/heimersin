"""Много коротких спусков от возмущённых ротаций (docs/search/wide.md).

    python tools/search/jump.py папка начало.txt [ещё.txt …] [-s 600] [-threads 9] [-energy от,до,k | -fixed] [-ready] [-seed 1]

Из запаса лучших берётся ротация и меняется сразу во всех кругах: два выхода местами, каст в другой выход,
лишний выход, выход убран, обычные атаки добавлены или убраны, поле носителя длиннее или короче, половина
кругов от другой ротации. Потом узкий пучок (`wide -tail`) без случайности спускает её вниз, и результат
оценивается на случайной энергии. Каждый спуск — один поток. Запас — `-keep` разных лучших. Лучшая —
`папка/best.txt`, запас — `папка/pool/`, журнал — `папка/log.txt`.
"""
import argparse
import os
import random
import re
import subprocess
import sys
import threading
import time

sys.stdout.reconfigure(encoding="utf-8")
ap = argparse.ArgumentParser()
ap.add_argument("dir")
ap.add_argument("start", nargs="+")
ap.add_argument("-s", type=float, default=600)
ap.add_argument("-threads", type=int, default=9)
ap.add_argument("-energy", default="")
ap.add_argument("-fixed", action="store_true")
ap.add_argument("-ready", action="store_true")
ap.add_argument("-seed", type=int, default=1)
ap.add_argument("-keep", type=int, default=8)
ap.add_argument("-width", default="2")
ap.add_argument("-bin", default="60")
ap.add_argument("-er", type=float, default=0.0)
a = ap.parse_args()
root = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
os.makedirs(os.path.join(a.dir, "pool"), exist_ok=True)
t0 = time.time()
how = ["-fixed"] if a.fixed else ["-energy", a.energy] if a.energy else []
lock, rnd = threading.Lock(), random.Random(a.seed)


def run(name, *args, wait=180):
    exe = os.path.join(root, "target", "release", name + (".exe" if os.name == "nt" else ""))
    env = {**os.environ, "RAYON_NUM_THREADS": "1", "ANANKE_MEM_GB": "0.6"}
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


def load(p):
    text = open(p, encoding="utf8").read()
    i = text.index("\nactive") + 1
    lines = [l.strip().rstrip(";") for l in text[i:].split("\n")[1:] if l.strip()]
    out = []
    for l in lines:
        exits = []
        for e in l.split("; "):
            if " " not in e:
                continue  # ожидания поиску не нужны
            who, acts = e.split(" ", 1)
            v = []
            for x in acts.split(", "):
                k, _, n = x.partition(":")
                v += [k] * int(n or 1)
            exits.append([who, v])
        out.append(exits)
    return text[:i], out


def dump(head, circles, p):
    body = "\n".join("; ".join(f"{w} {', '.join(v)}" for w, v in c if v) + ";" for c in circles)
    open(p, "w", encoding="utf8", newline="\n").write(f"{head}active {circles[0][0][0]};\n{body}\n")


cast = lambda x: x.startswith(("skill", "burst"))


def join(c):
    """Соседние выходы одного героя — один выход."""
    out = []
    for w, v in c:
        if out and out[-1][0] == w:
            out[-1][1] += v
        elif v:
            out.append([w, list(v)])
    return out


def shake(c, r, op, x, y, z):
    """Одно и то же изменение круга: доли `x`, `y`, `z` выбирают место."""
    c = [[w, list(v)] for w, v in c]
    n = len(c)
    i, j = int(x * n), int(y * n)
    main = max(range(n), key=lambda k: len(c[k][1]))
    if op == "swap":
        c[i], c[j] = c[j], c[i]
    elif op == "move":
        c.insert(j, c.pop(i))
    elif op == "cast":
        k = [q for q, s in enumerate(c[i][1]) if cast(s)]
        if k:
            q = k[int(z * len(k))]
            c.insert(j, [c[i][0], [c[i][1].pop(q)]])
    elif op == "extra":
        k = [e for e in c if e[0] != c[main][0]]
        w = k[int(x * len(k))][0] if k else c[i][0]
        c.insert(j, [w, [["attack"], ["skill"], ["attack", "dash"], ["burst"]][int(z * 4)]])
    elif op == "drop":
        k = [q for q in range(n) if q != main]
        if k:
            c.pop(k[int(x * len(k))])
    elif op == "order":
        k = [q for q, s in enumerate(c[i][1]) if cast(s)]
        if len(k) > 1:
            p, q = k[int(y * len(k))], k[int(z * len(k))]
            c[i][1][p], c[i][1][q] = c[i][1][q], c[i][1][p]
    elif op == "shorter":
        v = c[main][1]
        q = int((0.4 + 0.6 * x) * len(v))
        del v[q : q + 1 + int(5 * y)]
    elif op == "longer":
        v = c[main][1]
        q = int(x * len(v))
        v[q:q] = v[q : q + 2 + int(6 * y)] if all(not cast(s) for s in v[q : q + 2 + int(6 * y)]) else ["attack"] * 3
    elif op == "field":
        # каст поддержки — посреди поля носителя
        w, v = c[main]
        q = int((0.2 + 0.6 * x) * len(v))
        k = [e for e in range(n) if e != main and any(map(cast, c[e][1]))]
        if k:
            e = k[int(y * len(k))]
            e_who, e_acts = c[e]
            c[main : main + 1] = [[w, v[:q]], [e_who, list(e_acts)], [w, v[q:]]]
            if z < 0.5:
                c.pop(e if e < main else e + 2)
    return join(c)


OPS = ["swap", "move", "cast", "cast", "extra", "extra", "drop", "order", "shorter", "longer", "field"]
pool = []  # (оценка, файл)
seen = set()
stat = {}


def put(v, p, why):
    """Новая ротация — в запас; возвращает, лучшая ли она."""
    with lock:
        if any(abs(v - q[0]) < 1e-3 for q in pool):
            return False
        to = os.path.join(a.dir, "pool", f"{len(seen)}.txt")
        seen.add(to)
        open(to, "w", encoding="utf8", newline="\n").write(open(p, encoding="utf8").read())
        top = not pool or v > pool[0][0]
        old = pool[0][0] if pool else 0
        pool.append((v, to))
        pool.sort(reverse=True)
        del pool[a.keep :]
        if top:
            open(os.path.join(a.dir, "best.txt"), "w", encoding="utf8", newline="\n").write(open(p, encoding="utf8").read())
            say(f"{why}: {old:.0f} → {v:.0f}")
        return top


for p in a.start:
    put(score(p), p, "начало")
count = [0]


def work(k):
    while time.time() - t0 < a.s:
        with lock:
            # чаще от лучших
            q = min(int(rnd.expovariate(0.6)), len(pool) - 1)
            src = pool[q][1]
            two = rnd.choice(pool)[1]
            ops = [rnd.choice(OPS) for _ in range(rnd.choice([1, 1, 2, 2, 3]))]
            args = [(op, rnd.random(), rnd.random(), rnd.random()) for op in ops]
            first, mix = rnd.random() < 0.7, rnd.random() < 0.15 and two != src
            cut = rnd.randrange(1, 6)
        head, c = load(src)
        if mix:
            c = c[:cut] + load(two)[1][cut:]
            ops = ["mix", *ops[1:]]
            args = args[1:]
        for op, x, y, z in args:
            # первый круг — разгон, он часто особый
            c = [r if n == 0 and first else shake(r, None, op, x, y, z) for n, r in enumerate(c)]
        f, out = os.path.join(a.dir, f"t{k}.txt"), os.path.join(a.dir, f"o{k}")
        if a.er:
            names = re.findall(r"^(\w+) char ", head, re.M)
            low = head + "".join(f"{n} add stats er={-a.er};\n" for n in names)
        else:
            low = head
        try:
            dump(low, c, f)
        except (IndexError, ValueError):
            continue
        if os.path.exists(out + ".txt"):
            os.remove(out + ".txt")
        run("wide", f, "-o", out, "-tail", "-ahead", rnd.choice(["1", "9"]), "-width", a.width, "-part", "2", "-bin", a.bin, "-rot", "6", "-fixed", "-s", "25", "-tops", "2", *(["-ready"] if a.ready else []))
        res = out + ".txt" if os.path.exists(out + ".txt") else None
        name = "+".join(ops)
        with lock:
            count[0] += 1
            s = stat.setdefault(name.split("+")[0], [0, 0])
            s[0] += 1
        if res:
            if a.er:
                t = open(res, encoding="utf8").read()
                t = head + t[t.index("\nactive") + 1 :]
                open(res, "w", encoding="utf8", newline="\n").write(t)
            v = score(res)
            if v and put(v, res, name):
                stat[name.split("+")[0]][1] += 1


t = [threading.Thread(target=work, args=(k,)) for k in range(a.threads)]
[x.start() for x in t]
[x.join() for x in t]
say(f"итог {pool[0][0]:.0f}; спусков {count[0]}; запас {' '.join(f'{v:.0f}' for v, _ in pool)}")
say("ходы (проб, лучших): " + ", ".join(f"{k} {v[0]}/{v[1]}" for k, v in sorted(stat.items())))
