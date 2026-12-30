// The line of long calculations (crates/app/ui/line.js), without a browser:
// node tools/line_test.mjs
import {readFileSync} from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';

let clock = 0;
const box = vm.createContext({performance: {now: () => clock, timeOrigin: 1000}, setInterval: () => {}, addEventListener: () => {}, $: () => null, T: (s, ...a) => s.replace(/\{(\d)\}/g, (_, i) => a[i])});
vm.runInContext(readFileSync(new URL('../crates/app/ui/line.js', import.meta.url), 'utf8') + 'this.x = {line, enterLine, leaveLine, cancelTurn, openGate, lineGate, workerGate, lineTime, placeInLine, inLine, lineBusy};', box);
const {line, enterLine, leaveLine, cancelTurn, openGate, lineGate, workerGate, lineTime, placeInLine, inLine, lineBusy} = box.x;
const one = (name, quick = false) => ({quick, name: () => name, href: '#' + name}), rest = () => new Promise(ok => setTimeout(ok, 0));

// runs go one by one, in the order they were asked, and a waiting one can be cancelled
const a = one('a'), b = one('b'), c = one('c'), begun = [];
for (const x of [a, b, c]) enterLine(x).then(goes => begun.push(x.name() + goes));
await rest();
assert.deepEqual(begun, ['atrue']);
assert.equal(placeInLine(b), 'Next in line');
assert.equal(placeInLine(c), 'In line, 1 before it');
cancelTurn(b);
await rest();
assert.deepEqual(begun, ['atrue', 'bfalse']);
assert.equal(placeInLine(c), 'Next in line');

// a quick one goes at once; the run waits together with its clock
clock = 5000;
const q = one('q', true), r = one('r', true);
assert.equal(await enterLine(q), true);
assert.deepEqual([a.state, line.now === q, line.held === a], ['paused', true, true]);
let passed = false;
lineGate(a).then(() => { passed = true; });
enterLine(r);
clock = 9000;
await rest();
assert.deepEqual([passed, r.state, lineTime(a)], [false, 'waiting', 5000]);
// the next quick one goes before the run too
leaveLine(q);
await rest();
assert.deepEqual([passed, r.state, a.state], [false, 'running', 'paused']);
clock = 10000;
leaveLine(r);
await rest();
assert.deepEqual([passed, a.state, lineTime(a)], [true, 'running', 5000]);
clock = 12000;
assert.equal(lineTime(a), 7000);

// the clock of a worker goes back by the pause, also when the worker was busy all through it or began in it
const w = {started: [], pauses: 0, start: async t => { w.started.push(t); }};
await workerGate(a, w, () => 7);
await workerGate(a, w, () => 7);
assert.deepEqual(w.started, [1000 + 12000 - 7000]);
enterLine(q);
const late = {started: [], pauses: a.pauses, start: async t => { late.started.push(t); }};
clock = 13000;
leaveLine(q);
await workerGate(a, late, () => 0);
assert.equal(late.started.length, 1);

// a run that is stopped in a pause does not wait for its end, and its place goes to the next one
await enterLine(q);
let out = false;
lineGate(a).then(() => { out = true; });
openGate(a);
await rest();
assert(out);
leaveLine(a, {quiet: true});
assert.deepEqual([line.held, line.now === q, c.state], [null, true, 'waiting']);
leaveLine(q);
await rest();
assert.deepEqual([c.state, begun.at(-1), line.ended.length], ['running', 'ctrue', 0]);

// the end of a run is said until its page is opened; a short work leaves the line even if it fails
await assert.rejects(inLine(one('s'), async () => { throw new Error('no'); }));
leaveLine(c);
assert.deepEqual([line.ended[0] === c, lineBusy()], [true, false]);

// so is the end of a quick one that may be left, unless its window is open
const left = {...one('left', true), long: true}, seen = {...one('seen', true), long: true, here: () => true};
for (const x of [left, seen]) { await enterLine(x); leaveLine(x); }
assert.deepEqual([line.ended.includes(left), line.ended.includes(seen)], [true, false]);
console.log('ok');
