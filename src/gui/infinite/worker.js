// One tile of the Arnis Infinite map: the cells from the generator's plan (map.wasm, built by
// tools/infinite_city_map), painted here in the pixel look of the Mini Earth map: flat colours,
// hard edges, one map pixel a block at the closest level. No data, no network besides the wasm.
'use strict';
const SIDE = 256;
/** Cells read past each side of the tile, so roofs, edges and shadows agree across tiles. */
const EDGE = 20;
const wasm = fetch('map.wasm')
  .then((r) => r.arrayBuffer())
  .then((bytes) => WebAssembly.instantiate(bytes, {}))
  .then((m) => m.instance.exports);

// ---- what each kind of the plan (infinite_city_map.rs, mod kind) looks like: one line each ----
// Tired yellow-beige and grey-green under a late light: nothing here is fresh.
const DRAW = {
  0: ['dfe0da', 'road'], //      street
  1: ['e2dcbc', 'road'], //      avenue
  2: ['c9c8ba', 'road'], //      lane
  3: ['a8a89c', 'ground'], //    pavement
  4: ['9b9a84', 'ground'], //    yard
  5: ['759254', 'park'], //      park or garden
  6: ['3f6470', 'water'], //     water
  7: ['c0ad76', 'roof'], //      house (its colour by style, ROOFS)
  8: ['c6b98c', 'flat'], //      rooms block
  9: ['97855f', 'flat'], //      warehouse
  10: ['99987f', 'flat'], //     tower (colour by style)
  11: ['c6c5b4', 'deck'], //     overpass deck
  12: ['9f926c', 'deck'], //     bridge
  13: ['bcb592', 'stairs'], //   stairs
  15: ['47664a', 'forest'], //   forest
  16: ['879a5e', 'ground'], //   meadow
  17: ['c2b381', 'ground'], //   park or forest path
  18: ['7d9887', 'pool'], //     swimming pool
  19: ['3b626e', 'water'], //    river
  20: ['355c6a', 'water'], //    lake
  21: ['a9995a', 'field'], //    field
  22: ['7f7b66', 'rail'], //     rail yard
  23: ['878b5b', 'court'], //    sports ground, playground
  24: ['86826c', 'parking'], //  car park
};
/** Roofs by style: old brick, plaster, concrete, glass and dark stone, sheds. */
const ROOFS = ['a95f48', 'bfae86', '9a9c9a', '75879a', '8f7c66'];
/** Far away a district is one quiet tone with a grain of blocks: perimeter, old town, slabs,
    towers, warehouses, terraces. */
const DISTRICTS = ['bfb184', 'b9a87b', 'b0ac8c', 'a8ab94', 'b2a47a', 'b9ad80'];

const rgb = (h) => [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16));
/** B is the same city at evening: every colour of A dimmed, a little to grey-green. */
const MOODS = { a: [1, 1, 1], b: [0.54, 0.57, 0.6] };
const FOG = { a: rgb('d6d2bb'), b: rgb('6f7266') };
const [WARM, WARM_HALO, WINDOW, DOOR, VOID] = ['ffd27a', 'ffc966', '4a4736', '3d3322', '14130f'].map(rgb);
const moods = {};
/** The colour tables of a mood. */
function mooded(mood) {
  if (moods[mood]) return moods[mood];
  const dim = (h) => rgb(h).map((v, i) => Math.round(v * MOODS[mood][i]));
  const [LEAF_DARK, LEAF, LEAF_MID, LEAF_LIGHT, TRUNK, WHITE, SHORE, QUAY, KERB, WAVE_EDGE, MAIN, MAIN_EDGE, TRACK, SKYLIGHT, BOX] =
    ['2f3624', '48522f', '666c3e', '7f8250', '4c4029', 'd8d5bb', 'bfb484', '8c8770', '938c6e', '6c8078', 'e8dfae', '8a8468', '454137', '8ea59b', 'a09671'].map(dim);
  return (moods[mood] = {
    LOOK: Object.fromEntries(Object.entries(DRAW).map(([k, [c, how]]) => [k, { c: dim(c), how }])),
    ROOF: ROOFS.map(dim),
    FAR: DISTRICTS.map(dim),
    CROPS: [['aa9c5c', 'a19456'], ['9a9859', '929053'], ['a89456', 'a08d52']].map((p) => p.map(dim)),
    LEAVES: { a: LEAF_DARK, b: LEAF, c: LEAF_MID, d: LEAF_LIGHT, t: TRUNK },
    LEAF_DARK, WHITE, SHORE, QUAY, KERB, WAVE_EDGE, MAIN, MAIN_EDGE, TRACK, SKYLIGHT, BOX,
  });
}
const TREES = [['.cdc.', 'cdccb', 'ccbbb', '.bbb.', '..t..'], ['.cc.', 'cdcb', 'cbbb', '.tt.'], ['..c..', '.cbb.', '..b..', '.cbbb', 'cbbba', '..t..']];

