// What the fight timeline says about rounds that were played differently (crates/app/ui/timeline.js), without a browser:
// node tools/timeline_test.mjs
import {readFileSync} from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';

const [text, whyText, linkText, stellarText, rotationText] = ['timeline.js', 'why.js', 'link.js', 'stellar.js', 'rotation.js'].map(f => readFileSync(new URL('../crates/app/ui/' + f, import.meta.url), 'utf8'));
const pickFrom = (text, start) => { const at = text.indexOf('\n' + start); assert(at >= 0, start); return text.slice(at + 1).split(/\n(?=\S)(?!\})/)[0]; };
const pick = start => pickFrom(text, start), pickWhy = start => pickFrom(whyText, start);
const box = vm.createContext({T: (s, ...a) => s.replace(/\{(\d)\}/g, (_, i) => a[i]), character: k => ({name: k.toUpperCase()})});
vm.runInContext([...['const KEYS =', 'const GAP =', 'const freeAt =', 'function waitsOf(', 'const lostBy =', 'function keyName(', 'function roundSpans(', 'function roundGap(', 'function spanList('].map(pick), ...['function reasons(', 'const findKeys =', 'const STRONGER =', 'function findable(', 'const aboutHits =', 'function nextPick(', 'function bonusesOf('].map(pickWhy), 'this.x = {findable, waitsOf, lostBy, roundSpans, roundGap, spanList, reasons, aboutHits, nextPick, bonusesOf};'].join('\n'), box);
const {findable, waitsOf, lostBy, roundSpans, roundGap, spanList, reasons, aboutHits, nextPick, bonusesOf} = box.x, plain = x => JSON.parse(JSON.stringify(x));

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
// time lost: b's burst waited 30 frames for energy after 5 of input delay; a wait before a switch belongs to the character who leaves
const slow = {closed: [200], end: 200, line: [{f: 0, char: 'a', action: 'skill', id: 1}, {f: 62, at: 50, swap: 'b', id: 2, lost: {delay: 5, swap: 3}}, {f: 120, char: 'b', action: 'burst', id: 3, lost: {delay: 5, energy: 20, burst: 10}}]};
assert.deepEqual(plain(waitsOf(slow).map(g => [g.who, g.from, g.to, g.sum, g.on])), [['a', 42, 45, 3, 'b'], ['b', 85, 115, 30, null]]);
assert.deepEqual(plain(lostBy(waitsOf(slow))), [['energy', 20], ['burst', 10], ['swap', 3]]);
assert.deepEqual(plain(roundSpans(slow)[0].acts.map(x => [x.a, x.b])), [[0, 42], [120, 200]]);
slow.line[1].lost.swap = 12;
assert.deepEqual(plain(roundSpans(slow)[0].acts.map(x => [x.b, x.till])), [[33, 50], [200, 200]]);
// why: b's hit in the second round was set off by a's attack; another came from the switch to b, and one from nothing known
const long = fight('a E N N, b Q', 'a E, b N');
long.line.forEach((e, i) => { e.id = i + 1; });
long.line.push({f: 25, swap: 'b', id: 9});
long.ribbon = {chars: ['a', 'b'], abils: ['Cut', 'Rain'], hits: [[5, 0, 0, 100], [28, 1, 1, 300], [120, 1, 1, 50], [150, 0, 0, 7], [999, 0, 0, 1]],
  why: [[1, 'pyro', [], 0, [0], 5, 'skill'], [9, 'hydro', ['vaporize'], 0, [0, 1], 28, 'burst'], [3, 'hydro', [], 0, [], 40, 'burst'], [0, 'pyro', [], 0, [], 150, 'normal'], [1, 'pyro', [], 0, [], 999, 'skill']], stats: [{atk: 1}], gives: [[0, {em: 30}], [2, {em: 50, cr: .1}]]};
