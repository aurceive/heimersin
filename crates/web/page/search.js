// Поиск с нуля в браузере: распорядитель — в одном потоке, работники — в остальных.
// task — { src, carry, ready, lag, walk }; said(строка), best({ dps, file }) — по ходу. Ответ — { file, sure }.
async function search(bytes, task, { secs = 60, seed = 1, threads = Math.max(1, navigator.hardwareConcurrency - 2), said = () => {}, best = () => {}, stop = () => false } = {}) {
  const begun = performance.timeOrigin + performance.now(), now = () => (performance.timeOrigin + performance.now() - begun) / 1000;
  const all = new Set();
  const make = async () => {
    const w = new Worker('worker.js'), wait = new Map();
    let n = 0;
    all.add(w);
    w.onmessage = ({ data }) => { const [ok, no] = wait.get(data.id); wait.delete(data.id); data.error ? no(new Error(data.error)) : ok(data.r); };
    const send = m => new Promise((ok, no) => { m.id = ++n; wait.set(m.id, [ok, no]); w.postMessage(m); });
    await send({ bytes, begun });
    await send({ ask: { task } });
    return { ask: a => send({ ask: a }), end: () => { w.terminate(); all.delete(w); } };
  };
  try {
    const chief = await make();
    await chief.ask({ lead: { secs, seed, threads } });
    let end = null, wake = [];
    const one = async () => {
      let w = await make();
      while (!end && !stop()) {
        const o = await chief.ask({ next: now() });
        if (o?.over) break;
        if (!o) { await new Promise(ok => { wake.push(ok); setTimeout(ok, 200); }); continue; }
        // упавший бой роняет только этот поток: его заменяет новый
        const got = await w.ask({ work: o }).catch(async e => { said(`задание не вышло: ${e.message}`); w.end(); w = await make(); return 'Nothing'; });
        const r = await chief.ask({ done: { id: o.id, got, now: now() } });
        r.said.forEach(said);
        if (r.best) best(r.best);
        if (r.end) end = r.end;
        wake.splice(0).forEach(f => f());
      }
    };
    await Promise.all(Array.from({ length: threads }, one));
    return end;
  } finally { all.forEach(w => w.terminate()); }
}
