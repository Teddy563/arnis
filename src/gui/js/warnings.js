// What a run leaves out (the generator's `warning` records), listed under the progress bar.

import { t } from './meld-features.js';

const SHOWN = 5;
const seen = new Set();

// The generator speaks English. Known messages are said in the window's language; any other
// is shown as it is, without its command line hint.
function say(message) {
  let m = message.match(/^(.+?)s need files from Minecraft\./);
  if (m) {
    const kind = t(`structure_${m[1].toLowerCase().replaceAll(' ', '')}`, `${m[1]}s`);
    return t('run_warning_no_files', "{kind}: left out, Minecraft's files were not found.", { kind });
  }
  m = message.match(/^No stronghold in tile (-?\d+),(-?\d+): (.+)$/);
  if (m) {
    const where = { x: m[1], z: m[2] };
    return m[3].includes('deep') || m[3].includes('low')
      ? t('run_warning_stronghold_deep', 'No stronghold in region {x}, {z}: the ground is not deep enough.', where)
      : t('run_warning_stronghold_room', 'No stronghold in region {x}, {z}: no free room.', where);
  }
  return message.replace(/\s*\(--[^)]*\)/g, '');
}

function draw() {
  const list = document.getElementById('run-warnings');
  if (!list) return;
  const lines = [...seen].slice(0, SHOWN).map(say);
  if (seen.size > SHOWN) lines.push(`+${seen.size - SHOWN}`);
  list.replaceChildren(...lines.map((line) => Object.assign(document.createElement('li'), { textContent: line })));
  list.hidden = seen.size === 0;
}

// Every piece of a job repeats its warnings: each is listed once.
export function addWarning(message) {
  seen.add(String(message));
  draw();
}

// The window has no village table, which a One World needs for villages.
export function warnNoVillageTable() {
  addWarning(t('run_warning_village_table', 'Villages are left out: a One World needs a village table, and the window cannot give one.'));
}

export function clearWarnings() {
  seen.clear();
  draw();
}
