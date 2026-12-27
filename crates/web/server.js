// The only code of the site that runs on Cloudflare (wrangler.jsonc, docs/site.md). Files are served without it; it answers
// /enka/<UID> with the character showcase of a player, because Enka.Network does not answer pages of other sites.
// It keeps nothing: the player's browser holds the answer for as long as Enka asks not to repeat the question.

const reply = (status, body, headers = {}) => new Response(typeof body === 'string' ? body : JSON.stringify(body), {status, headers: {'Content-Type': 'application/json; charset=utf-8', 'X-Content-Type-Options': 'nosniff', 'Cache-Control': 'no-store', ...headers}});

export default {
  async fetch(request, env) {
    const path = new URL(request.url).pathname;
    if (!path.startsWith('/enka/')) return env.ASSETS.fetch(request);
    const uid = /^\/enka\/(\d{9,10})$/.exec(path)?.[1];
    if (request.method !== 'GET') return reply(405, {code: 'method'}, {Allow: 'GET'});
    // for the pages of this site only: others should ask Enka themselves
    if ((request.headers.get('Sec-Fetch-Site') ?? 'same-origin') !== 'same-origin') return reply(403, {code: 'foreign'});
    if (!uid) return reply(400, {code: 'wrong_uid'});
    let r, v;
    try {
      r = await fetch(`https://enka.network/api/uid/${uid}/`, {headers: {'User-Agent': 'genshin-team-calculator'}, signal: AbortSignal.timeout(20000)});
      v = await r.json().catch(() => null);
    } catch { return reply(504, {code: 'upstream_timeout'}); }
    if (!r.ok) return reply(r.status, {code: String(v?.code || (r.status === 429 ? 'upstream_busy' : 'upstream_fail'))});
    // only what the page reads: no signature, no profile of the owner
    const wait = Math.max(0, Math.min(3600, Math.round(+v?.ttl) || 60));
    return reply(200, {nickname: v?.playerInfo?.nickname, avatarInfoList: (v?.avatarInfoList || []).map(({avatarId, propMap, talentIdList, skillDepotId, skillLevelMap, equipList}) => ({avatarId, propMap, talentIdList, skillDepotId, skillLevelMap, equipList}))}, {'Cache-Control': `private, max-age=${wait}`});
  },
};
