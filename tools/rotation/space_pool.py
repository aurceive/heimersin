"""Пространство ротаций user на полном наборе кусочков Анастасии — файл для `space -beam`.

    python tools/rotation/space_pool.py space.txt [-old]

Вариант слоя — одна ротация: три выхода поддержек (3 способа) и кусочек Анастасии. Кусочки: пул
теории, пул прежнего поиска и полная честь с продолжениями; `-old` — без пула прежнего поиска.
"""
import os
import sys

root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")


def read(p):
    lines = [l.split("#")[0].strip() for l in open(os.path.join(root, p), encoding="utf8")]
    return [l.split(":", 1)[1].strip().rstrip(";") for l in lines if ":" in l and (l.startswith("anastasya") or "tsaritsa" in l)]


ps = read("rotation/user-carry-pool.txt")
if "-old" not in sys.argv:
    ps += read("human/user-pieces-6rot.txt")
for u in ((4, 3, 2), (2, 4, 3), (2, 3, 4), (3, 2, 4)):
    for mid in ("", ", dash"):
        for a in "13":
            for t in ("", "1", "3", "5", "5, dash, attack:3", "5, dash, attack:5"):
                tail = f", dash, attack:{t}" if t else ""
                ps.append(
                    f"tsaritsa skill[hold=1], attack:3, burst, attack:5, dash, attack:5{mid}, attack:3, skill[unseal={u[0]}], "
                    f"attack:3, skill[unseal={u[1]}], attack:3, skill[unseal={u[2]}], attack:{a}{tail}"
                )
ps = sorted(set(ps))
yae, tap, odette = "yae skill:3", "yaemiko skill, attack:1, skill, skill", "odette skill:2"
with open(sys.argv[1], "w", encoding="utf8", newline="\n") as f:
    for n, danica in ((1, "danica skill, burst"), (5, "danica burst")):
        f.write(f"layer {n}\n")
        for s, sup in (("y", (yae, odette, danica)), ("w", (tap, odette, danica)), ("o", (odette, danica, yae))):
            for i, p in enumerate(ps):
                f.write(f"{s}{i}: {'; '.join(sup)}; {p};\n")
