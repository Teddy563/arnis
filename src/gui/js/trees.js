// The Trees & Rocks section: what its views show and write. The values live in plain inputs
// that settings-store.js keeps and meld-features.js sends; nothing here is stored.

import { SETTINGS_REFRESHED_EVENT } from './settings-layout.js';
import { t } from './meld-features.js';

const el = (id) => document.getElementById(id);

export const MIXES = {
  reality: '',
  conifer: 'spruce=90,birch=10',
  broadleaf: 'oak=55,birch=25,darkoak=20',
  jungle: 'jungle=80,palm=20',
  cherry: 'cherry=85,birch=15',
};
const KINDS = [['local', 'Local trees'], ['oak', 'Oak'], ['birch', 'Birch'], ['spruce', 'Spruce'], ['jungle', 'Jungle'],
  ['acacia', 'Acacia'], ['darkoak', 'Dark oak'], ['mangrove', 'Mangrove'], ['cherry', 'Cherry'], ['paleoak', 'Pale oak'],
  ['azalea', 'Azalea'], ['palm', 'Palm']];
// None is the switch off; the others are the switch on with this share of chunks.
const AMOUNTS = {
  rocks: { toggle: 'meld-rocks-toggle', input: 'meld-rock-density-input', few: '0.01', normal: '0.02', many: '0.06' },
  bushes: { toggle: 'meld-bushes-toggle', input: 'meld-bush-density-input', few: '0.02', normal: '0.05', many: '0.15' },
};

// Writes a value as the user would, so it is saved and the rows are refreshed.
export function write(id, v) {
  const box = el(id);
  const prop = box.type === 'checkbox' ? 'checked' : 'value';
  if (box[prop] === v) return;
  box[prop] = v;
  box.dispatchEvent(new Event('input', { bubbles: true }));
  box.dispatchEvent(new Event('change', { bubbles: true }));
}

export const press = (group, value) => group.querySelectorAll('.segment').forEach((s) => {
  s.classList.toggle('active', s.dataset.v === value);
  s.setAttribute('aria-pressed', String(s.dataset.v === value));
});

// "oak=3,birch=1:80:20" (share:height:big) as a Map, known kinds only.
export function parseMix(text) {
  const mix = new Map();
  for (const part of String(text).split(',')) {
    const [name, value] = part.split('=');
    const [share, height, big] = (value || '').split(':');
    if (KINDS.some((k) => k[0] === name) && /^\d{1,4}$/.test(share || '')) {
      mix.set(name, { share: Number(share), height: Number(height) || 100, big: big ? Number(big) : null });
    }
  }
  return mix;
}
export function mixText(mix) {
  return [...mix].map(([name, k]) => {
    if (k.big !== null) return `${name}=${k.share}:${k.height}:${k.big}`;
    return k.height === 100 ? `${name}=${k.share}` : `${name}=${k.share}:${k.height}`;
  }).join(',');
}

// Own stays picked while its rows happen to match a ready mix.
let own = false;
const open = new Set();

// As in reality has no text: it shows as local trees alone.
const shownMix = () => parseMix(el('tree-mix-input').value || 'local=100');

function showMix() {
  const value = el('tree-mix-input').value;
  const preset = Object.keys(MIXES).find((k) => MIXES[k] === value);
  if (!preset) own = true;
  press(el('tree-mix-group'), own ? 'own' : preset);
  const mix = shownMix();
  const rows = el('tree-mix-rows');
  const names = [...mix.keys()].join();
  if (rows.dataset.kinds !== names) {
    rows.dataset.kinds = names;
    rows.replaceChildren(...[...mix.keys()].map(mixRow));
  }
  for (const row of rows.children) {
    const k = mix.get(row.dataset.kind);
    const set = (field, v, text) => {
      row.querySelector(`[data-field="${field}"]`).value = v;
      const out = row.querySelector(`output[data-for="${field}"]`);
      if (out) out.textContent = text;
    };
    set('share', k.share, k.share);
    set('height', k.height, `${k.height}%`);
    set('big', k.big ?? '');
    const isOpen = open.has(row.dataset.kind);
    row.querySelector('.tree-mix-settings').hidden = !isOpen;
    const more = row.querySelector('.tree-mix-more');
    more.setAttribute('aria-expanded', String(isOpen));
    more.classList.toggle('is-set', k.height !== 100 || k.big !== null);
  }
  const add = el('tree-mix-add');
  const options = [['', t('tree_mix_add', 'Add a kind')], ...KINDS.filter((k) => !mix.has(k[0])).map(([k, name]) => [k, t(`tree_kind_${k}`, name)])];
  // Only when they differ: rebuilding on the list's own input event would drop the pick.
  if (add.dataset.options !== options.join()) {
    add.dataset.options = options.join();
    add.replaceChildren(...options.map(([value, text]) => new Option(text, value)));
  }
}

