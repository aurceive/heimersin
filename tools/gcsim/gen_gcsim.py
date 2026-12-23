"""Генератор таблиц ananke из сгенерированных данных gcsim (факты игры, не код).

Читает файлы `*.dm.go` исходников gcsim: таблицы ICD (`pkg/core/attacks/icd_*.dm.go`) и множители
талантов персонажей (`internal/characters/<имя>/zz_<имя>.dm.go`), пишет модули Rust в
`crates/ananke/src/sim/tables/`.

    python tools/gcsim/gen_gcsim.py <каталог gcsim> anastasya yaemiko danica odette
"""

import re
import sys
from pathlib import Path

OUT = Path(__file__).resolve().parents[2] / "crates" / "ananke" / "src" / "sim" / "tables"
HEADER = "// Сгенерировано tools/gcsim/gen_gcsim.py из данных gcsim; не править руками.\n\n"


def strip_comments(src: str) -> str:
    return re.sub(r"//[^\n]*", "", src)


def const_names(src: str, typ: str) -> list[str]:
    m = re.search(r"const \(\s*(\w+) " + typ + r" = iota(.*?)\n\)", src, re.S)
    return [m.group(1)] + re.findall(r"^\s*(\w+)\s*$", m.group(2), re.M)


def block(src: str, start: int) -> str:
    """Текст от открывающей скобки в позиции start до парной закрывающей."""
    depth = 0
    for i in range(start, len(src)):
        if src[i] == "{":
            depth += 1
        elif src[i] == "}":
            depth -= 1
            if depth == 0:
                return src[start : i + 1]
    raise ValueError("unbalanced")


def keyed(src: str, var: str) -> dict[str, str]:
    m = re.search(r"var " + var + r" = [\[\]\w]+\{", src)
    body = block(src, m.end() - 1)[1:-1]
    out = {}
    for km in re.finditer(r"(\w+):\s*", body):
        rest = body[km.end() :]
        if rest.startswith("{"):
            out[km.group(1)] = block(rest, 0)
        else:
            out[km.group(1)] = re.match(r"[^,\n]+", rest).group(0).strip()
    return out


def floats(text: str) -> list:
    """Вложенный литерал Go из чисел и скобок в списки Python (числа строками, как в исходнике)."""
    toks = re.findall(r"\{|\}|-?[0-9][0-9.eE+-]*", text)
    stack = [[]]
    for t in toks:
        if t == "{":
            stack.append([])
        elif t == "}":
            v = stack.pop()
            stack[-1].append(v)
        else:
            stack[-1].append(t)
    return stack[0][0]


def rust_float(s: str) -> str:
    return s if any(c in s for c in ".eE") else s + ".0"


def rust_lit(v) -> str:
    if isinstance(v, list):
        return "&[" + ", ".join(rust_lit(x) for x in v) + "]"
    return rust_float(v)


def rust_type(v) -> str:
    return "&[" + rust_type(v[0]) + "]" if isinstance(v, list) else "f64"


def snake(name: str) -> str:
    return re.sub(r"(?<=[a-z0-9])(?=[A-Z])|(?<=[A-Z])(?=[A-Z][a-z])", "_", name).upper()


def gen_icd(root: Path) -> str:
    tags_src = strip_comments((root / "pkg/core/attacks/icd_tags.dm.go").read_text())
    groups_src = strip_comments((root / "pkg/core/attacks/icd_groups.dm.go").read_text())
    tags = const_names(tags_src, "ICDTag")
    groups = const_names(groups_src, "ICDGroup")
    reset = keyed(groups_src, "ICDGroupResetTimer")
    ele = keyed(groups_src, "ICDGroupEleApplicationSequence")
    dmg = keyed(groups_src, "ICDGroupDamageSequence")
    out = [HEADER, "//! Метки и группы ICD gcsim: таймер сброса, последовательности нанесения стихии и урона.\n\n"]
    out.append("pub const ICD_TAGS: [&str; %d] = [\n" % len(tags))
    out += ['    "%s",\n' % t for t in tags]
    out.append("];\n\n")
    for i, t in enumerate(tags):
        out.append("pub const TAG_%s: u16 = %d;\n" % (snake(t[len("ICDTag"):]), i))
    out.append("\npub const ICD_GROUPS: [&str; %d] = [\n" % len(groups))
    out += ['    "%s",\n' % g for g in groups]
    out.append("];\n\n")
    for i, g in enumerate(groups):
        out.append("pub const GROUP_%s: u16 = %d;\n" % (snake(g[len("ICDGroup"):]), i))
    out.append("\n/// Кадры до сброса счётчиков группы.\npub const ICD_RESET: [i32; %d] = [\n" % len(groups))
    out += ["    %s,\n" % reset[g] for g in groups]
    out.append("];\n\n/// Множитель стихии по номеру удара в окне.\npub const ICD_ELE: [&[f64]; %d] = [\n" % len(groups))
    out += ["    %s,\n" % rust_lit(floats(ele[g])) for g in groups]
    out.append("];\n\n/// Множитель урона по номеру удара в окне.\npub const ICD_DMG: [&[f64]; %d] = [\n" % len(groups))
    out += ["    %s,\n" % rust_lit(floats(dmg[g])) for g in groups]
    out.append("];\n")
    return "".join(out)


def gen_char(root: Path, name: str) -> str:
    src = strip_comments((root / f"internal/characters/{name}/zz_{name}.dm.go").read_text())
    out = [HEADER, f"//! Множители талантов {name} по уровню таланта (индекс — уровень − 1).\n\n"]
    for m in re.finditer(r"^\s*(\w+) = (\[\][\[\]\w]*)\{", src, re.M):
        v = floats(block(src, m.end() - 1))
        out.append("pub const %s: %s = %s;\n" % (snake(m.group(1)), rust_type(v), rust_lit(v)))
    return "".join(out)


def main():
    root = Path(sys.argv[1])
    chars = sys.argv[2:]
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "icd.rs").write_text(gen_icd(root), encoding="utf-8", newline="\n")
    for c in chars:
        (OUT / f"{c}.rs").write_text(gen_char(root, c), encoding="utf-8", newline="\n")
    # модули, которые дописал gen_tables.py, остаются
    old = re.findall(r"^pub mod (\w+);", (OUT / "mod.rs").read_text(encoding="utf-8"), re.M)
    mods = list(dict.fromkeys(["icd"] + chars + old))
    (OUT / "mod.rs").write_text(
        HEADER + "".join(f"pub mod {m};\n" for m in mods), encoding="utf-8", newline="\n"
    )


if __name__ == "__main__":
    main()
