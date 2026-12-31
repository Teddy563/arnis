// World size and generation time of the native build, before it starts.
// Fitted to 12 release-binary runs on local OSM files (no terrain, no download, 6 threads): 0.25 to 9 km2, 5 to 23 s,
// Java 16.3 to 17.4 MB per km2 at scale 1, Bedrock 4.9, memory 210 to 650 MB.
// The corrected time during a run is the main window's own countdown (main.js updateEta).
export const REF_MS = 1150;   // ms per speed-test tile on that desktop (headless Chromium, 6 threads, under load)
const KEY = 'arnis.preview3d.speed';

/** ms per test tile on this device, measured once per generator version and kept here; never sent anywhere */
export async function speed(gen) {
  try { const s = JSON.parse(localStorage.getItem(KEY)); if (s && s.wasm === gen.wasm && s.ms > 0) return s.ms; } catch { /* measure */ }
  const input = await (await fetch(new URL('./data/speed.bin', import.meta.url))).arrayBuffer();
  const ms = await new Promise((res, rej) => {
    const w = new Worker(new URL('./speed.worker.js', import.meta.url), { type: 'module' });
    w.onmessage = ({ data }) => { w.terminate(); if (data.error) rej(new Error(data.error)); else res(data.ms); };
    w.onerror = (e) => { w.terminate(); rej(new Error(e.message)); };
    w.postMessage({ module: gen.module, data: gen.data, input });
  });
  try { localStorage.setItem(KEY, JSON.stringify({ wasm: gen.wasm, ms })); } catch { /* measured again next time */ }
  return ms;
}

/** o: {km2, format: 'java' | 'bedrock', scale, ms (speed()), cores} -> {mb: [lo, hi], secs: [lo, hi], memMB} */
export function estimate({ km2, format = 'java', scale = 1, ms = REF_MS, cores = 6 }) {
  const a = km2 * scale * scale;   // world area in blocks grows with the square of the scale
  const mb = a * (format === 'bedrock' ? 4.9 : 16.8);
  const slow = ms / REF_MS, few = (6 / Math.min(6, Math.max(1, cores))) ** 0.7;   // single-thread speed for everything, core count for the part that grows with the area
  // the time range is wide on purpose: how dense the place is moves it by 3x, and that is not known before the download
  return { mb: [mb * 0.8, mb * 1.2], secs: [(3.5 + 0.35 * a * few) * slow, (6 + 2.2 * a * few) * slow], memMB: 250 + 45 * a };
}

// ---- the download, counted into the one time ----
// shortcut: how much a run downloads is assumed (3 MB + 3 MB per km2 on the wire), not measured; measure native runs to fix it
const NET = 'arnis.preview3d.net', DEFAULT_BPS = 10e6 / 8;
/** bytes per second from what this window and its frames have loaded already (map tiles, packs); 10 Mbit/s until there is a value */
export function netSpeed(win = window) {
  const spans = []; let bytes = 0;
  const walk = (w) => {
    try {
      for (const r of w.performance.getEntriesByType('resource')) if (r.transferSize > 10000 && r.duration > 0) { bytes += r.transferSize; spans.push([r.startTime + w.performance.timeOrigin, r.responseEnd + w.performance.timeOrigin]); }
      for (let i = 0; i < w.frames.length; i++) walk(w.frames[i]);
    } catch { /* another origin's frame */ }
  };
  walk(win);
  if (bytes > 2e5) {
    spans.sort((a, b) => a[0] - b[0]); let ms = 0, end = 0;
    for (const [a, b] of spans) { ms += Math.max(0, b - Math.max(a, end)); end = Math.max(end, b); }
    const bps = bytes / (ms / 1000);
    try { localStorage.setItem(NET, String(bps)); } catch { /* measured again */ }
    return bps;
  }
  try { return +localStorage.getItem(NET) || DEFAULT_BPS; } catch { return DEFAULT_BPS; }
}
/** [lo, hi] seconds as one rounded range */
export function timeText([lo, hi]) {
  if (hi < 90) { const a = Math.max(5, Math.floor(lo / 5) * 5), b = Math.ceil(hi / 5) * 5; return a >= b ? `about ${b} s` : `${a} to ${b} s`; }
  const a = Math.max(1, Math.round(lo / 60)), b = Math.ceil(hi / 60); return a >= b ? `about ${b} min` : `${a} to ${b} min`;
}
/** what the generation card says about a selection: {time, tooBig: largest km2 this device takes, or null} */
export function cardEstimate({ km2, format, scale, phone, cores, bps }) {
  let ms = REF_MS;
  try { const s = JSON.parse(localStorage.getItem(KEY)); if (s && s.ms > 0) ms = s.ms; } catch { /* the reference speed until 3D was used once */ }
  const o = { km2, format, scale, ms, cores }, e = estimate(o), dl = (3 + 3 * km2 * scale * scale) * 1e6 / bps;
  e.secs = [e.secs[0] + dl * 0.7, e.secs[1] + dl * 1.5];
  const cap = phone ? PHONE_MAX_KM2 / (scale * scale) : Infinity;
  return { mb: e.mb, time: timeText(e.secs), tooBig: km2 > cap || overLimit(e, { phone }) ? Math.min(cap, largest(o, { phone })) : null };
}

// Most a phone is offered, at scale 1. Not measured on a phone: on a desktop, 9 km2 of dense city
// (Bedrock, 4 threads) peaked at 810 MB, and phones stop apps near 1.5 to 2 GB, the webview included.
export const PHONE_MAX_KM2 = 9;
if (typeof window !== 'undefined') window.arnisPhoneMaxKm2 = PHONE_MAX_KM2; // for js/mini-mode.js
export const PHONE_MEM_MB = 1500, DESKTOP_MEM_MB = 6000, MAX_SECS = 15 * 60;
/** why this device should not build it, or '' */
export function overLimit(e, { phone, freeMB }) {
  if (e.memMB > (phone ? PHONE_MEM_MB : DESKTOP_MEM_MB)) return 'memory';
  if (freeMB != null && e.mb[1] * 1.5 > freeMB) return 'storage';
  if (e.secs[1] > MAX_SECS) return 'time';
  return '';
}
/** the largest area (km2) this device takes; 0 when even a small one does not fit */
export function largest(o, device) {
  let lo = 0, hi = 1000;
  for (let i = 0; i < 40; i++) { const km2 = (lo + hi) / 2; if (overLimit(estimate({ ...o, km2 }), device)) hi = km2; else lo = km2; }
  return lo < 0.05 ? 0 : lo;
}
