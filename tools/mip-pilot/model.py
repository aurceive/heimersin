"""Упрощённый пилот MIP: ротация Яэ, Даники и Одетты на коротком бою (атака, навык, смена).

Сеть по кадрам: узел — (активный персонаж, последнее действие, кадр его начала); ребро — следующее
действие в самый ранний кадр (смена может ждать отката смены). Связи урона упрощены: поле
Полярной звезды (сверхпроводимость: электро- и криоудар в пределах срока ауры) усиливает удары,
навык Даники — удары Stellar-Conduct в поле. Кадры и урон ударов сняты с боя (harness.py)."""
import json, sys, time
import highspy
import numpy as np

T = {tuple(k.split('|')): v for k, v in json.load(open('trans.json')).items()}
NATK = {'yaemiko': 3, 'danica': 4, 'odette': 5}
CH = ['yaemiko', 'danica', 'odette']
SWAP_DELAY, SWAP_CD = 12, 72
AURA, FIELD = 570, 360
F_ELE = 0.3  # поле: +30 % урона стихийных ударов (крио и электро)

# удары действий: (сдвиг, урон, стихия, наносит ли ауру, вид)
HITS = {
    ('yaemiko', 'attack1'): [(24, 1797, 'e', True, 'ele')],
    ('yaemiko', 'attack2'): [(32, 1746, 'e', True, 'ele')],
    ('yaemiko', 'attack3'): [(43, 2578, 'e', True, 'ele')],
    ('yaemiko', 'skill'): [(121 + 176 * k, 2913, 'e', True, 'tick') for k in range(3)],
    ('danica', 'skill'): [(22, 1319, 'e', True, 'ele')],
    ('danica', 'attack1'): [(27, 2151, 'p', False, 'phys')],
    ('danica', 'attack2'): [(24, 1968, 'p', False, 'phys')],
    ('danica', 'attack3'): [(19, 1283, 'p', False, 'phys')],
    ('danica', 'attack4'): [(41, 2000, 'p', False, 'phys')],
    ('odette', 'skill'): [(23, 5567, 'c', True, 'ele'), (157, 2485, 'c', True, 'dance'), (266, 2972, 'c', True, 'dance')],
    ('odette', 'attack1'): [(9, 2933, 'p', False, 'phys')],
    ('odette', 'attack2'): [(9, 2914, 'p', False, 'phys')],
    ('odette', 'attack3'): [(16, 1845, 'p', False, 'phys'), (31, 2165, 'p', False, 'phys')],
    ('odette', 'attack4'): [(15, 4218, 'p', False, 'phys')],
    ('odette', 'attack5'): [(15, 5103, 'p', False, 'phys')],
    ('odette', 'recast'): [(11, 5534, 'c', True, 'ele'), (20, 5534, 'c', False, 'ele'), (28, 5534, 'c', False, 'ele'),
                           (62, 114278, 'c', False, 'coda'), (114, 2601, 'c', True, 'ele'), (223, 3110, 'c', True, 'ele'),
                           (114, 24040, 'c', False, 'fieldonly'), (223, 25296, 'c', False, 'fieldonly')],
}
CODA_FIELD, CODA_FIELD_DANICA = 217000 - 114278, 365311 - 217000
SAKURA, SAKURA_ICD = 70000, 150

def gap(c, s, b):
    if s == 'start':
        return 0
    if s == 'swapin':
        return SWAP_DELAY
    key = (c, s, 'attack' if b.startswith('attack') else b)
    if b == 'recast':
        key = (c, s, 'skill')
    v = T.get(key)
    return v

