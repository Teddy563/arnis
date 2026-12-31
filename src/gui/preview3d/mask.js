// A picked area that is not a plain rectangle (a polygon, a turned world): the distance to it, in blocks, over the built
// square, for the shader's soft edge, and its shape as a picture for the plain ground under it.

/** false for one ring of four corners on two x and two z lines */
export function isShape(rings) {
  const r = rings[0], two = (i) => new Set(r.map((p) => Math.round(p[i] / 2))).size === 2;
  return rings.length > 0 && !(rings.length === 1 && r.length === 4 && two(0) && two(1));
}

/** rings of [x, z], a box {x0, z0, w, d} and a texel in blocks -> Float32 distances outside the shape (0 inside), row by row */
export function distances(rings, x0, z0, w, d, cell) {
  const W = Math.ceil(w / cell), D = Math.ceil(d / cell), out = new Float32Array(W * D);
  const edges = rings.flatMap((r) => r.map((p, i) => [p, r[(i + 1) % r.length]]));
  for (let j = 0; j < D; j++) for (let i = 0; i < W; i++) {
    const x = x0 + (i + 0.5) * cell, z = z0 + (j + 0.5) * cell;
    let inside = false, best = Infinity;
    for (const [[ax, az], [bx, bz]] of edges) {
      if ((az > z) !== (bz > z) && x < ax + (z - az) / (bz - az) * (bx - ax)) inside = !inside;
      const dx = bx - ax, dz = bz - az, t = Math.max(0, Math.min(1, ((x - ax) * dx + (z - az) * dz) / (dx * dx + dz * dz || 1)));
      best = Math.min(best, (x - ax - t * dx) ** 2 + (z - az - t * dz) ** 2);
    }
    out[j * W + i] = inside ? 0 : Math.sqrt(best);
  }
  return { data: out, w: W, d: D };
}
