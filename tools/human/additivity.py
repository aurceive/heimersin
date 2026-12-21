"""Аддитивность урона по кусочкам: насколько урон сборки (открытие + цикл) объясняется суммой
вкладов кусочков, пар, порядка и троек.

    python tools/human/additivity.py assemblies.tsv

assemblies.tsv — `DUMP=файл cycles ...`: урон, открытие, цикл (имена через пробел), по строке на
сборку. Модели вложены одна в другую; подгонка — наименьшие квадраты (малая гребневая
поправка) на 80 % сборок, ошибки — на остальных 20 %.

Признаки:
- `u:p`   — кусочек p в цикле;  `o:p` — кусочек p в открытии;
- `s:p,q` — p и q оба в цикле (без порядка);  `op:o,p` — открытие o и кусочек цикла p;
- `n:p>q` — в цикле сразу за p идёт q (по кругу);
- `t:p,q,r` — три кусочка вместе в цикле;
- `set:…` — весь набор кусочков цикла (без порядка) — таблица по составу;
- `ord:…` — весь цикл с порядком до поворота круга.
"""

import sys
from collections import defaultdict
from itertools import combinations

import numpy as np


def load(path):
    """Строки: урон, открытие, цикл и (если есть) что выполнилось в бою."""
    rows = []
    for line in open(path, encoding="utf-8"):
        parts = line.rstrip("\n").split("\t")
        d, o, c = parts[:3]
        r = tuple(parts[3].split()) if len(parts) > 3 else ()
        rows.append((float(d), tuple(o.split()) if o else (), tuple(c.split()), r))
    return rows


def canon_cycle(c):
    """Цикл с точностью до поворота: начинаем с наименьшего имени."""
    if not c:
        return c
    k = min(range(len(c)), key=lambda i: c[i])
    return c[k:] + c[:k]


def real_feats(r, level):
    """По тому, что выполнилось: счёт кусочков; пары и тройки подряд во времени; последний."""
    f = [f"x:{p}" for p in r]
    if level >= 2:
        f += [f"xx:{a}>{b}" for a, b in zip(r, r[1:])]
    if level >= 3:
        f += [f"xxx:{a}>{b}>{c}" for a, b, c in zip(r, r[1:], r[2:])]
    if level >= 4 and r:
        f += [f"last:{r[-1]}", f"first:{r[0]}"]
    return f


REAL = {
    1: "выполнилось: счёт кусочков",
    2: "+ пары подряд во времени",
    3: "+ тройки подряд",
    4: "+ первый и последний (оборван концом боя)",
}


def feats(o, c, level):
    if level >= 100:
        return real_feats(c, level - 100)
    f = [f"u:{p}" for p in c] + [f"o:{p}" for p in o]
    if level >= 2:
        f += [f"s:{a},{b}" for a, b in combinations(sorted(c), 2)]
        f += [f"op:{x},{p}" for x in o for p in c]
    if level >= 3 and len(c) >= 2:
        f += [f"n:{c[i]}>{c[(i + 1) % len(c)]}" for i in range(len(c))]
    if level >= 4:
        f += [f"t:{a},{b},{d}" for a, b, d in combinations(sorted(c), 3)]
    if level >= 5:
        f.append("set:" + ",".join(sorted(c)))
    if level >= 6:
        f.append("ord:" + ",".join(canon_cycle(c)))
    return f


LEVELS = {
    1: "вклады кусочков",
    2: "+ пары (без порядка), открытие × кусочек",
    3: "+ порядок соседей в цикле",
    4: "+ тройки",
    5: "+ весь состав цикла",
    6: "+ весь цикл с порядком",
}


def fit(rows, level, train, test, lam=1e-6, log=False):
    index = {}
    sets = []
    for d, o, c, r in rows:
        ids = []
        for x in feats(o, r if level >= 100 else c, level):
            ids.append(index.setdefault(x, len(index)))
        sets.append(ids)
    n_f = len(index) + 1  # + свободный член
    y = np.array([r[0] for r in rows])
    if log:
        y = np.log(y)
    scale = y[train].mean()
    yn = y / scale
    xtx = np.zeros((n_f, n_f))
    xty = np.zeros(n_f)
    chunk = 4000
    for s in range(0, len(train), chunk):
        idx = train[s : s + chunk]
        x = np.zeros((len(idx), n_f))
        for r, i in enumerate(idx):
            x[r, -1] = 1.0
            for j in sets[i]:
                x[r, j] += 1.0
        xtx += x.T @ x
        xty += x.T @ yn[idx]
    w = np.linalg.solve(xtx + lam * len(train) * np.eye(n_f), xty)
    pred = np.empty(len(rows))
    for i, ids in enumerate(sets):
        pred[i] = (w[-1] + sum(w[j] for j in ids)) * scale
    if log:
        pred = np.exp(pred)
    return pred, n_f


