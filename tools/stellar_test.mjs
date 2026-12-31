// The short notation both ways and the copy for Stellar Optimizer (crates/app/ui/stellar.js), without a browser: node tools/stellar_test.mjs
import {readFileSync} from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';

const at = p => new URL('../' + p, import.meta.url), read = p => readFileSync(at(p), 'utf8');
const base = JSON.parse(read('base/base.json')), edit = read('crates/app/ui/edit.js'), rotation = read('crates/app/ui/rotation.js');
const trials = read('crates/app/ui/trials.js');
const names = {yumemizukimizuki: ['Yumemizuki Mizuki', 'Мидзуки'], mitya: ['Mitya', 'Митя'], anastasya: ['Anastasya', 'Анастасия'], odette: ['Odette', 'Одетта'], hutao: ['Hu Tao', 'Ху Тао']};
const bows = ['fischl', 'chasca', 'ganyu', 'tighnari', 'lyney', 'sethos', 'yoimiya', 'venti', 'diona', 'faruzan', 'kujousara', 'yelan', 'ororon', 'jahoda', 'illuga', 'linnea', 'sigewinne', 'collei', 'amber', 'gorou', 'aloy', 'tartaglia'];
const box = vm.createContext({pick: {}, meta: {alias: {mizuki: 'yumemizukimizuki', tsaritsa: 'anastasya'}}, character: k => ({en: names[k]?.[0] || k, ru: names[k]?.[1], name: names[k]?.[1] || k, weapon: bows.includes(k) ? 'bow' : 'x'}), T: (s, ...a) => s.replace(/\{(\d)\}/g, (_, i) => a[i])});
const line = (text, start) => text.split('\n').find(l => l.startsWith(start));
vm.runInContext([line(edit, 'const real ='), line(rotation, 'const partsOf ='), line(rotation, 'const joinParts ='), line(rotation, 'const oneLine ='), rotation.slice(rotation.indexOf('function plainGcsl('), rotation.indexOf('\n}\n', rotation.indexOf('function plainGcsl(')) + 2), rotation.slice(rotation.indexOf('function placeOf('), rotation.indexOf('\n}\n', rotation.indexOf('function placeOf(')) + 2), read('crates/app/ui/stellar.js'), read('crates/app/ui/ink.js'), read('crates/app/ui/drag.js'), trials.slice(trials.indexOf('const isBurst ='), trials.indexOf("trial('bursts'")), 'this.x = {forStellar, burstsIn, fold, shorten, inkOf, inkOfGcsl, moveAct, moveTurn, blocksOf, plainGcsl, readRounds, restSame, rotationText, treeOf, codeOf, mapTree, fromStellar, toStellar, looksStellar};'].join('\n'), box);
const {forStellar, burstsIn, fold, shorten, inkOf, inkOfGcsl, moveAct, moveTurn, blocksOf, plainGcsl, readRounds, restSame, rotationText, treeOf, codeOf, mapTree, fromStellar, toStellar, looksStellar} = box.x;

const team = ['mitya', 'anastasya', 'yumemizukimizuki', 'odette'];
const reads = (text, code, notes = 0) => { const r = fromStellar(text, team); assert.equal(r.code, code, text); assert.equal(r.notes.length, notes, `${text}: ${r.notes}`); };

// the user's own rotation, 2026-12-29: names in two languages, a hyphen and a new line as arrows, steps without arrows
reads(`Mitya E Anastasya E Одетта E
Mizuki E - {while !.mizuki.attack.ready && .mizuki.skill.cd > 0: Mizuki W1f}
Odette E -> Мидзуки E -> {while !.mizuki.attack.ready: Мидзуки Q?/W1f }`,
'mitya skill; anastasya skill; odette skill; yumemizukimizuki skill; while !.mizuki.attack.ready && .mizuki.skill.cd > 0 { wait(1); } odette skill; yumemizukimizuki skill; while !.mizuki.attack.ready { if .yumemizukimizuki.burst.ready { yumemizukimizuki burst; } else { wait(1); } }');

