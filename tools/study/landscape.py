"""Разбор пространства ротаций, построенного программой `space` (docs/theory/rotation-space.md).

    python tools/study/landscape.py out [-lam DPS] [-once u2,u3]

`-once` — варианты, которые тратят то, что второй раз за ротацию не взять (снятие печати): в классы и
слияние входит, какие из них уже были.

Лист оценивается числом S = (урон − λ·время) в процентах урона одной средней ротации лучшего
боя; λ — лучший DPS пространства. У лучшего листа S = 0, у остальных меньше. Для суммы кусков
S складывается, поэтому отклонение от суммы — и есть нелинейность.
"""
import argparse
import itertools
import json
import sys

import numpy as np

sys.stdout.reconfigure(encoding="utf-8")
ap = argparse.ArgumentParser()
ap.add_argument("out")
ap.add_argument("-lam", type=float)
ap.add_argument("-once", default="")
a = ap.parse_args()
names = json.load(open(a.out + ".json", encoding="utf8"))["layers"]
K = [len(x) for x in names]
L = len(K)
raw = np.fromfile(a.out + ".bin", "<f8").reshape(-1, 2)
cuts = np.cumsum([1] + [int(np.prod(K[:k])) for k in range(1, L + 1)])
nodes = np.split(raw[: cuts[-1]], cuts[:-1])  # по глубинам 0..L
leaf = raw[cuts[-1] :]
dps = leaf[:, 0] / leaf[:, 1]
best = int(dps.argmax())
lam = a.lam or dps[best]
unit = leaf[best, 0] / L / 100
S = (leaf[:, 0] - lam * leaf[:, 1]) / unit
X = S.reshape(K)
word = lambda i: " ".join(names[k][c] for k, c in enumerate(np.unravel_index(i, K)))
print(f"листьев {len(S)}, лучший {dps[best]:.0f} DPS: {word(best)}")
print("S: доли листьев не хуже −1/−3/−10/−30:", " ".join(f"{(S >= -x).mean():.2%}" for x in (1, 3, 10, 30)), f"; медиана {np.median(S):.0f}")

# 1. Нелинейность: разложение дисперсии по числу взаимодействующих мест
def anova(X):
    n = X.ndim
    v = {}
    for r in range(n + 1):
        for s in itertools.combinations(range(n), r):
            m = X.mean(axis=tuple(i for i in range(n) if i not in s))
            v[s] = m.var() - sum(v[t] for q in range(r) for t in itertools.combinations(s, q))
    tot = X.var()
    one = sum(x for s, x in v.items() if len(s) == 1) / tot
    near = sum(x for s, x in v.items() if len(s) == 2 and s[1] == s[0] + 1) / tot
    far = sum(x for s, x in v.items() if len(s) == 2 and s[1] > s[0] + 1) / tot
    run3 = sum(x for s, x in v.items() if len(s) == 3 and s[2] == s[0] + 2) / tot
    return one, near, far, run3, 1 - one - near - far - run3

def report(X, what):
    one, near, far, run3, rest = anova(X)
    print(f"  {what}: одно место {one:.1%}, соседняя пара {near:.1%}, дальняя пара {far:.1%}, тройка подряд {run3:.1%}, остальное {rest:.1%}; разброс {X.std():.1f}")

