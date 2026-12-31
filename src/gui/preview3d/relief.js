// Hills as high as the generated world has them. The generator's world rule is 1 block to 2.35 m of elevation; Arnis builds
// 1 block to a metre times Terrain Height. So the height tiles are stretched before the generator reads them: round the
// elevation at the preview's middle (datum), so that what the generator decides by altitude stays about right there.

const heights = async (bytes) => {
  const bm = await createImageBitmap(new Blob([bytes], { type: 'image/webp' }), { colorSpaceConversion: 'none', premultiplyAlpha: 'none' });
  const c = new OffscreenCanvas(bm.width, bm.height), g = c.getContext('2d', { willReadFrequently: true });
  g.drawImage(bm, 0, 0);
  return g.getImageData(0, 0, bm.width, bm.height);   // Terrarium: metres = r * 256 + g + b / 256 - 32768
};

/** the elevation in metres at a place (u, v: 0..1 inside the tile) of a height tile */
export async function datumOf(bytes, u, v) {
  const { data, width, height } = await heights(bytes), i = 4 * (Math.floor(v * height) * width + Math.floor(u * width));
  return Math.round(data[i] * 256 + data[i + 1] + data[i + 2] / 256 - 32768);
}

/** the tile with every height h made datum + (h - datum) * k */
export async function stretch(bytes, k, datum) {
  const img = await heights(bytes), d = img.data;
  for (let i = 0; i < d.length; i += 4) {
    const h = d[i] * 256 + d[i + 1] + d[i + 2] / 256 - 32768, v = Math.min(65535, Math.max(0, datum + (h - datum) * k + 32768));
    d[i] = v >> 8; d[i + 1] = v & 255; d[i + 2] = (v * 256) & 255;
  }
  return webp(img);
}

/** a lossless WebP of the pixels, alpha left out: the plainest VP8L there is (8 bits a channel, no transforms). WebKit's canvas cannot write WebP. */
export function webp({ data, width, height }) {
  const out = new Uint8Array(width * height * 3 + 400);
  let n = 20, acc = 0, bits = 0;
  const put = (v, len) => { acc |= v << bits; bits += len; while (bits >= 8) { out[n++] = acc & 255; acc >>>= 8; bits -= 8; } };
  const rev = new Uint8Array(256);
  for (let i = 0; i < 256; i++) for (let b = 0; b < 8; b++) rev[i] |= ((i >> b) & 1) << (7 - b);
  put(0x2f, 8); put(width - 1, 14); put(height - 1, 14); put(0, 4); put(0, 3);   // no alpha, version 0; no transform, cache or meta codes
  // green, red, blue: every one of the 256 values 8 bits long (the code lengths themselves coded as "0" or "8")
  for (const size of [280, 256, 256]) {
    put(0, 1); put(12 - 4, 4);
    for (const s of [17, 18, 0, 1, 2, 3, 4, 5, 16, 6, 7, 8]) put(s === 0 || s === 8 ? 1 : 0, 3);
    put(0, 1);
    for (let i = 0; i < size; i++) put(i < 256 ? 1 : 0, 1);
  }
  put(1, 1); put(0, 1); put(1, 1); put(255, 8);   // alpha: always 255
  put(1, 1); put(0, 1); put(0, 1); put(0, 1);     // distance: unused
  for (let i = 0; i < width * height * 4; i += 4) { put(rev[data[i + 1]], 8); put(rev[data[i]], 8); put(rev[data[i + 2]], 8); }
  put(0, 7);
  const size = n - 20, total = n + (size & 1), view = new DataView(out.buffer);
  const tag = (at, s) => { for (let i = 0; i < 4; i++) out[at + i] = s.charCodeAt(i); };
  tag(0, 'RIFF'); view.setUint32(4, total - 8, true); tag(8, 'WEBP'); tag(12, 'VP8L'); view.setUint32(16, size, true);
  return out.slice(0, total);
}
