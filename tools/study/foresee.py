"""How well the order of edits can be guessed without fights (docs/theory/no-fights.md).

    python tools/study/foresee.py data.jsonl

The data is written by `foresee rotation.txt -o data.jsonl`: a descent, every step of which has about a thousand edits of one
rotation played for real. The guesses for a step learn only from the steps before it. Needs numpy, scipy, scikit-learn.
"""
import collections, json, sys

import numpy as np
import scipy.sparse as sp
from scipy.stats import spearmanr
from sklearn.linear_model import Ridge
from sklearn.metrics.pairwise import rbf_kernel

FROM = 3  # the first steps have too little to learn from
CLIP = 0.15
WINS = 15  # this many best variants of a step count as finds

lines = open(sys.argv[1], encoding="utf8").read().splitlines()
acts, rows = json.loads(lines[0])["acts"], [json.loads(l) for l in lines[1:]]
who = [a.split()[0] for a in acts]
casts = {i for i, a in enumerate(acts) if a.split()[1].startswith(("skill", "burst"))}


def near(c):
    """Single actions, pairs and triples in a row; the circle is closed."""
    f, n = collections.Counter(), len(c)
    for i, a in enumerate(c):
        b, d = c[(i + 1) % n], c[(i + 2) % n]
        f[a] += 1
        f[a, b] += 1
        f[a, b, d] += 0.5
    return f


def far(c):
    """The same and how long ago each skill and burst was, which is what buffs depend on."""
    f, n = near(c), len(c)
    for i, a in enumerate(c):
        seen = set()
        for k in range(1, n):
            p = c[i - k]
            if p in casts and p not in seen:
                seen.add(p)
                f["act", a, p, min(k.bit_length(), 5)] += 1
                f["who", who[a], p, min(k.bit_length(), 5)] += 1
    return f


step = np.array([r["step"] for r in rows])
few = np.array([np.mean(r["few"]) for r in rows])
truth = np.array([np.nan if r["truth"] is None else r["truth"] for r in rows], float)
base = {s: np.flatnonzero(step == s)[0] for s in set(step)}
at = np.array([base[s] for s in step])
gain = np.clip(few / few[at] - 1, -CLIP, CLIP)


def matrix(kind):
    cells, f = {}, [kind(r["circle"]) for r in rows]
    for x in f:
        for k in x:
            cells.setdefault(k, len(cells))
    i = [i for i, x in enumerate(f) for _ in x]
    m = sp.csr_matrix(([v for x in f for v in x.values()], (i, [cells[k] for x in f for k in x])), shape=(len(f), len(cells)))
    return m - m[at]


def after(k):
    """Damage minus the price of time at the end of circle k: the fight is cut there."""
    price = few[at] / 60
    return np.array([r["ends"][k - 1][0] - p * r["ends"][k - 1][1] if len(r["ends"]) >= k else -1e12 for r, p in zip(rows, price)])


NEAR, FAR = matrix(near), matrix(far)


def ridge(x, old, cur, s):
    return Ridge(alpha=30, fit_intercept=False, solver="sparse_cg", tol=1e-3).fit(x[old], gain[old], 0.6 ** (s - 1 - step[old])).predict(x[cur])


def kernel(x, old, cur, s):
    old = old[-4000:]
    size = x[old].multiply(x[old]).sum(1).mean()
    k = lambda a: rbf_kernel(a, x[old], gamma=0.5 / size) + rbf_kernel(a, x[old], gamma=0.025 / size)
    return k(x[cur]) @ np.linalg.solve(k(x[old]) + 0.1 * np.eye(len(old)), gain[old])


found = collections.defaultdict(list)
for s in range(FROM, step.max() + 1):
    cur, old = np.flatnonzero(step == s)[1:], np.flatnonzero(step < s)
    # the first 150 variants, in random order, are played on other rolls; past them only the best ones are
    fair = np.flatnonzero(~np.isnan(truth[cur]) & (np.arange(len(cur)) < 150))
    wins = np.argsort(-few[cur])[:WINS]
    calm = np.array([-1e12 if rows[i]["calm"] is None else rows[i]["calm"] for i in cur], float)
    ways = {
        "one fight without randomness": calm,
        **{f"four fights cut after circle {k}": after(k)[cur] for k in (1, 2, 3, 4)},
        "guess: neighbours": ridge(NEAR, old, cur, s),
        "guess: neighbours and casts before": ridge(FAR, old, cur, s),
        "guess: the same, not linear": kernel(FAR, old, cur, s),
        "four fights": few[cur],
        "random": np.random.default_rng(s).random(len(cur)),
    }
    for name, v in ways.items():
        order = np.argsort(-v)
        found[name].append([spearmanr(v[fair], truth[cur][fair])[0]] + [np.isin(wins, order[: int(q * len(cur))]).mean() for q in (0.1, 0.3)])
print(f"{sys.argv[1]}: variants {len(rows)}\n{'':36s} order  finds in the first 10 %  30 %")
for name, v in found.items():
    print(f"{name:36s} {np.mean(v, 0)[0]:5.2f} {np.mean(v, 0)[1]:18.0%} {np.mean(v, 0)[2]:10.0%}")
