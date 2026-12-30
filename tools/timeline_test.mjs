// What the fight timeline says about rounds that were played differently (crates/app/ui/timeline.js), without a browser:
// node tools/timeline_test.mjs
import {readFileSync} from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';

const text = readFileSync(new URL('../crates/app/ui/timeline.js', import.meta.url), 'utf8');
const pick = start => { const at = text.indexOf('\n' + start); assert(at >= 0, start); return text.slice(at + 1).split(/\n(?=\S)(?!\})/)[0]; };
const box = vm.createContext({T: (s, ...a) => s.replace(/\{(\d)\}/g, (_, i) => a[i]), character: k => ({name: k.toUpperCase()})});
vm.runInContext([...['const KEYS =', 'function keyName(', 'function roundSpans(', 'function roundGap(', 'function spanList('].map(pick), 'this.x = {roundSpans, roundGap, spanList};'].join('\n'), box);
const {roundSpans, roundGap, spanList} = box.x, plain = x => JSON.parse(JSON.stringify(x));

// rounds of 100 frames: 'a E Q, b N' is who presses what
const KEY = {E: {action: 'skill'}, H: {action: 'skill', params: {hold: 1}}, Q: {action: 'burst'}, N: {action: 'attack'}, D: {action: 'dash'}};
const fight = (...rounds) => ({closed: rounds.slice(1).map((_, i) => (i + 1) * 100), end: rounds.length * 100, line: rounds.flatMap((r, i) => r.split(', ').flatMap(t => { const [char, ...keys] = t.split(' '); return keys.map(k => ({char, ...KEY[k]})); }).map((e, j) => ({...e, f: i * 100 + j * 10})))});
const gap = (a, b) => { const [x, y] = roundSpans(fight(a, b)); return plain(roundGap(x, y)); };

assert.deepEqual(gap('a E Q, b N', 'a E Q, b N'), []);
// attacks and dashes are not compared
assert.deepEqual(gap('a E, b N N D', 'a E, b N'), []);
assert.deepEqual(gap('a E Q', 'a E'), ['A bursts']);
assert.deepEqual(gap('a E, b Q', 'a E Q, b Q'), ['A does not burst']);
assert.deepEqual(gap('a E Q', 'a Q'), ['A uses a skill']);
assert.deepEqual(gap('a E E E', 'a E E'), ['A: skills 3, not 2']);
assert.deepEqual(gap('a H', 'a E'), ['A: E↓, not E']);
assert.deepEqual(gap('a Q E', 'a E Q'), ['skills and bursts in another order']);
// attacks in a row are one block, and a round ends its last block
const [one, two] = roundSpans(fight('a N N N', 'a E'));
assert.deepEqual(plain(one.acts.map(x => [x.t, x.n, x.a, x.b])), [['N', 3, 0, 100]]);
assert.equal(two.len, 100);
assert.equal(spanList([1, 3, 4, 5, 6]), '1, 3–6');
assert.equal(spanList([2, 3]), '2, 3');
console.log('ok');
