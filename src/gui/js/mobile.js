// Phones and small tablets: under 768 px wide, a touch screen up to 900 px, or a phone on its side.
// With a mouse the page from 768 px up is the desktop's. This script says so (class
// `phone`, `phone-side` for the sheet at the side), turns the card into a sheet with two states and
// keeps the map in the part the sheet and the keyboard leave free; the looks are in css/mobile.css.
// It runs in the window page and, to take over the same classes, in the map frames.
(function () {
  'use strict';
  // The web view's own menu has Reload, which loses the selection. Text fields keep it. Linux is
  // switched off in Rust instead (linux_gui.rs), where debug builds keep it.
  if (!/Linux/.test(navigator.userAgent)) {
    document.addEventListener('contextmenu', (e) => {
      if (!e.target.closest?.('input, textarea, [contenteditable]')) e.preventDefault();
    });
  }
  const root = document.documentElement;
  if (window.parent !== window) {
    window.parent.arnisPhone?.join(window);
    return;
  }

  const small = matchMedia('(max-width: 767.98px), (max-width: 900px) and (pointer: coarse), (max-height: 500px) and (pointer: coarse)');
  const low = matchMedia('(min-width: 600px) and (max-height: 500px)');
  const still = matchMedia('(prefers-reduced-motion: reduce)');
  /** What the search row and the map credit take at the bottom of the map, px (mobile.css). */
  const BOTTOM_ROW = 84;
  const CLASSES = ['phone', 'phone-side', 'phone-typing'];
  // A phone or tablet by what it reports is one at any width. An iPad calls itself a Mac.
  const device = /Android|iPhone|iPad|iPod/.test(navigator.userAgent)
    || (/Macintosh/.test(navigator.userAgent) && navigator.maxTouchPoints > 1);
  let sheet = null;
  let toggle = null;
  let typing = false;

  const frames = () => [...document.querySelectorAll('.map-box iframe')].map((f) => f.contentWindow).filter((w) => w?.document?.documentElement);
  /** The map of the world not chosen stays in the page, hidden. */
  const isShown = (win) => win.frameElement.offsetHeight > 0;
  const box = (selector) => {
    const r = document.querySelector(selector)?.getBoundingClientRect();
    return r?.height ? r : null;
  };

  /** The world toggle and the planet button head the column, the tools follow. On phones the gaps
      are 8 px or what the height leaves, and where not even the bare 44 px squares fit above the
      search row, the two buttons take the first column and the tools the ones beside it. */
  function fitTools(win) {
    const to = win.document.documentElement;
    const shown = (nodes) => [...nodes].filter((a) => a.getClientRects().length);
    const bars = [...win.document.querySelectorAll('.leaflet-draw-toolbar:not(:has(#body-toggle-btn))')].map((bar) => shown(bar.children)).filter((a) => a.length);
    const tools = bars.flat();
    // Mini and Infinite have no planet button.
    const heads = win.document.body?.classList.contains('mini') ? 1 : 2;
    if (window.arnisPhone.on) {
      const from = parseFloat(to.style.getPropertyValue('--phone-tools')) || 8;
      // 58: the search row and a little air; 2: a box's borders.
      const gap = Math.min(8, Math.floor((win.innerHeight - 58 - from - heads * 46 - tools.length * 44 - (bars.length + 1) * 2) / (tools.length + 1)));
      to.style.setProperty('--tool-gap', `${Math.max(0, gap)}px`);
      for (const element of [to, root]) element.classList.toggle('phone-columns', gap < 0);
      root.style.setProperty('--group-top', `${from}px`);
      to.style.setProperty('--group-top', `${from}px`);
    } else {
      for (const element of [to, root]) {
        element.classList.remove('phone-columns');
        element.style.removeProperty('--group-top');
      }
    }
    // The toggle's name stands beside it until the first area is chosen in either world.
    if (root.classList.contains('phone-toggle-new') && shown(win.document.querySelectorAll('.leaflet-draw-edit-remove')).length) {
      root.classList.remove('phone-toggle-new');
      localStorage.setItem('arnis-world-toggle-seen', '1');
    }
  }

  /** Classes and measures, for the page and for one map frame. */
  function dress(win) {
    const to = win.document.documentElement;
    for (const name of CLASSES) to.classList.toggle(name, root.classList.contains(name));
    if (!window.arnisPhone.on) {
      if (isShown(win)) fitTools(win);
      return;
    }
    const top = (box('.row')?.bottom || 54) + 8;
    const first = box('#mode-toggle');
    if (first) {
      const safe = parseFloat(getComputedStyle(document.getElementById('mode-toggle')).getPropertyValue('--safe-top')) || 0;
      to.style.setProperty('--phone-tools', `${Math.round(8 + safe)}px`);
      to.style.setProperty('--phone-left', `${Math.round(first.left)}px`);
    }
    win.postMessage({ type: 'mapInsets', insets: { top, right: 28, bottom: BOTTOM_ROW, left: 0 } }, '*');
    if (isShown(win)) fitTools(win);
  }

  /** The open sheet leaves less map: an area that no longer fits is framed again. */
  function keepArea() {
    const win = frames().find(isShown);
    const areas = win?.drawnItems?.getLayers().filter((layer) => layer.getBounds) || [];
    if (!areas.length) return;
    const bounds = areas.slice(1).reduce((all, layer) => all.extend(layer.getBounds()), win.L.latLngBounds(areas[0].getBounds()));
    win.map.invalidateSize({ animate: false });
    const top = box('.row').bottom + 8;
    const height = win.innerHeight - BOTTOM_ROW;
    const [north, south] = [bounds.getNorthWest(), bounds.getSouthEast()].map((p) => win.map.latLngToContainerPoint(p).y);
    if (north >= top && south <= height) return;
    const left = win.document.querySelector('.leaflet-top.leaflet-left').getBoundingClientRect().right + 12;
    win.map.fitBounds(bounds, { paddingTopLeft: [left, top], paddingBottomRight: [28, BOTTOM_ROW], animate: false });
  }

  /** The keyboard goes through the settings as the eye does: on a phone search, close, sections, rows, reset. */
  function orderSettings(on) {
    const page = document.getElementById('settings-modal');
    const search = page?.querySelector('.settings-search');
    const bar = page?.querySelector('.settings-topbar');
    const reset = document.getElementById('reset-settings-button');
    const main = page?.querySelector('.settings-main');
    const side = page?.querySelector('.settings-sidebar');
    if (!search || !bar || !reset || !main || !side || on === (bar.parentNode !== main)) return;
    if (on) {
      search.after(bar);
      main.after(reset);
    } else {
      main.prepend(bar);
      side.append(reset);
    }
  }

  function layout() {
    const on = (device || small.matches) && !!document.body?.classList.contains('map-first');
    window.arnisPhone.on = on;
    orderSettings(on);
    root.classList.toggle('phone', on);
    root.classList.toggle('phone-side', on && low.matches);
    root.classList.toggle('phone-typing', on && typing);
    // The keyboard lies over the page without resizing it: only the visual viewport tells.
    const view = window.visualViewport;
    const zoomed = view && view.scale > 1.01;
    const keyboard = view && !zoomed ? Math.max(0, window.innerHeight - view.height - view.offsetTop) : 0;
    root.style.setProperty('--keyboard', `${Math.round(keyboard)}px`);
    root.style.setProperty('--view-top', `${view && !zoomed ? Math.round(view.offsetTop) : 0}px`);
    if (sheet && on) {
      const open = root.classList.contains('sheet-open');
      toggle.setAttribute('aria-expanded', String(open));
      toggle.setAttribute('aria-label', open ? 'Fewer options' : 'More options');
      root.style.setProperty('--sheet', `${low.matches ? sheet.offsetWidth : sheet.offsetHeight}px`);
    }
    frames().forEach(dress);
  }

  function setOpen(open) {
    const before = sheet.offsetHeight;
    root.classList.toggle('sheet-open', open);
    sheet.scrollTop = 0;
    layout();
    if (open) keepArea();
    if (!still.matches) sheet.animate([{ transform: `translateY(${sheet.offsetHeight - before}px)` }, { transform: 'none' }], { duration: 180, easing: 'ease-out' });
  }

  function buildSheet() {
    sheet = document.querySelector('.controls-box');
    const handle = document.createElement('div');
    handle.id = 'sheet-handle';
    toggle = document.createElement('button');
    toggle.type = 'button';
    toggle.id = 'sheet-toggle';
    toggle.innerHTML = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="m6 15 6-6 6 6"/></svg>';
    toggle.addEventListener('click', () => setOpen(!root.classList.contains('sheet-open')));
    sheet.prepend(handle, toggle);

    let from = null;
    const pulled = (e) => e.clientY - from;
    handle.addEventListener('pointerdown', (e) => { from = e.clientY; handle.setPointerCapture(e.pointerId); });
    handle.addEventListener('pointermove', (e) => {
      if (from !== null) sheet.style.transform = `translateY(${Math.max(-60, Math.min(60, pulled(e)))}px)`;
    });
    const release = (e) => {
      if (from === null) return;
      const by = e.type === 'pointerup' ? pulled(e) : 0;
      from = null;
      sheet.style.transform = '';
      if (Math.abs(by) > 24) setOpen(by < 0);
    };
    handle.addEventListener('pointerup', release);
    handle.addEventListener('pointercancel', release);

    // The bar shows only while a run is on its way.
    const running = () => {
      // An error ends the run: its line stays, the bar goes.
      const failed = document.getElementById('progress-info')?.style.color === 'rgb(250, 120, 120)';
      const percent = parseFloat(sheet.querySelector(document.body.classList.contains('mini-on') ? '.mini-percent' : '#progress-detail')?.textContent) || 0;
      root.classList.toggle('phone-busy', percent > 0 && percent < 100 && (!failed || document.body.classList.contains('mini-on')));
    };
    new MutationObserver(running).observe(sheet, { subtree: true, childList: true, characterData: true });
    new MutationObserver(() => { running(); layout(); }).observe(document.body, { attributes: true, attributeFilter: ['class'] });
    new ResizeObserver(layout).observe(sheet);
    // main.js writes the year and the version into it a moment after the start.
    new MutationObserver(layout).observe(document.querySelector('.footer'), { childList: true, characterData: true, subtree: true });
  }

  const pen = document.createElement('canvas').getContext('2d');
  /** The choices of the settings (Auto, On, Off): equal parts of the whole row, in one line where every
      name fits on two lines without a broken word, else in two rows or more. */
  function fitChoices() {
    const content = document.querySelector('#settings-modal .settings-content');
    if (!content) return;
    for (const group of content.querySelectorAll('.segmented-control')) {
      const parts = [...group.children].filter((part) => part.matches('.segment') && part.offsetParent);
      if (!window.arnisPhone.on) {
        group.style.gridTemplateColumns = '';
        group.style.marginBottom = '';
        [...group.children].forEach((part) => { part.style.gridColumn = ''; });
        continue;
      }
      const count = parts.length;
      if (!count) continue;
      const look = getComputedStyle(parts[0]);
      pen.font = `600 ${look.fontSize} ${look.fontFamily}`;
      const names = parts.map((part) => (part.querySelector('.choice-title') || part).textContent.trim());
      const fits = (columns) => {
        const sign = group.querySelector('.road-sample') ? 22 : 0;
        const room = (group.clientWidth - 4 - 2 * (columns - 1)) / columns - 12 - sign;
        return names.every((name) => pen.measureText(name).width <= room * 1.7
          && name.split(/\s+/).every((word) => pen.measureText(word).width <= room));
      };
      const columns = [count, Math.ceil(count / 2), 2, 1].find((n) => n <= count && fits(n)) || 1;
      // A last row with fewer names is as wide as the others.
      const rest = count % columns;
      group.style.gridTemplateColumns = `repeat(${columns * (rest || 1)}, minmax(0, 1fr))`;
      // What the chosen mode does stands under its cards.
      const line = group.querySelector('.segment.active .choice-desc');
      if (line) group.style.marginBottom = `${line.offsetHeight + 6}px`;
      parts.forEach((part, i) => { part.style.gridColumn = rest ? `span ${i < count - rest ? rest : columns}` : ''; });
    }
    if (!window.arnisPhone.on) return;
    // Two number fields side by side say which is which.
    for (const field of content.querySelectorAll('input[type="number"][aria-label]')) field.placeholder = field.getAttribute('aria-label');
  }

  /** A map frame, as its page starts: classes before its first paint, the rest once its map is there. */
  function join(win) {
    dress(win);
    win.addEventListener('load', () => {
      const doc = win.document;
      // Tools come and go: delete with an area, the compass with a turned view.
      const tools = doc.querySelector('.leaflet-draw');
      let due = 0;
      if (tools) new MutationObserver(() => { cancelAnimationFrame(due); due = requestAnimationFrame(() => { if (isShown(win)) fitTools(win); }); })
        .observe(tools, { subtree: true, childList: true, attributes: true, attributeFilter: ['class', 'style'] });
      const search = doc.getElementById('city-search');
      search?.addEventListener('focus', () => { typing = true; layout(); });
      // Later than the tap that took the focus away: a picked result must not move under the finger.
      search?.addEventListener('blur', () => setTimeout(() => { typing = doc.activeElement === search && doc.hasFocus(); layout(); }, 350));
      layout();
    });
  }

  window.arnisPhone = {
    on: false,
    /** Start without an area: takes up the rectangle tool. False on computers. */
    drawArea() {
      const tool = window.arnisPhone.on && frames().find(isShown)?.document.querySelector('.leaflet-draw-draw-rectangle');
      if (!tool) return false;
      setOpen(false);
      if (!tool.classList.contains('leaflet-draw-toolbar-button-enabled')) tool.click();
      return true;
    },
    layout,
    join,
    showSheet: (open) => { if (window.arnisPhone.on && open !== root.classList.contains('sheet-open')) setOpen(open); },
  };
  // Android's back button (mobile/android/MainActivity.kt): true when it closed something here.
  window.arnisBack = () => {
    const open = [...document.querySelectorAll('.modal, .settings-page')].some((e) => e.getClientRects().length);
    if (open) document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    else if (root.classList.contains('sheet-open')) setOpen(false);
    else return false;
    return true;
  };
  small.addEventListener('change', layout);
  low.addEventListener('change', layout);
  window.addEventListener('resize', layout);
  window.visualViewport?.addEventListener('resize', layout);
  window.visualViewport?.addEventListener('scroll', layout);
  root.classList.toggle('phone', device || small.matches);
  document.addEventListener('DOMContentLoaded', () => {
    buildSheet();
    layout();
    const content = document.querySelector('#settings-modal .settings-content');
    let due = 0;
    const later = () => { cancelAnimationFrame(due); due = requestAnimationFrame(fitChoices); };
    if (!content) return;
    new ResizeObserver(later).observe(content);
    content.addEventListener('click', later);
    // The names change with the language, rows come and go.
    new MutationObserver(later).observe(content, { subtree: true, childList: true, characterData: true });
  });
})();
