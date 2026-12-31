// A finished world, in all three cards: "Done!" and its name, the big button opens the folder
// with the world, Start shrinks to a repeat button beside it. A change of area, world kind or
// world setting brings the big Start back. A failed run keeps Start big and says "Try again".
// A phone opens a folder only where the app can (Android); elsewhere the line says where it is.
(function () {
  'use strict';
  const t = (key, english) => window.localization?.[key] || english;
  const invoke = (cmd, args) => window.__TAURI__.core.invoke(cmd, args);
  const make = (tag, className, textContent = '') => Object.assign(document.createElement(tag), { className, textContent });
  const button = (className, textContent, onclick) => Object.assign(make('button', className, textContent), { type: 'button', onclick });

  const parent = (path) => path.replace(/[\\/]+$/, '').replace(/[\\/][^\\/]*$/, '');
  const last = (path) => path.replace(/[\\/]+$/, '').split(/[\\/]/).pop();
  const real = () => document.querySelector('.controls-top');
  const cards = () => [real(), document.getElementById('mini-card'), document.getElementById('infinite-card')].filter(Boolean);
  const progressOf = (root) => (root === real() ? document.querySelector('.controls-content > .progress-section') : root.querySelector('.progress-row'));
  const startOf = (root) => root.querySelector('.button-block-row .start-button');
  const label = (start, text) => { (start.querySelector('span') || start).textContent = text; };
  const shown = new Map(); // card -> how to take its finished state away

  /** On a phone: where a world is, and what to do with it. */
  const savedOnPhone = (path, bedrock) => {
    const where = /[\\/]Download[\\/]Arnis[\\/]/.test(path) ? t('done_saved_downloads', 'Saved in Downloads, in the folder Arnis.') : parent(path);
    return `${where} ${bedrock ? t('done_import', 'Open it in your Files app and Minecraft imports it.') : t('done_java_phone', 'Copy the folder to a computer with Java Edition.')}`;
  };

  function gone(root) {
    for (const card of root ? [root] : cards()) shown.get(card)?.();
  }

  /** root: the card; path: the world's folder or its .mcworld. */
  async function show(root, { path, name = last(path), bedrock, onGone }) {
    gone(root);
    const row = root.querySelector('.button-block-row');
    const start = startOf(root);
    const progress = progressOf(root);
    const hint = make('p', 'done-hint');
    const title = make('p', 'done-title');
    title.append(make('strong', '', t('done_title', 'Done!')), ` ${name}`);
    const line = make('div', 'done-line');
    line.setAttribute('role', 'status');
    line.append(title, hint);
    // takes the progress bar's room, so the card does not jump
    line.style.minHeight = `${progress?.offsetHeight || 0}px`;
    const added = [line];
    root.querySelector('.button-block').before(line);
    progress?.classList.add('done-hidden');
    const mine = () => {
      shown.delete(root);
      added.forEach((node) => node.remove());
      progress?.classList.remove('done-hidden');
      row.classList.remove('is-done');
      start.removeAttribute('aria-label');
      start.removeAttribute('title');
      onGone?.();
    };
    shown.set(root, mine);

    const phone = !!window.arnisPhone?.on;
    if (phone) hint.textContent = savedOnPhone(path, bedrock);
    // The run's warnings leave with the progress bar; this one still matters when playing.
    if (root === real() && !bedrock && document.querySelector('#meld-region-format-group .segment.active')?.dataset.v === 'blinear') {
      hint.textContent = t('run_warning_blinear', "B_Linear: Normal Minecraft can't open it in singleplayer.");
    }
    let open = null;
    if (!phone) open = () => invoke('gui_reveal_world', { path });
    else if (window.ArnisAndroid?.openFolder && /[\\/]Download[\\/]/.test(path)) {
      open = async () => { if (!window.ArnisAndroid.openFolder()) throw savedOnPhone(path, bedrock); };
    }
    // Android: hand the .mcworld to Minecraft, or share it.
    if (phone && bedrock && window.ArnisAndroid?.share) {
      for (const [how, text] of [['share', t('done_share', 'Share')], ['open', t('done_open_minecraft', 'Open in Minecraft')]]) {
        const act = () => { if (!window.ArnisAndroid[how](path)) hint.textContent = savedOnPhone(path, bedrock); };
        const extra = button('done-play', text, act);
        added.push(extra);
        root.querySelector('.button-block').after(extra);
      }
    }
    if (!open) return;
    const big = button('done-open', t('done_open_folder', 'Open folder'), () => Promise.resolve(open()).catch((e) => { hint.textContent = String(e); }));
    added.push(big);
    row.prepend(big);
    row.classList.add('is-done');
    start.setAttribute('aria-label', t('done_again', 'Generate again'));
    start.title = start.getAttribute('aria-label');
    if (phone || !bedrock) return;
    const kind = await invoke('gui_mini_open', { bedrock, path, check: true }).catch(() => 'folder');
    if (shown.get(root) !== mine) return;
    if (kind === 'import') {
      // the system knows .mcworld files (Windows)
      const play = button('done-play', t('done_open_minecraft', 'Open in Minecraft'), () => invoke('gui_mini_open', { bedrock, path, check: false }).catch((e) => { hint.textContent = String(e); }));
      added.push(play);
      root.querySelector('.button-block').after(play);
    } else {
      hint.textContent = t('done_bedrock_computer', 'Open the file on a phone, a tablet or Windows and Minecraft imports it.');
    }
  }

  function failed(root) {
    gone(root);
    const start = startOf(root);
    label(start, t('done_try_again', 'Try again'));
    shown.set(root, () => { shown.delete(root); label(start, t('start_generation', 'Start Generation')); });
  }

  window.arnisDone = { show, gone, failed };
  window.addEventListener('arnis:world-done', (e) => { if (e.detail.path) show(real(), { path: e.detail.path, bedrock: e.detail.format === 'bedrock' }); });
  window.addEventListener('arnis:world-failed', () => failed(real()));
  window.addEventListener('arnis:world-gone', () => gone(real()));
  // a setting that changes the world (not the app's own: language, folders, about)
  document.addEventListener('change', (e) => {
    if (e.target.closest?.('#settings-modal') && !e.target.closest('#settings-section-application, #settings-section-about')) gone();
  }, true);
  document.addEventListener('click', (e) => { if (e.target.closest?.('.format-toggle-btn')) gone(); }, true);
  document.addEventListener('DOMContentLoaded', () => {
    // another world kind (Real, Mini, Infinite)
    const kind = () => ['mini-on', 'infinite-on'].filter((c) => document.body.classList.contains(c)).join();
    let was = kind();
    new MutationObserver(() => { if (kind() !== was) { was = kind(); gone(); } }).observe(document.body, { attributes: true, attributeFilter: ['class'] });
  });
})();
