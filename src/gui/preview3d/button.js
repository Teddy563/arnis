// The "3D" toggle of the map's tool column (classic script after bbox.js). Pressed, the flat map tilts in place and the land
// is built on it: a see-through frame inside the map, under its controls, follows the map's own centre and zoom.
// Nothing of the preview is loaded before the first press. Going back to 2D keeps the frame: what is built stays on the flat
// map inside the picked area and goes on building. It goes, with everything it holds, when that area is deleted or another
// place is picked, or the world type changes.
(function () {
  var VIEW_METRES = 3500, TILT_MS = 700;
  // pitch is the camera's height over the horizon: 90 straight down. 3D opens tilted 57 degrees from that; by hand, 0 to 75.
  var TILTED = 33, LOWEST = 15, lastYaw = 0;
  function tiltBy(deg) { cam.pitch = Math.min(90, Math.max(LOWEST, cam.pitch - deg)); }
  // turn round the middle of the picked area (when it is in view): the map moves so that the middle stays where it is
  function turnTo(yaw) {
    var rings = picked(), was = cam.yaw * Math.PI / 180, a = yaw * Math.PI / 180;
    cam.yaw = yaw;
    if (!rings.length) return;
    var mid = L.latLngBounds([].concat.apply([], rings)).getCenter(); if (!map.getBounds().contains(mid)) return;
    var z = map.getZoom(), s = map.project(mid, z), c = map.project(map.getCenter(), z), dx = c.x - s.x, dy = c.y - s.y;
    var x = dx * Math.cos(was) + dy * Math.sin(was), y = -dx * Math.sin(was) + dy * Math.cos(was);
    map.setView(map.unproject([s.x + x * Math.cos(a) - y * Math.sin(a), s.y + x * Math.sin(a) + y * Math.cos(a)], z), z, { animate: false });
  }
  var over = null, shift = [0, 0], saved = null;   // the flat map's middle and zoom when 3D was switched on
  var frame = null, view = null, layers = [], btn = null, bar = null, compass = null, turnLine = null;
  // flat: back in 2D with the built squares kept; hiddenTiles: the layer button has put them away
  var flat = false, hiddenTiles = false, shape = '', watch = 0, pane = null, KEEP_METRES = 5000;
  var turned = null;   // Arnis' own world rotation, as the map draws it: {corners, angle}; the view's turning never touches it
  var cam = { yaw: 0, pitch: 90 }, anim = 0, tilting = false, pointers = new Map();
  var still = function () { return window.matchMedia('(prefers-reduced-motion: reduce)').matches; };

  function near() {
    var b = map.getBounds(), c = map.getCenter();
    return Math.min(map.distance([c.lat, b.getWest()], [c.lat, b.getEast()]), map.distance([b.getSouth(), c.lng], [b.getNorth(), c.lng])) <= VIEW_METRES;
  }
  // The settings of the next run that the preview's generator knows too. Its own default is the regional style with
  // concrete roads; the app's is neither, so that is switched off unless the settings ask for it. Trees: legacy or pack.
  function settings() {
    var page = window.parent.document, seg = function (id) { var el = page.querySelector('#' + id + ' .segment.active'); return el && el.dataset.v; };
    var regional = seg('meld-regional-style-group') === 'on' || seg('meld-road-surface-group') === 'concrete';
    var legacy = page.getElementById('legacy-trees-toggle');
    var mode = page.getElementById('generation-mode-select').value;
    var on = function (id) { var el = page.getElementById(id); return !!(el && el.checked && !el.disabled); };
    var off = function (id) { var el = page.getElementById(id); return !!(el && !el.checked); };
    var opts = (regional ? '' : 'regional=off\ngardens=on\n') + (mode === 'geo-only' ? 'flat=on\n' : '') + (mode === 'terrain-only' ? 'bare=on\n' : '') +
      (off('overture-toggle') ? 'nobld=on\n' : '') + (off('canopy-height-toggle') ? 'nocanopy=on\n' : '') +
      (on('post-apocalyptic-toggle') ? 'decay=fallout\n' : '');
    var hills = page.getElementById('height-multiplier-slider'); if (hills && +hills.value !== 1) opts += 'terrain=' + +hills.value + '\n';
    return (opts ? '&opts=' + encodeURIComponent(opts) : '') + (legacy && legacy.checked ? '&trees=proc' : '');
  }
  function picked() {
    // a rotated world builds the turned area: that is what gets outlined (the land itself is shown unturned)
    if (turned) return [turned.corners.map(function (p) { return Array.isArray(p) ? p : [p.lat, p.lng]; })];
    return (drawnItems ? drawnItems.getLayers() : []).filter(function (l) { return l.getLatLngs; }).map(function (l) {
      var ll = l.getLatLngs(); while (Array.isArray(ll[0])) ll = ll[0];
      return ll.map(function (p) { return [p.lat, p.lng]; });
    });
  }
  // the flat map's own tiles, to lie on the ground: its current layer near the centre, coarser rings round it out to the horizon
  function ground() {
    var layer = null; map.eachLayer(function (l) { if (l instanceof L.TileLayer && l._url) layer = l; });
    var z0 = Math.round(layer && layer._tileZoom !== undefined ? layer._tileZoom : map.getZoom()), c = map.getCenter(), s = map.getSize(), out = [];
    [[z0 - 4, 2, -1], [z0 - 2, 3, 0], [z0, Math.ceil(Math.max(s.x, s.y) / 512) + 1, 1]].forEach(function (ring) {
      var z = ring[0], r = ring[1], n = Math.pow(2, z), p = map.project(c, z), tx = Math.floor(p.x / 256), ty = Math.floor(p.y / 256);
      for (var y = ty - r; y <= ty + r; y++) for (var x = tx - r; x <= tx + r; x++) {
        if (y < 0 || y >= n) continue;
        var wx = ((x % n) + n) % n, url;
        var osm = 'https://tile.openstreetmap.org/' + z + '/' + wx + '/' + y + '.png';
        if (layer) { var was = layer._tileZoom; layer._tileZoom = z; url = layer.getTileUrl(L.point(wx, y)); layer._tileZoom = was; }
        else url = osm;   // a vector basemap has no tile pictures
        var a = map.unproject([x * 256, y * 256], z), b = map.unproject([(x + 1) * 256, (y + 1) * 256], z);
        out.push({ url: url, alt: osm, n: a.lat, w: a.lng, s: b.lat, e: b.lng, level: ring[2] });
      }
    });
    return out;
  }
  // the compass (always there in 3D) and the line about a rotated world
  function marks() {
    if (compass) { compass.style.display = view && !flat ? '' : 'none'; compass.style.setProperty('--north', -cam.yaw + 'deg'); }
    var text = view && turned && Math.abs(turned.angle) >= 0.05 ? 'World rotated by ' + Math.abs(turned.angle).toFixed(1).replace(/\.0$/, '') + ' degrees' : '';
    if (!text) { if (turnLine) turnLine.remove(); turnLine = null; return; }
    if (!turnLine) { turnLine = document.createElement('span'); turnLine.className = 'preview3d-turned'; turnLine.setAttribute('role', 'status'); map.getContainer().appendChild(turnLine); }
    turnLine.textContent = text;
  }
  function turnBy(deg) { if (view && !flat) { turnTo(Math.round((cam.yaw + deg) / 15) * 15); send(true); } }
  // one press turns north up, the shorter way round, tilt, middle and zoom kept; north already up, a press goes straight down
  function north() {
    if (!view || flat) return;
    cam.yaw -= 360 * Math.round(cam.yaw / 360);
    var up = Math.abs(cam.yaw) < 0.5;
    tiltTo(up ? 90 : cam.pitch, 0, function () { send(true); }, 400);
  }
  function send(all) {
    marks();
    if (!view) return;
    var o = at();
    delete o.level; o.tilting = tilting;
    if (all) o.picked = picked();
    // the oldest sheet carries the map's tiles and sets the street level; newer ones are laid on it
    layers.forEach(function (l, i) {
      if (!l.view) return;
      l.view.set(Object.assign({}, o, i ? { level: layers[0].view.level } : all && !flat ? { ground: ground() } : {}));
    });
    if (all) limitLine();
  }

  // ---- the settings changed: a new sheet is laid over the old one and takes its squares over one by one ----
  var shown = '', others = {}, timer = 0, watching = 0;
  // what changes the next world but not this picture
  var UNSEEN = ['winter-toggle', 'christmas-group', 'interior-toggle', 'lowered-streets-toggle', 'signage-group',
    'scale-value-slider', 'fillground-toggle', 'caves-toggle', 'field-preset-group', 'tree-density-slider', 'tree-mix-group', 'tree-height-slider',
    'meld-rocks-toggle', 'meld-bushes-toggle', 'trees-toggle', 'max-tree-size-group', 'meld-tree-realm-select', 'ground-plants-slider',
    'big-rocks-slider', 'structures-toggle', 'villages-toggle', 'moving-cars-toggle', 'traffic-lights-toggle', 'police-chase-toggle',
    'pedestrians-toggle', 'disasters-toggle', 'zombie-outbreak-toggle', 'map-item-toggle', 'live-map-toggle', 'start-book-toggle', 'disable-height-limit-toggle', 'world-type-group',
    'flood-level-slider', 'use-3d-toggle', 'lidar-toggle', 'garden-detail-toggle', 'measured-trees-toggle', 'measured-heights-toggle',
    'measured-roofs-toggle', 'facade-mode-group', 'facade-detail-group', 'meld-road-detail-group', 'meld-surface-patches-toggle',
    'meld-buildings-toggle', 'meld-parked-cars-toggle', 'meld-ground-level-input'];
  function values() {
    var page = window.parent.document, out = {};
    UNSEEN.forEach(function (id) {
      var el = page.getElementById(id); if (!el) return;
      var seg = el.querySelector('.segment.active');
      out[id] = el.type === 'checkbox' ? String(el.checked) : seg ? JSON.stringify(seg.dataset) : String(el.value || '');
    });
    return out;
  }
  function unseen(ids) {
    var page = window.parent.document, names = ids.map(function (id) {
      var el = page.getElementById(id), row = el && el.closest('.settings-row'), name = row && row.querySelector('.setting-heading [data-localize], .setting-heading > span');
      return name && name.textContent.trim();
    }).filter(Boolean);
    if (names.length) note('Not shown in the preview: ' + names.join(', '));
  }
  function changed() {
    clearTimeout(timer);
    timer = setTimeout(function () {
      if (!view) return;
      var now = values(), ids = Object.keys(now).filter(function (id) { return others[id] !== undefined && now[id] !== others[id]; });
      others = now;
      if (ids.length) unseen(ids);
      if (settings() !== shown) relay();
    }, 300);
  }
  function relay() {
    var top = layers[layers.length - 1], c = frame.dataset.at.split(',');
    // a build still running is dropped; a sheet with nothing on it yet is taken away
    if (layers.length > 1 && (!top.view || !top.view.arrived().length)) { top.frame.remove(); layers.pop(); top = layers[layers.length - 1]; }
    else if (top.view) top.view.freeze();
    shown = settings();
    var l = { frame: sheet(+c[0], +c[1], true), view: null };
    layers.push(l);
    clearInterval(watching);
    var since = 0, last = 0, still0 = 0;
    watching = setInterval(function () {
      var top = layers[layers.length - 1]; if (!top.view) return;
      var done = top.view.arrived(), set = new Set(done);
      layers.slice(0, -1).forEach(function (l) { if (l.view) l.view.hide(set); });
      // all of its squares are in (or nothing more arrives): it gets the map's tiles and the sheets under it go
      if (done.length !== last) { last = done.length; still0 = performance.now(); }
      var all = done.length && (done.length >= top.view.tiles().length || (top.view.pool.idle && performance.now() - still0 > 4000));
      if (!all) return;
      if (!since) { since = performance.now(); top.view.set(Object.assign(flat ? {} : { ground: ground() }, at())); return; }
      if (!top.view.groundReady && performance.now() - since < 3000) return;
      clearInterval(watching);
      layers.splice(0, layers.length - 1).forEach(function (l) { l.frame.remove(); });
      frame = top.frame; view = top.view; send(true);
    }, 100);
  }
  // the camera: the flat map's own middle and zoom, except while going into the framed view or out of it
  function at() {
    var c = over ? over : map.getCenter();
    return { lat: c.lat, lon: c.lng, zoom: over ? over.zoom : map.getZoom(), shift: shift, yaw: cam.yaw, pitch: cam.pitch, level: layers[0] && layers[0].view ? layers[0].view.level : undefined };
  }

  // ---- framing: the picked area in the middle of the free part of the map, all of it visible ----
  var MARGIN = 0.08, FOV = 30;
  // the part of the map frame nothing stands on: left of it the tools, right the card, above the title, below search or sheet
  function free() {
    var W = map.getContainer().clientWidth, H = map.getContainer().clientHeight, f = { l: 0, t: 0, r: W, b: H }, list = [];
    var add = function (el, dx, dy) { if (!el) return; var r = el.getBoundingClientRect(); if (r.width > 4 && r.height > 4) list.push({ l: r.left - dx, t: r.top - dy, r: r.right - dx, b: r.bottom - dy }); };
    // the tool column only ever takes the left side, however far down it reaches
    document.querySelectorAll('.leaflet-top.leaflet-left .leaflet-bar').forEach(function (el) { var r = el.getBoundingClientRect(); if (r.width > 4) f.l = Math.max(f.l, r.right); });
    add(document.getElementById('search-box'), 0, 0);
    try {
      var o = window.frameElement.getBoundingClientRect(), page = window.parent.document;
      ['.controls-box', '#arnis-logo', '#mini-title'].forEach(function (s) { add(page.querySelector(s), o.left, o.top); });
    } catch (e) { /* the map page on its own */ }
    list.forEach(function (r) {
      if (r.t > H * 0.55) f.b = Math.min(f.b, r.t);
      else if (r.r < W * 0.3) f.l = Math.max(f.l, r.r);
      else if (r.l > W * 0.55) f.r = Math.min(f.r, r.l);
      else if (r.b < H * 0.3) f.t = Math.max(f.t, r.b);
    });
    return f;
  }
  // where the picked area's corners fall on screen (pixels from the window's middle) at a zoom, seen at pitch and yaw
  function box(rings, centre, zoom, pitch, yaw) {
    var H = map.getContainer().clientHeight, F = H / 2 / Math.tan(FOV / 2 * Math.PI / 180), p = pitch * Math.PI / 180, a = yaw * Math.PI / 180;
    var c = map.project(centre, zoom), b = { l: 1e9, t: 1e9, r: -1e9, b: -1e9 };
    var tall = 30 * Math.pow(2, zoom) / (156543 * Math.cos(centre.lat * Math.PI / 180));
    rings.forEach(function (ring) {
      ring.forEach(function (ll) {
        var q = map.project(L.latLng(ll[0], ll[1]), zoom), dx = q.x - c.x, dy = q.y - c.y;
        var x = dx * Math.cos(a) + dy * Math.sin(a), y = -dx * Math.sin(a) + dy * Math.cos(a);
        [0, tall].forEach(function (up) {
          var depth = F - y * Math.cos(p) - up * Math.sin(p), sx = x / depth * F, sy = (y * Math.sin(p) - up * Math.cos(p)) / depth * F;
          b.l = Math.min(b.l, sx); b.r = Math.max(b.r, sx); b.t = Math.min(b.t, sy); b.b = Math.max(b.b, sy);
        });
      });
    });
    return b;
  }
  // {lat, lon, zoom, shift} that frames the picked area at this turn, or null without one
  function framed(yaw, pitch) {
    var rings = picked(); if (!rings.length) return null;
    var all = L.latLngBounds([].concat.apply([], rings)), centre = all.getCenter(), size = map.getSize(), f = free();
    var fw = (f.r - f.l) * (1 - 2 * MARGIN), fh = (f.b - f.t) * (1 - 2 * MARGIN);
    // never so far out that the preview would close itself
    var lowest = Math.log(156543 * Math.cos(centre.lat * Math.PI / 180) * Math.min(size.x, size.y) / (VIEW_METRES * 0.97)) / Math.LN2;
    var lo = Math.max(1, lowest), hi = 19, z, b;
    for (var i = 0; i < 24; i++) {
      z = (lo + hi) / 2; b = box(rings, centre, z, pitch, yaw);
      if (b.r - b.l <= fw && b.b - b.t <= fh) lo = z; else hi = z;
    }
    z = lo; b = box(rings, centre, z, pitch, yaw);
    return { lat: centre.lat, lng: centre.lng, zoom: z, shift: [Math.round((f.l + f.r) / 2 - size.x / 2 - (b.l + b.r) / 2), Math.round((f.t + f.b) / 2 - size.y / 2 - (b.t + b.b) / 2)] };
  }
  // tilt and turn to (pitch, yaw) while the camera goes to `to` {lat, lng, zoom, shift}; the map itself moves there at the end
  function go(pitch, yaw, to, done) {
    if (!to) return tiltTo(pitch, yaw, done);
    var c = map.getCenter(), from = { lat: c.lat, lng: c.lng, zoom: map.getZoom(), shift: shift }, p0 = cam.pitch, y0 = cam.yaw, t0 = performance.now(), ms = still() ? 0 : TILT_MS;
    cancelAnimationFrame(anim); tilting = true;
    (function step(t) {
      var k = ms ? Math.min(1, Math.max(0, (t - t0) / ms)) : 1, e = k * k * (3 - 2 * k), mix = function (a, b) { return a + (b - a) * e; };
      cam.pitch = mix(p0, pitch); cam.yaw = mix(y0, yaw); tilting = k < 1;
      over = { lat: mix(from.lat, to.lat), lng: mix(from.lng, to.lng), zoom: mix(from.zoom, to.zoom) };
      shift = [mix(from.shift[0], to.shift[0]), mix(from.shift[1], to.shift[1])];
      send(false);
      if (k < 1) { anim = requestAnimationFrame(step); return; }
      over = null; map.options.zoomSnap = 0; map.setView([to.lat, to.lng], to.zoom, { animate: false }); send(true);
      if (done) done();
    })(t0);
  }
  function reframe(yaw) { var to = framed(yaw, cam.pitch); go(cam.pitch, yaw, to); }
  // the phone's sheet opens or closes, the window changes: the area back into the middle of what is free now
  var again = 0;
  function freeChanged() { clearTimeout(again); again = setTimeout(function () { if (view && !flat && !tilting) reframe(cam.yaw); }, 400); }
  window.addEventListener('message', function (e) { if (e.data && e.data.type === 'mapInsets') freeChanged(); });
  window.addEventListener('resize', freeChanged);
  // the frames lie in a pane of the map (above its tiles, below selection, handles and points) that stands still on screen
  function fit() {
    var s = map.getSize();
    L.DomUtil.setPosition(pane, map.containerPointToLayerPoint([0, 0]));
    Array.from(pane.children).forEach(function (f) { f.style.width = s.x + 'px'; f.style.height = s.y + 'px'; });
  }
  function sheet(lat, lon, over, warm) {
    var f = document.createElement('iframe');
    f.id = over ? 'preview3d-' + Date.now() : 'preview3d'; f.className = 'preview3d-sheet'; f.title = '3D preview'; f.tabIndex = -1;
    f.dataset.at = lat.toFixed(6) + ',' + lon.toFixed(6);   // the same middle for every sheet, so their squares are the same
    var rings = picked(), box = rings.length && L.latLngBounds([].concat.apply([], rings));
    if (warm) f.className += ' preview3d-warm';
    f.src = 'preview3d/index.html?lat=' + lat.toFixed(6) + '&lon=' + lon.toFixed(6) + shown + (over ? '&over' : '') + '&interior=0&nopass' + '&lw=' + (window.screen.width < 600 ? 2 : Math.max(2, Math.min(6, Math.floor((navigator.hardwareConcurrency || 4) / 2) - 1)));   // workers by cores: every one reads the same squares' inputs, so more than 6 gain little
    if (box) f.src += '&hint=' + [box.getSouth(), box.getWest(), box.getNorth(), box.getEast()].map(function (v) { return v.toFixed(6); }).join(',');
    pane.appendChild(f);
    fit();
    return f;
  }
  // ---- ahead of the button, for those who use 3D (opened in the last week; never on phones): once an area is picked and
  // the page is idle, a hidden frame sets up and builds the four middle squares; freed after two minutes without use ----
  var spare = null, spareTimer = 0, expiry = 0, spent = '', working = false, small = navigator.deviceMemory < 8;
  // under 8 GB there is no hidden frame; the app asks the system (WebKit tells a page nothing), 8 GB machines report a bit less
  var tauri = window.parent.__TAURI__;
  if (tauri && tauri.core) tauri.core.invoke('gui_total_memory_mb').then(function (mb) { if (mb && mb < 7400) small = true; }).catch(function () {});
  function cool() { clearTimeout(expiry); if (spare) spare.frame.remove(); spare = null; }
  function warmUp() {
    clearTimeout(spareTimer);
    spareTimer = setTimeout(function () {
      (window.requestIdleCallback || setTimeout)(function () {
        if (frame || working) return;
        var rings = picked(), phone = Math.min(window.screen.width, window.screen.height) < 600, saving = navigator.connection && navigator.connection.saveData;
        var used = Date.now() - (+localStorage.getItem('preview3d-used') || 0) < 7 * 864e5;
        var mode = window.parent.arnisMode;   // the other worlds have their own map over this one
        if (!used || small || phone || saving || !rings.length || window.arnisMini || (mode && mode.current !== 'real') || !near()) return cool();
        var b = L.latLngBounds([].concat.apply([], rings)), c = b.getCenter();
        var area = map.distance([c.lat, b.getWest()], [c.lat, b.getEast()]) * map.distance([b.getSouth(), c.lng], [b.getNorth(), c.lng]);
        if (area > 1.2e6) return cool();   // more than the preview builds in full
        var key = JSON.stringify(rings) + settings();
        if (key === spent || (spare && spare.key === key)) return;
        cool(); shown = settings();
        spare = { key: key, frame: sheet(c.lat, c.lng, false, true), view: null };
        expiry = setTimeout(function () { spent = key; cool(); }, 120000);
      });
    }, 700);
  }

  // one line in the card when the picked area is larger than what the preview builds
  function limitLine() {
    try {
      var page = window.parent.document, line = page.getElementById('preview3d-limit'), info = page.getElementById('bbox-selection-info');
      if (!view || !view.clipped || !info) { if (line) line.remove(); return; }
      if (!line) { line = page.createElement('div'); line.id = 'preview3d-limit'; line.setAttribute('role', 'status'); info.after(line); }
      line.textContent = 'Preview shows the middle of your area';
    } catch (e) { /* the map page on its own */ }
  }
  function tiltTo(pitch, yaw, done, time) {
    var p0 = cam.pitch, y0 = cam.yaw, t0 = performance.now(), ms = still() ? 0 : time || TILT_MS;
    cancelAnimationFrame(anim); tilting = true;
    (function step(t) {
      var k = ms ? Math.min(1, Math.max(0, (t - t0) / ms)) : 1, e = k * k * (3 - 2 * k);
      cam.pitch = p0 + (pitch - p0) * e; cam.yaw = y0 + (yaw - y0) * e; tilting = k < 1; send(false);
      if (k < 1) anim = requestAnimationFrame(step); else if (done) done();
    })(t0);
  }

  function note(text) {
    var old = bar.parentNode.querySelector('.preview3d-hint'); if (old) old.remove();
    var n = document.createElement('span'); n.className = 'preview3d-hint'; n.setAttribute('role', 'status'); n.textContent = text;
    n.style.top = (btn.offsetTop + 2) + 'px';
    bar.parentNode.appendChild(n); setTimeout(function () { n.remove(); }, 4000);
  }
  var waiting = 0;
  function loading(on) {
    var old = map.getContainer().querySelector('.preview3d-loading'); clearInterval(waiting);
    if (!on) { if (old) old.remove(); return; }
    if (!old) { old = document.createElement('span'); old.className = 'preview3d-turned preview3d-loading'; old.setAttribute('role', 'status'); old.textContent = 'Loading preview'; map.getContainer().appendChild(old); }
    waiting = setInterval(function () {
      var top = layers[layers.length - 1], v = top && top.view; if (!v) return;
      var have = new Set(v.arrived()), core = v.core(), n = core.filter(function (t) { return have.has(t.tx + ',' + t.tz); }).length;
      if (n && (n >= core.length || (v.pool.idle && n >= core.length * 0.9))) loading(false);
    }, 250);
  }
  function pressed(on) {
    btn.setAttribute('aria-pressed', String(on));
    btn.title = on ? 'Flat map' : 'See this area in 3D'; btn.setAttribute('aria-label', btn.title);
    btn.classList.toggle('preview3d-flat', on);
    btn.classList.toggle('leaflet-draw-toolbar-button-enabled', on);
    btn.classList.toggle('preview3d-busy', on && !view);
    try {
      var page = window.parent.document; page.body.classList.toggle('preview3d-on', on);
    } catch (e) { /* the map page on its own */ }
  }
  function open() {
    var c = map.getCenter();
    saved = { lat: c.lat, lng: c.lng, zoom: map.getZoom(), snap: map.options.zoomSnap, shift: [0, 0] };
    shown = settings(); others = values();
    localStorage.setItem('preview3d-used', Date.now()); spent = '';
    document.body.click();   // closes a menu left open over the map
    var ready = spare && spare.key === JSON.stringify(picked()) + shown ? spare : null;
    if (ready) { clearTimeout(expiry); spare = null; frame = ready.frame; frame.classList.remove('preview3d-warm'); } else { cool(); frame = sheet(c.lat, c.lng, false); }
    layers = [{ frame: frame, view: null }];
    shape = JSON.stringify(picked()); watch = setInterval(sync, 400);
    pressed(true);
    loading(true);
    if (ready && ready.view) window.preview3d.ready(ready.view);
  }
  function drop() {
    cancelAnimationFrame(anim); clearInterval(watching); clearInterval(watch); clearTimeout(timer); loading(false);
    if (saved) { var was = saved; saved = null; over = null; shift = [0, 0]; if (frame) { map.options.zoomSnap = 0; map.setView([was.lat, was.lng], was.zoom, { animate: false }); } map.options.zoomSnap = was.snap; }
    layers.forEach(function (l) { l.frame.remove(); }); layers = [];
    frame = view = null; cam.yaw = 0; cam.pitch = 90; pointers.clear(); over = null; shift = [0, 0];
    flat = false; tiles(true); layerButton(); lastYaw = 0;
    map.getContainer().classList.remove('preview3d-on', 'preview3d-kept'); map.dragging.enable();
    pressed(false); marks(); limitLine();
  }
  // back to 2D: only the camera lies flat again. With no picked area there is nothing to keep, and it all goes.
  // `stay`: keep the map's middle and zoom (the user has zoomed out of 3D).
  function close(stay) {
    if (!frame || flat) return;
    var keep = picked().length > 0;
    cam.yaw -= 360 * Math.round(cam.yaw / 360); lastYaw = cam.yaw;
    flat = keep;
    if (!view) return keep ? lay() : drop();
    go(90, 0, stay === true ? null : saved, keep ? lay : drop);
  }
  function lay() {
    if (!flat) return;
    if (saved) { map.options.zoomSnap = saved.snap; saved = null; }
    over = null; shift = [0, 0]; cam.pitch = 90;
    layers.forEach(function (l) { if (l.view) l.view.sheets(false); });
    map.getContainer().classList.remove('preview3d-on'); map.getContainer().classList.add('preview3d-kept'); map.dragging.enable();
    pressed(false); marks(); send(false); layerButton();
  }
  // from 2D into 3D again: the same frame, nothing built twice
  function raise() {
    var c = map.getCenter();
    flat = false; tiles(true); layerButton();
    saved = { lat: c.lat, lng: c.lng, zoom: map.getZoom(), snap: map.options.zoomSnap, shift: [0, 0] };
    map.getContainer().classList.remove('preview3d-kept');
    pressed(true);
    if (view) enter(view);
  }
  function enter(v) {
    layers.forEach(function (l) { if (l.view) l.view.sheets(true); });
    send(true);
    var since = performance.now(), wait = setInterval(function () {
      if (view !== v || flat) return clearInterval(wait);
      if (!v.groundReady && performance.now() - since < 4000) return;
      clearInterval(wait);
      map.getContainer().classList.add('preview3d-on'); map.dragging.disable(); pressed(true);
      if (!v.covered) note('There is no 3D data for this place yet.');
      go(TILTED, lastYaw, framed(lastYaw, TILTED));
    }, 100);
  }
  // the picked area was changed: what still fits stays; deleted or another place, and it all goes
  function sync() {
    if (!frame) return;
    var rings = picked(), now = JSON.stringify(rings);
    if (now === shape) return;
    var had = shape !== '[]'; shape = now;
    if (!rings.length) { if (had) drop(); return; }
    var at = frame.dataset.at.split(',');
    if (map.distance(L.latLngBounds([].concat.apply([], rings)).getCenter(), [+at[0], +at[1]]) > KEEP_METRES) return drop();
    send(true);
  }
  function tiles(on) { hiddenTiles = !on; if (pane) pane.style.visibility = on ? '' : 'hidden'; }
  // In 2D the layer button also shows and hides the kept squares: world preview (on top, when there is one), 3D tiles, plain map.
  var lent = false;
  function layerButton() {
    var b = document.getElementById('world-preview-btn'); if (!b) return;
    if (flat && frame) {
      if (b.classList.contains('disabled')) { lent = true; b.classList.remove('disabled'); }
      if (lent) { b.classList.toggle('active', !hiddenTiles); b.title = hiddenTiles ? 'Show the 3D tiles' : 'Hide the 3D tiles'; }
    } else if (lent) { lent = false; b.classList.add('disabled'); b.classList.remove('active'); b.title = ''; }
  }
  document.addEventListener('click', function (e) {
    var b = e.target.closest && e.target.closest('#world-preview-btn');
    if (!b || !flat || !frame) return;
    var world = !lent && b.classList.contains('active');
    if (!lent && !b.classList.contains('disabled')) {
      if (world) return;                              // the world preview goes away: the 3D tiles under it show
      if (hiddenTiles) { tiles(true); return; }        // and comes back with them
    }
    e.preventDefault(); e.stopPropagation();
    tiles(hiddenTiles); layerButton();
  }, true);
  window.addEventListener('message', function (e) {
    var d = e.data; if (!d || d.type !== 'turnPreview') return;
    turned = d.corners && d.corners.length === 4 ? { corners: d.corners, angle: Number(d.angle) || 0 } : null;
    if (view) send(true);
  });
  window.preview3d = {
    // the frame is up: wait for the map tiles on its ground, then take the flat map's place unnoticed and tilt
    ready: function (v) {
      if (spare && spare.frame.contentWindow && spare.frame.contentWindow.__preview === v) { spare.view = v; v.set(Object.assign({ picked: picked() }, at())); return; }
      if (!frame) return;
      var l = layers.find(function (l) { return l.frame.contentWindow && l.frame.contentWindow.__preview === v; });
      if (!l) return;
      l.view = v;
      if (l !== layers[0]) { v.set(Object.assign({ picked: picked() }, at())); v.sheets(!flat); return; }
      view = v;
      if (flat) { send(true); v.sheets(false); return; }   // 2D was chosen while it was loading
      enter(v);
    },
    off: function () { cool(); drop(); },
    busy: function (on) { working = on; if (on) cool(); },
    failed: function (why) {
      if (window.arnisLog) window.arnisLog('error', '3D could not start: ' + why);   // into the app's log file
      if (!frame) return cool();   // the frame started ahead of the button: the button will try again
      if (layers.length > 1) { clearInterval(watching); layers.pop().frame.remove(); return; }   // the old picture stays
      drop(); note('3D could not start. Check the internet connection.');
    },
  };

  // ---- in 3D the map is moved here: the ground follows the pointer, a right drag or two fingers turn it ----
  function drag() {
    var c = map.getContainer();
    var angle = function () { var p = Array.from(pointers.values()); return Math.atan2(p[1].y - p[0].y, p[1].x - p[0].x) * 180 / Math.PI; };
    c.addEventListener('pointerdown', function (e) {
      if (!view || flat || e.target.closest('.leaflet-control-container, .leaflet-control')) return;
      pointers.set(e.pointerId, { x: e.clientX, y: e.clientY, turn: e.button === 2 || e.ctrlKey });
    }, true);
    window.addEventListener('pointermove', function (e) {
      var p = pointers.get(e.pointerId); if (!p || !view || flat) return;
      var dx = e.clientX - p.x, dy = e.clientY - p.y;
      if (pointers.size === 2) {
        var a = angle(); p.x = e.clientX; p.y = e.clientY; var d = angle() - a; turnTo(cam.yaw - (d - 360 * Math.round(d / 360)));
        // both fingers up or down together: tilt
        var other = Array.from(pointers.values()).find(function (o) { return o !== p; }); p.dy = dy;
        if (Math.abs(dy) > Math.abs(dx) && other.dy * dy > 0) tiltBy(-dy * 0.2);
        send(false); return;
      }
      p.x = e.clientX; p.y = e.clientY;
      if (p.turn) { turnTo(cam.yaw + dx * 0.35); tiltBy(-dy * 0.35); send(false); return; }
      var t = cam.yaw * Math.PI / 180, deep = dy / Math.sin(cam.pitch * Math.PI / 180);
      map.panBy([-dx * Math.cos(t) + deep * Math.sin(t), -dx * Math.sin(t) - deep * Math.cos(t)], { animate: false });
    });
    var up = function (e) { if (pointers.delete(e.pointerId) && view) send(true); };
    window.addEventListener('pointerup', up); window.addEventListener('pointercancel', up);
    // the right button turns the view in 3D, so the map's right-click menu waits for the flat map
    window.addEventListener('contextmenu', function (e) {
      if (!view || flat || /^(INPUT|TEXTAREA)$/.test(e.target.tagName)) return;
      e.preventDefault(); if (c.contains(e.target)) e.stopPropagation();   // the web view's own menu too (Back, Reload)
    }, true);
  }

  // one more button in the tool column, in the toolbar's own style
  function mount(found) {
    bar = found;
    var mini = !!window.arnisMini;   // the preview reads Real Earth packs, not the Mini Earth's picture: greyed there
    pane = map.createPane('preview3d'); pane.style.zIndex = 300;
    map.on('move zoom viewreset resize', fit);
    var press = function () {
      if (frame) return flat ? (near() ? raise() : note('Zoom in to see this area in 3D')) : close();
      if (mini) return note('3D preview for Mini Earth comes later');
      if (!near()) return note('Zoom in to see this area in 3D');
      open();
    };
    if (mini) btn = window.arnisMini.addTool('preview3d', '3D preview', press);
    else {
      btn = document.createElement('a');
      btn.className = 'leaflet-draw-draw-preview3d'; btn.href = '#'; btn.setAttribute('role', 'button');
      L.DomEvent.disableClickPropagation(btn);
      btn.addEventListener('click', function (e) { e.preventDefault(); press(); });
      bar.appendChild(btn);
    }
    btn.setAttribute('aria-pressed', 'false');
    compass = document.createElement('a');
    compass.className = 'leaflet-draw-draw-compass'; compass.href = '#'; compass.setAttribute('role', 'button');
    compass.title = 'Turn back to north'; compass.setAttribute('aria-label', compass.title); compass.style.display = 'none';
    L.DomEvent.disableClickPropagation(compass);
    compass.addEventListener('click', function (e) { e.preventDefault(); north(); });
    compass.addEventListener('keydown', function (e) { if (e.key === ' ') { e.preventDefault(); north(); } });   // Enter clicks a link by itself
    bar.insertBefore(compass, btn.nextSibling);
    var update = function () {
      var on = !mini && near();
      var up = !!frame && !flat;
      btn.classList.toggle('preview3d-flat', up);
      btn.setAttribute('aria-disabled', String(!on && !up));
      btn.title = up ? 'Flat map' : on ? 'See this area in 3D' : mini ? '3D preview for Mini Earth comes later' : 'Zoom in to see this area in 3D';
      btn.setAttribute('aria-label', btn.title);
    };
    map.on('zoomend moveend resize', update); update();
    map.on('move zoom', function () { send(false); });
    map.on('moveend zoomend', function () { if (!frame) return; if (!flat && !near()) return close(true); if (view && !pointers.size) send(true); });
    // another map theme: its pictures on the ground too
    map.on('baselayerchange layeradd', function (e) { if (e.type !== 'layeradd' || e.layer instanceof L.TileLayer || e.layer.getMaplibreMap) setTimeout(function () { send(true); }, 0); });
    map.on('moveend', warmUp);
    if (drawnItems) drawnItems.on('layeradd layerremove', function () { setTimeout(sync, 0); warmUp(); });
    // drawing happens on the flat map
    document.querySelector('.leaflet-draw').addEventListener('click', function (e) {
      var a = e.target.closest('.leaflet-draw-toolbar-top a');
      if (a && a !== btn && a !== compass) close();
    }, true);
    document.addEventListener('keydown', function (e) {
      if (!frame || flat || e.ctrlKey || e.metaKey || e.altKey || /^(INPUT|TEXTAREA|SELECT)$/.test(e.target.tagName)) return;
      if (e.key === 'Escape') close();
      else if (e.key === 'q' || e.key === 'Q') turnBy(-15);
      else if (e.key === 'e' || e.key === 'E') turnBy(15);
      else if ((e.key === 'r' || e.key === 'R') && view) { tiltBy(5); send(true); }
      else if ((e.key === 'f' || e.key === 'F') && view) { tiltBy(-5); send(true); }
    });
    // any setting touched: the picture follows
    try { ['input', 'change', 'click'].forEach(function (type) { window.parent.document.addEventListener(type, changed, true); }); } catch (e) { /* the map page on its own */ }
    drag();
  }
  // the map and the tool column are built by bbox.js once the page is ready
  // a build without the generator files (WASM.md) has no 3D: no button and no hidden frame
  var has = tauri && tauri.core ? tauri.core.invoke('gui_has_preview3d').catch(function () { return false; }) : Promise.resolve(true);
  window.addEventListener('load', function () { has.then(function (yes) {
    if (yes === false) return;
    var tries = 0, t = setInterval(function () {
      var found = document.querySelector('.leaflet-draw-toolbar.leaflet-draw-toolbar-top');
      if (found && window.map && (!window.arnisMini || window.arnisMini.addTool)) { clearInterval(t); mount(found); } else if (++tries > 50) clearInterval(t);
    }, 100);
  }); });
})();
