"""Разложение урона боя по вкладам (метод людей): что каждый бафф дал каждому удару и сколько
не дано до «дать всё». Вход — бухгалтерия урона ananke (`ledger config.txt`)."""
import json, sys, collections

SM = [1.0, 1.45, 1.5, 1.55, 1.6, 1.65, 1.7, 1.75, 1.8, 1.85, 1.9, 1.95, 2.0]
ELE = {'cryo': 'cryop', 'electro': 'electrop', 'physical': 'phyp'}


def load(path):
    L = [json.loads(l) for l in open(path, encoding='utf-8')]
    return [e for e in L if e['ev'] == 'hit'], L[-1]


def stats(h):
    """Статы удара, из которых считается урон: атака, бонусы, крит, бонус реакций."""
    return {'atkp': h['atkp'], 'atk': h['atkf'], 'cr': h['cr'], 'cd': h['cd'], 'em': h['em'],
            'elep': h['elep'], 'dmgp': h['dmgp'], 'rb': h['rb'], 'stacks': int(h['stacks'])}


def damage(h, s):
    """Урон удара при статах s (та же формула, что в ananke)."""
    atk = h['batk'] * (1 + s['atkp']) + s['atk']
    crit = 1 + min(max(s['cr'], 0), 1) * s['cd']
    if h['direct']:
        d = h['mult'] * atk * (1 + h['bdb'])
        if h['tag'] == 35:  # прямой удар Stellar-Conduct
            d *= SM[s['stacks']]
        em = s['em']
        d *= 1 + 6 * em / (2000 + em) + s['rb']
        d += h['flat']
    else:
        d = (h['mult'] * atk * (1 + h['bdb']) + h['flat']) * (1 + s['elep'] + s['dmgp'])
    return d * h['def'] * h['res'] * crit * (1 + h['elev'])


def apply(h, s, key, v, sign):
    """Вклад модификатора в статы удара: прибавить (sign=1) или убрать (−1)."""
    s = dict(s)
    for k, x in v.items():
        if k == 'rb':
            s['rb'] += sign * x
        elif k in ('cryop', 'electrop', 'phyp'):
            if ELE.get(h['ele']) == k:
                s['elep'] += sign * x
        elif k in s:
            s[k] += sign * x
    return s


def main():
    H, end = load(sys.argv[1])
    tot = sum(h['dmg'] for h in H)
    bad = [h for h in H if not h['reaction'] or h['direct']]
    err = max(abs(damage(h, stats(h)) / h['dmg'] - 1) for h in bad if h['dmg'] > 0)
    print(f'ударов {len(H)}, урон {tot:.0f}, кадров {end["duration"]}; формула сходится с боем до {err:.1e}')
    # вклад модификатора: насколько упал бы урон удара без него
    gain = collections.Counter()
    for h in bad:
        s = stats(h)
        for k, v in h['parts'].items():
            gain[(h['char'], k)] += h['dmg'] - damage(h, apply(h, s, k, v, -1))
        if h['tag'] == 35 and s['stacks'] > 0:
            gain[(h['char'], 'стаки поля (×SM)')] += h['dmg'] - h['dmg'] / SM[s['stacks']]
    print('\nвклад баффа (урон без него меньше на, доля урона боя):')
    for (c, k), v in sorted(gain.items(), key=lambda x: -x[1]):
        if v / tot > 0.002:
            print(f'  {c:10} {k:34} {v / tot * 100:6.2f}%')
    report_all(H, tot)
    report_missing(H, tot)
    for w in (1, 6, 30, 60, 240):
        a1_budget(H, tot, w)

# Вклады, которые в разобранном бою не встретились, но доступны (инвентарь, docs/search/human-method.md):
# бонус реакций — к ударам звёздных реакций; конфликтующие (любовь/честь) тоже — это «дать всё».
EXTRA = {
    'odette': {'odette-burst-swans-dream': {'rb': 0.5}},                     # взрыв Одетты, 20 с
    '*': {'anastasya-burst-love-buff': {'rb': 0.3}},                         # благословение любви
}
A1_MAX_CD = 0.12 + 0.12 * 3 / 1  # a1 Анастасии: трое под печатью, один без


