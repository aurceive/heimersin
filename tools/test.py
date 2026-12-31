"""Все тесты: сборка один раз, потом все файлы тестов одновременно, долгие — первыми.

    python tools/test.py [пакет …]

Всего не больше 10 потоков. Что сколько шло — target/test-logs/times.json, вывод упавших — там же и на экране.
"""
import concurrent.futures as cf, json, os, pathlib, re, shutil, subprocess, sys, time

root = pathlib.Path(__file__).resolve().parent.parent
packs = sys.argv[1:] or ["ananke", "ananke-journal", "pronoia", "base", "heimersin", "web"]
logs = root / "target/test-logs"
logs.mkdir(parents=True, exist_ok=True)
JOBS, EACH = 5, 2

t0 = time.time()
cmd = ["cargo", "test", "--profile", "quick", "-j", "10", "--no-run", "--message-format", "json-render-diagnostics"]
b = subprocess.run(cmd + [x for p in packs for x in ("-p", p)], cwd=root, stdout=subprocess.PIPE, encoding="utf-8")
if b.returncode:
    sys.exit(b.returncode)
bins = []
for l in b.stdout.splitlines():
    m = json.loads(l) if l.startswith("{") else {}
    if m.get("reason") == "compiler-artifact" and m.get("executable") and m["profile"]["test"]:
        d = pathlib.Path(m["manifest_path"]).parent
        bins.append((d.name + "/" + m["target"]["name"] + ("" if m["target"]["kind"] == ["test"] else f" ({m['target']['kind'][0]})"), m["executable"], d))
t1 = time.time()
times = logs / "times.json"
old = json.loads(times.read_text(encoding="utf-8")) if times.exists() else {}
bins.sort(key=lambda x: -old.get(x[0], 1e9))
env = {**os.environ, "RAYON_NUM_THREADS": str(EACH)}


def run(x):
    t = time.time()
    r = subprocess.run([x[1], f"--test-threads={EACH}"], cwd=x[2], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, encoding="utf-8", errors="replace")
    return x[0], r.returncode, r.stdout, round(time.time() - t, 1)


with cf.ThreadPoolExecutor(JOBS) as ex:
    done = list(ex.map(run, bins))
ok = no = skip = 0
# the parts of the page that can be checked without a browser; the only tests that need Node
if "heimersin" in packs and (node := shutil.which("node")):
    for name in ("stellar", "order", "timeline", "answers", "line", "history", "asks", "typein"):
        t = time.time()
        r = subprocess.run([node, f"tools/{name}_test.mjs"], cwd=root, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, encoding="utf-8", errors="replace")
        done.append((f"page/{name}", r.returncode, r.stdout + f"\ntest result: {'FAILED' if r.returncode else 'ok'}. {int(not r.returncode)} passed; {int(bool(r.returncode))} failed; 0 ignored", round(time.time() - t, 1)))
for name, code, out, sec in done:
    old[name] = sec
    m = re.search(r"test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored", out)
    a = [int(v) for v in m.groups()] if m else [0, 1, 0]
    ok, no, skip = ok + a[0], no + a[1], skip + a[2]
    if code:
        (logs / (re.sub(r"\W+", "-", name) + ".log")).write_text(out, encoding="utf-8")
        print(f"== {name}\n" + "\n".join(l[:400] for l in out.splitlines() if not l.endswith("... ok"))[:4000])
times.write_text(json.dumps(old, ensure_ascii=False, indent=1), encoding="utf-8")
print(f"прошло {ok}, упало {no}, пропущено {skip}; сборка {t1 - t0:.0f} с, тесты {time.time() - t1:.0f} с; дольше всех: " + ", ".join(f"{n} {s}" for n, _, _, s in sorted(done, key=lambda x: -x[3])[:4]))
sys.exit(1 if no else 0)
