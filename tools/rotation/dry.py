"""Условия «без энергии»: конфиг без выпадений энергии от врагов и с пустой энергией на старте.

    python tools/rotation/dry.py [-ready] вход.txt выход.txt

Условия записаны в самом конфиге (`start_energy=0` у каждого героя, строки `energy` нет), поэтому их
одинаково понимают все программы проекта и gcsim. `-ready` — взрывы ещё и только по готовности: ротация,
сделанная под полную энергию, иначе ждёт взрыва, которого нет.
"""
import re
import sys


def dry(text, ready=False):
    out = []
    names = []
    for l in text.splitlines():
        if re.match(r"\s*energy\s", l):
            continue
        m = re.match(r"\s*(\w+)\s+char\s[^;]*", l)
        if m:
            names.append(m[1])
            if "start_energy" not in l:
                l = l[: m.end()].rstrip() + " +params=[start_energy=0]" + l[m.end():]
        out.append(l)
    text = "\n".join(out) + "\n"
    if ready:
        i = re.search(r"(?m)^active .*$", text).end()
        text = text[:i] + "\n" + "\n".join(condition(l) for l in text[i:].splitlines() if l.strip()) + "\n"
    return text


def condition(line):
    """Строка-круг `герой действие, …; …`: каждый взрыв — под условием готовности. Готовые условия остаются."""
    out = []
    for part in re.split(r"(if \.[^{]*\{[^}]*\})", line):
        if part.startswith("if "):
            out.append(part)
            continue
        for cmd in filter(None, (c.strip() for c in part.split(";"))):
            who, acts = cmd.split(" ", 1)
            for a in (a.strip() for a in acts.split(",")):
                out.append(f"if .{who}.burst.ready {{ {who} burst; }}" if a == "burst" else f"{who} {a};")
    return " ".join(out)


if __name__ == "__main__":
    args = [a for a in sys.argv[1:] if a != "-ready"]
    with open(args[0], encoding="utf-8") as f:
        text = dry(f.read(), "-ready" in sys.argv)
    with open(args[1], "w", encoding="utf-8", newline="\n") as f:
        f.write(text)
