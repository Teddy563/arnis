// The list of what a run leaves out: translated, once each, short, and English without texts.
import assert from 'node:assert';

const list = { children: [], hidden: true, replaceChildren(...c) { this.children = c; } };
globalThis.window = {};
globalThis.document = { getElementById: (id) => (id === 'run-warnings' ? list : null), createElement: () => ({}) };
const { addWarning, clearWarnings } = await import('../../src/gui/js/warnings.js');
const lines = () => list.children.map((li) => li.textContent);

const files = 'Trial chambers need files from Minecraft. Choose your Minecraft folder (--structure-data).';
addWarning(files);
addWarning(files);
addWarning('No stronghold in tile 3,-4: no layout is low enough');
addWarning('Something new (--a-flag).');
assert.deepStrictEqual(lines(), [
  "Trial chambers: left out, Minecraft's files were not found.",
  'No stronghold in region 3, -4: the ground is not deep enough.',
  'Something new.',
]);
assert.strictEqual(list.hidden, false);

window.localization = { structure_trialchamber: 'Prüfungskammern', run_warning_no_files: '{kind}: fehlt.', run_warning_stronghold_room: 'Kein Platz {x} {z}' };
clearWarnings();
assert.strictEqual(list.hidden, true);
addWarning(files);
addWarning('No stronghold in tile 1,2: no free place');
assert.deepStrictEqual(lines(), ['Prüfungskammern: fehlt.', 'Kein Platz 1 2']);

for (let i = 0; i < 9; i++) addWarning(`other ${i}`);
assert.strictEqual(lines().length, 6);
assert.strictEqual(lines()[5], '+6');
console.log('warnings ok');
