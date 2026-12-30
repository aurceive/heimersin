'use strict';
// Calculations in this browser: workers with the ananke module (docs/browser.md). They run while the tab is open, on any page.

const counted = new Map(); // by key: {turn, stop, done, all, error}, of this page session
/** One that runs or waits now. */
const countOn = c => !!c && ['running', 'paused', 'waiting'].includes(c.turn.state);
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

/** Work in batches in its turn: `next()` gives the next jobs, `run(job)` does one. Ends when there are no jobs or it is stopped.
    `about`: {key, name(), about(), href}. */
async function countAll({key, ...about}, next, run) {
  if (countOn(counted.get(key))) return;
  const c = {turn: {...about, part: () => c.all ? c.done / c.all : 0, count: () => T('{0} of {1}', c.done, c.all), here: () => location.hash === about.href}, stop: false, done: 0, all: 0, error: ''};
  counted.set(key, c);
  const turn = enterLine(c.turn);
  onCount(false, true);
  if (!await turn) { counted.delete(key); onCount(false, true); return; }
  onCount(false, true);
  try {
    while (!c.stop) {
      const jobs = await next();
      if (!jobs.length || c.stop) break;
      c.all += jobs.length;
      onCount();
      pool ||= makePool();
      await Promise.all(Array.from({length: Math.min(pool.n, jobs.length)}, async () => {
        for (;;) {
          await lineGate(c.turn);
          if (c.stop || !jobs.length) break;
          try { await run(jobs.shift()); } catch (e) { c.error = e.message; }
          c.done++;
          onCount();
        }
      }));
    }
  } catch (e) {
    c.error = e.message;
  } finally {
    leaveLine(c.turn, {quiet: c.stop});
    onCount(true);
  }
}
function stopCount(c) {
  if (c.turn.state === 'waiting') return cancelTurn(c.turn);
  c.stop = true;
  openGate(c.turn);
  onCount(false, true);
}
