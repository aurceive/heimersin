"""The spreadsheet of varka.py: `python tools/ranking/varka_report.py DIR [extra.json]` writes DIR/varka.xlsx (needs openpyxl).

The sheets follow the roster lab of gcsim-rostering, with Russian names. `extra.json` is a list of more sheets: {"name", "rows"}.
"""
import collections
import datetime
import json
import os
import struct
import sys

import openpyxl
from openpyxl.styles import Alignment, Font, PatternFill
from openpyxl.utils import get_column_letter

import varka

PARTY = ["Варка C{}", "Прюн C6", "Николь C0", "Дурин C0"]


def names(kind):
    catalog = json.load(open(os.path.join(varka.ROOT, "crates/base/data/catalog.json"), encoding="utf8"))
    return {x["key"]: x for x in catalog[kind]}


def recharge():
    """The energy recharge of every weapon at level 90, percent."""
    data = json.load(open(os.path.join(varka.ROOT, "crates/ananke/data/gcsim-data.json"), encoding="utf8"))
    number = lambda h: struct.unpack(">d", bytes.fromhex(h))[0]
    return {k: sum(number(p["initial"]) * number(data["grow_curves"][p["curve"]][89]) for p in w["base_props"] if p["stat"] == "er") * 100
            for k, w in data["weapons"].items()}


def label(mains):
    return " ".join(m.upper() for m in ["atk%", *mains.split()])


def share(x, base):
    return f"{x / base * 100:.1f}%"


class Book:
    def __init__(self):
        self.book = openpyxl.Workbook()
        self.book.remove(self.book.active)

    def sheet(self, name, rows, head, widths=()):
        """`head`: the number of the header row, from one; the rows above it are titles."""
        s = self.book.create_sheet(name)
        for r in rows:
            s.append([v if not isinstance(v, str) or not v.startswith("=") else "'" + v for v in r])
        for r in range(1, head + 1):
            for c in s[r]:
                c.font = Font(bold=True)
                if r == head and c.value:
                    c.fill = PatternFill("solid", fgColor="DDE6F0")
        for i in range(1, s.max_column + 1):
            longest = max((len(str(s.cell(r, i).value or "")) for r in range(head, s.max_row + 1)), default=0)
            s.column_dimensions[get_column_letter(i)].width = widths[i - 1] if i <= len(widths) else max(11, min(34, longest + 3))
        for row in s.iter_rows(min_row=head + 1):
            for c in row:
                c.alignment = Alignment(wrap_text=False, vertical="top")
                if isinstance(c.value, (int, float)) and abs(c.value) >= 1000:
                    c.number_format = "# ##0"
        s.freeze_panes = s.cell(head + 1, 3)


def weapon_rows(folder, cons, config):
    """The best rotation and main stats of every weapon, without the delay and with it."""
    ru, er = names("weapons"), recharge()
    tries, best = collections.defaultdict(dict), collections.defaultdict(dict)
    for d in varka.read(os.path.join(folder, "weapons.out")):
        c, w, r, rotation, mains = d["id"]
        if c == cons:
            tries[w, r, rotation][mains] = d["plain"]["dps"]
    for d in varka.read(os.path.join(folder, "best.out")):
        c, w, r, rotation, mains = d["id"]
        if c == cons:
            best[w, r][rotation] = (d, mains)
    top = {k: max(b.items(), key=lambda x: x[1][0]["plain"]["dps"]) for k, b in best.items()}
    slow = {k: max(b.items(), key=lambda x: x[1][0]["delay"]["dps"]) for k, b in best.items()}
    # as in the roster lab: 100 % is the best weapon that anyone can have
    free = [k for k in top if ru[k[0]]["rarity"] < 5 and k[0] not in varka.LIMITED]
    field = lambda table, measure, what: max(table[k][1][0][measure][what] for k in free)
    base = field(top, "plain", "dps"), field(top, "plain", "own"), field(slow, "delay", "dps")
    rows = [["Ростер оружия Варки", None, *(p.format(cons) for p in PARTY), None, datetime.date.today().strftime("%Y %m %d")],
            ["kqms, таланты 10-10-10, противник 100 уровня"] + [None] * 11 + ["С задержкой 0–10 кадров"],
            ["Weapon", "Refine", "Team DPS", "Team %", "Char DPS", "Char %", "ER%", "Main Stats", "MS 2", "MS 3", "MS 4", "Ротация",
             "Team DPS ", "Team % ", "Ротация "] + (["Config"] if config else [])]
    for k, (rotation, (d, mains)) in sorted(top.items(), key=lambda x: -x[1][1][0]["plain"]["dps"]):
        w, r = k
        t = sorted(tries[w, r, rotation].items(), key=lambda x: -x[1])
        dps, own = d["plain"]["dps"], d["plain"]["own"]
        late, (ld, _) = slow[k]
        rows.append([ru[w]["name"], r, round(dps), share(dps, base[0]), round(own), share(own, base[1]),
                     f"{100 + 5.51 * (2 + d['free'][7]) + er[w]:.1f}%", label(mains),
                     *(f"{v / t[0][1] * 100:.2f}% {label(m)}" for m, v in t[1:]), rotation,
                     round(ld["delay"]["dps"]), share(ld["delay"]["dps"], base[2]), late] + ([d["config"]] if config else []))
    return rows, best


