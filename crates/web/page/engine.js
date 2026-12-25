// Модуль ананке и пронойи: вопрос и ответ — обычные объекты. Годится и потоку браузера, и Node.
async function engine(bytes, now) {
  const { instance } = await WebAssembly.instantiate(bytes, { env: { now } });
  const x = instance.exports, text = () => new TextDecoder().decode(new Uint8Array(x.memory.buffer, x.out(), x.out_len()).slice());
  return ask => {
    const b = new TextEncoder().encode(JSON.stringify(ask)), p = x.room(b.length);
    new Uint8Array(x.memory.buffer, p, b.length).set(b);
    try { x.ask(p, b.length); } catch (e) { throw new Error(text() || String(e)); }
    const r = JSON.parse(text());
    if (r && r.error) throw new Error(r.error);
    return r;
  };
}
if (typeof module !== 'undefined') module.exports = engine;
