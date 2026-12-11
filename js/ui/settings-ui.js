/* ============ settings-ui.js — pantalla de Ajustes (PC y móvil) ============
 * Se abre por encima de lo que haya (menú o pausa) y al cerrar vuelve ahí.
 * Apartados (#set-nav, cada uno con el icono de un objeto, su nombre y de qué va; v15-t, 08-12-2026): Juego · Sonido ·
 * Gráficos · Interfaz · Controles · Accesibilidad · Cuenta · Acerca de. Encima de las opciones, la cabecera del apartado
 * (#set-ph); en pantallas anchas, las filas en dos columnas (style.css, «Ajustes por apartados»). Con mando: LB / RB
 * cambian de apartado y la cruceta, desde el borde izquierdo, pasa a la columna de apartados (dos zonas, ui/nav.js).
 * Los ajustes son de este dispositivo (G.Settings / G.Audio en el navegador).
 * Cada ajuste es una fila (.list-row): los de sí/no son interruptores (toda la
 * fila es un botón role="switch" con data-k) y los de varias opciones, un
 * segmento (botones role="radio" con data-k y data-v). Al tocarlos se cambia la
 * fila en su sitio, sin redibujar (así la lista no vuelve arriba).
 */
G.SettingsUI = (() => {
  const $ = G.UI.$;
  const esc = s => String(s).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  // (10-12-2026, lo pidió el dueño) La versión cambia sola en cada publicación, sin tocar nada a mano: la fecha de la
  // última entrada de las Novedades (data/changelog.js, que lleva todo cambio de juego) y la huella de esta compilación
  // (la de app.min.js?v=…, la misma que tools/build.js escribe en version.json y mira G.Updater). En dev.html, «dev».
  const VERSION = () => {
    const d = (G.CHANGELOG && G.CHANGELOG[0] && G.CHANGELOG[0].d) || '';
    const h = G.Updater && G.Updater.version;
    return [d, h ? h.slice(0, 7) : 'dev'].filter(Boolean).join(' · ');
  };
  const REPO = G.UI.REPO;
  let tab = 'game';

  // (v15-t, 08-12-2026) Animaciones de la interfaz (Ajustes › Interfaz): con el ajuste apagado, body.no-uianim las quita
  // (style.css, «Animaciones de la interfaz»). Al abrirse una pantalla, .ui-enter un momento: lo de dentro entra en cascada.
  function uiAnim() { document.body.classList.toggle('no-uianim', G.Settings.get('uiAnim') === false); }
  function watchScreens() {
    if (typeof MutationObserver === 'undefined') return;
    const mo = new MutationObserver(ms => {
      if (G.Settings.get('uiAnim') === false) return;
      for (const m of ms) {
        const el = m.target;
        if (!el.classList || !el.classList.contains('scr') || el.classList.contains('hidden')) continue;
        if (m.oldValue && !/\bhidden\b/.test(m.oldValue)) continue;
        el.classList.add('ui-enter');
        clearTimeout(el._uiT);
        el._uiT = setTimeout(() => el.classList.remove('ui-enter'), 900);
      }
    });
    for (const el of document.querySelectorAll('.scr')) mo.observe(el, { attributes: true, attributeFilter: ['class'], attributeOldValue: true });
  }

  // (v15-y, 08-12-2026) Modo daltónico (Ajustes › Accesibilidad): las rarezas (de los Pokémon y de los ataques y objetos)
  // pasan a una paleta que se distingue con cualquier tipo de daltonismo (de Okabe e Ito: gris, azul cielo, azul, naranja
  // y amarillo, cada una con distinto brillo), y body.cb les pone además estrellas donde sólo había color (style.css,
  // «Modo daltónico»). Se cambian los colores en su sitio (G.Rarity.TIERS, G.Gacha.RARITY_COLOR y las variables --r1..--r5),
  // así todo lo que los lee (cartas, HUD, brillos del suelo, Gacha, Pokédex) los coge sin tocarlo.
  const CB_ITEM = ['#c9d1d9', '#56b4e9', '#ff8a2a', '#f0e442'];
  const CB_MON = { 1: '#a7aeb6', 2: '#56b4e9', 3: '#3c7dff', 4: '#ff8a2a', 5: '#f0e442', 6: '#ff9ee6' };
  let baseItem = null, baseMon = null;
  function cbMode() {
    const on = !!G.Settings.get('cb');
    document.body.classList.toggle('cb', on);
    if (G.Rarity) {
      if (!baseItem) baseItem = G.Rarity.TIERS.map(t => t.col);
      G.Rarity.TIERS.forEach((t, i) => { t.col = on ? CB_ITEM[i] : baseItem[i]; });
    }
    if (G.Gacha && G.Gacha.RARITY_COLOR) {
      if (!baseMon) baseMon = Object.assign({}, G.Gacha.RARITY_COLOR);
      Object.assign(G.Gacha.RARITY_COLOR, on ? CB_MON : baseMon);
    }
  }

  function init() {
    uiAnim(); cbMode();
    G.Settings.on(k => { if (k === 'uiAnim') uiAnim(); if (k === 'cb') cbMode(); });
    watchScreens();
    document.querySelectorAll('#set-nav .set-tab').forEach(b => {
      b.id = 'set-tab-' + b.dataset.t;
      b.setAttribute('aria-controls', 'set-body');
      // El icono de cada pestaña: un objeto de la Mochila (data-tico).
      const ic = b.querySelector('.ico-tile');
      if (ic && !ic.firstChild) ic.innerHTML = G.Icons.html(b.dataset.tico, 30);
      b.onclick = () => { if (tab === b.dataset.t) return; G.Audio.sfx('click'); tab = b.dataset.t; render(); };
    });
    // (v15-t, 08-12-2026) Con mando, como en una consola: desde el borde izquierdo de las opciones la cruceta pasa a la
    // columna de apartados (dos zonas, ui/nav.js) y, al moverse por ella, el apartado se ve al momento; → vuelve a las opciones.
    $('set-nav').addEventListener('nav-focus', e => {
      const b = e.target.closest && e.target.closest('.set-tab');
      if (!b || e.detail.auto || tab === b.dataset.t) return;
      G.Audio.sfx('click'); tab = b.dataset.t; render();
    });
    // Al conectar o quitar un mando con Controles abierto, se ve al momento.
    for (const ev of ['gamepadconnected', 'gamepaddisconnected']) addEventListener(ev, () => { if (isOpen() && tab === 'ctl') keep(); });
    // Pantalla completa: el interruptor sigue al estado real (también si se sale con Esc).
    for (const ev of ['fullscreenchange', 'webkitfullscreenchange']) document.addEventListener(ev, syncFull);
    $('set-close').onclick = close;
    // Cuenta abierta: el estado de la partida se ve al momento (Guardar, subiendo...).
    G.DB.onSync(() => { if (isOpen() && tab === 'acc') keep(); });
    // Los iconos de la barra de arriba los pone ui.js (barIcons): aquí sólo el clic.
    $('btn-settings').onclick = () => open();
    $('btn-pause-settings').onclick = () => open('sound');
    // Pantalla completa (si el navegador la permite; en iPhone, cómo conseguirla).
    if (canFull() || iosTip()) {
      $('btn-full').classList.remove('hidden');
      $('btn-full').onclick = toggleFull;
    }
  }

  function open(t) {
    if (t) tab = t;
    // Se entra siempre por las opciones (no por la columna de apartados).
    $('set-nav').setAttribute('data-nav-skip', '');
    $('set-body').removeAttribute('data-nav-skip');
    $('scr-settings').classList.remove('hidden');
    render();
  }
  function close() { stopBind(); stopPadBind(); keyMsg = padMsg = ''; $('scr-settings').classList.add('hidden'); }
  const isOpen = () => !$('scr-settings').classList.contains('hidden');

  // ---------------- pantalla completa ----------------
  // (escritorio-rust, 21-11-2026) La app de Windows va siempre a pantalla completa: ni botón ni interruptor.
  function canFull() { return !G.Settings.desk && !!(document.fullscreenEnabled || document.webkitFullscreenEnabled); }
  function isFull() { return !!(document.fullscreenElement || document.webkitFullscreenElement); }
  // iPhone: Safari no deja poner una web a pantalla completa (por eso a veces
  // no salía la opción). Sí se puede abriéndola desde la pantalla de inicio.
  const IOS = /iPhone|iPad|iPod/.test(navigator.userAgent) || (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1);
  const standalone = () => !!navigator.standalone || (window.matchMedia && matchMedia('(display-mode: fullscreen), (display-mode: standalone)').matches);
  function iosTip() { return IOS && !canFull() && !standalone(); }
  const IOS_TIP = 'En iPhone, Safari no deja poner las webs a pantalla completa. Pulsa Compartir y luego "Añadir a pantalla de inicio": abriendo el juego desde ese icono se juega a pantalla completa.';
  function toggleFull() {
    // iPhone: la pantalla completa se consigue instalando el juego: se enseña cómo.
    if (!canFull()) { if (iosTip()) { if (G.InstallUI && G.InstallUI.can()) G.InstallUI.open(); else G.UI.toast(IOS_TIP, 9000); } return; }
    if (isFull()) (document.exitFullscreen || document.webkitExitFullscreen).call(document);
    else {
      const el = document.documentElement;
      const p = (el.requestFullscreen || el.webkitRequestFullscreen).call(el);
      // Ya no se fija en horizontal: el juego se puede jugar también en vertical.
      if (p && p.catch) p.catch(() => {});
    }
  }
  function syncFull() { const b = $('set-full'); if (b) b.setAttribute('aria-checked', String(isFull())); }

  // ---------------- piezas ----------------
  /** Título de un apartado (y, si hay, una frase debajo; puede llevar <b>). */
  function section(title, sub) { return `<h3 class="set-h">${esc(title)}</h3>${sub ? `<p class="set-sub">${sub}</p>` : ''}`; }
  /** Filas en una lista. */
  const list = (...rows) => `<div class="list set-list">${rows.join('')}</div>`;
  /** Texto de una fila: nombre y, debajo, la explicación (desc puede llevar <b>). */
  const label = (name, desc) => `<span class="grow"><b>${esc(name)}</b>${desc ? `<small>${desc}</small>` : ''}</span>`;
  /** Interruptor: toda la fila es el botón. */
  // (El filtro de los Pokémon, de serie, va con la calidad Máxima: se enseña lo que está de verdad.)
  const cur = k => k === 'pixSmooth' && G.PixFilter ? G.PixFilter.on : k === 'glDraw' && G.GL2D ? G.GL2D.wanted() : !!G.Settings.get(k);
  function toggle(key, name, desc) {
    const on = cur(key);
    return `<button type="button" class="list-row set-row set-switch" role="switch" aria-checked="${on}" data-k="${key}">`
      + label(name, esc(desc)) + '<span class="sw" aria-hidden="true"></span></button>';
  }
  /** Segmento de opciones [[valor, texto]...]; con nombre, en su propia fila. */
  function choice(key, opts, name, desc) {
    const cur = G.Settings.get(key);
    const seg = `<div class="set-seg" role="radiogroup"${name ? ` aria-label="${esc(name)}"` : ''}>${opts.map(([v, l]) =>
      `<button type="button" role="radio" class="${v === cur ? 'on' : ''}" aria-checked="${v === cur}" data-k="${key}" data-v="${v}">${esc(l)}</button>`).join('')}</div>`;
    return `<div class="list-row set-row set-col">${name ? label(name, desc && esc(desc)) : ''}${seg}</div>`;
  }
  /** Fila con un botón a la derecha. */
  const action = (name, desc, btn) => `<div class="list-row set-row">${label(name, esc(desc))}${btn}</div>`;

  // ---------------- sonido ----------------
  // Volumen de la música y de los efectos con su cifra, y «Silenciar todo».
  function volRow(k, name, ico) {
    const v = Math.round(G.Audio.settings[k] * 100);
    return `<div class="list-row set-vol"><span class="ico-tile s">${G.Icons.html(ico, 30)}</span><b>${esc(name)}</b>`
      + `<output id="set-vol-${k}-v" for="set-vol-${k}">${v} %</output>`
      + `<input id="set-vol-${k}" type="range" min="0" max="100" value="${v}" data-vol="${k}" aria-label="${esc(name)}" style="--v:${v}%"></div>`;
  }
  function soundTab() {
    const muted = !!G.Audio.settings.muted;
    return section('Volumen')
      + `<div class="list set-list${muted ? ' set-mute' : ''}" id="set-sound">`
      + volRow('music', 'Música', 'metronome') + volRow('sfx', 'Efectos', 'shell-bell')
      + `<button type="button" class="list-row set-row set-switch" role="switch" aria-checked="${muted}" id="set-mute">`
      + `<span class="ico-tile s">${G.Icons.html('mute', 22)}</span>${label('Silenciar todo')}<span class="sw" aria-hidden="true"></span></button>`
      + '</div>';
  }
  /** Silencia o quita el silencio por el camino de siempre (G.UI.soundControls), que
   *  también cambia el icono del sonido de la barra de arriba. */
  function toggleMute() {
    const tmp = document.createElement('div');
    G.UI.soundControls(tmp);
    const b = tmp.querySelector('[data-mute]');
    if (b) b.click(); else G.Audio.toggleMute();
    const m = !!G.Audio.settings.muted;
    G.Audio.sfx('click');                      // (callado si se acaba de silenciar)
    $('set-mute').setAttribute('aria-checked', String(m));
    $('set-sound').classList.toggle('set-mute', m);
  }

  // ---------------- teclas (En PC) ----------------
  let binding = null, keyMsg = '';       // la acción que espera su tecla nueva · último aviso
  const DIRS = { up: ['↑', 'Arriba'], down: ['↓', 'Abajo'], left: ['←', 'Izquierda'], right: ['→', 'Derecha'] };
  function keyBtn(a) {
    const d = DIRS[a], on = binding === a;
    return `<button type="button" class="btn small keybind${on ? ' gold' : ''}" data-bind="${a}"${d ? ` title="${d[1]}"` : ''}>`
      + (d ? `<small>${d[0]}</small> ` : '') + (on ? '…' : esc(G.Input.kbLabel(a))) + '</button>';
  }
  /** Una acción y sus teclas (o botones del mando) en una fila. */
  const keyRow = (keys, what) => `<div class="key-row"><span class="key-lbl">${what}</span><span class="key-keys">${keys}</span></div>`;
  function pcKeys() {
    const mv = ['keyw', 'keya', 'keys', 'keyd'].map(c => `<kbd>${esc(G.Input.codeLabel(c))}</kbd>`).join('');
    return '<div class="set-card keys">'
      + keyRow(`${mv} o flechas`, 'moverse')
      + keyRow(`${['m1', 'm2', 'm3', 'm4'].map(a => keyBtn(a)).join('')} o clic en el icono`, 'elegir ataque')
      + keyRow(`${keyBtn('prev')} / ${keyBtn('next')}`, 'ataque anterior / siguiente')
      + keyRow(`<kbd>Esc</kbd> / ${keyBtn('pause')}`, 'pausa')
      + keyRow(keyBtn('zmove'), 'movimiento Z o mega')
      + keyRow(keyBtn('open'), 'abrir cofres (el de candado, mantén pulsado)')
      + keyRow('<kbd>1</kbd>–<kbd>3</kbd>', 'elegir carta al subir de nivel')
      + keyRow(['up', 'down', 'left', 'right'].map(a => keyBtn(a)).join(''), 'teclas de más para moverte (las de siempre siguen valiendo)')
      + '</div>'
      + `<p class="note set-note" aria-live="polite">${binding ? 'Pulsa la tecla nueva (Esc cancela)' : keyMsg ? esc(keyMsg) : ''}</p>`
      + '<div class="set-acts"><button type="button" class="btn small ghost" id="set-keys-reset">Restablecer teclas</button></div>';
  }
  /** Espera la siguiente tecla para la acción `a` (pulsar otra vez el mismo botón cancela). */
  function bindKey(a) {
    if (binding === a) { stopBind(); keep(); return; }
    stopPadBind();
    binding = a; keyMsg = '';
    G.Input.grab(c => {
      binding = null;
      keyMsg = c === 'escape' ? '' : G.Input.bind(a, c);
      if (isOpen() && tab === 'ctl') keep();
    });
    keep();
  }
  function stopBind() { if (binding) { binding = null; G.Input.grab(null); } }
  /** Redibuja sin volver arriba (las teclas están al final de la pestaña). */
  function keep() { const y = $('set-body').scrollTop; render(); $('set-body').scrollTop = y; }

  // ---------------- botones del mando (mando, 21-11-2026) ----------------
  // Como las teclas: se pulsa la acción y luego el botón nuevo en el mando (G.Pad.grab). Si otra acción que se usa a la vez
  // lo tenía, se intercambian y se avisa debajo; Aceptar, Atrás y Pausa nunca se quedan sin botón.
  let padBinding = null, padMsg = '';
  const PAD_GAME = ['prev', 'next', 'open', 'zmove', 'pause', 'goto', 'run', 'm1', 'm2', 'm3', 'm4'];
  const PAD_UI = ['ok', 'back', 'tabPrev', 'tabNext', 'pageUp', 'pageDown', 'reroll', 'discard'];
  function padBtn(a) {
    const on = padBinding === a, g = G.Pad.glyph(a, true);
    return `<button type="button" class="btn small keybind padbind${on ? ' gold' : ''}${g ? '' : ' none'}" data-padbind="${a}">${on ? '…' : g || '—'}</button>`;
  }
  const padRows = acts => acts.map(a => keyRow(padBtn(a), esc(G.Pad.ACTS[a].name))).join('');
  /** El aviso tras elegir un botón: si otra acción lo tenía, qué ha pasado con ella. */
  function padResult(r) {
    const P = G.Pad, nm = o => '«' + G.T(P.ACTS[o].s || P.ACTS[o].name) + '»';
    if (r.err === 'dpad') return G.T('La cruceta sirve para moverte y elegir en los menús: elige otro botón.');
    if (r.err === 'need') return G.I18n.f('Ese botón es el único de {x}: dale antes otro botón.', nm(r.other));
    if (r.err || !r.other) return '';
    if (r.lost) return G.I18n.f('Ese botón lo usaba {x}: se ha quedado sin botón.', nm(r.other));
    if (r.gave !== null && r.gave !== undefined) return G.I18n.f('Ese botón lo usaba {x}: ahora va con {x}.', nm(r.other), P.btnLabel(r.gave));
    return G.I18n.f('{x} ya no usa ese botón.', nm(r.other));
  }
  /** Espera el botón nuevo de la acción `a` (pulsar otra vez cancela; a los 6 s se deja). */
  function bindPad(a) {
    if (padBinding === a) { stopPadBind(); keep(); return; }
    stopBind();
    padBinding = a; padMsg = '';
    G.Pad.grab(b => {
      padBinding = null;
      padMsg = b === null ? G.T('No se ha pulsado ningún botón.') : padResult(G.Pad.bind(a, b));
      // (El aviso de abajo puede quedar fuera de la vista: también en un aviso flotante.)
      if (padMsg) G.UI.toast(padMsg, 4000);
      if (isOpen() && tab === 'ctl') keep();
    });
    keep();
  }
  function stopPadBind() { if (padBinding) { padBinding = null; G.Pad.grab(null); } }

  const PAD = s => `<span class="padkey">${s}</span>`;
  function ctlTab() {
    const pn = G.Pad.name;
    const pad = section('Con mando', pn
        ? 'Mando conectado: <b translate="no">' + esc(pn.replace(/\s*\(.*$/, '')) + '</b>'
        : 'Xbox, PlayStation, Switch y la mayoría de mandos USB o Bluetooth. Conéctalo y pulsa cualquier botón.')
      + list(toggle('gamepad', 'Usar mando', 'Moverte, cambiar de ataque y manejar los menús con el mando.'),
        toggle('padRumble', 'Vibración', 'El mando vibra al recibir daño (si el mando y el navegador lo permiten).'))
      + '<p class="set-sub">Pulsa una acción y luego el botón nuevo en el mando. Si otra acción lo usaba, se intercambian.</p>'
      + '<div class="set-card keys">'
      + keyRow(`${PAD('Stick izq.')} o ${PAD('Cruceta')}`, 'moverse · elegir en los menús')
      + keyRow(PAD('Stick der.'), 'desplazar las listas · apuntar (si activas Apuntar a mano en Accesibilidad)')
      + '</div>'
      + '<p class="set-sub"><b>En la partida y en la aldea</b></p><div class="set-card keys">' + padRows(PAD_GAME) + '</div>'
      + '<p class="set-sub"><b>En los menús, las cartas y la pausa</b></p><div class="set-card keys">' + padRows(PAD_UI) + '</div>'
      + `<p class="note set-note" aria-live="polite">${padBinding ? esc(G.T('Pulsa en el mando el botón nuevo…')) : padMsg ? esc(padMsg) : ''}</p>`
      + '<div class="set-acts"><button type="button" class="btn small ghost" id="set-pad-reset">Restablecer botones</button></div>';
    const mobile = section('En móvil o tablet', 'Arrastra el joystick para moverte. Toca un ataque de abajo para cambiarlo y el botón de arriba a la derecha para pausar. Cerca de un cofre sale un botón para abrirlo.')
      + list(choice('stickMode', [['fixed', 'Fijo'], ['float', 'Flotante']], 'Joystick', 'Fijo: siempre en el mismo sitio. Flotante: aparece donde pones el dedo.'),
        choice('stick', [[0.8, 'Pequeño'], [1, 'Normal'], [1.25, 'Grande']], 'Tamaño del joystick', 'Cuánto hay que arrastrar el dedo.'),
        action('Colocar los botones', 'Pon los ataques, la pausa, el botón de abrir cofres y el joystick (fijo, si quieres) donde quieras de la pantalla.',
          '<button type="button" class="btn small" id="set-layout">Colocar</button>'));
    // Con el dedo: primero lo del móvil y sin las teclas de PC (vuelven al usar ratón o teclado).
    return G.Touch.active ? mobile + pad
      : pad + mobile + section('En PC', 'Haz clic en una tecla y pulsa la nueva. Si ya la usaba otra acción, se intercambian.') + pcKeys();
  }

  const maxOk = () => G.Settings.desk || G.Settings.max || !G.Settings.touch;
  function gfxTab() {
    const auto = ['baja', 'media', 'alta'][G.Settings.autoLevel];
    return section('Calidad', 'Cuántos efectos y partículas se dibujan. <b>Auto</b> la baja sola si el juego va a tirones (ahora: ' + auto + ').')
      + list(choice('quality', (maxOk() ? [['max', 'Máxima']] : []).concat([['auto', 'Auto'], ['ultra', 'Ultra'], ['high', 'Alta'], ['mid', 'Media'], ['low', 'Baja']])),
        // (12-11-2026) Máxima: para PC (la app de Windows la elige sola). En móvil manda Auto.
        '<div class="list-row set-row set-qinfo"><small>Ultra: el mapa en 2,5D como en los juegos de DS (cámara inclinada con perspectiva y relieve). Pide más al aparato.</small>'
          + (maxOk() ? '<small>Máxima: Ultra con todo (más resolución, bordes suaves, sombras finas, brillo y más partículas). Para PC con buena tarjeta gráfica.</small>' : '') + '</div>')
      + section('Mundo')
      + list(
        // (Ultra 3D, 01-11-2026) Sólo cuenta con Ultra y las casillas de Mundo Misterioso.
        G.TILESETS && G.TILESETS.length ? toggle('ultra3d', 'Ultra en 3D (WebGL)', 'Con Ultra, las paredes, las rocas y los cofres en 3D de verdad, con luz y sombras y su pixel art encima. Si el aparato no puede, se ven como antes.') : '',
        G.TILESETS && G.TILESETS.length ? toggle('pmdTiles', 'Casillas de Mundo Misterioso', 'El suelo, las paredes, el agua, los árboles, los cofres y las trampas con el arte de Exploradores del Cielo. Apagado: el dibujo propio del juego.') : '',
        toggle('anim', 'Animaciones del mundo', 'Árboles y hierba con viento, bichos, agua, recogidas y adornos de los ataques. Apágalo si el aparato va justo: el mundo se queda quieto y los ataques se siguen viendo.'),
        // (12-11-2026) Filtro opcional para los sprites (core/pixfilter.js), con una vista previa: sin filtro y con él.
        toggle('pixSmooth', 'Pokémon más nítidos', 'Suaviza los píxeles de los Pokémon con un filtro hecho para pixel art: bordes y curvas más redondos, sin emborronar ni cambiar sus colores. De serie, encendido sólo con la calidad Máxima.'),
        '<div class="list-row set-row set-pix"><canvas id="set-pix-prev" width="240" height="112" aria-hidden="true"></canvas><small>Sin filtro · Con filtro</small></div>')
      + section('Rendimiento')
      + list(
        // (Rendimiento, 13-11-2026) Tope de FPS (game.js loop).
        choice('fpsCap', [[30, '30'], [60, '60'], [120, '120'], [0, 'Sin límite']], 'Límite de FPS',
          'Cuántos fotogramas por segundo dibuja como mucho. Con 60 basta; en pantallas de 120 Hz o más, «Sin límite» va más suave pero calienta y gasta mucho más. 30, para ahorrar batería.'),
        toggle('eco', 'Ahorro de energía', 'Dibuja a resolución normal (1×): un poco menos nítido, pero se calienta menos y gasta menos batería.'),
        // (fps-tecnologia, 14-11-2026) Motor de dibujo WebGL2 (core/gl2d.js). (fps-60, 21-11-2026) De serie en PC; en táctil, apagado.
        typeof WebGL2RenderingContext !== 'undefined' ? toggle('glDraw', 'Motor WebGL2', 'Dibuja la partida con WebGL2: mucho menos trabajo para la gráfica, para ir a 60 FPS estables. De serie, encendido en el ordenador. Si algo se ve raro, apágalo y vuelve al dibujo de siempre. Se aplica al recargar la página.') : '',
        toggle('fps', 'Mostrar FPS', 'Fotogramas por segundo, en la esquina de abajo.'),
        canFull() ? `<button type="button" class="list-row set-row set-switch" role="switch" aria-checked="${isFull()}" id="set-full">`
            + label('Pantalla completa', 'Sin barras del navegador.') + '<span class="sw" aria-hidden="true"></span></button>'
          : iosTip() ? `<div class="list-row set-row">${label('Pantalla completa', esc(IOS_TIP))}</div>` : '');
  }

  // (v15-t, 08-12-2026) Juego: idioma y lo que pasa en la partida.
  function gameTab() {
    return section('Idioma', 'El juego se recarga al cambiarlo.')
      + `<div class="list-row set-row set-col"><div class="chips" translate="no">${G.I18n.choices.map(([v, l]) =>
           `<button type="button" class="chip ${G.I18n.lang === v ? 'on' : ''}" data-lang="${v}" aria-pressed="${G.I18n.lang === v}">${l}</button>`).join('')}</div></div>`
      // (1-11-2026) Con todos los ataques y pasivas al máximo, cada nivel da a elegir curarte un poco o monedas.
      + section('En la partida')
      + list(choice('maxPick', [['ask', 'Preguntar'], ['heal', 'Siempre curar'], ['coin', 'Siempre monedas']], 'Al subir con todo al máximo',
          'Con todos tus ataques y pasivas al máximo, cada nivel te deja elegir entre curarte un poco o monedas. Si eliges una para siempre, se aplica sola y la partida no se para.'),
        // (Bloque 5, 11-12-2026) El dueño pidió cartas más simples, con ajuste para quien quiera verlo todo.
        choice('cards', [['simple', 'Simples'], ['detail', 'Detalladas']], 'Cartas de nivel',
          'Simples: lo que hace cada carta en una línea y con qué evoluciona. Detalladas: además, los números de antes y después, la rareza y lo que rinde con tu Pokémon.'),
        toggle('resumeCount', 'Cuenta atrás al continuar', 'Al salir de la pausa, 3, 2, 1 antes de que siga la partida, para que no te pillen nada más volver. En cooperativo no hay.'),
        toggle('placeArrow', 'Flecha al lugar más cercano', 'En el borde de la pantalla, una flecha y los metros hasta el lugar descubierto más cercano que aún no has usado: templos, santuarios, tiendas, cofres, manantiales...'),
        G.Settings.touch ? '' : toggle('blurPause', 'Pausar al cambiar de ventana', 'Si pasas a otro programa (Alt+Tab o un clic fuera del juego), la partida se pausa sola. En cooperativo no se para.'))
      + section('Lo que ves al jugar')
      + list(toggle('dmgNumbers', 'Números de daño', 'Los números que salen al golpear y al recibir daño.'),
        choice('dmgSize', [[0.8, 'Pequeños'], [1, 'Normales'], [1.3, 'Grandes']], 'Tamaño de los números', 'Qué tan grandes salen los números de daño.'),
        choice('dmgDens', [['all', 'Todos'], ['less', 'Menos'], ['big', 'Sólo grandes']], 'Cuántos números', 'Menos: sin los golpes flojos y con menos a la vez. Sólo grandes: críticos, golpes muy eficaces y jefes.'),
        toggle('encSound', 'Sonido de encuentros', 'Un sonido corto, el mismo para todos, al ver por primera vez un Pokémon de encuentro, un templo o un santuario.'),
        toggle('qualityNote', 'Aviso de calidad bajada', 'Si con la calidad automática el juego va a tirones y baja los efectos, sale un aviso en la partida.'),
        toggle('hpUnder', 'Vida bajo tu Pokémon', 'Una barra pequeña bajo tu Pokémon (y bajo tus compañeros) con la vida que le queda.'),
        toggle('lowHpWarn', 'Aviso de poca vida', 'Con menos del 30 % de vida, los bordes de la pantalla laten en rojo.'));
  }

  // (v15-t, 08-12-2026) Interfaz: animaciones de los menús y tamaños.
  function uiTab() {
    return section('Animaciones')
      + list(toggle('uiAnim', 'Animaciones de la interfaz', 'Las pantallas y ventanas entran con movimiento, las listas aparecen en cascada y lo que eliges con el mando se ilumina. Apagado: todo cambia al instante.'))
      + section('Tamaños')
      + list(
        // (1.5, bloque H) Menús, pausa y ventanas: crecen con la pantalla (core/uiscale.js).
        choice('uiScale', [['auto', 'Automático'], ['normal', 'Normal'], ['big', 'Grande']], 'Tamaño de la interfaz',
          'Menús, pausa, Pokédex, Mejoras y ventanas. Automático: crece con la pantalla (en 1080p, una vez y media). Normal: como en una pantalla de portátil. En el móvil no cambia.'),
        choice('hudScale', [[1, 'Normal'], [1.25, 'Grande'], [1.5, 'Muy grande']], 'Tamaño del HUD',
          'Vida, nivel, reloj y ataques de la partida. En pantallas grandes ya sale algo más grande.'),
        // (13-11-2026) El zoom de la cámara: en PC, también con la rueda del ratón en la partida.
        choice('zoom', [[0.93, 'Lejos'], [1, 'Normal'], [1.12, 'Cerca'], [1.25, 'Muy cerca']], 'Zoom de la cámara',
          G.Settings.touch ? 'Cuánto se acerca la cámara en la partida.' : 'Cuánto se acerca la cámara en la partida. También con la rueda del ratón mientras juegas.'));
  }

  function a11yTab() {
    // En el móvil no hay apuntado a mano (siempre apunta solo).
    return (G.Settings.touch ? '' : section('Apuntado')
      + list(toggle('aimManual', 'Apuntar a mano', 'Tus ataques van hacia el ratón (o hacia donde empujes el stick derecho del mando) en vez de al enemigo más cercano. Si sueltas el stick y no mueves el ratón, vuelve a apuntar solo. La cadena y los meteoros siguen buscando a los enemigos solos.')))
      + section('Colores', 'Para daltónicos: las rarezas con colores que se distinguen bien y con estrellas o rombos además del color.')
      + list(toggle('cb', 'Modo daltónico', 'Las rarezas de los Pokémon y de los ataques y objetos pasan a gris, azul cielo, azul, naranja y amarillo, cada una con distinto brillo, y llevan estrellas o rombos que dicen cuál es sin mirar el color. Sirve para cualquier tipo de daltonismo.'))
      + section('Ver mejor el combate')
      + list(choice('ownFx', [[1, 'Normal'], [0.6, 'Suaves'], [0.35, 'Muy suaves']], 'Transparencia de tus ataques',
          'Tus ataques se ven más transparentes para que veas mejor los disparos y avisos de los enemigos.'),
        toggle('hazardHi', 'Avisos de alto contraste', 'Los avisos de ataques enemigos en el suelo salen en blanco y negro con rayas en vez del color del tipo, y los disparos enemigos llevan un aro amarillo. Para daltónicos.'),
        toggle('hazardGlow', 'Resaltar avisos del suelo', 'Los avisos de ataques enemigos en el suelo llevan un borde de su color que late desde el principio, no sólo al final.'),
        toggle('calm', 'Menos sacudidas y destellos', 'La cámara tiembla menos y los fogonazos son suaves.'),
        G.Settings.get('calm') ? choice('calmLvl', [[1, 'Suave'], [2, 'Media'], [3, 'Máxima']], 'Intensidad de la calma', 'Suave: sacudidas a la mitad. Media: a un cuarto. Máxima: sin sacudidas y casi sin destellos.') : '');
  }

  function aboutTab() {
    const ext = G.UI.svg('external', 18);
    const link = (href, txt, attrs) => `<a class="btn small ghost ic" href="${href}" target="_blank"${attrs || ''}><span>${txt}</span>${ext}</a>`;
    return `<div class="about-hero"><img src="assets/icons/icon-192.png" width="64" height="64" alt="">`
      + `<div class="wordmark" translate="no">PokéSurvivor</div><span class="badge ghost">Versión ${esc(VERSION())}</span>`
      + `<p>Juego de fans <b>gratuito y sin ánimo de lucro</b>: sin anuncios ni compras. Pokémon y sus personajes son propiedad de Nintendo, Creatures y GAME FREAK; este proyecto no está afiliado a ellos.</p></div>`
      // Instalar como app (install-ui.js abre los pasos; abierto ya como app no sale).
      + (G.InstallUI && G.InstallUI.can() ? list(action('Instalar como app', 'Pantalla completa y sin las barras del navegador, abriéndolo desde su icono.',
            '<button class="btn small gold" type="button" data-install>Instalar</button>')) : '')
      // Descargar para Windows (windows-dl.js: sólo en la web en PC con Windows y con la descarga publicada).
      + (G.WindowsDL && G.WindowsDL.can() ? list(action('Descargar para Windows',
            'El juego como programa de PC. Windows avisará al abrirlo porque no va firmado: pulsa «Más información» y luego «Ejecutar de todas formas».',
            `<a class="btn small gold" href="${esc(G.WindowsDL.url())}" rel="noopener" data-windl>Descargar`
            + (G.WindowsDL.info().mb ? ` <small translate="no">${esc(G.WindowsDL.info().mb)} MB</small>` : '') + '</a>')) : '')
      + section('Créditos')
      + `<ul class="credits">
           <li><b>Sprites:</b> PMD SpriteCollab y sus artistas (CC BY-NC 4.0).</li>
           <li><b>Datos de los Pokémon:</b> PokéAPI.</li>
           <li><b>Iconos de objetos:</b> Pokémon (Nintendo, Creatures, GAME FREAK), vía PokeAPI/sprites.</li>
           <li><b>Música y sonidos:</b> originales, generados por el propio juego.</li>
           <li><b>Fuentes:</b> Grenze, Alegreya Sans y Pixelify Sans (OFL).</li>
         </ul>`
      + section('Enlaces')
      + `<div class="about-links">
           ${window.PS_PAGES ? link(G.I18n.lang === 'en' ? 'en/guide/' : 'guia/', 'Guía y preguntas')
             + link(G.I18n.lang === 'en' ? 'en/pokedex/' : 'pokedex/', 'Pokédex') : ''}
           <button class="btn small ghost ic" type="button" data-legal><span>Aviso legal y privacidad</span>${G.UI.svg('chevron', 18)}</button>
           ${link('contacto/', 'Contacto', ' rel="noopener"')}
           ${link(REPO, 'Código (GitHub)', ' rel="noopener"')}
         </div>`;
  }

  function render() {
    if (tab !== 'ctl') { stopBind(); stopPadBind(); keyMsg = padMsg = ''; }
    document.querySelectorAll('#set-nav .set-tab').forEach(b => {
      const on = b.dataset.t === tab;
      b.classList.toggle('on', on);
      b.setAttribute('aria-selected', String(on));
      // En el móvil de pie las pestañas se deslizan: la elegida, a la vista.
      if (on && b.parentElement.scrollWidth > b.parentElement.clientWidth) {
        try { b.scrollIntoView({ block: 'nearest', inline: 'nearest' }); } catch (e) { /* nada */ }
      }
    });
    // (v15-t) Cabecera del apartado: su icono, su nombre y de qué va.
    const tb = document.querySelector('#set-nav .set-tab[data-t="' + tab + '"]');
    if (tb && $('set-ph-t')) {
      $('set-ph-t').textContent = tb.querySelector('.set-tab-t').textContent;
      $('set-ph-s').textContent = tb.querySelector('.set-tab-s').textContent;
      $('set-ph-i').innerHTML = G.Icons.html(tb.dataset.tico, 40);
    }
    const box = $('set-body');
    box.setAttribute('aria-labelledby', 'set-tab-' + tab);
    // (v15-t) Al cambiar de apartado, las filas entran en cascada (si las animaciones de la interfaz están puestas).
    box.classList.remove('set-swap'); void box.offsetWidth; box.classList.add('set-swap');
    box.scrollTop = 0;
    if (tab === 'game') box.innerHTML = gameTab();
    else if (tab === 'sound') box.innerHTML = soundTab();
    else if (tab === 'gfx') box.innerHTML = gfxTab();
    else if (tab === 'ui') box.innerHTML = uiTab();
    else if (tab === 'ctl') box.innerHTML = ctlTab();
    else if (tab === 'a11y') box.innerHTML = a11yTab();
    else if (tab === 'acc') renderAccount(box);
    else {
      box.innerHTML = aboutTab();
      // ¿Hay versión de Windows? Se pregunta a GitHub y, si la hay, sale la fila.
      if (G.WindowsDL && G.WindowsDL.unknown()) G.WindowsDL.check().then(r => { if (r.ok && isOpen() && tab === 'about') keep(); });
    }
    wire(box);
  }

  function renderAccount(box) {
    const st = G.DB.guest ? 'guest' : G.DB.syncState;
    // Lo mismo que el punto de la barra de arriba (ui.js): se sube solo (db.js); aquí, además, Guardar.
    const SYNC = { ok: 'Guardado en la nube', syncing: 'Guardando…', pending: 'Pendiente de subir: se guarda solo en unos segundos',
                   offline: 'Sin conexión: se guardará en cuanto vuelva.', local: 'Guardado sólo en este navegador', guest: 'Invitado: no se guarda' };
    if (G.DB.guest) {
      box.innerHTML = section('Cuenta')
        + `<div class="acc-hero"><span class="ico-tile l round">${G.Icons.html('user', 34)}</span>`
        + '<div class="grow"><p>Estás jugando como <b>invitado</b>: tu progreso no se guarda al salir.</p></div></div>'
        + '<div class="set-acts"><button type="button" class="btn gold" id="set-login">Crear cuenta o entrar</button></div>'
        // (Bloque S, 08-12-2026) Qué ganas con una cuenta: antes, el resto de la pestaña se quedaba vacío.
        + section('Con una cuenta (gratis)')
        + list(...[['save', 'Tu progreso, a salvo', 'Pokémon, monedas, mejoras y logros se guardan en la nube y los tienes en cualquier aparato.'],
          ['friends', 'Amigos y cooperativo', 'Añade amigos por su apodo y jugad juntos hasta 4.'],
          ['medal1', 'Ranking', 'Tus mejores tiempos salen en la clasificación, en solitario y en grupo.']]
          .map(([ic, n, d]) => `<div class="list-row set-row acc-perk"><span class="ico-tile s">${G.Icons.html(ic, 30)}</span>${label(n, esc(d))}</div>`));
      return;
    }
    const nick = G.Social.me ? G.Social.me.name : (G.DB.user || '');
    const cloud = G.DB.mode === 'cloud', named = cloud && G.DB.nameAccount, mail = cloud ? G.DB.email : '';
    const MAIL = s => `<span class="set-val" translate="no">${esc(s)}</span>`;
    // Con qué cuenta has entrado: con otro Gmail sería otra partida (#139).
    const who = !cloud ? `<span class="set-val">${esc('Cuenta de este navegador')}</span>`
      : named ? `<span class="set-val">${esc('Cuenta con nombre y contraseña')}</span>` : MAIL(mail || 'Google');
    const row = (name, desc, val) => `<div class="list-row set-row set-kv">${label(name, desc && esc(desc))}${val}</div>`;
    box.innerHTML = section('Cuenta')
      // El apodo, en grande (es único y no se puede cambiar).
      + `<div class="acc-hero"><span class="ico-tile l round t-gold">${G.Icons.html('crown', 60)}</span>`
      + `<div class="grow"><p class="eyebrow">Apodo</p><b class="acc-nick" translate="no">${esc(nick)}</b><small>Es único y no se puede cambiar.</small></div></div>`
      + list(row('Has entrado con', cloud && !named ? 'Cuenta de Google. Con otro Gmail tendrías otra partida.' : '', who),
        named ? row('Gmail vinculado', G.DB.hasGoogle ? 'Si olvidas la contraseña, entra con Google.' : 'Vincúlalo para entrar con Google si olvidas la contraseña.',
          G.DB.hasGoogle ? MAIL(mail || 'Google') : '<button type="button" class="btn small" id="set-link">Vincular Gmail</button>') : '',
        row('Partida', cloud ? 'Se sube sola a la nube a los pocos segundos de cada cambio y al cerrar el juego. Si vas a cambiar de aparato, puedes guardar ya aquí.' : '',
          `<span class="set-val acc-sync"><i class="sync ${st}"></i><span>${esc(SYNC[st] || st)}</span></span>`))
      // Guardar: el único que queda (26-10-2026), por si acaso; dorado si hay algo sin subir.
      + `<div class="set-acts">${cloud ? `<button type="button" class="btn ${st === 'ok' ? 'ghost' : 'gold'}" id="set-save"${st === 'syncing' ? ' disabled' : ''}>Guardar</button>` : ''}
           <button type="button" class="btn" id="set-logout">Cerrar sesión</button></div>`
      // (03-11-2026) Resumen anónimo de cada partida para mejorar el juego (net/stats.js).
      + (cloud ? section('Datos de las partidas') + list(toggle('shareStats', 'Enviar un resumen anónimo de cada partida',
          'Para mejorar el juego: Pokémon, duración, ataques, daño y si juegas en móvil o PC. No incluye tu nombre ni tu cuenta.')) : '')
      + '<div class="acc-danger"><button type="button" class="btn danger" id="set-delete">Borrar cuenta</button></div>'
      + '<p class="note set-note" id="set-msg" role="alert"></p>';
  }

  function wire(box) {
    // Interruptores: se cambia el ajuste y la fila en su sitio.
    box.querySelectorAll('.set-switch[data-k]').forEach(b => {
      b.onclick = () => {
        const v = !cur(b.dataset.k);
        G.Settings.set(b.dataset.k, v);
        b.setAttribute('aria-checked', String(v));
        G.Audio.sfx('click');
      };
    });
    // Segmentos: el valor (número si lo es) y la opción encendida.
    box.querySelectorAll('.set-seg [data-k]').forEach(b => {
      b.onclick = () => {
        const v = b.dataset.v;
        G.Settings.set(b.dataset.k, isNaN(+v) ? v : +v);
        for (const o of b.parentElement.children) { o.classList.toggle('on', o === b); o.setAttribute('aria-checked', String(o === b)); }
        // (Con la calidad cambia el filtro de los Pokémon, si no lo has tocado: su interruptor, al día.)
        const ps = box.querySelector('.set-switch[data-k="pixSmooth"]');
        if (ps) ps.setAttribute('aria-checked', String(cur('pixSmooth')));
        G.Audio.sfx('click');
      };
    });
    // Volumen: la cifra y el relleno de la barra siguen al valor.
    box.querySelectorAll('input[data-vol]').forEach(r => {
      r.oninput = () => {
        G.Audio.setVolume(r.dataset.vol, r.value / 100);
        r.style.setProperty('--v', r.value + '%');
        const o = $(r.id + '-v'); if (o) o.textContent = r.value + ' %';
      };
      r.onchange = () => G.Audio.sfx('click');
    });
    const mute = $('set-mute'); if (mute) mute.onclick = toggleMute;
    const full = $('set-full'); if (full) full.onclick = toggleFull;
    const pv = $('set-pix-prev'); if (pv && G.PixFilter) G.PixFilter.preview(pv, (G.DB.save && G.DB.save.partner) || 25);
    const lay = $('set-layout'); if (lay) lay.onclick = () => G.LayoutUI.open();
    box.querySelectorAll('[data-bind]').forEach(b => { b.onclick = () => bindKey(b.dataset.bind); });
    const kr = $('set-keys-reset'); if (kr) kr.onclick = () => { stopBind(); keyMsg = ''; G.Input.resetKeys(); keep(); };
    box.querySelectorAll('[data-padbind]').forEach(b => { b.onclick = () => bindPad(b.dataset.padbind); });
    const pr = $('set-pad-reset'); if (pr) pr.onclick = () => { stopPadBind(); padMsg = ''; G.Pad.reset(); keep(); };
    box.querySelectorAll('[data-lang]').forEach(b => { b.onclick = () => { if (b.dataset.lang !== G.I18n.lang) G.I18n.set(b.dataset.lang); }; });
    const lo = $('set-login'); if (lo) lo.onclick = () => { close(); leave(); };
    const out = $('set-logout'); if (out) out.onclick = () => { close(); leave(); };
    // Cuenta: Guardar (sube ya lo pendiente; lo normal es que se suba solo) y vincular Gmail.
    const sv = $('set-save');
    if (sv) sv.onclick = async () => { sv.disabled = true; await G.UI.saveNow(); if (sv.isConnected) sv.disabled = false; };
    const lk = $('set-link');
    if (lk) lk.onclick = async () => {
      lk.disabled = true;
      const r = await G.DB.linkGoogle();
      if (!r.ok) { lk.disabled = false; $('set-msg').textContent = r.error; return; }
      G.UI.toast('¡Gmail vinculado! Si olvidas la contraseña, entra con Google.', 4500);
      if (isOpen() && tab === 'acc') keep();
    };
    const del = $('set-delete');
    if (del) del.onclick = async () => {
      const ok = await G.UI.confirmDelete();
      if (!ok) return;
      del.disabled = true;
      const r = await G.DB.deleteAccount(ok.pass);
      if (!r.ok) { $('set-msg').textContent = r.error; del.disabled = false; return; }
      close();
      G.UI.toast('Cuenta borrada');
      G.Audio.music(null);
      G.Flow.toLogin();
    };
  }

  /** Cerrar sesión (si estás en una partida, se abandona). */
  async function leave() {
    if (G.DB.guest && !(await G.UI.ask('Eres invitado: se perderá todo el progreso. ¿Salir?', { yes: 'Salir', danger: true }))) return;
    if (G.Game.state !== 'ui') G.Game.quit && G.Game.quit();
    G.Audio.music(null);
    G.DB.logout().then(() => G.Flow.toLogin());
  }

  return { init, open, close, get isOpen() { return isOpen(); } };
})();