def rotation_rows(best, cons):
    ru = names("weapons")
    rows = [[f"Варка C{cons}: Team DPS по ротациям", None, "Без задержки", None, None, None, None, "С задержкой 0–10 кадров"],
            ["Weapon", "Refine", *(f"{r}" for r in varka.COMBOS), *(f"{r} " for r in varka.COMBOS)]]
    for (w, r), b in sorted(best.items(), key=lambda x: -max(d["plain"]["dps"] for d, _ in x[1].values())):
        rows.append([ru[w]["name"], r, *(round(b[x][0][m]["dps"]) for m in ("plain", "delay") for x in varka.COMBOS)])
    rows += [[], ["Ротации на месте Варки: E — особый навык, CW — заряженная и шаг, d — пауза в кадрах"]]
    for x, c in varka.COMBOS.items():
        rows.append([f"{x}: {c[cons][0]}"])
        if len(c[cons]) > 1:
            rows.append([f"{x} с сигной: {c[cons][1]}"])
    return rows


def other_rows(folder, scenario, config):
    weapons, sets = names("weapons"), names("sets")
    found = collections.defaultdict(list)
    for d in varka.read(os.path.join(folder, "other.out")):
        s, cons, weapon, variant, mains = d["id"]
        if s == scenario:
            found[cons, weapon].append((variant, mains, d))
    title = {"growth": "Вложения", "talents": "Таланты", "levels": "Уровни", "substats": "Сабстаты", "sets": "Сеты"}[scenario]
    rows = [[title, None, *(p.format("0 и C1") for p in PARTY), None, datetime.date.today().strftime("%Y %m %d")],
            ["Section", "Variant", "Main Stats", "Team DPS", "Team %", "Char DPS", "Char %"] + (["Config"] if config else [])]
    based = {"growth": "kqms", "talents": "6,6,6", "levels": "90/90", "substats": "", "sets": "adaycarvedfromrisingwinds"}[scenario]

    def show(variant):
        if scenario == "sets":
            parts = variant.split()
            return " 2 + ".join(sets[p]["name"] for p in parts) + (" 2" if len(parts) > 1 else "")
        if scenario == "levels":
            return variant + (" (таланты 8)" if variant == "80/80" else "")
        return variant.replace(",", "-") if variant else "база"

    for (cons, weapon), all in sorted(found.items()):
        top = {}
        for v, mains, d in all:
            if v not in top or d["plain"]["dps"] > top[v][1]["plain"]["dps"]:
                top[v] = (mains, d)
        base = top[based][1]["plain"]
        order = list(top) if scenario == "talents" else sorted(top, key=lambda v: -top[v][1]["plain"]["dps"])
        for v in order:
            mains, d = top[v]
            p = d["plain"]
            rows.append([f"C{cons}, {weapons[weapon]['name']} R1", show(v), label(mains), round(p["dps"]), share(p["dps"], base["dps"]),
                         round(p["own"]), share(p["own"], base["own"])] + ([d["config"]] if config else []))
        rows.append([])
    return rows


def main():
    folder = sys.argv[1]
    book = Book()
    matrix = []
    for cons in (0, 1):
        rows, best = weapon_rows(folder, cons, False)
        book.sheet(f"Weapons C{cons}", rows, 3, (34, 8))
        matrix.append((cons, best))
    for cons, best in matrix:
        book.sheet(f"Rotations C{cons}", rotation_rows(best, cons), 2, (34, 8))
    for s in ("growth", "talents", "levels", "substats", "sets"):
        book.sheet(s.capitalize(), other_rows(folder, s, False), 2, (30, 40))
    if len(sys.argv) > 2:
        for x in json.load(open(sys.argv[2], encoding="utf8")):
            book.sheet(x["name"], x["rows"], x.get("head", 1))
    for cons in (0, 1):
        book.sheet(f"Weapons C{cons} Config", weapon_rows(folder, cons, True)[0], 3, (34, 8))
    for s in ("growth", "talents", "levels", "substats", "sets"):
        book.sheet(s.capitalize() + " Config", other_rows(folder, s, True), 2, (30, 40))
    book.book.save(os.path.join(folder, "varka.xlsx"))


if __name__ == "__main__":
    main()