reads('Odette EQ N3 CA D J -> Mitya', 'odette skill, burst, attack:3, charge, dash, jump');
reads('Mitya -> Odette E', 'mitya swap; odette skill');
reads('Odette Q?/N3 E? W1.5', 'if .odette.burst.ready { odette burst; } else { odette attack:3; } odette skill?; wait(90)');
reads('Odette [Q EE]?/[N3 N3]', 'if .odette.burst.ready { odette burst, skill, skill; } else { odette attack:3, attack:3; }');
reads('Odette [Q? E : N2]', 'if .odette.burst.ready { odette burst, skill; } else { odette attack:2; }');
reads('Odette (Q / N2 CA) E (then swap, -> away)', 'if .odette.burst.ready { odette burst; } else { odette attack:2, charge; } odette skill');
reads('Odette EQ/EN2', 'odette skill; if .odette.burst.ready { odette burst; } else { odette attack:2; }');
reads('Odette 2[N1 CA] 2N2D', 'odette attack:1, charge, attack:1, charge, attack:2, dash, attack:2, dash');
reads('{Odette Q? -> Mitya E | Mitya N1}', 'if .odette.burst.ready { odette burst; mitya skill; } else { mitya attack:1; }');
reads('{if .mizuki.skill.cd == 0: Mizuki E | {if .airborne: Odette E}} -> Mitya E', 'if .mizuki.skill.cd == 0 { yumemizukimizuki skill; } else { if .airborne { odette skill; } } mitya skill');
reads('Mizuki W1', 'yumemizukimizuki swap; wait(60)');
reads('Anastasya hE Q E E E', 'anastasya skill[hold=1], burst, skill[unseal=mitya], skill[unseal=yumemizukimizuki], skill[unseal=odette]');
reads('Bennett E -> Odette E banana', 'odette skill', 2);
reads('Mizuki E -> {if .mizuki.skill.ready: Mizuki E}', 'yumemizukimizuki skill; if .mizuki.skill.ready { yumemizukimizuki skill; }', 1);
reads('Odette E -> {while 1', 'odette skill', 1);
assert(looksStellar('Mitya E -> Odette Q', team) && !looksStellar('mitya char lvl=90/90 cons=0;', team) && !looksStellar('{"format": 1}', team));

// a wait after "?": seconds or frames; a number glued to a letter is still a repeat
const both = (text, code, notes) => { reads(text, code, notes); assert.equal(toStellar(code, team), text); };
both('Odette E Q?1 N2', 'odette skill, burst?1, attack:2');
both('Odette Q?1.5 E?20f', 'odette burst?1.5, skill?20f');
both('Odette Q?1/N3', 'if .odette.burst.ready?1 { odette burst; } else { odette attack:3; }');
both('Odette [Q E]?0.5/[N3 N3]', 'if .odette.burst.ready?0.5 { odette burst, skill; } else { odette attack:3, attack:3; }');
both('Odette Q?1/W1f', 'if .odette.burst.ready?1 { odette burst; } else { wait(1); }');
both('{if .odette.burst.ready?1: Mitya E | Mitya N1}', 'if .odette.burst.ready?1 { mitya skill; } else { mitya attack:1; }');
both('{if .odette.burst.ready?1:  | Mitya N1}', 'if .odette.burst.ready?1 { } else { mitya attack:1; }');
reads('{Odette Q?1 -> Mitya E | Mitya N1}', 'if .odette.burst.ready?1 { odette burst; mitya skill; } else { mitya attack:1; }');
reads('Odette Q?60f E?2N2', 'odette burst?1, skill?, attack:2, attack:2', 1);
reads('Odette Q?0 N3?1', 'odette burst?, attack:3', 2);
reads('Odette [Q?1 E : N2]', 'if .odette.burst.ready?1 { odette burst, skill; } else { odette attack:2; }');