const list = roundSpans(long), facts = reasons(long, list, [0, 100], 200);
assert.equal(facts.hits.length, 4);
assert.deepEqual(plain(facts.hits.map(x => [x.act, x.by?.swap ?? null, x.round])), [[0, null, 0], [-1, 'b', 0], [1, null, 1], [-1, null, 1]]);
assert.deepEqual(plain(aboutHits(facts, {kind: 'act', n: 1}).map(x => x.n)), [2]);
assert.deepEqual(plain(aboutHits(facts, {kind: 'bonus', n: 0}).map(x => x.n)), [0, 1]);
assert.deepEqual(plain(bonusesOf(facts.hits.slice(0, 2))), [{bonus: 0, share: 1, range: {em: [30, 30]}}, {bonus: 2, share: .75, range: {em: [50, 50], cr: [.1, .1]}}]);
// damage by kind, element, reaction and ability, over the whole fight and not after its end
const found = findable(facts.hits);
assert.deepEqual(plain(found.kind.map(x => [x.key, x.count, x.sum])), [['kind:burst', 2, 350], ['kind:skill', 1, 100], ['kind:normal', 1, 7]]);
assert.deepEqual(plain(found.stronger.map(x => x.key)), ['stronger:vaporize']);
assert.deepEqual(plain(found.ability.map(x => [x.key, x.count])), [['ability:b:Rain', 2], ['ability:a:Cut', 2]]);
assert.deepEqual(plain(aboutHits(facts, {kind: 'find', n: 'element:hydro'}).map(x => x.n)), [1, 2]);
// arrows: the next press in time, and the nearest one of another character
assert.deepEqual(plain(nextPick(facts, {kind: 'act', n: 1}, ['a', 'b'], 1, false)), {kind: 'act', n: 2});
assert.deepEqual(plain(nextPick(facts, {kind: 'act', n: 0}, ['a', 'b'], 1, true)), {kind: 'act', n: 2});
assert.equal(nextPick(facts, {kind: 'act', n: 0}, ['a', 'b'], -1, true), null);
assert.deepEqual(plain(nextPick(facts, {kind: 'hit', n: 2}, ['a', 'b'], -1, true)), {kind: 'hit', n: 3});
assert.equal(spanList([1, 3, 4, 5, 6]), '1, 3–6');
assert.equal(spanList([2, 3]), '2, 3');
// the text and the timeline: every action of the text in order, those under conditions too
const T = (s, ...a) => s.replace(/\{(\d)\}/g, (_, i) => a[i]), words = vm.createContext({T, real: k => k});
vm.runInContext([...['const BRANCHES =', 'const branchesOf =', 'const LISTED =', 'const roundsIn =', 'const roundsNamed =', 'const isRounds =', 'const roundsOf =', 'const gateIn =', 'const restOf =', 'const readyOf =', 'function gated(', 'function treeOf('].map(s => pickFrom(stellarText, s)), pickFrom(rotationText, 'const partsOf ='), pickFrom(rotationText, 'const joinParts ='), ...['function placesOf(', 'const span =', 'function keysOf(', 'function whyMissed('].map(s => pickFrom(linkText, s)), 'this.x = {placesOf, keysOf, whyMissed}'].join('\n'), words);
const {placesOf, keysOf, whyMissed} = words.x, code = 'a skill, attack:2; if .b.burst.ready { b burst; } else { b dash; } a burst?', places = plain(placesOf([code, code]));
assert.deepEqual(places.slice(0, 6).map(x => [x.chip, x.who, x.act, x.inside, x.asks]), [['0|0', 'a', 'skill', false, false], ['0|1', 'a', 'attack', false, false], ['0|1', 'a', 'attack', false, false], ['1.then.0|0', 'b', 'burst', true, false], ['1.els.0|0', 'b', 'dash', true, false], ['2|0', 'a', 'burst', false, true]]);
assert.equal(places.length, 12);
// the rounds that a condition names
assert.deepEqual(plain(placesOf(['a burst?(odd); if .b.burst.ready && (round == 1 || round == 4) { b burst; } else { b dash; } if is_even(round) { a dash; } else { a jump, burst?(1+4); } a skill'])).map(x => x.only || 0), [[1, 3, 5], [1, 4], 0, [2, 4, 6], [1, 3, 5], [1], 0]);
// what is not only turns is still counted
assert.equal(placesOf(['let x = 1; a skill[hold=1], attack:3; b burst?;', 'a dash']).length, 6);
// a key keeps its name when others come before it
const names = code => Object.fromEntries(keysOf(placesOf([code])));
assert.deepEqual(names('a skill, skill, burst?'), {'a skill false 1': '0|0', 'a skill false 2': '0|1', 'a burst true 1': '0|2'});
assert.equal(names('b dash; a skill, burst?')['a burst true 1'], '1|1');
const energy = {a: {max: 60, steps: [[0, 60], [50, 0], [90, 41.7]]}};
assert.deepEqual(plain(whyMissed(places[5], energy, 95)), ['not enough energy', 41, 60]);
assert.deepEqual(plain(whyMissed(places[5], energy, 10)), ['it was not ready']);
assert.deepEqual(plain(whyMissed(places[3], energy, 10)), ['skipped by a condition']);
console.log('ok');