print("\n1. Из чего складывается разброс")
report(X, "всё пространство")
# половина вариантов каждого слоя, лучшая по среднему лучшей четверти листьев с ней
keep = []
for k in range(L):
    m = np.moveaxis(X, k, 0).reshape(K[k], -1)
    q = np.quantile(m, 0.99, axis=1)
    keep.append(np.sort(np.argsort(-q)[: max(2, (K[k] + 1) // 2)]))
report(X[np.ix_(*keep)], "лучшая половина вариантов")

# 2. Рельеф: местные вершины при замене одного места
top = np.ones(X.shape, bool)
for k in range(L):
    top &= X >= X.max(axis=k, keepdims=True)
t = np.sort(X[top])[::-1]
rng = np.random.default_rng(1)
got = []
for _ in range(2000):
    p = [int(rng.integers(n)) for n in K]
    while True:
        c = [(X[tuple(p[:k] + [j] + p[k + 1 :])], k, j) for k in range(L) for j in range(K[k])]
        v, k, j = max(c)
        if v <= X[tuple(p)]:
            break
        p[k] = j
    got.append(X[tuple(p)])
got = np.array(got)
print(f"\n2. Рельеф: местных вершин {len(t)} из {len(S)}; первые: {' '.join(f'{x:.2f}' for x in t[:8])}")
print(f"  подъём со случайного места: вершина мира {(got >= -1e-9).mean():.0%}, не хуже −1: {(got >= -1).mean():.0%}, медиана {np.median(got):.2f}, худший {got.min():.1f}")

def key_of(rows, d, h):
    """Признак начала: последние h вариантов и что уже потрачено."""
    key = rows % int(np.prod(K[d - h : d])) if h else np.zeros(len(rows), int)
    c = np.unravel_index(rows, K[:d])
    for o in filter(None, a.once.split(",")):
        used = np.zeros(len(rows), bool)
        for k in range(d):
            used |= c[k] == names[k].index(o)
        key = key * 2 + used
    return key

# 3. Одинаковое будущее: два начала, у которых оценки всех продолжений отличаются на постоянную.
# Только то, что ещё в игре: начала и продолжения, у которых есть лист не хуже −GOOD.
GOOD = 10
EPS = (0.1, 0.5, 1, 2, 5)
def classes(m, e):
    n = 0
    while len(m):
        diff = m - m[0]
        m = m[(diff.max(1) - diff.min(1)) / 2 > e]
        n += 1
        if n == 1500:
            return "1500+"
    return n

print(f"\n3. Одинаковое будущее: классы начал, у которых есть лист не хуже −{GOOD}")
print("  глубина | начал | в игре | " + " | ".join(f"допуск {e}" for e in EPS) + " | размах при одних последних 1 / 2 (худший, медиана)")
for d in range(1, L):
    M = S.reshape(int(np.prod(K[:d])), -1)
    rows = np.flatnonzero(M.max(1) >= -GOOD)
    m = M[np.ix_(rows, np.flatnonzero(M.max(0) >= -GOOD))]
    tail = []
    for h in (1, 2):
        if h < d:
            key = key_of(rows, d, h)
            r = [np.ptp(m[i] - m[np.flatnonzero(key == key[i])[0]]) / 2 for i in range(len(rows))]
            tail.append(f"{max(r):.1f}, {np.median(r):.2f}")
    print(f"  {d} | {M.shape[0]} | {len(rows)} | " + " | ".join(str(classes(m, e)) for e in EPS) + " | " + " / ".join(tail))

# 4. Поддерево одним числом: урон − λ·время к моменту выбора против лучшего листа под узлом
local = [(n[:, 0] - lam * n[:, 1]) / unit for n in nodes]
print("\n4. Оценка узла на месте (урон − λ·время) против лучшего листа под ним")
print("  глубина | узлов | порядок | место узла с лучшим листом | запас, при котором хорошие узлы не теряются | остаётся узлов с этим запасом")
for d in range(1, L):
    e = local[d]
    top = S.reshape(len(e), -1).max(1)
    b = top.argmax()
    c = np.corrcoef(np.argsort(np.argsort(e)), np.argsort(np.argsort(top)))[0, 1]
    # сколько узел может добрать сверх того, что добирает лучший: граница top <= e - e[b] + запас
    err = (top - (e - e[b]))[top >= -GOOD].max()
    print(f"  {d} | {len(e)} | {c:.2f} | {(e > e[b]).sum() + 1} | {err:.1f} | {(e >= e[b] - err).sum()}")

# 5. Поиски, которые ответа не знают
def expand(alive, d):
    return (alive[:, None] * K[d] + np.arange(K[d])).ravel()

print("\n5. Поиск пучком по оценке на месте: потеря (% ротации) и число проб")
for f in (1.0, 0.97, 1.03):
    row = []
    for B in (1, 4, 16, 64, 256):
        alive, seen = np.zeros(1, int), 0
        for d in range(L - 1):
            alive = expand(alive, d)
            seen += len(alive)
            n = nodes[d + 1][alive]
            alive = alive[np.argsort(-(n[:, 0] - f * lam * n[:, 1]))[:B]]
        alive = expand(alive, L - 1)
        row.append(f"{B}: {-S[alive].max():.2f} ({seen + len(alive)})")
    print(f"  λ × {f}: " + "; ".join(row))

print("  слияние: из начал с одинаковыми последними h остаётся лучшее по доигрыванию текущей ротацией; 200 случайных начал")
for h in (0, 1, 2):
    loss, cost = [], []
    for _ in range(200):
        cur, seen = int(rng.integers(len(S))), 0
        while True:
            c = np.unravel_index(cur, K)
            alive = np.zeros(1, int)
            for d in range(1, L):
                alive = expand(alive, d - 1)
                seen += len(alive)
                e = S.reshape(int(np.prod(K[:d])), -1)[alive, np.ravel_multi_index(c[d:], K[d:])]
                key = key_of(alive, d, min(h, d))
                o = np.lexsort((-e, key))
                alive = alive[o[np.r_[True, key[o][1:] != key[o][:-1]]]]
            alive = expand(alive, L - 1)
            seen += len(alive)
            new = int(alive[S[alive].argmax()])
            if S[new] <= S[cur]:
                break
            cur = new
        loss.append(-S[cur])
        cost.append(seen)
    loss = np.array(loss)
    print(f"    h = {h}: вершина мира {(loss < 1e-9).mean():.0%}, потеря не больше 1: {(loss <= 1).mean():.0%}, худшая {loss.max():.1f}; проб в среднем {np.mean(cost):.0f}")
