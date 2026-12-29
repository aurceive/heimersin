"""Pictures from the game for the interface: portraits, name cards, talents, weapons, artifacts and icons, into `crates/app/ui/img`.
Needs Pillow.

    python tools/images.py

It takes everything the catalog has and skips what is already there, so after new characters just run it again.
Names of the pictures come from gi.yatta.moe, the pictures from enka.network. The images belong to HoYoverse.
"""
import concurrent.futures as cf, functools, io, json, pathlib, re, sys, urllib.request

from PIL import Image

root = pathlib.Path(__file__).resolve().parent.parent
out = root / "crates/app/ui/img"
catalog = json.loads((root / "crates/base/data/catalog.json").read_text(encoding="utf-8"))


def get(url):
    return urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0"}), timeout=30).read()


def icons(kind):
    items = json.loads(get(f"https://gi.yatta.moe/api/v2/en/{kind}"))["data"]["items"]
    return {k.split("-")[0]: v["icon"] for k, v in items.items()}


@functools.lru_cache(None)
def person(id):
    return json.loads(get(f"https://gi.yatta.moe/api/v2/en/avatar/{id}"))["data"]


def talent(id, n):
    """The normal attack, the skill and the burst: the first two of the kind that has levels, and the first burst."""
    t = person(id)["talent"].values()
    return [*[x for x in t if x["type"] == 0][:2], *[x for x in t if x["type"] == 1][:1]][n]["icon"]


def card(id):
    """The character's name card, which stands behind them."""
    icon = person(id)["other"]["nameCard"]["icon"]
    return icon.replace("NameCardIcon", "NameCardPic") + "_P"


def fetch(job):
    (group, key), (icon, size) = job
    path = out / group / f"{key}.webp"
    if path.exists():
        return None
    why = f"{group}/{key}: not in the list"
    try:
        icon = icon() if callable(icon) else icon
    except Exception as e:
        return f"{group}/{key}: {e}"
    for site in ["https://enka.network/ui", "https://gi.yatta.moe/assets/UI", "https://gi.yatta.moe/assets/UI/reliquary"] if icon else []:
        try:
            m = Image.open(io.BytesIO(get(f"{site}/{icon}.png"))).convert("RGBA")
        except Exception as e:
            why = f"{group}/{key}: {e}"
            continue
        m.thumbnail((size, size), Image.LANCZOS)
        path.parent.mkdir(parents=True, exist_ok=True)
        m.save(path, "WEBP", quality=72 if group == "cards" else 84, method=6)
        return None
    return why


characters, weapons, jobs = icons("avatar"), icons("weapon"), {}
for x in catalog["characters"]:
    # the twins have one face for all elements and no name card
    key, id = re.sub(r"^(aether|lumine).+", r"\1", x["key"]), x["enka"].split("-")[0]
    jobs["characters", key] = characters.get(id), 256
    if key == x["key"]:
        jobs["cards", key] = lambda id=id: card(id), 480
    if key != "aether":
        twin = f"{id}-{x['element']}" if key != x["key"] else id
        # all normal attacks of a weapon type look the same, and that picture is among the icons
        for n, t in [(1, "skill"), (2, "burst")]:
            jobs["talents", re.sub("^lumine", "traveler", x["key"]) + "_" + t] = lambda id=twin, n=n: talent(id, n), 64
for x in catalog["weapons"]:
    jobs["weapons", x["key"]] = weapons.get(x["enka"]), 128
for x in catalog["sets"]:
    for slot, n in {"flower": 4, "plume": 2, "sands": 5, "goblet": 1, "circlet": 3}.items():
        jobs["sets", f"{x['key']}_{slot}"] = f"UI_RelicIcon_{x['enka']}_{n}", 128
# the page takes only the outline of these and paints it itself
for key, name in {"pyro": "Fire", "hydro": "Water", "electro": "Electric", "cryo": "Ice", "anemo": "Wind", "geo": "Rock", "dendro": "Grass"}.items():
    jobs["icons", key] = f"UI_Buff_Element_{name}", 96
for key, name in {"sword": "01", "bow": "02", "polearm": "03", "claymore": "04", "catalyst": "Catalyst_MD"}.items():
    jobs["icons", key] = f"Skill_A_{name}", 96
with cf.ThreadPoolExecutor(8) as ex:
    bad = [x for x in ex.map(fetch, jobs.items()) if x]
print(f"pictures: {len(jobs) - len(bad)} of {len(jobs)}", *bad, sep="\n")
sys.exit(bool(bad))
