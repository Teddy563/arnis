// The frame's page: loads the bundled generator, starts the view, and hands it to the map page (button.js).
import { generator, startView } from './view.js';
import { speed } from './estimate.js';

const q = new URLSearchParams(location.search), host = window.parent;
async function main() {
  const gen = await generator();
  const view = await startView({ canvas: document.querySelector('canvas'), lat: +q.get('lat'), lon: +q.get('lon'), gen });
  window.__preview = view;
  addEventListener('pagehide', () => view.close());
  addEventListener('contextmenu', (e) => e.preventDefault());   // a see-through picture: the web view's own menu has nothing to do here
  host.preview3d?.ready(view);
  // the speed test (once per generator version, stored for the card's time) waits until the land is up: it takes a core
  const wait = setInterval(() => { if (view.built() < view.tiles().length / 2) return; clearInterval(wait); speed(gen).catch((err) => console.warn('speed test:', err)); }, 2000);
}
main().catch((err) => { console.error(err); host.preview3d?.failed(`${err?.message || err}`); });
