importScripts('engine.js');
let e;
onmessage = async ({ data: m }) => {
  const t = performance.now();
  let r;
  try {
  if (m.do === 'load') { e = await engine(m.bytes); r = 0; }
  if (m.do === 'score') r = e.score(m.src, m.from, m.n);
  if (m.do === 'descend') r = e.descend(m.src, m.seed);
  } catch (x) { return postMessage({ id: m.id, error: String(x) }); } // после этого поток заменяют новым
  postMessage({ id: m.id, r, ms: performance.now() - t, mb: e.mb() });
};