// "Q?(Mitya E>0.5)": played while another cooldown lasts; in gcsl it is an ordinary condition
const lasts = (w, c) => `if .odette.${w}.ready && ${c}`;
both('Odette E Q?(Mitya E>0.5) N2', `odette skill; ${lasts('burst', '.mitya.skill.cd > 30')} { odette burst; } odette attack:2`);
both('Odette hE?(Mizuki Q>45f)', `${lasts('skill', '.yumemizukimizuki.burst.cd > 45')} { odette skill[hold=1]; }`);
both('Odette Q?(Mitya E>1)/N3', `${lasts('burst', '.mitya.skill.cd > 60')} { odette burst; } else { odette attack:3; }`);
both('Odette [Q E]?(Mitya E>0)/[N3 N3]', `${lasts('burst', '.mitya.skill.cd > 0')} { odette burst, skill; } else { odette attack:3, attack:3; }`);
both('{if .odette.burst.ready && .mitya.skill.cd > 30: Mitya E}', `${lasts('burst', '.mitya.skill.cd > 30')} { mitya skill; }`);
reads('Одетта Q? (a note) E?( Митя  E > 0,5 s )N2', `odette burst?; ${lasts('skill', '.mitya.skill.cd > 30')} { odette skill; } odette attack:2`);
reads('Odette (Q?(Mitya E>1)/N3)', `${lasts('burst', '.mitya.skill.cd > 60')} { odette burst; } else { odette attack:3; }`);
reads('Odette Q?(if up) Q?(Bennett E>1) Q?(E>1) Q?(Mitya N>1)', 'odette burst?, burst?, burst?, burst?', 3);
for (const c of ['odette skill; if .odette.burst.ready && .mitya.skill.cd > 30 { odette burst; } odette dash; odette jump', 'if .odette.burst.ready && .mitya.skill.cd > 30 { odette burst; } if .odette.skill.ready && .mitya.burst.cd > 6 { odette skill; } mitya skill',
  'if .odette.burst.ready && .mitya.skill.cd > 30 { mitya burst; }', 'if .odette.burst.ready && .mitya.skill.cd > 30 { odette burst, dash; }']) assert.equal(codeOf(treeOf(c)), c);
// another character in place of the one whose cooldown it is
assert.equal(codeOf(mapTree(treeOf('if .odette.burst.ready && .mitya.skill.cd > 30 { odette burst; }'), x => x, c => c.replace('.mitya.', '.nilou.'))), 'if .odette.burst.ready && .nilou.skill.cd > 30 { odette burst; }');

