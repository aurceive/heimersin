"""Сверка следов боя: ananke против gcsimref. Печатает первое расхождение и окрестность.

python tools/gcsim/trace_diff.py gcsim.jsonl ananke.jsonl [контекст]
"""
import json
import sys

a = [json.loads(l) for l in open(sys.argv[1], encoding="utf-8") if l.strip()]
b = [json.loads(l) for l in open(sys.argv[2], encoding="utf-8") if l.strip()]
ctx = int(sys.argv[3]) if len(sys.argv) > 3 else 5
for i, (x, y) in enumerate(zip(a, b)):
    if x != y:
        print(f"first difference at line {i + 1} of {len(a)} (ananke has {len(b)})")
        for j in range(max(0, i - ctx), i):
            print("  =", json.dumps(a[j], ensure_ascii=False))
        print("gcsim :", json.dumps(x, ensure_ascii=False))
        print("ananke:", json.dumps(y, ensure_ascii=False))
        for j in range(i + 1, min(len(a), i + ctx)):
            print("  g", json.dumps(a[j], ensure_ascii=False))
        for j in range(i + 1, min(len(b), i + ctx)):
            print("  a", json.dumps(b[j], ensure_ascii=False))
        sys.exit(1)
if len(a) != len(b):
    print(f"same first {min(len(a), len(b))} lines; gcsim has {len(a)}, ananke {len(b)}")
    longer = a if len(a) > len(b) else b
    for j in range(min(len(a), len(b)), min(len(longer), min(len(a), len(b)) + ctx)):
        print("  +", json.dumps(longer[j], ensure_ascii=False))
    sys.exit(1)
print(f"identical: {len(a)} lines")
