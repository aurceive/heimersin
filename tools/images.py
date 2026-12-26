"""Портреты героев и иконки оружия из игры — в `crates/app/ui/img`. Нужен Pillow.

    python tools/images.py

Берёт всё, что есть в каталоге; уже скачанное пропускает, поэтому после новых героев достаточно запустить ещё раз.
Имена картинок — из списков gi.yatta.moe, сами картинки — с enka.network. Изображения принадлежат HoYoverse.
"""
import concurrent.futures as cf, io, json, pathlib, re, sys, urllib.request

from PIL import Image

root = pathlib.Path(__file__).resolve().parent.parent
out = root / "crates/app/ui/img"
catalog = json.loads((root / "crates/base/data/catalog.json").read_text(encoding="utf-8"))


def get(url):
    return urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0"}), timeout=30).read()


def icons(kind):
    items = json.loads(get(f"https://gi.yatta.moe/api/v2/en/{kind}"))["data"]["items"]
    return {k.split("-")[0]: v["icon"] for k, v in items.items()}


def fetch(job):
    (group, key), (icon, size) = job
    path = out / group / f"{key}.webp"
    if path.exists():
        return None
    why = f"{group}/{key}: нет в списке"
    for site in ["https://enka.network/ui", "https://gi.yatta.moe/assets/UI"] if icon else []:
        try:
            m = Image.open(io.BytesIO(get(f"{site}/{icon}.png"))).convert("RGBA")
        except Exception as e:
            why = f"{group}/{key}: {e}"
            continue
        m.thumbnail((size, size), Image.LANCZOS)
        path.parent.mkdir(parents=True, exist_ok=True)
        m.save(path, "WEBP", quality=84, method=6)
        return None
    return why


heroes, weapons, jobs = icons("avatar"), icons("weapon"), {}
for x in catalog["characters"]:
    # у близнецов лицо одно на все стихии
    jobs["heroes", re.sub(r"^(aether|lumine).+", r"\1", x["key"])] = heroes.get(x["enka"].split("-")[0]), 256
for x in catalog["weapons"]:
    jobs["weapons", x["key"]] = weapons.get(x["enka"]), 128
with cf.ThreadPoolExecutor(5) as ex:
    bad = [x for x in ex.map(fetch, jobs.items()) if x]
print(f"картинок {len(jobs) - len(bad)} из {len(jobs)}", *bad, sep="\n")
sys.exit(bool(bad))
