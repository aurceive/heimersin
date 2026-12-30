// What the fight timeline says about rounds that were played differently (crates/app/ui/timeline.js), without a browser:
// node tools/timeline_test.mjs
import {readFileSync} from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';

const [text, whyText] = ['timeline.js', 'why.js'].map(f => readFileSync(new URL('../crates/app/ui/' + f, import.meta.url), 'utf8'));
const pickFrom = (text, start) => { const at = text.indexOf('\n' + start); assert(at >= 0, start); return text.slice(at + 1).split(/\n(?=\S)(?!\})/)[0]; };
const pick = start => pickFrom(text, start), pickWhy = start => pickFrom(whyText, start);
const box = vm.createContext({T: (s, ...a) => s.replace(/\{(\d)\}/g, (_, i) => a[i]), character: k => ({name: k.toUpperCase()})});
vm.runInContext([...['const KEYS =', 'function keyName(', 'function roundSpans(', 'function roundGap(', 'function spanList('].map(pick), ...['function reasons(', 'const aboutHits =', 'function nextPick(', 'function bonusesOf('].map(pickWhy), 'this.x = {roundSpans, roundGap, spanList, reasons, aboutHits, nextPick, bonusesOf};'].join('\n'), box);
const {roundSpans, roundGap, spanList, reasons, aboutHits, nextPick, bonusesOf} = box.x, plain = x => JSON.parse(JSON.stringify(x));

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
// why: b's hit in the second round was set off by a's attack; another came from the switch to b, and one from nothing known
const long = fight('a E N N, b Q', 'a E, b N');
long.line.forEach((e, i) => { e.id = i + 1; });
long.line.push({f: 25, swap: 'b', id: 9});
long.ribbon = {chars: ['a', 'b'], abils: ['Cut', 'Rain'], hits: [[5, 0, 0, 100], [28, 1, 1, 300], [120, 1, 1, 50], [150, 0, 0, 7], [999, 0, 0, 1]],
  why: [[1, 'pyro', [], 0, [0], 5], [9, 'hydro', ['vaporize'], 0, [0, 1], 28], [3, 'hydro', [], 0, [], 40], [0, 'pyro', [], 0, [], 150], [1, 'pyro', [], 0, [], 999]], stats: [{atk: 1}], gives: [[0, {em: 30}], [2, {em: 50, cr: .1}]]};
const list = roundSpans(long), facts = reasons(long, list, [0, 100], 200);
assert.equal(facts.hits.length, 4);
assert.deepEqual(plain(facts.hits.map(x => [x.act, x.by?.swap ?? null, x.round])), [[0, null, 0], [-1, 'b', 0], [1, null, 1], [-1, null, 1]]);
assert.deepEqual(plain(aboutHits(facts, {kind: 'act', n: 1}).map(x => x.n)), [2]);
assert.deepEqual(plain(aboutHits(facts, {kind: 'bonus', n: 0}).map(x => x.n)), [0, 1]);
assert.deepEqual(plain(bonusesOf(facts.hits.slice(0, 2))), [{bonus: 0, share: 1, range: {em: [30, 30]}}, {bonus: 2, share: .75, range: {em: [50, 50], cr: [.1, .1]}}]);
// arrows: the next press in time, and the nearest one of another character
assert.deepEqual(plain(nextPick(facts, {kind: 'act', n: 1}, ['a', 'b'], 1, false)), {kind: 'act', n: 2});
assert.deepEqual(plain(nextPick(facts, {kind: 'act', n: 0}, ['a', 'b'], 1, true)), {kind: 'act', n: 2});
assert.equal(nextPick(facts, {kind: 'act', n: 0}, ['a', 'b'], -1, true), null);
assert.deepEqual(plain(nextPick(facts, {kind: 'hit', n: 2}, ['a', 'b'], -1, true)), {kind: 'hit', n: 3});
assert.equal(spanList([1, 3, 4, 5, 6]), '1, 3–6');
assert.equal(spanList([2, 3]), '2, 3');
console.log('ok');