def report(rows, pred, test, label, n_f):
    y = np.array([r[0] for r in rows])
    yt, pt = y[test], pred[test]
    rel = np.abs(pt - yt) / yt
    ss = ((yt - pt) ** 2).sum() / ((yt - yt.mean()) ** 2).sum()
    # ошибка у лучших: верхний 1 % по настоящему урону среди проверочных
    top = yt >= np.quantile(yt, 0.99)
    # место настоящего лучшего в порядке модели и настоящее место лучшего по модели — по всем
    order_true = np.argsort(-y)
    order_pred = np.argsort(-pred)
    rank_pred = np.empty(len(y), dtype=int)
    rank_pred[order_pred] = np.arange(len(y))
    rank_true = np.empty(len(y), dtype=int)
    rank_true[order_true] = np.arange(len(y))
    best_true_in_pred = rank_pred[order_true[0]] + 1
    best_pred_true = rank_true[order_pred[0]] + 1
    gap = (y[order_true[0]] - y[order_pred[0]]) / y[order_true[0]]
    # сколько лучших по модели надо досчитать боем, чтобы найти настоящий лучший
    print(
        f"{label:44} | {n_f:6} | {1 - ss:8.5f} | {np.mean(rel) * 100:6.2f} % | {np.quantile(rel, 0.99) * 100:6.2f} % | "
        f"{np.max(rel) * 100:6.2f} % | {np.mean(rel[top]) * 100:6.2f} % | {best_true_in_pred:6} | {best_pred_true:6} ({gap * 100:.2f} %)"
    )


def scenario(title, rows, levels, log):
    rows = [r for r in rows if np.isfinite(r[0]) and r[0] > 0]
    rng = np.random.default_rng(1)
    perm = rng.permutation(len(rows))
    cut = int(0.8 * len(rows))
    train, test = perm[:cut], perm[cut:]
    y = np.array([r[0] for r in rows])
    print(f"\n## {title}: сборок {len(rows)}, урон от {y.min():.0f} до {y.max():.0f}; {'log урона' if log else 'урон'}")
    print(
        "модель                                       | призн. |    R²    | ср. ошибка | 99 % ошибок | макс.    | у верхнего 1 % | место лучшего по модели | настоящее место лучшего по модели"
    )
    for level in levels:
        pred, n_f = fit(rows, level, train, test, log=log)
        report(rows, pred, test, LEVELS.get(level) or REAL[level - 100], n_f)


def main():
    rows = load(sys.argv[1])
    best = max(r[0] for r in rows)
    what = sys.argv[2] if len(sys.argv) > 2 else "all"
    if what in ("all", "log"):
        scenario("все сборки", rows, [1, 2, 3, 4], log=True)
    if what in ("all", "noopen"):
        no = [r for r in rows if not r[1]]
        scenario("без открытия", no, [1, 2, 3, 4, 5], log=False)
        scenario("без открытия", no, [1, 2, 3, 4, 5], log=True)
    if what in ("all", "real"):
        scenario("все сборки, по выполненному", rows, [101, 102, 103, 104], log=False)
        for frac in (0.2, 0.05):
            near = [r for r in rows if r[0] >= (1 - frac) * best]
            scenario(f"не хуже лучшей на {frac * 100:.0f} %, по выполненному", near, [101, 102, 103, 104], log=False)
    if what in ("all", "near"):
        for frac in (0.2, 0.05):
            near = [r for r in rows if r[0] >= (1 - frac) * best]
            scenario(f"не хуже лучшей на {frac * 100:.0f} %", near, [1, 2, 3, 4, 5, 6], log=False)


if __name__ == "__main__":
    main()
