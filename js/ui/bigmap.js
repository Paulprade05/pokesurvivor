/* ============ bigmap.js — el mapa grande, a pantalla completa (1.5, bloque V, 08-12-2026) ============
 * El dueño: «mejora el mapa, quiero poder hacer zoom y moverme entre él, que lo pueda ver en pantalla grande y que sea más
 * detallado en esa vista y que pueda acceder con una tecla rápida al mapa grande».
 *
 * Una capa encima de todo (no es una .scr: el mando y el teclado los lleva ella mientras se ve). Dibuja con
 * G.Explore.drawView (lo descubierto casilla a casilla, con los colores del bioma) y una vista propia { cx, cy, s }.
 *   Abrir:   M (o el botón «Mapa» del mando, Y de serie) jugando: se para la partida (en grupo sigue, como la pausa).
 *            En la pausa, M o el botón «Pantalla grande» de su página «Mapa».
 *   Zoom:    rueda (hacia el ratón), pellizco, + / − (o Q / E), botones + y −; mando: LT / RT o el stick derecho.
 *   Moverse: arrastrar (ratón o dedo), WASD o flechas; mando: stick izquierdo o cruceta.
 *   Centrar: C o Espacio, botón ⌖; mando: A.
 *   Lugares: pasar el ratón o tocar uno lo enseña en el panel; Tab (mando: X) enseña o esconde el panel.
 *   Cerrar:  M, Esc o ✕; mando: B, Start o el botón «Mapa». Abierto desde la partida, vuelve a jugar; desde la pausa, a ella.
 * Sólo dibuja mientras se ve (requestAnimationFrame) y los lugares se leen 3 veces por segundo.
 */
