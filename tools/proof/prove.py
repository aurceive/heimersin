"""Доказательство лучшей ротации пары Прюн + Сахароза целиком (docs/proof.md).

    python tools/proof/prove.py            проверка по готовым ценам, около минуты
    python tools/proof/prove.py -tune 90   подобрать цены заново, секунд на отрезок

Длины боя делятся на отрезки; у каждого свои цены откатов и выносливости (`<начало>.txt`). Цены — подсказка,
а не допущение: при любых ценах граница верна, плохие лишь не дают закончить перебор.
"""
import os
import re
import subprocess
import sys
import time

sys.stdout.reconfigure(encoding="utf-8")
here = os.path.dirname(os.path.abspath(__file__))
exe = os.path.join(here, "..", "..", "target", "release", "prove" + (".exe" if os.name == "nt" else ""))
tune = sys.argv[sys.argv.index("-tune") + 1] if "-tune" in sys.argv else "0"
# короче 2448 кадров шести кругов не бывает; последний отрезок отвечает и за всё, что длиннее
PARTS = [(2447, 2700), (2700, 2900), (2900, 3060), (3060, 3200), (3200, 3400), (3400, 3700), (3700, 4200), (4200, 5000), (5000, 6500)]
best = os.path.join(here, "best.txt")
t0 = time.time()
ok = True
for a, b in PARTS:
    last = b == PARTS[-1][1]
    more = ["-flat", "3500"] if last else []
    cmd = [exe, best, "-rot", "6", "-known", best, "-s", tune, "-from", str(a), "-horizon", str(b), "-limit", "900", "-prices", os.path.join(here, f"{a}.txt"), *more]
    r = subprocess.run(cmd, capture_output=True, text=True, encoding="utf8")
    if r.returncode:
        sys.exit(r.stdout + r.stderr)
    top = re.search(r"λ ([\d.]+): граница (\S+),", r.stdout)
    n = re.search(r"перебор( НЕ ПОЛНЫЙ)?: состояний (\d+)", r.stdout)
    done = "ДОКАЗАНО для любой длины" in r.stdout if last else "ДОКАЗАНО для боёв этой длины" in r.stdout
    ok &= done and "нашлось лучше" not in r.stdout
    print(f"[{time.time() - t0:4.0f} с] {a}–{'∞' if last else b}: λ {top[1]}, граница {top[2]}, состояний {n[2]}: {'закрыт' if done else 'НЕ ЗАКРЫТ'}", flush=True)
print("ДОКАЗАНО" if ok else "не доказано")
sys.exit(0 if ok else 1)
