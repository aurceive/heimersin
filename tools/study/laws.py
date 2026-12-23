"""Проверка законов теории ротаций (docs/theory/rotation-theory.md) на базе KQM.

python laws.py <папка с all.json и actions.jsonl из giplest>

Бои режутся на ротации по определению docs/theory/rotation.md; первая ротация (разгон) и последняя
(конец боя) в счёт не идут.
"""
import collections, statistics as st, sys
from definition import load, exits, rotations

E, R = load(sys.argv[1])
R = [r for r in R if len(r["chars"]) == 4]


def pct(v, qs=(0.1, 0.25, 0.5, 0.75, 0.9)):
    v = sorted(v)
    return " / ".join(f"{v[int(len(v) * q)]:.2f}" for q in qs)


# откаты и длина ротации
length, ratio_b, ratio_s = [], [], []
share, n = [], 0
once = collections.Counter()
order_same = []
for r in R:
    ex = exits(r)
    cut = rotations(r)
    if len(cut) < 4:
        continue
    n += 1
    starts = [ex[i][1][0]["f"] for i, _ in cut] + [r["frames"]]
    body = [(b - a) / 60 for a, b in zip(starts[1:-2], starts[2:-1])]
    T = st.median(body)
    length.append(T)
    bursts = {a["c"] for a in r["acts"] if a["a"] == "burst"}
    skills = {a["c"] for a in r["acts"] if a["a"] == "skill"}
    cb = max((r["chars"][c]["burst_cd"] / 60 for c in bursts), default=0)
    cs = max((r["chars"][c]["skill_cd"] / 60 for c in skills), default=0)
    if cb:
        ratio_b.append(T / cb)
    if max(cb, cs):
        ratio_s.append(T / max(cb, cs))
    # носитель — больше всего времени на поле; место его главного выхода в ротации
    field = [c["field"] for c in r["chars"]]
    carry = max(range(4), key=lambda i: field[i])
    share.append(field[carry] / sum(field))
    seqs = []
    for i, j in cut[1:-1]:
        seg = ex[i:j + 1]
        dur = [(ex[k + 1][1][0]["f"] if k + 1 < len(ex) else r["frames"]) - ex[k][1][0]["f"] for k in range(i, j + 1)]
        main = max((d, -k) for k, ((c, _), d) in enumerate(zip(seg, dur)) if c == carry)[1] * -1 if any(c == carry for c, _ in seg) else None
        # порядок — круговой: отсчёт от главного выхода носителя
        if main is not None:
            s = [c for c, _ in seg]
            seqs.append(tuple(s[main + 1:] + s[:main]))
        cnt = collections.Counter((c, a["a"]) for c, acts in seg for a in acts if a["a"] == "burst")
        for c in bursts:
            once[min(2, cnt[(c, "burst")])] += 1
    if seqs:
        order_same.append(collections.Counter(seqs).most_common(1)[0][1] / len(seqs))
print("боёв с 4 ротациями и больше:", n)
print("доли 10 / 25 / 50 / 75 / 90 %")
print("длина ротации, с:            ", pct(length))
print("длина / самый долгий откат взрыва:", pct(ratio_b))
print("длина / самый долгий откат вообще: ", pct(ratio_s))
print("доля поля у носителя:        ", pct(share))
print("доля ротаций с самым частым порядком:", pct(order_same))
t = sum(once.values())
print("взрыв героя за ротацию: ни разу %.1f %%, один %.1f %%, больше %.1f %%" % tuple(100 * once[k] / t for k in (0, 1, 2)))
