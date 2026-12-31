// The Structures & Villages section: its views of the values settings-store.js keeps.

import { SETTINGS_REFRESHED_EVENT } from './settings-layout.js';
import { structureKinds, t } from './meld-features.js';
import { press, write } from './trees.js';

const el = (id) => document.getElementById(id);
const names = () => structureKinds.map((k) => k.name);
// English until the language's own `structure_<name>` is applied.
const label = (name) => t(`structure_${name}`, name);
let files = true;
const AMOUNTS = { none: 0, few: 50, normal: 100, many: 200 };

// "mineshaft=100,dungeon=50" as a Map; a bare name is 100. A kind this version does not
// have stays in it, so that saving does not lose it.
function parse(text) {
  const rates = new Map();
  for (const part of String(text).split(',')) {
    const [name, rate = '100'] = part.split('=');
    for (const k of name === 'all' ? names() : [name]) if (k && k !== 'none' && Number(rate) > 0) rates.set(k, Number(rate));
  }
  return rates;
}
const text = (rates) => [...names().filter((k) => rates.has(k)), ...[...rates.keys()].filter((k) => !names().includes(k))]
  .map((k) => `${k}=${rates.get(k)}`).join(',');

// One row with an amount per kind.
function buildKinds() {
  const note = el('structures-caves-note');
  for (const { name } of structureKinds) {
    const row = document.createElement('div');
    row.className = 'place-kind';
    row.dataset.kind = name;
    const title = document.createElement('span');
    title.dataset.localize = `structure_${name}`;
    title.textContent = label(name);
    const group = document.createElement('div');
    group.className = 'segmented-control';
    group.id = `structure-${name}-group`;
    group.setAttribute('role', 'group');
    for (const v of Object.keys(AMOUNTS)) {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'segment';
      b.dataset.v = v;
      b.dataset.localize = `amount_${v}`;
      b.textContent = t(`amount_${v}`, v[0].toUpperCase() + v.slice(1));
      group.append(b);
    }
    group.addEventListener('click', (e) => {
      const pick = e.target.closest('.segment')?.dataset.v;
      if (!pick) return;
      const rates = parse(el('structures-input').value);
      if (pick === 'none') rates.delete(name);
      else rates.set(name, AMOUNTS[pick]);
      write('structures-input', text(rates));
      showStructures();
    });
    row.append(title, group);
    note.before(row);
  }
}

function showStructures() {
  const rates = parse(el('structures-input').value);
  const on = names().some((k) => rates.has(k));
  el('structures-toggle').checked = on;
  el('place-kinds').hidden = !on;
  for (const kind of names()) {
    const rate = rates.get(kind) || 0;
    press(el(`structure-${kind}-group`), Object.keys(AMOUNTS).find((k) => AMOUNTS[k] === rate) || '');
  }
  el('structures-caves-note').hidden = el('caves-toggle').checked;
  const left = files ? [] : structureKinds.filter((k) => k.needsFiles && rates.has(k.name)).map((k) => label(k.name));
  const note = el('structures-files-note');
  note.hidden = left.length === 0;
  note.textContent = t('structures_no_files', "Minecraft's files were not found on this computer, so these are left out: {list}.", { list: left.join(', ') });
}

function showStrongholds() {
  const [mode, count] = (el('strongholds-input').value || 'off').split(':');
  el('stronghold-mode-select').value = mode;
  const counted = mode === 'largest' || mode === 'random';
  const box = el('stronghold-count-input');
  box.hidden = !counted;
  if (counted && document.activeElement !== box) box.value = count;
  el('stronghold-places-input').hidden = mode !== 'list';
}

function writeStrongholds() {
  const mode = el('stronghold-mode-select').value;
  const count = Math.min(100, Math.max(1, Math.round(Number(el('stronghold-count-input').value)) || 10));
  write('strongholds-input', mode === 'largest' || mode === 'random' ? `${mode}:${count}` : mode);
  showStrongholds();
}

const boxes = () => [...el('village-places-group').querySelectorAll('input')];

export function initPlaces(invoke) {
  const section = el('settings-section-places');
  if (!section) return;
  el('structures-toggle').addEventListener('input', (e) => {
    write('structures-input', e.target.checked ? text(parse('all')) : '');
    showStructures();
  });
  // On input: the page redraws these views on that event, before change arrives.
  el('stronghold-mode-select').addEventListener('input', writeStrongholds);
  el('stronghold-count-input').addEventListener('change', writeStrongholds);
  el('village-places-group').addEventListener('input', (e) => {
    // The last one stays ticked: no place at all is what Villages off is for.
    if (!boxes().some((b) => b.checked)) e.target.checked = true;
    write('village-places-input', boxes().filter((b) => b.checked).map((b) => b.value).join(','));
  });

  const more = el('places-more');
  const button = el('places-more-button');
  const setOpen = (open) => {
    more.hidden = !open;
    button.setAttribute('aria-expanded', String(open));
  };
  button.addEventListener('click', () => setOpen(more.hidden));
  const reset = el('places-reset');
  reset.addEventListener('click', () => {
    section.querySelectorAll('.settings-row.is-modified .setting-revert').forEach((b) => b.click());
    button.focus();
  });

  let changedInside = false;
  const show = () => {
    showStructures();
    showStrongholds();
    const picked = el('village-places-input').value.split(',');
    for (const b of boxes()) b.checked = picked.includes(b.value);
    section.querySelectorAll('input[data-unit]').forEach((s) => { s.nextElementSibling.textContent = `${s.value}${s.dataset.unit}`; });
    const inside = !!more.querySelector('.settings-row.is-modified');
    if (inside && !changedInside) setOpen(true);
    changedInside = inside;
    reset.hidden = !section.querySelector('.settings-row.is-modified');
  };
  document.addEventListener(SETTINGS_REFRESHED_EVENT, show);
  // Caves changes what the structure rows say, and it is another section's switch.
  el('caves-toggle').addEventListener('change', showStructures);
  show();
  invoke('gui_structure_kinds').then((found) => {
    if (!found) return;
    structureKinds.push(...found.kinds);
    files = found.files;
    buildKinds();
    show();
  });
}
