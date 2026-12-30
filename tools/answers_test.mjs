// Answers about a team are kept, cut short and continued (crates/app/ui/answers.js), without a browser:
// node tools/answers_test.mjs
import {readFileSync} from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';

const code = ['line.js', 'answers.js'].map(f => readFileSync(new URL('../crates/app/ui/' + f, import.meta.url), 'utf8')).join('\n');
/** A page with a storage of `room` characters. `played` lists the models that were really played. */
function page(data = new Map(), room = 1e6) {
  const size = () => [...data].reduce((a, [k, v]) => a + k.length + v.length, 0), fired = {};
  const target = {getItem: k => data.get(k) ?? null, removeItem: k => data.delete(k), setItem: (k, v) => { const was = data.get(k); data.set(k, v); if (size() > room) { if (was === undefined) data.delete(k); else data.set(k, was); throw new Error('full'); } }};
  const localStorage = new Proxy(target, {ownKeys: () => [...data.keys()], getOwnPropertyDescriptor: () => ({enumerable: true, configurable: true})});
  const box = vm.createContext({localStorage, performance, console, setInterval: () => {}, deskLink: id => '#edit/' + id, nameOf: () => '', document: {}, matchMedia: () => ({matches: false}), addEventListener: (n, f) => { fired[n] = f; }, $: () => null, T: (s, ...a) => s.replace(/\{(\d)\}/g, (_, i) => a[i]), said: [], played: [],
    meta: {engine: 'ananke', version: 7, game: '7.3'}, mine: {weapons: [{key: 'A', refinement: 1, level: 90, ascension: 6}]}, ed: {id: 'one', lag: [0, 10], model: 'team'}, flat: m => JSON.stringify(m), trouble: () => null, keepNow: async () => {}, explain: e => e});
  vm.runInContext(code + `
    const say = s => said.push(s);
    const versus = (a, b) => [a[0] / b[0] - 1, 0];
    const playOne = async m => ({mean: 100, each: [100]});
    async function playMany(models, lag, going, step) { for (let i = 0; i < models.length && going(); i++) { await null; played.push(models[i]); step(i, models[i] === 3 ? null : {mean: 100 + models[i], each: [100 + models[i]]}); } }
    QUESTIONS.q = {title: () => 'Q', box: 'q', key: e => e.model, stock: () => 'weapons', draw: () => {}, work: async run => {
      const list = [1, 2, 3, 4, 5, 6], got = [];
      run.all = list.length;
      run.show = () => got.length ? {rows: got.filter(Boolean).map(r => r.mean)} : null;
      await playBase(run, 0);
      await playFor(run, list, got);
    }};
    this.x = {askTeam, answersOf, keepAnswers, keptAnswers, putLocal, moveAnswers, whyStale, canContinue, questionOf, asking};`, box);
  return {...box.x, box, data, fired};
}
const why = (p, a) => p.whyStale(p.box.ed, a, p.questionOf('q'));

// stopped in the middle: what is done stays, and Continue plays only the rest
const a = page();
a.box.played.push = function (m) { Array.prototype.push.call(this, m); if (m === 2 && this.length === 2) [...a.asking][0].stop = true; };
await a.askTeam('q');
let got = a.answersOf('one').q;
assert.equal(got.state, 'stopped');
assert.deepEqual([got.done, got.all, [...got.data.rows].join()], [2, 6, '101,102']);
assert(a.canContinue(a.box.ed, got, a.questionOf('q')));
await a.askTeam('q');
got = a.answersOf('one').q;
assert.deepEqual([got.state, got.done, [...got.data.rows].join()], ['done', 6, '101,102,104,105,106']);
assert.equal([...a.box.played].join(), '1,2,3,4,5,6');
assert.equal(got.got, undefined);

// after a reload the answer is there; one that was running is said to be interrupted
let b = page(a.data);
assert.equal(b.answersOf('one').q.state, 'done');
assert.equal(why(b, b.answersOf('one').q), '');
b.answersOf('one').q.state = 'running';
b.keepAnswers('one');
b = page(a.data);
got = b.answersOf('one').q;
assert.equal(got.state, 'closed');

// it is for something else when the team, the simulator or the inventory changes
b.box.ed.model = 'other';
assert.match(why(b, got), /team has changed/);
b.box.ed.model = 'team';
b.box.meta.version = 8;
assert.match(why(b, got), /earlier version of the simulator/);
b.box.meta.version = 7;
b.box.mine = {weapons: []};
assert.match(why(b, got), /inventory has changed/);

// the last 20 teams are kept, long lists are cut to 24 rows and the worn one
const c = page();
for (let i = 0; i < 25; i++) { c.answersOf('t' + i).q = {state: 'done', data: {rows: Array.from({length: 60}, (_, n) => ({n, worn: n === 50}))}}; c.keepAnswers('t' + i); }
assert.equal(c.keptAnswers().length, 20);
assert.equal(JSON.parse(c.data.get('answers:t24')).kinds.q.data.rows.length, 25);

// when the storage is full, answers make room for the user's own things and never the other way round
const d = page(new Map(), 600);
assert(d.putLocal('answers:old', '{"time":1,"kinds":{}}' + ' '.repeat(250)));
assert(d.putLocal('answers:new', '{"time":2,"kinds":{}}' + ' '.repeat(150)));
assert(d.putLocal('own', 'x'.repeat(300)));
assert.deepEqual([...d.data.keys()], ['answers:new', 'own']);
assert(!d.putLocal('answers:big', 'x'.repeat(400)));
assert.equal(d.data.get('own').length, 300);

// a team that comes back under another number keeps its answers
c.moveAnswers('t24', 'again');
assert(!c.data.has('answers:t24') && c.data.has('answers:again'));
console.log('ok');