// "Q?(odd)" and "Q?(1,4)": played in those rounds; in gcsl a condition on the number of the round
const inRounds = (w, c) => `if .odette.${w}.ready && ${c}`;
both('Odette E Q?(odd) N2', `odette skill; ${inRounds('burst', 'is_even(round) == 0')} { odette burst; } odette attack:2`);
both('Odette Q?(even)/N3', `${inRounds('burst', 'is_even(round)')} { odette burst; } else { odette attack:3; }`);
both('Odette hE?(1,4)', `${inRounds('skill', '(round == 1 || round == 4)')} { odette skill[hold=1]; }`);
both('Odette E?(3)', `${inRounds('skill', 'round == 3')} { odette skill; }`);
both('Odette [Q E]?(1,2,5)/[N3 N3]', `${inRounds('burst', '(round == 1 || round == 2 || round == 5)')} { odette burst, skill; } else { odette attack:3, attack:3; }`);
both('{if odd: Mitya E | Odette E}', 'if is_even(round) == 0 { mitya skill; } else { odette skill; }');
both('Mitya E(1,4)', 'if round == 1 || round == 4 { mitya skill; }');
reads('Odette Q?( 4, 1,1 ) E?(ODD) {if 5,3,1: Odette N1}', `${inRounds('burst', '(round == 1 || round == 4)')} { odette burst; } ${inRounds('skill', 'is_even(round) == 0')} { odette skill; } if is_even(round) == 0 { odette attack:1; }`);
reads('Odette Q?(1,7)', 'odette burst?', 1);
assert.equal(toStellar('if is_even(round) { } else { mitya skill; }', team), '{if odd: Mitya E}');
for (const c of ['odette skill; if .odette.burst.ready && (round == 1 || round == 4) { odette burst; } odette dash', 'if .odette.burst.ready && round > 2 { odette burst; }']) assert.equal(codeOf(treeOf(c)), c);
reads('Odette Q?(нечет) E?(чёт)', `${inRounds('burst', 'is_even(round) == 0')} { odette burst; } ${inRounds('skill', 'is_even(round)')} { odette skill; }`);
for (const s of ['Q?(2-4)', 'Q?(odds)', 'Q?(1;4)', 'Q?(every 3rd)', 'Q(odds)', 'N3(2-4)', '[CA D](odds)']) assert.equal(fromStellar(`Odette ${s}`, team).notes.length, 1, s);
assert.equal(fromStellar('Odette E {if 2-3: Mitya E}', team).notes.length, 1);
assert.equal(fromStellar('Odette E {while odd: Mitya N1}', team).notes.length, 1);
assert.equal(fromStellar('Odette Q?(odd)?(Mitya E>1)', team).notes.length, 1);
// Nefer waits for dew; the length can still be written, and nobody else can do it
const nefer = ['nefer', 'odette'], hold = (text, code, back = text, n = 0) => { const r = fromStellar(text, nefer); assert.deepEqual([r.code, r.notes.length, toStellar(r.code, nefer)], [code, n, back], text); };
hold('nefer E hCA CA D hCA(odd)', `nefer skill, charge[hold=150], charge, dash; if is_even(round) == 0 { nefer charge[hold=150]; }`);
hold('nefer CA[hold=150]', 'nefer charge[hold=150]', 'nefer hCA');
hold('nefer hCA[hold=60]', 'nefer charge[hold=60]', 'nefer CA[hold=60]');
hold('Odette hCA hE', 'odette charge, skill[hold=1]', 'Odette CA hE', 1);
assert.deepEqual((r => [[...r.texts], r.notes.length])(forStellar(Array(6).fill('nefer skill, charge[hold=150], charge'), nefer)), [['nefer E CA CA'], 1]);
// for Stellar Optimizer: rounds become a longer rotation, a wait becomes "?", a cooldown a condition in braces; what has no words is said
const outside = (text, texts, notes) => { const r = forStellar(readRounds(text, team).rounds, team); assert.deepEqual([[...r.texts], r.notes.length, r.lost], [texts, notes, undefined], text); };
outside('Odette E 3[CA D] Q? -> Mitya E', ['Odette E 3[CA D] Q? -> Mitya E'], 0);
outside('Odette E Q?(odd) -> Mitya E', ['Odette E Q? -> Mitya E -> Odette E -> Mitya E'], 1);
outside('Odette E Q?(even)/N3 -> Mitya E', ['Odette E N3 -> Mitya E -> Odette E Q?/N3 -> Mitya E'], 1);
outside('Odette E Q?(1,4)', ['Odette E Q? E E'], 1);
outside('Odette E Q?(1)', ['Odette E Q?', 'Odette E'], 0);
outside('Odette E {if 1,2,5: Mitya E}', ['Odette E -> Mitya E -> Odette E -> Mitya E -> Odette 3[E] -> Mitya E -> Odette E'], 1);
outside('Odette E Q\n\nOdette E Q?1 -> Mitya E', ['Odette E Q', 'Odette E Q? -> Mitya E'], 1);
outside('Odette E Q?(Mitya E>0.5) N2', ['Odette E -> {if .odette.burst.ready && .mitya.skill.cd > 30: Odette Q} -> Odette N2'], 1);
assert.equal(forStellar(Array(6).fill('if round > 2 { mitya skill; }'), team).lost, 'round > 2');
assert.equal(forStellar(Array(6).fill('let x = 1; mitya skill'), team).lost, 'variables and functions');
// brackets without "?": played in those rounds for sure, whatever stands before them
const odds = s => `if is_even(round) == 0 { ${s}; }`;
both('Odette E(odd) N2', `${odds('odette skill')} odette attack:2`);
both('Odette N3(odd) CA(1,4) D(even) J(2) hE(odd)', `${odds('odette attack:3')} if round == 1 || round == 4 { odette charge; } if is_even(round) { odette dash; } if round == 2 { odette jump; } ${odds('odette skill[hold=1]')}`);
both('Odette E W1.5(odd) N1', `odette skill; ${odds('wait(90)')} odette attack:1`);
both('Odette E [N3 CA](odd) Q', `odette skill; ${odds('odette attack:3, charge')} odette burst`);
both('Odette 3[CA D](odd)', odds('odette charge, dash, charge, dash, charge, dash'));
both('Odette N3(odd)/N2 E', `${odds('odette attack:3').slice(0, -1)}} else { odette attack:2; } odette skill`.replace('; }}', '; }'));
both('Odette [E N3](1,4)/[N2 CA]', 'if round == 1 || round == 4 { odette skill, attack:3; } else { odette attack:2, charge; }');
both('Odette Q?1(odd)', odds('odette burst?1'));
both('Odette E N3(Mitya E>0.5)', 'odette skill; if .mitya.skill.cd > 30 { odette attack:3; }');
both('{if odd: Mitya E(1,3)}', 'if is_even(round) == 0 { if round == 1 || round == 3 { mitya skill; } }');
both('{if odd: Mitya E -> Odette E}', odds('mitya skill; odette skill'));
reads('Odette N3?(odd) [CA D]?(odd) 2[N1 D]?(odd) E (a note)', `${odds('odette attack:3')} ${odds('odette charge, dash')} ${odds('odette attack:1, dash, attack:1, dash')} odette skill`);
reads('Odette E(odd)/N3 Q?1(odd)/N1', `${odds('odette skill').slice(0, -1)}} else { odette attack:3; } if is_even(round) == 0 { if .odette.burst.ready?1 { odette burst; } else { odette attack:1; } } else { odette attack:1; }`.replace('; }}', '; }'));
reads('Odette [Q? N1](odd) 2[Q N1]?(odd)', Array(3).fill(`${inRounds('burst', 'is_even(round) == 0')} { odette burst, attack:1; }`).join(' '));
reads('Odette E (odd) N3 (1,4)', 'odette skill, attack:3', 2);
reads('Odette E(odd)(1,4)', 'if round == 1 || round == 4 { odette skill; }', 1);
for (const [s, want] of [['Odette CA D CA D(odd) N3(odd) N3(odd) N3(odd)', 'Odette CA D CA D(odd) 3[N3(odd)]'], ['Odette 2[CA D](odd) E', 'Odette 2[CA D](odd) E']]) assert.equal(shorten(s, team), want);
outside('Odette E N3(odd) -> Mitya E(1,4)', ['Odette E N3 -> Mitya E -> Odette E E N3 E -> Mitya E -> Odette E N3 E'], 1);
// how often to burst: the rounds stay one text, and the way back is there
const often = (r, k, n) => [...burstsIn(r, k, n)], six = s => Array(6).fill(s), odd = six(`odette skill; ${inRounds('burst', 'is_even(round) == 0')} { odette burst; } mitya skill`);
assert.deepEqual(often(six('odette skill, burst; mitya skill'), 'odette', 2), odd);
assert.deepEqual(often(odd, 'odette', 2), odd);
assert.deepEqual(often(odd, 'odette', 1), six('odette skill, burst?; mitya skill'));
assert.deepEqual(often(odd, 'odette', 0), six('odette skill; mitya skill'));
assert.equal(often(odd, 'odette', 3)[3], `odette skill; ${inRounds('burst', '(round == 1 || round == 4)')} { odette burst; } mitya skill`);
assert.deepEqual(often(['odette burst; mitya skill', ...Array(5).fill('odette skill; mitya skill')], 'odette', 2).slice(0, 2), ['odette burst; mitya skill', `${inRounds('burst', 'is_even(round) == 0')} { odette burst; } odette skill; mitya skill`]);
assert.equal(new Set(often([0, 1, 2, 3, 4, 5].map(i => i % 2 ? 'odette skill; mitya skill' : 'odette skill, burst; mitya skill'), 'odette', 2)).size, 2);