function make(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
}

function text(key, fallback) {
  const span = make('span', { textContent: t(key, fallback) });
  span.dataset.localize = key;
  return span;
}

function range(kind, field, label, min, max) {
  const slider = make('input', { type: 'range', min, max, step: '5' });
  slider.dataset.field = field;
  slider.setAttribute('aria-label', label);
  slider.addEventListener('input', () => setKind(kind, { [field]: Number(slider.value) }));
  return slider;
}

const output = (field) => {
  const out = make('output');
  out.dataset.for = field;
  return out;
};

function mixRow(kind) {
  const name = KINDS.find((k) => k[0] === kind)[1];
  const label = text(`tree_kind_${kind}`, name);
  const said = label.textContent;
  const share = range(kind, 'share', said, '0', '100');
  const more = make('button', { type: 'button', className: 'tree-mix-more', textContent: '⚙' });
  more.title = t('tree_kind_settings', 'Height and big trees');
  more.setAttribute('aria-label', `${more.title}: ${said}`);
  const remove = make('button', { type: 'button', className: 'tree-mix-remove', textContent: '×' });
  remove.setAttribute('aria-label', `${t('tree_mix_remove', 'Remove')}: ${said}`);
  const big = make('select', { className: 'settings-select' },
    new Option(t('tree_kind_big_all', 'Same as all'), ''),
    ...[0, 5, 10, 15, 20, 25, 30, 35, 40, 45, 50].map((v) => new Option(`${v}%`, v)));
  big.dataset.field = 'big';
  big.setAttribute('aria-label', `${t('big_trees', 'Extra big trees')}: ${said}`);
  // On input, as the other views: the page redraws them on that event.
  big.addEventListener('input', () => setKind(kind, { big: big.value === '' ? null : Number(big.value) }));
  const settings = make('div', { className: 'tree-mix-settings' },
    text('tree_height', 'Tree height'), range(kind, 'height', `${t('tree_height', 'Tree height')}: ${said}`, '50', '200'), output('height'),
    text('big_trees', 'Extra big trees'), big);
  more.addEventListener('click', () => {
    if (!open.delete(kind)) open.add(kind);
    showMix();
  });
  remove.addEventListener('click', () => {
    removeKind(kind);
    el('tree-mix-add').focus();
  });
  const row = make('div', { className: 'tree-mix-row' }, label, share, output('share'), more, remove, settings);
  row.dataset.kind = kind;
  return row;
}

// Any change makes the mix the user's own. A mix needs a share above 0: the last one stays at 5.
function writeMix(mix) {
  if (![...mix.values()].some((k) => k.share > 0)) {
    if (!mix.size) mix.set('local', { share: 5, height: 100, big: null });
    else mix.values().next().value.share = 5;
  }
  own = true;
  write('tree-mix-input', mixText(mix));
  showMix();
}

function setKind(kind, change) {
  const mix = shownMix();
  mix.set(kind, { share: 50, height: 100, big: null, ...mix.get(kind), ...change });
  writeMix(mix);
}

function removeKind(kind) {
  const mix = shownMix();
  mix.delete(kind);
  open.delete(kind);
  writeMix(mix);
}

function showAmounts() {
  for (const [name, a] of Object.entries(AMOUNTS)) {
    const value = Number(el(a.input).value);
    const picked = !el(a.toggle).checked ? 'none' : ['few', 'normal', 'many'].find((k) => Number(a[k]) === value) || '';
    press(el(`${name}-amount-group`), picked);
    el(`${name}-amount-group-own`).hidden = picked !== '';
  }
}

function showRange() {
  const [lo, hi] = el('tree-height-range-input').value.split('-');
  for (const [id, v] of [['tree-height-min-input', lo], ['tree-height-max-input', hi]]) {
    if (document.activeElement !== el(id)) el(id).value = v || '';
  }
}

