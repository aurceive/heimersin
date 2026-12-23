"""Доказательство лучшей ротации пары Прюн + Сахароза целиком (docs/proof/proof.md).

    python tools/proof/prove.py            обе ступени по готовым ценам
    python tools/proof/prove.py c0         только С0 без ведьминого круга
    python tools/proof/prove.py hex        только С0 с ведьминым кругом (баффы Сахарозы)
    python tools/proof/prove.py -tune 90   подобрать цены заново, секунд на отрезок

Длины боя делятся на отрезки; у каждого свои цены откатов и выносливости (`<ступень>/<начало>.txt`). Цены —
подсказка, а не допущение: при любых ценах граница верна, плохие лишь не дают закончить перебор. Ключи отрезка —
щедрые правила (docs/proof/proof.md): с ними лучший бой не хуже настоящего, а перебирать меньше.
"""
import os
import re
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor

sys.stdout.reconfigure(encoding="utf-8")
here = os.path.dirname(os.path.abspath(__file__))
exe = os.path.join(here, "..", "..", "target", "release", "prove" + (".exe" if os.name == "nt" else ""))
args = sys.argv[1:]
tune = args.pop(args.index("-tune") + 1) if "-tune" in args else "0"
# короче 2448 кадров шести кругов не бывает; последний отрезок отвечает и за всё, что длиннее
PARTS = {
    "c0": [
        (2447, 2700, ""),
        (2700, 2900, "-easy"),
        (2900, 3000, "-easy"),
        (3000, 3060, "-easy"),
        (3060, 3200, ""),
        (3200, 3400, ""),
        (3400, 3700, ""),
        (3700, 4200, ""),
        (4200, 5000, ""),
        (5000, 7000, "-flat 3500"),
    ],
    "hex": [
        (2447, 2700, "-near -easy"),
        (2700, 2900, "-near -easy"),
        (2900, 3000, "-near -easy"),
        (3000, 3060, "-near -easy"),
        (3060, 3200, "-loose"),
        (3200, 3400, "-loose"),
        (3400, 3700, "-loose"),
        (3700, 3950, "-loose -easy"),
        (3950, 4200, "-loose -easy"),
        (4200, 5000, "-loose"),
        (5000, 8500, "-loose -easy -flat 3500"),
    ],
}
t0 = time.time()


def close(job):
    name, (a, b, keys) = job
    best = os.path.join(here, name, "best.txt")
    last = "-flat" in keys
    cmd = [exe, best, "-rot", "6", "-known", best, "-s", tune, "-from", str(a), "-horizon", str(b), "-limit", "900", "-once"]
    cmd += ["-prices", os.path.join(here, name, f"{a}.txt"), *keys.split()]
    # по два отрезка сразу: вместе не больше 6 ГБ и 10 потоков
    env = {**os.environ, "ANANKE_MEM_GB": "2.9", "RAYON_NUM_THREADS": "5"}
    r = subprocess.run(cmd, capture_output=True, text=True, encoding="utf8", env=env)
    if r.returncode:
        return False, f"{name} {a}: {r.stdout[-500:]}{r.stderr[-500:]}"
    top = re.search(r"λ ([\d.]+): граница (\S+),", r.stdout)
    n = re.search(r"перебор( НЕ ПОЛНЫЙ)?: состояний (\d+)", r.stdout)
    done = ("ДОКАЗАНО для любой длины" if last else "ДОКАЗАНО для боёв этой длины") in r.stdout and "нашлось лучше" not in r.stdout
    text = f"{name} {a + 1}–{'∞' if last else b + 1}: λ {top[1]}, граница {top[2]}, состояний {n[2]}: {'закрыт' if done else 'НЕ ЗАКРЫТ'}"
    return done, text


ok = True
jobs = [(name, x) for name in PARTS if not args or name in args for x in PARTS[name]]
with ThreadPoolExecutor(2) as pool:
    for done, text in pool.map(close, jobs):
        ok &= done
        print(f"[{time.time() - t0:4.0f} с] {text}", flush=True)
print("ДОКАЗАНО" if ok and jobs else "не доказано")
sys.exit(0 if ok and jobs else 1)