def build(H, E, relax=False):
    cols = []  # (имя, цена, целая)
    def var(name, cost=0.0, integer=False, ub=1.0):
        cols.append((name, cost, integer, ub))
        return len(cols) - 1
    rows = []  # (коэффициенты {j: a}, lo, hi)
    def row(coef, lo, hi):
        rows.append((coef, lo, hi))
    # узлы сети и рёбра
    edges = []  # (из узла, в узел, действие, персонаж, кадр начала, переменная)
    nodes = {}
    def node(k):
        if k not in nodes:
            nodes[k] = len(nodes)
        return nodes[k]
    start = ('danica', 'start', 1)
    stack = [start]
    seen = {start}
    while stack:
        c, s, t = stack.pop()
        nxt = []
        n = NATK[c]
        k = int(s[6:]) if s.startswith('attack') else 0
        # атака
        if not (c == 'danica' and False):
            b = f'attack{k + 1 if k < n else 1}'
            g = gap(c, s, b)
            if g is not None:
                nxt.append((c, b, t + g))
        g = gap(c, s, 'skill')
        if g is not None and s != 'recast':
            if c == 'odette':
                nxt.append((c, 'skill', t + g))
                nxt.append((c, 'recast', t + g))
            else:
                nxt.append((c, 'skill', t + g))
        g = gap(c, s, 'swap')
        if g is not None or s == 'start':
            nxt.append((c, 'swapready', t + (g or 0)))
        if s == 'swapready':
            nxt = [(c, 'swapready', t + 1)] + [(o, 'swapin', t) for o in CH if o != c]
        # действие выбирается в кадре начала предыдущего (бой ждёт, пока оно станет возможным):
        # выбор — до горизонта, само действие может начаться и после
        if t >= H:
            continue
        for (c2, b, t2) in nxt:
            u = (c2, b, t2)
            edges.append(((c, s, t), u, b, c2, t2))
            if u not in seen:
                seen.add(u)
                stack.append(u)
    for k in seen:
        node(k)
    xs = []
    for e in edges:
        j = var(f'x{e[2]}{e[3][0]}{e[4]}', 0.0, not relax)
        xs.append(j)
    stop = {k: var(f'stop{k}', 0.0, not relax) for k in seen}
    # поток: в начало — 1; в узел входит столько, сколько выходит (дальше или стоп)
    inflow = {k: {} for k in seen}
    outflow = {k: {} for k in seen}
    for e, j in zip(edges, xs):
        outflow[e[0]][j] = 1.0
        inflow[e[1]][j] = 1.0
    for k in seen:
        coef = {j: -1.0 for j in inflow[k]}
        for j in outflow[k]:
            coef[j] = coef.get(j, 0) + 1.0
        coef[stop[k]] = 1.0
        rhs = 1.0 if k == start else 0.0
        row(coef, rhs, rhs)
    # действия по кадрам начала
    act = {}  # (персонаж, действие) -> [(кадр, переменная)]
    swaps = []
    for e, j in zip(edges, xs):
        b, c, t = e[2], e[3], e[4]
        if b == 'swapin':
            swaps.append((t, j))
        elif b != 'swapready':
            act.setdefault((c, b), []).append((t, j))
    # откат смены
    for t0 in range(0, H):
        coef = {j: 1.0 for t, j in swaps if t0 - SWAP_CD < t <= t0}
        if len(coef) > 1:
            row(coef, -np.inf, 1.0)
    # заряды и откаты навыков
    row({j: 1.0 for t, j in act.get(('yaemiko', 'skill'), [])}, -np.inf, 3.0)
    row({j: 1.0 for t, j in act.get(('danica', 'skill'), [])}, -np.inf, 1.0)
    row({j: 1.0 for t, j in act.get(('odette', 'skill'), [])}, -np.inf, 1.0)
    row({j: 1.0 for t, j in act.get(('odette', 'recast'), [])}, -np.inf, 1.0)
    for t, j in act.get(('odette', 'recast'), []):
        coef = {j: 1.0}
        for t2, j2 in act.get(('odette', 'skill'), []):
            if t - 394 <= t2 < t:
                coef[j2] = coef.get(j2, 0) - 1.0
        row(coef, -np.inf, 0.0)
    # атака Даники — не во время её навыка
    for (c, b), lst in act.items():
        if c == 'danica' and b.startswith('attack'):
            for t, j in lst:
                coef = {j: 1.0}
                for t2, j2 in act.get(('danica', 'skill'), []):
                    if t2 < t:
                        coef[j2] = coef.get(j2, 0) + 1.0
                row(coef, -np.inf, 1.0)
    # нанесения стихий по кадрам
    app = {'e': {}, 'c': {}}
    for (c, b), lst in act.items():
        for t, j in lst:
            for off, d, el, aura, kind in HITS.get((c, b), []):
                u = t + off
                if u <= E and aura and el in app:
                    app[el].setdefault(u, {})[j] = app[el].get(u, {}).get(j, 0) + 1.0
    # аура и сверхпроводимость
    trig = {}
    frames = range(0, E + 1)
    for el, other in (('e', 'c'), ('c', 'e')):
        for u, coef in app[el].items():
            near = {}
            for v in range(max(0, u - AURA), u):
                for j, a in app[other].get(v, {}).items():
                    near[j] = near.get(j, 0) + a
            if not near:
                continue
            tv = var(f'trig{el}{u}')
            r = {tv: 1.0}
            for j, a in coef.items():
                r[j] = r.get(j, 0) - a
            row(r, -np.inf, 0.0)
            r = {tv: 1.0}
            for j, a in near.items():
                r[j] = r.get(j, 0) - a
            row(r, -np.inf, 0.0)
            trig.setdefault(u, []).append(tv)
    field = {}
    tus = sorted(trig)
    for u in frames:
        src = [tv for v in tus if u - FIELD <= v <= u for tv in trig[v]]
        if not src:
            continue
        fv = var(f'F{u}')
        r = {fv: 1.0}
        for tv in src:
            r[tv] = r.get(tv, 0) - 1.0
        row(r, -np.inf, 0.0)
        field[u] = fv
    # урон
    cost = {}
    def add_cost(j, v):
        cost[j] = cost.get(j, 0) + v
    def gated(j, conds, value, name):
        """value · min(x_j, conds…): переменная g ≤ каждой из величин."""
        g = var(name)
        add_cost(g, value)
        row({g: 1.0, j: -1.0}, -np.inf, 0.0)
        for c in conds:
            r = {g: 1.0}
            for jj, a in c.items():
                r[jj] = r.get(jj, 0) - a
            row(r, -np.inf, c.get('_rhs', 0.0) if False else 0.0)
        return g
    recasts = act.get(('odette', 'recast'), [])
    dsk = act.get(('danica', 'skill'), [])
    sakura = []
    for (c, b), lst in act.items():
        for t, j in lst:
            for off, d, el, aura, kind in HITS.get((c, b), []):
                u = t + off
                if u > E:
                    continue
                fu = field.get(u)
                if kind == 'dance':
                    # танец навыка обрывается повтором до удара
                    g = var('dance')
                    add_cost(g, d)
                    row({g: 1.0, j: -1.0}, -np.inf, 0.0)
                    r = {g: 1.0}
                    for t2, j2 in recasts:
                        if t2 < u:
                            r[j2] = r.get(j2, 0) + 1.0
                    row(r, -np.inf, 1.0)
                    if fu is not None:
                        g2 = var('dancef')
                        add_cost(g2, d * F_ELE)
                        row({g2: 1.0, g: -1.0}, -np.inf, 0.0)
                        row({g2: 1.0, fu: -1.0}, -np.inf, 0.0)
                    continue
                if kind == 'fieldonly':
                    if fu is not None:
                        gated(j, [{fu: 1.0}], d, 'fo')
                    continue
                add_cost(j, d)
                if kind in ('ele', 'tick') and fu is not None:
                    gated(j, [{fu: 1.0}], d * F_ELE, 'fe')
                if kind == 'coda' and fu is not None:
                    gated(j, [{fu: 1.0}], CODA_FIELD, 'cf')
                    dn = {j2: 1.0 for t2, j2 in dsk if t2 + 22 <= u}
                    if dn:
                        gated(j, [{fu: 1.0}, dn], CODA_FIELD_DANICA, 'cfd')
                if kind == 'tick' and fu is not None and u + 12 <= E:
                    g = gated(j, [{fu: 1.0}], SAKURA, 'sak')
                    sakura.append((u, g))
    for w in range(0, E + 1):
        coef = {g: 1.0 for u, g in sakura if w - SAKURA_ICD < u <= w}
        if len(coef) > 1:
            row(coef, -np.inf, 1.0)
    return cols, rows, cost, edges, xs

