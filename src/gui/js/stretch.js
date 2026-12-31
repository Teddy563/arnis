// A tool button that opens its choices in a bubble to its right: the world toggle (window page,
// mode-toggle.js) and the planet button (map page, bbox.js). Looks in css/stretch.css.
(function () {
  'use strict';
  if (window.parent !== window) document.documentElement.classList.add('in-app');

  /** No tool label may stand under or over an open bubble, in this page or a map's. */
  function quieten(on) {
    let top = document;
    if (window.parent !== window) top = window.parent.document;
    for (const d of [top, ...[...top.querySelectorAll('iframe')].map((f) => f.contentDocument)]) d?.documentElement.classList.toggle('bubble-open', on);
  }

  /** `trigger` stays the button it is. `words()` gives the texts, asked again on each render (a
   *  language change): { label, more, [id]: name }; `more` is a last row that
   *  cannot be chosen. Returns { render, close, title }. */
  window.arnisStretch = ({ trigger, words, choices, current, choose, blocked = () => false, onToggle = () => {} }) => {
    const wrap = document.createElement('span');
    wrap.className = 'stretch';
    trigger.before(wrap);
    wrap.append(trigger);
    trigger.classList.add('stretch-trigger');
    trigger.setAttribute('aria-haspopup', 'menu');
    trigger.setAttribute('aria-expanded', 'false');

    const menu = document.createElement('span');
    menu.className = 'stretch-menu';
    menu.setAttribute('role', 'menu');
    menu.inert = true;
    wrap.append(menu);

    const isOpen = () => wrap.classList.contains('is-open');
    function set(open) {
      if (open === isOpen() || (open && blocked())) return;
      wrap.classList.toggle('is-open', open);
      menu.inert = !open;
      trigger.setAttribute('aria-expanded', String(open));
      quieten(open);
      // A press on a map lands in its own page and never reaches this one.
      for (const f of document.querySelectorAll('iframe')) f.contentDocument?.[open ? 'addEventListener' : 'removeEventListener']('pointerdown', close);
      if (open) {
        // Level with the button's top; with its bottom where that would reach the search row.
        const map = [...document.querySelectorAll('iframe')].find((frame) => frame.offsetHeight);
        const at = wrap.getBoundingClientRect();
        const height = menu.offsetHeight;
        const up = at.top + height > (map?.offsetHeight || window.innerHeight) - 64;
        const top = Math.max(8, up ? at.bottom + 1 - height : at.top - 1);
        menu.style.top = `${Math.round(top - at.top)}px`;
      }
      onToggle(open, menu);
    }
    const close = () => set(false);
    const back = () => trigger.focus({ preventScroll: true });

    const piece = (tag, name, role) => {
      const node = document.createElement(tag);
      node.className = name;
      if (tag === 'button') {
        node.type = 'button';
        node.tabIndex = -1;
      }
      node.setAttribute('role', role);
      menu.append(node);
      return node;
    };
    const items = choices.map((choice) => {
      const item = piece('button', 'stretch-choice', 'menuitemradio');
      item.dataset.id = choice.id;
      item.addEventListener('click', (e) => {
        e.preventDefault();
        set(false);
        if (e.detail === 0) back(); // chosen with the keyboard
        if (choice.id !== current()) choose(choice.id);
        render();
      });
      return item;
    });
    const more = words().more ? piece('button', 'stretch-more', 'menuitem') : null;
    more?.setAttribute('aria-disabled', 'true');

    const now = () => choices.find((c) => c.id === current()) || choices[0];
    const title = () => `${words().label}: ${words()[now().id]}`;
    function render() {
      const w = words();
      menu.setAttribute('aria-label', w.label);
      if (more) {
        more.innerHTML = '<span class="stretch-ring" aria-hidden="true"></span><span></span>';
        more.lastChild.textContent = w.more;
      }
      items.forEach((item, i) => {
        item.innerHTML = `${choices[i].icon}<span></span>`;
        item.lastChild.textContent = w[choices[i].id];
        item.setAttribute('aria-checked', String(choices[i].id === now().id));
      });
      trigger.innerHTML = now().closed || now().icon;
      trigger.dataset.choice = now().id;
      trigger.setAttribute('aria-label', title());
    }

    const chosen = () => items.find((i) => i.getAttribute('aria-checked') === 'true') || items[0];
    trigger.addEventListener('click', (e) => {
      e.preventDefault();
      set(!isOpen());
      // Enter and Space: into the list.
      if (e.detail === 0 && isOpen()) requestAnimationFrame(() => chosen().focus({ preventScroll: true }));
    });
    wrap.addEventListener('focusout', (e) => { if (e.relatedTarget && !wrap.contains(e.relatedTarget)) close(); });
    wrap.addEventListener('keydown', (e) => {
      const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
      if (step && isOpen()) {
        const at = items.indexOf(document.activeElement);
        (at < 0 ? chosen() : items[(at + step + items.length) % items.length]).focus({ preventScroll: true });
      } else return;
      e.preventDefault();
      e.stopPropagation();
    });
    // Also when a click left the focus elsewhere.
    document.addEventListener('keydown', (e) => {
      if (e.key !== 'Escape' || !isOpen()) return;
      e.stopPropagation();
      close();
      back();
    }, true);
    // Nothing here is meant for the map under it.
    for (const type of ['mousedown', 'dblclick', 'click', 'touchstart', 'wheel']) wrap.addEventListener(type, (e) => e.stopPropagation(), { passive: true });
    document.addEventListener('pointerdown', (e) => { if (!wrap.contains(e.target)) close(); }, true);

    render();
    return { render, close, title };
  };
})();