def possible(H):
    """Наибольший вклад каждого модификатора по персонажу (по всем ударам боя)."""
    p = collections.defaultdict(dict)
    for h in H:
        for k, v in h['parts'].items():
            cur = p[h['char']].setdefault(k, {})
            for st, x in v.items():
                cur[st] = max(cur.get(st, 0), x)
    for c in list(p):
        for k, v in EXTRA.get(c, {}).items():
            p[c].setdefault(k, v)
        for k, v in EXTRA['*'].items():
            p[c].setdefault(k, v)
        if 'anastasya-a1-buff' in p[c]:
            p[c]['anastasya-a1-buff'] = {'cd': A1_MAX_CD}
    return p


def give_all(h, p):
    """Статы удара, если ему даны все вклады его персонажа на наибольшем значении."""
    s = stats(h)
    for k, v in h['parts'].items():
        s = apply(h, s, k, v, -1)
    for k, v in p[h['char']].items():
        if 'rb' in v and not h['direct']:
            continue
        s = apply(h, s, k, v, 1)
    if h['tag'] == 35:
        s['stacks'] = 12
    return s


def report_all(H, tot):
    p = possible(H)
    by = collections.defaultdict(lambda: [0, 0.0, 0.0])
    for h in H:
        if h['reaction'] and not h['direct']:
            continue
        g = damage(h, give_all(h, p))
        r = by[(h['char'], h['abil'])]
        r[0] += 1
        r[1] += h['dmg']
        r[2] += max(g, h['dmg'])
    up = sum(r[2] for r in by.values()) - sum(r[1] for r in by.values())
    print(f'\n«дать всё» тем же ударам: урон больше на {up / tot * 100:.1f}%')
    for k, r in sorted(by.items(), key=lambda x: -(x[1][2] - x[1][1]))[:15]:
        print(f'  {k[0]:10} {k[1][:40]:40} n={r[0]:4} было {r[1] / tot * 100:5.1f}%  +{(r[2] - r[1]) / tot * 100:5.1f}%')
    return by


def report_missing(H, tot):
    """Что не дано: прибавка урона, если довести до наибольшего только этот вклад."""
    p = possible(H)
    miss = collections.Counter()
    for h in H:
        if h['reaction'] and not h['direct']:
            continue
        s0 = stats(h)
        for k, v in p[h['char']].items():
            if 'rb' in v and not h['direct']:
                continue
            have = h['parts'].get(k, {})
            s = apply(h, apply(h, s0, k, have, -1), k, v, 1)
            miss[k] += damage(h, s) - h['dmg']
        if h['tag'] == 35:
            s = dict(s0, stacks=12)
            miss['стаки поля до 12'] += damage(h, s) - h['dmg']
    print('\nне дано (прибавка, если довести до наибольшего только этот вклад; доля урона боя):')
    for k, v in miss.most_common():
        if v / tot > 0.001:
            print(f'  {k:34} {v / tot * 100:6.2f}%')


def a1_budget(H, tot, w=60):
    """a1 Анастасии — бюджет: у k под печатью и 4−k без печати каждый без печати получает
    0,12 + 0,12·k/(4−k) крит. урона, вместе — всегда 0,48. В окне в w кадров печати почти не
    меняются, так что бюджет делится между персонажами окна. Граница: в каждом окне весь бюджет —
    одному персонажу, лучшему для окна (персонаж под печатью не получает ничего). Честная граница —
    только w = 1: печати меняются в любой кадр, а окна шире требуют ограничений на смену печатей."""
    p = possible(H)
    win = collections.defaultdict(lambda: collections.Counter())
    real = 0.0
    for h in H:
        if h['reaction'] and not h['direct']:
            continue
        s0 = stats(h)
        have = h['parts'].get('anastasya-a1-buff', {})
        base = apply(h, s0, 'a', have, -1)
        win[h['f'] // w][h['char']] += damage(h, apply(h, base, 'a', {'cd': A1_MAX_CD}, 1)) - damage(h, base)
        real += h['dmg'] - damage(h, base)
    best = sum(max(c.values()) for c in win.values())
    every = sum(sum(c.values()) for c in win.values())
    print(f'\na1 крит. урон: дано {real / tot * 100:.2f}%; «всем по 0,48» {every / tot * 100:.2f}%; '
          f'бюджет 0,48 на окно {w} кадров {best / tot * 100:.2f}%')


if __name__ == '__main__':
    main()
