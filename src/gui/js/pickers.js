// The settings' drop-downs. The <select> stays the source of truth everywhere (settings-store.js,
// main.js, mini-mode.js); this file only gives it a face:
// - a few short names become a row of choices, with a line on what the chosen one means (data-note);
// - the rest keep the closed field and, on computers, open a list in the page's own look. A phone opens
//   the system's picker: it is never cut off, and screen readers and large text work in it already.
(function () {
  'use strict';
  const t = (key, english) => window.localization?.[key] || english;
  const phone = () => document.documentElement.classList.contains('phone');
  const value = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value');

  function choose(select, chosen) {
    if (select.value === chosen) return;
    select.value = chosen;
    select.dispatchEvent(new Event('input', { bubbles: true }));
    select.dispatchEvent(new Event('change', { bubbles: true }));
  }

  // ---- a row of choices --------------------------------------------------------------------------
  /** Up to four names of up to ten letters. A field with no row of its own (tree-mix) stays as it is. */
  const short = (select) => select.closest('.settings-control') && !select.closest('.tree-mix-own') && !select.id.startsWith('live-')
    && select.options.length > 1 && select.options.length < 5 && [...select.options].every((o) => o.text.trim().length <= 10);

  function row(select) {
    const group = document.createElement('div');
    group.className = 'segmented-control';
    group.setAttribute('role', 'group');
    const line = document.createElement('p');
    line.className = 'setting-desc choice-line';
    line.setAttribute('role', 'status');
    const name = select.closest('.settings-row')?.querySelector('.setting-heading > span');
    const draw = () => {
      group.setAttribute('aria-label', name?.textContent.trim() || '');
      [...select.options].forEach((option, i) => {
        let part = group.children[i];
        if (!part) {
          part = document.createElement('button');
          part.type = 'button';
          part.className = 'segment';
          part.addEventListener('click', () => choose(select, select.options[i].value));
          group.append(part);
        }
        if (part.textContent !== option.text) part.textContent = option.text;
        const on = option.value === value.get.call(select);
        part.classList.toggle('active', on);
        part.setAttribute('aria-pressed', String(on));
        part.disabled = select.disabled || option.disabled;
      });
      const text = select.dataset.why || select.selectedOptions[0]?.dataset.note || '';
      if (line.textContent !== text) line.textContent = text;
      line.hidden = !text;
    };
    // Code sets the value without an event (a stored setting, a change of world).
    Object.defineProperty(select, 'value', { configurable: true, get() { return value.get.call(this); }, set(v) { value.set.call(this, v); draw(); } });
    select.addEventListener('change', draw);
    new MutationObserver(draw).observe(select, { attributes: true, childList: true, characterData: true, subtree: true });
    select.classList.add('visually-hidden');
    select.tabIndex = -1;
    select.setAttribute('aria-hidden', 'true');
    select.closest('.settings-row')?.querySelector('label.setting-label')?.removeAttribute('for');
    select.after(group, line);
    draw();
  }

  // ---- the list -------------------------------------------------------------------------------------
  let list = null;
  let owner = null;
  let at = -1;
  let typed = '';
  let typedAt = 0;

  function close(back) {
    if (!list) return;
    // Let go of both first: taking the list away blurs it, and that closes again.
    const [box, select] = [list, owner];
    list = owner = null;
    box.remove();
    select.removeAttribute('aria-expanded');
    if (back) select.focus({ preventScroll: true });
  }
  function mark(i) {
    if (i < 0 || !list.children[i]) return;
    list.children[at]?.classList.remove('is-at');
    at = i;
    const item = list.children[i];
    item.classList.add('is-at');
    list.setAttribute('aria-activedescendant', item.id);
    item.scrollIntoView({ block: 'nearest' });
  }
  function step(from, by) {
    for (let i = from + by; i >= 0 && i < owner.options.length; i += by) if (!owner.options[i].disabled) return i;
    return at;
  }
  function take(i) {
    const select = owner;
    if (select.options[i]?.disabled) return;
    const chosen = select.options[i]?.value;
    close(true);
    if (chosen !== undefined) choose(select, chosen);
  }
  function open(select) {
    close();
    owner = select;
    list = document.createElement('div');
    list.className = 'picker-list';
    list.id = 'picker-list';
    list.tabIndex = -1;
    list.setAttribute('role', 'listbox');
    list.setAttribute('aria-label', select.getAttribute('aria-label') || select.labels?.[0]?.querySelector('.setting-heading > span')?.textContent.trim() || '');
    [...select.options].forEach((option, i) => {
      const item = document.createElement('div');
      item.id = `picker-${i}`;
      item.setAttribute('role', 'option');
      item.setAttribute('aria-selected', String(option.selected));
      if (option.disabled) item.setAttribute('aria-disabled', 'true');
      item.append(option.text);
      item.addEventListener('pointermove', () => { if (at !== i && !option.disabled) mark(i); });
      item.addEventListener('click', () => take(i));
      list.append(item);
    });
    // Beside the dialogs' own layer, so nothing it scrolls in cuts it off.
    document.body.append(list);
    select.setAttribute('aria-expanded', 'true');
    const box = select.getBoundingClientRect();
    const below = window.innerHeight - box.bottom - 12;
    const above = box.top - 12;
    const wanted = Math.min(list.scrollHeight + 2, 360);
    const up = below < wanted && above > below;
    list.style.maxHeight = `${Math.min(wanted, up ? above : below)}px`;
    list.style.minWidth = `${box.width}px`;
    list.style.left = `${Math.max(8, Math.min(box.left, window.innerWidth - list.offsetWidth - 8))}px`;
    if (up) list.style.bottom = `${window.innerHeight - box.top + 4}px`;
    else list.style.top = `${box.bottom + 4}px`;
    at = -1;
    mark(Math.max(0, select.selectedIndex));
    list.addEventListener('keydown', keys);
    list.addEventListener('blur', () => close());
    list.focus({ preventScroll: true });
  }
  function keys(e) {
    const last = owner.options.length;
    const go = { ArrowDown: () => mark(step(at, 1)), ArrowUp: () => mark(step(at, -1)), Home: () => mark(step(-1, 1)), End: () => mark(step(last, -1)),
      Enter: () => take(at), ' ': () => take(at), Escape: () => close(true), Tab: () => close(true) }[e.key];
    // Escape closes the list, not the settings behind it.
    e.stopPropagation();
    if (go) {
      if (e.key !== 'Tab') e.preventDefault();
      go();
      return;
    }
    if (e.key.length !== 1 || e.ctrlKey || e.metaKey || e.altKey) return;
    typed = Date.now() - typedAt < 700 ? typed + e.key.toLowerCase() : e.key.toLowerCase();
    typedAt = Date.now();
    const found = [...owner.options].findIndex((o) => !o.disabled && o.text.trim().toLowerCase().startsWith(typed));
    if (found >= 0) mark(found);
  }

  const field = (e) => {
    const select = e.target.closest?.('.settings-page select');
    return select && !select.disabled && !phone() ? select : null;
  };
  document.addEventListener('mousedown', (e) => {
    const select = field(e);
    if (!select || e.button) return;
    e.preventDefault();
    if (owner === select) close(true);
    else open(select);
  });
  document.addEventListener('keydown', (e) => {
    const select = field(e);
    if (!select || !([' ', 'Enter', 'F4'].includes(e.key) || (e.altKey && /^Arrow(Down|Up)$/.test(e.key)))) return;
    e.preventDefault();
    open(select);
  });
  window.addEventListener('resize', () => close());
  document.addEventListener('scroll', (e) => { if (list && e.target !== list) close(); }, true);

  // ---- a phone's World format: what it is for, and what Java would add ------------------------------
  function formats() {
    const more = [];
    for (const select of document.querySelectorAll('#phone-format, #phone-format-mini')) {
      const place = select.closest('.settings-row');
      place.querySelector('.setting-desc').remove();
      const button = Object.assign(document.createElement('button'), { type: 'button', className: 'java-more' });
      button.setAttribute('aria-expanded', 'false');
      const names = Object.assign(document.createElement('p'), { className: 'setting-desc java-more-names', hidden: true });
      button.addEventListener('click', () => {
        names.hidden = !names.hidden;
        button.setAttribute('aria-expanded', String(!names.hidden));
      });
      place.append(button, names);
      more.push({ select, place, button, names });
    }
    return () => {
      const missing = [...document.querySelectorAll('.settings-content .settings-row:not(.setting-sub, .meld-only) .setting-reason:is([data-reason="reason_java"], [data-reason="reason_mc_version"])')]
        .map((reason) => reason.closest('.settings-row')).filter((r) => !r.closest('.meld-only, .settings-more, #settings-section-mini') && !r.querySelector('#bake-lighting-toggle, #voxy-lod-toggle, #dh-lod-toggle'))
        .map((r) => r.querySelector('.setting-heading > span')?.textContent.trim()).filter(Boolean);
      for (const { select, place, button, names } of more) {
        const [bedrock, java] = select.options;
        const title = t('world_format', 'World format');
        const heading = place.querySelector('.setting-heading > span');
        if (heading.textContent !== title) heading.textContent = title;
        const notes = [[bedrock, t('format_bedrock_note', 'Plays on phones, tablets and Windows.')], [java, t('format_java_note', 'Plays on computers with Java Edition.')]];
        for (const [option, note] of notes) if (option.dataset.note !== note) option.dataset.note = note;
        // Mini Earth's rows say themselves what a Java world has.
        const show = select.id === 'phone-format' && select.value === 'bedrock' && missing.length > 0;
        button.hidden = !show;
        if (!show) names.hidden = true;
        const text = t('more_java', '{n} more settings with Java').replace('{n}', missing.length);
        if (button.textContent !== text) button.textContent = text;
        const all = `${missing.join(', ')}. ${t('more_java_height', 'With Extend build height, Bedrock reaches Y 512 and Java Y 2,031.')}`;
        if (names.textContent !== all) names.textContent = all;
      }
    };
  }

  document.addEventListener('DOMContentLoaded', () => {
    for (const select of document.querySelectorAll('.settings-page select.settings-select')) if (short(select)) row(select);
    if (!document.getElementById('phone-format')) return;
    const fill = formats();
    fill();
    // The reasons and the words come and go with the format, the planet and the language.
    let due = 0;
    new MutationObserver(() => { clearTimeout(due); due = setTimeout(fill, 120); })
      .observe(document.querySelector('.settings-content'), { subtree: true, childList: true, attributes: true, attributeFilter: ['data-reason'] });
  });
})();
