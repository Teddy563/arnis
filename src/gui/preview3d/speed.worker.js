// The speed test: the generator builds the same small tile (data/speed.bin) again and again for 2.5 s. -> ms per tile
import { parseData, applyData } from './engine/lite/data.js';
onmessage = async ({ data: { module, data, input } }) => {
  try {
    const ex = (await WebAssembly.instantiate(module, {})).exports;
    applyData(ex, parseData(data));
    const dv = new DataView(input), at = [0, 4, 8, 12].map((o) => dv.getInt32(o, true)), body = new Uint8Array(input, 16);   // cx, cz, w, h (chunks), then the MPIN
    const run = () => {
      const p = ex.alloc(body.length); new Uint8Array(ex.memory.buffer, p, body.length).set(body);
      const r = ex.generate_chunks(...at, 2, p, body.length); ex.dealloc(p, body.length);
      if (!r) throw new Error('speed test tile failed');
    };
    run();   // the first call is warm-up: the engine is still compiling its hot paths
    const t0 = performance.now(); let n = 0;
    while (performance.now() - t0 < 2500) { run(); n++; }
    postMessage({ ms: (performance.now() - t0) / n });
  } catch (e) { postMessage({ error: String((e && e.message) || e) }); }
};
