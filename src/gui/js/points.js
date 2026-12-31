// The points of the map: a pin for every saved one, a card for the chosen one, the list and its exports
// (classic script after bbox.js; `map` is its global). All block coordinates and heights come from the
// generator's own code (points.rs, `gui_points`); nothing is worked out here.
(function () {
  var host = window.parent;
  var t = function (key, english) { return window.mapText ? window.mapText('points_' + key, english) : english; };
  var phone = window.matchMedia('(max-width: 767px)');

  // ---- what the backend knows --------------------------------------------------------------------
  function invoke(request) {
    if (!host.__TAURI__) return Promise.reject(new Error('no backend'));
    return host.__TAURI__.core.invoke('gui_points', { request: JSON.stringify(request) }).then(JSON.parse);
  }
  function context() {
    var c = host.arnisPointContext ? host.arnisPointContext() : { mini: !!window.arnisMini };
    if (c.mini || c.infinite) return Promise.resolve(c);
    // A world finished in this window stands for its area until another area is chosen.
    return invoke({ op: 'last' }).catch(function () { return null; }).then(function (last) {
      var same = function () {
        var b = c.area.bbox.split(/[\s,]+/).map(Number);
        return b.every(function (v, i) { return Math.abs(v - last.bbox[i]) < 1e-5; });
      };
      c.world = last && last.world && (!c.area || same()) ? last.world : c.extended;
      return c;
    });
  }
  function request(c, more) {
    return Object.assign({ world: c.world || null, area: c.area, mini: !!c.mini, infinite: !!c.infinite, bedrock: !!c.bedrock }, more);
  }
  var known = function (c) { return !!(c.mini || c.infinite || c.world || c.area); };

  // ---- the saved points --------------------------------------------------------------------------
  // The points of each map apart; Infinite's of each seed.
  var key = function () {
    var endless = host.arnisInfinite;
    return 'arnis-points-' + (endless && endless.isOn && endless.isOn() ? 'infinite-' + endless.seed : window.arnisMini ? 'mini' : 'real');
  };
  var newId = function () { return Date.now().toString(36) + Math.random().toString(36).slice(2, 7); };
  function saved() {
    var list;
    try { list = JSON.parse(localStorage.getItem(key())) || []; } catch (e) { list = []; }
    // points saved before they had ids
    if (list.some(function (p) { return !p.id; })) {
      list.forEach(function (p) { p.id = p.id || newId(); });
      localStorage.setItem(key(), JSON.stringify(list));
    }
    return list;
  }
  var byId = function (id) { return saved().filter(function (p) { return p.id === id; })[0]; };
  var plain = function (p) { return { name: p.name, lat: p.lat, lon: p.lon, yaw: p.yaw }; };
  // what the next build writes into its world (the data pack's list)
  function pending(list) { invoke({ op: 'pending', points: list.map(plain) }).catch(function () {}); }
  var syncTimer = 0;
  function keep(list) {
    localStorage.setItem(key(), JSON.stringify(list));
    clearTimeout(syncTimer);
    syncTimer = setTimeout(function () {
      pending(list);
      context().then(function (c) {
        if (!c.world) return;
        invoke(request(c, { op: 'save', points: list })).catch(function () {});
        // A world that has the data pack gets it again, with the points of now.
        if (localStorage.getItem('arnis-points-pack') === c.world) putIntoWorld(c, list).catch(function () {});
      });
    }, 300);
  }
  function change(id, fields) {
    keep(saved().map(function (p) { return p.id === id ? Object.assign(p, fields) : p; }));
  }
  function putIntoWorld(c, points) {
    var more = (c.places || []).slice();
    if (c.searched && c.searched.name) more.push({ name: c.searched.name, lat: c.searched.lat, lon: c.searched.lon });
    var names = points.map(function (p) { return p.name; });
    var all = points.concat(more.filter(function (p) { return names.indexOf(p.name) < 0; }));
    return invoke(request(c, { op: 'pack', points: all })).then(function (r) {
      localStorage.setItem('arnis-points-pack', c.world);
      return r;
    });
  }

  // ---- state -------------------------------------------------------------------------------------
  var panel = null; // 'card' | 'list' | 'gone'
  var chosen = null, adding = false, added = 0, byKey = false, fromList = false, renaming = null, sorted = false;
  var undo = null, spots = {}, ctx = null, failed = false, cheatsTold = false, toolButton = null;
  var box = null, hint = null, menu = null, ghost = null, layer = L.layerGroup(), pins = {}, dragging = null;
  var say;

  // ---- where the points lie in the world -----------------------------------------------------------
  var locating = 0, locateTimer = 0;
  function locate() {
    clearTimeout(locateTimer);
    locateTimer = setTimeout(function () {
      var mine = ++locating, list = saved();
      context().then(function (c) {
        ctx = c;
        if (!list.length || !known(c)) return { points: [] };
        // A world built since the points were saved gets their file, with real heights.
        if (c.world) invoke(request(c, { op: 'save', points: list })).catch(function () {});
        return invoke(request(c, { op: 'locate', points: list }));
      }).then(function (r) {
        if (mine !== locating) return;
        failed = false;
        spots = {};
        list.forEach(function (p, i) { if (r.points[i]) spots[p.id] = r.points[i]; });
        render();
      }).catch(function () {
        if (mine !== locating) return;
        failed = true;
        spots = {};
        render();
      });
    }, 60);
  }
  /** The place at block (x, z): the frame is flat over an area, so three known places give it. */
  function fromBlocks(x, z) {
    return context().then(function (c) {
      if (!known(c)) return null;
      var m = map.getCenter(), d = 0.002;
      var probe = [{ name: 'a', lat: m.lat, lon: m.lng }, { name: 'b', lat: m.lat + d, lon: m.lng }, { name: 'c', lat: m.lat, lon: m.lng + d }];
      return invoke(request(c, { op: 'locate', points: probe })).then(function (r) {
        var a = r.points[0], b = r.points[1], e = r.points[2];
        var bx = b.x - a.x, bz = b.z - a.z, ex = e.x - a.x, ez = e.z - a.z, det = bx * ez - ex * bz;
        if (!det) return null;
        var u = ((x - a.x) * ez - ex * (z - a.z)) / det, v = (bx * (z - a.z) - (x - a.x) * bz) / det;
        return L.latLng(m.lat + u * d, m.lng + v * d);
      });
    }).catch(function () { return null; });
  }

  // ---- words ---------------------------------------------------------------------------------------
  var xyz = function (s) { return 'X ' + s.x + (s.y === null ? '' : '  Y ' + s.y) + '  Z ' + s.z; };
  var command = function (s, bedrock) {
    if (s.y !== null) return '/tp @s ' + s.x + ' ' + s.y + ' ' + s.z;
    return '/spreadplayers ' + s.x + ' ' + s.z + ' 0 1 ' + (bedrock ? '' : 'false ') + '@s';
  };
  var degrees = function (p) { return p.lat.toFixed(6) + ', ' + p.lon.toFixed(6); };
  var ICONS = {
    pin: '<path d="M20 10c0 4.99-5.54 10.19-7.4 11.8a1 1 0 0 1-1.2 0C9.54 20.19 4 14.99 4 10a8 8 0 0 1 16 0"/><circle cx="12" cy="10" r="3"/>',
    add: '<path d="M12 5v14M5 12h14"/>',
    list: '<path d="M4 6h16M4 12h16M4 18h16"/>',
    close: '<path d="m6 6 12 12M18 6 6 18"/>',
    flag: '<path d="M5 21V4h13l-3 4.5 3 4.5H5"/>',
    area: '<path d="M4 8V4h4M16 4h4v4M20 16v4h-4M8 20H4v-4"/><circle cx="12" cy="12" r="1.6" fill="currentColor"/>',
    globe: '<circle cx="12" cy="12" r="9"/><ellipse cx="12" cy="12" rx="3.8" ry="9"/><path d="M3 12h18"/>',
    trash: '<path d="M3 6h18M8 6V4h8v2M6 6l1 14h10l1-14M10 11v5M14 11v5"/>',
    copy: '<rect x="9" y="9" width="12" height="12" rx="2"/><path d="M5 15a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2"/>',
    pencil: '<path d="M4 20h4L19.5 8.5 15.5 4.5 4 16z"/>',
    done: '<path d="M20 6 9 17l-5-5"/>',
    sort: '<path d="M4 7h10M4 12h7M4 17h4M18 6v12M15 15l3 3 3-3"/>',
  };
  var icon = function (name) { return '<svg class="points-i" viewBox="0 0 24 24" aria-hidden="true">' + ICONS[name] + '</svg>'; };
  var esc = function (s) { return String(s).replace(/[&<>"]/g, function (c) { return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]; }); };
  function el(tag, cls, html) {
    var node = document.createElement(tag);
    node.className = cls || '';
    if (html) node.innerHTML = html;
    return node;
  }

  // ---- the pin: a red drop with a light hole, its tip at (14, 34) of 28 x 36 -------------------------
  var DROP = 'M14 34C9 27.5 2 21 2 13a12 12 0 0 1 24 0c0 8-7 14.5-12 21Z';
  function shape(d, fill, stroke, width) {
    return '<path d="' + d + '" fill="' + fill + '" stroke="' + (stroke || 'none') + '" stroke-width="' + (width || 0) + '" stroke-linejoin="round"/>';
  }
  var circle = function (x, y, r, fill, more) { return '<circle cx="' + x + '" cy="' + y + '" r="' + r + '" fill="' + fill + '" ' + (more || 'stroke="none"') + '/>'; };
  /** state: lit (the chosen one: larger, ringed), start (flag in the hole), outside (grey). */
  function pinSvg(state) {
    var c = state && state.outside ? ['#a8a8a8', '#8a8a8a', '#666666'] : ['#ee4046', '#cc2a31', '#99191f'];
    var lit = state && state.lit, start = state && state.start;
    return '<svg class="points-shape' + (lit ? ' is-lit' : '') + '" viewBox="0 0 28 36" aria-hidden="true">'
      + '<ellipse cx="14" cy="34" rx="7.5" ry="2.4" fill="#000" stroke="none" opacity="0.18"/><ellipse cx="14" cy="34" rx="4" ry="1.3" fill="#000" stroke="none" opacity="0.25"/>'
      + (lit ? shape(DROP, 'none', '#1c1c1c', 7) + shape(DROP, 'none', '#fecc44', 5) : '')
      + shape(DROP, c[0]) + shape('M14 1a12 12 0 0 1 12 12c0 8-7 14.5-12 21Z', c[1]) + shape(DROP, 'none', '#1c1c1c', 1.4)
      + (start ? circle(14, 13, 8, '#fff', 'stroke="' + c[2] + '" stroke-width="1.6"')
        + shape('M10.2 7.8h1.8v11h-1.8ZM12 8h7.2l-2 3.1 2 3.1H12Z', '#1c1c1c')
        : circle(14, 13, 6.2, c[2]) + circle(14, 13, 3.9, '#fff'))
      + '</svg>';
  }
  window.arnisPinSvg = pinSvg;
  /** The pin of a saved point as the map draws it, for places outside the map (search rows). */
  window.arnisPinFor = function (id) {
    return pinSvg({ start: startPoint(saved()) === id, outside: spots[id] && !spots[id].inside });
  };
  var badgeSvg = '<svg class="points-shape points-badge" viewBox="0 0 32 32" aria-hidden="true">' + circle(16, 17.2, 14, '#000', 'opacity="0.25" stroke="none"')
    + circle(16, 16, 13.6, '#cc2a31', 'stroke="#1c1c1c" stroke-width="1.4"') + circle(16, 16, 11.8, 'none', 'stroke="#fff" stroke-width="1.6"') + '</svg>';
  var divPin = function (inner) { return L.divIcon({ className: 'points-pin', html: inner, iconSize: [28, 36], iconAnchor: [14, 34] }); };
  var divGroup = function (inner) { return L.divIcon({ className: 'points-pin points-group', html: inner, iconSize: [32, 32], iconAnchor: [16, 16] }); };

  /** The start point's marker (bbox.js) and the saved point that stands there, if one does. */
  function startPoint(list) {
    var m = window.arnisArea && window.arnisArea.start && window.arnisArea.start();
    var at = m && m.getLatLng();
    var p = at && list.filter(function (q) { return Math.abs(q.lat - at.lat) < 1e-7 && Math.abs(q.lon - at.lng) < 1e-7; })[0];
    if (m && m.getElement()) m.getElement().style.display = p ? 'none' : ''; // the pin carries the flag
    return p ? p.id : null;
  }

  var measure = document.createElement('canvas').getContext('2d');
  measure.font = '600 12px "Segoe UI", Roboto, Arial, sans-serif';
  function paintPins() {
    if (dragging || !map || !map.hasLayer(layer)) return; // a resize can come before the map is made
    var list = saved(), start = startPoint(list), near = phone.matches ? 34 : 28;
    var focused = document.activeElement && document.activeElement.dataset ? document.activeElement.dataset.point : null;
    layer.clearLayers();
    pins = {};
    var groups = [];
    list.forEach(function (p) {
      var at = map.latLngToContainerPoint([p.lat, p.lon]), alone = p.id === chosen || p.id === start;
      var g = !alone && groups.filter(function (o) { return !o.alone && o.at.distanceTo(at) < near; })[0];
      if (g) g.all.push(p); else groups.push({ at: at, all: [p], alone: alone });
    });
    // names: the chosen one, the start, then the newest; one that would lie over another is left out.
    // More than 15 pins in view: only the chosen and the start keep theirs.
    var size = map.getSize(), inView = groups.filter(function (g) { return g.at.x > 0 && g.at.x < size.x && g.at.y > 0 && g.at.y < size.y; });
    var taken = groups.map(function (g) { return [g.at.x - 14, g.at.y - 34, g.at.x + 14, g.at.y + 2]; });
    var rank = function (p) { return p.id === chosen ? 0 : p.id === start ? 2 : 3; };
    var names = new Map();
    groups.filter(function (g) { return g.all.length === 1 && (inView.length <= 15 || rank(g.all[0]) < 3); })
      .sort(function (a, b) { return rank(a.all[0]) - rank(b.all[0]) || list.indexOf(b.all[0]) - list.indexOf(a.all[0]); })
      .forEach(function (g) {
        var p = g.all[0], w = Math.min(180, measure.measureText(p.name).width + 14);
        var side = p.id === chosen ? 21 : 16, y = g.at.y - (p.id === chosen ? 37 : 31); // beside the pin's head
        var places = [[g.at.x + side, false], [g.at.x - side - w, true]];
        if (g.at.x + side + w > size.x - 4) places.reverse();
        var clear = places.filter(function (s) {
          return s[0] > 0 && s[0] + w < size.x && !taken.some(function (b) { return s[0] < b[2] + 2 && s[0] + w > b[0] - 2 && y < b[3] && y + 20 > b[1]; });
        })[0] || (rank(p) < 3 ? places[0] : null);
        if (!clear) return;
        taken.push([clear[0], y, clear[0] + w, y + 20]);
        names.set(p.id, clear[1]);
      });
    groups.forEach(function (g) {
      var p = g.all[0], many = g.all.length > 1, s = spots[p.id], lit = !many && p.id === chosen;
      var html = (many ? badgeSvg + '<b>' + g.all.length + '</b>' : pinSvg({ lit: lit, start: p.id === start, outside: s && !s.inside }))
        + (names.has(p.id) ? '<span class="points-tag' + (lit ? ' is-chosen' : '') + (names.get(p.id) ? ' is-left' : '') + '">' + esc(p.name) + '</span>' : '');
      var marker = L.marker([p.lat, p.lon], {
        icon: (many ? divGroup : divPin)(html), keyboard: true, zIndexOffset: lit ? 2000 : p.id === start ? 500 : 0,
        // a finger moves only the chosen point, so dragging the map never moves one by accident
        draggable: !many && (!L.Browser.mobile || lit),
      }).addTo(layer);
      var node = marker.getElement();
      node.dataset.point = p.id;
      node.setAttribute('aria-label', many ? g.all.length + ' ' + t('list_title', 'Points')
        : p.name + (p.id === start ? ', ' + t('lbl_start', 'Start') : '') + (s && !s.inside ? ', ' + t('outside_short', 'outside') : ''));
      marker.on('click', function () {
        if (!many) { fromList = panel === 'list'; return open(p.id); }
        if (map.getZoom() >= map.getMaxZoom()) { panel = 'list'; chosen = p.id; return render(); }
        map.fitBounds(L.latLngBounds(g.all.map(function (q) { return [q.lat, q.lon]; })), { maxZoom: Math.min(map.getMaxZoom(), map.getZoom() + 2), padding: [80, 80] });
      });
      marker.on('keydown', function (e) { pinKey(e.originalEvent, p.id); });
      wireDrag(marker, p.id);
      pins[p.id] = marker;
    });
    if (focused && pins[focused]) pins[focused].getElement().focus({ preventScroll: true });
  }
  function wireDrag(marker, id) {
    var from = null, asking = false;
    marker.on('dragstart', function () {
      var p = byId(id);
      from = { lat: p.lat, lon: p.lon };
      dragging = id;
      if (chosen !== id || panel !== 'card') { chosen = id; panel = 'card'; paintPanel(); }
      marker.getElement().classList.add('is-dragging');
    });
    // X and Z in the card follow
    marker.on('drag', function () {
      var at = marker.getLatLng(), line = box && box.querySelector('.points-xyz');
      if (asking || !line || !ctx || !known(ctx)) return;
      asking = true;
      invoke(request(ctx, { op: 'locate', points: [{ name: 'a', lat: at.lat, lon: at.lng }] }))
        .then(function (r) { line.textContent = xyz(r.points[0]); })
        .catch(function () {})
        .then(function () { asking = false; });
    });
    marker.on('dragend', function () {
      var at = marker.getLatLng();
      dragging = null;
      moveTo(id, at.lat, at.lng, from);
    });
  }
  function moveTo(id, lat, lon, from) {
    var wasStart = startPoint(saved()) === id;
    change(id, { lat: lat, lon: lon });
    if (wasStart) window.arnisArea.setStart(lat, lon);
    if (!undo || undo.kind !== 'move' || undo.id !== id) setUndo({ kind: 'move', id: id, from: from });
    say(t('moved', 'Moved'));
    delete spots[id];
    render();
    locate();
  }
  function pinKey(e, id) {
    var step = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
    if (step) {
      L.DomEvent.stop(e);
      var p = byId(id), n = e.shiftKey ? 10 : 1;
      // one block, or one metre where no world frame is known
      var lat = p.lat - step[1] * n / 111320, lon = p.lon + step[0] * n / (111320 * Math.cos(p.lat * Math.PI / 180));
      chosen = id; panel = 'card';
      moveTo(id, lat, lon, { lat: p.lat, lon: p.lon });
    } else if (e.key === 'Enter' || e.key === ' ') { L.DomEvent.stop(e); open(id, 'name'); }
  }

  // ---- the panel: a card or the list, directly above the search bar --------------------------------
  var bar = function () { return document.getElementById('search-box'); };
  function place() {
    if (!box || box.hidden || !bar()) return;
    var b = bar().getBoundingClientRect(), left = b.left, right = b.right, s = box.style;
    var info = document.querySelector('.leaflet-bottom.leaflet-right .leaflet-control-attribution');
    if (info && phone.matches) {
      var r = info.getBoundingClientRect();
      if (r.bottom > b.top) right = Math.max(right, r.right);
    }
    var tools = { right: 0, bottom: 0 };
    document.querySelectorAll('.leaflet-top.leaflet-left .leaflet-bar').forEach(function (n) {
      var q = n.getBoundingClientRect();
      if (q.width) { tools.right = Math.max(tools.right, q.right); tools.bottom = Math.max(tools.bottom, q.bottom); }
    });
    s.left = left + 'px';
    s.width = (right - left) + 'px';
    s.bottom = (window.innerHeight - b.top + (phone.matches ? 8 : 6)) + 'px';
    s.maxHeight = (phone.matches ? Math.max(254, Math.round((b.top - 56) * 0.55)) : b.top - 90) + 'px';
    // Where it would reach the tool column, it starts beside it and keeps the right edge.
    if (box.getBoundingClientRect().top < tools.bottom + 8) {
      left = tools.right + 8;
      s.left = left + 'px';
      s.width = (right - left) + 'px';
    }
  }
  /** The map moves by just as much as keeps the chosen point clear of the panel. */
  function uncover() {
    var p = chosen && byId(chosen);
    if (!p || !box || box.hidden) return;
    var at = map.latLngToContainerPoint([p.lat, p.lon]), c = box.getBoundingClientRect(), room = 14;
    if (at.x < c.left - room || at.x > c.right + room || at.y < c.top - 6 || at.y - 46 > c.bottom) return;
    if (!phone.matches && c.right + 60 < window.innerWidth) map.panBy([at.x - (c.right + 60), 0]);
    else map.panBy([0, at.y - (c.top - 24)]);
  }

  var act = function (k, name, ic, more) {
    return '<button type="button" data-k="' + k + '" title="' + esc(name) + '" aria-label="' + esc(name) + '" ' + (more || '') + '>' + icon(ic);
  };
  var square = function (k, name, ic) { return act(k, name, ic, 'class="points-sq"') + '</button>'; };
  function cardHtml(p) {
    var c = ctx, s = spots[p.id], flat = c && (c.mini || c.infinite);
    var start = startPoint(saved()) === p.id;
    var cell = function (k, name, word, ic, more) { return act(k, name, ic, more) + '<small aria-hidden="true">' + esc(word) + '</small></button>'; };
    var main = failed ? '<button type="button" class="points-quiet" data-k="retry">' + esc(t('retry', 'Try again')) + '</button>'
      : s ? '<button type="button" class="points-main" data-k="tp" title="' + esc(t('cheats_tip', 'Commands need cheats on')) + '">' + esc(t('copy_tp', 'Copy /tp')) + '</button>'
        : c && !known(c) && window.arnisArea.around ? '<button type="button" class="points-main" data-k="around">' + esc(t('around', 'Area around here')) + '</button>' : '';
    var where = failed ? '<span>' + esc(t('unread', 'The coordinates could not be read.')) + '</span>'
      : !s ? '' : phone.matches ? '<span class="points-xyz">' + xyz(s) + '</span>'
        : '<button type="button" class="points-xyz" data-k="xyz" title="' + esc(t('copy_xyz', 'Copy coordinates')) + '">' + xyz(s) + '</button>';
    var tools = '<div class="points-tools">'
      + (window.arnisArea.setStart ? cell('start', start ? t('not_start', 'Not the start') : t('start', 'Start here'), t('lbl_start', 'Start'), 'flag', 'aria-pressed="' + start + '"') : '')
      + (s && window.arnisArea.around ? cell('around', t('around', 'Area around here'), t('lbl_area', 'Area'), 'area') : '')
      + (flat ? '' : cell('deg', t('copy_deg', 'Copy latitude, longitude') + ': ' + degrees(p), t('lbl_deg', 'Lat, lon'), 'globe'))
      + cell('delete', t('delete', 'Delete'), t('delete', 'Delete'), 'trash') + '</div>';
    var line = undo && undo.kind === 'move' && undo.id === p.id
      ? '<div class="points-undo"><span>' + esc(t('moved', 'Moved')) + '</span><button type="button" data-k="undo">' + esc(t('undo', 'Undo')) + '</button></div>' : '';
    // Mini has no real latitude: the name's tooltip names the real place, where one is near.
    var real = c && c.mini ? placeAt(c, p.lat, p.lon).real : '';
    return '<div class="points-head"><input class="points-name" data-k="name" maxlength="64" autocomplete="off" aria-label="' + esc(t('name', 'Name')) + '" value="' + esc(p.name) + '"'
      + (real ? ' title="' + esc(real) + '"' : '') + '>'
      + square('list', t('all', 'All points') + ' (' + saved().length + ')', 'list') + square('close', t('close', 'Close'), 'close') + '</div>'
      + (phone.matches ? '<div class="points-row"><div class="points-where">' + where + '</div>' + main + '</div>' + tools
        : (where ? '<div class="points-where">' + where + '</div>' : '') + '<div class="points-do">' + main + tools + '</div>') + line;
  }
  function rows() {
    var r = saved();
    return sorted ? r.sort(function (a, b) { return a.name.localeCompare(b.name, undefined, { numeric: true }); }) : r;
  }
  function rowHtml(p, start) {
    var s = spots[p.id], far = s && !s.inside;
    if (renaming === p.id) {
      return '<li class="is-chosen" data-id="' + p.id + '"><input class="points-name" data-k="rename" maxlength="64" autocomplete="off" aria-label="' + esc(t('name', 'Name')) + '" value="' + esc(p.name) + '">'
        + square('renamed', t('done', 'Done'), 'done') + '</li>';
    }
    return '<li data-id="' + p.id + '" class="' + (p.id === chosen ? 'is-chosen' : '') + '"><button type="button" class="points-go' + (far ? ' is-far' : '') + '" data-k="go"'
      + (p.id === chosen ? ' aria-current="true"' : '') + (p.id === start ? ' title="' + esc(t('lbl_start', 'Start')) + '"' : '') + '>'
      + pinSvg({ start: p.id === start, outside: far }) + '<span>' + esc(p.name) + '</span></button>'
      + (far && p.id !== start ? '<span class="points-mark">' + esc(t('outside_short', 'outside')) + '</span>' : '')
      + '<span class="points-acts">' + (s ? act('rowtp', t('copy_tp', 'Copy /tp'), 'copy') + '</button>' : '')
      + act('rowname', t('rename', 'Rename'), 'pencil') + '</button>' + act('delete', t('delete', 'Delete'), 'trash') + '</button></span></li>';
  }
  var deletedLine = function () { return esc(t('deleted', '%s deleted').replace('%s', undo.point.name)); };
  function listHtml() {
    var list = rows(), start = startPoint(list);
    var head = '<div class="points-head"><h2>' + esc(t('list_title', 'Points')) + '</h2>'
      + (list.length > 7 ? square('sort', sorted ? t('order_name', 'Order: by name') : t('order_added', 'Order: as added'), 'sort') : '')
      + (list.length ? square('add', t('add', 'Add a point'), 'add') : '') + square('close', t('close', 'Close'), 'close') + '</div>';
    var items = list.map(function (p) { return rowHtml(p, start); });
    var back = '<button type="button" data-k="undo">' + esc(t('undo', 'Undo')) + '</button>';
    if (undo && undo.kind === 'delete') items.splice(Math.min(undo.row, items.length), 0, '<li class="points-undo"><span>' + deletedLine() + '</span>' + back + '</li>');
    if (!items.length) {
      return head + '<p class="points-empty">' + esc(t('empty', 'No points yet.')) + '</p><div class="points-do"><button type="button" class="points-main" data-k="add">'
        + esc(t('add', 'Add a point')) + '</button></div>';
    }
    return head + '<ul class="points-list">' + items.join('') + '</ul>' + (list.length && ctx && known(ctx)
      ? '<div class="points-do"><button type="button" class="points-quiet" data-k="export" aria-haspopup="menu">' + esc(t('export', 'Export')) + '</button></div>' : '');
  }

  function paintPanel(focus) {
    var held = box && box.contains(document.activeElement) ? document.activeElement : null;
    var heldKey = held && held.dataset.k, caret = held && held.tagName === 'INPUT' ? [held.selectionStart, held.selectionEnd] : null;
    var list = box && box.querySelector('.points-list'), top = list ? list.scrollTop : 0;
    if (panel === 'gone' && !undo) panel = null;
    if (panel === 'card' && !byId(chosen)) panel = null;
    closeMenu();
    if (!panel) { if (box) { box.remove(); box = null; } return; }
    if (!box) makeBox();
    box.innerHTML = panel === 'card' ? cardHtml(byId(chosen)) : panel === 'list' ? listHtml()
      : '<div class="points-undo"><span>' + deletedLine() + '</span><button type="button" data-k="undo">' + esc(t('undo', 'Undo')) + '</button></div>';
    box.setAttribute('aria-label', panel === 'card' ? t('card', 'Point') : t('list_title', 'Points'));
    place();
    list = box.querySelector('.points-list');
    if (list) {
      list.scrollTop = top;
      var row = list.querySelector('.is-chosen');
      if (row && focus !== 'stay') row.scrollIntoView({ block: 'nearest' });
    }
    var want = focus && focus !== 'stay' ? focus : heldKey;
    var node = want && (box.querySelector('.is-chosen [data-k="' + want + '"]') || box.querySelector('[data-k="' + want + '"]'));
    if (node) {
      node.focus({ preventScroll: true });
      if (node.select && focus) node.select(); else if (caret && node.setSelectionRange) node.setSelectionRange(caret[0], caret[1]);
    } else if (held) (box.querySelector('[data-k="close"]') || box.querySelector('button')).focus();
  }
  function render(focus) {
    paintPanel(focus);
    paintPins();
    paintHint();
  }
  function makeBox() {
    box = el('div', 'points-card');
    box.setAttribute('role', 'dialog');
    ['click', 'mousedown', 'dblclick', 'wheel', 'touchstart', 'pointerdown', 'contextmenu'].forEach(function (type) {
      box.addEventListener(type, function (e) { e.stopPropagation(); });
    });
    box.addEventListener('click', panelClick);
    box.addEventListener('dblclick', function (e) {
      var li = e.target.closest('li[data-id]');
      if (li && e.target.closest('.points-go') && !phone.matches) { renaming = li.dataset.id; panel = 'list'; render('rename'); }
    });
    box.addEventListener('keydown', panelKey);
    box.addEventListener('input', function (e) {
      if (e.target.dataset.k !== 'name' || !e.target.value.trim()) return;
      change(chosen, { name: e.target.value.trim() });
      paintPins();
    });
    box.addEventListener('focusout', function (e) {
      if (!box || !e.target.isConnected) return;
      var p = byId(chosen);
      if (e.target.dataset.k === 'name' && !e.target.value.trim() && p) e.target.value = p.name;
      if (e.target.dataset.k === 'rename' && renaming && !(e.relatedTarget && e.relatedTarget.dataset.k === 'renamed')) {
        var id = renaming, value = e.target.value.trim();
        renaming = null;
        if (value) change(id, { name: value });
        setTimeout(function () { render('stay'); });
      }
    });
    document.body.append(box);
  }

  // ---- what can be done ----------------------------------------------------------------------------
  var live = el('div', 'points-sr');
  live.setAttribute('role', 'status');
  say = function (text) { live.textContent = ''; requestAnimationFrame(function () { live.textContent = text; }); };

  function setUndo(u) {
    if (undo) clearTimeout(undo.timer);
    undo = u;
    if (!u) return;
    (function wait() {
      u.timer = setTimeout(function () {
        if (undo !== u) return;
        var line = document.querySelector('.points-card [data-k="undo"]');
        if (line && line.matches(':hover, :focus-visible')) return wait();
        undo = null;
        render('stay');
      }, 8000);
    })();
  }
  function takeBack() {
    var u = undo;
    if (!u) return;
    setUndo(null);
    if (u.kind === 'move') {
      var wasStart = startPoint(saved()) === u.id;
      change(u.id, u.from);
      if (wasStart) window.arnisArea.setStart(u.from.lat, u.from.lon);
    } else {
      var list = saved();
      list.splice(u.index, 0, u.point);
      keep(list);
      if (u.start) window.arnisArea.setStart(u.point.lat, u.point.lon);
      chosen = u.point.id;
      if (panel === 'gone') panel = 'card';
    }
    say(t('undone', 'Undone'));
    render(panel === 'list' ? 'go' : 'name');
    locate();
  }
  function open(id, focus) {
    chosen = id;
    panel = 'card';
    renaming = null;
    if (undo && undo.id !== id) setUndo(null);
    render(focus);
    uncover();
    locate();
  }
  /** The place within 300 blocks, the nearest; {} where there is none. */
  function placeAt(c, lat, lon) {
    var best = {}, near = 300 / 111319.49;
    ((c && c.places) || []).forEach(function (p) {
      var d = Math.hypot(p.lat - lat, p.lon - lon);
      if (d < near) { near = d; best = p; }
    });
    return best;
  }
  function freeName(list, name) {
    var used = function (n) { return list.some(function (p) { return p.name === n; }); };
    if (name && !used(name)) return name;
    for (var n = list.length + 1; used(t('point', 'Point') + ' ' + n); n++);
    return t('point', 'Point') + ' ' + n;
  }
  /** A click saves at once; Undo covers mistakes. */
  function addAt(lat, lon, name, naming) {
    lon = ((lon + 180) % 360 + 360) % 360 - 180;
    var c = host.arnisPointContext ? host.arnisPointContext() : null;
    var list = saved(), p = { id: newId(), name: freeName(list, name || placeAt(c, lat, lon).name), lat: lat, lon: lon };
    list.push(p);
    keep(list);
    added++;
    setUndo(null);
    fromList = false;
    ctx = ctx || c;
    open(p.id, !phone.matches && naming !== false ? 'name' : null);
    if (pins[p.id]) pins[p.id].getElement().classList.add('is-new');
    say(p.name + ' ' + t('count_added', 'added'));
  }
  function remove(id) {
    var list = saved(), p = byId(id), row = rows().map(function (q) { return q.id; }).indexOf(id);
    var index = list.map(function (q) { return q.id; }).indexOf(id), was = startPoint(list) === id;
    if (was) window.arnisArea.clearStart();
    list.splice(index, 1);
    keep(list);
    if (chosen === id) chosen = null;
    setUndo({ kind: 'delete', point: p, index: index, row: row, start: was });
    panel = panel === 'list' || fromList ? 'list' : 'gone';
    say(t('deleted', '%s deleted').replace('%s', p.name));
    render('undo');
  }

  function copy(text, node) {
    var done = function () {
      say(t('copied', 'Copied'));
      if (!node || !node.isConnected) return;
      var old = node.innerHTML;
      if (node.classList.contains('points-main')) {
        node.style.minWidth = node.offsetWidth + 'px';
        node.textContent = t('copied', 'Copied');
        // a phone has no tooltip: said once, after the first copy
        if (phone.matches && !cheatsTold) { cheatsTold = true; note(t('cheats_tip', 'Commands need cheats on'), 3000); }
      } else if (node.querySelector('svg')) node.querySelector('svg').outerHTML = icon('done');
      else node.textContent = t('copied', 'Copied');
      setTimeout(function () { if (node.isConnected) node.innerHTML = old; }, 1600);
    };
    var old = function () {
      var area = el('textarea');
      area.value = text;
      document.body.append(area);
      area.select();
      var ok = document.execCommand('copy');
      area.remove();
      if (ok) done(); else note(text, 6000);
    };
    if (navigator.clipboard && window.isSecureContext) navigator.clipboard.writeText(text).then(done, old); else old();
  }
  function note(text, ms) {
    var n = el('div', 'points-note');
    n.textContent = text;
    if (box) box.append(n);
    setTimeout(function () { n.remove(); }, ms);
  }

  function panelClick(e) {
    var n = e.target.closest('[data-k]');
    if (!n || n.tagName === 'INPUT') return;
    var k = n.dataset.k, li = n.closest('li[data-id]'), id = li ? li.dataset.id : chosen, p = byId(id);
    var s = spots[id];
    if (k === 'close') { setUndo(null); panel = null; chosen = null; render(); }
    if (k === 'list') { panel = 'list'; fromList = false; setUndo(null); render('go'); locate(); }
    if (k === 'add') setAdding(true, e.detail === 0);
    if (k === 'sort') { sorted = !sorted; render('sort'); say(sorted ? t('order_name', 'Order: by name') : t('order_added', 'Order: as added')); }
    if (k === 'retry') { failed = false; render(); locate(); }
    if (k === 'tp' || k === 'rowtp') copy(command(s, ctx.bedrock), n);
    if (k === 'xyz') copy(s.x + ' ' + (s.y === null ? '~' : s.y) + ' ' + s.z, n);
    if (k === 'deg') copy(degrees(p), n);
    if (k === 'start') {
      if (startPoint(saved()) === id) { window.arnisArea.clearStart(); say(t('start_off', 'Start removed')); }
      else { window.arnisArea.setStart(p.lat, p.lon); say(t('start_on', 'Start set')); }
      render('start');
    }
    if (k === 'around') { window.arnisArea.around(p.lat, p.lon); render('stay'); locate(); }
    if (k === 'delete') remove(id);
    if (k === 'undo') takeBack();
    if (k === 'go') {
      // the first press goes there, the second opens the point
      if (chosen === id) { fromList = true; return open(id, e.detail === 0 ? 'name' : null); }
      chosen = id;
      map.flyTo([p.lat, p.lon], window.arnisMini ? map.getZoom() : Math.max(map.getZoom(), 16), { animate: !window.matchMedia('(prefers-reduced-motion: reduce)').matches });
      render('go');
    }
    if (k === 'rowname') { renaming = id; chosen = id; render('rename'); }
    if (k === 'renamed') { var v = box.querySelector('[data-k="rename"]').value.trim(); renaming = null; if (v) change(id, { name: v }); render('go'); }
    if (k === 'export') exportMenu(n);
  }
  function panelKey(e) {
    e.stopPropagation();
    var k = e.target.dataset.k, li = e.target.closest('li[data-id]');
    if (e.key === 'Enter' && e.target.tagName === 'INPUT') {
      e.preventDefault(); // else the same key also presses the button that gets the focus
      if (k === 'rename') { var v = e.target.value.trim(), id = renaming; renaming = null; if (v) change(id, { name: v }); return render('go'); }
      render();
      if (adding) map.getContainer().focus(); else (box.querySelector('.points-main') || box.querySelector('[data-k="close"]')).focus();
      return;
    }
    if (li && e.target.tagName !== 'INPUT') {
      if (e.key === 'Delete') return remove(li.dataset.id);
      if (e.key === 'F2') { renaming = chosen = li.dataset.id; return render('rename'); }
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        e.preventDefault();
        var all = Array.from(box.querySelectorAll('.points-go')), i = all.indexOf(li.querySelector('.points-go')) + (e.key === 'ArrowDown' ? 1 : -1);
        if (all[i]) all[i].focus();
        return;
      }
    }
    if (e.key === 'Escape') escape();
  }
  function escape() {
    if (menu) return closeMenu(true);
    if (renaming) { renaming = null; return render('go'); }
    if (adding) { setAdding(false); return toolButton && toolButton.focus(); }
    if (panel) { panel = null; chosen = null; render(); if (toolButton) toolButton.focus(); }
  }

  // ---- menus: the tool's bubble and the export ------------------------------------------------------
  var menuFrom = null;
  function openMenu(from, items, style) {
    closeMenu();
    menu = el('div', 'points-menu');
    menu.setAttribute('role', 'menu');
    ['click', 'mousedown', 'dblclick', 'wheel', 'touchstart', 'pointerdown'].forEach(function (type) { menu.addEventListener(type, function (e) { e.stopPropagation(); }); });
    items.forEach(function (item) {
      var b = el('button', '', (item[2] ? icon(item[2]) : '') + esc(item[0]));
      b.type = 'button';
      b.setAttribute('role', 'menuitem');
      b.addEventListener('click', function (e) { closeMenu(); item[1](e); });
      menu.append(b);
    });
    menu.addEventListener('keydown', function (e) {
      e.stopPropagation();
      if (e.key === 'Escape') return closeMenu(true);
      if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
      e.preventDefault();
      var all = Array.from(menu.children), i = all.indexOf(document.activeElement);
      all[(i + (e.key === 'ArrowDown' ? 1 : all.length - 1)) % all.length].focus();
    });
    menuFrom = from;
    from.setAttribute('aria-expanded', 'true');
    // without a place of its own the menu is a row inside the panel, so it lies over nothing
    if (!style) {
      menu.classList.add('is-inline');
      box.append(menu);
      return place();
    }
    document.body.append(menu);
    Object.assign(menu.style, style(from.getBoundingClientRect()));
    document.documentElement.classList.add('bubble-open'); // no tooltip over the menu
  }
  function closeMenu(back) {
    if (!menu) return;
    var floating = !menu.classList.contains('is-inline');
    menu.remove();
    menu = null;
    if (floating) document.documentElement.classList.remove('bubble-open'); else place();
    if (menuFrom && menuFrom.isConnected) { menuFrom.setAttribute('aria-expanded', 'false'); if (back) menuFrom.focus(); }
  }
  document.addEventListener('click', function (e) { if (menu && !menu.contains(e.target) && !(menuFrom && menuFrom.contains(e.target))) closeMenu(); }, true);

  function exportMenu(from) {
    if (menu) return closeMenu();
    var c = ctx, points = saved();
    var tell = function (text) {
      say(text);
      var b = box && box.querySelector('[data-k="export"]');
      if (!b) return;
      b.textContent = text;
      b.title = text;
      b.focus();
      setTimeout(function () { if (b.isConnected) b.textContent = t('export', 'Export'); }, 6000);
    };
    var out = function (format) {
      return function () {
        var folder = c.world ? null : localStorage.getItem('arnis-save-path');
        invoke(request(c, { op: 'export', format: format, folder: folder, points: points })).then(function (r) {
          tell((r.intoMod ? t('added', 'Added to') : t('file', 'Saved to')) + ' ' + r.path + (format === 'xaero' ? ' (' + t('untested', 'not tested in the mod') + ')' : ''));
        }).catch(function (e) { tell(String(e.message || e)); });
      };
    };
    var items = [];
    // the data pack first, and only once a Java world stands
    if (c.world && !c.bedrock) items.push([t('into_world', 'Put into the world'), function () {
      putIntoWorld(c, points).then(function (r) { tell(t('in_world', 'In the world: /function arnis:go') + ' (' + r.names.length + ')'); })
        .catch(function (e) { tell(String(e.message || e)); });
    }]);
    items.push([t('commands', 'Commands'), out('commands')], ['Xaero\'s Minimap', out('xaero')], [t('journeymap', 'JourneyMap'), out('journeymap')]);
    openMenu(from, items);
    menu.firstChild.focus();
  }

  // ---- add mode --------------------------------------------------------------------------------------
  function arm(on) { if (window.arnisArea && window.arnisArea.armed) window.arnisArea.armed(on); }
  function setAdding(on, key) {
    adding = on;
    added = 0;
    byKey = !!key;
    arm(on);
    if (ghost) { map.removeLayer(ghost); ghost = null; }
    if (on) {
      chosen = null;
      panel = null;
      render();
      if (byKey) { map.getContainer().focus(); showGhost(map.getCenter()); }
    } else paintHint();
  }
  function paintHint() {
    host.document.body.classList.toggle('points-open', !!panel || adding); // the phone's pop-ups wait
    if (!adding) { if (hint) { hint.remove(); hint = null; } return; }
    if (!hint) {
      hint = el('div', 'points-hint');
      ['click', 'mousedown', 'dblclick', 'touchstart', 'pointerdown'].forEach(function (type) { hint.addEventListener(type, function (e) { e.stopPropagation(); }); });
      hint.addEventListener('click', function (e) { if (e.target.closest('button')) setAdding(false); });
      document.body.append(hint);
    }
    var words = byKey ? t('keys_add', 'Arrow keys, then Enter') : phone.matches ? t('tap_add', 'Tap the map to add a point') : t('click_add', 'Click the map to add a point');
    hint.innerHTML = '<span>' + esc(added ? added + ' ' + t('count_added', 'added') : words) + '</span><button type="button" class="points-quiet">' + esc(t('done', 'Done')) + '</button>';
  }
  function showGhost(at) {
    if (!ghost) ghost = L.marker(at, { icon: divPin(pinSvg()), interactive: false, keyboard: false, opacity: 0.65 }).addTo(map);
    else ghost.setLatLng(at);
  }
  var previewing = function () { return !!map.getContainer().querySelector('.preview3d-sheet'); };
  // the map is bbox.js's, made when the page is ready
  function wire() {
    layer.addTo(map);
    document.body.append(live);
    if (window.ResizeObserver && bar()) new ResizeObserver(place).observe(bar());
    map.on('mousemove', function (e) { if (adding && !L.Browser.mobile) { byKey = false; showGhost(e.latlng); } });
    map.on('click', function (e) {
      if (previewing()) return;
      if (adding) return addAt(e.latlng.lat, e.latlng.lng);
      if (panel === 'card') { panel = null; chosen = null; render(); }
    });
    map.on('zoomend moveend', function () { paintPins(); });
    // the area or the start point changed: other coordinates
    map.on('draw:created draw:deleted draw:edited', function () { setTimeout(function () { locate(); }, 100); });
  }

  document.addEventListener('keydown', function (e) {
    var typing = e.target.matches && e.target.matches('input, textarea, select');
    if (adding && byKey && ghost && e.target === map.getContainer()) {
      var step = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
      if (step) {
        e.preventDefault();
        e.stopImmediatePropagation();
        var n = e.shiftKey ? 50 : 10;
        return showGhost(map.containerPointToLatLng(map.latLngToContainerPoint(ghost.getLatLng()).add([step[0] * n, step[1] * n])));
      }
      if (e.key === 'Enter') { e.preventDefault(); return addAt(ghost.getLatLng().lat, ghost.getLatLng().lng); }
    }
    if (typing) return;
    if (e.key === 'Escape' && (adding || panel || menu)) return escape();
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z' && undo) { e.preventDefault(); return takeBack(); }
    if (e.key.toLowerCase() === 'p' && !e.ctrlKey && !e.metaKey && !e.altKey && toolButton) { e.preventDefault(); setAdding(!adding, true); }
  }, true);

  window.addEventListener('resize', function () { place(); paintPins(); });
  // The app's lower sheet on a phone moves the search bar, and the panel with it.
  window.addEventListener('message', function (e) {
    if (e.data && e.data.type === 'mapInsets') setTimeout(place, 350);
  });

  window.arnisPoints = {
    /** The tool button was pressed: the bubble, or add mode off. */
    tool: function (button, byKeyboard) {
      toolButton = button;
      if (adding) return setAdding(false);
      if (menu) return closeMenu();
      openMenu(button, [
        [t('add', 'Add a point'), function (e) { setAdding(true, e.detail === 0); }, 'add'],
        [t('all', 'All points'), function (e) { panel = 'list'; chosen = null; render(e.detail === 0 ? 'go' : null); locate(); }, 'list'],
      ], function (r) { return { left: (r.right + 9) + 'px', top: (r.top - 4) + 'px' }; });
      if (byKeyboard) menu.firstChild.focus();
    },
    bind: function (button) { toolButton = button; },
    /** Another tool was chosen. */
    deactivate: function () {
      if (adding) setAdding(false);
      closeMenu();
      if (panel) { panel = null; chosen = null; render(); }
    },
    addAt: addAt,
    fromBlocks: fromBlocks,
    open: open,
    /** The saved points whose name has `text` in it. */
    find: function (text) {
      var bare = function (s) { return s.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, ''); };
      return saved().filter(function (p) { return bare(p.name).indexOf(bare(text)) >= 0; }).slice(0, 4);
    },
  };

  // once at start: what the next world gets, and the pins of the saved points
  window.addEventListener('load', function () { setTimeout(function () { wire(); pending(saved()); paintPins(); locate(); }, 0); });
})();