function writeRange() {
  const read = (id) => (el(id).value === '' ? null : Math.min(82, Math.max(2, Math.round(Number(el(id).value)))));
  const lo = read('tree-height-min-input');
  const hi = read('tree-height-max-input');
  const range = lo === null && hi === null ? '' : [lo ?? 2, hi ?? 82].sort((a, b) => a - b).join('-');
  write('tree-height-range-input', range);
}

// A list of stones from a settings file or the command line gets its own entry.
function showStone() {
  const value = el('rock-stone-input').value || 'classic';
  const select = el('rock-stone-select');
  select.querySelector('[data-list]')?.remove();
  if (![...select.options].some((o) => o.value === value)) {
    const name = (v) => select.querySelector(`option[value="${v}"]`)?.textContent || v;
    const option = new Option(value.split(',').map(name).join(', '), value);
    option.dataset.list = '';
    select.add(option);
  }
  select.value = value;
}

const placeBoxes = () => [...el('rock-places-group').querySelectorAll('input')];
function showPlaces() {
  const picked = el('rock-places-input').value.split(',');
  for (const box of placeBoxes()) box.checked = picked.includes(box.value);
}

export function initTrees() {
  const section = el('settings-section-trees');
  if (!section) return;
  el('tree-mix-group').addEventListener('click', (e) => {
    const pick = e.target.closest('.segment')?.dataset.v;
    if (!pick) return;
    own = pick === 'own';
    if (own && !el('tree-mix-input').value) write('tree-mix-input', 'local=100');
    else if (!own) {
      open.clear();
      write('tree-mix-input', MIXES[pick]);
    }
    showMix();
  });
  el('tree-mix-add').addEventListener('change', (e) => {
    const kind = e.target.value;
    if (!kind) return;
    setKind(kind, { share: 50 });
    el('tree-mix-rows').querySelector(`[data-kind="${kind}"] input`)?.focus();
  });
  for (const [name, a] of Object.entries(AMOUNTS)) {
    el(`${name}-amount-group`).addEventListener('click', (e) => {
      const pick = e.target.closest('.segment')?.dataset.v;
      if (!pick) return;
      write(a.toggle, pick !== 'none');
      if (pick !== 'none') write(a.input, a[pick]);
      showAmounts();
    });
  }
  // On input: the page redraws these views on that event, before change arrives.
  el('rock-stone-select').addEventListener('input', (e) => write('rock-stone-input', e.target.value));
  el('rock-places-group').addEventListener('input', (e) => {
    // The last one stays ticked: no place at all is what Rocks: None is for.
    if (!placeBoxes().some((b) => b.checked)) e.target.checked = true;
    write('rock-places-input', placeBoxes().filter((b) => b.checked).map((b) => b.value).join(','));
    showPlaces();
  });
  el('tree-height-min-input').addEventListener('change', writeRange);
  el('tree-height-max-input').addEventListener('change', writeRange);

  const more = el('trees-more');
  const button = el('trees-more-button');
  const setOpen = (open) => {
    more.hidden = !open;
    button.setAttribute('aria-expanded', String(open));
  };
  button.addEventListener('click', () => setOpen(more.hidden));

  const reset = el('trees-reset');
  reset.addEventListener('click', () => {
    own = false;
    open.clear();
    section.querySelectorAll('.settings-row.is-modified .setting-revert').forEach((b) => b.click());
    el('trees-more-button').focus();
  });

  // The two densities are also what Few and Many set, so they alone do not open More.
  const views = ['meld-rock-density-input', 'meld-bush-density-input'];
  let changedInside = false;
  const show = () => {
    showMix();
    showAmounts();
    showRange();
    showStone();
    showPlaces();
    section.querySelectorAll('input[data-unit]').forEach((s) => { s.nextElementSibling.textContent = `${s.value}${s.dataset.unit}`; });
    const inside = [...more.querySelectorAll('.settings-row.is-modified')].some((r) => !views.some((id) => r.querySelector(`#${id}`)));
    if (inside && !changedInside) setOpen(true);
    changedInside = inside;
    reset.hidden = !section.querySelector('.settings-row.is-modified');
  };
  document.addEventListener(SETTINGS_REFRESHED_EVENT, show);
  show();
}
