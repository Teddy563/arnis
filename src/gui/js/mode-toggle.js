// Real Earth, Mini Earth or Arnis Infinite: one toggle at the head of the tool column, in place
// of a switch per feature. It starts on Real Earth every time. Infinite is offered once its
// script gives window.arnisInfinite.enter() and leave().
(function () {
  'use strict';
  const svg = (paths) => `<svg viewBox="0 0 24 24" aria-hidden="true">${paths}</svg>`;
  const MODES = [
    { id: 'real', icon: svg('<path d="M3 6.5 9 4l6 2.5L21 4v13.5L15 20l-6-2.5L3 20ZM9 4v13.5M15 6.5V20"/>') },
    { id: 'mini', icon: svg('<path d="M12 2.8 20 7.4v9.2L12 21.2 4 16.6V7.4Z"/><path d="M4 7.4 12 12l8-4.6M12 12v9.2"/><path d="M7 11.4l2.5 1.5v2.6M14.5 14.6l3-1.7"/>') },
    { id: 'infinite', icon: svg('<path d="M3 21V10h5v11M9.5 21V4h5.5v17M16.5 21v-8H21v8M2 21h20"/><path d="M11.5 8h1.5M11.5 12h1.5M11.5 16h1.5"/>') },
  ];
  const words = () => {
    const t = (key, english) => window.localization?.[key] || english;
    return {
      label: t('celestial_body', 'World'),
      more: t('map_mode_more', 'More soon'),
      real: 'Real',
      mini: 'Mini',
      infinite: 'Infinite',
    };
  };
  let mode = 'real';
  let locked = false;
  let stretch = null;
  let button = null;
  const offered = () => MODES.filter((m) => m.id !== 'infinite' || window.arnisInfinite?.enter);

  const enter = { mini: () => window.arnisWorld.mini(true), infinite: () => window.arnisInfinite.enter() };
  const leave = {
    // A 3D preview left open would keep drawing behind the other maps.
    real: () => document.querySelector('.map-container').contentWindow?.preview3d?.off(),
    mini: () => window.arnisWorld.mini(false),
    infinite: () => window.arnisInfinite.leave(),
  };
  function go(id) {
    if (id === mode || locked) return;
    leave[mode]();
    mode = id;
    enter[mode]?.();
    stretch?.render();
    named();
    window.arnisPhone?.layout();
  }

  const named = () => { document.getElementById('mode-toggle').dataset.label = `${words().label}: ${words()[mode]}`; };

  window.arnisMode = {
    get current() { return mode; },
    go,
    /** The language changed. */
    relabel() {
      stretch?.render();
      if (button) named();
    },
    /** A run is on its way: the mode stays. */
    lock(on) {
      locked = on;
      if (button) button.disabled = on;
      if (on) stretch?.close();
    },
  };

  document.addEventListener('DOMContentLoaded', () => {
    const host = document.createElement('div');
    host.id = 'mode-toggle';
    button = document.createElement('button');
    button.type = 'button';
    host.append(button);
    document.body.append(host);
    named();
    const seen = 'arnis-world-toggle-seen';
    document.documentElement.classList.toggle('phone-toggle-new', !localStorage.getItem(seen));
    stretch = window.arnisStretch({
      trigger: button,
      words,
      choices: offered(),
      current: () => mode,
      choose: go,
      blocked: () => locked,
      onToggle(open) {
        if (!open) return;
        document.documentElement.classList.remove('phone-toggle-new');
        localStorage.setItem(seen, '1');
      },
    });
    window.arnisPhone?.layout();
  });
})();