G.BigMap = (() => {
  const ZMIN = 1, ZMAX = 8;        // zoom: 1 = el mapa entero cabe en la pantalla
  let root = null, cv = null, ctx = null;
  let open = false, fromGame = false, raf = 0, lastT = 0;
  let cx = 0, cy = 0, zoom = 3, keepZoom = 3, panel = true;
  // (v15-pulir-mando) Abierto mientras andabas: el stick (o las teclas) que ya ibas pulsando no mueve la vista hasta que se
  // suelta y se vuelve a mover. «Si me estoy moviendo y doy al mapa grande, que el joystick no afecte salvo que lo vuelva a mover.»
  let padLock = false, keyLock = false;
  let list = [], listT = 0, hits = [], sel = null, hover = null;
  const ptrs = new Map();           // dedos o ratón pulsados: id -> { x, y }
  let drag = null, pinch = null, moved = 0;

  const $ = id => document.getElementById(id);
  const esc = s => String(s).replace(/[&<>"]/g, c => '&#' + c.charCodeAt(0) + ';');
  const dpr = () => Math.min(2, window.devicePixelRatio || 1);
  const lim = () => G.Explore.lim || G.World.LIM;
  /** Píxeles (del lienzo) por unidad de mundo con el zoom z. */
  const scale = (z = zoom) => Math.min(cv.width, cv.height) / (2 * lim()) * z;

  function build() {
    root = document.createElement('div');
    root.id = 'bigmap';
    root.className = 'bigmap hidden';
    root.setAttribute('role', 'dialog');
    root.innerHTML = `<canvas id="bm-cv"></canvas>
      <header class="bm-top"><b class="bm-title"></b><span class="bm-chip" id="bm-pct"></span><span class="bm-chip" id="bm-biome"></span>
        <span class="bm-chip" id="bm-zoom"></span><span class="bm-sp"></span>
        <button class="bm-btn" id="bm-close" type="button">✕</button></header>
      <aside class="bm-side" id="bm-side"><div id="bm-sel"></div><ul id="bm-key"></ul></aside>
      <div class="bm-tools">
        <button class="bm-btn" type="button" data-z="1">+</button><button class="bm-btn" type="button" data-z="-1">−</button>
        <button class="bm-btn" type="button" id="bm-me">⌖</button><button class="bm-btn" type="button" id="bm-info">☰</button></div>
      <footer class="bm-hint" id="bm-hint"></footer>`;
    document.body.appendChild(root);
    cv = $('bm-cv');
    ctx = cv.getContext('2d');
    $('bm-close').onclick = () => close();
    $('bm-me').onclick = () => center();
    $('bm-info').onclick = () => togglePanel();
    root.querySelectorAll('[data-z]').forEach(b => { b.onclick = () => zoomBy(+b.dataset.z > 0 ? 1.5 : 1 / 1.5); });
    // Ratón y dedos: arrastrar mueve, dos dedos hacen zoom, tocar un lugar lo enseña.
    cv.addEventListener('pointerdown', e => {
      cv.setPointerCapture && cv.setPointerCapture(e.pointerId);
      ptrs.set(e.pointerId, { x: e.clientX, y: e.clientY });
      moved = 0;
      if (ptrs.size === 1) drag = { x: e.clientX, y: e.clientY };
      if (ptrs.size === 2) { const [a, b] = [...ptrs.values()]; pinch = { d: Math.hypot(a.x - b.x, a.y - b.y), z: zoom }; drag = null; }
    });
    cv.addEventListener('pointermove', e => {
      const p = ptrs.get(e.pointerId);
      if (!p) { if (e.pointerType === 'mouse') hover = pick(e.clientX, e.clientY); return; }
      p.x = e.clientX; p.y = e.clientY;
      if (pinch && ptrs.size >= 2) {
        const [a, b] = [...ptrs.values()];
        const d = Math.hypot(a.x - b.x, a.y - b.y);
        if (pinch.d > 10) setZoom(pinch.z * d / pinch.d, (a.x + b.x) / 2, (a.y + b.y) / 2);
        moved += 10;
      } else if (drag) {
        const r = cv.getBoundingClientRect(), k = cv.width / r.width / scale();
        cx -= (e.clientX - drag.x) * k; cy -= (e.clientY - drag.y) * k;
        moved += Math.abs(e.clientX - drag.x) + Math.abs(e.clientY - drag.y);
        drag = { x: e.clientX, y: e.clientY };
        clamp();
      }
    });
    const up = e => {
      if (ptrs.has(e.pointerId) && moved < 6 && ptrs.size === 1) sel = pick(e.clientX, e.clientY) || sel;
      ptrs.delete(e.pointerId);
      if (ptrs.size < 2) pinch = null;
      if (ptrs.size === 1) { const [a] = [...ptrs.values()]; drag = { x: a.x, y: a.y }; } else if (!ptrs.size) drag = null;
    };
    cv.addEventListener('pointerup', up);
    cv.addEventListener('pointercancel', up);
    cv.addEventListener('pointerleave', () => { hover = null; });
    cv.addEventListener('wheel', e => { e.preventDefault(); zoomBy(Math.pow(1.0015, -e.deltaY), e.clientX, e.clientY); }, { passive: false });
    cv.addEventListener('dblclick', e => zoomBy(2, e.clientX, e.clientY));
    addEventListener('resize', () => { if (open) fit(); });
  }

  /** El lugar bajo un punto de la pantalla (o null). */
  function pick(px, py) {
    const r = cv.getBoundingClientRect(), k = cv.width / r.width, x = (px - r.left) * k, y = (py - r.top) * k;
    let best = null, bd = Infinity;
    for (const h of hits) { const d = Math.hypot(h.x - x, h.y - y); if (d < h.r + 6 * k && d < bd) { bd = d; best = h.p; } }
    return best;
  }

  function fit() {
    const r = root.getBoundingClientRect(), W = Math.round(r.width * dpr()), H = Math.round(r.height * dpr());
    if (W > 0 && H > 0 && (cv.width !== W || cv.height !== H)) { cv.width = W; cv.height = H; }
  }
  /** Que el centro no se salga del mapa (con poco zoom, el mapa queda centrado). */
  function clamp() {
    const L = lim(), s = scale(), hw = cv.width / 2 / s, hh = cv.height / 2 / s;
    cx = hw >= L ? 0 : Math.max(-L + hw, Math.min(L - hw, cx));
    cy = hh >= L ? 0 : Math.max(-L + hh, Math.min(L - hh, cy));
  }
  /** Cambia el zoom; con (px, py) de la pantalla, ese punto se queda quieto bajo el ratón o los dedos. */
  function setZoom(z, px, py) {
    z = Math.max(ZMIN, Math.min(ZMAX, z));
    if (px !== undefined) {
      const r = cv.getBoundingClientRect(), k = cv.width / r.width;
      const sx = (px - r.left) * k - cv.width / 2, sy = (py - r.top) * k - cv.height / 2;
      const s0 = scale(), s1 = scale(z);
      cx += sx / s0 - sx / s1; cy += sy / s0 - sy / s1;
    }
    zoom = keepZoom = z;
    clamp();
  }
  const zoomBy = (f, px, py) => setZoom(zoom * f, px, py);
  function center() {
    const me = G.Game.player;
    if (me && G.World.inMap(me.x, me.y)) { cx = me.x; cy = me.y; } else { cx = cy = 0; }
    clamp();
  }
  function togglePanel() { panel = !panel; root.classList.toggle('no-side', !panel); }

  /** El panel: lo descubierto, el bioma y la lista de lugares con cuántos hay (y cuántos quedan sin usar). */
  function side() {
    const X = G.Explore, by = {};
    for (const p of list) { const b = by[p.kind] || (by[p.kind] = { n: 0, off: 0 }); b.n++; if (p.off) b.off++; }
    const dot = (col, ico) => `<span class="pzm-dot" style="--c:${col}">${ico ? G.Icons.html(ico, 18) : ''}</span>`;
    const coop = G.Coop.active && G.Game.everyone().length > 1;
    let h = `<li>${dot('#ffd23f')}<span>${G.T('Tú')}</span></li>` + (coop ? `<li>${dot('#5fb4ff')}<span>${G.T('Compañeros')}</span></li>` : '');
    for (const k of Object.keys(X.PLACE)) {
      const b = by[k];
      if (!b) continue;
      const left = b.n - b.off;
      h += `<li${left ? '' : ' class="off"'} data-kind="${k}">${dot(X.colorOf(k), X.PLACE[k].ico)}<span>${esc(G.T(X.PLACE[k].name))}</span>`
        + `<b class="bm-n">${b.off ? `${left}/${b.n}` : b.n}</b></li>`;
    }
    $('bm-key').innerHTML = h;
    $('bm-pct').textContent = `${Math.round(X.share() * 100)} % ${G.T('explorado')}`;
    const B = G.Tiles && G.Tiles.BIOMES && G.Tiles.BIOMES[G.World.biome];
    $('bm-biome').textContent = B ? G.T(B.name) : '';
    $('bm-biome').classList.toggle('hidden', !B);
  }
  /** Lo que se dice del lugar elegido (o al que apunta el ratón): nombre, si está usado y a cuántos metros está. */
  function selInfo() {
    const p = hover || sel, el = $('bm-sel');
    const key = p ? p.kind + p.x + ',' + p.y + p.off : '';
    if (el.dataset.k === key) return;
    el.dataset.k = key;
    if (!p) { el.innerHTML = `<p class="bm-tip">${G.T('Toca o señala un lugar para ver qué es.')}</p>`; return; }
    const X = G.Explore, P = X.PLACE[p.kind], me = G.Game.player;
    const m = me ? Math.round(Math.hypot(p.x - me.x, p.y - me.y) / G.World.TS) : 0;
    el.innerHTML = `<div class="bm-selc" style="--c:${p.off ? '#8a8f9c' : X.colorOf(p.kind)}"><span class="pzm-dot" style="--c:${p.off ? '#8a8f9c' : X.colorOf(p.kind)}">${G.Icons.html(P.ico, 22)}</span>`
      + `<div><b>${esc(G.T(P.name))}</b><small>${G.T(p.off ? 'Usado o abierto' : 'Sin usar')} · ${G.I18n.f('a {x} m', m)}</small></div></div>`;
  }
  function hint() {
    const padOn = document.body.classList.contains('pad') && G.Pad;
    const k = s => `<kbd>${esc(s)}</kbd>`, b = i => `<kbd>${esc(G.Pad.btnLabel(i))}</kbd>`;
    $('bm-hint').innerHTML = padOn
      ? `<span>${b(6)} ${b(7)} ${G.T('zoom')}</span><span>${G.T('stick')} ${G.T('moverse')}</span><span>${b(0)} ${G.T('centrar')}</span>`
        + `<span>${b(2)} ${G.T('leyenda')}</span><span>${b(1)} ${G.T('cerrar')}</span>`
      : `<span>${k(G.T('Rueda'))} ${k('+')} ${k('−')} ${G.T('zoom')}</span><span>${k(G.T('Arrastra'))} ${k('WASD')} ${G.T('moverse')}</span>`
        + `<span>${k('C')} ${G.T('centrar')}</span><span>${k('Tab')} ${G.T('leyenda')}</span><span>${k('M')} ${k('Esc')} ${G.T('cerrar')}</span>`;
    root.dataset.hint = padOn ? 'pad' : 'kbd';
  }

  function frame(t) {
    if (!open) return;
    raf = requestAnimationFrame(frame);
    const dt = Math.min(0.05, (t - (lastT || t)) / 1000);
    lastT = t;
    fit();
    // Teclas mantenidas: moverse (la mitad de la pantalla por segundo, más deprisa con poco zoom).
    const I = G.Input, hd = c => I.held(c);
    const kx = (hd('arrowright') || hd('keyd') ? 1 : 0) - (hd('arrowleft') || hd('keya') ? 1 : 0);
    const ky = (hd('arrowdown') || hd('keys') ? 1 : 0) - (hd('arrowup') || hd('keyw') ? 1 : 0);
    if (keyLock && !kx && !ky) keyLock = false;
    if ((kx || ky) && !keyLock) pan(kx, ky, dt);
    if (t - listT > 330) {
      listT = t; list = G.Explore.places();
      if (sel && !list.some(p => p.kind === sel.kind && p.x === sel.x && p.y === sel.y)) sel = null;
      side();
      if (root.dataset.hint !== (document.body.classList.contains('pad') ? 'pad' : 'kbd')) hint();
    }
    const d = dpr(), s = scale();
    hits = G.Explore.drawView(ctx, cv.width, cv.height, { cx, cy, s }, G.Game.player, G.Game.everyone(), {
      dpr: d, list, sel: hover || sel,
      icon: Math.round(Math.min(46, 20 + zoom * 2.4) * d),
      player: Math.round(Math.min(11, 5 + zoom * 0.5) * d),
      labels: zoom >= 6 ? 2 : zoom >= 2.5 ? 1 : 0
    });
    $('bm-zoom').textContent = '×' + (Math.round(zoom * 10) / 10);
    selInfo();
  }
  function pan(x, y, dt) {
    const k = 0.55 * Math.min(cv.width, cv.height) / scale();
    cx += x * k * dt; cy += y * k * dt;
    clamp();
  }

  /** Teclas pulsadas (game.js handleKeys las manda aquí mientras se ve). */
  function keys() {
    const I = G.Input, tp = c => I.tap(c);
    if (tp('escape') || tp('keym')) { close(); return; }
    if (tp('equal') || tp('numpadadd') || tp('keye') || tp('bracketright')) zoomBy(1.5);
    if (tp('minus') || tp('numpadsubtract') || tp('keyq') || tp('slash')) zoomBy(1 / 1.5);
    if (tp('keyc') || tp('space')) center();
    if (tp('tab')) togglePanel();
  }
  /** El mando, mientras se ve (gamepad.js se lo pasa todo). x, y: stick izquierdo o cruceta; rx, ry: stick derecho;
   *  lt, rt: gatillos (0-1); hit(b): botón b recién pulsado. */
  function pad(o) {
    if (o.hit(1) || o.hit(9) || o.hit(8) || (o.mapBtn >= 0 && o.hit(o.mapBtn))) { close(); return; }
    if (o.hit(0)) center();
    if (o.hit(2)) togglePanel();
    if (o.hit(4)) zoomBy(1 / 1.5);
    if (o.hit(5)) zoomBy(1.5);
    const z = (o.rt || 0) - (o.lt || 0) - (Math.abs(o.ry) > 0.3 ? o.ry : 0);
    if (Math.abs(z) > 0.08) zoomBy(Math.pow(3, z * o.dt));
    const still = Math.abs(o.x || 0) < 0.2 && Math.abs(o.y || 0) < 0.2;
    if (padLock && still) padLock = false;
    if (!padLock && !still) pan(o.x, o.y, o.dt);
  }

  function show(game) {
    if (!G.Explore.seen) return false;
    if (!root) build();
    open = true; fromGame = !!game;
    root.classList.remove('hidden');
    root.classList.toggle('no-side', !panel);
    $('bm-close').setAttribute('aria-label', G.T('Cerrar'));
    root.setAttribute('aria-label', G.T('Mapa'));
    root.querySelector('.bm-title').textContent = G.T('Mapa');
    sel = hover = null; $('bm-sel').dataset.k = '-';
    fit();
    zoom = keepZoom;
    center();
    padLock = keyLock = true;           // (lo que ya estaba pulsado al abrir no cuenta: ver arriba)
    listT = 0; hint();
    document.body.classList.add('bigmap-on');
    if (G.Audio && G.Audio.sfx) G.Audio.sfx('pause');
    cancelAnimationFrame(raf); lastT = 0; raf = requestAnimationFrame(frame);
    return true;
  }
  function close() {
    if (!open) return;
    open = false;
    cancelAnimationFrame(raf);
    ptrs.clear(); drag = pinch = null;
    root.classList.add('hidden');
    document.body.classList.remove('bigmap-on');
    // Abierto jugando: vuelve a la partida (cierra la pausa que lo paró). Desde la pausa: sigue en ella, en su mapa.
    if (fromGame && G.UI.isOpen('scr-pause') && G.Game.togglePause) G.Game.togglePause();
    else if (G.RunUI.drawPauseMap) G.RunUI.drawPauseMap();
  }
  /** Al acabar o salir de la partida, fuera. */
  function hide() { if (open) { fromGame = false; close(); } }

  return { show, close, hide, keys, pad, isOpen: () => open };
})();