def solve(H, relax, verbose=False, time_limit=120, fix=None, start=None):
    E = H + 120
    tb = time.time()
    cols, rows, cost, edges, xs = build(H, E, relax)
    print(f'  сборка {time.time() - tb:.1f} с', flush=True)
    h = highspy.Highs()
    h.setOptionValue('output_flag', verbose)
    h.setOptionValue('time_limit', float(time_limit))
    h.setOptionValue('threads', 10)
    n = len(cols)
    lower = np.zeros(n); upper = np.array([c[3] for c in cols])
    obj = np.zeros(n)
    for j, v in cost.items():
        obj[j] = v
    if fix:
        # заданная ротация: (кадр, персонаж, действие) — эти рёбра обязательны
        # путь по сети от начала: каждое действие — ребро из текущего узла (смена — через ожидание)
        out = {}
        for e, j in zip(edges, xs):
            out.setdefault(e[0], []).append((e, j))
        at = ('danica', 'start', 1)
        for (t, c, b) in fix:
            path = None
            frontier = [(at, [])]
            while frontier and path is None:
                nd, acc = frontier.pop()
                for e, j in out.get(nd, []):
                    if (e[4], e[3], e[2]) == (t, c, b):
                        path = acc + [j]
                        at = e[1]
                        break
                    if e[2] == 'swapready' and e[4] <= t:
                        frontier.append((e[1], acc + [j]))
            assert path is not None, f'нет пути к {(t, c, b)} из {at}'
            for j in path:
                lower[j] = 1.0
    h.addVars(n, lower, upper)
    h.changeColsCost(n, np.arange(n, dtype=np.int32), obj)
    for coef, lo, hi in rows:
        idx = np.array(list(coef.keys()), dtype=np.int32)
        val = np.array(list(coef.values()), dtype=np.float64)
        h.addRow(lo, hi, len(idx), idx, val)
    if not relax:
        ints = np.array([j for j, c in enumerate(cols) if c[2]], dtype=np.int32)
        h.changeColsIntegrality(len(ints), ints, np.array([highspy.HighsVarType.kInteger] * len(ints)))
    h.changeObjectiveSense(highspy.ObjSense.kMaximize)
    if start is not None:
        sol0 = highspy.HighsSolution()
        sol0.col_value = list(start)
        sol0.value_valid = True
        h.setSolution(sol0)
    t0 = time.time()
    print(f'  H={H} relax={relax}: модель {n} переменных, {len(rows)} строк, сборка готова', flush=True)
    h.run()
    dt = time.time() - t0
    info = h.getInfo()
    sol = h.getSolution().col_value
    val = h.getInfo().objective_function_value
    bound = getattr(info, 'mip_dual_bound', None)
    rot = sorted((e[4], e[3], e[2]) for e, j in zip(edges, xs) if sol[j] > 0.5 and e[2] not in ('swapready',))
    return val, bound, dt, rot, n, len(rows), h.modelStatusToString(h.getModelStatus()), list(sol)

