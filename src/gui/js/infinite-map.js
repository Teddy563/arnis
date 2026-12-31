// Arnis Infinite in the map frame (maps.html?infinite=1). No map and no tools: one sees the start
// of the city only, lit in the middle and dissolving into a void, and on it the square that will
// be built, always round the start. Only a live world can be dragged and zoomed. It takes the
// place of mini-map.js's host object, so bbox.js treats the frame as it treats that one. What it
// shows comes from window.parent.arnisInfinite (infinite-mode.js).
(function () {
  if (!/[?&]infinite=1/.test(location.search)) return;
  const host = window.parent.arnisInfinite;
  if (!host) return;

  const REGION = 512;
  /** A city picture is this many pixels square; a pixel is `grow` blocks. */
  const PIXELS = 2816;
  /** How much the light grows with the square, so the start always has weight in it. */
  const GROW = { 512: 1, 1024: 1, 2048: 1.5, 4096: 2, 8192: 2.6 };
  /** Lit and sharp to here from the start, then blurred, then nothing. */
  const [SHARP, DIM, END] = [420, 720, 1080];
  /** How much of the free picture the square takes, from the smallest size to the largest. */
  const FILL = { 512: 0.56, 1024: 0.64, 2048: 0.71, 4096: 0.78, 8192: 0.85 };
  const VOID = '#0f0b17';
  const calm = matchMedia('(prefers-reduced-motion: reduce)');
  /** The middle of the smallest square is the middle of region 0, 0; of the others its corner. */
  const startOf = (side) => (side === REGION ? REGION / 2 : 0);

  const canvasOf = (w, h = w) => Object.assign(document.createElement('canvas'), { width: w, height: h });

  // ---- drawing: a few workers, the most wanted first ------------------------------------------------
  // phones and tablets: at most half of the cores (heat and battery)
  const handheld = /Android|iPhone|iPad|iPod/.test(navigator.userAgent) || (/Macintosh/.test(navigator.userAgent) && navigator.maxTouchPoints > 1);
  const cores = navigator.hardwareConcurrency || 2;
  const workers = Array.from({ length: handheld ? Math.max(1, cores >> 1) : Math.min(8, Math.max(2, cores - 1)) }, () => new Worker('infinite/worker.js'));
  const jobs = []; // { rank, ask, done }, rank 0 first
  let asked = 0;
  const idle = [...workers];
  function pump() {
    while (idle.length && jobs.length) {
      let best = 0;
      for (let i = 1; i < jobs.length; i++) if (jobs[i].rank < jobs[best].rank) best = i;
      // what is drawn ahead leaves half the workers free for what is asked now
      if (jobs[best].rank >= 3 && idle.length <= workers.length / 2) return;
      const w = idle.pop();
      const [job] = jobs.splice(best, 1);
      w.onmessage = ({ data }) => {
        idle.push(w);
        job.done(data);
        pump();
      };
      w.postMessage(job.ask);
    }
  }
  const tile = (rank, ask, tag) => new Promise((done, fail) => {
    jobs.push({ rank, tag, ask: { ...ask, id: ++asked, mood: 'b' }, done: ({ bitmap, error }) => (error ? fail(new Error(error)) : done(bitmap)) });
    pump();
  });

  // ---- the city round the start -----------------------------------------------------------------
  /** Every cell within END of either start: `grow` blocks or finer near it, half that further out.
      `quick` draws a cell where the full picture has sixteen. */
  function city(seed, level, grow, quick, rank, tag) {
    const size_ = quick ? PIXELS / 4 : PIXELS; // a quick picture is a quarter as wide
    const all = canvasOf(size_);
    const block = (grow * PIXELS) / size_; // blocks to a pixel
    const pen = all.getContext('2d');
    pen.imageSmoothingEnabled = false;
    const half = (PIXELS / 2) * grow;
    const fine = grow > 1 ? 2 : 1;
    const reach = END * grow + REGION / 2;
    const waits = [];
    const ring = (step, from, to, skip) => {
      const size = 256 * step;
      for (let ty = from; ty < to; ty++) {
        for (let tx = from; tx < to; tx++) {
          const near = Math.hypot(Math.max(tx * size, -(tx + 1) * size, 0), Math.max(ty * size, -(ty + 1) * size, 0));
          if (near >= reach || skip?.(tx, ty)) continue;
          waits.push({ step, tx, ty, size });
        }
      }
    };
    ring(fine * 2, -3, 3, (tx, ty) => tx >= -1 && tx < 1 && ty >= -1 && ty < 1);
    ring(fine, -2, 2);
    // the middle last in the list draws over the rest, but is asked for first
    return Promise.all(waits.map(({ step, tx, ty }, i) => tile(rank + (step === fine ? 0 : 0.5), { seed, level, step, tx, ty, preview: quick }, tag)
      .then((bitmap) => [bitmap, i]))).then((drawn) => {
      for (const [bitmap, i] of drawn) {
        const { tx, ty, size } = waits[i];
        pen.drawImage(bitmap, (tx * size + half) / block, (ty * size + half) / block, size / block, size / block);
      }
      return all;
    });
  }

  /** The city with the void eating it from the outside: blurred and drained, then gone.
      `at` the start and `grow` as above. */
  function dissolve(all, at, grow) {
    const size = all.width;
    const part = size / PIXELS;
    const middle = (at / grow) * part + size / 2;
    // the radii in pixels of this picture: the light grows, the picture's scale with it
    const [sharp, dim, end] = [SHARP * part, DIM * part, END * part];
    const layer = (source, inner, outer, drain) => {
      const c = canvasOf(size);
      const pen = c.getContext('2d');
      pen.imageSmoothingQuality = 'high';
      pen.drawImage(source, 0, 0, size, size);
      if (drain) {
        pen.globalCompositeOperation = 'saturation';
        pen.fillStyle = `rgba(128, 128, 128, ${drain})`;
        pen.fillRect(0, 0, size, size);
        pen.globalCompositeOperation = 'source-atop';
        pen.fillStyle = `rgba(36, 18, 64, ${drain * 0.6})`;
        pen.fillRect(0, 0, size, size);
      }
      const fade = pen.createRadialGradient(middle, middle, inner, middle, middle, outer);
      fade.addColorStop(0, '#000');
      fade.addColorStop(1, 'rgba(0, 0, 0, 0)');
      pen.globalCompositeOperation = 'destination-in';
      pen.fillStyle = fade;
      pen.fillRect(0, 0, size, size);
      return c;
    };
    // a blur that every browser draws: down and up again
    const small = (from, by) => {
      const c = canvasOf(Math.round(size / by));
      const pen = c.getContext('2d');
      pen.imageSmoothingQuality = 'high';
      pen.drawImage(from, 0, 0, c.width, c.height);
      return c;
    };
    const mid = small(small(all, 2), 4);
    const far = small(small(mid, 1.6), 2);
    const out = canvasOf(size);
    const pen = out.getContext('2d');
    pen.globalAlpha = 0.85;
    pen.drawImage(layer(far, dim, end, 0.85), 0, 0);
    pen.drawImage(layer(mid, sharp + 100 * part, dim + 120 * part, 0.45), 0, 0);
    pen.globalAlpha = 1;
    const near = canvasOf(size);
    const lamp = near.getContext('2d');
    lamp.drawImage(all, 0, 0);
    // in blocks, times `grow`: full to about 250 from the start, gone by 700
    const cells = 176;
    const half = (PIXELS / 2) * grow;
    const edge = maskOf(-half, -half, cells, cells, (2 * half) / cells,
      (x, z) => 1 - smooth(250 * grow, 700 * grow, Math.hypot(x - at, z - at) - uneven(x / grow, z / grow) * 2 * grow));
    lamp.globalCompositeOperation = 'destination-in';
    lamp.drawImage(edge, 0, 0, size, size);
    // lit from the middle
    const glow = lamp.createRadialGradient(middle, middle, 0, middle, middle, sharp * 1.3);
    glow.addColorStop(0, 'rgba(255, 224, 190, 0.22)');
    glow.addColorStop(1, 'rgba(255, 224, 190, 0)');
    lamp.globalCompositeOperation = 'source-atop';
    lamp.fillStyle = glow;
    lamp.fillRect(0, 0, size, size);
    lamp.globalCompositeOperation = 'lighter';
    lamp.globalAlpha = 0.42;
    lamp.drawImage(near, 0, 0);
    pen.drawImage(near, 0, 0);
    return out;
  }

  // ---- the edge of what is lit: wide, soft, a little uneven, never the same twice -------------------
  /** A number 0..1 that stays the same for the same place. */
  const chance = (a, b, c) => {
    const v = Math.sin(a * 127.1 + b * 311.7 + c * 74.7) * 43758.5453;
    return v - Math.floor(v);
  };
  /** Smooth noise 0..1 over the blocks, `cell` blocks to a step. */
  function noise(x, z, cell) {
    const [u, v] = [x / cell, z / cell];
    const [i, j] = [Math.floor(u), Math.floor(v)];
    const [a, b] = [u - i, v - j].map((t) => t * t * (3 - 2 * t));
    const top = chance(i, j, cell) * (1 - a) + chance(i + 1, j, cell) * a;
    const low = chance(i, j + 1, cell) * (1 - a) + chance(i + 1, j + 1, cell) * a;
    return top * (1 - b) + low * b;
  }
  /** How far the edge at x, z stands out of its true place, in blocks. */
  const uneven = (x, z) => (noise(x, z, 373) - 0.5) * 110 + (noise(x, z, 151) - 0.5) * 50;
  const smooth = (from, to, v) => {
    const t = Math.min(1, Math.max(0, (v - from) / (to - from)));
    return t * t * (3 - 2 * t);
  };
  /** A mask over the blocks from (x0, z0), `cell` blocks to a pixel: its alpha is `at(x, z)`. */
  function maskOf(x0, z0, wide, high, cell, at) {
    const c = canvasOf(wide, high);
    const pen = c.getContext('2d');
    const data = pen.createImageData(wide, high);
    for (let j = 0; j < high; j++) {
      for (let i = 0; i < wide; i++) data.data[(j * wide + i) * 4 + 3] = 255 * at(x0 + (i + 0.5) * cell, z0 + (j + 0.5) * cell);
    }
    pen.putImageData(data, 0, 0);
    return c;
  }

  // ---- the pictures kept: of the seed shown, of the next random one, a size or two -------------------
  const views = new Map(); // key -> { canvas, half } , the latest used last
  const making = new Map(); // key -> promise
  const keyOf = (seed, level, s) => `${seed}/${level}/${GROW[s]}/${startOf(s)}`;
  function view(seed, level, s, quick, rank) {
    const key = keyOf(seed, level, s);
    const kept = views.get(key);
    if (kept && (quick || !kept.quick)) {
      views.delete(key);
      views.set(key, kept);
      return Promise.resolve(kept);
    }
    const tag = `${key}/${quick}`;
    for (const job of jobs) if (job.tag === tag) job.rank = Math.min(job.rank, rank);
    if (!making.has(tag)) {
      const grow = GROW[s];
      making.set(tag, city(seed, level, grow, quick, rank, tag).then((all) => {
        making.delete(tag);
        const made = { canvas: dissolve(all, startOf(s), grow), half: (PIXELS / 2) * grow, quick };
        if (!quick || !views.has(key)) views.set(key, made);
        while (views.size > 3) views.delete(views.keys().next().value);
        return views.get(key);
      }));
    }
    return making.get(tag);
  }

  // ---- a live world: the regions built round the players, and who is there --------------------------
  const lit = new Map(); // "rx,rz" -> { rx, rz, picture, open, since }
  let players = new Map(); // name -> { head, x, z, to: [x, z] }
  /** The pictures of the lit regions, and of those round them, over which the edge fades. */
  const tiles = new Map(); // "rx,rz" -> { rx, rz, art } (art null while it is drawn)
  function fetchTile(rx, rz, rank) {
    const key = `${rx},${rz}`;
    if (tiles.has(key)) return;
    const made = { rx, rz, art: null };
    tiles.set(key, made);
    tile(rank, { seed: host.seed, level: host.level, step: 2, tx: rx, ty: rz }).then((bitmap) => {
      const art = canvasOf(bitmap.width);
      const pen = art.getContext('2d');
      pen.drawImage(bitmap, 0, 0);
      pen.globalCompositeOperation = 'lighter';
      pen.globalAlpha = 0.6;
      pen.drawImage(bitmap, 0, 0);
      made.art = art;
      stale = true;
      redraw();
    }, () => tiles.delete(key));
  }
  let stale = false; // the mask no longer says what is lit
  /** One region, 512 x 512: being built, or `open` to walk in. */
  function light(rx, rz, open) {
    const key = `${rx},${rz}`;
    const region = lit.get(key);
    if (region && (region.open || !open)) return;
    lit.set(key, { rx, rz, open });
    fetchTile(rx, rz, 0.8);
    for (let dz = -1; dz <= 1; dz++) for (let dx = -1; dx <= 1; dx++) fetchTile(rx + dx, rz + dz, 0.9);
    stale = true;
    redraw();
  }
  /** What the server side tells: `ready` and (if it can) `building` as [rx, rz] pairs, players as
      { name, x, z, head } with `head` a picture of 8 x 8 (canvas, image or data URL). */
  window.arnisInfiniteLive = {
    /** One status of the live server; null when there is no session. */
    show(data) {
      turnLive(!!data && !['stopped', 'failed'].includes(data.phase));
      if (!data) return this.clear();
      this.regions(data.ready || [], data.building || []);
      this.players(data.players || []);
    },
    regions(ready, building = []) {
      for (const [rx, rz] of building) light(rx, rz, false);
      for (const [rx, rz] of ready) light(rx, rz, true);
    },
    players(list) {
      const next = new Map();
      for (const { name, x, z, head } of list) {
        const old = players.get(name);
        next.set(name, { head, x: old ? old.x : x, z: old ? old.z : z, to: [x, z] });
      }
      players = next;
      redraw();
    },
    clear() {
      lit.clear();
      tiles.clear();
      mask = before = null;
      players.clear();
      redraw();
    },
  };
  /** How much of x, z belongs to the regions `cells`: 1 well inside, 0 well outside, along the
      uneven line. */
  function inside(cells, x, z, from_ = -90, to = 120) {
    const [rx, rz] = [Math.floor(x / REGION), Math.floor(z / REGION)];
    const here = cells.has(`${rx},${rz}`);
    let far = REGION; // to the nearest square of the other kind
    for (let dz = -1; dz <= 1; dz++) {
      for (let dx = -1; dx <= 1; dx++) {
        if (cells.has(`${rx + dx},${rz + dz}`) === here) continue;
        const [ax, az] = [(rx + dx) * REGION, (rz + dz) * REGION];
        far = Math.min(far, Math.hypot(Math.max(ax - x, x - ax - REGION, 0), Math.max(az - z, z - az - REGION, 0)));
      }
    }
    return smooth(from_, to, (here ? far : -far) + uneven(x, z));
  }
  /** How faint a region is while it is built. */
  const FAINT = 0.34;
  const CELL = 32; // blocks to a pixel of the mask
  let mask = null; // { art, x, z, wide, high, since }
  let before = null; // the one it takes over from
  /** The mask of all that is lit: built is 1, being built is faint. */
  function remask(now) {
    stale = false;
    // a region shows once its picture is here; where one round it is still missing, the edge
    // fades out before it
    const drawn = new Map([...tiles].filter(([, t]) => t.art));
    const all = new Map([...lit].filter(([key]) => drawn.has(key)));
    const open = new Set([...all].filter(([, r]) => r.open).map(([key]) => key));
    const said = `${[...all.keys()].map((key) => key + (open.has(key) ? '+' : '')).join(' ')} ${drawn.size}`;
    if (!all.size || said === mask?.said) return;
    const xs = [...all.values()].map((r) => r.rx);
    const zs = [...all.values()].map((r) => r.rz);
    const [x, z] = [(Math.min(...xs) - 1) * REGION, (Math.min(...zs) - 1) * REGION];
    const wide = ((Math.max(...xs) - Math.min(...xs) + 3) * REGION) / CELL;
    const high = ((Math.max(...zs) - Math.min(...zs) + 3) * REGION) / CELL;
    const art = maskOf(x, z, wide, high, CELL, (px, pz) =>
      Math.min(Math.max(inside(open, px, pz), FAINT * inside(all, px, pz)), inside(drawn, px, pz, 80, 220)));
    before = mask;
    mask = { art, said, x, z, wide: wide * CELL, high: high * CELL, since: now };
  }
  // the lit pictures on their own sheet, and the knife that cuts them to the mask
  const sheet = document.createElement('canvas');
  const knife = document.createElement('canvas');
  /** The regions; true while something still changes. */
  function ground(pen, sx, sz, scale, now) {
    // one opening at a time: the next waits for the fade to end
    if (stale && (!mask || calm.matches || now - mask.since >= 900)) remask(now);
    if (!mask) return false;
    const { width, height } = pen.canvas;
    for (const c of [sheet, knife]) if (c.width !== width || c.height !== height) Object.assign(c, { width, height });
    const [paint, blade] = [sheet, knife].map((c) => {
      const to = c.getContext('2d');
      to.setTransform(1, 0, 0, 1, 0, 0);
      to.globalCompositeOperation = 'source-over';
      to.globalAlpha = 1;
      to.clearRect(0, 0, width, height);
      to.setTransform(pen.getTransform());
      return to;
    });
    for (const { rx, rz, art } of tiles.values()) {
      if (!art) continue;
      // whole pixels, so that neighbours leave no seam
      const [x0, x1] = [sx(rx * REGION), sx((rx + 1) * REGION)].map(Math.round);
      const [y0, y1] = [sz(rz * REGION), sz((rz + 1) * REGION)].map(Math.round);
      paint.drawImage(art, x0, y0, x1 - x0, y1 - y0);
    }
    // a new mask comes in over the old, so that a region opens softly
    const t = calm.matches ? 1 : Math.min(1, (now - mask.since) / 900);
    blade.imageSmoothingQuality = 'high';
    blade.globalCompositeOperation = 'lighter';
    for (const [m, alpha] of [[before, 1 - t], [mask, t]]) {
      if (!m || alpha <= 0) continue;
      blade.globalAlpha = alpha;
      blade.drawImage(m.art, sx(m.x), sz(m.z), m.wide * scale, m.high * scale);
    }
    paint.setTransform(1, 0, 0, 1, 0, 0);
    paint.globalCompositeOperation = 'destination-in';
    paint.drawImage(knife, 0, 0);
    pen.save();
    pen.setTransform(1, 0, 0, 1, 0, 0);
    pen.drawImage(sheet, 0, 0);
    pen.restore();
    return t < 1 || stale;
  }
  // The players, as Arnis' own live map draws them (bbox.js setLivePlayers, css/bbox.css).
  const crowd = Object.assign(document.createElement('div'), { id: 'infinite-players' });
  const markers = new Map(); // name -> element
  let hits = []; // where they are on screen: { name, x, top, wide, high }
  function markerOf(name) {
    let node = markers.get(name);
    if (!node) {
      node = Object.assign(document.createElement('div'), { className: 'live-player-marker' });
      node.innerHTML = '<span class="live-player-dot"></span><span class="live-player-name"></span>';
      node.lastChild.textContent = name;
      markers.set(name, node);
      crowd.append(node);
    }
    return node;
  }
  /** Puts each player's marker on its place; one that would cover another moves up. */
  function people(sx, sz, scale) {
    let busy = false;
    hits = [];
    for (const [name, node] of markers) {
      if (players.has(name)) continue;
      node.remove();
      markers.delete(name);
    }
    const all = [...players].map(([name, p]) => {
      const step = calm.matches ? 1 : 0.08;
      p.x += (p.to[0] - p.x) * step;
      p.z += (p.to[1] - p.z) * step;
      busy ||= Math.hypot(p.to[0] - p.x, p.to[1] - p.z) * scale > 0.5;
      return { name, head: p.head, x: Math.round(sx(p.x)), y: Math.round(sz(p.z)) };
    }).sort((a, b) => b.y - a.y || a.x - b.x);
    for (const { name, head, x, y } of all) {
      const node = markerOf(name);
      // as bbox.js: the face replaces the dot once the server sent the skin
      if (head && node.dataset.head !== head && /^data:image\/png;base64,/.test(head)) {
        node.dataset.head = head;
        node.firstChild.replaceWith(Object.assign(document.createElement('img'), { className: 'live-player-head', alt: '', src: head }));
      }
      // the marker is 18 pixels square; its name ends 4 above it and is about 19 high
      const wide = Math.max(18, node.lastChild.offsetWidth);
      const HIGH = 41;
      let top = y - 9 - 23;
      const over = () => hits.find((t) => Math.abs(t.x - x) < (t.wide + wide) / 2 && top < t.top + t.high && t.top < top + HIGH);
      for (let other = over(); other; other = over()) top = other.top - HIGH - 1;
      hits.push({ name, x, top, wide, high: HIGH });
      node.style.transform = `translate(${x - 9}px, ${top + 23}px)`;
    }
    return busy;
  }

  // ---- the picture --------------------------------------------------------------------------------
  const canvas = Object.assign(document.createElement('canvas'), { id: 'infinite-void' });
  const grain = Object.assign(document.createElement('div'), { id: 'infinite-grain' });
  const home = Object.assign(document.createElement('button'), { id: 'infinite-home', type: 'button', textContent: 'Back to the center', hidden: true });

  let side = host.side;
  let picture = null; // the view on screen
  let under = null; // and the one it takes over from
  let changed = 0; // when it did
  let sinking = false; // the old start going down
  let live = false;
  /** Where a live world is looked at from, and whom the view follows. */
  let cam = { x: 0, z: 0, zoom: 1 };
  let follow = null;
  let shown = { x: startOf(side), z: startOf(side), zoom: 1, side, fill: FILL[side], light: 0 };
  let from = null;
  let since = 0;
  let pending = false;

  const goal = () => ({
    ...(live ? cam : { x: startOf(side), z: startOf(side), zoom: 1 }),
    side,
    fill: FILL[side],
    // under a live world the start is only a faint ground: what is built lights up
    light: sinking ? shown.light : !picture ? 0 : live ? 0.22 : 1,
  });
  const redraw = () => {
    if (!pending) requestAnimationFrame(frame);
    pending = true;
  };
  /** Goes from what is shown to the goal in half a second. */
  function move() {
    from = calm.matches ? null : { ...shown };
    since = performance.now();
    redraw();
  }

  function frame(now) {
    pending = false;
    const followed = live && players.get(follow);
    // with reduced motion a head jumps, and the view with it
    if (followed) [cam.x, cam.z] = calm.matches ? followed.to : [followed.x, followed.z];
    const to = goal();
    if (from) {
      const t = Math.min(1, Math.max(0, (now - since) / 500));
      const e = 1 - (1 - t) ** 3;
      for (const key of ['x', 'z', 'fill', 'light']) shown[key] = from[key] + (to[key] - from[key]) * e;
      for (const key of ['side', 'zoom']) shown[key] = from[key] * (to[key] / from[key]) ** e;
      if (t < 1) redraw();
      else from = null;
    } else shown = to;
    draw(now);
  }

  /** The middle of the picture: the title above and the seed's bar below keep clear. */
  const middle = () => [canvas.clientWidth / 2, canvas.clientHeight / 2 + 20];
  /** Screen pixels to a block. */
  const scaleOf = ({ fill, side: s, zoom }) => ((Math.max(160, Math.min(canvas.clientWidth, canvas.clientHeight - (canvas.clientHeight < 500 ? 120 : 190))) * fill) / s) * zoom;

  function draw(now = performance.now()) {
    const ratio = window.devicePixelRatio || 1;
    const w = canvas.clientWidth;
    const h = canvas.clientHeight;
    if (!w || !h) return;
    if (canvas.width !== Math.round(w * ratio) || canvas.height !== Math.round(h * ratio)) {
      canvas.width = Math.round(w * ratio);
      canvas.height = Math.round(h * ratio);
    }
    const pen = canvas.getContext('2d');
    pen.setTransform(ratio, 0, 0, ratio, 0, 0);
    pen.fillStyle = VOID;
    pen.fillRect(0, 0, w, h);
    const { x, z } = shown;
    const scale = scaleOf(shown);
    const [cx, cy] = middle();
    if (picture) {
      // a sharper or a wider picture comes in over the one before it
      const over = calm.matches || !under ? 1 : Math.min(1, (now - changed) / 350);
      pen.imageSmoothingQuality = 'high';
      const put = ({ canvas: from_, half: h_ }, alpha) => {
        pen.globalAlpha = alpha * shown.light;
        pen.drawImage(from_, cx + (-h_ - x) * scale, cy + (-h_ - z) * scale, h_ * 2 * scale, h_ * 2 * scale);
      };
      if (over < 1) put(under, 1 - over);
      put(picture, over);
      pen.globalAlpha = 1;
      if (over < 1) redraw();
      else under = null;
    }
    const sx = (v) => cx + (v - x) * scale;
    const sz = (v) => cy + (v - z) * scale;
    if (ground(pen, sx, sz, scale, now)) redraw();
    if (!live) square(pen, cx, cy, (shown.side / 2) * scale, w, h);
    // the players over everything
    if (people(sx, sz, scale)) redraw();
    canvas.dataset.scale = scale;
  }

  /** What will be built: darker outside, a thin light border with corner marks, the size on it. */
  function square(pen, cx, cy, half, w, h) {
    const [l, t, wide] = [Math.round(cx - half) + 0.5, Math.round(cy - half) + 0.5, Math.round(half * 2)];
    pen.fillStyle = 'rgba(7, 4, 14, 0.62)';
    pen.beginPath();
    pen.rect(0, 0, w, h);
    pen.rect(l, t, wide, wide);
    pen.fill('evenodd');
    pen.strokeStyle = 'rgba(255, 244, 224, 0.7)';
    pen.lineWidth = 1;
    pen.strokeRect(l, t, wide, wide);
    pen.strokeStyle = '#fff4e0';
    pen.lineWidth = 3;
    pen.beginPath();
    for (const [x, y, dx, dy] of [[l, t, 1, 1], [l + wide, t, -1, 1], [l, t + wide, 1, -1], [l + wide, t + wide, -1, -1]]) {
      pen.moveTo(x - dx, y + dy * 18);
      pen.lineTo(x - dx, y - dy);
      pen.lineTo(x + dx * 18, y - dy);
    }
    pen.stroke();
    const words = `${side} x ${side}`;
    pen.font = '500 12px Inter, Avenir, Helvetica, Arial, sans-serif';
    pen.textAlign = 'center';
    const room = pen.measureText(words).width + 18;
    pen.fillStyle = 'rgba(15, 11, 23, 0.92)';
    pen.fillRect(cx - room / 2, t + wide - 10, room, 20);
    pen.fillStyle = '#d9d3e6';
    pen.fillText(words, cx, t + wide + 4);
  }

  /** The square is always round the start. */
  function tell() {
    const start = startOf(side);
    host.place([start - side / 2, start - side / 2]);
    canvas.setAttribute('aria-label', live ? 'The live world. Arrow keys move the view, plus and minus zoom.'
      : `The place that will be built: ${side} x ${side} blocks round the start.`);
  }

  // ---- the seed: the start fades into the void and the new one comes out of it --------------------
  let seed = null;
  let turn = 0;
  /** The random seed the dice gives next, drawn ahead while there is nothing else to do. */
  let spare = String(Math.floor(Math.random() * 1e9));
  function show(next, fade) {
    under = fade ? picture : null;
    changed = performance.now();
    picture = next;
    redraw();
    host.drawn();
  }
  async function load() {
    const now = `${host.seed}/${host.level}`;
    if (now === seed) return;
    seed = now;
    window.arnisInfiniteLive.clear();
    window.arnisInfiniteLive.show(host.liveData);
    follow = null;
    cam = atStart();
    tell();
    refine();
  }
  /** The picture for the seed and size of now: what is at hand at once, then the full one. */
  async function refine() {
    const mine = ++turn;
    const [text, level, s] = [host.seed, host.level, side];
    const began = performance.now();
    const stats = (window.arnisInfiniteStats = { ready: false });
    // what nobody waits for any more is not drawn
    for (let i = jobs.length - 1; i >= 0; i--) if (jobs[i].rank < 2) jobs[i].rank = 3;
    const fresh = views.get(keyOf(text, level, s))?.quick !== false;
    const newSeed = !picture || picture.seed !== now_();
    // the old start sinks into the void
    if (newSeed && picture) {
      sinking = true;
      const t0 = performance.now();
      await new Promise((done) => {
        const sink = (t) => {
          const e = calm.matches ? 1 : Math.min(1, (t - t0) / 200);
          shown.light = 1 - e;
          from = null;
          draw();
          if (e < 1 && mine === turn) requestAnimationFrame(sink);
          else done();
        };
        requestAnimationFrame(sink);
      });
      if (mine !== turn) return;
      sinking = false;
      picture = under = null;
      shown = { ...goal(), light: 0 };
    }
    try {
      if (fresh) {
        const rough = await view(text, level, s, true, 0);
        if (mine !== turn) return;
        rough.seed = now_();
        stats.rough = performance.now() - began;
        const first = !picture;
        show(rough, !first && !newSeed);
        if (first) {
          shown = { ...goal(), light: 0 };
          move();
        }
      }
      const full = await view(text, level, s, false, 1);
      if (mine !== turn) return;
      full.seed = now_();
      const first = !picture;
      show(full, !first);
      if (first) {
        shown = { ...goal(), light: 0 };
        move();
      }
    } catch (e) {
      console.error(e);
      host.drawn();
      return;
    }
    stats.ms = performance.now() - began;
    stats.ready = true;
    // while idle: the next random seed
    view(spare, level, side, false, 3).then(() => { stats.spare = true; }, (e) => console.error(e));
  }
  const now_ = () => seed;
  window.arnisInfiniteRedraw = load;
  window.arnisInfiniteSide = (next) => {
    const before = keyOf(host.seed, host.level, side);
    side = next;
    tell();
    move();
    if (keyOf(host.seed, host.level, side) !== before) refine();
  };

  // ---- a live world is looked round in: drag, zoom, follow a player ---------------------------
  const atStart = () => ({ x: startOf(side), z: startOf(side), zoom: 1 });
  function turnLive(on) {
    if (on === live) return;
    live = on;
    follow = null;
    cam = atStart();
    home.hidden = !on;
    // the seed of a running world stays readable and cannot be changed
    const [dice, field] = [document.getElementById('search-btn'), document.getElementById('city-search')];
    if (dice) dice.hidden = on;
    if (field) field.readOnly = on;
    canvas.classList.toggle('is-live', on);
    if (on) canvas.tabIndex = 0;
    else canvas.removeAttribute('tabindex');
    tell();
    move();
  }
  /** How far the view goes: all that is unlocked, and a little way into the void. */
  function bounds() {
    const half = side / 2;
    const [x0, z0] = [startOf(side) - half, startOf(side) - half];
    const xs = [x0, x0 + side];
    const zs = [z0, z0 + side];
    for (const { rx, rz } of lit.values()) {
      xs.push(rx * REGION, (rx + 1) * REGION);
      zs.push(rz * REGION, (rz + 1) * REGION);
    }
    for (const { to: [x, z] } of players.values()) {
      xs.push(x);
      zs.push(z);
    }
    return [xs, zs].map((v) => [Math.min(...v) - 250, Math.max(...v) + 250]);
  }
  /** Past the end the view gives way less and less. */
  const soft = (v, [lo, hi]) => {
    const give = (by) => 220 * (1 - Math.exp(-by / 220));
    return v < lo ? lo - give(lo - v) : v > hi ? hi + give(v - hi) : v;
  };
  /** Back inside the bounds, where a pull went past them. */
  function settle() {
    const [bx, bz] = bounds();
    const x = Math.min(bx[1], Math.max(bx[0], cam.x));
    const z = Math.min(bz[1], Math.max(bz[0], cam.z));
    if (x === cam.x && z === cam.z) return;
    Object.assign(cam, { x, z });
    move();
  }
  /** Zooms by `by`, the block under (px, py) staying there. */
  function zoom(by, px, py) {
    const [cx, cy] = middle();
    const before = scaleOf({ ...shown, ...cam });
    const [wx, wz] = [cam.x + (px - cx) / before, cam.z + (py - cy) / before];
    cam.zoom = Math.min(4, Math.max(0.25, cam.zoom * by));
    const after = scaleOf({ ...shown, ...cam });
    if (!follow) Object.assign(cam, { x: wx - (px - cx) / after, z: wz - (py - cy) / after });
    from = null;
    settle();
    redraw();
  }
  function hands() {
    const fingers = new Map(); // pointer id -> [x, y]
    let drag = null;
    const at = (e) => {
      const r = canvas.getBoundingClientRect();
      return [e.clientX - r.left, e.clientY - r.top];
    };
    const headAt = ([x, y]) => hits.find((t) => Math.abs(x - t.x) <= t.wide / 2 && y >= t.top && y <= t.top + t.high);
    const grab = ([x, y]) => ({ px: x, py: y, x0: shown.x, z0: shown.z, moved: false });
    canvas.addEventListener('pointerdown', (e) => {
      if (!live || e.button) return;
      canvas.setPointerCapture(e.pointerId);
      fingers.set(e.pointerId, at(e));
      drag = fingers.size === 1 ? grab(at(e)) : null;
    });
    canvas.addEventListener('pointermove', (e) => {
      if (!live) return;
      const now = at(e);
      if (!fingers.has(e.pointerId)) {
        canvas.style.cursor = headAt(now) ? 'pointer' : '';
        return;
      }
      if (fingers.size === 2) {
        const apart = () => { const [a, b] = [...fingers.values()]; return Math.hypot(a[0] - b[0], a[1] - b[1]); };
        const before = apart();
        fingers.set(e.pointerId, now);
        const [a, b] = [...fingers.values()];
        if (before) zoom(apart() / before, (a[0] + b[0]) / 2, (a[1] + b[1]) / 2);
        return;
      }
      fingers.set(e.pointerId, now);
      if (!drag || (!drag.moved && Math.hypot(now[0] - drag.px, now[1] - drag.py) < 6)) return;
      drag.moved = true;
      follow = null;
      from = null;
      const scale = Number(canvas.dataset.scale);
      const [bx, bz] = bounds();
      cam.x = soft(drag.x0 - (now[0] - drag.px) / scale, bx);
      cam.z = soft(drag.z0 - (now[1] - drag.py) / scale, bz);
      redraw();
    });
    const drop = (e) => {
      if (!fingers.delete(e.pointerId)) return;
      if (fingers.size) {
        drag = { ...grab([...fingers.values()][0]), moved: true };
        return;
      }
      const head = drag && !drag.moved && e.type === 'pointerup' && headAt(at(e));
      drag = null;
      if (head) {
        follow = head.name;
        move();
      } else settle();
    };
    canvas.addEventListener('pointerup', drop);
    canvas.addEventListener('pointercancel', drop);
    canvas.addEventListener('wheel', (e) => {
      if (!live) return;
      e.preventDefault();
      zoom(Math.exp(-e.deltaY / 500), ...at(e));
    }, { passive: false });
    canvas.addEventListener('keydown', (e) => {
      if (!live) return;
      const by = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
      const near = { '+': 1.25, '=': 1.25, '-': 0.8 }[e.key];
      if (!by && !near) return;
      e.preventDefault();
      if (near) return zoom(near, ...middle());
      follow = null;
      const step = 80 / Number(canvas.dataset.scale);
      cam.x += by[0] * step;
      cam.z += by[1] * step;
      settle();
      move();
    });
    home.addEventListener('click', () => {
      follow = null;
      cam = atStart();
      move();
    });
  }

  // ---- the place search's bar holds the seed ---------------------------------------------------
  const DICE = '<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="3" width="18" height="18" rx="4"/><path d="M8 8h.01M16 8h.01M12 12h.01M8 16h.01M16 16h.01" stroke-width="3"/></svg>';
  function find() {
    // search.js sets itself up on these fields a second later: there is no place to search here
    if (typeof citySearch !== 'undefined') citySearch.init = () => {};
    const box = document.getElementById('search-container');
    box.style.display = '';
    const field = document.getElementById('city-search');
    const dice = document.getElementById('search-btn');
    field.dataset.own = '1'; // bbox.js leaves its words alone
    field.placeholder = 'Seed: a number or any word';
    field.setAttribute('aria-label', 'Seed');
    field.spellcheck = false;
    field.maxLength = 40;
    field.value = host.typed;
    dice.setAttribute('aria-label', 'Random seed');
    dice.title = 'Random seed';
    dice.innerHTML = DICE;
    const use = (text) => {
      if (text.trim() === host.typed) return;
      host.setSeed(text);
      field.value = host.typed;
      load();
    };
    field.addEventListener('change', () => use(field.value));
    field.addEventListener('keydown', (e) => { if (e.key === 'Enter') { use(field.value); field.blur(); } });
    dice.addEventListener('click', () => {
      const next = spare;
      spare = String(Math.floor(Math.random() * 1e9));
      use(next);
    });
    L.DomEvent.disableClickPropagation(box);
  }

  window.arnisMini = {
    mapOptions: { minZoom: 0, maxZoom: 7, zoomSnap: 0 },
    start(map) {
      document.documentElement.classList.remove('globe-boot');
      document.body.classList.add('mini', 'infinite');
      map.attributionControl?.setPrefix(false);
      for (const handler of ['dragging', 'touchZoom', 'doubleClickZoom', 'boxZoom', 'keyboard', 'scrollWheelZoom']) map[handler]?.disable();
      const box = map.getContainer();
      box.append(canvas, grain, crowd, home);
      for (const node of [canvas, home]) {
        L.DomEvent.disableClickPropagation(node);
        L.DomEvent.on(node, 'wheel', (e) => { L.DomEvent.stop(e); });
      }
      // a small picture of noise, drifting by (infinite.css)
      const noise = canvasOf(128);
      const pen = noise.getContext('2d');
      const dots = pen.createImageData(128, 128);
      for (let i = 0; i < dots.data.length; i += 4) {
        dots.data.fill(Math.random() * 255, i, i + 3);
        dots.data[i + 3] = 14;
      }
      pen.putImageData(dots, 0, 0);
      grain.style.backgroundImage = `url(${noise.toDataURL()})`;
      new ResizeObserver(redraw).observe(canvas);
      hands();
      find();
      turnLive(!!host.liveData && !['stopped', 'failed'].includes(host.liveData.phase));
      tell();
      load();
    },
    tools() {},
    // no 3D button in this mode: what button.js adds is never put on the page
    addTool: () => document.createElement('a'),
    search: () => [],
    around() {},
  };
})();