// gcsl beyond the notation is left to gcsl
assert.equal(treeOf('let x = 1; mitya skill'), null);
assert.equal(toStellar('while 1 { mitya skill', team), null);
assert.equal(toStellar('if .a.b { } else { mitya skill; }', team), '{if !(.a.b): Mitya E}');

// repeats are folded, and nothing else changes
const folds = (a, b) => assert.equal(fold(a.split(' ')).join(' '), b);
folds('E CA D CA D CA D E CA D CA D CA D', 'E 3[CA D] E 3[CA D]'); // as the user wrote it, 2026-12-31
folds('E E', 'E E');
folds('CA E D CA D CA D', 'CA E D 2[CA D]');
folds('N2 N2 N2', '3[N2]');
folds('Q? E Q? E Q? E', 'Q? E Q? E Q? E'); // "[Q? E]" would be a choice
folds('E CA D CA D E? CA D E? CA D CA D', 'E 2[CA D] E? CA D E? 2[CA D]');
folds('WK N1 CA N1 CA N1 CA', 'WK N1 2[CA N1] CA'); // "WK 3" would be a walk of 3 seconds
const shorter = (a, b) => { assert.equal(shorten(a, team), b); assert.equal(shorten(b, team), b); assert.equal(fromStellar(b, team).code, fromStellar(a, team).code); };
shorter('Odette E CA D CA D CA D E CA D CA D CA D -> Mitya E', 'Odette E 3[CA D] E 3[CA D] -> Mitya E');
shorter('Odette CA D 2[CA D] (then swap)\nMitya  E N3 N3 N3', 'Odette 3[CA D] (then swap)\nMitya  E 3[N3]');
shorter('Odette E Mitya E Odette E Mitya E', 'Odette E Mitya E Odette E Mitya E');
shorter('{if .a.b: Odette N1 CA N1 CA | Mitya E} -> Odette Q?/[N3 N3] E', '{if .a.b: Odette 2[N1 CA] | Mitya E} -> Odette Q?/[N3 N3] E');