# точные оптимумы боя на суженном наборе действий (bound -allow), в обозначениях модели
EXACT = {
    90: (145601.6, [(1, 'odette', 'swapin'), (13, 'odette', 'skill'), (54, 'odette', 'attack1'), (77, 'odette', 'attack2'), (92, 'odette', 'recast')]),
    150: (398712.0, [(1, 'yaemiko', 'swapin'), (13, 'yaemiko', 'attack1'), (27, 'yaemiko', 'skill'), (64, 'yaemiko', 'skill'),
                     (84, 'odette', 'swapin'), (96, 'odette', 'skill'), (137, 'odette', 'recast')]),
    210: (527258.8, [(1, 'danica', 'skill'), (51, 'yaemiko', 'swapin'), (63, 'yaemiko', 'skill'), (100, 'yaemiko', 'skill'),
                     (137, 'yaemiko', 'attack1'), (151, 'odette', 'swapin'), (163, 'odette', 'skill'), (204, 'odette', 'recast')]),
}

if __name__ == '__main__':
    for H in [int(x) for x in sys.argv[1].split(',')]:
        lp = solve(H, True)
        mip = solve(H, False)
        print(f'H={H}: переменных {mip[4]}, строк {mip[5]}')
        print(f'  LP  {lp[0]:12.1f}  за {lp[2]:.2f} с  ({lp[6]})')
        print(f'  MIP {mip[0]:12.1f}  граница {mip[1]}  за {mip[2]:.2f} с  ({mip[6]})')
        print(f'  зазор LP/MIP: {lp[0] / mip[0] - 1:+.1%}')
        print('  ротация:', ' '.join(f'{t}:{c[:3]}.{b}' for t, c, b in mip[3]))
