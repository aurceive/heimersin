'use strict';
// What was saved, shared or bookmarked under earlier names stays readable (docs/terms.md). Nothing is rewritten in place:
// old data is renamed as it is read and is stored under the new names at its next save. Loaded before everything else.

const OLD_NAMES = {heroes: 'characters', hero: 'character', circles: 'rounds', squad: 'team'};
/** The same JSON with the present names of its fields. */
function modern(v) {
  if (Array.isArray(v)) return v.map(modern);
  if (!v || typeof v !== 'object') return v;
  return Object.fromEntries(Object.entries(v).map(([k, x]) => [Object.hasOwn(OLD_NAMES, k) ? OLD_NAMES[k] : k, modern(x)]));
}

/** `#squads?h=…`, `#squad/<team>` and `#heroes` as their present addresses. */
const modernHash = hash => hash.replace(/^#squads(?=$|\?)/, '#base').replace(/^#squad\//, '#base/').replace(/^#heroes(?=$|[/?])/, '#characters')
  .replace(/^(#base\?(?:[^#]*&)?)h=/, '$1c=');
function renameAddress() {
  if (modernHash(location.hash) !== location.hash) history.replaceState(null, '', modernHash(location.hash));
}
renameAddress();
// registered first, so the page is already drawn from the new address
addEventListener('hashchange', renameAddress);