// one text for the six rounds
const rounds = text => { return [...readRounds(text, team).rounds].map(c => c.replace(/\w+ /g, '').replace(/skill/g, 'E').replace(/burst/g, 'Q')).join('|'); };
assert.equal(rounds('Mitya E'), 'E|E|E|E|E|E');
assert.equal(rounds(''), '|||||');
assert.equal(rounds('Mitya Q\n\nMitya E'), 'Q|E|E|E|E|E');
assert.equal(rounds('\nMitya Q\n  \n\n\nMitya E Q\n\n'), 'Q|E, Q|E, Q|E, Q|E, Q|E, Q');
assert.equal(readRounds('Mitya Q\n\nMitya E', team).notes.length, 0);
{ const r = readRounds('Mitya Q\n\nOdette E\n\nMitya E', team); assert.equal(new Set(r.rounds).size, 1); assert.equal(r.notes.length, 1); }
{ const r = ['mitya burst', ...Array(5).fill('mitya skill')], s = rotationText(r, team); assert.equal(s, 'Mitya Q\n\nMitya E'); assert.deepEqual([...readRounds(s, team).rounds], r); assert(restSame(r)); assert(!restSame(r.toReversed())); }
assert.equal(rotationText(Array(6).fill('mitya skill'), team), 'Mitya E');
assert.deepEqual([...blocksOf('Mitya Q\n\n')], ['Mitya Q', '']);
assert(plainGcsl('mitya skill, burst; odette attack:3', team)); assert(!plainGcsl('Mitya E Q -> Odette N3', team)); assert(!plainGcsl('nilou skill', team));
assert(looksStellar('Mitya Q\n\nMitya E', team));

