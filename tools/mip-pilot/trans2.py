import json
from harness import run
CH = {'yaemiko': 3, 'danica': 4, 'odette': 5}
def acts(L): return [(e['f'], e['char'], e['action']) for e in L if e['ev'] == 'action']
T = {}
def gap(prog, c, i, j):
    L, err = run(prog, c, 8); a = acts(L)
    if len(a) <= j: return None
    return a[j][0] - a[i][0]
for c, n in CH.items():
    other = 'odette' if c != 'odette' else 'yaemiko'
    for k in range(1, n + 1):
        T[(c, f'attack{k}', 'attack')] = gap(f'{c} attack:{k + 1};', c, k - 1, k) if k < n else gap(f'{c} attack:{k + 1};', c, k - 1, k)
        T[(c, f'attack{k}', 'skill')] = gap(f'{c} attack:{k}; {c} skill;', c, k - 1, k)
        T[(c, f'attack{k}', 'swap')] = gap(f'{c} attack:{k}; {other} attack;', c, k - 1, k)
    T[(c, 'skill', 'attack')] = gap(f'{c} skill; {c} attack;', c, 0, 1)
    T[(c, 'skill', 'skill')] = gap(f'{c} skill; {c} skill;', c, 0, 1)
    T[(c, 'skill', 'swap')] = gap(f'{c} skill; {other} attack;', c, 0, 1)
    T[(c, 'swap', 'any')] = gap(f'{other} attack; {c} skill;', other, 1, 2)
T[('odette', 'recast', 'attack')] = gap('odette skill; odette skill; odette attack;', 'odette', 1, 2)
T[('odette', 'recast', 'swap')] = gap('odette skill; odette skill; yaemiko attack;', 'odette', 1, 2)
# смена: как скоро можно сменить обратно
L, _ = run('yaemiko attack; odette attack; yaemiko attack; odette attack;', 'yaemiko', 8)
print('swap chain', acts(L))
L, _ = run('danica skill; yaemiko attack; danica attack;', 'danica', 8)
print('swap back', acts(L))
for k, v in T.items(): print(k, v)
json.dump({'|'.join(k): v for k, v in T.items()}, open('trans.json', 'w'), indent=0)
