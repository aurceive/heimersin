"""Пространство из кругов, найденных программой `rounds`, — файл для `space -beam`.

    python tools/rotation/pool_space.py space.txt ротация.txt… круги.pool…

Круги первого места идут в первый слой, остальные — в любой из пяти других.
"""
import sys

first, rest = {}, {}
for p in sys.argv[2:]:
    lines = [l.strip().rstrip(";") for l in open(p, encoding="utf8") if l.strip()]
    if p.endswith(".pool"):
        for l in lines:
            place, x = l.split(": ", 1)
            (first if place.startswith("p1n") else rest).setdefault(x)
    else:
        i = next(i for i, l in enumerate(lines) if l.startswith("active"))
        for k, x in enumerate(lines[i + 1 :]):
            (rest if k else first).setdefault(x)
with open(sys.argv[1], "w", encoding="utf8", newline="\n") as f:
    for n, v in ((1, first), (5, rest)):
        f.write(f"layer {n}\n" + "".join(f"c{i}: {x};\n" for i, x in enumerate(v)))
print(len(first), len(rest))
