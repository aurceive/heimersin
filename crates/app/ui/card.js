'use strict';
// A character's build as a picture to show or send: drawn here on a canvas, after the build card of Stellar Optimizer
// (docs/interface.md). Loaded before base.js and uses its pieces when called.

const CARD = [1200, 620], TONES = ['#a09c96', '#a09c96', '#69a184', '#86e07c', '#35d6a0', '#35b6e6', '#d58bf2'], PAINT = {5: ['#8a6242', '#d79c4a'], 4: ['#5c5387', '#a87bc4'], 3: ['#4c5f80', '#4f9fb5'], 2: ['#465b55', '#5f9a80'], 1: ['#565b63', '#868c94']};
const drawnImage = src => new Promise(ok => { const i = new Image(); i.onload = () => ok(i); i.onerror = () => ok(null); i.src = src; });
const shotOf = (group, key) => meta.img?.[group]?.includes(key) ? drawnImage(`/img/${group}/${key}.webp`) : null;
/** An icon of the page in one color. */
async function paintedIcon(name, color) {
  let i;
  if (SHAPES[name]) { const s = icon(name); s.setAttribute('xmlns', SVG); s.setAttribute('width', 96); s.setAttribute('height', 96); s.setAttribute('color', color); return drawnImage('data:image/svg+xml,' + encodeURIComponent(s.outerHTML.replaceAll('class=', 'data-c=').replace('<svg', `<svg fill="${color}"`))); }
  if (!(i = await drawnImage(`/img/icons/${name}.webp`))) return null;
  const c = Object.assign(document.createElement('canvas'), {width: i.width, height: i.height}), g = c.getContext('2d');
  g.drawImage(i, 0, 0);
  g.globalCompositeOperation = 'source-in';
  g.fillStyle = color;
  g.fillRect(0, 0, c.width, c.height);
  return c;
}
/** `x` is a build of a model, `list` its real pieces if they are known, `team` what it does in a team: {name, keys, dps, share}. */
async function drawCard(x, list, inTeam) {
  const [W, H] = CARD, c = Object.assign(document.createElement('canvas'), {width: 2 * W, height: 2 * H}), g = c.getContext('2d'), k = inSquad(x.key), who = hero(x.key), v = buildStats(x), font = getComputedStyle(document.body).fontFamily, INK = '#ece5d8', DIM = '#b3aea5';
  g.scale(2, 2);
  g.textBaseline = 'middle';
  const css = n => getComputedStyle(document.documentElement).getPropertyValue(n), probe = h('i', {style: tint(x.key)});
  document.body.append(probe);
  const glow = document.documentElement.classList.contains('light') ? '#444' : getComputedStyle(probe).getPropertyValue('--c').trim() || css('--dim');
  probe.remove();
  const box = (a, b, w, hh, fill, r = 12) => { g.beginPath(); g.roundRect(a, b, w, hh, r); g.fillStyle = fill; g.fill(); };
  const text = (s, a, b, {size = 15, bold = 500, color = INK, right, center, max} = {}) => { s = String(s); g.font = `${bold} ${size}px ${font}`; g.fillStyle = color; g.textAlign = right ? 'right' : center ? 'center' : 'left'; if (max && g.measureText(s).width > max) { while (s && g.measureText(s + '…').width > max) s = s.slice(0, -1); s = s.trimEnd() + '…'; } g.fillText(s, a, b); return g.measureText(s).width; };
  const image = (i, a, b, w, hh = w, r = 0, cover) => { if (!i) return; g.save(); if (r) { g.beginPath(); g.roundRect(a, b, w, hh, r); g.clip(); } const z = (cover ? Math.max : Math.min)(w / i.width, hh / i.height), iw = i.width * z, ih = i.height * z; g.drawImage(i, a + (w - iw) / 2, b + (hh - ih) / 2, iw, ih); g.restore(); };
  const rare = (n, a, b, w, hh, r = 10) => { const p = g.createLinearGradient(a, b, a + w * .4, b + hh); PAINT[n].forEach((t, i) => p.addColorStop(i, t)); box(a, b, w, hh, p, r); };
  const statOf = (key, a, b, size, color) => paintedIcon(STAT_ICON[key] || key.replace('%', ''), color).then(i => image(i, a, b - size / 2, size));
  // the background
  box(0, 0, W, H, '#111114', 0);
  g.save(); g.globalAlpha = .34; image(await shotOf('cards', twinKey(k)), 0, 0, W, H, 0, true); g.restore();
  const shade = g.createLinearGradient(0, 0, W, 0); shade.addColorStop(0, '#0008'); shade.addColorStop(1, '#000b'); box(0, 0, W, H, shade, 0);
  // the character
  rare(who.rarity || 5, 28, 28, 168, 168, 18);
  image(await shotOf('heroes', twinKey(x.key)), 28, 28, 168, 168, 18, true);
  text(who.name + twin(x.key), 216, 56, {size: 32, bold: 700, max: 250});
  box(216, 82, 84, 28, '#000a', 14); text(`${T('Lv.')} ${(x.level || [90])[0]}`, 258, 97, {bold: 650, center: true});
  box(308, 82, 50, 28, x.cons ? glow : '#000a', 14); text(T('C{0}', x.cons), 333, 97, {bold: 700, center: true, color: x.cons ? '#111' : INK});
  const talents = ['auto', 'skill', 'burst'];
  for (const [i, t] of talents.entries()) { const a = 216 + i * 76; box(a, 124, 68, 72, '#0009'); image(t === 'auto' ? await paintedIcon(who.weapon, INK) : await shotOf('talents', `${k}_${t}`) || await paintedIcon('star', INK), a + 18, 129, 32); text(x.talents[i], a + 34, 180, {size: 17, bold: 700, center: true}); }
  // the weapon
  const arm = {key: x.weapon, level: x.arm?.[0] ?? 90, ascension: x.arm ? CAPS.indexOf(x.arm[1]) : 6, refinement: x.refine};
  box(28, 212, 416, 104, '#0009', 14); rare(arms[x.weapon]?.rarity || 3, 38, 222, 84, 84); image(await shotOf('weapons', x.weapon), 38, 222, 84, 84, 10);
  if (x.weapon) { text(weapon(x.weapon).name, 138, 240, {size: 18, bold: 650, max: 296}); text(`R${x.refine} · ${T('Lv.')} ${levelOf(arm).join('/')}`, 138, 265, {color: DIM}); } else text(T('not selected'), 138, 264, {color: DIM});
  let at = 138;
  for (const s of x.weapon ? armStats(arm).filter(Boolean) : []) { await statOf(GOOD_STAT[s[0]], at, 291, 17, INK); at += 24 + text(figure(...s), at + 23, 291, {bold: 650, size: 16}) + 18; }
  // the stats
  const lines = v ? sheetOf(v) : [];
  box(28, 332, 416, 214, '#0009', 14);
  for (const [i, s] of lines.slice(0, 14).entries()) { const two = lines.length > 7, col = two ? i % 2 : 0, row = two ? Math.floor(i / 2) : i, w = two ? 200 : 392, a = 42 + col * 200, step = two ? 200 / Math.ceil(lines.length / 2) : 200 / lines.length, b = 339 + step * (row + .5); await statOf(GOOD_STAT[s], a, b, 17, DIM); text(statName(s), a + 25, b, {color: DIM, max: w - 105}); text(figure(s, v[s] || 0), a + w - 12, b, {right: true, bold: 650, size: 16}); }
  // the artifacts
  const main = {flower: 'hp', plume: 'atk', sands: x.sands, goblet: x.goblet, circlet: x.circlet};
  for (const [i, s] of Object.keys(SLOT).entries()) {
    const a = 460 + i * 144, w = 136, y = list?.find(z => z.slotKey === s), suit = y ? low(y.setKey) : suitOf(x, s), m = y ? y.mainStatKey : GOOD_OF[main[s]];
    box(a, 28, w, 388, '#0009', 14);
    if (suit) rare(y?.rarity || 5, a + 8, 36, w - 16, 120); else box(a + 8, 36, w - 16, 120, '#0006', 10);
    image(suit && (await shotOf('sets', `${suit}_${s}`) || await shotOf('sets', `${suit}_circlet`)) || await paintedIcon(s, DIM), a + 18 + (suit ? 0 : 20), 41 + (suit ? 0 : 25), suit ? 100 : 60);
    if (y) { box(a + 13, 41, 40, 22, TONES[Math.max(1, Math.min(6, Math.floor(1 + y.level / 4)))], 11); text('+' + y.level, a + 33, 53, {size: 13, bold: 700, center: true, color: '#111'}); }
    if (m && (y || !x.own)) { await statOf(GOOD_STAT[m], a + 12, 178, 18, INK); text(figure(m, y ? mainValue(y) : mainValue({mainStatKey: m, rarity: 5, level: 20})), a + 36, 178, {size: 20, bold: 700}); }
    if (y) {
      const rolls = rollsOf(y);
      for (const [n, z] of y.substats.filter(z => z.key).entries()) { const b = 216 + n * 34, q = rolls.find(r => r.key === z.key), tint = TONES[Math.max(1, Math.min(6, q?.rolls.length || 1))]; await statOf(GOOD_STAT[z.key], a + 12, b, 16, tint); text(figure(z.key, z.value), a + 35, b, {size: 16, bold: 600, color: tint}); text('×' + (q?.rolls.length || 1), a + w - 12, b, {size: 12, color: DIM, right: true}); }
      text('CV ' + point(critOf(y).toFixed(1)), a + 12, 364, {size: 14, bold: 650}); text(percent(worth(y)), a + w - 12, 364, {size: 14, bold: 650, right: true, color: TONES[Math.max(1, Math.min(6, Math.floor(worth(y) / .9 - 4)))]});
    }
    text(T(SLOT[s]), a + w / 2, 394, {size: 13, color: DIM, center: true});
  }
  // the sets, and the rolls of a standard build
  box(460, 432, 712, 114, '#0009', 14);
  for (const [i, p] of (x.sets || []).entries()) { const a = 474 + i * 350; image(await shotOf('sets', p.key + '_flower') || await shotOf('sets', p.key + '_circlet'), a, 442, 38); text(`${p.count}×`, a + 48, 462, {bold: 700, size: 17}); text(setName(p.key), a + 78, 462, {size: 16, bold: 600, max: x.sets.length > 1 ? 258 : 610}); }
  if (!x.sets?.length) text(T('no set'), 474, 462, {color: DIM});
  if (!x.own) { let a = text(T('Free rolls') + ':', 474, 514, {color: DIM}) + 486; for (const [i, s] of meta.subs.entries()) if (x.free[i]) { await statOf(s, a, 514, 16, INK); a += 22 + text(`+${x.free[i]}${s.endsWith('%') ? '%' : ''}`, a + 21, 514, {bold: 650}) + 16; } }
  else if (list) { text(`CV ${point(list.reduce((a, y) => a + critOf(y), 0).toFixed(1))}`, 474, 514, {size: 17, bold: 700}); text(`${T('Roll value')}: ${percent(list.reduce((a, y) => a + worth(y), 0))}`, 600, 514, {size: 15, color: DIM}); } else text(T('Real artifacts'), 474, 514, {color: DIM});
  // the team
  if (inTeam) {
    for (const [i, y] of inTeam.keys.entries()) { const a = 28 + i * 44; rare(hero(y).rarity || 5, a, 562, 38, 38, 19); image(await shotOf('heroes', twinKey(y)), a, 562, 38, 38, 19, true); }
    const a = 40 + inTeam.keys.length * 44; text(inTeam.name, a, 581, {size: 16, bold: 600, max: 420});
    if (inTeam.dps) { const w = text('DPS', 1172, 581, {size: 15, color: DIM, right: true}); const n = text(int(inTeam.dps * inTeam.share), 1164 - w, 581, {size: 26, bold: 750, right: true}); text(T('{0} of the team', pct(inTeam.share)) + ' ·', 1152 - w - n, 581, {color: DIM, right: true}); }
  }
  return c;
}
/** The window with the picture. */
async function cardDialog(x, list, inTeam) {
  const place = h('div', {class: 'card-shot'}, h('div', {class: 'wait'}, T('Drawing the picture…'))), name = hero(x.key).name, blob = c => new Promise((ok, no) => c.toBlob(b => b ? ok(b) : no(new Error(T('This browser could not make the picture.'))), 'image/png'));
  let c;
  const need = f => guard(async () => { if (c) await f(await blob(c)); });
  dialog(dialogHead(T('Build card: {0}', name)), place, h('div', {class: 'row'}, act('copy', T('Copy the picture'), need(async b => { await navigator.clipboard.write([new ClipboardItem({'image/png': b})]); say(T('The picture is copied.')); }), 'main'), act('download', T('Download PNG'), need(b => saveFile(b, hero(x.key).en.replace(/[^\w]+/g, '-') + '.png')))));
  $('dialog').classList.add('wide-dialog');
  c = await drawCard(x, list, inTeam);
  c.setAttribute('role', 'img');
  c.setAttribute('aria-label', T('Build card: {0}', name));
  place.replaceChildren(c);
}
/** The build of the open team, with its damage once it is calculated. */
const teamCardOf = x => guard(() => { const r = fresh(ed) && ed.result, d = r?.detail; return cardDialog(clone(x), piecesOf(x)?.list, {name: nameOf(ed), keys: ed.model.heroes.map(y => y.key), dps: d && 2 * r.whole >= r.each.length ? r.mean : 0, share: d?.heroes[x.key] || 0}); })();
/** What the character wears in the inventory. */
const mineCardOf = k => guard(() => {
  const c = mineHero(k), worn = wornBy('artifacts', k), w = wornBy('weapons', k)[0], n = {};
  for (const y of worn) n[low(y.setKey)] = (n[low(y.setKey)] || 0) + 1;
  const x = {key: k, cons: c.constellation, talents: ['auto', 'skill', 'burst'].map(t => c.talent[t]), level: levelOf(c), weapon: w ? low(w.key) : '', refine: w?.refinement || 1, arm: w ? levelOf(w) : [1, 20], sets: Object.entries(n).filter(([, n]) => n > 1).map(([key, n]) => ({key, count: n > 3 ? 4 : 2})), own: sumOf(worn), free: []};
  return cardDialog(x, worn, null);
})();
