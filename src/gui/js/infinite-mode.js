// Arnis Infinite: an endless made-up world from a seed. The mode toggle calls
// window.arnisInfinite.enter() and .leave(); while on, the window shows its own map
// (maps.html?infinite=1, infinite-map.js), card and settings, and the run is the generator's
// --infinite-city (gui_infinite.rs). leave() puts the window back as it was.
(function () {
  'use strict';

  const TITLE_PICTURE = 'images/title-infinite.png';
  const invoke = (cmd, args) => window.__TAURI__.core.invoke(cmd, args);
  /** A region, 512 x 512 blocks, is the smallest piece the generator builds. */
  const REGION = 512;
  /** The sides of the square that is built, in blocks. */
  const SIZES = [[512, 'Small'], [1024, 'Medium'], [2048, 'Large'], [4096, 'Huge'], [8192, 'Giant']];
  /** Measured on this mode: bytes and seconds a region takes. */
  const PER_REGION = { java: { bytes: 6e6, seconds: 4 }, bedrock: null };

  const el = (tag, attributes = {}, ...children) => {
    const node = document.createElement(tag);
    for (const [name, value] of Object.entries(attributes)) {
      if (name.startsWith('on')) node.addEventListener(name.slice(2), value);
      else if (name in node && name !== 'list') node[name] = value;
      else node.setAttribute(name, value);
    }
    node.append(...children);
    return node;
  };
  const icon = (id) => {
    const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    svg.setAttribute('class', 'icon setting-icon');
    svg.setAttribute('aria-hidden', 'true');
    const use = document.createElementNS('http://www.w3.org/2000/svg', 'use');
    use.setAttribute('href', `#i-${id}`);
    svg.append(use);
    return svg;
  };

  /** A number is the seed itself; other text counts as Java counts a string's hash, made positive. */
  function seedOf(text) {
    if (/^\d{1,19}$/.test(text) && BigInt(text) < 2n ** 63n) return String(BigInt(text));
    let h = 0;
    for (let i = 0; i < text.length; i++) h = (Math.imul(h, 31) + text.charCodeAt(i)) | 0;
    return String(h >>> 0);
  }

  const state = { on: false, box: null, live: null, side: 1024, typed: '', seed: '0', bedrock: false, name: '' };
  let frame = null;

  // ---- what the map frame reads (infinite-map.js) -------------------------------------------
  window.arnisInfinite = {
    /** Called from the Real Earth state (the toggle leaves Mini first). */
    enter() { show(true); },
    drawn: () => drawn(),
    /** False while a world is being built: the mode stays. */
    leave() { if (building) return false; show(false); return true; },
    isOn: () => state.on,
    get typed() { return state.typed; },
    get seed() { return state.seed; },
    /** For the Point card: the map's blocks are the world's, built or not. */
    pointContext: () => ({
      infinite: true,
      bedrock: state.bedrock,
      world: exists && !state.bedrock && state.name ? `${savePath()}/${state.name}` : null,
      area: null,
      places: [],
    }),
    get side() { return state.side; },
    get building() { return building; },
    /** A live server: { ready: [[rx, rz], ...], building?: the same, players: [{ name, x, z, head }], seed? }, or null
        when there is no session. Regions are 512 x 512 blocks, x and z in blocks, head a PNG
        data URL or null. */
    live(data) {
      state.live = data;
      if (data?.seed != null && String(data.seed) !== state.seed) {
        this.setSeed(String(data.seed));
        frame?.contentWindow?.arnisInfiniteRedraw?.();
      }
      frame?.contentWindow?.arnisInfiniteLive?.show(data);
      liveCard();
    },
    get liveData() { return state.live; },
    /** The square's north west corner, told by the map page. */
    place([x0, z0]) {
      state.box = [x0, z0, x0 + state.side - 1, z0 + state.side - 1];
      refresh();
    },
    get level() { return { off: 0, low: 1, normal: 2 }[glitch.value]; },
    setSeed(text) {
      state.typed = text.trim().slice(0, 40) || String(Math.floor(Math.random() * 1e9));
      state.seed = seedOf(state.typed);
      state.name = '';
      exists = false;
      refresh();
    },
  };

  const realFrame = document.querySelector('.map-container');
  const controls = document.querySelector('.controls-box');
  const top = controls.querySelector('.controls-top');
  const logo = document.getElementById('arnis-logo');
  // in the logo's place, as large as the Mini Earth's title
  const title = el('img', { id: 'infinite-title', src: TITLE_PICTURE, alt: 'Arnis Infinite', hidden: true });
  logo.after(title);

  // ---- the card -----------------------------------------------------------------------------
  const nameLabel = el('span', { className: 'world-name-label' });
  const startButton = el('button', { type: 'button', className: 'start-button', textContent: 'Start Generation', onclick: () => start() });
  const gear = document.querySelector('.settings-button').cloneNode(true);
  const javaButton = el('button', { type: 'button', className: 'format-toggle-btn', textContent: 'Java', onclick: () => setBedrock(false) });
  const bedrockButton = el('button', { type: 'button', className: 'format-toggle-btn', textContent: 'Bedrock', onclick: () => setBedrock(true) });
  const editions = el('div', { className: 'button-block-row infinite-editions', role: 'group', 'aria-label': 'Edition' }, javaButton, bedrockButton);
  editions.hidden = !PER_REGION.bedrock;
  // with the Live switch on, the button starts a Live world and the line names the server
  const liveServer = el('p', { className: 'infinite-live-server', hidden: true });
  document.addEventListener('arnis-live-mode', () => {
    const live = !!window.arnisLive?.wanted() && !document.documentElement.classList.contains('phone');
    startButton.textContent = live ? 'Start Live World' : 'Start Generation';
    liveServer.hidden = !live;
    liveServer.textContent = live ? window.arnisLive.note() : '';
  });
  // what a live server says (window.arnisInfinite.live), in a line
  const liveNote = el('span', { className: 'infinite-live-note', role: 'status' });
  function liveCard() {
    liveNote.textContent = [state.live?.message, state.live?.address].filter(Boolean).join(' · ');
    liveNote.hidden = !liveNote.textContent;
  }
  const sizeName = el('span', { textContent: 'Medium' });
  const sizeBlocks = el('small', { textContent: '1024 x 1024' });
  const sizeOut = el('output', {}, sizeName, sizeBlocks);
  const slider = el('input', { type: 'range', min: '0', max: String(SIZES.length - 1), step: '1', value: '1', 'aria-label': 'Size',
    oninput: () => {
      const [side, name] = SIZES[slider.value];
      sizeName.textContent = name;
      sizeBlocks.textContent = `${side} x ${side}`;
      slider.setAttribute('aria-valuetext', `${name}, ${side} blocks square`);
      state.side = side;
      frame?.contentWindow?.arnisInfiniteSide?.(side);
    } });
  const sizeRow = el('label', { className: 'infinite-size' }, el('span', { textContent: 'Size' }), slider, sizeOut);
  const info = el('span', { className: 'bbox-selection-text', role: 'status' });
  const bar = el('div', { className: 'progress-bar' });
  const percent = el('span', { className: 'mini-percent', textContent: '0%' });
  const stop = el('button', { type: 'button', className: 'run-button infinite-stop', textContent: 'Stop', hidden: true, onclick: () => halt() });
  const card = el('div', { id: 'infinite-card' },
    el('div', { className: 'button-block' },
      el('div', { className: 'button-block-row' },
        el('div', { className: 'start-button-wrap' }, startButton, el('div', { className: 'world-name-row' }, nameLabel)),
        el('div', { className: 'card-side' }, gear)),
      editions),
    sizeRow,
    info,
    liveNote, liveServer,
    el('div', { className: 'progress-row' }, el('div', { className: 'progress-bar-container' }, bar), percent),
    stop);
  top.append(card);

  // ---- the settings that belong to the mode --------------------------------------------------
  const tile = (name, description, iconId, control) => el('div', { className: 'settings-row setting-tile is-wide' },
    el('label', { className: 'setting-label', htmlFor: control.id }, icon(iconId),
      el('span', { className: 'setting-text' },
        el('span', { className: 'setting-heading' }, el('span', { textContent: name })),
        el('span', { className: 'setting-desc', textContent: description }))),
    el('div', { className: 'settings-control' }, control));
  const select = (id, options, chosen) => {
    const node = el('select', { id, className: 'settings-select', onchange: () => { frame?.contentWindow?.arnisInfiniteRedraw?.(); refresh(); } },
      ...options.map(([value, label]) => el('option', { value, textContent: label })));
    node.value = chosen;
    return node;
  };
  const glitch = select('infinite-glitch', [['off', 'Off'], ['low', 'Low'], ['normal', 'Normal']], 'normal');
  const sky = select('infinite-sky', [['haze', 'Hazy day'], ['fog', 'Fog']], 'haze');
  const section = el('section', { className: 'settings-section', id: 'settings-section-infinite' },
    el('div', { className: 'setting-grid' },
      tile('Glitch areas', 'Places where the city is built wrong.', 'sparkles', glitch),
      tile('Sky', 'The weather of a new world.', 'sun', sky)));
  document.querySelector('#settings-section-application').before(section);
  const nav = document.querySelector('.settings-nav-item[data-target="settings-section-application"]').cloneNode(true);
  nav.dataset.target = 'settings-section-infinite';
  nav.querySelectorAll('[data-localize]').forEach((n) => n.removeAttribute('data-localize'));
  nav.querySelector('.settings-nav-title').textContent = 'Infinite';
  nav.querySelector('.settings-nav-sub').textContent = 'Glitches, sky';
  nav.querySelector('use')?.setAttribute('href', '#i-sparkles');
  document.querySelector('.settings-nav').prepend(nav);

  function setBedrock(value) {
    state.bedrock = value;
    refresh();
  }

  function mark() {
    for (const [button, active] of [[javaButton, !state.bedrock], [bedrockButton, state.bedrock]]) {
      button.classList.toggle('format-active', active);
      button.setAttribute('aria-pressed', String(active));
    }
  }

  function show(value) {
    if (state.on === value) return;
    state.on = value;
    document.body.classList.toggle('infinite-on', value);
    realFrame.hidden = value;
    title.hidden = !value;
    if (value) {
      if (!state.typed) window.arnisInfinite.setSeed('');
      state.box = null;
      frame = el('iframe', { className: 'mini-map-container infinite-map-container', src: 'maps.html?infinite=1', title: 'Arnis Infinite map' });
      frame.addEventListener('load', framed);
      // dark with a word until the city's first picture is there: the frame starts white
      waiting = el('div', { className: 'mini-map-container infinite-waiting', textContent: window.localization?.loading || 'Loading' });
      realFrame.after(frame, waiting);
      refresh();
    } else {
      frame?.remove();
      drawn();
      frame = null;
      clearTimeout(timer);
    }
  }

  let waiting = null;
  function drawn() {
    waiting?.remove();
    waiting = null;
  }

  /** What the map page is told once, as main.js tells the Real Earth map. */
  function framed() {
    const post = (message) => frame?.contentWindow?.postMessage(message, '*');
    const rect = controls.getBoundingClientRect();
    const beside = rect.width < window.innerWidth * 0.6;
    if (window.arnisPhone?.on) window.arnisPhone.layout();
    else post({ type: 'mapInsets', insets: { top: 140, right: beside ? rect.width + 24 : 0, bottom: beside ? 56 : rect.height + 56, left: 0 } });
    post({ type: 'setRotationLocked', locked: true });
  }

  // The map page's own messages stay here: main.js never sees them.
  window.addEventListener('message', (event) => {
    if (frame && event.source === frame.contentWindow) event.stopImmediatePropagation();
  });

  // ---- size, time, the run ------------------------------------------------------------------
  let run = 0;
  let building = false;
  let lastError = '';
  let timer;
  let check = 0;
  let exists = false;

  // numbered by the program: "Arnis World N [Infinite]"
  const worldName = () => state.name || 'Arnis World [Infinite]';
  function say(text, error = false) {
    info.textContent = text;
    info.classList.toggle('is-error', error);
  }
  const size = (bytes) => (bytes >= 1e9 ? `${(bytes / 1e9).toFixed(1)} GB` : `${Math.max(1, Math.round(bytes / 1e6))} MB`);
  const time = (s) => (s < 60 ? 'under a minute' : s < 7200 ? `about ${Math.round(s / 60)} ${Math.round(s / 60) === 1 ? 'minute' : 'minutes'}` : `about ${Math.round(s / 3600)} hours`);
  const regions = () => (state.side / REGION) ** 2;

  function buttons() {
    startButton.disabled = building || !state.box;
    stop.hidden = !building;
    liveCard();
    for (const control of [javaButton, bedrockButton, glitch, sky, slider]) control.disabled = building;
    frame?.contentDocument?.getElementById('search-box')?.querySelectorAll('input, button').forEach((c) => { c.disabled = building; });
  }

  function describe() {
    nameLabel.textContent = exists ? `Add this area to ${worldName()}` : worldName();
    if (building) return;
    if (!state.box) return say('');
    const count = regions();
    const each = PER_REGION[state.bedrock ? 'bedrock' : 'java'];
    say(`About ${size(count * each.bytes)} · ${time(count * each.seconds)}`);
  }

  let doneFor = '';
  function refresh() {
    if (!state.on) return;
    // another area or seed: the finished state goes
    const now = JSON.stringify([state.box, state.seed]);
    if (doneFor && now !== doneFor) window.arnisDone?.gone(card);
    doneFor = now;
    mark();
    describe();
    buttons();
    clearTimeout(timer);
    const asked = ++check;
    timer = setTimeout(async () => {
      const [name, there] = await invoke('gui_infinite_exists', { savePath: savePath(), seed: state.seed }).catch(() => ['', false]);
      if (asked !== check || !state.on || building) return;
      state.name = name;
      exists = there;
      nameLabel.textContent = exists ? `Add this area to ${worldName()}` : worldName();
    }, 200);
  }

  const savePath = () => localStorage.getItem('arnis-save-path') || '';

  function request() {
    return {
      seed: state.seed,
      area: state.box,
      anomalies: glitch.value,
      sky: sky.value,
      bedrock: state.bedrock,
      savePath: savePath(),
      // The generator picks the start by 0, 0 itself (open street, a view). The smallest square is
      // round 256, 256, so there its middle is named: the generator moves it to the nearest street.
      spawn: state.side === REGION ? [state.box[0] + REGION / 2, state.box[1] + REGION / 2] : null,
    };
  }

  function progress(value) {
    bar.style.width = `${value}%`;
    percent.textContent = `${Math.round(value)}%`;
  }

  let region = [1, 1];
  let savedPath = '';
  async function start() {
    if (startButton.disabled) return;
    if (window.arnisLive?.wanted()) { window.arnisLive.startInfinite(state.seed); return; }
    building = true;
    window.ArnisAndroid?.busy?.(true);
    window.arnisMode?.lock(true);
    lastError = '';
    savedPath = '';
    window.arnisDone?.gone(card);
    region = [1, regions()];
    progress(0);
    say('Starting.');
    buttons();
    try {
      await invoke('gui_infinite_run', { request: request(), id: ++run });
    } catch (e) {
      ended(false, String(e));
    }
  }

  function line(text) {
    const at = /^Arnis Infinite: region \S+ \((\d+) of (\d+)\)/.exec(text);
    if (at) {
      region = [Number(at[1]), Number(at[2])];
      progress((100 * (region[0] - 1)) / region[1]);
      say(`Building region ${region[0]} of ${region[1]}.`);
    } else if (/(Created new world at|Bedrock world saved to): /.test(text)) {
      savedPath = text.replace(/\x1b\[[\d;]*m/g, '').replace(/^.*?(Created new world at|Bedrock world saved to): /, '').trim();
    } else if (text.startsWith('{"v":')) {
      const r = JSON.parse(text);
      if ((r.type === 'phase' || r.type === 'progress') && r.progress != null) progress((100 * (region[0] - 1 + r.progress / 100)) / region[1]);
      else if (r.type === 'error') lastError ||= r.message;
    } else if (/^(\x1b\[[\d;]*m)*Error/.test(text)) {
      lastError = text.replace(/\x1b\[[\d;]*m/g, '').replace(/^Error:?\s*/, '');
    }
  }

  function ended(ok, message) {
    building = false;
    window.ArnisAndroid?.busy?.(false);
    window.arnisMode?.lock(false);
    buttons();
    if (ok) {
      progress(100);
      say(`Done. Open "${worldName()}" in Minecraft.`);
      const path = savedPath || (state.bedrock || !savePath() ? '' : `${savePath()}/${worldName()}`);
      if (path) window.arnisDone.show(card, { path, name: worldName(), bedrock: state.bedrock });
      exists = true;
      nameLabel.textContent = `Add this area to ${worldName()}`;
    } else {
      say(message || lastError || 'The generator stopped without saying why. Run it from a terminal to see its output.', true);
      window.arnisDone?.failed(card);
    }
  }

  async function halt() {
    lastError = 'Stopped. Finished regions stay; Start goes on with the same area.';
    await invoke('gui_infinite_stop');
  }

  document.addEventListener('DOMContentLoaded', async () => {
    const tauri = window.__TAURI__;
    if (!tauri?.event) return;
    tauri.event.listen('infinite-line', ({ payload: [id, text] }) => { if (id === run && building) line(text); });
    tauri.event.listen('infinite-exit', ({ payload: [id, ok] }) => { if (id === run) ended(ok); });
    if (!localStorage.getItem('arnis-save-path')) localStorage.setItem('arnis-save-path', await invoke('gui_get_default_save_path'));
  });
})();
