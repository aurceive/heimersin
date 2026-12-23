"""Множители талантов персонажа из исходников gcsim — в таблицы ananke.

    python tools/gcsim/gen_tables.py папка/engine имя…

Пишет crates/ananke/src/sim/tables/<имя>.rs и дописывает модуль в tables/mod.rs.
"""
import os
import re
import sys

root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "crates", "ananke", "src", "sim", "tables")


def value(s, i):
    """Вложенный список чисел с места `{`."""
    out = []
    i += 1
    while True:
        while s[i] in " \t\n,":
            i += 1
        if s[i] == "}":
            return out, i + 1
        if s[i] == "{":
            v, i = value(s, i)
        else:
            m = re.compile(r"[-\d.e]+").match(s, i)
            v, i = m[0], m.end()
        out.append(v)


def rust(v):
    if isinstance(v, str):
        return v if "." in v or "e" in v else v + ".0"
    return "&[" + ", ".join(map(rust, v)) + "]"


def kind(v):
    return "f64" if isinstance(v, str) else "&[" + kind(v[0]) + "]"


for name in sys.argv[2:]:
    # имя:файл — когда таблицы лежат не в zz_имя.dm.go
    name, _, file = name.partition(":")
    src = open(os.path.join(sys.argv[1], "internal", "characters", file or f"{name}/zz_{name}.dm.go"), encoding="utf8").read()
    src = re.sub(r"//[^\n]*", "", src)
    lines = [f"// Сгенерировано tools/gcsim/gen_tables.py из данных gcsim; не править руками.\n\n//! Множители талантов {name} по уровню таланта (индекс — уровень − 1).\n\n"]
    for m in re.finditer(r"\n\t(\w+)\s*=\s*(?:\[\])+float64\{", src):
        v, _ = value(src, m.end() - 1)
        const = re.sub(r"(?<!^)(?=[A-Z])", "_", m[1].replace("DoT", "Dot").replace("LCr", "Lcr").replace("LC", "Lc").replace("LB", "Lb")).upper()
        lines.append(f"pub const {const}: {kind(v).replace('&[', '&[', 1)} = {rust(v)};\n")
    open(os.path.join(root, name + ".rs"), "w", encoding="utf8", newline="\n").write("".join(lines))
    p = os.path.join(root, "mod.rs")
    t = open(p, encoding="utf8").read()
    if f"pub mod {name};" not in t:
        open(p, "w", encoding="utf8", newline="\n").write(t.rstrip() + f"\npub mod {name};\n")
