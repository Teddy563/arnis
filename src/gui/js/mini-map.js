// Mini Earth in the map frame: the same map page and tools, over the Mini Earth's pixel map.
// Active only in the frame the window page marks as the mini one; it reads what it shows from
// window.parent.arnisMini (mini-mode.js).
(function () {
  if (!/[?&]mini=1/.test(location.search)) return;
  const host = window.parent.arnisMini;
  if (!host?.index) return;
  const { index, base } = host;
  /** Metres in a degree: the data sets are laid out round latitude and longitude 0. */
  const METRES = 111319.49;

  // Latitude and longitude as everywhere in the app, laid flat on the world's own pixel grid.
  const crs = L.extend({}, L.CRS.Simple, {
    infinite: false,
    R: 6371000,
    distance: L.CRS.Earth.distance,
    transformation: new L.Transformation(METRES / 1024, index.w / 2 / 1024, -METRES / 1024, index.h / 2 / 1024),
  });
  const corner = (px, py) => L.latLng((index.h / 2 - py) / METRES, (px - index.w / 2) / METRES);
  const bounds = L.latLngBounds(corner(0, index.h), corner(index.w, 0));
  // a block is a metre of the world, as mini_world.rs counts an area
  window.arnisWorldKm2 = (b) => (b.getNorth() - b.getSouth()) * (b.getEast() - b.getWest()) * METRES * METRES / 1e6;

  // Tiles as on the public map: land down to zoom 7, finer ones only where houses stand. Where a
  // fine tile is missing, the piece of the coarser one is enlarged; else it is open sea (the
  // map's own colour).
  const bits = {};
  const has = (z, x, y) => {
    const level = index.z[z];
    if (!level || x < 0 || y < 0 || x >= level[0] || y >= level[1]) return false;
    bits[z] ||= atob(level[2]);
    const i = y * level[0] + x;
    return !!(bits[z].charCodeAt(i >> 3) & (1 << (i & 7)));
  };
  const Tiles = L.GridLayer.extend({
    createTile({ x, y, z }, done) {
      let from = z;
      // Down to whatever there is, open sea included: a flat square would show the tile's corners.
      while (from > 0 && !has(from, x >> (z - from), y >> (z - from))) from--;
      const tile = document.createElement(from === z ? 'img' : 'canvas');
      tile.className = 'mini-tile';
      if (!has(from, x >> (z - from), y >> (z - from))) {
        setTimeout(() => done(null, tile));
        return tile;
      }
      const image = from === z ? tile : new Image();
      tile.dataset.at = `${z}/${x}/${y}/${from}`; // which level drew it
      // An enlarged coarse tile is smoothed: a blur reads as "no detail here", blocks do not.
      if (from !== z) tile.className = 'mini-tile mini-coarse';
      image.onload = () => {
        if (from !== z) {
          const k = 2 ** (z - from);
          const side = image.naturalWidth / k;
          tile.width = tile.height = image.naturalWidth;
          const g = tile.getContext('2d');
          g.imageSmoothingEnabled = true;
          g.drawImage(image, (x % k) * side, (y % k) * side, side, side, 0, 0, tile.width, tile.height);
        }
        done(null, tile);
      };
      image.onerror = () => done(new Error('tile'), tile);
      image.src = `${base}${from}/${x >> (z - from)}/${y >> (z - from)}.webp?v=${index.ver}`;
      return tile;
    },
  });

  window.arnisMini = {
    mapOptions: { crs, maxZoom: 11 },
    bounds,
    /** The map is there: its picture, its view, and the two buttons only the Mini Earth has. */
    start(map) {
      document.documentElement.classList.remove('globe-boot');
      document.body.classList.add('mini');
      new Tiles({ bounds, maxNativeZoom: 9, maxZoom: 11, keepBuffer: 1, attribution: '© <a href="https://www.openstreetmap.org/copyright" target="_blank">OpenStreetMap</a> contributors' }).addTo(map);
      map.fitBounds(bounds);
      map.setMinZoom(map.getZoom() - 1);
      map.setMaxBounds(bounds.pad(0.6));
    },
    /** After the tools are on the map: "Around a place" and "Whole world" in the tool column. */
    tools(map, select) {
      const bar = document.querySelector('.leaflet-draw-toolbar.leaflet-draw-toolbar-top');
      if (!bar) return;
      let arming = false;
      const button = (kind, name, run) => {
        const a = L.DomUtil.create('a', `leaflet-draw-draw-${kind}`);
        a.href = '#';
        a.setAttribute('role', 'button');
        a.dataset.label = name;
        a.setAttribute('aria-label', name);
        L.DomEvent.disableClickPropagation(a);
        L.DomEvent.on(a, 'click', (e) => { L.DomEvent.preventDefault(e); run(a); });
        return a;
      };
      const around = button('around', 'Around a place', (a) => {
        arming = !arming;
        a.classList.toggle('leaflet-draw-toolbar-button-enabled', arming);
        map.getContainer().style.cursor = arming ? 'crosshair' : '';
      });
      map.on('click', (e) => {
        if (!arming) return;
        arming = false;
        around.classList.remove('leaflet-draw-toolbar-button-enabled');
        map.getContainer().style.cursor = '';
        window.arnisMini.around(e.latlng);
      });
      const whole = button('whole', 'Whole world', () => select(bounds));
      const spawn = bar.querySelector('.leaflet-draw-draw-marker');
      bar.insertBefore(around, spawn);
      // What only this mode has comes after the start point, as the 3D button does on Real.
      bar.insertBefore(whole, spawn.nextSibling);
      /** One more tool in the column (the 3D button): an icon comes from a
          `.leaflet-draw-toolbar a.leaflet-draw-draw-<kind>` rule in mini-map.css. */
      window.arnisMini.addTool = (kind, name, run) => bar.appendChild(button(kind, name, run));

      // A short name beside every tool: at once on hover, and until the first area is chosen.
      const names = {
        rectangle: 'Rectangle', polygon: 'Draw freely', polyline: 'Rotate', around: 'Around a place',
        whole: 'Whole world', marker: 'Start point',
      };
      for (const a of document.querySelectorAll('.leaflet-draw-toolbar a')) {
        const kind = [...a.classList].map((c) => c.replace('leaflet-draw-draw-', '')).find((c) => names[c]);
        const name = names[kind] || (a.classList.contains('leaflet-draw-edit-remove') ? 'Delete area'
          : a.classList.contains('leaflet-draw-edit-preview') ? 'World preview' : '');
        if (!name) continue;
        a.dataset.label = name;
        a.removeAttribute('title');
        a.setAttribute('aria-label', kind === 'polyline' ? 'Rotate, off for Mini Earth' : name);
        if (kind) a.classList.add('mini-first');
      }
      let learned = false;
      try { learned = localStorage.getItem('arnis-mini-area-chosen') === '1'; } catch { /* shown again */ }
      if (!learned) document.body.classList.add('mini-labels');
      map.on('draw:created', (e) => {
        if (e.layerType === 'marker') return;
        document.body.classList.remove('mini-labels');
        try { localStorage.setItem('arnis-mini-area-chosen', '1'); } catch { /* shown again */ }
      });
      /** A square round a point, its side in metres. */
      window.arnisMini.around = (at, metres) => {
        const half = (metres || window.parent.arnisMini.side) / 2 / METRES;
        const clamp = (v, lo, hi) => Math.min(Math.max(v, lo), hi);
        select(L.latLngBounds(
          [clamp(at.lat - half, bounds.getSouth(), bounds.getNorth()), clamp(at.lng - half, bounds.getWest(), bounds.getEast())],
          [clamp(at.lat + half, bounds.getSouth(), bounds.getNorth()), clamp(at.lng + half, bounds.getWest(), bounds.getEast())],
        ));
      };
    },
    /** The search field: places of the Mini Earth, by invented and by real name. */
    search(query) {
      return window.parent.arnisMini.places(query).map((p) => {
        const lat = (index.h / 2 - p[5]) / METRES;
        const lon = (p[4] - index.w / 2) / METRES;
        const half = window.parent.arnisMini.side / 2 / METRES;
        const name = p[7] && p[7] !== p[0] ? `${p[7]} (${p[0]})` : p[0];
        return {
          lat: String(lat), lon: String(lon),
          display_name: p[1] ? `${name}, ${p[1]}` : name,
          name, type: p[2], class: 'place',
          boundingbox: [lat - half, lat + half, lon - half, lon + half].map(String),
        };
      });
    },
  };
})();
