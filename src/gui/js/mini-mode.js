// Real Earth or Mini Earth. It is one window: the same map page and tools (maps.html, with
// mini-map.js), the same card, the same settings drawer. This script adds the switch, swaps the
// title, and shows the Mini Earth's card and settings; the Mini Earth run is the generator's
// --mini-world (gui_mini.rs). Real Earth is untouched while the switch is off.
(function () {
  'use strict';

  // ---- settings of this feature ------------------------------------------------------------
  /** The title while Mini Earth is on, in the logo's place. */
  const TITLE_PICTURE = 'images/title-mini.png';
  /** The small card in each world. `after` is the short line under a finished or stopped run.
   *  `null` removes both. Without `icon` the card shows the app's own globe. With `join`, Play
   *  joins the server at once on a phone or tablet; computers open `url`. */
  const PROMOS = {
    mini: { title: 'Play on Mineplus', line: 'Java and Bedrock', button: 'Play', pop: 'Play on Mineplus', full: 'Play on Mineplus, Java and Bedrock', after: 'Play on Mineplus', url: 'https://mineplus.net', icon: 'images/mineplus.png', join: { host: 'play.mineplus.net', port: 19132 } },
    real: { title: 'Tired of waiting?', line: 'Generate with MapSmith', button: 'Open', pop: 'MapSmith', aria: 'Generate online with MapSmith', full: 'Generate online with MapSmith', after: 'Generate online with MapSmith', url: 'https://arnismc.com/mapsmith/', icon: 'images/mapsmith-icon.png' },
  };
  // -----------------------------------------------------------------------------------------

  const invoke = (cmd, args) => window.__TAURI__.core.invoke(cmd, args);
  const METRES = 111319.49;
  /** Whole worlds without and with caves, normal region files. */
  const CAVE_SIZES = { 1000: ['12 GB', '27 GB'], 500: ['48 GB', '106 GB'], 100: ['1,200 GB', '2,700 GB'] };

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
  const openPage = (url) => {
    const shell = window.__TAURI__?.shell;
    if (shell?.open) shell.open(url);
    else window.open(url, '_blank', 'noopener');
  };
  /** As mineplus.net's own "Join on Bedrock": Minecraft opens and joins. If the page is still
   *  in front after a moment, the address and port are shown to copy. */
  let joinWait = 0;
  function join({ host, port }) {
    const query = `connect/?serverUrl=${host}&serverPort=${port}`;
    const shell = window.__TAURI__?.shell;
    if (/Android/i.test(navigator.userAgent)) {
      const store = encodeURIComponent('https://play.google.com/store/apps/details?id=com.mojang.minecraftpe');
      location.href = `intent://${query}#Intent;scheme=minecraft;package=com.mojang.minecraftpe;S.browser_fallback_url=${store};end`;
    } else if (shell?.open) shell.open(`minecraft://${query}`).catch(() => {});
    else location.href = `minecraft://${query}`;
    clearTimeout(joinWait);
    joinWait = setTimeout(() => { if (!document.hidden) showAddress(host, port); }, 2500);
  }
  function showAddress(host, port) {
    document.getElementById('mini-join')?.remove();
    const copy = (label, value) => el('button', {
      type: 'button', textContent: `${label} ${value}`, title: `Copy ${value}`,
      onclick: (e) => navigator.clipboard?.writeText(String(value)).then(() => { e.target.textContent = `Copied ${value}`; }),
    });
    document.querySelector('#mini-card .button-block').after(el('div', { id: 'mini-join', role: 'status' },
      el('p', { textContent: 'Minecraft did not open? Add the server under Servers, Add Server.' }),
      copy('Address', host), copy('Port', port)));
  }
  document.addEventListener('visibilitychange', () => { if (document.hidden) clearTimeout(joinWait); });
  window.addEventListener('blur', () => clearTimeout(joinWait));
  const touch = () => window.matchMedia('(pointer: coarse)').matches;
  const openPromo = (promo) => (promo.join && touch() ? join(promo.join) : openPage(promo.url));
  const nudge = (where, promo) => {
    if (!promo) return;
    where.append(' ', el('button', { type: 'button', className: 'mini-link', textContent: promo.after, onclick: () => openPromo(promo) }));
  };

  const state = { on: false, size: 1000, side: 2000, box: null, shapes: null, bedrock: false };
  let frame = null;
  let source = 'https://tiles.mineplus.net/mini/';
  let places = [];
  const maps = {}; // index.json and places.json by size

  // ---- what the map frame reads (mini-map.js) ----------------------------------------------
  const plain = (t) => t.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
  window.arnisMini = {
    index: null,
    base: '',
    get side() { return state.side; },
    /** For the map's Point card: the finished world, the chosen part and every named place. */
    pointContext() {
      const i = window.arnisMini.index;
      return {
        mini: true,
        bedrock: state.bedrock,
        world: done?.path || null,
        // Mini's blocks need no area, and only a built world has an outside.
        area: null,
        places: i ? places.map((p) => ({
          name: (names.value === 'real' ? p[0] : p[7] || p[0]) || '',
          real: p[0] || '',
          lat: (i.h / 2 - p[5]) / METRES,
          lon: (p[4] - i.w / 2) / METRES,
        })).filter((p) => p.name) : [],
      };
    },
    /** Places whose invented or real name holds the letters: a start first, then bigger ones. */
    places(query) {
      const typed = plain(query.trim());
      const hit = (p) => {
        const both = [plain(p[0]), plain(p[7] || '')];
        return both.some((n) => n.startsWith(typed)) ? 0 : both.some((n) => n.includes(typed)) ? 1 : 2;
      };
      return places
        .filter((p) => ['city', 'village', 'nature'].includes(p[2]))
        .map((p) => [hit(p), p])
        .filter(([h]) => h < 2)
        .sort((a, b) => a[0] - b[0] || b[1][3] - a[1][3])
        .slice(0, 5)
        .map(([, p]) => p);
    },
  };

  // ---- the switch, the title ----------------------------------------------------------------
  const realFrame = document.querySelector('.map-container');
  const controls = document.querySelector('.controls-box');
  const top = controls.querySelector('.controls-top');
  const logo = document.getElementById('arnis-logo');

  const title = el('img', { id: 'mini-title', src: TITLE_PICTURE, alt: 'Arnis Mini Earth', hidden: true });
  logo.after(title);

  // ---- the card -----------------------------------------------------------------------------
  const nameLabel = el('span', { className: 'world-name-label' });
  const startButton = el('button', { type: 'button', className: 'start-button', textContent: 'Start Generation', onclick: () => start() });
  const gear = document.querySelector('.settings-button').cloneNode(true);
  const sizeButtons = [1000, 500, 100].map((size) => el('button', {
    type: 'button', className: 'format-toggle-btn', textContent: `1:${size}`, onclick: () => setSize(size),
  }));
  const javaButton = el('button', { type: 'button', className: 'format-toggle-btn', textContent: 'Java', onclick: () => setBedrock(false) });
  const bedrockButton = el('button', { type: 'button', className: 'format-toggle-btn', textContent: 'Bedrock', onclick: () => setBedrock(true) });
  const info = el('span', { className: 'bbox-selection-text', role: 'status' });
  const bar = el('div', { className: 'progress-bar' });
  const percent = el('span', { className: 'mini-percent', textContent: '0%' });
  const stop = el('button', { type: 'button', className: 'run-button mini-secondary', textContent: 'Stop', hidden: true, onclick: () => halt() });
  // A finished world: one yellow button under the bar, Start Generation grey until a choice changes.
  const updateText = el('p', { textContent: 'Gets the newest Mini Earth map. Places players have visited stay as they are.' });
  const updateButton = el('button', { type: 'button', className: 'run-button mini-secondary', textContent: 'Update world', onclick: () => updateWorld() });
  const updateBlock = el('div', { className: 'mini-update', hidden: true }, updateText, updateButton);
  const card = el('div', { id: 'mini-card' },
    el('div', { className: 'button-block' },
      el('div', { className: 'button-block-row' },
        el('div', { className: 'start-button-wrap' }, startButton, el('div', { className: 'world-name-row' }, nameLabel)),
        el('div', { className: 'card-side' }, gear)),
      el('div', { className: 'button-block-row mini-sizes', role: 'group', 'aria-label': 'Size' }, ...sizeButtons),
      el('div', { className: 'button-block-row mini-editions', role: 'group', 'aria-label': 'Edition' }, javaButton, bedrockButton)),
    info,
    el('div', { className: 'progress-row' }, el('div', { className: 'progress-bar-container' }, bar), percent),
    stop,
    updateBlock);
  top.append(card);

  /** One row each: where the words do not fit, the line under the title goes first. */
  const fitCard = (aside) => {
    const text = aside.querySelector('.world-promo-text');
    const [title, line] = text.children;
    new ResizeObserver(() => {
      text.classList.remove('is-tight');
      if (title.scrollWidth > title.clientWidth || line.scrollWidth > line.clientWidth) text.classList.add('is-tight');
    }).observe(text);
  };
  // One card at a time (currentCard below). Closed stays closed until the program ends.
  const closedKey = (id) => `arnis-card-closed-${id}`;
  let realClosedAt = 0;
  const closeCard = (id, aside) => {
    sessionStorage.setItem(closedKey(id), '1');
    if (id === 'real') realClosedAt = Date.now();
    aside.remove();
    placePops();
  };
  for (const [world, promo] of Object.entries(PROMOS)) {
    if (!promo || sessionStorage.getItem(closedKey(world))) continue;
    const aside = el('aside', { className: 'world-promo', id: `promo-${world}` },
      el('img', { src: promo.icon, alt: '' }),
      el('span', { className: 'world-promo-text' }, el('strong', { textContent: promo.title }), el('span', { textContent: promo.line })),
      el('button', {
        type: 'button', className: 'world-promo-close', textContent: '\u2715', title: 'Close', 'aria-label': 'Close',
        onclick: () => closeCard(world, aside),
      }),
      el('button', {
        type: 'button', className: 'world-promo-go', textContent: promo.button,
        title: promo.full, 'aria-label': promo.aria || `${promo.button}: ${promo.full}`, onclick: () => openPromo(promo),
      }));
    aside.dataset.pop = promo.pop;
    controls.append(aside);
    fitCard(aside);
  }

  if (!sessionStorage.getItem(closedKey('discord'))) {
    const done = () => closeCard('discord', aside);
    const mark = document.createElement('span');
    mark.className = 'world-promo-discord';
    mark.innerHTML = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M20.317 4.3698a19.7913 19.7913 0 00-4.8851-1.5152.0741.0741 0 00-.0785.0371c-.211.3753-.4447.8648-.6083 1.2495-1.8447-.2762-3.68-.2762-5.4868 0-.1636-.3933-.4058-.8742-.6177-1.2495a.077.077 0 00-.0785-.037 19.7363 19.7363 0 00-4.8852 1.515.0699.0699 0 00-.0321.0277C.5334 9.0458-.319 13.5799.0992 18.0578a.0824.0824 0 00.0312.0561c2.0528 1.5076 4.0413 2.4228 5.9929 3.0294a.0777.0777 0 00.0842-.0276c.4616-.6304.8731-1.2952 1.226-1.9942a.076.076 0 00-.0416-.1057c-.6528-.2476-1.2743-.5495-1.8722-.8923a.077.077 0 01-.0076-.1277c.1258-.0943.2517-.1923.3718-.2914a.0743.0743 0 01.0776-.0105c3.9278 1.7933 8.18 1.7933 12.0614 0a.0739.0739 0 01.0785.0095c.1202.099.246.1981.3728.2924a.077.077 0 01-.0066.1276 12.2986 12.2986 0 01-1.873.8914.0766.0766 0 00-.0407.1067c.3604.698.7719 1.3628 1.225 1.9932a.076.076 0 00.0842.0286c1.961-.6067 3.9495-1.5219 6.0023-3.0294a.077.077 0 00.0313-.0552c.5004-5.177-.8382-9.6739-3.5485-13.6604a.061.061 0 00-.0312-.0286zM8.02 15.3312c-1.1825 0-2.1569-1.0857-2.1569-2.419 0-1.3332.9555-2.4189 2.157-2.4189 1.2108 0 2.1757 1.0952 2.1568 2.419 0 1.3332-.9555 2.4189-2.1569 2.4189zm7.9748 0c-1.1825 0-2.1569-1.0857-2.1569-2.419 0-1.3332.9554-2.4189 2.1569-2.4189 1.2108 0 2.1757 1.0952 2.1568 2.419 0 1.3332-.946 2.4189-2.1568 2.4189Z"/></svg>';
    const title = el('strong');
    const line = el('span');
    const close = el('button', { type: 'button', className: 'world-promo-close', onclick: done });
    const join = el('button', { type: 'button', className: 'world-promo-go', onclick: () => { openPage(window.DISCORD_INVITE_URL); done(); } });
    const aside = el('aside', { className: 'world-promo is-discord', id: 'promo-discord' }, mark, el('span', { className: 'world-promo-text' }, title, line), close, join);
    window.arnisDiscordWords = () => {
      const t = (key, english) => window.localization?.[key] || english;
      title.textContent = aside.dataset.pop = t('discord_card_title', 'Join the Discord');
      aside.setAttribute('aria-label', t('discord_modal_title', 'Join the Arnis Discord'));
      line.textContent = t('discord_card_line', 'Help and news');
      close.textContent = '\u2715';
      close.title = t('close', 'Close');
      close.setAttribute('aria-label', close.title);
      join.textContent = t('discord_card_join', 'Join');
    };
    window.arnisDiscordWords();
    controls.append(aside);
    fitCard(aside);
  }

  /** The one card of this moment. Real: MapSmith, and 6 s after it is closed the Discord.
   *  Infinite: the Discord. Mini: Mineplus. During a run only MapSmith; none over an error. */
  function currentCard() {
    const body = document.body.classList;
    if (document.getElementById('progress-info')?.style.color === 'rgb(250, 120, 120)') return null;
    let id = body.contains('infinite-on') ? 'discord' : body.contains('mini-on') ? 'mini' : 'real';
    if (id === 'real' && sessionStorage.getItem(closedKey('real'))) {
      if (Date.now() - realClosedAt < 6000) return null;
      id = 'discord';
    }
    const running = building || (typeof generationButtonEnabled !== 'undefined' && !generationButtonEnabled);
    return running && id !== 'real' ? null : document.getElementById(`promo-${id}`);
  }

  // Phones: the card as a pop-up across the search row, 6 s after the start; it waits while
  // something else needs the place.
  const pops = el('div', { id: 'promo-pops' });
  document.body.append(pops);
  let popsSince = Date.now();
  const popFor = (card) => {
    const pop = card.cloneNode(true);
    pop.id = `pop-${card.id}`;
    pop.classList.add('promo-pop');
    pop.querySelector('.world-promo-text').classList.remove('is-tight');
    pop.querySelector('.world-promo-go').onclick = () => card.querySelector('.world-promo-go').click();
    pop.querySelector('.world-promo-close').onclick = () => card.querySelector('.world-promo-close').click();
    return pop;
  };
  function placePops() {
    const root = document.documentElement;
    const body = document.body.classList;
    const card = currentCard();
    for (const aside of controls.querySelectorAll('.world-promo')) aside.classList.toggle('is-current', aside === card);
    const frame = [...document.querySelectorAll('.map-box iframe')].find((f) => f.offsetHeight);
    const map = frame?.contentDocument;
    // The first start's own questions come first, and the clock starts again after them.
    // never beside Pip or the data question, which come a moment after the first start
    const asking = document.querySelector('.prompt-card:not([hidden]), .tour') || (localStorage.getItem('telemetry-consent') === null && performance.now() < 15000);
    if (asking || map?.querySelector('.tour-held')) popsSince = Date.now();
    const taken = !root.classList.contains('phone') || ['sheet-open', 'bubble-open', 'phone-busy', 'phone-typing'].some((c) => root.classList.contains(c))
      || body.contains('preview3d-on') || body.contains('points-open') || map?.querySelector('.points-card, .leaflet-draw-toolbar-button-enabled')
      || [...document.querySelectorAll('.modal')].some((m) => m.offsetHeight);
    // On the first visit the map's hint goes first.
    const wanted = !card || taken || !map || Date.now() - popsSince < 6000 || map.querySelector('.bbox-hint-overlay') ? null : card;
    for (const pop of [...pops.children]) if (!wanted || pop.id !== `pop-${wanted.id}`) pop.remove();
    if (wanted && !pops.firstChild) pops.append(popFor(wanted));
    if (!pops.firstChild) return;
    // Level with the "i", 8 px above the search row.
    const from = frame.getBoundingClientRect();
    const search = map.querySelector('#search-box')?.getBoundingClientRect();
    const credit = map.querySelector('.leaflet-control-attribution');
    if (!credit) return;
    const info = credit.getBoundingClientRect();
    const floor = Math.min(info.bottom, search?.height ? search.top : info.bottom) + from.top;
    // From the left edge of the search field to the right edge of the "i".
    pops.style.left = `${Math.max(8, Math.round(search?.width ? search.left + from.left : 8))}px`;
    pops.style.right = `${Math.max(8, Math.round(window.innerWidth - info.right - from.left))}px`;
    pops.style.bottom = `${Math.round(window.innerHeight - floor + 8)}px`;
    // Never over the title, the world button or the tools: where they would be, the pop-ups stay away.
    pops.style.visibility = '';
    const mine = [...pops.children].map((p) => p.getBoundingClientRect());
    const hits = (r, x = 0, y = 0) => r && r.height && mine.some((m) => m.left < r.right + x && m.right > r.left + x && m.top < r.bottom + y && m.bottom > r.top + y);
    const title = [...document.querySelectorAll('#mini-title, #infinite-title')].find((t) => t.offsetHeight);
    // nor over the tools or the selection's handles
    const column = [...map.querySelectorAll('.leaflet-draw a, .leaflet-editing-icon')].filter((a) => a.getClientRects().length);
    if (hits(title?.getBoundingClientRect()) || hits(document.getElementById('mode-toggle')?.getBoundingClientRect())
      || column.some((a) => hits(a.getBoundingClientRect(), from.left, from.top))) pops.style.visibility = 'hidden';
  }
  // Phones: the map's credit line stands in the sheet, under its sentence.
  const sheetCredit = el('p', { id: 'map-credit', hidden: true, tabIndex: 0, role: 'button' });
  sheetCredit.addEventListener('click', (e) => { e.preventDefault(); window.openCredits?.(sheetCredit); });
  function copyCredit() {
    const body = document.body.classList;
    const frame = [...document.querySelectorAll('.map-box iframe')].find((f) => f.offsetHeight);
    const line = body.contains('infinite-on') ? null : frame?.contentDocument?.querySelector('.map-credit');
    const under = formatNote.isConnected ? formatNote : null;
    sheetCredit.hidden = !line;
    if (!line || !under) return;
    if (under.nextElementSibling !== sheetCredit) under.after(sheetCredit);
    if (sheetCredit.innerHTML !== line.innerHTML) sheetCredit.innerHTML = line.innerHTML;
    sheetCredit.classList.toggle('is-open', line.classList.contains('is-open'));
  }
  // Phones make Bedrock worlds unless the settings say Java; no switch in the sheet. Infinite has
  // only Java so far. The computer's own choice is left as it was.
  let wasPhone = false;
  const formatNote = el('p', { id: 'phone-format-note', hidden: true });
  function phoneFormat() {
    const phone = document.documentElement.classList.contains('phone');
    const stored = (key, otherwise) => localStorage.getItem(key) || otherwise;
    const want = phone ? stored('arnis-phone-format', 'bedrock') : wasPhone ? stored('arnis-world-format', 'java') : null;
    wasPhone = phone;
    if (want) {
      if (!document.getElementById(`format-${want}`)?.classList.contains('format-active')) window.setWorldFormat?.(want);
      // The computer's Mini card keeps no choice between starts: Java.
      const bedrock = phone && want === 'bedrock';
      if (state.bedrock !== bedrock && !building) setBedrock(bedrock);
    }
    document.body.classList.toggle('phone-bedrock', phone && want === 'bedrock');
    for (const control of formatSelects) control.value = stored('arnis-phone-format', 'bedrock');
    const body = document.body.classList;
    const under = document.querySelector(body.contains('infinite-on') ? '#infinite-card .bbox-selection-text' : body.contains('mini-on') ? '#mini-card .bbox-selection-text' : '#bbox-selection-info');
    const text = !phone ? '' : body.contains('infinite-on') ? 'Java worlds only for now' : want === 'java' ? 'Java world' : '';
    formatNote.hidden = !text;
    if (formatNote.textContent !== text) formatNote.textContent = text;
    if (under && under.nextElementSibling !== formatNote) under.after(formatNote);
  }
  setInterval(() => { phoneFormat(); placePops(); copyCredit(); }, 400);

  // ---- the settings drawer ------------------------------------------------------------------
  const tile = (name, description, iconId, control, wide) => el('div', { className: `settings-row setting-tile${wide ? ' is-wide' : ''}` },
    el('label', { className: 'setting-label', htmlFor: control.id }, icon(iconId),
      el('span', { className: 'setting-text' },
        el('span', { className: 'setting-heading' }, el('span', { textContent: name })),
        el('span', { className: 'setting-desc' }, description))),
    el('div', { className: 'settings-control' }, control));
  const toggle = (id) => el('input', { type: 'checkbox', className: 'switch', id, onchange: () => estimate() });
  const select = (id, options, onchange) => el('select', { id, className: 'settings-select', onchange },
    ...options.map(([value, label]) => el('option', { value, textContent: label })));

  const heights = select('mini-height', [['normal', 'Normal'], ['tall', 'Tall']], () => estimate());
  heights.options[0].dataset.note = 'No data pack.';
  heights.options[1].dataset.note = 'With a data pack, summits near Y 2,030.';
  const caves = toggle('mini-caves');
  const cavesText = document.createTextNode('');
  const structures = toggle('mini-structures');
  const villages = toggle('mini-villages');
  const villagesText = document.createTextNode('Cities stay empty.');
  const blinear = toggle('mini-blinear');
  const offline = toggle('mini-offline');
  const offlineText = document.createTextNode('');
  const names = select('mini-names', [['mini', 'Invented'], ['real', 'Real'], ['both', 'Both']], () => { nameWorld(); estimate(); checkUpdate(); });
  const worldName = el('input', {
    type: 'text', id: 'mini-world-name', className: 'settings-select', maxLength: 32, spellcheck: false,
    oninput: () => { autoName = false; nameWorld(); },
    onchange: () => { estimate(); checkUpdate(); },
  });
  const side = select('mini-side', [['1000', '1 km'], ['2000', '2 km'], ['4000', '4 km'], ['8000', '8 km']], () => { state.side = Number(side.value); });
  side.value = '2000';

  // One of three looks, kept between starts. A world keeps the one it was made with.
  const LOOKS = [
    ['', 'mini_look_normal', 'Normal', 'mini_look_normal_desc', 'Buildings as they are.'],
    ['style-decay2', 'mini_look_decay', 'Decay', 'mini_look_decay_desc', 'Weathered and damaged, every building still standing.'],
    ['post-apocalyptic', 'post_apocalyptic', 'Post-Apocalyptic', 'post_apocalyptic_desc', 'Collapsed, overgrown buildings, cracked roads and no lights.'],
  ];
  const said = (tag, key, english, extra) => el(tag, { ...extra, 'data-localize': key, textContent: window.localization?.[key] || english });
  const lookText = said('span', 'mini_look_normal_desc', 'Buildings as they are.');
  const lookButtons = LOOKS.map(([value, key, label]) => said('button', key, label,
    { type: 'button', className: 'format-toggle-btn', onclick: () => setLook(value) }));
  const lookRow = el('div', { className: 'button-block-row mini-looks', role: 'group', 'aria-labelledby': 'mini-look-name' }, ...lookButtons);
  function setLook(value) {
    const i = Math.max(0, LOOKS.findIndex((l) => l[0] === value));
    state.look = LOOKS[i][0];
    localStorage.setItem('arnis-mini-look', state.look);
    lookButtons.forEach((b, n) => {
      b.classList.toggle('format-active', n === i);
      b.setAttribute('aria-pressed', String(n === i));
    });
    const [,,, key, english] = LOOKS[i];
    lookText.setAttribute('data-localize', key);
    lookText.textContent = window.localization?.[key] || english;
  }
  setLook(localStorage.getItem('arnis-mini-look'));
  const lookTile = el('div', { className: 'settings-row setting-tile is-wide mini-look-tile' },
    el('div', { className: 'setting-label' }, icon('landmark'),
      el('span', { className: 'setting-text' },
        el('span', { className: 'setting-heading' }, said('span', 'mini_look', 'World look', { id: 'mini-look-name' })),
        el('span', { className: 'setting-desc' }, lookText, ' ', said('span', 'mini_look_kept', 'A world keeps its look.')))),
    lookRow);

  const section = el('section', { className: 'settings-section', id: 'settings-section-mini' },
    el('header', { className: 'settings-section-head' },
      el('span', { className: 'settings-section-icon', 'aria-hidden': 'true' }, icon('earth')),
      el('div', {}, el('h3', { textContent: 'Mini Earth' }),
        el('p', { textContent: 'The whole Earth, made small. The size is on the card.' }))),
    el('div', { className: 'setting-grid' },
      lookTile,
      tile('Heights', 'Normal fits every world. Tall keeps mountains high.', 'mountain', heights, true),
      tile('Caves', cavesText, 'cave', caves, true),
      tile('Vanilla structures', 'Reads your Minecraft installation.', 'landmark', structures, true),
      tile('Villagers in villages', villagesText, 'house', villages, true),
      tile('b_linear region files', 'For Leaf servers only. About half the size with caves, 30 % less without. The game cannot open them, and data updates cannot read them.', 'hard-drive', blinear, true),
      tile('Download for offline use', offlineText, 'hard-drive', offline, true),
      tile('Place names', 'On signs and towns.', 'signpost', names, true),
      tile('Around a place', 'Side of the square the tool and the search choose.', 'ruler', side, true),
      tile('World name', 'The folder in your saves.', 'tag', worldName, true)));
  document.querySelector('#settings-section-application').before(section);
  // one row in Real Earth's settings and one in Mini Earth's
  const formatSelects = ['phone-format', 'phone-format-mini'].map((id) => {
    const control = select(id, [['bedrock', 'Bedrock'], ['java', 'Java']], () => { localStorage.setItem('arnis-phone-format', control.value); phoneFormat(); });
    const row = tile('World format', 'Bedrock plays on a phone. Java is for a computer.', 'earth', control, true);
    row.classList.add('phone-only');
    document.querySelector(id === 'phone-format' ? '.settings-content .setting-grid' : '#settings-section-mini .setting-grid').prepend(row);
    return control;
  });
  document.querySelector('.settings-nav').prepend(
    el('button', { type: 'button', className: 'settings-nav-item', 'data-target': 'settings-section-mini' },
      icon('earth'),
      el('span', { className: 'settings-nav-text' },
        el('span', { className: 'settings-nav-title', textContent: 'Mini Earth' }),
        el('span', { className: 'settings-nav-sub', textContent: 'Heights, caves, names' })),
      el('span', { className: 'settings-nav-dot', 'aria-hidden': 'true' })));

  // ---- choices ------------------------------------------------------------------------------
  let autoName = true;
  /** The town the area holds (the biggest), else the nearest one, under the chosen kind of name. */
  function placeName() {
    const i = window.arnisMini.index;
    if (!state.box || !i || !places.length || isWhole()) return '';
    const [s, w, n, e] = state.box;
    const at = (p) => [(i.h / 2 - p[5]) / METRES, (p[4] - i.w / 2) / METRES];
    const inside = ([lat, lng]) => lat >= s && lat <= n && lng >= w && lng <= e;
    const far = ([lat, lng]) => (lat - (s + n) / 2) ** 2 + (lng - (w + e) / 2) ** 2;
    const towns = places.filter((p) => p[2] === 'city' || p[2] === 'village');
    const held = towns.filter((p) => inside(at(p))).sort((a, b) => b[3] - a[3]);
    const found = held[0] || (towns.length ? towns : places).reduce((a, b) => (far(at(a)) <= far(at(b)) ? a : b));
    return (names.value === 'real' ? found[0] : found[7] || found[0]) || '';
  }
  /** What Minecraft shows: the folder "Arnis World 1 [Mini] 1-1000" is the level
   *  "Arnis World 1 [Mini]: 1:1000" (mini_world::level_name). */
  const levelName = (folder) => folder
    .replace(/^(Arnis World \d+ \[\w+\]) /, '$1: ')
    .replace(/^(Arnis Mini |Arnis World \d+ \[\w+\]: )1-(?=\d)/, '$11:');
  // The backend numbers the folder (mini_world::folder_name); asked again only when the
  // place, size or saves folder changes, or before a build.
  let namedFor = '';
  let naming = Promise.resolve();
  function nameWorld(fresh) {
    if (autoName) {
      const place = placeName();
      const savePath = localStorage.getItem('arnis-save-path') || '';
      const key = JSON.stringify([savePath, place, state.size]);
      if (fresh || key !== namedFor) {
        namedFor = key;
        naming = invoke('gui_mini_world_name', { savePath, place, size: state.size }).then((name) => {
          if (key !== namedFor || !autoName) return;
          worldName.value = name || '';
          nameLabel.textContent = levelName(worldName.value);
        }).catch(() => { namedFor = ''; });
      }
    }
    nameLabel.textContent = levelName(worldName.value);
    const bytes = maps[state.size]?.bytes; // from the index, so new data needs no new app
    const whole = !bytes ? '' : bytes < 1e9 ? ` (${Math.round(bytes / 1e6)} MB)` : ` (${(bytes / 1e9).toFixed(1)} GB)`;
    offlineText.data = `All of the map first${whole}, so every area builds without a connection.`;
    cavesText.data = `Whole world: ${CAVE_SIZES[state.size][0]} without, ${CAVE_SIZES[state.size][1]} with caves.`;
  }

  function mark() {
    const active = (button, on) => {
      button.classList.toggle('format-active', on);
      button.setAttribute('aria-pressed', String(on));
    };
    sizeButtons.forEach((b) => active(b, b.textContent === `1:${state.size}`));
    active(javaButton, !state.bedrock);
    active(bedrockButton, state.bedrock);
  }

  function setBedrock(on) {
    state.bedrock = on;
    if (on) heights.value = 'normal';
    mark();
    estimate();
    checkUpdate();
  }

  function setSize(size) {
    state.size = size;
    heights.value = size === 100 && !state.bedrock ? 'tall' : 'normal';
    state.box = state.shapes = null;
    progress(0); // the last run's bar was for the other map
    nameWorld();
    mark();
    loadMap();
    checkUpdate();
  }

  async function loadMap() {
    const size = state.size;
    ready = false;
    say('Loading the map.');
    frame?.remove();
    frame = null;
    try {
      if (!maps[size]) {
        const fetchJson = async (path) => JSON.parse(await invoke('gui_mini_fetch', { path }));
        const listed = await fetchJson('latest.json').catch(() => null);
        const version = listed?.latest || 'v1';
        const of = listed?.versions?.[version]?.sizes?.[size];
        const at = of?.map || `${version}/${size}/map/`; // the maps can stay in an older version's folder
        const [index, found] = await Promise.all([fetchJson(`${at}index.json`), fetchJson(`${at}places.json`)]);
        maps[size] = { index, places: found.p, base: source + at, bytes: of?.bytes };
      }
    } catch (e) {
      console.warn(`Mini Earth map: ${e}`); // address and status go to the log only
      say(/404/.test(String(e)) ? 'Mini Earth is not available yet. Try again later.'
        : window.localization?.mini_unreachable || "The Mini Earth data can't be reached right now. Try again later.", true);
      return;
    }
    if (size !== state.size || !state.on || frame) return;
    places = maps[size].places;
    window.arnisMini.index = maps[size].index;
    window.arnisMini.base = maps[size].base;
    nameWorld();
    frame = el('iframe', { className: 'mini-map-container', src: 'maps.html?mini=1', title: 'Mini Earth map' });
    frame.addEventListener('load', framed);
    realFrame.after(frame);
    estimate();
  }

  /** What the map page is told once, as main.js tells the Real Earth map. */
  function framed() {
    const post = (message) => frame?.contentWindow?.postMessage(message, '*');
    const rect = controls.getBoundingClientRect();
    const beside = rect.width < window.innerWidth * 0.6;
    if (window.arnisPhone?.on) window.arnisPhone.layout();
    else post({ type: 'mapInsets', insets: { top: 140, right: beside ? rect.width + 24 : 0, bottom: beside ? 56 : rect.height + 56, left: 0 } });
    post({ type: 'setRotationLocked', locked: true });
    const search = frame.contentDocument?.getElementById('city-search');
    if (search) search.placeholder = window.arnisPhone?.on ? 'Search a place' : 'Search a place, invented or real name';
  }

  function show(on) {
    if (state.on === on) return;
    state.on = on;
    document.body.classList.toggle('mini-on', on);
    window.arnisRefreshWorldRules?.();
    realFrame.hidden = on;
    title.hidden = !on;
    mark();
    if (!on) {
      if (frame) frame.hidden = true;
      return;
    }
    checkUpdate();
    if (frame) {
      frame.hidden = false;
      estimate();
    } else {
      loadMap();
    }
  }

  // The mini map speaks the same messages as the real one; they stay here (main.js never sees them).
  window.addEventListener('message', (event) => {
    if (!frame || event.source !== frame.contentWindow) return;
    event.stopImmediatePropagation();
    const { bboxText, shapes, type } = event.data || {};
    if (type || !bboxText) return;
    const b = bboxText.split(' ').map(Number);
    state.box = b.every((v) => v === 0) ? null : b;
    state.shapes = Array.isArray(shapes) && shapes.length ? shapes : null;
    askedWhole = false;
    nameWorld();
    estimate();
    checkUpdate();
  });

  const isWhole = () => {
    const i = window.arnisMini.index;
    if (!state.box || state.shapes || !i) return false;
    const [s, w, n, e] = state.box;
    return n - s >= i.h / METRES - 1e-5 && e - w >= i.w / METRES - 1e-5;
  };

  // ---- the runs -----------------------------------------------------------------------------
  let run = 0; // id of the latest run; lines of older ones are dropped
  let building = false;
  let ready = false;
  let askedWhole = false;
  let lastError = '';
  let saved = '';
  let savedPath = ''; // what the last run wrote: the .mcworld's path, or the new world's folder
  let done = null; // the finished world the button opens, and the choices it was built from
  let after = null;
  let timer;
  let last = null; // the latest estimate
  // phones only; the figure is preview3d/estimate.js's, which hands it over on window
  const tooLarge = () => document.documentElement.classList.contains('phone') && !!last && last.km2 > window.arnisPhoneMaxKm2;
  let check = 0; // id of the latest look for newer data, counted down so it never meets `run`
  let plan = null; // what an update would do

  function say(text, error = false) {
    info.textContent = text;
    info.classList.toggle('is-error', error);
  }

  function buttons() {
    startButton.disabled = building || !ready || tooLarge();
    updateButton.disabled = building;
    stop.hidden = !building;
    for (const control of [...sizeButtons, javaButton, caves, structures, villages, offline, names, worldName, ...lookButtons]) {
      control.disabled = building;
    }
    bedrockButton.disabled = building;
    window.arnisMode?.lock(building);
    heights.disabled = blinear.disabled = building || state.bedrock;
    if (state.bedrock) heights.dataset.why = 'Tall needs a Java world.';
    else delete heights.dataset.why;
  }

  function progress(value) {
    bar.style.width = `${value}%`;
    percent.textContent = `${Math.round(value)}%`;
  }

  function request(extra) {
    const marker = frame?.contentWindow?.getSpawnPointCoords?.();
    return {
      size: state.size,
      height: heights.value,
      names: names.value,
      bbox: !state.box || state.shapes || isWhole() ? '' : state.box.join(','),
      polygons: (state.shapes || []).map((ring) => ring.map(([lat, lng]) => `${lat.toFixed(6)},${lng.toFixed(6)}`).join(' ')),
      spawnLat: marker ? marker.lat : null,
      spawnLng: marker ? marker.lng : null,
      worldName: worldName.value.trim(),
      savePath: localStorage.getItem('arnis-save-path') || '',
      look: state.look,
      caves: caves.checked,
      structures: structures.checked,
      villages: villages.checked,
      blinear: blinear.checked && !state.bedrock,
      offline: offline.checked,
      bedrock: state.bedrock,
      // The window's own switches, in Settings.
      liveMap: !state.bedrock && !!document.getElementById('live-map-toggle')?.checked,
      startBook: document.getElementById('start-book-toggle')?.checked !== false,
      roadEdge: document.querySelector('#meld-road-edge-group .segment.active')?.dataset.v,
      wholeAgreed: askedWhole,
      ...extra,
    };
  }

  async function launch(extra, done) {
    const id = ++run;
    lastError = '';
    after = done;
    await nameWorld(!extra.estimate);
    if (id !== run) return;
    try {
      await invoke('gui_mini_run', { request: request(extra), id });
    } catch (e) {
      ended(false, String(e));
    }
  }

  /** Whether the named world has newer data waiting, and what an update would rebuild. */
  async function checkUpdate() {
    plan = null;
    updateBlock.hidden = true;
    forgetUpdate();
    if (!state.on || building || state.bedrock) return;
    await nameWorld();
    await invoke('gui_mini_run', { request: request({ update: true, estimate: true }), id: --check }).catch(() => {});
  }

  const size = (bytes) => (bytes >= 1e12 ? `${(bytes / 1e12).toFixed(1)} TB` : bytes >= 1e9 ? `${(bytes / 1e9).toFixed(1)} GB` : `${Math.max(1, Math.round(bytes / 1e6))} MB`);
  const time = (m) => (m < 1 ? 'under a minute' : m < 120 ? `about ${Math.round(m)} ${Math.round(m) === 1 ? 'minute' : 'minutes'}` : m < 2880 ? `about ${Math.round(m / 60)} hours` : `about ${Math.round(m / 1440)} days`);
  const chosen = () => {
    const km2 = last.km2 < 0.01 ? 'under 0.01' : last.km2.toLocaleString('en', { maximumFractionDigits: last.km2 < 10 ? 2 : 0 });
    if (tooLarge()) return 'Too large for a phone. Choose a smaller area.';
    const fetch = last.download_bytes > 0 ? `, about ${size(last.download_bytes)} to load the first time` : '';
    return `${km2} km², about ${size(last.world_bytes)}, ${time(total())}${fetch}.`;
  };
  // One time for all of it: the data still to fetch, and the build.
  const total = () => last.minutes + last.download_bytes / netSpeed(window) / 60;
  // The download speed as the 3D preview measures it, so both worlds say the same.
  let netSpeed = () => 10e6 / 8;
  import('../preview3d/estimate.js').then((m) => { netSpeed = m.netSpeed; }).catch(() => {});

  const choices = () => JSON.stringify(request({ wholeAgreed: false }));
  const fileName = (path) => path.split(/[\\/]/).pop();

  function showDone(bedrock, savedAs) {
    const saves = localStorage.getItem('arnis-save-path') || '';
    const path = bedrock ? savedAs : savedPath || `${saves}/${savedAs || worldName.value}`;
    const name = bedrock ? fileName(savedAs).replace(/\.mcworld$/, '') : savedAs || worldName.value;
    done = { choices: choices() };
    say('');
    window.arnisDone.show(card, { path, name: levelName(name), bedrock, onGone: () => { done = null; document.getElementById('mini-join')?.remove(); } });
  }
  function forgetDone() {
    done = null;
    window.arnisDone?.gone(card);
    document.getElementById('mini-join')?.remove();
  }

  function estimate() {
    if (building || !state.on) return;
    // Nothing changed since the world was built (a map redraw, a look at Real Earth).
    if (done?.choices === choices()) return;
    forgetDone();
    ready = false;
    last = null;
    buttons();
    clearTimeout(timer);
    if (!state.box) return say('Choose an area with the tools on the left, or search for a place.');
    say('Reading the size and time.');
    timer = setTimeout(() => launch({ estimate: true }, (ok) => {
      ready = ok;
      if (ok && last) say(chosen());
      buttons();
    }), 350);
  }

  function line(text) {
    if (text.startsWith('{"v":')) {
      const r = JSON.parse(text);
      if (r.type === 'mini_estimate') {
        last = r;
        villages.disabled = !r.villages;
        if (!r.villages) villages.checked = false;
        villagesText.data = r.villages ? 'Cities stay empty.' : 'Not in this map data yet.';
      } else if (r.type === 'mini_download') {
        progress((100 * r.done) / r.total);
        say(`Downloading map data: ${size(r.done)} of ${size(r.total)}`);
      } else if (r.type === 'phase' || r.type === 'progress') {
        if (r.progress != null) progress(r.progress);
        if (r.name && building) say(r.name);
      } else if (r.type === 'error') lastError ||= r.message;
    } else if (/^(\x1b\[[\d;]*m)*Error/.test(text)) {
      lastError = text.replace(/\x1b\[[\d;]*m/g, '').replace(/^Error:?\s*/, '');
    } else if (/Bedrock world saved to: /.test(text)) {
      saved = text.replace(/\x1b\[[\d;]*m/g, '').split('Bedrock world saved to: ')[1].trim();
    } else if (/Created new world at: /.test(text)) {
      savedPath = text.replace(/\x1b\[[\d;]*m/g, '').split('Created new world at: ')[1].trim();
      saved = fileName(savedPath);
    } else if (building && /^(Data v|Kept land|Update:|The world)/.test(text)) {
      say(text);
    }
  }

  // Players get one sentence when the map data cannot be had; the address and status go to the log.
  function dataError(text) {
    if (text.includes('leaves the Mini Earth')) return window.localization?.mini_outside || 'The area goes past the edge of Mini Earth. Draw it inside the map.';
    if (!/latest\.json|status (client|server) error|error sending request/i.test(text)) return text;
    console.warn(`Mini Earth data: ${text}`);
    return window.localization?.mini_unreachable || "The Mini Earth data can't be reached right now. Try again later.";
  }

  function ended(ok, message) {
    const done = after;
    after = null;
    if (!ok) say(dataError(message || lastError || 'The generator stopped without saying why. Run it from a terminal to see its output.'), true);
    done?.(ok);
  }

  function build(extra) {
    const { bedrock } = state;
    saved = '';
    savedPath = '';
    forgetDone();
    clearTimeout(timer);
    building = true;
    window.ArnisAndroid?.busy?.(true);
    updateBlock.hidden = true;
    progress(0);
    say('Starting.');
    buttons();
    launch(extra, (ok) => {
      building = false;
      window.ArnisAndroid?.busy?.(false);
      if (ok) {
        progress(100);
        showDone(bedrock, saved);
      }
      ready = !!state.box;
      buttons();
      checkUpdate();
      // Stopped by hand: the card's offer once more, as one line. Failed: Start says "Try again".
      if (!ok && /^Stopped/.test(info.textContent)) nudge(info, PROMOS.mini);
      else if (!ok) window.arnisDone.failed(card);
    });
  }

  function start() {
    if (startButton.disabled) return;
    if (state.size === 100 && isWhole() && !askedWhole && last) {
      askedWhole = true;
      say(`The whole 1:100 world takes about ${size(last.world_bytes)} and ${time(total())}. Press Start Generation again to build it.`, true);
      return;
    }
    build({});
  }

  // Asked in the page: not every system's web view shows confirm() boxes.
  function updateWorld() {
    if (!plan) return;
    if (!updateButton.dataset.asked) {
      updateButton.dataset.asked = '1';
      updateButton.textContent = 'Yes, update world';
      updateText.textContent = `${plan.rebuild} of ${plan.rebuild + plan.keep} regions are built again. The old files are kept in mini-backup inside the world.`;
      setTimeout(forgetUpdate, 10000);
      return;
    }
    forgetUpdate();
    build({ update: true });
  }
  function forgetUpdate() {
    delete updateButton.dataset.asked;
    updateButton.textContent = 'Update world';
    updateText.textContent = 'Gets the newest Mini Earth map. Places players have visited stay as they are.';
  }

  async function halt() {
    await invoke('gui_mini_stop');
    lastError = 'Stopped. Start with the same choices to go on from the finished parts.';
  }

  // The mode toggle (mode-toggle.js) turns Mini Earth on and off.
  window.arnisWorld = { mini: show };

  document.addEventListener('DOMContentLoaded', async () => {
    mark();
    nameWorld();
    buttons();
    const tauri = window.__TAURI__;
    if (!tauri?.event) return;
    tauri.event.listen('mini-line', ({ payload: [id, text] }) => {
      if (id === run) line(text);
      else if (id === check && text.startsWith('{"v":')) {
        const r = JSON.parse(text);
        if (r.type !== 'mini_update_plan' || building) return;
        plan = r;
        updateBlock.hidden = false;
      }
    });
    tauri.event.listen('mini-exit', ({ payload: [id, ok] }) => { if (id === run) ended(ok); });
    source = await invoke('gui_mini_source').catch(() => source);
    if (!source.endsWith('/')) source += '/';
    if (!localStorage.getItem('arnis-save-path')) {
      localStorage.setItem('arnis-save-path', await invoke('gui_get_default_save_path'));
    }
  });
})();
