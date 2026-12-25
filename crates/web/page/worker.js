// Поток поиска: свой экземпляр модуля. Сообщения — { id, bytes, begun } для начала, { id, ask } — вопрос.
importScripts('engine.js');
let ask, begun = 0;
onmessage = async ({ data: m }) => {
  try {
    if (m.bytes) {
      begun = m.begun;
      ask = await engine(m.bytes, () => (performance.timeOrigin + performance.now() - begun) / 1000);
      postMessage({ id: m.id });
    } else postMessage({ id: m.id, r: ask(m.ask) });
  } catch (e) { postMessage({ id: m.id, error: e.message }); }
};