/** A number for a place of the world, the same in every tile. */
const mix = (x, y, seed) => {
  let v = Math.imul(x, 73856093) ^ Math.imul(y, 19349663) ^ Math.imul(seed, 83492791);
  v ^= v >>> 13;
  return Math.imul(v, 1274126177) >>> 16;
};
const mod = (a, n) => ((a % n) + n) % n;
const WET = new Set([6, 19, 20]);
const ROAD = new Set([0, 1, 2]);
const GREEN = new Set([5, 15, 16]);
/** Ground a tree can stand on. */
const SOFT = new Set([3, 4, 5, 16]);

/** `cells` holds `side` x `side` of them, `edge` of them past every side of the picture.
    Returns the picture and the warm lights in it that may go out: [x, y, r, g, b when out]. */
function paint(cells, side, x0, z0, edge, mood, step) {
  const { LOOK, ROOF, CROPS, LEAVES, WHITE, SHORE, QUAY, KERB, WAVE_EDGE, TRACK, SKYLIGHT, BOX } = mooded(mood);
  const lamps = [];
  const halos = [];
  const size = side - edge * 2;
  const out = new ImageData(size, size);
  const px = out.data;
  const n = side * side;
  const kinds = new Uint8Array(n);
  const heights = new Uint8Array(n);
  const parts = new Uint8Array(n);
  const wrong = new Uint8Array(n);
  for (let i = 0; i < n; i++) {
    let k = cells[i * 4];
    const h = cells[i * 4 + 1];
    let part = cells[i * 4 + 2];
    const g = cells[i * 4 + 3];
    // a house with windows and no door (24), or with a floor too many (25)
    const shut = g === 24 || g === 25;
    // a wrong place has no colour of its own: paving, or a concrete roof. Only its shape shows.
    if (shut) {
      k = 7;
      part = 2;
    } else if (k === 14) {
      k = h > 1 ? 7 : 3;
      part = 2;
    }
    kinds[i] = k;
    wrong[i] = g;
    heights[i] = shut ? 13 : h;
    parts[i] = part;
  }
  const same = (i, j) => kinds[i] === kinds[j] && heights[i] === heights[j] && parts[i] === parts[j];
  /** A deck that stops: its rail runs across the road from one side rail to the other, road
      behind it and nothing in front. `by` steps along the cap, `back` towards the road. */
  const rail = (j) => kinds[j] === 11 && parts[j] >= 1;
  const stops = (i, by, back) => {
    let a = 0;
    let b = 0;
    while (a < 14 && rail(i - by * (a + 1))) a++;
    while (b < 14 && rail(i + by * (b + 1))) b++;
    const wide = a + b + 1;
    const from = i - by * a;
    const to = i + by * b;
    const mid = from + by * (wide >> 1);
    return wide >= 6 && wide <= 13 && rail(from + back) && rail(to + back)
      && kinds[mid + back] === 11 && parts[mid + back] === 0 && kinds[mid - back] !== 11;
  };
  /** How far the same roof goes on from `i` in steps of `by`, up to the margin. */
  const run = (i, by) => {
    let k = 0;
    while (k < edge - 1 && same(i, i + by * (k + 1))) k++;
    return k;
  };
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const i = (y + edge) * side + x + edge;
      const kind = kinds[i];
      const h = heights[i];
      const part = parts[i];
      const gx = x0 + x; // map pixels of the world
      const gy = z0 + y;
      const look = LOOK[kind] || LOOK[3];
      const how = look.how;
      let c = look.c;
      let add = 0;
      const beside = (test) => test(kinds[i - 1]) || test(kinds[i + 1]) || test(kinds[i - side]) || test(kinds[i + side]);
      const speckle = () => {
        const s = mix(gx, gy, 1) % 100;
        return s < 9 ? -11 : s > 91 ? 11 : 0;
      };
      if (how === 'roof' || how === 'flat') {
        // whatever the form of a house: its part picks the tone, its height lightens a flat roof
        if (kind === 7 || kind === 10) c = ROOF[part % ROOF.length];
        const top = !same(i, i - side);
        const left = !same(i, i - 1);
        const right = !same(i, i + 1);
        const low = !same(i, i + side);
        if (how === 'roof' && part < 2 && h <= 17) {
          // two tones and a ridge along the longer side, the north west half lit
          const w = run(i, -1);
          const e = run(i, 1);
          const north = run(i, -side);
          const south = run(i, side);
          const [a, b] = w + e <= north + south ? [w, e] : [north, south];
          add = a === b || a === b - 1 ? 30 : a < b ? 12 : -18;
        } else if (kind === 8) {
          // part: 0 roof, 1 the low wall or a joint, 2 skylight, 3 stair head or box
          if (part === 1) add = -34;
          if (part === 2) c = SKYLIGHT;
          if (part === 3) c = BOX;
        } else if (!top && !left && !right && !low && (!same(i, i - 2) || !same(i, i - 2 * side))) {
          add = 20; // the light inside of a parapet
        }
        if (how !== 'roof' || h > 17) add += Math.min(30, h >> 3);
        if (low) add -= 56;
        else if (right) add -= 34;
        else if (top) add += 30;
        else if (left) add += 14;
      } else if (how === 'water') {
        if (beside((k) => !WET.has(k) && k !== 11 && k !== 12)) c = WAVE_EDGE;
        else {
          const hw = mix(Math.floor(gx / 22), Math.floor(gy / 13), 5);
          const dx = mod(gx, 22) - (hw % 14);
          const dy = mod(gy, 13) - (Math.floor(hw / 17) % 9);
          if (Math.floor(hw / 91) % 100 < 45 && ((dy === 1 && (dx === 0 || dx === 3)) || (dy === 0 && (dx === 1 || dx === 2)))) add = 34;
        }
      } else if (how === 'pool') {
        if (beside((k) => k !== kind)) c = WHITE;
      } else if (how === 'court') {
        if (beside((k) => k !== kind) || (kinds[i - 3] === kind && kinds[i - 4] !== kind)) c = WHITE;
        else add = speckle();
      } else if (how === 'parking') {
        if (mod(gy, 10) < 5 && mod(gx, 4) === 0) add = 40;
      } else if (how === 'stairs') {
        if (gy & 1) add = -28;
      } else if (how === 'deck') {
        if (part === 1 || beside((k) => k !== kind && k !== 13)) c = c.map((v) => (v * 0.62) | 0);
      } else if (how === 'rail') {
        const along = (by) => (kinds[i - 6 * by] === kind) + (kinds[i + 6 * by] === kind) + (kinds[i - 12 * by] === kind) + (kinds[i + 12 * by] === kind);
        const level = along(1) >= along(side);
        const across = mod(level ? gy : gx, 5);
        if (across === 1 || across === 3) c = TRACK;
        else if (across === 2 && mod(level ? gx : gy, 3) === 0) c = QUAY;
      } else if (how === 'field') {
        const cy = Math.floor(gy / 16);
        const sx = gx + mod(cy, 3) * 5;
        const cx = Math.floor(sx / 16);
        c = CROPS[mix(cx, cy, 7) % 3][Math.floor((mix(cx, cy, 9) & 1 ? gx : gy) / 3) & 1];
        if (mod(gy, 16) === 0 || mod(sx, 16) === 0) add = -14;
      } else if (how !== 'road') {
        // a road is flat cream: the ground beside it draws the kerb
        add = speckle();
        // close ranks of crowns in a forest
        if (how === 'forest') {
          const ty = Math.floor(gy / 6);
          const sx = gx + (ty & 1 ? 3 : 0);
          const v = mix(Math.floor(sx / 6), ty, 21);
          const leaf = LEAVES[TREES[v % 3][mod(gy, 6)]?.[mod(sx, 6)]];
          if (leaf) {
            c = leaf;
            add = ((v >> 5) % 3) * 11 - 11;
          }
        }
      }
      // beside water a shore, beside a road a kerb
      if (how === 'ground' || how === 'park' || how === 'forest') {
        if (beside((k) => WET.has(k))) {
          c = GREEN.has(kind) ? SHORE : QUAY;
          add = 0;
        } else if (kind !== 17 && beside((k) => ROAD.has(k))) {
          c = KERB;
          add = 0;
        }
      }
      // a tree of the plan: part 1 on the cell of its trunk, the crown round it
      if (how === 'ground' || how === 'park') {
        for (let w = 0; w < 5 && c !== KERB; w++) {
          for (let u = 0; u < 5; u++) {
            const trunk = i + (2 - w) * side + 2 - u;
            const leaf = parts[trunk] === 1 && SOFT.has(kinds[trunk]) && LEAVES[TREES[0][w][u]];
            if (leaf) {
              c = leaf;
              add = 0;
            }
          }
        }
      }
      // a late sun: long shadows, all to the south east, two pixels for every floor
      let shade = 1;
      for (let k = 1; k <= Math.min(16, edge - 1); k++) {
        if (heights[i - k * side - k] - h >= k * 2) {
          shade = mood === 'b' ? 0.7 : 0.74;
          break;
        }
      }
      // ---- the few things that are wrong, only where the plan has them ----
      const sign = wrong[i];
      if (sign === 9 && step < 4) {
        // doors standing on their own
        const u = mod(gx, 6);
        const v = mod(gy, 8);
        if (u < 3 && v < 5) [c, add, shade] = [u === 1 && v > 0 ? DOOR : BOX, 0, 1];
      } else if (sign === 8 || (sign === 26 && step < 4)) {
        // a shaft, stairs going on down: black, the steps fading into it
        add = 0;
        shade = sign === 26 && mod(gy, 2) && mod(gy, 12) < 8 ? 1 - mod(gy, 12) / 10 : 1;
        c = sign === 26 && shade < 1 ? BOX : VOID;
      }
      // a road that stops in the air
      if (kind === 11 && part >= 1 && (stops(i, 1, side) || stops(i, 1, -side) || stops(i, side, 1) || stops(i, side, -1))) {
        [c, add] = mix(gx, gy, 31) % 3 ? [VOID, 0] : [c, -40];
      }
      const o = (y * size + x) * 4;
      px[o] = (c[0] + add) * shade;
      px[o + 1] = (c[1] + add) * shade;
      px[o + 2] = (c[2] + add) * shade;
      px[o + 3] = 255;
      // ---- windows and lamps: nearly all dark, a warm one here and there ----
      if (step <= 2) {
        const walls = !sign && (how === 'roof' || how === 'flat') && !same(i, i + side) && mod(gx, 3) === 1;
        const post = c === KERB && mod(gx * 3 + gy * 5, 67) === 0;
        const alone = (kind === 3 || kind === 4 || kind === 24) && mix(gx, gy, 41) % (mood === 'b' ? 2600 : 5200) === 0;
        // the house without a door has its windows all round, one step in from the edge
        const rim = (by) => wrong[i + by] !== sign || wrong[i + 2 * by] !== sign;
        const ringed = (sign === 24 || sign === 25) && ((mod(gx, 3) !== 0 && (rim(-side) || rim(side))) !== (mod(gy, 3) !== 0 && (rim(-1) || rim(1))));
        const one = ringed && sign === 25 && rim(side) && mix(gx >> 2, 0, 43) % 3 === 0;
        if (walls || post || alone || ringed) {
          const lit = alone || one || (walls && mix(gx, gy, 37) % (mood === 'b' ? 11 : 34) === 0) || (post && mix(gx, gy, 39) % (mood === 'b' ? 3 : 8) === 0);
          const dark = post ? [70, 66, 50] : WINDOW.map((v) => (v * (mood === 'b' ? 0.6 : 1)) | 0);
          const colour = lit ? WARM : dark;
          px[o] = colour[0];
          px[o + 1] = colour[1];
          px[o + 2] = colour[2];
          if (lit) {
            lamps.push([x, y, ...dark]);
            if (post || alone) halos.push([x, y]);
          }
        }
      }
    }
  }
  // a small pool of light under a lamp
  const reach = mood === 'b' ? 6 : 3;
  for (const [x, y] of halos) {
    for (let v = -reach; v <= reach; v++) {
      for (let u = -reach; u <= reach; u++) {
        const d = Math.hypot(u, v);
        if (!d || d > reach || x + u < 0 || y + v < 0 || x + u >= size || y + v >= size) continue;
        const o = ((y + v) * size + x + u) * 4;
        const a = (mood === 'b' ? 0.7 : 0.3) * (1 - d / (reach + 1));
        for (let k = 0; k < 3; k++) px[o + k] += (WARM_HALO[k] - px[o + k]) * a;
      }
    }
  }
  return { image: out, lamps };
}

