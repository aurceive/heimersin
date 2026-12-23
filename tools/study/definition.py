"""Проверка определения «одна ротация» (docs/theory/rotation.md) на базе KQM.

python definition.py <папка с all.json и actions.jsonl из giplest>

`all.json` — выгрузка базы, `actions.jsonl` — выполненные действия её боёв. Число ротаций по
определению сравнивается с числом, которое автор написал сам: берутся конфиги, где весь бой —
один цикл `for let i=a; i<b` на 3–12 кругов и тело от `i` не зависит.
"""
import collections, json, re, sys

CAST = ("skill", "burst")


def load(folder):
    E = {e["_id"]: e for e in json.load(open(folder + "/all.json", encoding="utf-8"))}
    R = [json.loads(l) for l in open(folder + "/actions.jsonl", encoding="utf-8")]
    return E, R


def exits(rec):
    """Выходы: (герой, его действия подряд)."""
    out = []
    for a in rec["acts"]:
        if a["a"] == "swap":
            continue
        if out and out[-1][0] == a["c"]:
            out[-1][1].append(a)
        else:
            out.append((a["c"], [a]))
    return out


def cover(ex, need):
    """Жадные границы (первый выход, последний выход) рядов, покрывающих `need`."""
    out, left, start = [], set(need), 0
    for i, (c, acts) in enumerate(ex):
        for a in acts:
            left.discard((c, a["a"]))
            left.discard((c, None))
            if a["a"] in CAST:
                left.discard((c, "cast"))
        if not left:
            out.append((start, i))
            left, start = set(need), i + 1
    return out


def rotations(rec):
    """Ротации боя по определению: каждый герой сделал каст."""
    return cover(exits(rec), [(c, "cast") for c in range(len(rec["chars"]))])


def author_loop(cfg):
    """(число кругов, есть ли что-то вне цикла) или None, если число кругов не видно."""
    keep = []
    for l in cfg.split("\n"):
        l = l.split("#")[0].split("//")[0]
        s = l.strip()
        if re.match(r"^\w+ (char|add) ", s) or re.match(r"^(options|target|energy|hurt|active)\b", s):
            continue
        keep.append(l)
    s = "\n".join(keep)
    top, d = [], 0
    for m in re.finditer(r"[{}]|\bfor\b|\bwhile\b|\bfn\b", s):
        if m.group() == "{":
            d += 1
        elif m.group() == "}":
            d -= 1
        elif d == 0:
            top.append(m)
    if len(top) != 1 or top[0].group() != "for":
        return None
    i = top[0].start()
    m = re.match(r"for\s+let\s+(\w+)\s*=\s*(\d+)\s*;\s*\1\s*(<=?)\s*(\d+)\s*;\s*\1\s*=\s*\1\s*\+\s*1\s*\{", s[i:])
    if not m:
        return None
    n = int(m[4]) - int(m[2]) + (m[3] == "<=")
    j, d = i + m.end(), 1
    while j < len(s) and d:
        d += (s[j] == "{") - (s[j] == "}")
        j += 1
    if m[1] in re.findall(r"\w+", s[i + m.end():j]):
        return None
    clean = lambda x: re.sub(r"[\s;]|set_\w+\([^)]*\)", "", x)
    return n, bool(clean(s[:i]) or clean(s[j:]))


if __name__ == "__main__":
    E, R = load(sys.argv[1])
    T = []
    for r in R:
        x = author_loop(E[r["id"]]["config"])
        if x and 3 <= x[0] <= 12 and len(r["chars"]) == 4:
            T.append((r, *x))
    pure = [(r, n) for r, n, extra in T if not extra]
    print("боёв с известным числом кругов:", len(T), "из них весь бой — цикл:", len(pure))
    H = range(4)

    def used(r, k, kinds=CAST):
        c = collections.Counter((c, a["a"]) for c, acts in exits(r) for a in acts if a["a"] in kinds)
        return [x for x in c if c[x] >= k]

    rules = {
        "каждый вышел на поле": lambda r: [(c, None) for c in H],
        "каждый сделал каст (принято)": lambda r: [(c, "cast") for c in H],
        "каждый навык и взрыв, что были хоть раз": lambda r: used(r, 1),
        "то же, что были не меньше 3 раз": lambda r: used(r, 3),
        "каст каждого и взрывы, что были ≥ 2 раз": lambda r: [(c, "cast") for c in H] + used(r, 2, ("burst",)),
    }
    for name, rule in rules.items():
        c = collections.Counter(len(cover(exits(r), rule(r))) - n for r, n in pure)
        t = len(pure)
        near = sum(c[i] for i in (-1, 0, 1)) / t
        less, more = (sum(v for k, v in c.items() if k * s > 0) / t for s in (-1, 1))
        print(f"  {name:42s} точно {c[0] / t:6.1%}  ±1 {near:6.1%}  меньше {less:5.1%}  больше {more:5.1%}")
    ratio = collections.Counter(round(len(rotations(r)) / n, 1) for r, n in pure if len(rotations(r)) != n)
    print("где не совпало, отношение к числу автора:", ratio.most_common(5))
    # счёт почти не зависит от того, с какого выхода начать
    d = collections.Counter()
    for r, n in pure:
        ex = exits(r)
        need = [(c, "cast") for c in H]
        k = len(cover(ex, need))
        for s in (1, 2, 3):
            d[len(cover(ex[s:], need)) - k] += 1
    print("начать счёт на 1–3 выхода позже, изменение:", sorted(d.items()))
