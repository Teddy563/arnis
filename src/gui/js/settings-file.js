// Settings > Application > Settings File: saves the world settings to a file and puts a
// loaded file back into the controls, with Undo.

import { controlFlags, loadControls, restoreControls, snapshotControls, t } from './meld-features.js';

const el = (id) => document.getElementById(id);
// Entries of the last loaded file that this version does not know, saved again as they were.
const KEPT = 'arnis-settings-file-kept';

export function initSettingsFile(invoke) {
  const status = el('settings-file-status');
  const undo = el('settings-file-undo');
  let before = null;
  const say = (text, canUndo = false) => {
    status.textContent = text;
    undo.hidden = !canUndo;
  };
  const changedSince = (snapshot) =>
    snapshotControls().filter(([, , v], i) => v !== snapshot[i][2]).length;

  el('settings-file-save').addEventListener('click', async () => {
    try {
      const name = await invoke('gui_save_settings_file', { flags: controlFlags(), kept: JSON.parse(localStorage.getItem(KEPT) || '{}') });
      if (name === null) return;
      const ownFolder = el('meld-tree-pack-dir-input')?.value;
      say([
        t('settings_file_saved', 'Saved {name}.', { name }),
        ownFolder ? t('settings_file_no_folder', 'Your own tree folder is not included.') : '',
      ].join(' ').trim());
    } catch (e) {
      say(String(e));
    }
  });

  el('settings-file-load').addEventListener('click', async () => {
    try {
      const file = await invoke('gui_open_settings_file');
      if (!file) return;
      before = loadControls(file.flags, file.world_flags);
      localStorage.setItem(KEPT, JSON.stringify(file.kept || {}));
      const lines = [t('settings_file_loaded', 'Loaded {name}. Settings changed: {n}.', { name: file.name, n: changedSince(before) })];
      if (file.unknown.length) {
        lines.push(t('settings_file_skipped', 'Skipped, not known to this version: {list}', { list: file.unknown.join(', ') }));
      }
      say(lines.join(' '), true);
    } catch (e) {
      say(String(e));
    }
  });

  undo.addEventListener('click', () => {
    restoreControls(before);
    say('');
    el('settings-file-load').focus();
  });
}
