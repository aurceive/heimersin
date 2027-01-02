// The files of the site without a server, from the built module: tools/site.sh runs this.
import {cpSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {dirname, join} from 'node:path';
import {fileURLToPath} from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..'), at = (...p) => join(root, ...p), out = (...p) => at('target/site', ...p);
const wasm = readFileSync(at('target/wasm32-unknown-unknown/release/web.wasm'));
const engine = createRequire(import.meta.url)(at('crates/web/page/engine.js'));

rmSync(out(), {recursive: true, force: true});
mkdirSync(out('data/team'), {recursive: true});
mkdirSync(out('data/trials'));
for (const f of ['old.js', 'base.js', 'base.css', 'count.js', 'history.js', 'edit.js', 'rotation.js', 'stellar.js', 'ink.js', 'asks.js', 'typein.js', 'guide.js', 'drag.js', 'desk.js', 'line.js', 'runs.js', 'answers.js', 'builds.js', 'share.js', 'improve.js', 'card.js', 'rank.js', 'trials.js', 'ids.js', 'released.js', 'enka.js', 'fight.js', 'link.js', 'why.js', 'timeline.js', 'search.js', 'strongest.js', 'pick.js', 'mine.js', 'linked.js', 'lists.js', 'gear.js', 'team.js', 'icons.js', 'stats.js', 'i18n.js', 'site.js', 'icon.svg', 'img']) cpSync(at('crates/app/ui', f), out(f), {recursive: true});
for (const f of ['engine.js', 'worker.js']) cpSync(at('crates/web/page', f), out(f));
writeFileSync(out('engine.wasm'), wasm);

// the same page as the app's; site.js answers instead of the server
const page = readFileSync(at('crates/app/ui/index.html'), 'utf8'), mark = '<script src="/base.js">';
if (!page.includes(mark)) throw new Error('index.html does not load /base.js: there is nowhere to put site.js');
writeFileSync(out('index.html'), page.replace(mark, '<script src="/site.js"></script>\n' + mark));

const ask = await engine(wasm, () => 0), json = (f, v) => writeFileSync(out('data', f), JSON.stringify(v));
const {meta, teams, team} = ask({site: JSON.parse(readFileSync(at('base/base.json'), 'utf8'))});
const pictures = group => readdirSync(out('img', group)).filter(f => f.endsWith('.webp')).map(f => f.slice(0, -5)).sort();
json('meta.json', {...meta, img: {characters: pictures('characters'), cards: pictures('cards'), weapons: pictures('weapons'), sets: pictures('sets'), talents: pictures('talents')}});
json('teams.json', teams);
for (const [id, v] of Object.entries(team)) json(`team/${id}.json`, v);
// what the Base has tried outside its conditions, loaded only where it is shown
const [trials, pulls, raises] = ['trials', 'pulls', 'raises'].map(f => JSON.parse(readFileSync(at(`base/${f}.json`), 'utf8')));
for (const id of Object.keys(team)) json(`trials/${id}.json`, (t => t ? {...t, pulls: pulls.find(p => p.team === id), raises: raises.find(p => p.team === id)} : null)(trials.find(t => t.team === id)));

// pictures rarely change; everything else is checked for a new version on every visit, Cloudflare's default
writeFileSync(out('_headers'), '/*\n  X-Content-Type-Options: nosniff\n/img/*\n  Cache-Control: public, max-age=86400\n');
console.log(`target/site: ${teams.length} teams, module ${(wasm.length / 1e6).toFixed(1)} MB`);
