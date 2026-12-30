// The order of the characters in a team does not change the fight that is asked for (crates/app/ui/edit.js), without a browser:
// node tools/order_test.mjs
import {readFileSync} from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';

const read = p => readFileSync(new URL('../' + p, import.meta.url), 'utf8');
const pick = (text, start) => { const at = text.indexOf('\n' + start); assert(at >= 0, start); return text.slice(at + 1).split(/\n(?=\S)(?!\})/)[0]; };
const edit = read('crates/app/ui/edit.js'), base = read('crates/app/ui/base.js'), linked = read('crates/app/ui/linked.js');
const box = vm.createContext({meta: {alias: {}}, baseTeams: [{id: 'anastasya-danica-odette-yaemiko', characters: ['anastasya', 'yaemiko', 'danica', 'odette']}]});
const parts = [...['const clone =', 'const real =', 'function unpack(', 'const sealNames =', 'function pack(', 'const inOrder =', 'const ORDERED =', 'function castOrder(', 'const chosenOnly =', 'const played ='].map(s => pick(edit, s)), ...['const teamKey =', 'const teamId ='].map(s => pick(base, s)), pick(linked, 'const bareModel =')];
vm.runInContext([...parts, 'this.x = {played, unpack};'].join('\n'), box);
const {played, unpack} = box.x, plain = x => JSON.parse(JSON.stringify(x));

const team = (...keys) => ({characters: keys.map(key => ({key})), rounds: Array(6).fill('anastasya skill[unseal=2]'), dry: false});
const keysOf = m => m.characters.map(x => x.key).join();

// a team of the Base is played in the order of the Base, whatever the order on the page, and the seals stay with their characters
const usual = team('anastasya', 'yaemiko', 'danica', 'odette'), moved = unpack(usual);
moved.characters.reverse();
assert.deepEqual(plain(played(usual)), usual);
assert.deepEqual(plain(played(moved)), usual);
// any other team has one order too
assert.deepEqual(plain(played(team('odette', 'mitya', 'anastasya'))).characters, plain(played(team('mitya', 'anastasya', 'odette'))).characters);
// beside another version of the team, those who are in both keep their slots, and the newcomer takes the free one
assert.equal(keysOf(played(team('mitya', 'odette', 'danica', 'anastasya'), played(usual))), 'anastasya,mitya,danica,odette');
assert.equal(keysOf(played(team('odette', 'danica'), played(usual))), 'danica,odette');
// Chiori gives the field to the next character, so her team is played as it stands
assert.equal(keysOf(played(team('odette', 'chiori', 'albedo'))), 'odette,chiori,albedo');
console.log('ok');
