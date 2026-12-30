'use strict';
// Calculations in this browser: workers with the ananke module (docs/browser.md). They run while the tab is open, on any page.

const counting = {on: false, title: '', href: '', done: 0, all: 0, last: null, error: ''};
let onCount = () => {};
let pool = null;

/** Workers, each with its own module instance. A crashed one is replaced. */
function makePool() {
  const n = Math.max(1, Math.min(10, (navigator.hardwareConcurrency || 4) - 2));
  const bytes = fetch('/engine.wasm').then(async r => { if (!r.ok) throw new Error(T(await r.text())); return r.arrayBuffer(); });
  /** `begun`: from when the module's clock counts, ms since 1970. */
  const make = async (begun = performance.timeOrigin) => {
    const w = new Worker('/worker.js'), wait = new Map();
    let k = 0, ended = false;
    w.onmessage = ({data}) => { const p = wait.get(data.id); wait.delete(data.id); data.error ? p[1](new Error(data.error)) : p[0](data.r); };
    w.onerror = () => { for (const p of wait.values()) p[1](new Error(T('The worker stopped'))); wait.clear(); };
    // a worker that was stopped would never answer
    const send = m => new Promise((ok, no) => { if (ended) return no(new Error(T('The worker stopped'))); m.id = ++k; wait.set(m.id, [ok, no]); w.postMessage(m); });
    await send({bytes: (await bytes).slice(0), begun});
    return {ask: a => send({ask: a}), start: t => send({begun: t}), end: () => { ended = true; w.terminate(); for (const p of wait.values()) p[1](new Error(T('The worker stopped'))); wait.clear(); }};
  };
  return {n, make, free: []};
}
/** One question to the module; the worker then goes back to the pool. After `limit` seconds it is stopped. */
async function engineAsk(a, limit) {
  pool ||= makePool();
  const w = pool.free.pop() || await pool.make();
  let timer;
  try {
    const r = await (limit ? Promise.race([w.ask(a), new Promise((_, no) => { timer = setTimeout(() => no(new Error(T('The calculation took too long and was stopped: check the loops in the rotation'))), limit * 1000); })]) : w.ask(a));
    pool.free.push(w);
    return r;
  } catch (e) {
    // after a failed fight the module's state is unknown
    w.end();
    throw e;
  } finally {
    clearTimeout(timer);
  }
}

/** Work in batches: `next()` gives the next jobs, `run(job)` does one. Ends when there are no jobs or Stop is pressed. */
async function countAll(title, next, run) {
  if (counting.on) throw new Error(T('A calculation is already running: {0}', counting.title));
  Object.assign(counting, {on: true, title, href: location.hash, done: 0, all: 0, last: null, error: ''});
  onCount();
  try {
    for (;;) {
      const jobs = await next();
      if (!jobs.length || !counting.on) break;
      counting.all += jobs.length;
      onCount();
      pool ||= makePool();
      await Promise.all(Array.from({length: Math.min(pool.n, jobs.length)}, async () => {
        while (counting.on && jobs.length) {
          const j = jobs.shift();
          try { counting.last = await run(j); } catch (e) { counting.error = e.message; }
          counting.done++;
          onCount();
        }
      }));
      if (!counting.on) break;
    }
  } catch (e) {
    counting.error = e.message;
  } finally {
    counting.on = false;
    onCount(true);
  }
}
const stopCount = () => { counting.on = false; onCount(); };
