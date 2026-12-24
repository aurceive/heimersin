"""Рельеф пространства ротаций: срезы, карта вершин и страница с графиками (docs/theory/relief.md).

    python tools/study/relief.py отряд папка ротация.txt [-starts папка_ротаций] [-o страница.html]

Отряды — `user` и `flins`: места круга, паузы и роллы заданы для них в `SQUADS`, страница — `relief/отряд.html`. Каждый
шаг пишет свой файл в `папка` и пропускается, если файл уже есть. Без `-starts` карта вершин строится от самой ротации,
отойдя на 2–16 правок. Считает `relief` и `score`: из `target/release`, а если их нет — из `target/quick`.
"""
import argparse, base64, glob, itertools, json, os, re, subprocess, sys

import numpy as np

sys.stdout.reconfigure(encoding="utf-8")
ap = argparse.ArgumentParser()
ap.add_argument("squad", choices=["user", "flins"])
ap.add_argument("dir")
ap.add_argument("rotation")
ap.add_argument("-starts")
ap.add_argument("-o")
a = ap.parse_args()
here = os.path.dirname(os.path.abspath(__file__))
os.makedirs(a.dir, exist_ok=True)
at = lambda n: os.path.join(a.dir, n)
env = {"RAYON_NUM_THREADS": "10", "ANANKE_MEM_GB": "5", **os.environ}
SRC = open(a.rotation, encoding="utf8").read()
HEAD, BODY = SRC.split("active ", 1)
# взрыв по готовности — короткой записью: `flins burst?`
fold = lambda l: re.sub(r"if \.(\w+)\.burst\.ready \{ \w+ burst; \}", r"\1 burst?;", l.strip()).rstrip(";")
L = [fold(l) for l in BODY.splitlines()[1:] if l.strip()]
FAR = (1, 2, 3, 4, 6, 8, 12, 16, 24)


def exe(n):
    for d in ("release", "quick"):
        p = os.path.join(here, "..", "..", "target", d, n + (".exe" if os.name == "nt" else ""))
        if os.path.exists(p):
            return os.path.abspath(p)
    raise SystemExit(f"нет программы {n}: cargo build --release")


def run(name, *args, text=None):
    r = subprocess.run([exe(name), *map(str, args)], input=text, capture_output=True, text=True, encoding="utf8", env=env)
    if r.returncode:
        raise SystemExit(r.stderr[-600:])
    return r.stdout


def step(name, make):
    if not os.path.exists(at(name)):
        print(name, flush=True)
        t = make()
        open(at(name), "w", encoding="utf8", newline="\n").write(t)
    return open(at(name), encoding="utf8").read().splitlines()


def evals(name, rots, mode=None):
    """DPS и длина боя каждой ротации в условиях `mode`, без него — в основных условиях отряда."""
    mode = Q["mode"] if mode is None else mode
    v = step(name, lambda: run("relief", "eval", a.rotation, *mode, text="\n".join("; ".join(r) for r in rots)))
    return np.array([[float(x) for x in l.split()] if l[0] != "-" else (np.nan,) * 2 for l in v])


def put(path, circles):
    open(path, "w", encoding="utf8", newline="\n").write(HEAD + f"active {circles[0].split()[0]};\n" + "".join(c + ";\n" for c in circles))


def places(v):
    return ", ".join(x for x in v if x)


def user(n):
    """Круг с таким числом атак в шести местах."""
    x = [f"attack:{k}" if k else None for k in n]
    v = ["skill[hold=1]", x[0], "burst", x[1], "dash", x[2], "dash", x[3], "skill[unseal=2]", x[4], "skill[unseal=3]", x[5]]
    return "odette skill, skill; yaemiko skill, skill, walk, skill; danica burst; anastasya " + places(v)


def flins(n):
    x = [f"attack:{k}" if k else None for k in n]
    v = ["skill", "skill", x[0], "burst", x[1], "walk", x[2], "charge", x[3], "skill", x[4], "burst", x[5]]
    return "ineffa skill, burst?; columbina attack:1, skill, burst?; sucrose attack:1, skill, burst?; flins " + places(v)