/** Far away: districts as quiet tones, the main streets as cream lines (with an edge at 8 blocks
    a pixel). */
function paintFar(cells, x0, z0, step, mood) {
  const { LOOK, FAR, MAIN, MAIN_EDGE } = mooded(mood);
  // the further out, the more the city is lost in a pale fog
  const fog = step >= 32 ? 0.5 : step >= 16 ? 0.36 : 0.24;
  const out = new ImageData(SIDE, SIDE);
  const px = out.data;
  const main = (j) => cells[j * 4] === 1;
  for (let y = 0; y < SIDE; y++) {
    for (let x = 0; x < SIDE; x++) {
      const i = y * SIDE + x;
      const kind = cells[i * 4];
      let c;
      let add = 0;
      if (kind === 1) c = MAIN;
      else if (kind === 0 || kind === 255) {
        c = FAR[cells[i * 4 + 2]] || FAR[0];
        add = (mix(Math.floor((x0 + x) / 3), Math.floor((z0 + y) / 3), 3) % 3) * 7 - 7;
        if (kind === 0) add += 16; // a lesser avenue
        if (step === 8 && ((x > 0 && main(i - 1)) || (x < SIDE - 1 && main(i + 1)))) c = MAIN_EDGE;
      } else {
        c = (LOOK[kind] || LOOK[3]).c; // open land: its own colour, from the table
        add = (mix(Math.floor((x0 + x) / 3), Math.floor((z0 + y) / 3), 3) % 3) * 5 - 5;
      }
      const o = i * 4;
      const haze = FOG[mood];
      for (let k = 0; k < 3; k++) px[o + k] = (c[k] + add) * (1 - fog) + haze[k] * fog;
      px[o + 3] = 255;
    }
  }
  return out;
}

