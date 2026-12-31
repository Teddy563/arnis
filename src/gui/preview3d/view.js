// The tilted map: the web viewer's engine (engine/, copied unchanged by tools/preview3d_bundle.py), with the flat map's tiles
// as the ground around the built square. Adapted from the viewer's one-place view (earth/embed.js).
import { makeScene, D2R } from './engine/explore/scene.js';
import { COLORS18 } from './engine/explore/colors18.js';
import { tier } from './engine/lite/tier.js';
import { LitePool } from './engine/lite/pool.js';
import { popts } from './engine/lite/popts.js';
import { Packs } from './engine/lite/packs.js';
import { RangeFetcher } from './engine/lite/pmtiles.js';
import { datumOf } from './relief.js';
import { mergeGlass } from './glass.js';
import { isShape, distances } from './mask.js';
import { BufferGeometry, BufferAttribute, Mesh, MeshBasicMaterial, DoubleSide, Texture, SRGBColorSpace, Matrix4, DataTexture, Color } from './engine/vendor/three.module.min.js';
import { DATA } from './config.js';

const FOV = 30, MAX_MOVE = 1500;
const RedFormat = 1028, FloatType = 1015, NoBlending = 0, CustomBlending = 5, OneFactor = 201, OneMinusDstAlphaFactor = 207;   // three.js's numbers; the vendored build exports only some names
const get = async (u, as = 'json') => { const r = await fetch(u); if (!r.ok) throw new Error(`${u}: HTTP ${r.status}`); return r[as](); };

/** the bundled generator, compiled: {wasm (version), wasmUrl, module, data} */
export async function generator() {
  const wasmUrl = new URL('./engine/wasm/arnis_lite.wasm', import.meta.url).href;
  const [bytes, data] = await Promise.all([get(wasmUrl, 'arrayBuffer'), get(wasmUrl.replace(/wasm$/, 'data'), 'arrayBuffer')]);
  const module = await WebAssembly.compile(bytes);
  const v = (await WebAssembly.instantiate(module, {})).exports.engine_version();
  return { wasm: `${Math.floor(v / 10000)}.${Math.floor(v / 100) % 100}.${v % 100}`, wasmUrl, module, data };
}

/**
 * The land round a place, drawn over the flat map's own tiles. The map page owns the camera:
 * set({lat, lon, zoom, yaw, pitch, picked: [ring [[lat, lon], ...]], ground: [{url, n, w, s, e, level}]}); pitch 90 = lying flat, exactly the flat map.
 */