def pause(c, x, y):
    """Паузы: перед самым длинным выходом носителя и перед первым взрывом в нём (нет взрыва — перед последним действием)."""
    if not (x or y):
        return c
    v = exits(c)
    k = max((i for i, e in enumerate(v) if e[0] == Q["carry"]), key=lambda i: len(v[i][1]))
    who, act = v[k]
    b = next((i for i, w in enumerate(act) if w.startswith("burst")), len(act) - 1)
    out = [f"{w} {', '.join(e)}" for w, e in v[:k]]
    out += [f"wait({x})"] * (x > 0) + [f"{who} {', '.join(act[:b])}"] * (b > 0) + [f"wait({y})"] * (y > 0) + [f"{who} {', '.join(act[b:])}"]
    return "; ".join(out + [f"{w} {', '.join(e)}" for w, e in v[k + 1 :]])


def exits(c):
    """Выходы круга: герой и его действия подряд."""
    v = []
    for e in filter(None, (e.strip() for e in c.split(";"))):
        w, r = e.split(" ", 1)
        if not v or v[-1][0] != w:
            v.append((w, []))
        v[-1][1].extend(x.strip() for x in r.split(","))
    return v


def split(n, a, b):
    """`n` роллов на два стата в отношении рекорда, не больше 12 в каждом."""
    x = min(12, round(n * a / (a + b)))
    y = min(12, n - x)
    return n - y, y


def gear():
    """Роллы ВЭ Анастасии и Даники (2–12), остальное — в крит и атаку: без случайности и на 48 раскладах."""
    def subs(src, who, **k):
        def f(m):
            l = m[0]
            for s, n in k.items():
                l = re.sub(rf"(\b{s}=[\d.]+\*)\d+", rf"\g<1>{n}", l)
            return l
        return re.sub(rf"^{who} add stats hp=253.*$", f, src, flags=re.M)

    os.makedirs(at("er"), exist_ok=True)
    fs = []
    for e, d in itertools.product(range(2, 13), repeat=2):
        t = SRC
        for who, stats in Q["gear"](e, d).items():
            t = subs(t, who, **stats)
        fs.append(at(f"er/{e:02d}-{d:02d}.txt"))
        open(fs[-1], "w", encoding="utf8", newline="\n").write(t)
    o = "".join(run("score", "-rot", 6, *Q["lag"], "-energy", "480,720,48", *fs[i : i + 60]) for i in range(0, 121, 60))
    return json.dumps([[round(float(x)) for x in re.findall(p, o)] for p in (r"([\d.]+) DPS;", r"энергия: ([\d.]+)")])


def user_gear(e, d):
    cr, cd = split(26 - e, 11, 10)
    x = 16 - d
    return {"tsaritsa": dict(er=e, cr=cr, cd=cd), "danica": dict(er=d, cr=min(12, x), cd=2 + max(0, x - 12))}


def trade(who, er, stats):
    """`er` роллов ВЭ; разницу отдают или забирают по очереди `stats`, от 2 до 12 в каждом."""
    line = re.search(rf"^{who} add stats hp=253.*$", SRC, re.M)[0]
    n = {k: int(re.search(rf"\b{re.escape(k)}=[\d.]+\*(\d+)", line)[1]) for k in ("er", *stats)}
    left = er - n["er"]
    n["er"] = er
    while left:
        d = 1 if left > 0 else -1
        k = next((k for k in sorted(stats, key=lambda k: -n[k] * d) if 2 <= n[k] - d <= 12), None)
        if k is None:
            break
        n[k] -= d
        left -= d
    return n


SQUADS = {
    # условия, для которых рельеф user снят: без задержки перед действиями
    "user": dict(circle=user, first=True, carry="anastasya", gear=user_gear, lag=["-lag", "0,0"], mode=["-lag", "0,0"], peaks=["-lag", "0,0"], waits=[], check=[]),
    "flins": dict(circle=flins, first=False, carry="flins", gear=lambda e, d: {"flins": trade("flins", e, ["atk%", "cr", "cd"]), "sucrose": trade("sucrose", d, ["atk%", "em", "cr"])}, lag=[], mode=["-energy", 6], peaks=["-rolls", 4], waits=["-energy", 24], check=["-energy", 100]),
}
Q = SQUADS[a.squad]


def tokens(c):
    out = []
    for e in filter(None, (e.strip() for e in c.split(";"))):
        w, r = e.split(" ", 1) if " " in e else (e, "")
        for x in r.split(","):
            x, _, k = x.strip().partition(":")
            out += [w[:3] + " " + x] * (int(k) if k else 1)
    return out


