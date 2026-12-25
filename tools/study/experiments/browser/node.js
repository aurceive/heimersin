const fs = require('fs'), engine = require('./site/engine.js');
(async () => {
  const e = await engine(fs.readFileSync('site/probe.wasm'));
  for (const q of ['user', 'varka', 'flins', 'sandrone', 'mitya', 'mizuki']) {
    const s = fs.readFileSync(`site/${q}.txt`, 'utf8'); e.score(s, 0, 20);
    const t = performance.now(), v = e.score(s, 0, 300), ms = performance.now() - t;
    const b = fs.readFileSync(`site/${q}.txt.bits`, 'utf8').split('\n'), w = new DataView(new ArrayBuffer(8));
    const same = v.filter((x, i) => (w.setFloat64(0, x), w.getBigUint64(0).toString(16).padStart(16, '0')) === b[i]).length;
    let err = 0; v.forEach((x, i) => { w.setBigUint64(0, BigInt('0x' + b[i])); err = Math.max(err, Math.abs(x / w.getFloat64(0) - 1)); });
    console.log(q, (v.reduce((a, x) => a + x) / 300).toFixed(0), 'DPS', (ms / 300).toFixed(2), 'мс на бой; побитно совпало', same, 'из 300, наибольшее отличие', err.toExponential(1), 'память', e.mb().toFixed(0), 'МБ');
  }
  const s = fs.readFileSync('site/user.txt', 'utf8'), t = performance.now(), [d, x] = e.descend(s, 3);
  console.log('спуск', d.toFixed(3), ((performance.now() - t) / 1000).toFixed(1), 'с, память', e.mb().toFixed(0)); console.log(x);
})();
