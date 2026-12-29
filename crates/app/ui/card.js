'use strict';
// A character's build or a whole team as a picture to show or send: drawn here on a canvas, after the build card and the team card of Stellar Optimizer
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
/** A canvas of W by H at double size and the ways to draw on it. */
function easel(W, H) {
  const c = Object.assign(document.createElement('canvas'), {width: 2 * W, height: 2 * H}), g = c.getContext('2d'), font = getComputedStyle(document.body).fontFamily, INK = '#ece5d8', DIM = '#b3aea5';
  g.scale(2, 2);
  g.textBaseline = 'middle';
  const box = (a, b, w, hh, fill, r = 12) => { g.beginPath(); g.roundRect(a, b, w, hh, r); g.fillStyle = fill; g.fill(); };
  const text = (s, a, b, {size = 15, bold = 500, color = INK, right, center, max} = {}) => { s = String(s); g.font = `${bold} ${size}px ${font}`; g.fillStyle = color; g.textAlign = right ? 'right' : center ? 'center' : 'left'; if (max && g.measureText(s).width > max) { while (s && g.measureText(s + '…').width > max) s = s.slice(0, -1); s = s.trimEnd() + '…'; } g.fillText(s, a, b); return g.measureText(s).width; };
  const image = (i, a, b, w, hh = w, r = 0, cover) => { if (!i) return; g.save(); if (r) { g.beginPath(); g.roundRect(a, b, w, hh, r); g.clip(); } const z = (cover ? Math.max : Math.min)(w / i.width, hh / i.height), iw = i.width * z, ih = i.height * z; g.drawImage(i, a + (w - iw) / 2, b + (hh - ih) / 2, iw, ih); g.restore(); };
  const rare = (n, a, b, w, hh, r = 10) => { const p = g.createLinearGradient(a, b, a + w * .4, b + hh); PAINT[n].forEach((t, i) => p.addColorStop(i, t)); box(a, b, w, hh, p, r); };
  const statOf = (key, a, b, size, color) => paintedIcon(STAT_ICON[key] || key.replace('%', ''), color).then(i => image(i, a, b - size / 2, size));
  return {c, g, INK, DIM, box, text, image, rare, statOf};
}
/** The color of a character's element: a picture is dark in both themes. */
function glowOf(k) {
  const probe = h('i', {style: `color-scheme:dark;color:var(--${character(k).element})`});
  document.body.append(probe);
  const v = getComputedStyle(probe).color;
  probe.remove();
  return v;
}
/** `x` is a build of a model, `list` its real pieces if they are known, `team` what it does in a team: {name, keys, dps, share}. */
async function drawCard(x, list, inTeam) {
  const [W, H] = CARD, {c, g, INK, DIM, box, text, image, rare, statOf} = easel(W, H), k = teamKey(x.key), who = character(x.key), v = buildStats(x), glow = glowOf(x.key);
  // the background
  box(0, 0, W, H, '#111114', 0);
  g.save(); g.globalAlpha = .34; image(await shotOf('cards', twinKey(k)), 0, 0, W, H, 0, true); g.restore();
  const shade = g.createLinearGradient(0, 0, W, 0); shade.addColorStop(0, '#0008'); shade.addColorStop(1, '#000b'); box(0, 0, W, H, shade, 0);
  // the character
  rare(who.rarity || 5, 28, 28, 168, 168, 18);
  image(await shotOf('characters', twinKey(x.key)), 28, 28, 168, 168, 18, true);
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
    for (const [i, y] of inTeam.keys.entries()) { const a = 28 + i * 44; rare(character(y).rarity || 5, a, 562, 38, 38, 19); image(await shotOf('characters', twinKey(y)), a, 562, 38, 38, 19, true); }
    const a = 40 + inTeam.keys.length * 44; text(inTeam.name, a, 581, {size: 16, bold: 600, max: 420});
    if (inTeam.dps) { const w = text('DPS', 1172, 581, {size: 15, color: DIM, right: true}); const n = text(int(inTeam.dps * inTeam.share), 1164 - w, 581, {size: 26, bold: 750, right: true}); text(T('{0} of the team', pct(inTeam.share)) + ' ·', 1152 - w - n, 581, {color: DIM, right: true}); }
  }
  return c;
}
/** The whole team in one picture: what each wears, what it adds and a round of the rotation. `list` is [{x, pieces, share}]. */
async function drawTeamCard(m, name, list, dps) {
  const W = 1600, PAD = 24, GAP = 14, wide = (W - 2 * PAD - (list.length - 1) * GAP) / list.length, written = m.rounds[1] || m.rounds[0] || '', round = plain(written) ? turns(written).filter(t => t.who) : [];
  // the round is laid out first: its lines make the height
  const ruler = document.createElement('canvas').getContext('2d');
  ruler.font = `650 14px ${getComputedStyle(document.body).fontFamily}`;
  const chips = [];
  let cx = PAD, cy = 0;
  for (const t of round) {
    const signs = t.acts.map(a => sign(a)[0]), w = 44 + signs.reduce((n, s) => n + ruler.measureText(s).width + 12, 0);
    if (cx > PAD && cx + w > W - PAD) { cx = PAD; cy += 44; }
    chips.push({t, signs, w, x: cx, y: cy});
    cx += w + 8;
  }
  const TOP = 92, BODY = 560, H = TOP + BODY + 16 + (chips.length ? cy + 52 : 0) + 20, {c, g, INK, DIM, box, text, image, rare, statOf} = easel(W, H);
  box(0, 0, W, H, '#111114', 0);
  text(name, PAD, 46, {size: 32, bold: 700, max: 1050});
  if (dps) { const w = text('DPS', W - PAD, 48, {size: 18, color: DIM, right: true}); text(int(dps), W - PAD - w - 10, 46, {size: 38, bold: 750, right: true}); }
  for (const [n, {x, pieces, share}] of list.entries()) {
    const a = PAD + n * (wide + GAP), k = teamKey(x.key), glow = glowOf(x.key), v = buildStats(x), arm = {key: x.weapon, level: x.arm?.[0] ?? 90, ascension: x.arm ? CAPS.indexOf(x.arm[1]) : 6, refinement: x.refine}, inner = a + 14, room = wide - 28;
    g.save(); g.beginPath(); g.roundRect(a, TOP, wide, BODY, 16); g.clip();
    box(a, TOP, wide, BODY, '#1b1b1f', 0);
    g.globalAlpha = .55; image(await shotOf('cards', twinKey(k)), a, TOP, wide, 176, 1, true); g.globalAlpha = 1;
    const fade = g.createLinearGradient(0, TOP, 0, TOP + 176); fade.addColorStop(0, '#1b1b1f22'); fade.addColorStop(1, '#1b1b1f'); box(a, TOP, wide, 177, fade, 0);
    g.restore();
    box(a, TOP, wide, 4, glow, 2);
    // who it is
    image(await shotOf('characters', twinKey(x.key)), inner, TOP + 18, 84, 84, 14, true);
    text(character(x.key).name + twin(x.key), inner + 98, TOP + 38, {size: 22, bold: 700, max: room - 98});
    box(inner + 98, TOP + 60, 66, 26, '#000a', 13); text(`${T('Lv.')} ${(x.level || [90])[0]}`, inner + 131, TOP + 74, {size: 14, bold: 650, center: true});
    box(inner + 170, TOP + 60, 44, 26, x.cons ? glow : '#000a', 13); text(T('C{0}', x.cons), inner + 192, TOP + 74, {size: 14, bold: 700, center: true, color: x.cons ? '#111' : INK});
    text(x.talents.join(' · '), inner + 224, TOP + 74, {size: 14, bold: 600, color: DIM, max: room - 224});
    if (share) { box(inner, TOP + 114, room, 6, '#fff2', 3); box(inner, TOP + 114, Math.max(4, room * share), 6, glow, 3); text(int(dps * share), inner, TOP + 136, {size: 15, bold: 700}); text(pct(share), a + wide - 14, TOP + 136, {size: 14, color: DIM, right: true}); }
    // the weapon
    box(inner, TOP + 156, room, 68, '#0007', 12);
    rare(arms[x.weapon]?.rarity || 3, inner + 7, TOP + 163, 54, 54, 9); image(await shotOf('weapons', x.weapon), inner + 7, TOP + 163, 54, 54, 9);
    text(x.weapon ? weapon(x.weapon).name : T('not selected'), inner + 72, TOP + 178, {size: 16, bold: 650, max: room - 82});
    if (x.weapon) text(`R${x.refine} · ${T('Lv.')} ${levelOf(arm).join('/')}`, inner + 72, TOP + 202, {size: 14, color: DIM});
    // the artifacts
    const main = {flower: 'hp', plume: 'atk', sands: x.sands, goblet: x.goblet, circlet: x.circlet}, tile = Math.min(62, (room - 4 * 6) / 5), stepX = (room - tile) / 4;
    for (const [i, s] of Object.keys(SLOT).entries()) {
      const b = inner + i * stepX, y = pieces?.find(z => z.slotKey === s), suit = y ? low(y.setKey) : suitOf(x, s), stats = y ? y.mainStatKey : GOOD_OF[main[s]];
      if (suit) rare(y?.rarity || 5, b, TOP + 236, tile, tile, 9); else box(b, TOP + 236, tile, tile, '#0007', 9);
      image(suit && (await shotOf('sets', `${suit}_${s}`) || await shotOf('sets', `${suit}_circlet`)) || await paintedIcon(s, DIM), b + (suit ? 2 : 14), TOP + 236 + (suit ? 2 : 14), tile - (suit ? 4 : 28));
      if (stats && (y || !x.own)) { box(b + tile - 22, TOP + 236 + tile - 22, 22, 22, '#000c', 7); await statOf(GOOD_STAT[stats], b + tile - 19, TOP + 236 + tile - 11, 16, INK); }
    }
    const suits2 = x.sets || [];
    for (const [i, p] of suits2.slice(0, 2).entries()) text(`${p.count}× ${setName(p.key)}`, inner, TOP + 318 + i * 20, {size: 14, color: DIM, max: room});
    if (!suits2.length) text(T('no set'), inner, TOP + 318, {size: 14, color: DIM});
    // the stats
    const lines = (v ? sheetOf(v) : []).slice(0, 8), step = 200 / Math.max(6, lines.length);
    for (const [i, s] of lines.entries()) { const b = TOP + 356 + step * (i + .5); if (i % 2 === 0) box(inner - 6, b - step / 2, room + 12, step, '#ffffff08', 6); await statOf(GOOD_STAT[s], inner, b, 16, DIM); text(statName(s), inner + 26, b, {size: 14, color: DIM, max: room - 110}); text(figure(s, v[s] || 0), a + wide - 14, b, {size: 15, bold: 650, right: true}); }
  }
  const low0 = TOP + BODY + 16;
  for (const {t, signs, w, x, y} of chips) {
    const b = low0 + y, glow = glowOf(t.who);
    box(x, b, w, 36, '#1f1f24', 18); g.strokeStyle = glow; g.lineWidth = 1.5; g.beginPath(); g.roundRect(x, b, w, 36, 18); g.stroke();
    image(await shotOf('characters', twinKey(teamKey(t.who))), x + 3, b + 3, 30, 30, 15, true);
    let p = x + 42;
    for (const s of signs) p += text(s, p, b + 19, {size: 14, bold: 650}) + 12;
  }
  return c;
}
/** The window with a picture that `draw` makes. */
async function cardDialog(title, file, draw) {
  const place = h('div', {class: 'card-shot'}, h('div', {class: 'wait'}, T('Drawing the picture…'))), blob = c => new Promise((ok, no) => c.toBlob(b => b ? ok(b) : no(new Error(T('This browser could not make the picture.'))), 'image/png'));
  let c;
  const need = f => guard(async () => { if (c) await f(await blob(c)); });
  dialog(dialogHead(title), place, h('div', {class: 'row'}, act('copy', T('Copy the picture'), need(async b => { await navigator.clipboard.write([new ClipboardItem({'image/png': b})]); say(T('The picture is copied.')); }), 'main'), act('download', T('Download PNG'), need(b => saveFile(b, file.replace(/[^\w]+/g, '-') + '.png')))));
  $('dialog').classList.add('wide-dialog');
  c = await draw();
  c.setAttribute('role', 'img');
  c.setAttribute('aria-label', title);
  place.replaceChildren(c);
}
const buildCard = (x, list, inTeam) => cardDialog(T('Build card: {0}', character(x.key).name), character(x.key).en, () => drawCard(x, list, inTeam));
/** The damage of the open team once it is calculated: {dps, shares}. */
const damageNow = () => { const r = fresh(ed) && ed.result, d = r?.detail; return {dps: d && 2 * r.whole >= r.each.length ? r.mean : 0, shares: d?.characters || {}}; };
const wholeTeamCard = () => guard(() => { const m = clone(ed.model), name = nameOf(ed), {dps, shares} = damageNow(); return cardDialog(T('Team card: {0}', name), m.characters.map(x => character(x.key).en).join('-'), () => drawTeamCard(m, name, m.characters.map(x => ({x, pieces: piecesOf(x)?.list, share: dps ? shares[x.key] || 0 : 0})), dps)); })();
/** The build of the open team, with its damage once it is calculated. */
const teamCardOf = x => guard(() => { const {dps, shares} = damageNow(); return buildCard(clone(x), piecesOf(x)?.list, {name: nameOf(ed), keys: ed.model.characters.map(y => y.key), dps, share: shares[x.key] || 0}); })();
/** What the character wears in the inventory. */
const mineCardOf = k => guard(() => {
  const c = mineCharacter(k), worn = wornBy('artifacts', k), w = wornBy('weapons', k)[0], n = {};
  for (const y of worn) n[low(y.setKey)] = (n[low(y.setKey)] || 0) + 1;
  const x = {key: k, cons: c.constellation, talents: ['auto', 'skill', 'burst'].map(t => c.talent[t]), level: levelOf(c), weapon: w ? low(w.key) : '', refine: w?.refinement || 1, arm: w ? levelOf(w) : [1, 20], sets: Object.entries(n).filter(([, n]) => n > 1).map(([key, n]) => ({key, count: n > 3 ? 4 : 2})), own: sumOf(worn), free: []};
  return buildCard(x, worn, null);
})();