def distances(rots):
    """Сколько действий надо вставить, убрать или заменить, чтобы из одной ротации получить другую."""
    voc, n = {}, len(rots)
    I, J = np.triu_indices(n, 1)
    D = np.zeros(len(I))
    for c in range(6):
        t = [[voc.setdefault(x, len(voc) + 1) for x in tokens(r[c])] for r in rots]
        ln, m = np.array([len(x) for x in t]), max(map(len, t))
        A = np.zeros((n, m), int)
        for i, x in enumerate(t):
            A[i, : len(x)] = x
        P = np.zeros((m + 1, m + 1, len(I)), np.int16)
        P[:, 0] = P[0] = np.arange(m + 1)[:, None]
        for i, j in itertools.product(range(1, m + 1), repeat=2):
            P[i, j] = np.minimum(np.minimum(P[i - 1, j], P[i, j - 1]) + 1, P[i - 1, j - 1] + (A[I, i - 1] != A[J, j - 1]))
        D += P[ln[I], ln[J], np.arange(len(I))]
    X = np.zeros((n, n))
    X[I, J] = D
    return X + X.T


def plane(D):
    """Точки на плоскости с похожими расстояниями и средняя ошибка (stress)."""
    n = len(D)
    H = np.eye(n) - 1 / n
    w, v = np.linalg.eigh(-H @ (D**2) @ H / 2)
    o = np.argsort(-w)[:2]
    X = v[:, o] * np.sqrt(np.maximum(w[o], 1e-9))
    far = lambda X: np.sqrt(((X[:, None] - X[None]) ** 2).sum(-1))
    for _ in range(400):
        B = -D / (far(X) + 1e-9)
        np.fill_diagonal(B, 0)
        np.fill_diagonal(B, -B.sum(1))
        X = B @ X / n
    X -= X.mean(0)
    return X / abs(X).max(), float(np.sqrt(((far(X) - D) ** 2).sum() / (D**2).sum()))


J = {}
i16 = lambda x: base64.b64encode(np.where(np.isnan(x), -1, np.round(x / 10)).astype("<i2").tobytes()).decode()

# шесть мест круга
C = np.array(list(itertools.product(range(6), repeat=6)))
six = [([L[0]] if Q["first"] else [Q["circle"](n)]) + [Q["circle"](n)] * 5 for n in C]
total = C.sum(1)


def profile(x, y, steps):
    """Лучший и медианный DPS `y` для каждого значения `x`."""
    m = [(v, x == v if len(steps) == 1 else (x >= v) & (x < v + steps[1])) for v in (np.unique(x) if len(steps) == 1 else np.arange(steps[0], steps[2], steps[1]))]
    return [[float(v), int(np.nanmax(y[k])), int(np.nanmedian(y[k]))] for v, k in m if (k & ~np.isnan(y)).any()]


def sixth(tag, name, mode=None):
    d, t = evals(name, six, mode).T
    J["six" + tag], J["sum" + tag], J["len" + tag] = i16(d), profile(total, d, [1]), profile(t / 6, d, [16, 0.25, 26])
    J["top" + tag] = [[C[i].tolist(), round(d[i]), round(float(t[i] / 6), 2)] for i in np.argsort(-np.nan_to_num(d))[:12]]


# паузы
s = np.add.outer(range(61), range(61))


def pauses(tag, name, mode):
    for w, where in (("all", range(6)), ("one", [2])):
        v = evals(f"{name}_{w}.out", ([pause(c, x, y) if i in where else c for i, c in enumerate(L)] for x in range(61) for y in range(61)), mode)
        W = v[:, 0].reshape(61, 61)
        J[f"w{tag}_{w}"], J[f"ws{tag}_{w}"] = i16(W.ravel()), [round(float(np.median(W[s == k]))) for k in range(61)]


sixth("", "six.out")
pauses("", "wait", Q["waits"] or Q["mode"])
if a.squad != "user":
    # то же без задержки и без случайности: чтобы увидеть, что она меняет
    sixth("0", "six_det.out", ["-lag", "0,0"])
    pauses("0", "wait_det", ["-lag", "0,0"])
J["er"] = json.loads(step("er.json", gear)[0])

# случайные правки
PEAKS = Q["peaks"]
base = float(step("far_0.tsv", lambda: run("relief", "peaks", a.rotation, "-n", 1, "-far", "0,0", "-stay", *PEAKS))[0].split("\t")[2])
J["far"] = {}
for k, key in (("all", []), ("one", ["-one"])):
    J["far"][k] = []
    for r in FAR:
        v = step(f"far_{k}_{r}.tsv", lambda: run("relief", "peaks", a.rotation, "-n", 300, "-far", f"{r},{r}", "-stay", *PEAKS, *key))
        J["far"][k].append([r] + [round(float(q), 4) for q in np.quantile([float(l.split("\t")[2]) / base for l in v], [0.1, 0.25, 0.5, 0.75, 0.9])])