// the colors cut a text into pieces that together are the same text
const kinds = text => { const v = inkOf(text, team); assert.equal(v.map(x => x.text).join(''), text); return v.filter(x => x.kind !== 'space').map(x => `${x.kind}:${x.text}`).join(' '); };
assert.equal(kinds('Odette E 3[CA D] Q?1/N3 -> Mitya hE'), 'name:Odette cast:E times:3 mark:[ act:CA act:D mark:] cast:Q?1 mark:/ act:N3 arrow:-> name:Mitya cast:hE');
assert.equal(kinds('Odette E banana, Bennett E Q\nMitya E'), 'name:Odette cast:E bad:banana arrow:, bad:Bennett off:E Q arrow:\n name:Mitya cast:E');
assert.equal(kinds('{if .a.b: Odette E | Mitya Q} (note)'), 'mark:{ key:if  cond:.a.b mark:: name:Odette cast:E mark:| name:Mitya cast:Q mark:} note:(note)');
assert.equal(kinds('Odette Q?(Mitya E>0.5) CA [Q E]?(Mitya E>30f)/N3 Q?(note)'), 'name:Odette cast:Q?(Mitya E>0.5) act:CA mark:[ cast:Q cast:E mark:] mark:?(Mitya E>30f) mark:/ act:N3 cast:Q? note:(note)');
for (const s of ['Odette Q?(Mitya E>0.5)', 'Odette E Q?(Mitya E>0.5) E Q?(Mitya E>0.5)']) assert.equal(shorten(s, team), s);
assert.equal(shorten('Odette E CA D CA D CA D Q?(Mitya E>0.5)', team), 'Odette E 3[CA D] Q?(Mitya E>0.5)');
for (const s of ['Odette Q?(', 'Odette Q?(Mitya E>', '', ' ', '{', '{if', '{while a', 'Odette [', 'Odette [Q? E', '(', 'Odette )]', 'Odette E[hold', '3[', '->->', '|:}', 'Odette Q?/', 'Odette\n\n', 'Одетта E → Митя']) kinds(s);

// a single action is dragged
const drags = (code, path, j, to, want) => { const v = treeOf(code); moveAct(v, path, j, to); assert.equal(codeOf(v), want); };
drags('mitya skill, dash, burst', '0', 0, {path: '0', j: 3}, 'mitya dash, burst, skill');
drags('mitya skill, dash, burst', '0', 2, {path: '0', j: 0}, 'mitya burst, skill, dash');
drags('mitya skill, dash; odette burst', '0', 1, {path: '1', j: 0}, 'mitya skill; odette dash, burst');
drags('mitya skill; odette skill[hold=1]', '1', 0, {path: '0', j: 1}, 'mitya skill, skill');
drags('mitya skill, burst; odette skill', '0', 1, {path: '1', after: true}, 'mitya skill; odette skill; mitya burst');
drags('mitya skill; odette burst; mitya burst', '1', 0, {path: '2', after: true}, 'mitya skill, burst; odette burst');
drags('if .a.b { mitya skill; } else { } odette burst, dash', '1', 1, {path: '0.els', after: true}, 'if .a.b { mitya skill; } else { odette dash; } odette burst');
{ const v = treeOf('mitya skill; odette burst; anastasya burst'); moveTurn(v, '0', {path: '2', after: true}); assert.equal(codeOf(v), 'odette burst; anastasya burst; mitya skill'); }

// every round of the base there and back
let n = 0;
for (const r of base.rotations) for (const c of new Set(r.rounds)) {
  const keys = r.order, named = c.replace(/unseal=(\d)/g, (_, i) => 'unseal=' + keys[i - 1]);
  assert.equal(codeOf(treeOf(named)), named);
  const s = toStellar(named, keys), back = s && fromStellar(s, keys);
  const flat = x => x.replace(/\b(\w+)((?:\[[^\]]*\])?\??):(\d+)/g, (m, w, p, k) => w === 'attack' ? m : Array(+k).fill(w + p).join(', ')).replace(/attack(?!:)/g, 'attack:1').replace(/(\w+) ([^;]*); \1 /g, '$1 $2, ');
  assert(s, named);
  assert.equal(shorten(s, keys), s);
  assert.equal(inkOf(s, keys).map(x => x.text).join(''), s);
  assert(!inkOf(s, keys).some(x => ['bad', 'off'].includes(x.kind)), s);
  assert.equal(inkOfGcsl(c).map(x => x.text).join(''), c);
  assert.equal(flat(back.code), flat(named), s);
  assert.deepEqual([...back.notes], [], s);
  n++;
}
console.log(`stellar: ${n} rounds of the base there and back`);
