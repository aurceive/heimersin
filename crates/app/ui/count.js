'use strict';
// Расчёты в этом браузере: потоки с модулем ананке (docs/browser.md). Идут, пока открыта вкладка, на любой странице.

const counting = {on: false, title: '', done: 0, all: 0, last: null, error: ''};
let onCount = () => {};
let pool = null;

/** Потоки, у каждого свой экземпляр модуля. Упавший заменяется новым. */
function makePool() {
  const n = Math.max(1, Math.min(10, (navigator.hardwareConcurrency || 4) - 2));
  const bytes = fetch('/engine.wasm').then(async r => { if (!r.ok) throw new Error(await r.text()); return r.arrayBuffer(); });
  const make = async () => {
    const w = new Worker('/worker.js'), wait = new Map();
    let k = 0;
    w.onmessage = ({data}) => { const p = wait.get(data.id); wait.delete(data.id); data.error ? p[1](new Error(data.error)) : p[0](data.r); };
    w.onerror = () => { for (const p of wait.values()) p[1](new Error('поток остановился')); wait.clear(); };
    const send = m => new Promise((ok, no) => { m.id = ++k; wait.set(m.id, [ok, no]); w.postMessage(m); });
    await send({bytes: (await bytes).slice(0), begun: performance.timeOrigin});
    return {ask: a => send({ask: a}), end: () => w.terminate()};
  };
  return {n, make, free: []};
}
/** Один вопрос модулю; поток потом возвращается. */
async function engineAsk(a) {
  pool ||= makePool();
  const w = pool.free.pop() || await pool.make();
  try {
    const r = await w.ask(a);
    pool.free.push(w);
    return r;
  } catch (e) {
    // после ошибки боя состояние модуля неизвестно
    w.end();
    throw e;
  }
}

/** Считать порциями: `next()` — следующие задания, `run(задание)` — одно. Кончается, когда заданий нет или нажали «Остановить». */
async function countAll(title, next, run) {
  if (counting.on) throw new Error('Уже идёт расчёт: ' + counting.title);
  Object.assign(counting, {on: true, title, done: 0, all: 0, last: null, error: ''});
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
