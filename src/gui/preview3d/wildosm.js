// Terrain only, as the generator builds it (mode_filter.rs): of the map's objects only water and natural ground stay.
// An Arnis tile (AOT1/AOT2 in a zstd frame) is cut down to those records; the generator reads the result like any other.
import { decompress } from './fzstd.js';

const MAN_MADE = ['building', 'building:part', 'highway', 'railway', 'amenity', 'leisure', 'man_made', 'barrier', 'power', 'aeroway', 'tourism', 'historic', 'bridge', 'place'];
const terrain = (t) => {
  if (MAN_MADE.some((k) => t.has(k))) return false;
  if (t.has('natural')) return !['tree', 'tree_row'].includes(t.get('natural'));
  if (t.has('waterway')) return !['dam', 'weir', 'lock_gate', 'boatyard', 'fuel'].includes(t.get('waterway'));
  return t.has('water') || ['reservoir', 'basin', 'forest'].includes(t.get('landuse'));
};

export function wildOsm(blob) {
  if (!blob) return blob;
  const b = decompress(blob instanceof Uint8Array ? blob : new Uint8Array(blob));
  if (b[0] !== 65 || b[1] !== 79 || b[2] !== 84) return blob;   // not "AOT"
  let p = 4;
  const num = () => { let v = 0, m = 1, c; do { c = b[p++]; v += (c & 127) * m; m *= 128; } while (c & 128); return v; };
  const signed = () => { const v = num(); return v % 2 ? -(v + 1) / 2 : v / 2; };
  const strings = [], text = new TextDecoder();
  for (let n = num(); n > 0; n--) { const len = num(); strings.push(text.decode(b.subarray(p, p + len))); p += len; }
  const table = b.subarray(4, p);
  const tags = () => { const t = new Map(); for (let n = num(); n > 0; n--) { const k = num(); t.set(strings[k], strings[num()]); } return t; };
  for (let n = num(); n > 0; n--) { signed(); signed(); signed(); tags(); }   // nodes: none of them is ground
  const ways = [], rels = [], members = new Set();
  // a record keeps its bytes behind the id: coordinates and member ids count from the record's own start
  let id = 0;
  for (let n = num(); n > 0; n--) {
    id += signed();
    const from = p; p++; const t = tags();
    for (let k = num() * 2; k > 0; k--) num();
    ways.push({ id, keep: terrain(t), bytes: b.subarray(from, p) });
  }
  id = 0;
  for (let n = num(); n > 0; n--) {
    id += signed();
    const from = p, keep = terrain(tags()), own = [];
    let member = 0;
    for (let k = num(); k > 0; k--) { member += signed(); own.push(member); num(); }
    if (keep) { rels.push({ id, bytes: b.subarray(from, p) }); own.forEach((m) => members.add(m)); }
  }
  const out = [65, 79, 84, b[3]];
  const put = (v) => { while (v >= 128) { out.push((v % 128) | 128); v = Math.floor(v / 128); } out.push(v); };
  const add = (a) => { for (let i = 0; i < a.length; i++) out.push(a[i]); };
  const records = (list) => { put(list.length); let last = 0; for (const r of list) { const d = r.id - last; last = r.id; put(d < 0 ? -2 * d - 1 : 2 * d); add(r.bytes); } };
  add(table); put(0); records(ways.filter((w) => w.keep || members.has(w.id))); records(rels);
  return frame(out);
}

/** A zstd frame of stored blocks: no compressor is needed for what never leaves the machine. */
function frame(data) {
  const n = data.length, BLOCK = 1 << 17, out = new Uint8Array(9 + n + 3 * Math.max(1, Math.ceil(n / BLOCK)));
  out.set([40, 181, 47, 253, 0xa0, n & 255, (n >> 8) & 255, (n >> 16) & 255, (n >>> 24)]);
  let at = 9;
  for (let i = 0; i < n || i === 0; i += BLOCK) {
    const len = Math.min(BLOCK, n - i), head = len * 8 + (i + BLOCK >= n ? 1 : 0);
    out.set([head & 255, (head >> 8) & 255, (head >> 16) & 255], at); at += 3;
    out.set(data.slice(i, i + len), at); at += len;
  }
  return out;
}