/** A preview has a cell where the picture has PREVIEW x PREVIEW: drawn first, in a tenth of the time. */
const PREVIEW = 4;

onmessage = async ({ data: { id, seed, level, step, tx, ty, preview, mood } }) => {
  try {
    const w = await wasm;
    const s = BigInt.asIntN(64, BigInt(seed));
    const x0 = tx * SIDE * step;
    const z0 = ty * SIDE * step;
    let image;
    let lamps = [];
    if (step >= 8) {
      const from = w.far(s, x0, z0, step, SIDE);
      image = paintFar(new Uint8Array(w.memory.buffer, from >>> 0, SIDE * SIDE * 4), tx * SIDE, ty * SIDE, step, mood);
    } else {
      const by = preview ? PREVIEW : 1;
      const edge = preview ? 12 : EDGE;
      const side = SIDE / by + edge * 2;
      const from = w.cells(s, level, x0 - edge * step * by, z0 - edge * step * by, step * by, side);
      const made = paint(new Uint8Array(w.memory.buffer, from >>> 0, side * side * 4), side, (tx * SIDE) / by, (ty * SIDE) / by, edge, mood, step * by);
      image = made.image;
      if (!preview) lamps = made.lamps;
    }
    const bitmap = await createImageBitmap(image);
    postMessage({ id, bitmap, lamps }, [bitmap]);
  } catch (e) {
    postMessage({ id, error: String(e) });
  }
};