export async function startView({ canvas, lat, lon, gen }) {
  const [info, colors, latest] = await Promise.all([get(new URL('./engine/info.json', import.meta.url)), get(new URL('./engine/colors.json', import.meta.url)), get(`${DATA}/latest.json`)]);
  const manifest = await get(`${DATA}/lite/${latest.dataset}/manifest.json`);
  for (const k in COLORS18) colors[k] ??= COLORS18[k];
  const M0 = Math.log(Math.tan(Math.PI / 4 + info.lat0 * D2R / 2));
  const toBlock = (la, lo) => [info.rk * (lo - info.lon0) * D2R, info.rk * (M0 - Math.log(Math.tan(Math.PI / 4 + la * D2R / 2)))];
  const perMetre = Math.cos(info.lat0 * D2R) / Math.cos(lat * D2R);   // the world is one Mercator map: blocks per metre follow the latitude
  const [sx, sz] = toBlock(lat, lon).map(Math.round), anchor = { x: sx, z: sz };
  const phone = tier.phone || Math.min(screen.width, screen.height) < 600;
  const N = phone ? 6 : 10, half = N * 32;   // tiles (64 blocks) a side of the square built round the view when nothing is picked
  const MAX_TILES = +new URLSearchParams(location.search).get('max') || (phone ? 36 : 280), LOD_NEAR = +new URLSearchParams(location.search).get('near') || 700;

  // pixels per CSS pixel: sharp when the picture rests, fewer while it is being turned or moved
  const FULL = Math.min(devicePixelRatio || 1, 1.5), MOVING = Math.min(FULL, 0.85);
  globalThis.__meshers = phone ? Math.max(1, Math.min(2, (navigator.hardwareConcurrency || 4) >> 1)) : Math.max(2, Math.min(4, (navigator.hardwareConcurrency || 4) - 6));
  const sc = makeScene(canvas, info, colors, { overlay: true, haze: true, evt: false, fov: FOV, dpr: FULL, api: '' });
  const { camera, lod, renderer } = sc, U = lod.mat.uniforms;
  sc.shadow.size = 0; renderer.shadowMap.enabled = false;
  renderer.setClearColor(0, 0);
  lod.buildMs = 0;   // the squares have their own arrival below
  lod.hold = null; lod.protoCovers = null; lod.hideNear = 0;
  lod.updDisc = () => { U.uDisc.value.z = 1e9; U.uDiscF.value.z = 1e9; };
  if (U.uVan) U.uVan.value = 1; if (U.uLightOn) U.uLightOn.value = 0; if (U.uSkyMul) U.uSkyMul.value.set(1, 1, 1); if (U.uNightV) U.uNightV.value = 0;
  sc.setTextured(false);   // flat colours and the viewer's own drawn layers: the texture loader is never started

  const cu = { value: { x: 0, y: 0, z: half, w: half } };   // the built rectangle: centre, half width, half depth
  const picked = { value: { x: 0, y: 0, z: 1e6, w: 1e6 } };   // the picked area's box as centre and half sizes (huge: none)
  const sel = { x: 0, y: 0, z: 0, w: 0 }, street = { value: info.seaY }, gnd = { value: new DataTexture(new Float32Array([-1e6]), 1, 1, RedFormat, FloatType) }, gndBox = { value: { x: 0, y: 0, z: 1, w: 1 } }, fade = { value: (phone ? 20 : 40) * perMetre };   // sel: the picked area's box, anchor relative (empty: none)
  gnd.value.needsUpdate = true;   // until the ground is known: none, the street level stands in
  // a polygon's own distance field (mask.js); poly 0: the box above is the shape
  const poly = { value: 0 }, selD = { value: new DataTexture(new Float32Array([0]), 1, 1, RedFormat, FloatType) }, selG = { value: { x: 0, y: 0, z: 1, w: 1 } };
  const SELA = `uniform float uPoly; uniform vec4 uSelG; uniform sampler2D uSelD;
      float selAlpha(vec2 p) {
        float d = uPoly > 0.5 ? texture2D(uSelD, (p - uSelG.xy) / uSelG.zw).r : length(max(abs(p - uSelB.xy) - uSelB.zw, 0.0));
        return 1.0 - smoothstep(0.0, uFadeW, d);
      }`;
  // the soft edge round a picked area: a tenth of its width, at most 60 blocks
  const EDGE = () => (sel.z > sel.x ? Math.min(60, (sel.z - sel.x) / 10) : (phone ? 20 : 40) * perMetre);
  for (const m of new Set([lod.mat, lod.ghostMat, lod.animMat, lod.waterMat, lod.gpuMat, lod.ghostGpuMat, ...lod.packedOf.values()])) {   // packedOf: the materials the block tiles are really drawn with
    if (!m || !m.fragmentShader.includes('varying vec3 vW') || !m.fragmentShader.includes('void main() {')) continue;
    // vanilla daylight: the lightmap (noon, default brightness) with the mesher's smooth vertex light
    if (m.uniforms.uLM) m.uniforms.uLM.value = 1;
    m.uniforms.uClipB = cu; m.uniforms.uFadeW = fade; m.uniforms.uStreet = street; m.uniforms.uGnd = gnd; m.uniforms.uGndBox = gndBox; m.uniforms.uSelB = picked; m.uniforms.uPoly = poly; m.uniforms.uSelD = selD; m.uniforms.uSelG = selG;
    // After the viewer's own shading, only the alpha: full inside the picked area, a clean fade just outside it. Solid
    // blocks write theirs without blending, so only the surface in front shows (no dither, no layers shining through);
    // the flat map's sheets are then laid behind them. Water keeps its own blending.
    const own = m.transparent;
    if (!own) m.blending = NoBlending;
    m.fragmentShader = m.fragmentShader.replace('void main() {', 'void main0() {') + `
      uniform vec4 uClipB; uniform float uFadeW;
      uniform vec4 uSelB, uGndBox; uniform sampler2D uGnd; ${SELA}
      void main() {
        main0();
        float in0 = min(uClipB.z - abs(vW.x - uClipB.x), uClipB.w - abs(vW.z - uClipB.y));
        if (in0 < 0.0) discard;
        float a = uSelB.z > 1e5 ? clamp(in0 / uFadeW, 0.0, 1.0) : selAlpha(vW.xz);
        if (a <= 0.004) discard;${own || !m.fragmentShader.includes('vN') ? '' : `
        if (a < 0.999 && abs(vN.y) < 0.5 && vW.y < texture2D(uGnd, (vW.xz - uGndBox.xy) / uGndBox.zw).r - 4.0) discard;   // the cut sides of the hills at the edge: they would hang as a curtain`}
        ${own ? 'gl_FragColor.a *= a;' : 'gl_FragColor = vec4(gl_FragColor.rgb * a, a);'}
      }`;
    // outside the picked area buildings also sink into the ground, so the edge shows no cut-open rows and no walls in streaks
    if (m.vertexShader.includes('vW = ')) m.vertexShader = m.vertexShader.replace('void main() {', 'void main0() {') + `
      uniform vec4 uSelB, uGndBox; uniform float uFadeW, uStreet; uniform sampler2D uGnd; ${SELA}
      void main() {
        main0();
        float a = uSelB.z > 1e5 ? 1.0 : selAlpha(vW.xz);
        if (a < 0.999 && !(gl_Position.z == 2.0 && gl_Position.w == 1.0)) {
          float g = texture2D(uGnd, (vW.xz - uGndBox.xy) / uGndBox.zw).r;   // the ground there: hills stay, what stands on them sinks
          if (g < -1e5) g = uStreet;
          if (vW.y > g) gl_Position = projectionMatrix * viewMatrix * vec4(vW.x, g + (vW.y - g) * a, vW.z, 1.0);
        }
      }`;
    m.needsUpdate = true;
  }

  // the viewer's pool takes its generator and data set from here instead of loading latest.json's wasm from the server
  const hint = new URLSearchParams(location.search).get('hint')?.split(',').map(Number);   // the picked area: south, west, north, east
  const box = hint && [...toBlock(hint[2], hint[1]), ...toBlock(hint[0], hint[3])].map(Math.round);
  globalThis.__liteBoot = { base: DATA, workers: [], cfg: Promise.resolve({ base: DATA, latest, manifest, ...gen, hint: box }) };
  // the app's settings the generator knows (button.js), as lines of its options
  popts.extra = new URLSearchParams(location.search).get('opts') || '';
  lod.capTiles = MAX_TILES * 2 + 40;   // none of the area is dropped again
  lod.keepGlass = true;   // glass.js
  localStorage.setItem('earth.savedcap', '0.5');   // the engine's three stores together: 500 MB, the oldest out first
  // hills: the generator's world is 1 block to 2.35 m, the generated one 1 to a metre times Terrain Height (relief.js)
  if (!popts.extra.includes('flat=on')) {
    const times = +(/terrain=([\d.]+)/.exec(popts.extra)?.[1] || 1), n = 2 ** 12;
    const px = (lon + 180) / 360 * n, py = (1 - Math.asinh(Math.tan(lat * D2R)) / Math.PI) / 2 * n;
    const dem = await new Packs(DATA, latest, manifest, new RangeFetcher()).getTileShared('dem', 12, Math.floor(px), Math.floor(py)).catch(() => null);
    if (dem) popts.extra += `relief=${(2.35 * times).toFixed(3)},${await datumOf(dem, px % 1, py % 1).catch(() => 0)}\n`;
  }
  popts.build = gen.data.byteLength;   // another generator, other squares in the cache
  const pool = new LitePool({ lod, base: DATA, onChange: () => { dirty = 20; } });
  await pool.init(); globalThis.__lite = pool; pool.preview = false;
  const covered = pool.covers(lon, lat);

  // ---- the square: its tiles follow the look point, never further than 1.5 km from where 3D was switched on ----
  const view = { x: sx, z: sz, yaw: 0, pitch: 90, zoom: 16 };
  let tiles = [], cx = 0, cz = 0, hw = half, hd = half, clipped = false, key = '', yG = info.seaY, yTo = null, held = false, dirty = 40, levelled = '';
  // the picked area's squares first, from its centre outwards; the land round it after them
  const order = () => {
    const s = sel, any = s.z > s.x, mx = any ? (s.x + s.z) / 2 + anchor.x : cx, mz = any ? (s.y + s.w) / 2 + anchor.z : cz;
    for (const t of tiles) {
      const x = t.tx * 64 - anchor.x, z = t.tz * 64 - anchor.z, inside = any && x < s.z && x + 64 > s.x && z < s.w && z + 64 > s.y;
      t.g = inside ? 'picked' : (t.tx >> 2) + ',' + (t.tz >> 2); t.dist = Math.hypot(t.tx * 64 + 32 - mx, t.tz * 64 + 32 - mz);
    }
    tiles.sort((a, b) => (b.g === 'picked') - (a.g === 'picked') || a.dist - b.dist);
    pool.look = inView(mx, mz) ? { x: mx, z: mz } : { x: cx, z: cz };
  };
  const inView = (x, z) => Math.abs(x - cx) < hw && Math.abs(z - cz) < hd;
  // What gets built, in tiles. A picked area: its own squares; larger than the limit, its middle. Nothing picked (or looking elsewhere): a square at the view.
  const area = () => {
    const s = sel;
    if (s.z > s.x) {
      const e = EDGE(), sx0 = Math.floor((s.x - e + anchor.x) / 64), sx1 = Math.ceil((s.z + e + anchor.x) / 64), sz0 = Math.floor((s.y - e + anchor.z) / 64), sz1 = Math.ceil((s.w + e + anchor.z) / 64);
      {
        let w = sx1 - sx0, d = sz1 - sz0;
        const over = w * d > MAX_TILES;
        if (over) { const f = Math.sqrt(MAX_TILES / (w * d)); w = Math.max(1, Math.floor(w * f)); d = Math.max(1, Math.floor(MAX_TILES / w)); d = Math.min(d, sz1 - sz0); w = Math.min(Math.floor(MAX_TILES / d), sx1 - sx0); }
        return { tx0: Math.round((sx0 + sx1) / 2 - w / 2), tz0: Math.round((sz0 + sz1) / 2 - d / 2), w, d, over };
      }
    }
    let dx = view.x - sx, dz = view.z - sz; const r = Math.hypot(dx, dz), m = MAX_MOVE * perMetre; if (r > m) { dx *= m / r; dz *= m / r; }
    return { tx0: Math.round((sx + dx) / 64) - N / 2, tz0: Math.round((sz + dz) / 64) - N / 2, w: N, d: N, over: false };
  };
  const retile = () => {
    const { tx0, tz0, w, d, over } = area(), k = `${tx0},${tz0},${w},${d}`; clipped = over; if (k === key) return;
    key = k; hw = w * 32; hd = d * 32; cx = tx0 * 64 + hw; cz = tz0 * 64 + hd;
    tiles = [];
    for (let tz = tz0; tz < tz0 + d; tz++) for (let tx = tx0; tx < tx0 + w; tx++) tiles.push({ tx, tz, back: false, profile: 'detailed' });
    order(); dirty = 30;
  };
  // drawn: everything built; the shader fades out what lies outside the picked area's box
  const clip = () => {
    fade.value = EDGE();
    Object.assign(cu.value, { x: cx - anchor.x, y: cz - anchor.z, z: hw, w: hd });
    Object.assign(picked.value, sel.z > sel.x ? { x: (sel.x + sel.z) / 2, y: (sel.y + sel.w) / 2, z: (sel.z - sel.x) / 2, w: (sel.w - sel.y) / 2 } : { x: 0, y: 0, z: 1e6, w: 1e6 });
  };
  let wanted = null, wantSet = null, upSet = null;
  const setWants = () => {   // twice a frame: the sets are made once per list of squares
    if (wanted !== tiles) { wanted = tiles; wantSet = new Set(tiles.map((t) => t.tx + ',' + t.tz)); upSet = new Set(tiles.flatMap((t) => [1, 2, 3].map((d) => d + '/' + (t.tx >> d) + '/' + (t.tz >> d)))); }
    lod.wantLite = lod.wantLite0 = []; lod.wantTiles = tiles; lod.wantTileSet = wantSet; lod.up = upSet;   // up: full detail, the tiles above a square are always split
  };
  const built = () => tiles.reduce((n, t) => { const k = lod.tiles.get('0/' + t.tx + '/' + t.tz); return n + (k && k.state >= 4 && k.mesh ? 1 : 0); }, 0);

  // ---- every square comes up out of the map once, from the middle outwards ----
  // A finer tile takes a rough one's place where it stands. `hidden`: squares a newer view (new settings) has already drawn over.
  const RISE = 20, IN_MS = 300, STEP = 22, STEP_MAX = 200, calm = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const born = new Map(), over = new URLSearchParams(location.search).has('over');   // over: laid on an older view, a square shows only in its final quality
  let hidden = new Set();
  const update = lod.update.bind(lod);
  lod.update = (...args) => {
    // the engine takes a square that is still fading for a missing one and would draw its rough parent over its neighbours
    for (const t of tiles) { const m = lod.tiles.get('0/' + t.tx + '/' + t.tz); if (m && m.mesh && born.has(t.tx + ',' + t.tz)) m.alpha = 1; }
    const r = update(...args), now = performance.now();
    for (const t of tiles) {
      const k = t.tx + ',' + t.tz, m = lod.tiles.get('0/' + t.tx + '/' + t.tz);
      if (!m || !m.mesh) continue;
      if (hidden.has(k) || (over && !born.has(k) && pool.tdone.get(k) !== 0)) { m.mesh.visible = false; if (m.old) m.old.visible = false; dirty = Math.max(dirty, 2); continue; }
      let b = born.get(k);
      if (b === undefined) born.set(k, b = now + Math.min(STEP_MAX, STEP * Math.hypot(t.tx * 64 + 32 - view.x, t.tz * 64 + 32 - view.z) / 64));
      const p = Math.min(1, Math.max(0, (now - b) / IN_MS)), base = m.under ? -2 - m.d : m.dy || 0;
      // a finer mesh uploaded at the end of update() is not placed or shown before the next frame: a one-frame hole
      m.mesh.position.set(t.tx * 64 - anchor.x, base - (calm ? 0 : RISE * (1 - p) ** 3), t.tz * 64 - anchor.z);
      if (p && !m.fullCov && lod.drawn.includes(m)) m.mesh.visible = true;
      m.alpha = 1;   // the engine's own fade is a screen-door dither: squares only rise
      if (p < 1) { if (!p) m.mesh.visible = false; dirty = Math.max(dirty, 2); }
    }
    return r;
  };
  // squares that have arrived
  const arrived = () => { const now = performance.now(); return tiles.map((t) => t.tx + ',' + t.tz).filter((k) => born.get(k) + IN_MS < now); };

  // ---- the flat map's tiles as the ground: laid behind whatever is already drawn, so blocks always lie on top ----
  const flat = new Map();
  const G = 24;   // cells a side of a map tile's sheet, so it can lie on the ground
  const quadAt = (x0, z0, x1, z1) => {
    const g = new BufferGeometry(), pos = new Float32Array((G + 1) * (G + 1) * 3), uv = new Float32Array((G + 1) * (G + 1) * 2), idx = [];
    for (let j = 0; j <= G; j++) for (let i = 0; i <= G; i++) {
      const n = j * (G + 1) + i;
      pos[n * 3] = x0 + (x1 - x0) * i / G - anchor.x; pos[n * 3 + 2] = z0 + (z1 - z0) * j / G - anchor.z; uv[n * 2] = i / G; uv[n * 2 + 1] = 1 - j / G;
      if (i < G && j < G) idx.push(n, n + 1, n + G + 2, n, n + G + 2, n + G + 1);
    }
    g.setAttribute('position', new BufferAttribute(pos, 3)); g.setAttribute('uv', new BufferAttribute(uv, 2));
    g.setIndex(idx); return g;
  };
  // the height of the ground under (x, z): the built terrain; beyond the built rectangle its edge, levelling out to the
  // street level of the middle. Straight from above too: a flat sheet under a hill would be a few pixels off the streets.
  // the lowest of the points around (kept by 4-block cell until more is built: a drape asks tens of thousands of times)
  let low = new Map(), lowAt = -1;
  const lowest = (bx, bz) => {
    const k = (bx >> 2) * 1e7 + (bz >> 2); let h = low.get(k);
    if (h !== undefined) return h;
    h = null;
    for (let j = -2; j <= 2; j++) for (let i = -2; i <= 2; i++) { const v = lod.street(bx + i * 6, bz + j * 6); if (v !== null && (h === null || v < h)) h = v; }
    low.set(k, h); return h;
  };
  const ground = (x, z) => {
    const bx = Math.min(cx + hw - 1, Math.max(cx - hw, x)), bz = Math.min(cz + hd - 1, Math.max(cz - hd, z));
    let h = lowest(bx, bz); if (h === null) return yG;
    const own = lod.street(bx, bz); if (own !== null && own - h <= 3) h = own;   // a street or a slope: its own height, so the map's streets run into it; a roof: the low ground beside it
    const out = Math.min(1, Math.hypot(x - bx, z - bz) / 192);
    return yG + (h + 1 - yG) * (1 - out * out * (3 - 2 * out));
  };
  // the ground of the built rectangle, a height every 8 blocks, for the sinking edge
  let gndAt = '';
  const groundMap = (sig) => {
    if (sig === gndAt || !(hw > 0)) return; gndAt = sig;
    const C = 8, w = Math.ceil(hw * 2 / C), d = Math.ceil(hd * 2 / C), h = new Float32Array(w * d);
    for (let j = 0; j < d; j++) for (let i = 0; i < w; i++) {
      let low = null;
      for (let b = -1; b <= 1; b++) for (let a = -1; a <= 1; a++) { const v = lod.street(cx - hw + (i + 0.5) * C + a * 6, cz - hd + (j + 0.5) * C + b * 6); if (v !== null && (low === null || v < low)) low = v; }
      h[j * w + i] = low === null ? -1e6 : low + 1;
    }
    gnd.value.dispose();
    gnd.value = new DataTexture(h, w, d, RedFormat, FloatType); gnd.value.needsUpdate = true;
    gndBox.value = { x: cx - hw - anchor.x, y: cz - hd - anchor.z, z: w * C, w: d * C };
    dirty = Math.max(dirty, 2);
  };
  let draped = '';
  const drape = (sig) => {
    if (sig === draped) return; draped = sig;
    for (const m of flat.values()) {
      const a = m.geometry.attributes.position;
      for (let i = 0; i < a.count; i++) a.setY(i, ground(a.getX(i) + anchor.x, a.getZ(i) + anchor.z));
      a.needsUpdate = true;
    }
  };
  let waiting = 0, flatMap = false;
  const behind = (color) => new MeshBasicMaterial({ color, depthTest: false, depthWrite: false, side: DoubleSide, transparent: true, blending: CustomBlending, blendSrc: OneMinusDstAlphaFactor, blendDst: OneFactor });
  // seen from straight above on the flat map, the map itself is under the blocks: no sheets, no frame of our own
  const sheets = (on) => { flatMap = !on; for (const m of flat.values()) m.visible = on && !!m.material.map; outline.visible = faint.visible = on; dirty = Math.max(dirty, 2); };
  // under all of them one neutral ground out to the horizon, and a soft haze over the far sheets (button.css: the sky's colour)
  sc.scene.fog = { isFog: true, color: new Color(0xcdd6dc), near: 1, far: 1e7 };   // the vendored three has no Fog class; the renderer only reads these
  const base = new Mesh(quadAt(anchor.x - 1e5, anchor.z - 1e5, anchor.x + 1e5, anchor.z + 1e5), behind(0xdcd9d2));
  base.visible = false; base.frustumCulled = false; base.renderOrder = 9; sc.scene.add(base);
  const setGround = (list) => {
    const keep = new Set(list.map((t) => t.url));
    for (const [url, m] of flat) if (!keep.has(url)) { sc.scene.remove(m); m.geometry.dispose(); m.material.map?.dispose(); m.material.dispose(); flat.delete(url); }
    for (const t of list) {
      if (flat.has(t.url)) continue;
      const [x0, z0] = toBlock(t.n, t.w), [x1, z1] = toBlock(t.s, t.e);
      const m = new Mesh(quadAt(x0, z0, x1, z1), behind(0xffffff));
      m.visible = false; m.frustumCulled = false; m.renderOrder = 5 - t.level;   // behind what is built: the finer sheet first
      draped = ''; flat.set(t.url, m); sc.scene.add(m);
      waiting++;
      const img = new Image(); img.crossOrigin = 'anonymous';
      img.onload = () => { waiting--; if (flat.get(t.url) !== m) return; const tex = new Texture(img); tex.colorSpace = SRGBColorSpace; tex.anisotropy = 4; tex.needsUpdate = true; m.material.map = tex; m.material.needsUpdate = true; m.visible = !flatMap; dirty = 10; };
      // a picture that does not come (the user's own tile address without CORS, a server away): OSM's once, else the neutral ground
      img.onerror = () => { if (t.alt && img.src !== t.alt) img.src = t.alt; else waiting--; };
      img.src = t.url;
    }
  };

  // while it loads, the picked area is plain ground: drawn first, so every square that arrives lies on it
  const fill = new Mesh(new BufferGeometry(), new MeshBasicMaterial({ color: 0xa9a59a, side: DoubleSide, depthTest: false, depthWrite: false }));
  fill.geometry.setAttribute('position', new BufferAttribute(new Float32Array([0, 0, 0, 1, 0, 0, 1, 0, 1, 0, 0, 0, 1, 0, 1, 0, 0, 1]), 3));
  fill.geometry.setAttribute('uv', new BufferAttribute(new Float32Array([0, 0, 1, 0, 1, 1, 0, 0, 1, 1, 0, 1]), 2));
  fill.renderOrder = -1; fill.frustumCulled = false; sc.scene.add(fill);

  // the shape of the picked area, when it changed or the built square did: the distance field and the ground's picture
  let shaped = '';
  const shape = () => {
    const pts = (rings || []).map((r) => r.map(([la, lo]) => { const [x, z] = toBlock(la, lo); return [x - anchor.x, z - anchor.z]; }));
    const k = JSON.stringify(pts) + key; if (k === shaped || !(hw > 0)) return; shaped = k;
    poly.value = isShape(pts) ? 1 : 0;
    fill.material.map?.dispose(); fill.material.map = null; fill.material.transparent = false; fill.material.needsUpdate = true;
    if (!poly.value) return;
    const x0 = cx - hw - anchor.x, z0 = cz - hd - anchor.z, f = distances(pts, x0, z0, hw * 2, hd * 2, 2);
    selD.value.dispose();
    selD.value = new DataTexture(f.data, f.w, f.d, RedFormat, FloatType); selD.value.needsUpdate = true;
    Object.assign(selG.value, { x: x0, y: z0, z: f.w * 2, w: f.d * 2 });
    const cv = document.createElement('canvas'); cv.width = cv.height = 1024;
    const g = cv.getContext('2d'); g.fillStyle = '#fff'; g.beginPath();
    for (const r of pts) { r.forEach(([x, z], i) => g[i ? 'lineTo' : 'moveTo']((x - x0) / (hw * 2) * 1024, (z - z0) / (hd * 2) * 1024)); g.closePath(); }
    g.fill();
    const map = new Texture(cv); map.flipY = false; map.needsUpdate = true;
    fill.material.map = map; fill.material.transparent = true;
  };

  // ---- the picked area's frame on the ground; where something stands in front of it, only a faint line ----
  const line = (opts) => { const m = new Mesh(new BufferGeometry(), new MeshBasicMaterial({ color: 0xfecc44, side: DoubleSide, transparent: true, ...opts })); m.frustumCulled = false; m.renderOrder = 10; sc.scene.add(m); return m; };
  const outline = line({}), faint = line({ depthTest: false, depthWrite: false, opacity: 0.3 });
  faint.geometry.dispose(); faint.geometry = outline.geometry;
  let rings = [], outlineKey = '';
  const buildOutline = (bpp, sig) => {
    const k = `${JSON.stringify(rings)}|${bpp.toFixed(3)}|${sig}`; if (k === outlineKey) return; outlineKey = k;
    const pos = [], W = 1.5 * bpp;
    const at = (x, z) => [x - anchor.x, ground(x, z) + 0.6, z - anchor.z];
    const quad = (a, b, c, d) => pos.push(...a, ...b, ...c, ...a, ...c, ...d);
    for (const ring of rings) {
      const pts = ring.map(([la, lo]) => toBlock(la, lo));
      pts.forEach(([ax, az], i) => {
        const [bx, bz] = pts[(i + 1) % pts.length], len = Math.hypot(bx - ax, bz - az) || 1, nx = -(bz - az) / len * W, nz = (bx - ax) / len * W, n = Math.min(400, Math.ceil(len / 4));
        for (let s = 0; s < n; s++) {
          const x0 = ax + (bx - ax) * s / n, z0 = az + (bz - az) * s / n, x1 = ax + (bx - ax) * (s + 1) / n, z1 = az + (bz - az) * (s + 1) / n;
          quad(at(x0 - nx, z0 - nz), at(x0 + nx, z0 + nz), at(x1 + nx, z1 + nz), at(x1 - nx, z1 - nz));
        }
        if (pts.length <= 8) { const h = 4 * bpp; quad(at(ax - h, az - h), at(ax + h, az - h), at(ax + h, az + h), at(ax - h, az + h)); }
      });
    }
    outline.geometry.dispose(); outline.geometry = new BufferGeometry(); outline.geometry.setAttribute('position', new BufferAttribute(new Float32Array(pos), 3));
    faint.geometry = outline.geometry;
  };

  // ---- camera: straight down it shows the flat map's scale; tilted it keeps the centre and that scale there ----
  let w = 0, h = 0, tilting = false, drawn = 0, movedAt = 0, seen = '', ratio = FULL; const cam = { x: 0, y: 0, z: 0 };
  const bpp = () => 2 * Math.PI * info.rk / (256 * 2 ** view.zoom);   // blocks per screen pixel at the map's zoom
  const place = () => {
    const D = h * bpp() / (2 * Math.tan(FOV * D2R / 2)), p = Math.min(view.pitch, 89.9) * D2R, y = view.yaw * D2R, c = Math.cos(p);
    cam.x = view.x - Math.sin(y) * c * D; cam.z = view.z + Math.cos(y) * c * D; cam.y = yG + Math.sin(p) * D;
    const floor = lod.street(cam.x, cam.z); if (floor !== null) cam.y = Math.max(cam.y, floor + 40);   // never under the ground
    camera.position.set(cam.x - anchor.x, cam.y, cam.z - anchor.z); camera.lookAt(view.x - anchor.x, yG, view.z - anchor.z); camera.updateMatrixWorld();
    camera.updateProjectionMatrix();
    return D;
  };
  let shift = [0, 0];
  // heights in the ground's scale: the map world has perMetre blocks to a metre along the ground and one up, so the
  // picture is squashed round the street level (in the lens: the generator, the shaders and their heights are untouched)
  camera.userData.per = perMetre;
  const squash = new Matrix4(), lensOf = camera.updateProjectionMatrix.bind(camera);
  camera.updateProjectionMatrix = () => {
    lensOf(); squash.makeScale(1, perMetre, 1).setPosition(0, yG * (1 - perMetre), 0);
    camera.projectionMatrix.multiply(camera.matrixWorldInverse).multiply(squash).multiply(camera.matrixWorld);
    camera.projectionMatrixInverse.copy(camera.projectionMatrix).invert();
  };
  const lens = () => { if (!w || !h) return; if (shift[0] || shift[1]) camera.setViewOffset(w, h, -shift[0], -shift[1], w, h); else camera.clearViewOffset(); };
  const set = (o) => {
    const [x, z] = toBlock(o.lat, o.lon); view.x = x; view.z = z; view.yaw = o.yaw; view.pitch = o.pitch; view.zoom = o.zoom;
    tilting = !!o.tilting;
    const pose = `${o.yaw.toFixed(2)}|${o.pitch.toFixed(2)}|${o.zoom.toFixed(3)}|${x.toFixed(1)}|${z.toFixed(1)}`;
    if (pose !== seen) { if (seen) movedAt = performance.now(); seen = pose; }
    const sh = o.shift || [0, 0];
    if (sh[0] !== shift[0] || sh[1] !== shift[1]) { shift = sh; lens(); }
    held = o.level !== undefined; if (held) { yG = o.level; yTo = null; }   // laid on an older view: the same street level, the same camera
    if (o.picked) {
      rings = o.picked;
      const pts = rings.flat().map(([la, lo]) => toBlock(la, lo)), xs = pts.map((p) => p[0] - anchor.x), zs = pts.map((p) => p[1] - anchor.z);
      Object.assign(sel, pts.length ? { x: Math.min(...xs), y: Math.min(...zs), z: Math.max(...xs), w: Math.max(...zs) } : { x: 0, y: 0, z: 0, w: 0 });
    }
    if (o.ground) setGround(o.ground);
    dirty = 30; retile(); clip(); if (o.picked) order(); shape();
  };
  const size = () => { w = canvas.clientWidth; h = canvas.clientHeight; if (!w || !h) return; sc.resize(w, h); lens(); dirty = 20; };
  const obs = new ResizeObserver(size); obs.observe(canvas); size(); retile();

  let tick = 0, last = -1, changed = 0, stop = false;
  const loop = () => {
    if (stop) return; requestAnimationFrame(loop); if (!w || sc.lost) return;
    // started ahead of the 3D button: the four middle squares are built (that warms the generator up), nothing is drawn
    if (window.frameElement?.classList.contains('preview3d-warm')) {
      if (tick++ % 10 === 0 && sel.z > sel.x) { const four = tiles.slice(0, 4); lod.wantLite = lod.wantLite0 = []; lod.wantTiles = four; lod.wantTileSet = new Set(four.map((t) => t.tx + ',' + t.tz)); pool.want([]); }
      return;
    }
    if (++tick % 10 === 0) {
      const soon = performance.now() + 3000; for (const [k, t] of pool.tfailed) if (t > soon) pool.tfailed.set(k, soon);   // a failed request is tried again after 3 s, not the engine's 30
      setWants(); pool.want([]);
    }
    // a few squares can stay at the viewer's coarser level (complete on screen): then, too, the drawing rests
    const n = built(), done = pool.idle && (n === tiles.length ? lod.settled : tick - changed > 300);
    if (n !== last || (tick % 60 === 0 && n && levelled !== `${key}|${n}`)) {
      if (n !== last) changed = tick;
      last = n; dirty = 10; levelled = `${key}|${n}`;
      const g = [], at = (x, z) => { const v = lod.ground(x, z); if (v !== null && v > info.seaY - 200) g.push(v); };
      if (sel.z > sel.x) for (let i = 0; i <= 12; i++) { const x = anchor.x + sel.x + (sel.z - sel.x) * i / 12, z = anchor.z + sel.y + (sel.w - sel.y) * i / 12; at(x, anchor.z + sel.y); at(x, anchor.z + sel.w); at(anchor.x + sel.x, z); at(anchor.x + sel.z, z); }
      else for (let j = -2; j <= 2; j++) for (let i = -2; i <= 2; i++) at(view.x + i * 40, view.z + j * 40);
      if (g.length && !held) { yTo = g.sort((a, b) => a - b)[g.length >> (sel.z > sel.x ? 3 : 2)]; if (yG === info.seaY) yG = yTo; }   // street level: the lower quarter, ground() gives roofs inside buildings
    }
    if (yTo !== null && yTo !== yG) { yG = Math.abs(yTo - yG) < 0.3 ? yTo : yG + (yTo - yG) * 0.15; dirty = Math.max(dirty, 2); }
    const want = performance.now() - movedAt < 200 ? MOVING : FULL;
    if (want !== ratio) { ratio = want; renderer.setPixelRatio(ratio); sc.resize(w, h); lens(); dirty = Math.max(dirty, 2); }
    if (done && tick % 20 === 0 && mergeGlass(lod, sc.scene)) dirty = Math.max(dirty, 2);
    if (!dirty && done) return; if (dirty > 0) dirty--;   // drawn only when something changes
    const D = place(), vk = Math.min(1, LOD_NEAR / D), vc = { x: view.x + (cam.x - view.x) * vk, y: yG + (cam.y - yG) * vk, z: view.z + (cam.z - view.z) * vk };   // the lod sees the camera nearer: blocks, not the coarse far tiers
    street.value = yG;
    if (n !== lowAt) { lowAt = n; low.clear(); }
    const sig = `${n}|${Math.round(yG * 4)}|${key}|${flat.size}`;
    drape(sig); buildOutline(bpp(), sig);
    fill.visible = !done && !flatMap && sel.z > sel.x;
    if (poly.value) { fill.position.set(cx - hw - anchor.x, yG, cz - hd - anchor.z); fill.scale.set(hw * 2, 1, hd * 2); }
    else { fill.position.set(sel.x, yG, sel.y); fill.scale.set(Math.max(1, sel.z - sel.x), 1, Math.max(1, sel.w - sel.y)); }
    groundMap(`${key}|${done ? n : Math.floor(tick / 60)}|${done}`);
    sc.scene.fog.near = D * 1.6; sc.scene.fog.far = D * 5.5;
    base.visible = !flatMap && view.pitch < 89.9; base.position.set(view.x - anchor.x, yG, view.z - anchor.z);   // straight down at the start the flat map is still under us
    setWants(); sc.draw(vc, anchor, Math.max(0.4, D * 0.05), Math.max(3000, D * 6), [1e6, 2e6]); setWants(); drawn++;
  };
  requestAnimationFrame(loop);

  return {
    // the squares of the picked area itself (without the ring around it): these decide when the preview has loaded
    core: () => tiles.filter((t) => sel.z <= sel.x || (t.tx * 64 < sel.z + anchor.x && t.tx * 64 + 64 > sel.x + anchor.x && t.tz * 64 < sel.w + anchor.z && t.tz * 64 + 64 > sel.y + anchor.z)),
    view, pool, lod, covered, arrived, sheets, ground, camera, toBlock, anchor, map: flat, get level() { return yG; }, hide: (keys) => { hidden = keys; dirty = Math.max(dirty, 2); },
    /** no more building: what is drawn stays (a newer view is taking over) */
    freeze: () => { pool.dead = true; pool.queue = []; for (const s of pool.slots) s.w.terminate(); },
    get clipped() { return clipped; }, info: () => renderer.info.render, tiles: () => tiles, built, set, drawn: () => drawn,
    /** every map tile asked for has arrived (or failed) */
    get groundReady() { return !waiting; },
    close() {
      stop = true; obs.disconnect(); pool.dead = true;
      for (const s of pool.slots) s.w.terminate(); for (const m of lod.workers) m.terminate();
      renderer.dispose(); renderer.forceContextLoss();
    },
  };
}
