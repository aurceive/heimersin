"""Прогоны коротких программ в ananke: кадры действий и удары (для пилота MIP)."""
import json, subprocess, os, sys
ROOT = 'D:/Projects/heimersin'
S = os.path.dirname(os.path.abspath(__file__))
src = open(f'{ROOT}/crates/ananke/tests/fight/user.txt', encoding='utf-8').read()
BASE = src[:src.index('active danica;')].replace(' hp=99999999999', '')
def run(prog, active='danica', dur=6):
    cfg = BASE + (f'options duration={dur};\n' if dur else '') + f'active {active};\n' + prog + '\n'
    p = f'{S}/cfg.txt'
    open(p, 'w', encoding='utf-8').write(cfg)
    out = subprocess.run([f'{ROOT}/target/release/ledger.exe', p], capture_output=True, text=True, encoding='utf-8')
    L = [json.loads(l) for l in out.stdout.splitlines() if l.strip()]
    return L, out.stderr
if __name__ == '__main__':
    L, err = run(sys.argv[1], *(sys.argv[2:3]))
    for e in L:
        if e['ev'] in ('action', 'swap'): print(e['f'], e['ev'], e.get('char'), e.get('action', ''), e.get('to', ''))
        if e['ev'] == 'hit': print(e['f'], 'hit', e['char'], e['abil'], round(e['dmg']), e['tag'])
    print('end', L[-1] if L else None, err[:300])
