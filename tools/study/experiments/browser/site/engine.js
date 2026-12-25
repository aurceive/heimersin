// общее для Node и браузера
async function engine(bytes) {
  const { instance, module } = await WebAssembly.instantiate(bytes, {});
  const x = instance.exports;
  const put = s => { const b = new TextEncoder().encode(s), p = x.room(b.length); new Uint8Array(x.memory.buffer, p, b.length).set(b); return [p, b.length]; };
  return {
    score(src, from, n) { const [p, l] = put(src), o = x.room(8 * n + 8), q = (o + 7) & ~7; x.score(p, l, from, n, q); return Array.from(new Float64Array(x.memory.buffer, q, n)); },
    descend(src, seed) { const [p, l] = put(src); const d = x.descend(p, l, seed); return [d, new TextDecoder().decode(new Uint8Array(x.memory.buffer, x.text(), x.text_len()).slice())]; },
    mb: () => x.memory.buffer.byteLength / 1048576,
  };
}
if (typeof module !== 'undefined') module.exports = engine;
