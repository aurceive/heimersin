#!/usr/bin/env python3
"""Plunging attacks that gcsim allows after the high jump of Xianyun: frames, radii and moments for every character that has them.

    cd crates/ananke/src/sim && python3 ../../../../tools/gcsim/gen_falls.py ~/genshinsim/gcsim

Writes tables/falls.rs. Only characters that Ananke knows (tables/mod.rs) get there. The numbers are read from
internal/characters/*/plunge.go; what a character does differently is written by hand in the kit.
"""

import pathlib
import re
import sys

ROOT = pathlib.Path(sys.argv[1]) / "internal/characters"
# folder of gcsim: (table module, key)
NAMES = {"itto": "aratakiitto", "heizou": "shikanoinheizou", "kazuha": "kaedeharakazuha", "raiden": "raidenshogun", "ayaka": "kamisatoayaka", "ayato": "kamisatoayato",
         "traveler/common/cryo": "luminecryo", "traveler/common/pyro": "luminepyro"}
MODULES = set(re.findall(r"pub mod (\w+);", pathlib.Path("tables/mod.rs").read_text()))


def values(src):
    """Constants and frames: every name with its number, tables as {action: frames}."""
    v = {}

    def count(e):
        e = re.sub(r"[A-Za-z_]\w*", lambda m: str(v[m[0]]), e)
        assert re.fullmatch(r"[\d.+\-*/ ()]+", e), e
        return eval(e)

    for line in src.split("\n"):
        line = line.split("//")[0].strip()
        line = re.sub(r"^const ", "", line)
        # the Traveler has a table for each twin; [1] is Lumine
        line = re.sub(r"^(\w+Frames)\[1\]", r"\1", line)
        if m := re.fullmatch(r"(\w+) = frames\.InitAbilSlice\((.+)\)", line):
            v[m[1]] = {"": count(m[2])}
        elif m := re.fullmatch(r"(\w+)\[action\.Action(\w+)\] = (.+)", line):
            v[m[1]][m[2]] = count(m[3])
        elif m := re.fullmatch(r"(\w+)\s*= ([\w.+\-* ]+)", line):
            try:
                # later lines may give the name another number for a state of the character's own
                v.setdefault(m[1], count(m[2]))
            except (KeyError, AssertionError, SyntaxError):
                pass
    return v


def field(body, name, default=None):
    m = re.search(rf"\b{name}:\s*(.+?),\n", body)
    return m[1] if m else default


def snake(s):
    return re.sub(r"(?<!^)(?=[A-Z])", "_", s).upper()


def circle(body):
    m = re.search(r"NewCircleHitOnTarget\(c\.Core\.Combat\.Player\(\), (nil|info\.Point\{Y: ([\d.]+)\}), ([\w.]+)\)", body)
    return float(m[2] or 0), m[3]


def num(x):
    return repr(float(x))


def blow(src, v, module, name, end="XY"):
    body = re.search(rf"\) {name}\(.*?\n}}", src, re.S)[0]
    up, r = circle(body)
    r = v.get(r) or float(r)
    strike = field(body, "StrikeType").split("StrikeType")[1]
    poise = field(body, "PoiseDMG", "0")
    table = re.match(r"(\w+)\[", field(body, "Mult"))[1]
    return body, dict(
        abil=field(body, "Abil"), strike=strike, poise=num(v.get(poise) or poise), element=field(body, "Element").split(".")[1], up=num(up), radius=num(r),
        mult=f"super::{module}::{snake(table)}", ignore="IgnoreInfusion: true" in re.sub(r"\s+", " ", body), defence="UseDef:" in body)


def text(b):
    return "Blow {{ abil: {abil}, element: Element::{element}, strike: StrikeType::{strike}, poise: {poise}, up: {up}, radius: {radius}, mult: {mult} }}".format(**b)


def fall(src, v, module, kind):
    out = {}
    end = "B" if kind else ""
    hit = "plungeCollisionB" if kind and "plungeCollisionB" in src else "plungeCollision"
    flags = set()
    for high in ("low", "high"):
        body, b = blow(src, v, module, f"{high}Plunge{end}XY")
        flags.add((b["ignore"], b["defence"]))
        at = re.search(r"QueueAttack\(\s*ai,\s*combat\.New.*?,\n\s*(\w+),", body, re.S)[1]
        frames = re.sub(r"\[.*", "", re.search(r"NewAbilFunc\((.+?)\)", body)[1])
        frames = frames if "highPlungeFrames := highPlungeFrames" not in body else "highPlungeFrames"
        f = v[frames]
        nxt = re.search(r"CanQueueAfter:.*\[action\.Action(\w+)\]", body)[1]
        steps = ", ".join(f"({a}, {n})" for a, n in f.items() if a)
        out[high] = f"Drop {{ blow: {text(b)}, at: {v[at]}, end: {f['']}, next: {f.get(nxt, f[''])}, frames: &[{steps}] }}"
        out["at"] = v[re.search(rf"{hit}\((\w+)\)", body)[1]]
    body, b = blow(src, v, module, hit)
    ignore, defence = flags.pop()
    assert not flags, module
    tag = "true" if ignore else "false"
    return f"Fall {{ own_element: {tag}, defence: {'true' if defence else 'false'}, touch: {text(b)}, touch_at: {out['at']}, low: {out['low']}, high: {out['high']} }}"


rows, more = [], []
for path in sorted(ROOT.glob("**/plunge.go")):
    folder = str(path.parent.relative_to(ROOT))
    src = path.read_text()
    if "func (c *char) lowPlungeXY" not in src and "func (c *Traveler) lowPlungeXY" not in src or folder == "varesa":
        continue
    key = NAMES.get(folder, folder)
    module = next((m for m in (folder.split("/")[-1], key) if m in MODULES), None)
    if key.startswith("lumine"):
        module = key
    if not module or module not in MODULES:
        print("no table:", folder, file=sys.stderr)
        continue
    v = values(src)
    # gcsim takes the frames of the plunge after his skill here, and they are shorter than the fall itself
    if folder == "alhaitham":
        src = src.replace("lowPlungeFramesAL", "lowPlungeFramesXY")
    rows.append(f'    ("{key}", {fall(src, v, module, "")}),')
    if "lowPlungeBXY" in src:
        more.append(f"/// The same in the state of {folder}'s own.\npub const {folder.upper()}: Fall = {fall(src, v, module, 'B')};")

print(f"{len(rows)} characters", file=sys.stderr)
pathlib.Path("tables/falls.rs").write_text(
    "// Generated by tools/gcsim/gen_falls.py from gcsim; do not edit by hand.\n\n"
    "//! Plunging attacks after the high jump of Xianyun.\n\n"
    "use crate::sim::kits::falls::{Blow, Drop, Fall};\nuse crate::sim::types::Action::*;\nuse crate::sim::types::{Element, StrikeType};\n\n"
    "pub static FALLS: &[(&str, Fall)] = &[\n" + "\n".join(rows) + "\n];\n\n" + "\n\n".join(more) + "\n")
