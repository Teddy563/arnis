// Run: node tests/gui/settings-file.mjs
// Controls go to a settings file's flags and back, and every Advanced control the window
// restores is a flag the backend accepts.
import assert from 'node:assert';
import fs from 'node:fs';

const read = (p) => fs.readFileSync(new URL(p, import.meta.url), 'utf8');
const gui = read('../../src/gui.rs');
const windowFlags = gui.slice(gui.indexOf('const WINDOW_FLAGS'), gui.indexOf('\n];', gui.indexOf('const WINDOW_FLAGS')));
const js = read('../../src/gui/js/meld-features.js');
const meld = js.slice(js.indexOf('const MELD_CONTROLS'), js.indexOf('\n];', js.indexOf('const MELD_CONTROLS')));
for (const [, flag] of meld.matchAll(/\['--([\w-]+)'/g)) assert.ok(windowFlags.includes(`"${flag}"`), `--${flag} is not a window flag`);

// The page's controls, from index.html's own defaults.
const html = read('../../src/gui/index.html');
const state = new Map();
const groups = new Map();
const attrOf = (name) => name.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);
function control(id) {
  if (!state.has(id)) {
    const tag = html.match(new RegExp(`<(input|select)[^>]* id="${id}"[^>]*>`));
    if (!tag) return null;
    let value = (tag[0].match(/ value="([^"]*)"/) || [])[1] ?? '';
    if (tag[1] === 'select') {
      const block = html.slice(tag.index, html.indexOf('</select>', tag.index));
      value = (block.match(/<option value="([^"]*)" selected/) || block.match(/<option value="([^"]*)"/) || [, ''])[1];
    }
    state.set(id, { value, checked: /\bchecked\b/.test(tag[0]), dispatchEvent() {} });
  }
  return state.get(id);
}
function segments(id) {
  if (!groups.has(id)) {
    const start = html.indexOf(`id="${id}"`);
    const block = start < 0 ? '' : html.slice(start, html.indexOf('</div>\n                  </div>', start));
    const list = [...block.matchAll(/<button[^>]*class="segment( active)?"[^>]*>/g)].map((m) => {
      const dataset = {};
      for (const [, k, v] of m[0].matchAll(/ data-([\w-]+)="([^"]*)"/g)) dataset[k.replace(/-(\w)/g, (_, c) => c.toUpperCase())] = v;
      const seg = { dataset, active: !!m[1], disabled: false, click() { if (this.disabled) return; list.forEach((s) => { s.active = false; }); this.active = true; } };
      return seg;
    });
    groups.set(id, list);
  }
  return groups.get(id);
}
globalThis.window = {};
globalThis.document = {
  getElementById: control,
  querySelector: (sel) => segments(sel.match(/^#([\w-]+) /)[1]).find((s) => s.active) ?? null,
  querySelectorAll: (sel) => segments(sel.match(/^#([\w-]+) /)[1]),
};
const { controlFlags, applyFlags, loadControls, restoreControls, snapshotControls } = await import('../../src/gui/js/meld-features.js');
const world = [...js.slice(js.indexOf('const LOOK_CONTROLS'), js.indexOf('const FLAG_CONTROLS')).matchAll(/\['(--[\w-]+)'/g)].map((m) => m[1]);

// The defaults: only what differs from the command line's own defaults.
const start = controlFlags();
const before = snapshotControls();
const file = ['--winter=true', '--caves', '--flood-level=3', '--max-tree-size=medium', '--gamemode=survival', '--world-time=0', '--rocks=false', '--interior=true'];
const undo = loadControls(file, world);
assert.deepStrictEqual(controlFlags().sort(), [...file].sort(), 'save, load and save again give the same flags');
assert.strictEqual(control('world-time-slider').value, '360', '6:00 on the slider');
restoreControls(undo);
assert.deepStrictEqual(snapshotControls(), before, 'Undo puts every control back');
assert.deepStrictEqual(controlFlags(), start);

// A file with an Advanced setting turns Advanced features on, and it takes effect.
loadControls(['--road-detail=clean'], [...world, '--road-detail']);
assert.ok(control('advanced-meld-features-toggle').checked);
assert.ok(controlFlags().includes('--road-detail=clean'));

// An older job (no regular settings kept) leaves them as they are.
applyFlags([]);
control('winter-toggle').checked = true;
applyFlags(['--one-world-workers=2']);
assert.ok(control('winter-toggle').checked, 'an older job does not reset Winter');
applyFlags(['--one-world-workers=2', '--winter=false']);
assert.ok(!control('winter-toggle').checked);
console.log('settings-file: ok');