# вершины
starts = sorted(glob.glob(os.path.join(a.starts, "*.txt"))) if a.starts else [a.rotation]
v = step("peaks0.tsv", lambda: run("relief", "peaks", *starts, "-n", len(starts) if a.starts else 100, "-far", "0,0" if a.starts else "2,16", *PEAKS))
v = sorted(((float(x[3]), float(x[2]), x[4].split(" | ")) for x in (l.split("\t") for l in v)), key=lambda x: -x[0])
if Q["check"]:
    # спуск видел мало раскладов и льстит вершинам: высота — на большем числе
    e = evals("peaks.out", (x[2] for x in v), Q["check"])[:, 0]
    print(f"вершины на раскладах спуска выше, чем на {Q['check'][-1]} других: медиана {np.nanmedian([x[0] / y for x, y in zip(v, e)]) * 100 - 100:+.1f} %; с ошибкой {np.isnan(e).sum()}")
    v.append((None, None, L))
    e = np.append(e, evals("record.out", [L], Q["check"])[0, 0])
    v = sorted(((float(y), x[1], x[2]) for x, y in zip(v, e) if y == y), key=lambda x: -x[0])
top = list({round(x[0]): x for x in reversed(v)}.values())[::-1]
D = distances([x[2] for x in top])
X, stress = plane(D)
order = lambda r: "-".join(dict.fromkeys(e.strip()[:3] for e in r[2].split(";")))
J["map"] = [[round(float(x), 3), round(float(y), 3), round(p[0]), order(p[2]), int(D[0, i])] for i, ((x, y), p) in enumerate(zip(X, top))]
J["desc"] = [[round(x[1]), round(x[0])] for x in v if x[1] and x[0] - x[1] > 500]
high, dps = np.triu_indices(15, 1), np.array([x[0] for x in top])
print(f"вершин {len(top)} из {len(v)}; ошибка карты {stress:.2f}; расстояние: между любыми {np.median(D[np.triu_indices(len(D), 1)]):.0f}, между лучшими 15 — {np.median(D[:15, :15][high]):.0f}")
print("связь начала и вершины", np.corrcoef(np.array(J["desc"]).T)[0, 1].round(2), "; расстояния до лучшей и DPS", np.corrcoef(D[0, 1:], dps[1:])[0, 1].round(2))

# смеси кругов: пары лучших двенадцати и треугольник трёх далёких
P = [x[2] for x in top[:12]]
mix = [(i, j, m) for i, j in itertools.combinations(range(len(P)), 2) for m in range(64)]
E = evals("mix.out", ([P[j if m >> k & 1 else i][k] for k in range(6)] for i, j, m in mix))[:, 0]
# вершины — на тех же раскладах, что и смеси: у каждой пары это наборы 0 и 63
E = E.reshape(-1, 64)
mean, best = (E[:, :1] + E[:, 63:]) / 2, np.maximum(E[:, :1], E[:, 63:])
E = E[:, 1:63]
print(f"смеси кругов: {E.size}, не играется {np.isnan(E).mean():.0%}, медиана к среднему двух вершин {np.nanmedian(E / mean) * 100 - 100:+.1f} %, выше обеих {np.nansum(E > best * 1.00001)}")
tri = max(itertools.combinations(range(8), 3), key=lambda t: min(D[x, y] for x, y in itertools.combinations(t, 2)))
Z = list(itertools.product(range(3), repeat=6))
E = evals("tri.out", ([P[tri[c]][i] for i, c in enumerate(z)] for z in Z))[:, 0]
cells = {}
for z, e in zip(Z, E):
    cells.setdefault((z.count(0), z.count(1), z.count(2)), []).append(e)
J["tri"] = {"cells": [[*k, None if np.isnan(e).all() else round(np.nanmax(e))] for k, e in cells.items()]}

page = open(os.path.join(here, "relief", a.squad + ".html"), encoding="utf8").read()
for k, f in (("/*CSS*/", "lib.css"), ("/*LIB*/", "lib.js")):
    page = page.replace(k, open(os.path.join(here, "relief", f), encoding="utf8").read())
page = page.replace("/*DATA*/", json.dumps(J, separators=(",", ":"), ensure_ascii=False))
out = a.o or at("relief.html")
open(out, "w", encoding="utf8", newline="\n").write(page)
print(out)
