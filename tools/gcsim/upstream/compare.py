"""Compares one fight in ananke with the original gcsim, hit by hit.

    python3 compare.py REF TRACE config.txt ROLL [LIMIT]

REF is the original gcsim (https://github.com/genshinsim/gcsim) built like this, in its checkout:
    git checkout f9fe5f2da083 && patch -p1 < upstream.patch
    mkdir cmd/ref && cp main.go cmd/ref/ && go build -o ref ./cmd/ref
The patch makes critical hits average, energy from hits expected, and every random roll equal to ROLL,
as in ananke's reference mode. It also stops the stats of a hero from being read while their expired bonuses are
being removed, which counted some bonuses twice. TRACE is `cargo build --release -p ananke --bin trace`.

gcsim stops after 600 seconds (frame 36000), ananke does not: later lines are only in ananke.
"""
import json
import os
import struct
import subprocess
import sys


def run(program, config, name, roll):
    r = subprocess.run([program, config], env={**os.environ, name: roll}, capture_output=True, text=True)
    if r.stderr.strip():
        print(os.path.basename(program), 'says:', r.stderr.strip()[-300:])
    return r.stdout.splitlines()


def number(bits):
    return struct.unpack('>d', bytes.fromhex(bits))[0]


def gcsim(lines):
    for line in lines:
        frame, kind, rest = line.split(' ', 2)
        who, value = rest.rsplit(' ', 1)
        yield int(frame), kind, who, float(value)


def ananke(lines):
    for d in map(json.loads, lines):
        if d['ev'] == 'damage':
            yield d['f'], 'damage', d['char'] + '|' + d['abil'], number(d['dmg'])
        elif d['ev'] == 'energy':
            yield d['f'], 'energy', d['char'], number(d['change'])
        elif d['ev'] == 'hp':
            yield d['f'], 'hp', d['char'], number(d['ratio'])


def main():
    ref, trace, config, roll = sys.argv[1:5]
    limit = int(sys.argv[5]) if len(sys.argv) > 5 else 20
    a = sorted(gcsim(run(ref, config, 'GCSIM_RAND', roll)))
    b = sorted(ananke(run(trace, config, 'ANANKE_RAND', roll)))
    for name, x in (('gcsim', a), ('ananke', b)):
        print(f'{name}: {len(x)} lines, damage {sum(e[3] for e in x if e[1] == "damage"):.0f}')
    out, i, j = [], 0, 0
    while i < len(a) or j < len(b):
        if j == len(b) or i < len(a) and a[i][:3] < b[j][:3]:
            out.append(('only gcsim', *a[i]))
            i += 1
        elif i == len(a) or b[j][:3] < a[i][:3]:
            out.append(('only ananke', *b[j]))
            j += 1
        else:
            if abs(a[i][3] - b[j][3]) > 1e-5 * max(1, abs(a[i][3])):
                out.append(('value', *a[i], b[j][3]))
            i, j = i + 1, j + 1
    print('differences:', len(out))
    for line in out[:limit]:
        print(' ', *line)


main()
