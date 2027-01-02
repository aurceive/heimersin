'use strict';
// The site without a server (docs/site.md): the addresses of `api.rs` answered in the browser. Shared data is ready-made
// JSON (tools/site.mjs), fights are played by the module, and the user's own data stays in localStorage.
// Loaded before base.js, and only on the site.

let about; // the reference with the engine's name and version, once loaded

async function ready(file) {
  let r;
  try { r = await fetch(file); } catch { /* no connection */ }
  if (!r?.ok) throw new Error('The site is not responding. Check the connection and reload the page.');
  return r.json();
}
const kept = key => { try { return modern(JSON.parse(localStorage.getItem(key))) || []; } catch { return []; } };
function keep(key, v) {
  if (!putLocal(key, JSON.stringify(v))) throw new Error('This browser has no space left for saved data');
}
/** This browser's calculations of one rotation. Those by another version of the engine or of
    the game are not comparable and are left out; the ones that do not name the game are from 7.3. */
const calcsOf = id => kept('calcs:' + id).filter(c => c.engine === about.engine && c.version === about.version && (c.game || '7.3') === about.game);

/** The team list with this browser's calculations: they may beat the best numbers of the Base. */
async function teamIndex() {
  const [list] = await Promise.all([ready('/data/teams.json'), reference()]);
  const mine = Object.keys(localStorage).filter(k => k.startsWith('calcs:')).flatMap(k => calcsOf(k.slice(6)));
  for (const c of mine.filter(c => 2 * c.whole >= c.rolls)) {
    const s = list.find(s => s.id === c.team);
    if (!s) continue;
    const same = s.best.find(b => b.energy === c.energy && levelKey(b.level) === levelKey(c.level));
    if (!same) s.best.push({energy: c.energy, level: c.level, mean: c.mean, gear: c.characters});
    else if (c.mean > same.mean) Object.assign(same, {mean: c.mean, gear: c.characters});
    s.best.sort((a, b) => b.mean - a.mean);
  }
  return list.sort((a, b) => (b.best[0]?.mean || 0) - (a.best[0]?.mean || 0));
}
const reference = async () => about ||= await ready('/data/meta.json');

async function teamData(id) {
  const [d] = await Promise.all([ready(`/data/team/${id}.json`), reference()]);
  for (const r of d.rotations) for (const c of calcsOf(r.id)) if (!d.calcs.some(x => x.id === c.id)) d.calcs.push(c);
  return d;
}

/** The same questions and answers as the local server's. */
async function answer(path, body) {
  const [name, arg = ''] = path.split('?');
  switch (name) {
    case '/api/meta': return reference();
    case '/api/teams': return teamIndex();
    case '/api/team': return teamData(new URLSearchParams(arg).get('id'));
    case '/api/trials': return ready(`/data/trials/${new URLSearchParams(arg).get('id')}.json`);
    case '/api/variants': return {items: kept('own'), bad: []};
    // an endless loop in a rotation would hold the worker forever
    case '/api/eval': return engineAsk({eval: body}, 60);
    case '/api/parse': return engineAsk({parse: body.text}, 60);
    case '/api/text': return engineAsk({text: body});
    case '/api/calc': {
      const v = calcsOf(body.rotation), fresh = !v.some(c => c.id === body.id);
      // the team is kept too: the team list is built without loading every team
      if (fresh) keep('calcs:' + body.rotation, [...v, {...body, team: teamId(body.characters.map(x => x.key))}]);
      return {new: fresh};
    }
    case '/api/save': {
      const {name, model, rating} = body, id = body.id || `mine:v${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
      const x = {id, name, mine: true, characters: model.characters.map(h => h.key), dry: model.dry, rating, time: Math.floor(Date.now() / 1000), model};
      keep('own', [x, ...kept('own').filter(y => y.id !== id)]);
      return {id};
    }
    case '/api/remove': keep('own', kept('own').filter(y => y.id !== body.id)); return {};
    default: throw new Error('Not available on the site');
  }
}
