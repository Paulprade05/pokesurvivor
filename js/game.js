/* ============ game.js — flujo del juego y bucle principal ============
 *
 *   login ──> test de personalidad ──> menú ──> run ──> resumen ──> menú
 *                (sólo la 1ª vez)          │
 *                                          ├─ Pokémon (colección)
 *                                          ├─ Mejoras
 *                                          └─ Gacha
 *
 * Estados del bucle: 'ui' (menús, con el mundo de fondo), 'playing',
 * 'levelup', 'choice' (vínculo u objeto), 'held' (grupo: otro elige o el
 * anfitrión no responde), 'paused', 'over'.
 *
 * Cooperativo (G.Coop.active): el anfitrión lleva enemigos, objetos y
 * experiencia; cada uno su Pokémon. La pausa no para el juego, las cartas de
 * nivel esperan a que elijan todos y un compañero caído se levanta si otro
 * se queda a su lado. Ver net/coop.js.
 */
G.Game = (() => {
  let cv, ctx, dpr = 1, w = 0, h = 0;
  let state = 'ui';
  let time = 0, last = 0, pendingLevels = 0;
  let pl = null;
  let caught = [];          // shinies conseguidos en esta run
  let biome = -1;
  let leaving = false;      // recarga a propósito (allowLeave): el navegador no pregunta

  const st = { get time() { return time; } };

  // ---------------- arranque ----------------

  function init() {
    cv = document.getElementById('game');
    // (fps-tecnologia, 14-11-2026) Con el motor WebGL2 (Ajustes › Gráficos, o ?gl=1), el mismo dibujo por la GPU en lotes
    // (core/gl2d.js); sin WebGL2, o si no arranca, el Canvas 2D de siempre.
    ctx = (G.GL2D && G.GL2D.create(cv)) || cv.getContext('2d');
    G.Settings.on((k, v) => { if (k === 'autoDown' && G.Game.state === 'playing') G.UI.toast(v === 0 ? 'Calidad bajada al mínimo para ir más fluido' : 'Calidad bajada para ir más fluido', 3500); });
    G.Settings.on(k => { if (k === 'glDraw') G.UI.toast('El motor de dibujo cambia al recargar la página', 3000); });
    resize();
    addEventListener('resize', resizeSoon);
    G.Settings.on(k => { if (k === 'eco' || k === 'quality') resize(); });      // ahorro de energía y Máxima: cambian la resolución
    // (Zoom) Cambiado en Ajustes con la partida en pausa: al volver, va hacia él.
    G.Settings.on(k => { if (k === 'zoom' && pl && state !== 'over' && state !== 'menu') G.Camera.setZoom(G.Settings.get('zoom')); });
    // iPhone: al girarlo o al abrirlo desde la pantalla de inicio avisa del
    // cambio ANTES de recolocar la página, y con esas medidas viejas el juego
    // se quedaba estirado. Se vuelve a medir cuando el lienzo cambia de verdad
    // (ResizeObserver) y, por si acaso, un poco después de cada aviso.
    addEventListener('orientationchange', resizeSoon);
    if (window.visualViewport) visualViewport.addEventListener('resize', resizeSoon);
    if (window.ResizeObserver) { cvRO = new ResizeObserver(() => resize()); cvRO.observe(cv); }
    G.Touch.init(cv);
    // En móvil: al cambiar de app o al girarlo, la partida se pausa (ver checkOrientation).
    document.addEventListener('visibilitychange', () => { if (document.hidden) autoPause(); else gfxCheckT = 0; });
    // (Calidad de vida, 08-12-2026) En PC, también al cambiar de ventana (Alt+Tab, clic en otro programa o en la otra
    //  pantalla): la pestaña sigue a la vista y antes la partida seguía sin ti. Se apaga en Ajustes > Accesibilidad.
    addEventListener('blur', () => { if (!G.Settings.touch && G.Settings.get('blurPause')) autoPause(); });
    // (Calidad de vida, 08-12-2026) Se desconecta el mando (pilas, cable) y no queda otro: pausa, como en las consolas.
    addEventListener('gamepaddisconnected', () => {
      const any = navigator.getGamepads && [...navigator.getGamepads()].some(p => p && p.connected);
      if (!any) autoPause();
    });
    bindCanvas();
    // Continuar: en grupo la pausa no para nada, sólo se cierra (sin saltarse
    // la espera si otro está eligiendo o el anfitrión no responde).
    G.RunUI.wirePause(resumeSoon, quitRun);
    // Recargar o cerrar la pestaña en plena partida: el navegador pregunta antes.
    addEventListener('beforeunload', e => {
      if (leaving || !pl || state === 'ui' || state === 'over') return;
      e.preventDefault();
      e.returnValue = '';
    });
    Backdrop.init();
    last = performance.now();
    requestAnimationFrame(loop);
  }

  /*
   * (iPhone: pantalla negra, 01-11-2026) Safari en iOS tiene un tope de memoria para todos los lienzos
   * juntos; al pasarlo, los nuevos salen sin dibujo y el fotograma fallaba antes de pintar nada (negro).
   * Esto suelta todo lo que se puede volver a hacer: copias blancas, chunks horneados y los lienzos de Ultra.
   */
  let ctxLost = false, purgedAt = -1e9, cvRO = null;
  // (iPhone: pantalla negra, 01-11-2026) Si el navegador tira la memoria del lienzo (sin memoria, o al volver
  // de otra app), el lienzo queda en negro hasta «contextrestored». Mientras, en pausa; al volver, todo lo
  // horneado se suelta (se vuelve a hornear) y se reajusta el tamaño.
  function bindCanvas() {
    cv.addEventListener('contextlost', e => { e.preventDefault(); onCtxLost(); });
    cv.addEventListener('contextrestored', onCtxBack);
    // (13-11-2026) Zoom con la rueda del ratón en la partida (camera.js: ×0,85 a ×1,25, suave, y se guarda en los
    // ajustes). Sólo sobre el lienzo y jugando: con un menú abierto, la rueda es del menú (va a lo que tiene encima).
    let zoomSave = 0;
    cv.addEventListener('wheel', e => {
      if (state !== 'playing' || !pl) return;
      e.preventDefault();
      const d = Math.max(-1, Math.min(1, e.deltaY * (e.deltaMode === 1 ? 33 : 1) / 100));
      G.Camera.setZoom(G.Camera.zoomTo * Math.exp(-d * 0.07));
      clearTimeout(zoomSave);
      zoomSave = setTimeout(() => G.Settings.set('zoom', Math.round(G.Camera.zoomTo * 100) / 100), 400);
    }, { passive: false });
  }
  function purgeGfx(emptied = false) {
    const now = performance.now();
    if (now - purgedAt < 500) return;      // una vez cada medio segundo como mucho (si no, rehornear sin parar)
    purgedAt = now;
    G.Sprites.purge();
    G.World.purge();
    D3.free();
    Bloom.free();
    G.Ultra3D.free();
    if (G.Village && G.Village.release) G.Village.release();    // (1.5, bloque A: la aldea, si se quedó montada en PC)
    // (iPhone: ataques invisibles, 02-11-2026) También los sprites guardados de ataques y avisos.
    G.VFX.purge();
    G.Pickups.purge();
    G.Ambient.purge();
    G.Atmos.purge();
    G.Hazards.purge();
    G.Combat.purgeWebs();
    // (Vaciados por Safari: también árboles, rocas y hierba repintados, los dibujos de los ataques y los degradados del HUD.)
    if (emptied) { G.Tileset.purge(); G.Tiles.clearProps(); G.Icons.purge(); G.HUD.purge(); }
  }

  // (iPhone: ataques invisibles, 02-11-2026) Safari puede vaciar los lienzos guardados sin avisar (sin el
  // evento contextlost): un testigo de 1×1 se mira cada 1,5 s y al volver a la app; si se ha vaciado,
  // se suelta todo lo guardado y se vuelve a pintar.
  // (Rendimiento, 13-11-2026) Leer el testigo obliga a esperar a que la GPU acabe todo lo pendiente: medido en Chrome, fotogramas
  // de 0,5 a 3 s cada 1,5 s (los tirones de las grietas y las hordas). El vaciado sin aviso es de Safari en iOS: sólo allí se mira
  // seguido; en los demás, sólo al volver a la pestaña (visibilitychange pone gfxCheckT a 0), donde ya hay un tirón de todos modos.
  let gfxCheckT = 0;
  function gfxCheck(real) {
    if ((gfxCheckT -= real) > 0) return;
    gfxCheckT = G.U.IOS ? 1.5 : Infinity;
    if (G.U.canvasAlive()) return;
    G.U.gfxLog('vaciado', gfxState());
    purgedAt = -1e9; purgeGfx(true); Backdrop.stale();
  }

  /** Lo que conviene saber de un fallo de dibujo (para G.U.gfxLog). */
  function gfxState() {
    const u = !!G.Camera.persp;
    return 'min ' + (time / 60).toFixed(1) + ' calidad ' + G.Settings.get('quality') + (u ? ' 3d ' + (G.Ultra3D.on() ? 1 : 0) : '') + ' lienzo ' +
           cv.width + '×' + cv.height + ' enemigos ' + (G.EnemyMgr.all ? G.EnemyMgr.all().length : 0) + ' bioma ' + G.World.biome;
  }

  /*
   * (Pantalla negra, 06-11-2026) El vigilante. Lo que vio el dueño en su iPhone: la partida sigue, HUD y FPS (que son
   * parte de este lienzo) se pintan, y debajo todo es negro puro: ni el mapa, ni tu Pokémon, ni nada, y sin ningún error.
   * Por eso nada de lo de antes saltaba: el lienzo no estaba perdido y ningún fotograma fallaba. Hace lo único que no
   * depende de saber la causa: mirar de verdad unos píxeles del mundo justo antes de pintar el HUD (blackWatch) y, si
   * sale negro o vacío, rehacer el dibujo por pasos sin tocar la partida (rescue), apuntándolo (G.U.gfxLog).
   * Sólo en iOS: en Chrome leer el lienzo a menudo lo pasa a la CPU, y allí no se ha visto este fallo.
   */
  let bwOn = G.U.IOS, bwNext = 0, bwHits = 0, bwStep = 0, bwWorld = '', rescueDue = null;
  const BW_EVERY = 2000, BW_AGAIN = 300, BW_HITS = 3, BW_WAIT = 1500, BW_MAX = 6;

  /** 'ok', 'negro' (opaco y negro), 'vacio' (transparente) o null si no se puede leer. */
  function readWorld(c = ctx, v = cv) {
    try {
      let black = 0, empty = 0;
      for (const k of [0.22, 0.5, 0.78]) {
        const d = c.getImageData(0, Math.floor(v.height * k), v.width, 1).data;
        for (let i = 0; i < d.length; i += 64) {
          if (d[i + 3] < 16) empty++;
          else if (d[i] + d[i + 1] + d[i + 2] > 9) return 'ok';
          else black++;
        }
      }
      return black >= empty ? 'negro' : 'vacio';
    } catch (e) { return null; }      // (file://: no deja leer)
  }

  /*
   * (Ambientación, 06-11-2026) La niebla, el anochecer y el tinte del clima aclaran el negro: leídos encima, un mundo perdido daría «ok».
   * Por eso en el fotograma que toca mirar se lee también el suelo antes de esas capas. Sobre el mundo de verdad nada de esto sale negro: los
   * mapas más oscuros tienen tonos mucho más claros que el umbral (ver readWorld) y la penumbra de los muros no pasa del 62 %.
   */
  let bwFloor = null, bwDue = false;
  function watchFloor(c, v) { if (bwDue && state === 'playing') bwFloor = readWorld(c, v); }

  /** Justo antes del HUD. Una vez cada BW_EVERY ms; con sospechas, más seguido. */
  function blackWatch() {
    if (!bwDue) return;                      // (se decide al empezar el fotograma: las dos lecturas, del mismo)
    bwDue = false;
    const now = performance.now();
    if (state !== 'playing' || G.Judgment.cinematic || G.Rift.traveling) { bwHits = 0; bwNext = now + BW_EVERY; return; }
    let seen = readWorld();
    if (seen === 'ok' && bwFloor && bwFloor !== 'ok') seen = bwFloor;     // (arriba hay color, pero es la niebla sobre un mundo perdido)
    bwFloor = null;
    if (seen === null) { bwOn = false; return; }
    if (seen === 'ok') {
      if (bwStep) {
        G.U.gfxLog('recuperado', 'paso ' + bwStep + ' ' + gfxState());
        G.UI.toast('Dibujo recuperado', 2500);
      }
      bwHits = 0; bwStep = 0; bwNext = now + BW_EVERY;
      return;
    }
    bwNext = now + BW_AGAIN;
    if (++bwHits < BW_HITS) return;
    bwHits = 0;
    rescueDue = seen;                 // (al empezar el siguiente fotograma: aquí a medio dibujar no se puede tocar el lienzo)
    bwNext = now + (bwStep + 1 >= BW_MAX ? 30000 : BW_WAIT);
  }

  /**
   * Rehace el dibujo sin tocar la partida. Cada vez que siga igual, un paso más:
   *  1) números arreglados y todo lo guardado en lienzos, soltado (se vuelve a pintar),
   *  2) además, este lienzo vaciado (el mismo elemento, con su contexto como nuevo),
   *  3) en adelante, un lienzo nuevo en su sitio.
   * bwWorld (qué había antes de la viñeta) dice dónde está el fallo: si ya era negro, en el mundo; si no, en lo de encima.
   */
  function rescue(seen) {
    bwStep++;
    G.U.gfxLog('negro', seen + ' antes-de-velos ' + bwWorld + ' paso ' + bwStep + ' ' + gfxState());
    saneView();
    purgedAt = -1e9; purgeGfx(true); Backdrop.stale();
    if (bwStep === 2) wipeCanvas();
    else if (bwStep >= 3) remakeCanvas();
  }

  /** Vacía el lienzo y su estado (también los ctx.save() sin su restore de un fotograma cortado). */
  function wipeCanvas() {
    const W = cv.width;
    cv.width = W;
    Backdrop.stale();
  }

  /** Cambia el lienzo del juego por uno nuevo, en el mismo sitio y con lo mismo que escuchaba. */
  function remakeCanvas() {
    const nv = cv.cloneNode(false), nx = (G.GL2D && G.GL2D.on && G.GL2D.create(nv)) || nv.getContext('2d');
    if (!nx) { G.U.freeCanvas(nv); return false; }     // (sin memoria de lienzos: se sigue con el que hay)
    const old = cv;
    if (cvRO) cvRO.unobserve(old);
    old.replaceWith(nv);
    cv = nv; ctx = nx;
    G.U.freeCanvas(old);
    bindCanvas();
    G.Touch.bind(cv);
    if (cvRO) cvRO.observe(cv);
    dpr = 0; resize();
    return true;
  }

  /*
   * Posición de tu Pokémon y de la cámara. Un NaN aquí (una división entre 0 en algún empujón) deja la pantalla sin
   * mundo y ya no se arregla solo: el lienzo ignora la cámara y nada «se ve». Se vuelve al último sitio bueno.
   */
  let goodX = 0, goodY = 0;
  function saneView() {
    if (!pl) return;
    const c = G.Camera, fin = Number.isFinite;
    if (fin(pl.x) && fin(pl.y)) { goodX = pl.x; goodY = pl.y; }
    else { G.U.gfxLog('nan', 'jugador ' + gfxState()); pl.x = goodX; pl.y = goodY; }
    if (!fin(c.x) || !fin(c.y)) { G.U.gfxLog('nan', 'camara ' + gfxState()); c.x = pl.x; c.y = pl.y; }
    if (!fin(c._sx) || !fin(c._sy) || !fin(c.shake)) { c._sx = c._sy = c.shake = 0; }
    if (!(c.scale > 0) || !fin(c.w) || !fin(c.h)) { G.U.gfxLog('nan', 'escala ' + gfxState()); c.resize(w, h, dpr); }
  }

  function onCtxLost() { if (ctxLost) return; ctxLost = true; G.U.gfxLog('perdido', gfxState()); autoPause(); purgedAt = -1e9; purgeGfx(); }
  function onCtxBack() { if (!ctxLost) return; ctxLost = false; purgedAt = -1e9; purgeGfx(); dpr = 0; resize(); }

  function resize() {
    // Resolución interna como mucho ×1,5: en pantallas ×2 dibujar el doble de
    // píxeles era de lo que más costaba, y con el pixel art no se nota.
    // Con «Ahorro de energía», ×1 (menos calor y batería en portátiles y móviles).
    // (12-11-2026) Con la calidad Máxima (PC), hasta ×2: texto, HUD y bordes nítidos en pantallas de alta densidad.
    const d0 = Math.min(G.Settings.get('eco') ? 1 : G.Settings.max ? 2 : 1.5, window.devicePixelRatio || 1);
    // (Rendimiento, 13-11-2026) Con la calidad Auto, si la partida va lenta, menos resolución (ver Dyn): nunca por debajo de ×1.
    const d = d0 > 1 && Dyn.k < 1 && G.Settings.get('quality') === 'auto' ? Math.max(1, Math.round(d0 * Dyn.k * 8) / 8) : d0;
    const cw = cv.clientWidth, ch = cv.clientHeight;
    if (!cw || !ch) return;
    G.Touch.resetSafe();
    if (cw === w && ch === h && d === dpr && cv.width === Math.round(cw * d) && cv.height === Math.round(ch * d)) { checkOrientation(); return; }
    dpr = d; w = cw; h = ch;
    cv.width = Math.round(w * dpr);
    cv.height = Math.round(h * dpr);
    G.Camera.resize(w, h, dpr);
    Backdrop.stale();                // el lienzo se ha borrado: el fondo del menú se repinta
    checkOrientation();
  }
  /*
   * (Rendimiento, 13-11-2026) Resolución dinámica, sólo con la calidad Auto: si la partida va por debajo del 80 % de su
   * ritmo (el tope de FPS o la pantalla) 3 s seguidos, la resolución interna baja un escalón (×0,85, y luego ×0,7 del
   * normal; nunca por debajo de ×1). Lo que más cuesta al dibujar son los píxeles, y con el pixel art casi no se nota.
   * No vuelve a subir hasta la siguiente partida: subir y bajar sin parar daría tirones (cambiar el tamaño del lienzo
   * lo vacía). Auto ya bajaba antes las partículas (Settings.sample): esto va después, cuando eso no basta.
   */
  const Dyn = { k: 1, slowT: 0, acc: 0, n: 0, rate: 60,
    reset() { if (this.k !== 1) { this.k = 1; resize(); } this.slowT = 0; this.acc = 0; this.n = 0; },
    sample(real) {
      if (G.Settings.get('quality') !== 'auto' || G.Settings.get('eco') || !(real > 0) || real > 0.5) return;
      this.acc += real; this.n++;
      if (this.acc < 1) return;
      const fps = this.n / this.acc;
      this.acc = 0; this.n = 0;
      // El ritmo que debería llevar: el tope, o lo que da la pantalla (lo más rápido visto, hasta 240).
      const cap = fpsCap();
      this.rate = cap || Math.min(240, Math.max(this.rate * 0.995, fps));
      if (fps >= this.rate * 0.8) { this.slowT = 0; return; }
      if (++this.slowT < 3 || this.k <= 0.7 || G.Settings.autoLevel > 0) return;
      this.slowT = 0;
      this.k = this.k > 0.9 ? 0.85 : 0.7;
      resize();
    }
  };
  /** (Rendimiento, 13-11-2026) Tope de FPS (Ajustes › Gráficos): 60 de serie, 30, o 0 = sin tope. */
  function fpsCap() { const v = +G.Settings.get('fpsCap'); return v > 0 ? v : 0; }
  let seenW = 0, seenH = 0;   // tamaño de la ventana visto en el último fotograma (el primero lo apunta)
  let resizeTs = [];
  function resizeSoon() {
    resize();
    resizeTs.forEach(clearTimeout);
    resizeTs = [100, 350, 800].map(ms => setTimeout(resize, ms));
  }

  /**
   * Se juega de pie y tumbado. Si el móvil se gira en plena partida, el jugador
   * está recolocando las manos: se suelta el joystick y, en solitario, se pausa.
   */
  let tall = null;                   // ¿en vertical? (null: aún sin medir)
  function checkOrientation() {
    const now = h > w;
    if (tall !== null && now !== tall && G.Touch.active) autoPause();
    tall = now;
  }

  /** Pausa sola (sólo en solitario: en grupo los demás siguen). */
  function autoPause() {
    G.Touch.reset();
    if (cdT && state === 'paused') { cdStop(); G.RunUI.showPause(); return; }   // (en plena cuenta atrás: otra vez a la pausa)
    if (state === 'playing' && !G.Coop.active) { state = 'paused'; G.RunUI.showPause(); }
  }

  /*
   * (Calidad de vida, 08-12-2026) Al continuar tras la pausa, cuenta atrás 3, 2, 1 (1,2 s) con el juego aún parado, para no
   * llevarte un golpe nada más volver. Ajuste resumeCount (Ajustes › Accesibilidad). Esc o P durante la cuenta, a la pausa.
   * En grupo la pausa no para nada: sin cuenta.
   */
  let cdT = 0, cdEl = null;
  function cdStop() {
    clearTimeout(cdT); cdT = 0;
    if (cdEl) { cdEl.remove(); cdEl = null; }
  }
  function resumeSoon() {
    G.UI.hideAll();
    cdStop();
    if (state !== 'paused') return;
    if (G.Coop.active || !G.Settings.get('resumeCount')) { state = 'playing'; return; }
    cdEl = document.createElement('div');
    cdEl.className = 'resume-cd';
    cdEl.setAttribute('aria-live', 'assertive');
    cdEl.style.cssText = 'position:fixed;inset:0;display:grid;place-items:center;pointer-events:none;z-index:60;' +
      'font-family:Grenze,serif;font-weight:800;font-size:min(24vw,150px);color:#fff;text-shadow:0 4px 0 #1d2b1a,0 0 24px rgba(0,0,0,.6)';
    document.body.appendChild(cdEl);
    let n = 3;
    const step = () => {
      if (state !== 'paused' || G.UI.isOpen('scr-pause')) { cdStop(); return; }
      if (n === 0) { cdStop(); state = 'playing'; return; }
      cdEl.textContent = n--;
      G.Audio.sfx('select');
      cdT = setTimeout(step, 400);
    };
    step();
  }

  /** Pausa/continúa (tecla Esc o P, o el botón de pausa del móvil). */
  let holdBy = [];                   // grupo: quién está eligiendo fusión (todo parado)
  let encMine = false;               // la pantalla de un encuentro abierta ha parado la partida (encounterHold)

  function togglePause() {
    // En grupo la pausa no para el juego (los demás siguen jugando).
    if (G.Coop.active) {
      if (G.UI.isOpen('scr-pause')) { G.UI.hide('scr-pause'); return; }   // también en espera ('held')
      if (state !== 'playing') return;
      G.RunUI.showPause(true); G.Audio.sfx('pause');
      return;
    }
    if (state === 'playing') { state = 'paused'; G.RunUI.showPause(); G.Audio.sfx('pause'); }
    else if (state === 'paused' && cdT) { cdStop(); G.RunUI.showPause(); G.Audio.sfx('pause'); }
    else if (state === 'paused') resumeSoon();
  }

  // ---------------- run ----------------

  /** @param coop  { seed, host, members } para una partida en grupo */
  function startRun(coop = null) {
    cdStop();
    holdBy = []; awayBy = null; encMine = false;
    Dyn.reset();                             // (rendimiento: cada partida empieza con la resolución de siempre)
    irisT = performance.now();                // (pulido 12-11-2026) la partida se abre en círculo desde tu Pokémon
    // (13-11-2026) Si vienes del portal de la aldea (su animación de entrada), se abre desde su destello de luz.
    irisLight = !!(G.Village && G.Village.takeFlash && G.Village.takeFlash());
    if (G.Village) G.Village.sleep();       // (la aldea del menú suelta su WebGL: se rehace al volver)
    const save = G.DB.save;
    // (1.5, bloque W) Modo de la partida (systems/modes.js): normal, sin fin o el desafío del día. El desafío pone ya
    //  Math.random con su semilla (antes de sortear jefes y elenco) y trae su Pokémon, su mapa y su giro.
    const M = G.Mode.begin(coop), day = M.day;
    // Se empieza con la primera fase de su línea (24-10-2026: evoluciona en la
    // partida, ver G.Evo en systems/mons.js), con la naturaleza del que elegiste.
    // mon.dex sigue siendo el elegido: sus mejoras, MT, atajos y récords.
    const chosen = day ? day.dex : save.partner;
    const mon = G.Mons.formFor(chosen, G.Evo.base(chosen));
    // (En el desafío, sin Mejoras: todos con lo mismo.)
    const perks = G.Upgrades.perks(day ? {} : G.DB.upgradesOf(chosen));

    G.UI.hideAll();
    G.UI.chrome(false);
    G.FX.clear();
    G.Projectiles.clear();
    G.Combat.clearFields();
    G.EnemyMgr.clear();
    G.Pickups.clear();
    G.Spawner.reset();
    G.Director.reset();
    G.Rift.reset();
    G.Judgment.reset();
    G.Events.reset();
    G.Encounters.reset();
    G.EncounterUI.reset();
    G.Companion.reset();
    if (G.Curse) G.Curse.reset();
    G.Weather.reset();
    G.Path.clear();
    G.Hazards.clear();
    G.World.reset(coop ? coop.seed : day ? day.world : Math.floor(Math.random() * 1e6));
    G.Explore.reset();                      // (1.5, bloque K) el mapa de la pausa, sin nada descubierto
    G.Ambient.reset();
    G.Atmos.reset();
    G.World.setBiome(0, true);
    biome = 0;
    time = 0; pendingLevels = 0;
    runReal = performance.now(); tampered = false; ticketT = 0;

    pl = new G.Player(mon, perks, !day && !!save.partnerShiny && G.DB.ownsShiny(chosen));
    G.Evo.start(pl, chosen);
    pl.buildDex = chosen;                     // (la build que planeaste con él: systems/build.js; se mira en vivo)
    G.EvoUI.clear();
    pl.setAbility(G.Mons.abilityOf(chosen).id);
    banked = { t1: 0, t10: 0 };
    caught = [];
    // Atajos: movimientos con hueco fijo (save.pbind[dex] = [id del 1, id del 2, ...]),
    // antes de aprender nada: addMove ya los coloca.
    (save.pbind && save.pbind[mon.dex] || []).forEach((id, i) => { if (id) pl.bind[id] = i; });
    pl.addMove(day ? G.baseStartOf(mon.dex) : G.startMoveOf(mon.dex));
    // Mejora "Veto": movimientos que no quieres que te salgan.
    pl.banned = new Set((save.pban && save.pban[mon.dex] || []).slice(0, perks.bans));
    // Mejora "Repertorio": un segundo movimiento de ataque, el elegido con
    // "Segundo movimiento inicial" o, si no, al azar.
    if (perks.startMoves >= 2) {
      const pick2 = G.startMove2Of(mon.dex);
      const pool = G.Moves.poolFor(mon).filter(id => !pl.hasMove(id) && !pl.banned.has(id) && !G.Moves.nonAttacking(G.Moves.BY_ID[id].kind));
      if (pick2 && !pl.hasMove(pick2)) pl.addMove(pick2);
      else if (pool.length) pl.addMove(G.U.pick(pool));
      pl.setActive(0);
    }
    // (1.5, bloque W) El giro del desafío de hoy (antes de las clásicas: así se ve en «al empezar»).
    if (day) day.twist.apply(pl);
    // (1.5, bloque E) Sus estadísticas clásicas al empezar, ya con las Mejoras (la pausa y el resumen: «al empezar → ahora»).
    pl.cl0 = G.Classic.of(pl);

    if (coop) {
      G.Coop.begin(coop, pl, coopApi);
      G.Social.setPlaying(true);
    }
    G.Camera.x = pl.x; G.Camera.y = pl.y; G.Camera.shake = 0;
    // Hojas de sprites locales: el compañero (las de su siguiente fase, en evoTick).
    G.Sprites.preload([pl.form], 8000, pl.shinyWant);
    evoT = 0;
    G.Audio.music(G.BIOME_MUSIC[0]);
    // Para el ranking: el servidor apunta cuándo empieza la partida (anti-trampas).
    // (Sin fin y el desafío no suben al ranking: no hace falta.)
    if (!coop || G.Coop.isHost) { if (M.mode === 'normal') G.Ranking.runStarted(coop ? 'g' : 's'); }
    deathT = 0;
    G.Camera.setZoom(G.Settings.get('zoom'));          // (el zoom guardado; en el menú, ×1)
    G.Camera.stepZoom(0, true);

    state = 'playing';
    // Primera partida con el móvil de pie: un consejo, sin parar nada (sólo aquí, no se manda).
    if (G.Touch.active && h > w && !G.Settings.get('tipVert')) {
      G.Settings.set('tipVert', true);
      G.Spawner.say('Consejo: también puedes jugar con el móvil en horizontal', 4, true);
    }
    // «Empiezas como Charmander…» (los avisos van en cola: si hay consejo, sale después).
    G.EvoUI.startHint(pl);
    if (M.mode === 'endless') G.Spawner.say(G.T('Modo sin fin: no hay Sentencia, la dificultad no para de subir'), 4, true);
    else if (day) G.Spawner.say(G.I18n.f('Desafío del día: {x}', G.T(day.twist.name) + ' (' + G.T(day.twist.desc) + ')'), 5, true);
    // (v15, bloque Z) La dificultad: la del anfitrión en grupo (cfg.diff) o la elegida al pulsar Jugar; sus premios, a tu jugador.
    if (G.Difficulty) {
      G.Difficulty.begin(pl, coop ? coop.diff : M.mode === 'daily' ? 'normal' : null);   // (el desafío del día, igual para todos: siempre normal)
      if (G.Difficulty.id() !== 'normal') G.Spawner.say(G.I18n.f('Dificultad: {x}', G.Difficulty.name()), 3, true, { col: G.Difficulty.col() });
    }
    // Registro de la partida (core/registro.js): lo que pasa en ella, para estudiarla luego.
    try { G.Reg.start(pl, { chosen, coop, upg: day ? {} : G.DB.upgradesOf(chosen), seed: G.World.seed, mode: M.mode }); }
    catch (e) { console.error('[Game] no se pudo empezar el registro:', e); }
    // (1.5, bloque P) Mejora «Suerte y maldición»: la suerte, tuya; la maldición, del grupo.
    if (perks.fortune) G.Fortune.add(pl, perks.fortune);
    // En cooperativo, la del anfitrión, que viaja en el arranque (cfg.curse, social-ui.js): cada uno la pone y se da sus premios.
    const curse0 = coop ? (coop.curse | 0) : (perks.curse | 0);
    if (curse0 && G.Curse) G.Curse.setLevel(curse0, true);
    bwNext = performance.now() + 4000; bwHits = 0; bwStep = 0; goodX = pl ? pl.x : 0; goodY = pl ? pl.y : 0;
  }

  // ---------------- evoluciones en partida (24-10-2026) ----------------

  /*
   * G.Evo (systems/mons.js) dice qué toca: evolucionar ya, sacar su piedra al
   * suelo (la coges y evoluciona) o elegir rama con una carta (la partida se
   * para; en grupo, para todos, como con los vínculos). En grupo cada uno
   * evoluciona el suyo y los demás lo ven por su envío (coop.js, la fase).
   */
  let evoT = 0;
  function evoTick(dt) {
    if (!pl || !pl.evo) return;
    G.EvoUI.tick(dt);
    const got = G.EvoUI.itemTick(dt, pl);
    if (got) { evolveTo(got); return; }
    // Las hojas de la siguiente fase, a mano (las que no se usan en un rato se sueltan).
    // Con rama (Eevee: 8), sólo la de quieto (la carta); la que elijas, al evolucionar.
    if ((evoT -= dt) <= 0) {
      evoT = 10;
      const o = G.Evo.options(pl);
      if (o.length === 1) G.Sprites.preload(o, 8000, pl.shinyWant);
      else for (const d of o) G.Sprites.sheet(d, 'Idle', pl.shinyWant);
    }
    const r = G.Evo.tick(pl, dt);
    if (!r) return;
    if (r.choose) offerEvo(r.choose);
    else if (r.item) { G.Sprites.preload([r.item], 8000, pl.shinyWant); G.EvoUI.dropItem(pl, r.item, r.it); }
    else if (r.dex) evolveTo(r.dex, r.via);
  }

  function evolveTo(dex, via = '') {
    if (!pl || !G.DEX_BY[dex]) return;
    const from = pl.form;
    try {
      G.Sprites.preload([dex], 8000, pl.shinyWant);
      pl.evolve(G.Mons.formFor(pl.dex, dex));
      G.Evo.advance(pl, dex);
      G.EvoUI.evolved(pl, from, dex, via);
    } catch (e) {
      console.error('[Game] fallo al evolucionar:', e);
      G.Evo.advance(pl, dex);          // que no lo intente en cada fotograma
    }
  }

  /** Rama (Eevee...): se elige con una carta; mientras, todo parado. */
  function offerEvo(opts) {
    if (!pl || pl.dead || state !== 'playing') return;
    if (['scr-bond', 'scr-pause', 'scr-item', 'scr-levelup', 'scr-encounter'].some(G.UI.isOpen)) return;   // se vuelve a mirar en un momento
    state = 'choice';
    pl.evo.wait = opts;
    if (G.Coop.active) G.Coop.holdStart();
    const end = () => {
      if (pl && pl.evo) pl.evo.wait = null;
      if (state === 'choice') state = holdBy.length ? 'held' : 'playing';
      if (G.Coop.active) G.Coop.holdEnd();
      afterLevelUp();
    };
    try {
      G.Audio.sfx('levelup');
      G.EvoUI.showChoice(pl, opts, dex => { try { evolveTo(dex); } finally { end(); } });
    } catch (e) {
      console.error('[Game] no se pudo abrir la elección de evolución:', e);
      G.EvoUI.closeChoice();
      evolveTo(opts[0]);
      end();
    }
  }
  /**
   * Megaevolución con dos megas (Charizard y Mewtwo: X e Y): se elige con la misma carta que
   * las ramas; mientras, todo parado. cb(id) al elegir. → false si no se puede abrir ahora.
   */
  let megaPick = false, pickCancel = null;
  function offerMega(ids, cb) { return offerCard((done) => G.EvoUI.showMega(pl, ids, done), cb, null, 'mega'); }
  /**
   * (07-12-2026) Tipo del movimiento Z, cuando tienes listos los de dos cristales o más (combat.js, zTick):
   * la misma carta; cur, el que va ahora. cb(tipo) al elegir; si se cierra sin elegir, onCancel.
   */
  function offerZ(types, cur, cb) {
    return offerCard((done) => G.EvoUI.showZ(pl, types, cur, done), cb,
      () => { if (pl && pl.z && !pl.z.pick) pl.z.ask = types; }, 'tipo Z');
  }
  function offerCard(show, cb, onCancel, what) {
    if (!pl || pl.dead || state !== 'playing' || G.EvoUI.isOpen()) return false;
    if (['scr-bond', 'scr-pause', 'scr-item', 'scr-levelup', 'scr-encounter'].some(G.UI.isOpen)) return false;
    state = 'choice';
    megaPick = true; pickCancel = onCancel;
    if (G.Coop.active) G.Coop.holdStart();
    const end = () => {
      megaPick = false; pickCancel = null;
      if (state === 'choice') state = holdBy.length ? 'held' : 'playing';
      if (G.Coop.active) G.Coop.holdEnd();
      afterLevelUp();
    };
    try {
      G.Audio.sfx('confirm');
      show(id => { try { cb(id); } finally { end(); } });
    } catch (e) {
      console.error('[Game] no se pudo abrir la elección de ' + what + ':', e);
      G.EvoUI.closeChoice();
      end();
      return false;
    }
    return true;
  }

  /** Cierra la carta de rama (o la de la mega) sin elegir: la de rama vuelve a salir enseguida; la mega sigue lista. */
  function cancelEvo() {
    if (!G.EvoUI.isOpen()) return;
    G.EvoUI.closeChoice();
    if (megaPick) { megaPick = false; const c = pickCancel; pickCancel = null; if (c) c(); }
    else if (pl && pl.evo) pl.evo.wait = null;
    if (G.Coop.active) G.Coop.holdEnd();
  }

  function quitRun() {
    cdStop();
    if (G.Coop.active) { try { G.Coop.leave(); } catch (e) { console.error('[Game] fallo al salir del grupo:', e); } }
    endRun(false);
  }

  /** Todos los jugadores de la partida (tú primero). */
  function everyone() { return G.Coop.active ? G.Coop.players() : [pl]; }

  /** Experiencia que hace falta para el siguiente nivel (cofres con candado). */
  function levelXp() {
    if (!pl) return 20;
    const k = (G.Coop.active ? G.Coop.xpFactor() : 1) * (pl.xpMul || 1);
    return Math.ceil((pl.xpNext - pl.xp + 1) / k);
  }

  // Destello de pantalla completa (viaje a la grieta).
  let flashT = 0, flashDur = 1, flashCol = '#fff';
  // (Pulido 12-11-2026: transiciones) Al empezar, la pantalla se abre en un círculo suave desde tu Pokémon.
  const IRIS = 750;
  let irisT = 0, irisLight = false;    // cuándo empezó (ms); 0: nada. irisLight: desde el destello del portal (claro)
  function drawIris() {
    const k = Math.min(1, (performance.now() - irisT) / (irisLight ? 950 : IRIS)), e = k * k * (3 - 2 * k);
    if (k >= 1) { irisT = 0; return; }
    let x = w / 2, y = h / 2;
    if (pl) { const p = G.Camera.toScreen(pl.x, pl.y - 20); x = p.x; y = p.y; }
    const R = Math.hypot(w, h) * e + 1;
    const g = ctx.createRadialGradient(x, y, R * 0.6, x, y, R * 1.05 + 40);
    const c = irisLight ? '248,236,255' : '5,8,16';
    g.addColorStop(0, 'rgba(' + c + ',0)'); g.addColorStop(1, 'rgba(' + c + ',1)');
    ctx.save();
    ctx.globalAlpha = Math.min(1, (1 - e) * 1.4);
    ctx.fillStyle = g;
    ctx.fillRect(0, 0, w, h);
    ctx.restore();
  }
  function flash(col, dur) { flashCol = col; flashDur = dur; flashT = dur; }

  function teamState() {
    return { time, level: pl.level, xp: pl.xp, xpNext: pl.xpNext, kills: pl.kills, bosses: pl.bosses, coins: pl.coins, t1: pl.t1, t10: pl.t10, cboss: pl.cboss };
  }
  function summary() { return { t: time, ki: pl.kills, bo: pl.bosses, co: pl.coins, lv: pl.level, t1: pl.t1, t10: pl.t10 }; }

  /** Lo que el cooperativo necesita del juego. */
  /**
   * Los tickets recogidos se guardan en cuanto los coges (como los shinies):
   * antes sólo al acabar, y si la pestaña se cerraba de golpe se perdían.
   * `banked` = los de esta partida que ya están en la partida guardada.
   */
  let banked = { t1: 0, t10: 0 };
  function bankTickets(save_ = true) {
    const sv = G.DB.save;
    if (!sv || !pl) return;
    // (2.0, bloque 5) Red de seguridad: nunca más de los que da el reloj de tickets ni ningún ×10 en partida.
    pl.t1 = Math.min(pl.t1, G.Tickets.RUN_MAX); pl.t10 = 0;
    sv.tickets = sv.tickets || { t1: 0, t10: 0 };
    const d1 = Math.max(0, pl.t1 - banked.t1), d10 = Math.max(0, pl.t10 - banked.t10);
    if (!d1 && !d10) return;
    sv.tickets.t1 += d1; sv.tickets.t10 += d10;
    banked = { t1: pl.t1, t10: pl.t10 };
    if (save_) G.DB.commit('run');
  }

  const coopApi = {
    team: teamState,
    summary,
    // Invitado: el anfitrión manda el reloj y lo del equipo.
    syncTeam(t) {
      if (Math.abs(t.time - time) > 0.4) time = t.time;
      if (t.level > pl.level) G.Audio.sfx('xp');
      pl.level = t.level; pl.xp = t.xp; pl.xpNext = t.xpNext;
      pl.kills = t.kills; pl.bosses = t.bosses; pl.coins = t.coins;
      // (2.0, bloque 5) Cada uno cobra lo mismo que en solitario: lo que diga el reloj de tickets con los jefes del
      //  calendario vencidos (cb; un anfitrión viejo no lo manda: sus jefes, algo más, pero con el mismo tope de 30).
      pl.cboss = t.cboss != null ? t.cboss | 0 : t.bosses | 0;
      const want = G.Tickets.fromHost(t.t1, ticketClock(), pl.cboss, G.Judgment.active);
      if (want > pl.t1) ticketFx(want - pl.t1);
      pl.t1 = Math.max(pl.t1, want); pl.t10 = 0;
      bankTickets();
    },
    levelStart(level) {
      cancelEvo();                       // (la carta de rama vuelve a salir al terminar)
      G.EncounterUI.abort();             // (1.0, bloque E: Kecleon y compañía, como si te fueras; suelta su pausa)
      // (Si tenías abierta la elección de objeto, vuelve al terminar: afterLevelUp. Después del encuentro: lo que
      //  te diera al irte puede abrirla.)
      if (state === 'choice' && openItem && G.Coop.active) G.Coop.holdEnd();
      state = 'levelup';
      G.UI.hide('scr-pause');
      // Pase lo que pase al aplicar la carta, se avisa de que has elegido: si
      // no, los demás se quedaban esperándote para siempre.
      try {
        G.Audio.sfx('levelup');
        // Todo al máximo con la elección fijada en Ajustes: sale ya elegida (como si la
        // hubieras pulsado) y esperas a los demás como siempre.
        const auto = G.LevelUp.auto(pl);
        G.RunUI.showLevelUp(level, auto ? [auto] : G.LevelUp.offer(pl), card => {
          G.Reg.hsrc = 'carta';
          try { G.Audio.sfx('confirm'); if (card.full) fullFx(G.LevelUp.fullGain(pl, card), card.full); else card.apply(pl); }
          catch (e) { console.error('[Game] fallo al aplicar la carta:', e); }
          finally { G.Reg.hsrc = null; G.Coop.localPicked(); }
        }, true);
        if (auto) G.RunUI.pick(0, true);
      } catch (e) {
        console.error('[Game] no se pudieron abrir las cartas:', e);
        G.Coop.localPicked();          // esta vez sin carta; la partida sigue al elegir los demás
        G.RunUI.closeLevelUp();
      }
    },
    waiting(names) { G.RunUI.setWaiting(names); },
    resume() {
      G.RunUI.closeLevelUp();
      if (state === 'levelup') { state = holdBy.length ? 'held' : 'playing'; afterLevelUp(); }
    },
    /** ¿Estás eligiendo algo que para la partida (objeto o vínculo)? */
    choosing() { return state === 'choice'; },
    /** A quién miras mientras estás caído (uid, o '' si a ti). */
    watching() { const w = watched(); return w ? w.uid : ''; },
    inLevelUp() { return state === 'levelup'; },
    shiny(dex) { G.onShinyCaught({ dex, name: (G.DEX_BY[dex] || {}).name || '' }); },
    over(d) {
      // (Tickets: nunca más de lo que da el reloj de este jugador con los jefes que diga el anfitrión: revisión de la 2.0.)
      if (d) Object.assign(pl, { kills: d.ki, bosses: d.bo, coins: d.co, level: Math.max(pl.level, d.lv || 1),
                                 t1: Math.max(pl.t1, G.Tickets.fromHost(d.t1, ticketClock(), pl.cboss, G.Judgment.active)), t10: 0 });
      if (d && d.t) time = d.t;
      if (d && d.why === 'host') G.UI.toast('El anfitrión ha terminado la partida', 3200);
      endRun(!(d && d.why === 'host'));
    },
    lost(msg) { G.UI.toast(msg, 3600); endRun(false); },
    item(id) { offerItem(id); },
    mateLeft() {},
    /** Grupo: quién está eligiendo fusión. Mientras haya alguien, todo parado. */
    hold(names) {
      holdBy = names || [];
      const mine = G.UI.isOpen('scr-bond');
      if (holdBy.length) {
        if (state === 'playing') state = 'held';
        if (pl && pl.bonds > 0) offerBond(true);      // si tú también tienes vínculo, eliges a la vez
        const others = holdBy.filter(n => n !== (G.Social.me && G.Social.me.name) && n !== 'Tú');
        if (!mine && others.length) G.Spawner.say('Pausa: ' + others.join(', ') + ' ' + (others.length > 1 ? 'están eligiendo…' : 'está eligiendo…'), 999, true);
        else if (!others.length) G.Spawner.say(awayBy ? awayText() : '', awayBy ? 999 : 0, true);   // sólo tú: sin aviso viejo
      } else {
        if (state === 'held' && !awayBy) state = 'playing';
        G.Spawner.say(awayBy ? awayText() : '', awayBy ? 999 : 0, true);
      }
    },
    /** Grupo (invitado): el anfitrión se ha ido de la pestaña o no responde: todo parado. */
    away(name) {
      awayBy = name || null;
      if (awayBy) {
        if (state === 'playing') state = 'held';
        G.Spawner.say(awayText(), 999, true);
      } else if (!holdBy.length) {
        if (state === 'held') state = 'playing';
        G.Spawner.say('', 0, true);
      }
    }
  };
  let awayBy = null;
  const awayText = () => 'Pausa: esperando a ' + awayBy + ' (anfitrión)…';

  /** Has llevado a casa a un Pokémon perdido y se une a ti (events.js). */
  G.onRescue = (dex, name) => {
    if (!G.DB.save || !pl) return;
    const isNew = !G.DB.owns(dex);
    // (Se guarda la forma final de su familia, ver G.Fam: el aviso dice esa.)
    if (isNew) { const fin = G.DB.grant(dex, 'rescue'); if (G.DEX_BY[fin]) name = G.DEX_BY[fin].name; G.DB.commit(true); }
    else pl.coins += 150;
    G.Spawner.say(isNew ? '¡' + name + ' se une a tu equipo!' : '¡' + name + ' te da las gracias! (+150 monedas, ya lo tenías)', 4);
    G.Audio.sfx('shinyGet');
  };

  /** Un shiny salvaje cae: te lo quedas (y la versión normal si no la tenías). */
  G.onShinyCaught = e => {
    if (!G.DB.save || !pl) return;
    if (G.Coop.isHost) G.Coop.shinyCaught(e);
    const got = {}, isNew = G.DB.grantShiny(e.dex, 'wild', got);
    G.DB.save.stats.shinies++;
    G.DB.commit(true);
    // (Se guarda en la forma final de su familia, ver G.Fam; en una rama, la que ha tocado: el aviso y el resumen
    //  la nombran a ella, no a la preevolución. Cada uno ve su aviso: en grupo, el de cada jugador puede ser otra rama.)
    const fd = G.DEX_BY[got.dex] ? got.dex : e.dex;
    caught.push({ dex: fd, isNew });
    const nm = (G.DEX_BY[fd] || {}).name || e.name;
    G.Spawner.say(isNew ? '¡Has conseguido a ' + nm + ' shiny!' : '¡Otro ' + nm + ' shiny! (+300 monedas)', 4, true);
    if (!isNew) pl.coins += 300;
    G.Audio.sfx('shinyGet');
  };

  /*
   * Al acabar, cada efecto en otro sistema va aparte: si uno falla, lo demás se
   * hace igual y siempre sale el resumen (antes la partida se quedaba
   * congelada en 'over', sin resumen ni botón para volver).
   */
  const guard = (what, fn) => { try { return fn(); } catch (e) { console.error('[Game] fin de partida (' + what + '):', e); } };
  let overArgs = null;      // [datos, volver] del último resumen, por si hay que enseñarlo otra vez

  function endRun(dead = true) {
    if (state === 'over' || !pl) return;
    if (G.BigMap) G.BigMap.hide();            // (1.5, bloque V) el mapa grande, fuera
    G.Camera.setZoom(1); G.Camera.stepZoom(0, true);
    const coop = !!pl.uid;                    // sólo las partidas en grupo le ponen uid
    const wasHost = !!pl.coopHost;
    const team = (coop && guard('Coop', () => G.Coop.members.slice())) || [];
    if (G.Coop.active) guard('Coop', () => G.Coop.end());
    if (coop) guard('Social', () => G.Social.setPlaying(false));
    state = 'over';
    guard('Evo', () => G.EvoUI.clear());       // cartel, carta de rama o piedra que quedaran
    guard('Audio', () => { G.Audio.music(null); G.Audio.sfx(dead ? 'gameover' : 'back'); });
    const save = G.DB.save;
    const mul = pl.coinMul;
    const parts = {
      tiempo: Math.floor(time / 5),
      derrotados: Math.floor(pl.kills * 0.25),
      jefes: pl.bosses * 80,
      // (+ las monedas de las cartas de todo al máximo: de cada jugador, también en cooperativo)
      recogidas: pl.coins + (pl.bonusCoins || 0)
    };
    // (1.0, bloque E) Menos lo gastado en Kecleon y en la máquina (de cada jugador: G.Encounters.purse).
    const spent = Math.round(pl.spent || 0);
    const coins = Math.max(0, Math.round((parts.tiempo + parts.derrotados + parts.jefes + parts.recogidas) * mul) - spent);
    const PART_NAME = { tiempo: 'Tiempo', derrotados: 'Derrotados', jefes: 'Jefes', recogidas: 'Recogidas', desafio: 'Premio del desafío' };
    // (1.5, bloque W) Sin fin / desafío: su récord aparte y, en el desafío, el premio del día. Vuelve Math.random.
    const md = guard('Mode', () => G.Mode.finish(time, pl.level)) || null;
    G.Mode.restore();
    const normal = !md;
    if (md && md.bonus) parts.desafio = md.bonus;
    const coinsAll = coins + (md ? md.bonus : 0);
    const record = md ? md.record : !!guard('DB', () => time > save.stats.bestTime);

    guard('DB', () => {
      save.coins += coinsAll;
      bankTickets(false);
      save.stats.runs++;
      save.pused = save.pused || {};
      if (!md || md.mode !== 'daily') save.pused[pl.dex] = (+save.pused[pl.dex] || 0) + 1;     // para "más usados" en la colección
      save.stats.totalKills += pl.kills;
      // (El mejor tiempo de siempre, sólo de las normales: el sin fin no tiene techo.)
      if (normal) save.stats.bestTime = Math.max(save.stats.bestTime, Math.floor(time));
      if (coop) save.stats.bestGroupTime = Math.max(save.stats.bestGroupTime || 0, Math.floor(time));
      save.stats.bestLevel = Math.max(save.stats.bestLevel, pl.level);
      save.stats.coinsEarned += coinsAll;
    });
    const judge = guard('Judgment', () => G.Judgment.summary()) || null;
    if (judge) guard('Progress', () => G.Progress.event('judgeEnd', judge));
    guard('Judgment', () => G.Judgment.reset());
    // Tipos: los del Pokémon que elegiste y los de la fase a la que ha llegado (misiones «con un
    // Pokémon de tipo X»: eligiendo Charizard, Volador cuenta aunque acabes como Charmander).
    guard('Progress', () => {
      const types = [...new Set(((G.DEX_BY[pl.dex] || {}).types || []).concat(pl.mon.types || []))];
      G.Progress.event('runEnd', { time, level: pl.level, coins: pl.coins, types, group: coop, mode: md ? md.mode : 'normal' });
    });
    guard('Progress', () => G.Progress.checkAch());
    // A la nube al acabar la partida (como mucho cada hora); si la marca entra
    // en un top (hoy, semana o mes), enseguida (abajo, tras subirla al ranking).
    guard('DB', () => G.DB.commit('run'));
    guard('Social', () => { if (G.Social.me) G.Social.publishProfile(); });

    // Ranking: en solitario cada uno lo suyo; en grupo lo sube el anfitrión.
    guard('Ranking', () => {
      const mark = { t: Math.floor(time), lv: pl.level, kills: pl.kills };
      // Si la partida se ha tocado (ver clean()), no sube al ranking (sin avisar); lo demás, sí.
      // (v15, bloque Z) En fácil, tampoco.
      const ok = normal && clean() && (!G.Difficulty || G.Difficulty.ranked());
      // (El Pokémon que elegiste, no la fase a la que ha llegado: shinyWant es su shiny.)
      const sent = ok && !coop ? G.Ranking.submitSolo(Object.assign(mark, { dex: pl.dex, shiny: !!pl.shinyWant }))
                 : ok && wasHost ? G.Ranking.submitGroup(Object.assign(mark, { members: team })) : null;
      if (sent) sent.then(b => { if (b && b.some(p => p !== 'a')) G.DB.commit(true); }).catch(() => {});
    });

    guard('Reg', () => G.Reg.end(dead, { coins: coinsAll, parts, judge, record }));
    overArgs = [{
      dead, time, level: pl.level, kills: pl.kills, bosses: pl.bosses, coins: coinsAll, record, mode: md, t1: pl.t1, t10: pl.t10, judge,
      moves: pl.moves, caught, dealt: pl.dmgDealt, taken: pl.dmgTaken, healed: pl.healed, megas: pl.mg ? pl.mg.uses : 0,
      // (1.5, bloque E) Sus estadísticas clásicas al empezar y al acabar, y la fase a la que llegó.
      cl: pl.cl0 ? { a: pl.cl0, b: G.Classic.of(pl), name: pl.mon.name, dex: pl.form || pl.dex, shiny: !!pl.shiny } : null,
      // (Con los nombres traducidos, 29-10-2026: antes salían las claves, «recogidas» también en inglés o chino.)
      breakdown: Object.entries(parts).filter(([, v]) => v).map(([k, v]) => `${G.T(PART_NAME[k])} ${v}`).join(' · ') +
                 (pl.diff && pl.diff !== 'normal' ? ` · ${G.Difficulty.name()} ×${G.Difficulty.LV[pl.diff].coin}` : '') + (mul > 1 ? ` · ×${mul.toFixed(2)} ${G.T('Fortuna')}` : '') + (spent ? ` · ${G.T('Gastado en la partida')} −${spent}` : '')
    }, () => { pl = null; G.Flow.afterRun(); }, () => { pl = null; G.Flow.replay(); }];
    showResults();
  }

  /** El resumen; si falla al montarlo, al menos su pantalla con el botón de volver. */
  function showResults() {
    try { G.RunUI.showOver(...overArgs); }
    catch (e) {
      console.error('[Game] no se pudo enseñar el resumen:', e);
      document.getElementById('btn-again').onclick = overArgs[1];
      G.UI.show('scr-over');
    }
  }

  /*
   * ¿Partida limpia? Sólo cosas que ningún jugador legal puede hacer, con
   * márgenes enormes (el sistema del 10-10 daba falsos positivos):
   *   - el reloj de la partida va más deprisa que el real (trucos de velocidad)
   *   - funciones de tu Pokémon sustituidas (así se hace uno invencible)
   *   - vida, ataque, velocidad o recarga muy por encima de lo posible
   *   - se han usado las funciones de pruebas (saltar el reloj...)
   * Si algo salta, esa partida no sube al ranking (sin avisar) y nada más.
   */
  let runReal = 0, tampered = false;

  // ---------------- tickets (2.0, bloque 5: systems/tickets.js) ----------------
  // Reloj que cuenta para los tickets: el de la partida, pero nunca más que el real + 10 s (saltar el reloj o acelerar no
  // regala nada); con ?dev, el bot puede pedir que no se mire (G.Tickets.debugIgnoreTamper).
  function ticketClock() { return G.Tickets.debugIgnoreTamper ? time : Math.min(time, (performance.now() - runReal) / 1000 + 10); }
  let ticketT = 0;
  function ticketFx(n) {
    for (let i = 0; i < Math.min(n, 3); i++) G.FX.dmgText(pl.x, pl.y - pl.bodyH - 8 - i * 14, '+1 ticket', '#ffd23f', true);
    G.FX.ring(pl.x, pl.y, 6, 50, '#ffd23f', 0.4, 3);
    G.Audio.sfx('shiny');
  }
  /** Una vez por segundo (solitario o anfitrión): lo que diga el reloj de tickets. */
  function tickTickets(dt) {
    if ((ticketT += dt) < 1) return;
    ticketT = 0;
    const want = G.Tickets.forRun(ticketClock(), pl.cboss, G.Judgment.active);
    if (want <= pl.t1) return;
    ticketFx(want - pl.t1);
    pl.t1 = want;
    bankTickets();
  }

  function clean() {
    if (tampered) return false;
    if (time > (performance.now() - runReal) / 1000 + 10) return false;
    for (const k of ['hurt', 'update', 'heal', 'gainXp']) if (Object.prototype.hasOwnProperty.call(pl, k)) return false;
    if (!isFinite(pl.hp) || !isFinite(pl.maxHp) || pl.hp > pl.maxHp + 1 || pl.maxHp > 50000) return false;
    if (pl.atkMul > 200 || pl.spdMul > 25 || pl.cdMul < 0.03 || pl.level > 20 + time / 3) return false;
    return true;
  }

  // ---------------- subida de nivel ----------------

  function maybeLevelUp() {
    if (pendingLevels <= 0 || state !== 'playing') return;
    if (G.Coop.active) {
      // En grupo, las cartas salen a la vez para todos y se espera a que elijan.
      if (G.Coop.players().every(p => p.dead)) return;
      pendingLevels--;
      G.Coop.levelStart(pl.level);
      return;
    }
    // Nunca abras cartas con el Pokémon caído (morir y recoger XP en el mismo frame).
    if (pl.dead) return;
    pendingLevels--;
    // Todo al máximo con la elección fijada en Ajustes («Siempre curar» / «Siempre monedas»):
    // se aplica sola, con un aviso pequeño, sin parar la partida.
    let auto = null;
    try {
      auto = G.LevelUp.auto(pl);
      if (auto) { G.Reg.offered([auto], pl.level); G.Reg.picked(auto); G.Reg.hsrc = 'carta'; G.Audio.sfx('levelup'); fullFx(G.LevelUp.fullGain(pl, auto), auto.full); }
    }
    catch (e) { console.error('[Game] fallo al aplicar la carta sola:', e); }
    finally { G.Reg.hsrc = null; }
    if (auto) return;
    state = 'levelup';
    // Si algo falla al abrir las cartas o al aplicar la elegida, se sigue
    // jugando (antes la partida se quedaba congelada sin cartas, #262).
    try {
      G.Audio.sfx('levelup');
      G.RunUI.showLevelUp(pl.level, G.LevelUp.offer(pl), card => {
        G.Reg.hsrc = 'carta';
        try { G.Audio.sfx('confirm'); card.apply(pl); }
        catch (e) { console.error('[Game] fallo al aplicar la carta:', e); }
        finally { G.Reg.hsrc = null; if (state === 'levelup') state = 'playing'; }
      });
    } catch (e) {
      console.error('[Game] no se pudieron abrir las cartas:', e);
      if (state === 'levelup') state = 'playing';
      G.RunUI.closeLevelUp();
    }
  }

  /** Aviso de lo que ha dado la carta de todo al máximo: «+12 PV» verde o «+50 monedas» dorado. */
  function fullFx(txt, kind) {
    G.FX.dmgText(pl.x, pl.y - pl.bodyH - 10, txt, kind === 'coin' ? '#ffd23f' : '#5fe08a', true);
    if (kind !== 'coin') G.FX.ring(pl.x, pl.y, 6, 60, '#5fe08a', 0.4, 3);
  }

  // ---------------- vínculos ----------------

  /**
   * Vínculo de un legendario: eliges qué movimientos se fusionan.
   * Si ahora no se puede (no hay dos sueltos), se guarda hasta que aprendas
   * otro movimiento. Se mira en cada fotograma: si otra pantalla la tapa (cartas
   * de nivel en grupo, pausa), vuelve a salir al cerrarla.
   * @param quiet  no avisar si todavía no se puede
   */
  /** Sobrefusión: gasta un vínculo en +8 % de daño al grupo de 4 (Player.OVER_K, hasta OVER_MAX; 1.0, bloque C), con su aviso. */
  function overFuse() {
    if (!pl.canOverFuse() || !pl.overFuse()) return false;
    G.Reg.ev('sobrefusion', pl.over);
    G.Audio.sfx('legend');
    G.FX.ring(pl.x, pl.y, 8, 150, '#ff8ad8', 0.85, 7);
    G.FX.burst(pl.x, pl.y - pl.bodyH * 0.5, '#ffd86b', 46, 260);
    G.FX.dmgText(pl.x, pl.y - pl.bodyH - 10, '¡Sobrefusión!', '#ff8ad8', true);
    G.Spawner.say(G.I18n.f('¡Sobrefusión ★{x}! Tus ataques fusionados pegan +{x} %', pl.over, Math.round(pl.over * G.Player.OVER_K * 100)), 3.2, true);
    return true;
  }

  function offerBond(quiet = false) {
    if (!pl || pl.bonds <= 0 || pl.dead || (state !== 'playing' && state !== 'held') || G.Rift.inArena) return;
    if (['scr-bond', 'scr-pause', 'scr-item', 'scr-levelup', 'scr-encounter'].some(G.UI.isOpen) || G.EvoUI.isOpen()) return;
    const opt = pl.bondOptions();
    if (!opt) {
      // (07-11-2026) Sin ataques sueltos que unir y con un grupo de 4: sobrefusión directa (no hay nada más que elegir).
      if (overFuse()) return;
      if (!quiet) G.Spawner.say(pl.fullGroup() ? 'Sobrefusión al máximo: guardas el vínculo' : 'Guardas el vínculo: aprende otro movimiento para usarlo', 3, true);
      return;
    }
    // (07-11-2026, lo eligió el dueño) Con un grupo de 4 ya hecho, la pantalla del vínculo trae también la carta de
    // sobrefusión (+15 % a ese grupo, hasta 3 veces): el 2.º grupo, de ataques recién aprendidos, no compensaba la grieta.
    // (1.0, bloque C) Con el tope de 4 ataques ya no hay 2.º grupo: +8 % hasta 8 veces (Player.OVER_K, OVER_MAX).
    opt.over = pl.canOverFuse() ? { group: pl.fullGroup(), n: pl.over, k: G.Player.OVER_K } : null;
    // Se para el juego; en grupo, para todos hasta que cada uno elige (G.Coop.holdStart).
    state = 'choice';
    if (G.Coop.active) G.Coop.holdStart();
    // Pase lo que pase se sigue jugando y, en grupo, se avisa de que has
    // terminado. Si algo falla, el vínculo se gasta (si no, saldría sin parar).
    const had = pl.bonds;
    const fail = e => { console.error('[Game] fallo en el vínculo:', e); if (pl.bonds === had) pl.bonds = Math.max(0, had - 1); };
    const end = () => {
      if (state === 'choice') state = holdBy.length ? 'held' : 'playing';
      if (G.Coop.active) G.Coop.holdEnd();
    };
    try {
      G.Audio.sfx('levelup');
      G.RunUI.showBond(opt, picked => {
        try {
          if (picked === 'over') { overFuse(); return; }
          const slots0 = pl.itemSlots();
          const group = pl.fuse(picked, opt.group);
          G.Reg.ev('vinculo', group.map(m => m.id));
          G.Audio.sfx('legend');
          G.FX.ring(pl.x, pl.y, 8, 130, '#ff8ad8', 0.8, 6);
          G.FX.burst(pl.x, pl.y - pl.bodyH * 0.5, '#ffb3e6', 40, 240);
          G.Spawner.say('¡Vínculo! ' + group.length + ' movimientos a la vez', 2.6, true);
          // (21-11-2026) Con los 4 fusionados se abre el segundo hueco de objeto (HUD: junto al primero).
          if (pl.itemSlots() > slots0) { G.Spawner.say('¡Segundo hueco de objeto! Ya puedes llevar dos', 3.2, true); G.Reg.ev('hueco-objeto', 2); }
        } catch (e) { fail(e); }
        finally { end(); }
      });
    } catch (e) { fail(e); G.UI.hide('scr-bond'); end(); }
  }

  // ---------------- recogida ----------------

  const PICK_SFX = { xp: 'xp', xpBig: 'xp', coin: 'coin', heal: 'heal', bomb: 'break', magnet: 'confirm', ticket: 'shiny', ticket10: 'legend', item: 'legend' };

  /*
   * Cooperativo: la elección de objeto y las cartas de nivel no pueden taparse.
   * Si llega un objeto con las cartas abiertas, espera a que elijas carta; y si
   * las cartas llegan con la elección de objeto abierta, ésta vuelve a salir al
   * terminar. (Antes una cerraba la otra, nadie podía terminar de elegir y la
   * partida se quedaba parada para todos.)
   */
  let openItem = null;           // { show, take, mine } elección de objeto sin terminar
  const laterItems = [];         // objetos recogidos con las cartas de nivel abiertas
  function afterLevelUp() {
    if (state !== 'playing' && state !== 'held') return;
    if (openItem && !G.UI.isOpen('scr-item')) {
      const o = openItem;
      if (o.mine) { state = 'choice'; if (G.Coop.active) G.Coop.holdStart(); }
      try { o.show(); }
      catch (e) { console.error('[Game] no se pudo abrir la elección de objeto:', e); G.UI.hide('scr-item'); o.take(-1); }
      return;
    }
    if (laterItems.length) offerItem(laterItems.shift());
  }

  /**
   * Has cogido un objeto (clave 'id:r', data/items.js). Con un hueco libre te lo pones; si ya llevas ese
   * mismo con igual o más rareza, nada; si no, eliges (con dos huecos, cuál de los dos cambias). El que dejas
   * se pierde con su progreso de evolución.
   */
  function offerItem(k) {
    const o = pl && G.Items.parse(k);
    if (!o) return;
    // (1.0, bloque D) Tu suerte puede subirle la rareza al cogerlo (también en grupo: el cofre lo abre el anfitrión,
    // pero cuenta la de quien lo coge). Los de jefes y cofres grandes ya salen con la tabla de arriba (fixed).
    if (!o.fixed && G.Fortune) {
      const r = G.Rarity.lift(o.r, G.Fortune.of(pl));
      if (r > o.r) {
        G.Spawner.say(G.I18n.f('¡Suerte! Sube a {x}', G.T(G.Rarity.name(r))), 2.4, true);
        G.FX.burst(pl.x, pl.y - pl.bodyH * 0.6, G.Rarity.color(r), 16, 140);
        o.r = r;
      }
    }
    k = G.Items.key(o.id, o.r, true);
    if (state === 'levelup' || G.UI.isOpen('scr-levelup') || G.EvoUI.isOpen() || G.EncounterUI.isOpen()) { laterItems.push(k); return; }
    const same = pl.items.findIndex(i => i.id === o.id);
    if (same >= 0 && pl.items[same].r >= o.r) { G.Spawner.say('Ya llevas ' + G.Items.nameOf(pl.items[same]), 2, true); return; }
    let mine = false;            // esta elección es la que ha parado el juego
    // slot: el hueco donde se pone (-1: te quedas con lo que llevas y lo dejas en el suelo).
    const take = slot => {
      openItem = null;
      // Si falla al ponértelo, se sigue jugando igual (y en grupo, se avisa).
      try {
        if (slot >= 0) {
          pl.equipAt(slot, k);
          G.Spawner.say('¡Llevas ' + G.Items.BY[o.id].name + '!', 2.6, true);
          G.Progress.event('item', { id: o.id, r: o.r });
        }
      } catch (e) { console.error('[Game] fallo al cambiar de objeto:', e); }
      finally {
        if (mine) {
          if (state === 'choice') state = holdBy.length ? 'held' : 'playing';
          if (G.Coop.active) G.Coop.holdEnd();
        }
      }
      afterLevelUp();
    };
    if (same < 0 && pl.items.length < pl.itemSlots()) { take(pl.items.length); return; }
    // Se para el juego mientras eliges; en grupo, para todos (como con las
    // fusiones). Antes en grupo seguía y te pegaban mientras elegías.
    if (state === 'playing' || state === 'held') {
      mine = true;
      state = 'choice';
      if (G.Coop.active) G.Coop.holdStart();
    }
    const show = () => G.RunUI.showItemChoice(pl, k, same, take);
    openItem = { show, take, get mine() { return mine; } };
    try { show(); }
    catch (e) { console.error('[Game] no se pudo abrir la elección de objeto:', e); G.UI.hide('scr-item'); take(-1); }
  }

  /** @param who  quien lo ha cogido (en cooperativo puede ser un compañero) */
  function onCollect(p, who = pl) {
    const mine = who === pl;
    if (G.Coop.active && !G.Coop.isHost) {
      // Copia de un objeto del anfitrión: el efecto lo decide él.
      if (mine) G.Audio.sfx(PICK_SFX[p.kind]);
      return;
    }
    if (G.Coop.active) G.Coop.collected(p, who);
    if (mine || p.kind === 'bomb') G.Audio.sfx(PICK_SFX[p.kind]);
    if (p.kind === 'xp' || p.kind === 'xpBig') {
      pendingLevels += pl.gainXp(p.value * (G.Coop.active ? G.Coop.xpFactor() : 1));
      return;
    }
    if (p.kind === 'coin') {
      pl.coins += p.value;
      G.FX.dmgText(who.x, who.y - who.bodyH - 6, '+' + p.value, '#ffd23f');
      return;
    }
    if (p.kind === 'item') {
      if (mine) { G.Reg.ev('objeto', p.value); offerItem(p.value); }
      return;
    }
    // (2.0, bloque 5) Un ticket del suelo sólo puede venir de un anfitrión de antes: no cuenta (los tickets salen del reloj).
    if (p.kind === 'ticket' || p.kind === 'ticket10') return;
    if (p.kind === 'heal') {
      if (mine) pl.heal(pl.maxHp * 0.3, 'comida');
      G.FX.ring(who.x, who.y, 6, 60, '#5fe08a', 0.4, 3);
      return;
    }
    if (p.kind === 'magnet') {
      G.Pickups.pullAll();
      G.FX.ring(who.x, who.y, 10, 420, '#ff9ed8', 0.6, 4);
      return;
    }
    if (p.kind === 'bomb') {
      if (G.U.dist2(who.x, who.y, pl.x, pl.y) < 500 * 500) G.Camera.kick(0.8);
      const R = G.Camera.outerRadius();
      G.FX.ring(who.x, who.y, 20, R, '#ff7b3d', 0.5, 6);
      for (const e of G.EnemyMgr.all()) {
        if (mine ? !G.Camera.seesBase(e.x, e.y, 0) : G.U.dist2(e.x, e.y, who.x, who.y) > R * R) continue;
        e.hurt(60 + pl.level * 14, '#ff7b3d', e.x - who.x, e.y - who.y, 160);
      }
    }
  }

  // ---------------- teclado ----------------

  function handleKeys() {
    if (G.SettingsUI.isOpen) { if (G.Input.tap('escape')) G.SettingsUI.close(); return; }
    // (1.5, bloque V) El mapa grande, mientras se ve, se lleva las teclas (ui/bigmap.js).
    if (G.BigMap && G.BigMap.isOpen()) { G.BigMap.keys(); return; }
    // Aviso de otra pestaña: en solitario sólo «Jugar aquí» devuelve el control.
    if (!G.Coop.active && G.UI.tabBlocked()) return;
    // La Sentencia de Arceus: Espacio, Intro o Esc saltan la animación (si se puede).
    if (G.Judgment.cinematic && state === 'playing') {
      if (['space', 'enter', 'escape'].some(k => G.Input.tap(k))) G.Judgment.skip();
      return;
    }
    // (Calidad de vida, 08-12-2026) Resumen: Intro, «Jugar otra vez» (si sale); Esc, «Volver al menú». Menú: Intro, Jugar.
    //  Con un botón elegido (teclado o mando), Intro es suyo; con una pregunta abierta (scr-ask), nada.
    if ((state === 'over' || state === 'ui') && !document.getElementById('scr-ask')) {
      const ae = document.activeElement, onBtn = ae && ae !== document.body && ae.closest && ae.closest('button, a, input, select, textarea, [tabindex]');
      const enter = !onBtn && (G.Input.tap('enter') || G.Input.tap('numpadenter'));
      if (state === 'over' && G.UI.isOpen('scr-over')) {
        const re = document.getElementById('btn-replay');
        if (enter && !re.classList.contains('hidden')) { re.click(); return; }
        if (G.Input.tap('escape')) { document.getElementById('btn-again').click(); return; }
      }
      // (En la aldea, Intro ya es «usar» lo que tienes delante: village.js.)
      if (state === 'ui' && enter && G.UI.isOpen('scr-menu') && !document.getElementById('scr-menu').classList.contains('village') && !G.UI.isOpen('scr-lobby')) {
        const play = document.querySelector('#scr-menu [data-go=play]');
        if (play && play.getClientRects().length) { play.click(); return; }
      }
    }
    if (state === 'levelup') {
      for (let i = 0; i < 3; i++) {
        if (G.Input.tap('digit' + (i + 1)) || G.Input.tap('numpad' + (i + 1))) G.RunUI.pick(i);
      }
      if (G.Input.tap('keyr')) G.RunUI.reroll();
      if (G.Input.tap('keyx')) G.RunUI.toggleDiscard();
      return;
    }
    if (G.UI.isOpen('scr-bond')) {
      for (let i = 0; i < 4; i++) {
        if (G.Input.tap('digit' + (i + 1)) || G.Input.tap('numpad' + (i + 1))) G.RunUI.pickBond(i);
      }
      return;
    }
    if (G.EvoUI.isOpen()) {
      for (let i = 0; i < 9; i++) {
        if (G.Input.tap('digit' + (i + 1)) || G.Input.tap('numpad' + (i + 1))) G.EvoUI.pick(i);
      }
      return;
    }
    if (G.EncounterUI.isOpen()) {
      const cards = document.querySelectorAll('#enc-cards .card');
      for (let i = 0; i < cards.length; i++) {
        if (G.Input.tap('digit' + (i + 1)) || G.Input.tap('numpad' + (i + 1))) cards[i].click();
      }
      if (G.Input.tap('escape')) G.EncounterUI.close();
      return;
    }
    if (G.UI.isOpen('scr-item')) {
      const cards = document.querySelectorAll('#item-cards .card');
      for (let i = 0; i < cards.length; i++) {
        if (G.Input.tap('digit' + (i + 1)) || G.Input.tap('numpad' + (i + 1))) cards[i].click();
      }
      return;
    }
    if (state === 'ui') {
      // Esc en una subpantalla del menú vuelve al menú.
      if (G.Input.tap('escape') && !G.UI.isOpen('scr-profile') && ['scr-dex', 'scr-upgrades', 'scr-shop', 'scr-bag', 'scr-gacha', 'scr-friends', 'scr-rank', 'scr-goals'].some(G.UI.isOpen)
          && document.getElementById('pull-fx').classList.contains('hidden')) {
        // En la colección, Esc hace lo mismo que «Volver»: con la ficha abierta, la cierra.
        const back = G.UI.isOpen('scr-dex') && document.querySelector('#scr-dex [data-back]');
        if (back) back.click(); else G.MenuUI.open();
      }
      return;
    }
    // Teclas de Ajustes > Controles (de serie: P, 1-4, Q y E o Tab). Esc pausa siempre.
    if (G.Input.tap('escape') || G.Input.act('pause')) { togglePause(); return; }
    // (1.5, bloque K) M: el mapa. (Bloque V) Jugando, el mapa grande (para la partida como la pausa); en la pausa, también.
    if (G.Input.tap('keym') && G.RunUI.mapKey(state === 'playing' && pl && !pl.dead ? togglePause : null)) return;
    if (state !== 'playing' || !pl) return;
    for (let i = 0; i < 4; i++) {
      if (G.Input.act('m' + (i + 1))) pl.setActive(i);
    }
    // Caído en grupo: Q / E cambian a quién miras.
    if (pl.dead) { if (G.Input.act('prev')) cycleWatch(-1); if (G.Input.act('next')) cycleWatch(1); return; }
    if (G.Input.act('prev')) pl.cycle(-1);
    if (G.Input.act('next')) pl.cycle(1);
  }

  // ---------------- bucle ----------------

  let deathT = 0;

  // Caído en grupo: puedes mirar a un compañero vivo. Sólo cambia a quién
  // sigue la cámara (y el anfitrión te manda los enemigos de allí).
  let watch = null;
  /** El compañero al que miras, o null si miras tu cuerpo. */
  function watched() {
    if (!pl || !pl.dead || !G.Coop.active) return (watch = null);
    if (watch && (watch.dead || !G.Coop.puppets().includes(watch))) watch = G.Coop.puppets().find(p => !p.dead) || null;
    return watch;
  }
  /** Cambia a quién miras: tú → cada compañero vivo → tú. */
  function cycleWatch(dir) {
    const list = [null, ...G.Coop.puppets().filter(p => !p.dead)];
    if (list.length < 2) return;
    watch = list[(list.indexOf(watched()) + dir + list.length) % list.length];
    G.Audio.sfx('click');
  }

  let frameDt = 0, speedK = 1, bdAcc = 0;
  let fpsShown = 60, fpsAcc = 0, fpsN = 0;
  // El siguiente fotograma se pide ANTES de nada: si algo falla a mitad, el
  // juego sigue (antes se quedaba congelado para siempre y había que recargar;
  // así se perdió una partida enorme al abrirse una grieta).
  // Si falla fotograma tras fotograma (el juego ya no avanza ni se ve), la
  // partida se da por terminada a los ~3 s y se guarda: tiempo, derrotados,
  // récords y ranking. Mejor eso que una pantalla negra y perderlo todo.
  let loopErrs = 0, errRun = 0, drawing = false, wipedAt = -1e9;
  // (Rendimiento, 13-11-2026) Tope de FPS: en pantallas de 120 o 144 Hz el juego iba a 120-144 fotogramas por segundo y
  // calentaba el doble para nada. Si toca antes de tiempo, este aviso de la pantalla se salta (no se hace nada: el
  // navegador no vuelve a pintar). Con margen de 3 ms: a 60 Hz con tope 60 no se salta ninguno.
  let capNext = 0;
  function loop(ts) {
    requestAnimationFrame(loop);
    const cap = fpsCap();
    if (cap) {
      const iv = 1000 / cap;
      if (ts + 3 < capNext) return;
      capNext = ts - capNext > iv ? ts + iv : capNext + iv;
    }
    try { frame(ts); errRun = 0; }
    catch (e) {
      if (loopErrs++ < 5) {
        console.error('[Game] fallo en un fotograma:', e);
        G.U.gfxLog('fotograma', (e && (e.name + ': ' + e.message)) + ' ' + (drawing ? 'dibujando' : 'en la logica'));
      }
      G.Input.endFrame();
      // (Pantalla negra, 06-11-2026) Si se cortó dibujando, el lienzo se queda con los ctx.save() sin su restore y lo
      // que hubiera a medias (transparencia, recorte...): se deja limpio. Y lo horneado, sólo si vuelve a fallar: un
      // fallo suelto no es de memoria y soltarlo todo era un tirón.
      if (drawing) {
        drawing = false;
        const t = performance.now();
        if (t - wipedAt > 500) { wipedAt = t; try { wipeCanvas(); } catch (e2) { /* (sigue) */ } }
        if (errRun > 0) try { purgeGfx(); } catch (e2) { /* (por si el fallo es de memoria de lienzos: se suelta lo horneado) */ }
      }
      if (++errRun === 180 && pl && state !== 'ui' && state !== 'over') {
        try {
          G.UI.hideAll();
          quitRun();
          G.UI.toast('El juego ha fallado: tu partida se ha guardado hasta aquí', 5000);
        } catch (e2) { console.error('[Game] no se pudo cerrar la partida:', e2); }
      }
    }
  }

  function frame(ts) {
    const real = (ts - last) / 1000 || 0;
    const dt = Math.min(1 / 30, real) * speedK;
    last = ts;
    if (state === 'playing') { G.Settings.sample(real); Dyn.sample(real); }
    fpsAcc += real; fpsN++;
    if (fpsAcc >= 0.5) { fpsShown = Math.round(fpsN / fpsAcc); fpsAcc = 0; fpsN = 0; }
    frameDt = state === 'playing' ? dt : 0;
    // El destello se apaga en cualquier estado: antes sólo jugando y, al volver
    // de una grieta con el vínculo abierto, la pantalla se quedaba morada (#114).
    if (flashT > 0) flashT -= dt;
    watchdog(real);
    gfxCheck(real);
    saneView();
    if (rescueDue) { const seen = rescueDue; rescueDue = null; rescue(seen); }
    // (Por si el navegador no avisa con el evento: se mira el lienzo, que es barato.)
    if (ctx.isContextLost && ctx.isContextLost() !== ctxLost) (ctxLost ? onCtxBack : onCtxLost)();
    // Red de seguridad: si la ventana ha cambiado de tamaño (girar el móvil) y no ha
    // llegado el aviso de resize (pasa en algunos iPhone), se reajusta igual.
    if (innerWidth !== seenW || innerHeight !== seenH) { seenW = innerWidth; seenH = innerHeight; resizeSoon(); }

    G.Pad.poll(real);
    handleKeys();
    // Ultra: cámara inclinada con perspectiva (D3). Antes de la lógica: la puntería con
    // el ratón, lo que se ve y dónde salen los enemigos ya cuentan con ella.
    G.Camera.persp = G.Settings.ultra ? D3.PERSP : 0;

    if (state === 'playing') update(dt);
    else if (pl && state !== 'ui') {
      G.FX.update(dt * 0.25); pl.anim.update(dt * 0.25);
      // (28-11-2026) Grupo parado porque otro elige: el aviso «Pausa: X está eligiendo…» tiene que aparecer (su
      //  fundido sólo avanzaba jugando y se quedaba invisible).
      if (state === 'held') G.Spawner.tickBanner(dt);
    }
    // La red se atiende siempre (también con las cartas de nivel abiertas).
    if (G.Coop.active && pl && state !== 'ui' && state !== 'over') G.Coop.tick(dt);

    // (14-11-2026) Con el lienzo sin tamaño (oculto al empezar: w = 0) no se dibuja la partida: la lógica sigue y, cuando
    //  aparece, resize lo pone a su tamaño. Antes cada fotograma fallaba dibujando y a los 180 se cerraba la partida.
    if (pl && state !== 'ui') { if (w > 0 && h > 0) render(); }
    // (11-11-2026) En el menú, la aldea (js/world/village.js) si está a la vista; si no, el fondo de siempre.
    else if (state === 'ui' && G.Village && G.Village.frame(ctx, w, h, dpr, real)) { bdAcc = 0; Backdrop.stale(); }
    else {
      // Fondo del menú: a 30 FPS como mucho, y quieto detrás de las pantallas
      // grandes (colección, tienda, mejoras): casi no se ve y calentaba portátiles.
      bdAcc += real;
      if (Backdrop.due(bdAcc)) { Backdrop.render(ctx, w, h, dpr, Math.min(1 / 15, Math.max(0, bdAcc)) * speedK); bdAcc = 0; }
    }
    G.UI.tick(dt);

    G.Input.endFrame();
  }

  /*
   * Vigilante (#262): en solitario, cartas de nivel o elección de vínculo u
   * objeto sin su pantalla (se ha cerrado o ha fallado al abrirse) dejaban la
   * partida congelada; a los 1,5 s se sigue jugando. Y si la partida ha
   * acabado sin que se vea el resumen ni otra pantalla, se enseña.
   */
  let lostT = 0;
  function watchdog(real) {
    const s = state;
    const lost = !pl ? false
      : s === 'over' ? !G.UI.isOpen('scr-over')
      : (s === 'levelup' || s === 'choice') && !G.Coop.active &&
        !(s === 'levelup' ? G.UI.isOpen('scr-levelup') : G.UI.isOpen('scr-item') || G.UI.isOpen('scr-bond') || G.EvoUI.isOpen() || G.EncounterUI.isOpen());
    if (!lost) { lostT = 0; return; }
    lostT += Math.min(Math.max(real, 0), 0.1);
    if (lostT < 1.5) return;
    lostT = 0;
    if (s === 'over') {
      // Con otra pantalla encima, o cerrando sesión (db.js oculta todo mientras sube), se deja como está.
      if (!overArgs || G.DB.leaving || document.querySelector('.scr:not(.hidden)')) return;
      console.warn('[Game] partida acabada sin resumen: se enseña');
      showResults();
      return;
    }
    console.warn('[Game] estado ' + s + ' sin su pantalla: se sigue jugando');
    if (s === 'levelup') G.RunUI.closeLevelUp();
    else { openItem = null; G.UI.hide('scr-item'); G.UI.hide('scr-bond'); G.EncounterUI.reset(); cancelEvo(); }
    state = 'playing';
  }

  function update(dt) {
    const coop = G.Coop.active;
    // La Sentencia de Arceus: mientras dura la animación, todo lo demás se para.
    if (G.Judgment.cinematic) {
      G.Judgment.cineTick(dt);
      pl.anim.update(dt);
      if (coop) for (const p of G.Coop.puppets()) p.netUpdate(dt);
      G.World.update(dt, G.Camera);
      G.FX.update(dt);
      G.Audio.music(G.Judgment.music);
      return;
    }
    // Tras caer, deja que se vea la animación de Faint antes del resumen.
    // (En la arena de la grieta no: allí caer sólo te echa de vuelta.)
    if (pl.dead && !coop && !G.Rift.inArena) {
      deathT += dt;
      pl.update(dt);
      G.EnemyMgr.update(dt * 0.3, pl);
      G.FX.update(dt);
      G.Camera.follow(pl.x, pl.y, dt);
      if (deathT > 1.3) { deathT = 0; endRun(true); }
      return;
    }
    time += dt;

    const b = Math.floor(time / 240);
    if (b !== biome && !G.Rift.inArena && !G.Judgment.active) {
      biome = b;
      G.World.setBiome(b);
      G.Audio.sfx('biome');
      G.Spawner.say('— ' + G.World.biomeName() + ' —', 3);
      G.FX.ring(pl.x, pl.y, 10, G.Camera.outerRadius(), '#ffffff', 0.7, 6);
    }

    pl.frozen = coop && (G.UI.isOpen('scr-pause') || G.UI.isOpen('scr-item') || G.UI.isOpen('scr-encounter'));
    pl.update(dt);
    evoTick(dt);
    if (coop) {
      for (const p of G.Coop.puppets()) { p.netUpdate(dt); G.Combat.ghostOrbit(p, dt, time); }
      if (pl.dead) reviveTick(dt);
    }
    const view = watched() || pl;
    G.Camera.follow(view.x, view.y, dt);
    G.Camera.stepZoom(dt);
    G.World.update(dt, G.Camera);

    const all = everyone();
    G.Explore.update(all);                  // (1.5, bloque K) lo descubierto alrededor de cada jugador
    if (!coop || G.Coop.isHost) { G.Path.update(dt, all); G.Spawner.update(dt, all, time); G.Director.update(dt, all, time); tickTickets(dt); }
    else G.Spawner.tickBanner(dt);
    G.EnemyMgr.update(dt, all);
    G.EnemyMgr.rebuildGrid();
    G.Combat.tick(dt, pl, time);
    G.Projectiles.update(dt, pl, G.EnemyMgr.all());
    G.Combat.resolve(dt, pl, time);
    G.Combat.updateFields(dt);
    G.Pickups.update(dt, all, onCollect);
    G.Hazards.update(dt);
    G.Interact.update(dt, pl);
    G.Encounters.update(dt, pl);
    G.Companion.update(dt, pl);
    G.Rift.update(dt, pl, time);
    G.Judgment.update(dt, pl, time);
    G.Events.update(dt, all, time);
    G.Weather.update(dt, time, pl);
    G.FX.update(dt);
    G.Reg.tick(dt, time);

    G.Audio.music(G.Judgment.active ? G.Judgment.music : G.Rift.inArena ? 'rift' : G.EnemyMgr.bossAlive() ? 'boss' : G.BIOME_MUSIC[biome % G.BIOME_MUSIC.length]);
    if (!coop || G.Coop.isHost) maybeLevelUp();
    if (pl.bonds > 0) offerBond(true);
    if (G.Coop.isHost) checkAllDown(dt);
  }

  /** Caído en grupo: un compañero a tu lado te va levantando. */
  function reviveTick(dt) {
    const helper = G.Coop.puppets().some(p => !p.dead && G.U.dist2(p.x, p.y, pl.x, pl.y) < 56 * 56);
    pl.reviveT = helper ? (pl.reviveT || 0) + dt : Math.max(0, (pl.reviveT || 0) - dt * 0.5);
    if (pl.reviveT >= G.Player.REVIVE_TIME) pl.revive(0.5);
  }

  /** Anfitrión: si caéis todos, se acaba (tras ver caer al último). */
  function checkAllDown(dt) {
    if (G.Rift.inArena || !G.Coop.players().every(p => p.dead)) { deathT = 0; return; }
    deathT += dt;
    if (deathT > 1.6) {
      deathT = 0;
      G.Coop.over(summary());
      endRun(true);
    }
  }

  // ---------------- dibujo ----------------

  function drawScene(cam, extra) {
    const t = performance.now() / 1000;
    G.World.drawGround(ctx, cam);
    G.World.drawLiquid(ctx, cam, t);
    G.Ambient.ground(ctx, cam);          // (arte animado: nubes, ondas; pura decoración)
    watchFloor(ctx, cv);                 // (el vigilante mira el suelo antes de la niebla: sobre negro, la niebla parecería mundo)
    G.Atmos.ground(ctx, cam);            // (ambientación: la niebla va aquí, debajo de avisos, recompensas, enemigos y disparos)
    G.EnemyAI.drawGround(ctx);           // (los que van bajo tierra: su montículo)
    if (pl && state !== 'ui') G.Encounters.drawGround(ctx);   // (templos 3D: la zona de templos y santuarios)
    G.Hazards.draw(ctx);
    G.Combat.drawGroundFields(ctx);
    G.Pickups.draw(ctx);

    // Todo lo que tiene "pies" se ordena por Y: objetos, enemigos, jugador.
    const items = [];
    // Los planos (manantiales, trampas) siempre debajo de todo lo demás.
    for (const p of G.World.visibleProps(cam)) items.push({ y: p.flat ? p.y - 4000 : p.y, prop: p });
    for (const e of G.EnemyMgr.drawables(cam)) items.push({ y: e.y, ent: e });
    for (const e of extra) items.push({ y: e.y, ent: e });
    const rift = G.Rift.drawable();
    if (rift) items.push({ y: rift.y, ent: rift });
    const arceus = pl && state !== 'ui' ? G.Judgment.drawable() : null;
    if (arceus) items.push({ y: arceus.y, ent: arceus });
    if (pl && state !== 'ui') for (const d of G.Events.drawables().concat(G.Encounters.drawables(), G.Companion.drawables(pl))) items.push({ y: d.flat ? d.y - 4000 : d.y, ent: d });
    items.sort((a, b) => a.y - b.y);
    for (const it of items) {
      if (it.prop) G.World.drawProp(ctx, it.prop, t);
      else it.ent.draw(ctx);
    }
  }

  // ---------------- Ultra: el mundo en 2,5D (cámara inclinada de DS) ----------------
  /*
   * Con la calidad Ultra la cámara mira el suelo inclinada y con perspectiva
   * (G.Camera.persp, ver camera.js): arriba, lejos, todo un poco más pequeño; abajo,
   * cerca, un poco más grande; en el centro, tu Pokémon como siempre. Tres capas:
   *  1) SUELO: el mapa, el agua, trampas y manantiales, los avisos de ataques, los
   *     charcos y los objetos que se recogen, en un lienzo aparte a 1 px por unidad
   *     de mundo (el mapa, a ×2 justo: nítido). Pasa a la pantalla por franjas de dos
   *     filas de píxel de arte, cada una a su escala: la perspectiva, sin difuminar.
   *  2) DE PIE (Pokémon, árboles, rocas, paredes, la grieta...): en la pantalla, por
   *     orden de Y, cada uno de cara a la cámara y a la escala del sitio que pisa
   *     (como los sprites de los juegos de DS sobre su mapa 3D): nada se deforma. Las
   *     filas de pared, por tiras a la escala del suelo a su altura (bloques en
   *     perspectiva, con los lados siguiendo las líneas del suelo).
   *  3) AIRE (proyectiles, efectos, números): otro lienzo a la resolución de la
   *     pantalla que pasa igual, por franjas.
   * Todo usa la misma cuenta que G.Camera.toScreen: lo que se ve encaja con dónde
   * están las cosas (choques, golpes, puntería, toques). Coste: unos cientos de
   * drawImage y dos lienzos más (el del suelo, pequeño); nada se vuelve a pintar
   * píxel a píxel (medido el 28-10-2026: +1 a +3 ms por fotograma sobre Alta).
   */
  const D3 = (() => {
    const PERSP = G.Camera.ULTRA;     // 0,18: arriba de la pantalla, un 18 % más pequeño; abajo, un 18 % más grande
    const GB = 2 * G.World.GS;        // franjas del suelo: 6 filas de mundo (2 px del pintor; 2.0, casillas de 48)
    const BAND = 8;                   // alto de las franjas de la capa de aire (px de pantalla)
    const WS = 6;                     // tiras de las filas de pared (px del pintor; CAP_H = 24, 4 tiras)
    let gcv = null, gx = null, acv = null, ax = null;
    // (iPhone: tirones, 02-11-2026) A saltos de 64 px y sin encoger por poco: con la cámara temblando (muchos
    // golpes) el tamaño cambiaba en cada fotograma y Safari volvía a reservar los dos lienzos grandes cada vez.
    // (fps-tecnologia) Con el motor WebGL2, las capas del suelo y del aire también en la GPU (sin subirlas en cada fotograma).
    const layerCanvas = () => (G.GL2D && G.GL2D.on && !(ctx instanceof CanvasRenderingContext2D) ? G.GL2D.canvas() : document.createElement('canvas'));
    const fit = (c, W, H) => {
      const w = Math.ceil(W / 64) * 64, h = Math.ceil(H / 64) * 64;
      if (c.width < W || c.width > w + 128) c.width = w;
      if (c.height < H || c.height > h + 128) c.height = h;
    };
    // La vista del lienzo del suelo (lo que necesitan World.drawGround / visibleProps).
    const view = { l: 0, t: 0, w: 0, h: 0, left() { return this.l; }, top() { return this.t; },
      sees(x, y, p = 60) { return x > this.l - p && x < this.l + this.w + p && y > this.t - p && y < this.t + this.h + p; } };

    function draw(cam, extra, air) {
      const Kd = cam.scale * dpr, K = cam.persp, hw = cam.w / 2, hh = cam.h / 2, a = K / hh;
      const shX = cam._sx, shY = cam._sy, cx = cam.x, cy = cam.y, Hd = cv.height;
      // Lo que se ve del mundo: más ancho arriba (lejos) que abajo.
      const ex = hw / (1 - K) + 12 + Math.abs(shX);
      const dvT = -hh / (1 - K) - 12 - Math.abs(shY), dvB = hh / (1 + K) + 12 + Math.abs(shY);
      const t = performance.now() / 1000;

      // 1) Suelo, a 1 px por unidad de mundo y alineado a los píxeles del pintor (de GS en GS: 3).
      const GS = G.World.GS, ox = Math.floor((cx - ex) / GS) * GS, oy = Math.floor((cy + dvT) / GS) * GS;
      const GW = Math.ceil(cx + ex - ox) + 2, GH = (Math.ceil((cy + dvB - oy) / GB) + 1) * GB;
      if (!gcv) { gcv = layerCanvas(); }
      fit(gcv, GW, GH);
      if (!gx) gx = gcv.getContext('2d', { alpha: false });
      if (!gx) { purgeGfx(); return false; } // sin memoria de lienzos (iPhone): se suelta lo guardado y este fotograma va en 2D
      view.l = ox; view.t = oy; view.w = GW; view.h = GH;
      gx.setTransform(1, 0, 0, 1, -ox, -oy);
      gx.imageSmoothingEnabled = false;
      G.World.drawGround(gx, view, true);
      G.World.drawLiquid(gx, view, t);
      G.Ambient.ground(gx, view);
      watchFloor(gx, gcv);
      G.Atmos.ground(gx, view);
      const props = G.World.visibleProps(view);
      // (Ultra 3D, world/ultra3d.js) Paredes, rocas y cofres en 3D de verdad, si se puede; si no, este fotograma en 2D.
      const u3 = G.Ultra3D.begin(cam, Kd, cv.width, Hd, props);
      // (Partida en 3D) Los planos que van en 3D (manantiales, setas explosivas) no se pintan en el suelo.
      for (const p of props) if (p.flat && !(u3 && G.Ultra3D.owns(p))) G.World.drawProp(gx, p, t);
      G.EnemyAI.drawGround(gx);
      if (pl && state !== 'ui') G.Encounters.drawGround(gx);
      G.Hazards.draw(gx);
      G.Combat.drawGroundFields(gx);
      G.Pickups.draw(gx);
      // Lo de las firmas de los jefes (G.BossSig): lo del suelo (y = -1e9) va en este lienzo y
      // lo del aire (y = 1e9), en el de aire. Por orden de Y caían fuera de la vista y no se veían.
      const ens = G.EnemyMgr.drawables(cam);
      for (const e of ens) if (e.y <= -1e8) e.draw(gx);
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.imageSmoothingEnabled = false;
      if (!K) ctx.drawImage(gcv, 0, 0, GW, GH, ((ox - cx) + hw + shX) * Kd, (oy - cy + hh + shY) * Kd, GW * Kd, GH * Kd);   // (sin perspectiva: de una vez)
      else for (let r = 0; r < GH; r += GB) {
        const v0 = oy + r - cy, v1 = v0 + GB;
        const y0 = Math.round((v0 / (1 - a * v0) + hh + shY) * Kd), y1 = Math.round((v1 / (1 - a * v1) + hh + shY) * Kd);
        if (y1 <= 0 || y1 <= y0) continue;
        if (y0 >= Hd) break;
        const s = 1 / (1 - a * (v0 + GB / 2));
        ctx.drawImage(gcv, 0, r, GW, GB, ((ox - cx) * s + hw + shX) * Kd, y0, GW * s * Kd, y1 - y0);
      }

      // 2) De pie, por orden de Y; cada uno a la escala del sitio que pisa.
      const items = [];
      for (const p of props) {
        const own = u3 && G.Ultra3D.owns(p);
        if (p.flat && !own) continue;
        if (!own) { items.push({ y: p.y, prop: p }); continue; }
        // (Los planos en 3D: el manantial, antes que todo lo de pie, como en 2D; las setas, por sus pies.)
        items.push({ y: p.type === 'spring' ? p.y - 4000 : p.y, u3: p });
        // (El aro de «abriendo» del cofre con candado, en 2D justo delante de él.)
        if (p.type === 'bigchest' && p.open > 0) items.push({ y: p.y + 0.01, ent: { x: p.x, y: p.y, draw: c => G.World.drawChestRing(c, p, 30) } });
      }
      if (u3) G.Ultra3D.rows(items);
      for (const e of ens) if (Math.abs(e.y) < 1e8) items.push({ y: e.y, ent: e });
      for (const e of extra) items.push({ y: e.y, ent: e });
      const rift = G.Rift.drawable();
      if (rift) {
        // (Partida en 3D) El portal, en 3D (ultra3d.js); de rift.js, su luz y el suelo roto, justo antes.
        const r3 = u3 && G.Rift.rift && G.Ultra3D.riftOn();
        rift.bare = !!r3;
        if (r3) items.push({ y: rift.y, u3: { id: 'rift', x: G.Rift.rift.x, y: G.Rift.rift.y } });
        items.push({ y: r3 ? rift.y - 0.01 : rift.y, ent: rift });
      }
      const arceus = pl && state !== 'ui' ? G.Judgment.drawable() : null;
      if (arceus) items.push({ y: arceus.y, ent: arceus });
      if (pl && state !== 'ui') for (const d of G.Events.drawables().concat(G.Encounters.drawables(), G.Companion.drawables(pl))) items.push({ y: d.flat ? d.y - 4000 : d.y, ent: d });
      items.sort((p, q) => p.y - q.y);
      const TS = G.World.TS, PX = G.World.GS, RAISE_W = G.Tiles.RAISE * PX, CAP_H = G.Tiles.CAP_H;
      // Dónde cae cada uno en la pantalla (P: sx, sy, k, ky, fx, fy) o null si no se ve.
      const P = [0, 0, 0, 0, 0, 0];
      const place = o => {
        // (Las filas de pared se apoyan en el borde de abajo de su fila y en vertical van
        // como el suelo, s²: así una fila empieza justo donde acaba la de detrás.)
        const fx = o.wallrow ? cx : o.x, fy = o.wallrow ? o.y - 1 + TS : o.y;
        const dv = fy - cy, s = 1 / (1 - a * dv), k = s * Kd, ky = o.wallrow ? k * s : k;
        // Dónde caen sus pies en la pantalla: lo que no se ve, ni se dibuja (lo alto
        // sube desde los pies: puede asomar aunque los pies queden por debajo).
        const sx = ((fx - cx) * s + hw + shX) * Kd, sy = (dv * s + hh + shY) * Kd;
        if (sy < -60 * k || sy > Hd + 260 * k || sx < -200 * k || sx > cv.width + 200 * k) return null;
        P[0] = sx; P[1] = sy; P[2] = k; P[3] = ky; P[4] = fx; P[5] = fy;
        return P;
      };
      // (14-11-2026) Los lotes los hace ultra3d.js (batch): cada cosa 3D, justo después del último sprite que tiene encima.
      let after = null;
      const blitAll = l => { for (const b of l) G.Ultra3D.blit(ctx, b); };
      if (u3) {
        const rect = it => {
          const q = place(it.prop || it.ent);
          if (!q) return null;
          const r = Math.max(70, ((it.prop || it.ent).r || 0) * 3) * q[2];      // (lo que puede ocupar un sprite: de sobra)
          return [q[0] - r, q[1] - 2.4 * r, q[0] + r, q[1] + 0.4 * r];
        };
        const pre = G.Ultra3D.batch(items, rect);
        G.Ultra3D.ground(ctx);                  // las sombras de lo 3D, en el suelo
        blitAll(pre);
      }
      for (const it of items) {
        if (after) { blitAll(after); after = null; }
        if (it.u3 || it.u3row) continue;
        after = it.u3after || null;
        const o = it.prop || it.ent;
        if (!place(o)) continue;
        const [sx, sy, k, ky, fx, fy] = P;
        if (o.wallrow) {
          // Fila de pared por tiras de WS px de arte: cada tira, a la escala del suelo a su
          // altura en la pantalla, así los lados de las paredes siguen las líneas del suelo
          // (antes, toda la fila a una escala: escalones en los lados). En vertical, igual.
          // (Sin cara frontal, la tira sólo lleva la meseta: T filas de arte.)
          const w00 = fy - TS - RAISE_W, end = o.face ? CAP_H : G.Tiles.T;
          for (let a0 = 0; a0 < end; a0 += WS) {
            const w0 = w00 + a0 * PX, w1 = w0 + WS * PX;
            const y0 = Math.round(sy + ky * (w0 - fy)), y1 = Math.round(sy + ky * (w1 - fy));
            if (y1 <= y0 || y1 <= 0 || y0 >= Hd) continue;
            const ks = (1 + a * ((y0 + y1) / 2 / Kd - hh - shY)) * Kd, kys = (y1 - y0) / (w1 - w0);
            ctx.setTransform(ks, 0, 0, kys, (hw + shX) * Kd - ks * cx, y0 - kys * w0);
            G.World.drawProp(ctx, o, t, a0, a0 + WS);
          }
          continue;
        }
        ctx.setTransform(k, 0, 0, ky, sx - k * fx, sy - ky * fy);
        if (it.prop) G.World.drawProp(ctx, it.prop, t); else it.ent.draw(ctx);
      }
      if (after) blitAll(after);

      // 3) Aire: proyectiles y efectos, en su lienzo, y a la pantalla por franjas.
      if (air) {
        const aox = cx - ex, aoy = cy + dvT;
        const AW = Math.ceil(2 * ex * Kd) + 2, AH = Math.ceil((dvB - dvT) * Kd) + 2;
        // (fps-tecnologia) Con el motor WebGL2 y sin perspectiva, el aire va directo a la pantalla: la capa se pegaba 1:1 y,
        // en una capa transparente, los brillos («lighter») no pueden ir en el mismo lote que lo demás (~85 llamadas más).
        const direct = !K && G.GL2D && G.GL2D.on && !(ctx instanceof CanvasRenderingContext2D);
        if (!direct) {
          if (!acv) { acv = layerCanvas(); }
          fit(acv, AW, AH);
          if (!ax) ax = acv.getContext('2d');
        }
        if (direct || !ax) {
          // (iPhone: ataques invisibles, 02-11-2026) Sin memoria para el lienzo del aire: antes no se dibujaba
          // ningún ataque; ahora van directamente a la pantalla, sin la perspectiva (sólo mientras dure).
          if (!direct) purgeGfx();
          ctx.setTransform(Kd, 0, 0, Kd, (hw + shX - cx) * Kd, (hh + shY - cy) * Kd);
          ctx.imageSmoothingEnabled = false;
          if (direct) G.Ambient.air(ctx, cam);
          G.Projectiles.draw(ctx);
          G.Combat.drawAirFields(ctx);
          G.FX.draw(ctx);
          G.Judgment.drawAir(ctx);
          for (const e of ens) if (e.y >= 1e8) e.draw(ctx);
          ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
          return true;
        }
        ax.setTransform(1, 0, 0, 1, 0, 0);
        ax.clearRect(0, 0, acv.width, acv.height);
        ax.setTransform(Kd, 0, 0, Kd, -aox * Kd, -aoy * Kd);
        ax.imageSmoothingEnabled = false;
        G.Ambient.air(ax, cam);
        G.Projectiles.draw(ax);
        G.Combat.drawAirFields(ax);
        G.FX.draw(ax);
        G.Judgment.drawAir(ax);
        for (const e of ens) if (e.y >= 1e8) e.draw(ax);
        // (Sin suavizar: nítido y bastante más barato que con suavizado.)
        ctx.setTransform(1, 0, 0, 1, 0, 0);
        if (!K) ctx.drawImage(acv, 0, 0, AW, AH, (aox - cx + hw + shX) * Kd, (aoy - cy + hh + shY) * Kd, AW, AH);      // (sin perspectiva: de una vez)
        else for (let y = 0; y < Hd; y += BAND) {
          const Y0 = y / Kd - hh - shY, Y1 = (y + BAND) / Kd - hh - shY;
          const sy0 = (cy + Y0 / (1 + a * Y0) - aoy) * Kd, sy1 = (cy + Y1 / (1 + a * Y1) - aoy) * Kd;
          if (sy1 <= 0 || sy0 >= AH) continue;
          const s = 1 + a * (Y0 + Y1) / 2;
          ctx.drawImage(acv, 0, sy0, AW, sy1 - sy0, ((aox - cx) * s + hw + shX) * Kd, y, AW * s, BAND);
        }
      }
      // (2,5D) Lo lejano se pierde en la bruma del mapa, a franjas: es lo que más ayuda a leer la profundidad.
      const hz = K && G.Tileset && G.Tileset.ready(G.World.biome) ? G.Tileset.haze(G.World.biome) : null;
      if (hz) {
        ctx.setTransform(1, 0, 0, 1, 0, 0);
        const n = 7, bh = Math.ceil(Hd * 0.075);
        ctx.fillStyle = hz.c;
        for (let i = 0; i < n; i++) { ctx.globalAlpha = hz.a * Math.pow(1 - i / n, 1.6); ctx.fillRect(0, i * bh, cv.width, bh); }
        ctx.globalAlpha = 1;
      }
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      return true;
    }

    /** Suelta sus dos lienzos (se vuelven a crear al dibujar). */
    function free() { G.U.freeCanvas(gcv); G.U.freeCanvas(acv); gcv = gx = acv = ax = null; }

    return { PERSP, draw, free };
  })();

  /*
   * Apuntar a mano: una mira donde está el ratón (y el cursor en cruz), o
   * delante de tu Pokémon si apuntas con el stick derecho.
   */
  function drawAimMark() {
    const on = state === 'playing' && pl && pl.manualAim && !G.Judgment.cinematic;
    const cur = on && !G.Pad.aim() ? 'crosshair' : '';
    if (cv.style.cursor !== cur) cv.style.cursor = cur;
    if (!on) return;
    let x, y;
    if (G.Pad.aim()) {
      // (Con G.Camera.toScreen: en Ultra, con la perspectiva.)
      ({ x, y } = G.Camera.toScreen(pl.x + Math.cos(pl.aim) * 90, pl.y + Math.sin(pl.aim) * 90));
      y -= G.LIFT * 0.5 * G.Camera.scale * G.Camera.scaleAt(pl.y);
    } else ({ x, y } = G.Input.mouse());
    ctx.save();
    ctx.lineCap = 'round';
    for (const [col, lw] of [['rgba(0,0,0,.65)', 4], ['#ffe9a8', 1.6]]) {
      ctx.strokeStyle = col; ctx.lineWidth = lw;
      ctx.beginPath(); ctx.arc(x, y, 9, 0, 6.2832); ctx.stroke();
      ctx.beginPath();
      for (const [dx, dy] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) { ctx.moveTo(x + dx * 5, y + dy * 5); ctx.lineTo(x + dx * 14, y + dy * 14); }
      ctx.stroke();
    }
    ctx.restore();
  }

  function render() {
    drawing = true;
    bwDue = bwOn && performance.now() >= bwNext;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    if (!G.Camera.persp) ctx.clearRect(0, 0, w, h);     // (en Ultra el suelo ya tapa toda la pantalla)
    ctx.imageSmoothingEnabled = false;

    const ents = G.Coop.active ? [pl, ...G.Coop.puppets()] : [pl];
    const stone = G.EvoUI.drawable();     // la piedra de su evolución, en el suelo
    if (stone) ents.push(stone);
    // (iPhone: ataques invisibles, 02-11-2026) Ultra sin memoria para su lienzo del suelo: antes el fotograma
    // salía vacío (ni ataques); ahora ese fotograma va en 2D, como sin Ultra.
    // (Pulido 12-11-2026) En PC con calidad alta, rocas y cofres en 3D también sin Ultra: el mismo camino, sin perspectiva.
    const d3 = G.Camera.persp || G.Ultra3D.flat();
    if (!d3 || !D3.draw(G.Camera, ents, true)) {
      if (d3) ctx.clearRect(0, 0, w, h);
      ctx.save();
      ctx.scale(G.Camera.scale, G.Camera.scale);
      G.Camera.apply(ctx);
      drawScene(G.Camera, ents);
      G.Ambient.air(ctx, G.Camera);
      G.Projectiles.draw(ctx);
      G.Combat.drawAirFields(ctx);
      G.FX.draw(ctx);
      G.Judgment.drawAir(ctx);
      ctx.restore();
    }

    if (bwHits) bwWorld = readWorld() || '';      // (con sospechas: cómo está el mundo antes de los velos de encima)
    G.Weather.draw(ctx, w, h, frameDt);
    Bloom.apply();                                 // (calidad Máxima: brillo de lo claro, antes de la viñeta y el HUD)
    G.World.drawVignette(ctx, w, h);
    // Niebla: la viñeta se cierra un poco (sin tapar el centro).
    // (El degradado se guarda y la intensidad va con globalAlpha: mismo resultado.)
    const fog = G.Weather.vignette;
    if (fog > 0) {
      ctx.globalAlpha = Math.min(1, fog);
      G.World.drawEdge(ctx, w, h, '200,205,220', 0.3, 0.32, 0.62);      // (0,3: este velo va encima de los enemigos; lo espeso es la niebla del suelo, atmos.js)
      ctx.globalAlpha = 1;
    }
    if (bwOn) blackWatch();
    if (irisT) drawIris();
    if (!G.Judgment.cinematic) G.HUD.draw(ctx, w, h, pl, st);
    G.Judgment.drawOverlay(ctx, w, h);
    // (En el viaje por la grieta no hay HUD ni joystick: toda la pantalla es el botón de saltarlo.)
    if (!G.Rift.traveling && !G.Rift.presenting) G.Touch.draw(ctx);
    drawAimMark();
    if (G.Settings.get('fps')) {
      ctx.save();
      ctx.font = '600 12px Grenze,"Segoe UI",system-ui,sans-serif';
      ctx.textAlign = 'right';
      ctx.fillStyle = fpsShown >= 50 ? '#5fe08a' : fpsShown >= 30 ? '#ffd23f' : '#ff5f6d';
      ctx.fillText(fpsShown + ' FPS', w - 10, h - 8);
      ctx.restore();
    }
    if (flashT > 0) {
      ctx.save();
      // "Menos destellos": el fogonazo de pantalla se queda en un tercio.
      ctx.globalAlpha = Math.min(1, flashT / flashDur * 1.4) * (G.Settings.get('calm') ? [0.55, 0.3, 0.1][(G.Settings.get('calmLvl') || 2) - 1] : 1);
      ctx.fillStyle = flashCol;
      ctx.fillRect(0, 0, w, h);
      ctx.restore();
    }
    drawing = false;
  }

  /*
   * (12-11-2026) Bloom de verdad con la calidad Máxima (PC): lo claro de la escena (fuego, rayos, luces, cristales) se
   * queda, se difumina en un lienzo a un cuarto de tamaño y se suma encima. Antes de la viñeta y del HUD: los textos y
   * los números no brillan. Necesita ctx.filter (Chrome, Edge, Firefox y la app de Windows); si no lo hay, no se hace.
   * Coste medido en PC: ~0,3 ms por fotograma (dos dibujos pequeños y uno a pantalla completa).
   */
  const Bloom = (() => {
    let a = null, ax2 = null, b = null, bx2 = null, ok = null;
    function apply() {
      if (!G.Settings.max || G.Settings.fx < 2 || G.Settings.get('calm')) return;
      // (fps-tecnologia) Con el motor WebGL2, lo mismo en la GPU (core/gl2d.js bloom), sin lienzos 2D ni subidas.
      if (G.GL2D && G.GL2D.on && !(ctx instanceof CanvasRenderingContext2D)) {
        const bw0 = Math.max(8, Math.round(cv.width / 4)), bh0 = Math.max(8, Math.round(cv.height / 4));
        if (G.GL2D.bloom(ctx, bw0, bh0, Math.max(2, Math.round(bw0 / 160)), 0.34)) return;
      }
      if (ok === null) { const t = document.createElement('canvas').getContext('2d'); ok = !!t && typeof t.filter === 'string'; }
      if (!ok) return;
      const W = cv.width, Hh = cv.height, bw = Math.max(8, Math.round(W / 4)), bh = Math.max(8, Math.round(Hh / 4));
      if (!a) { a = document.createElement('canvas'); ax2 = a.getContext('2d'); b = document.createElement('canvas'); bx2 = b.getContext('2d'); }
      if (!ax2 || !bx2) { ok = false; return; }
      if (a.width !== bw || a.height !== bh) { a.width = b.width = bw; a.height = b.height = bh; }
      // Lo claro: contraste alto (lo medio se apaga), a un cuarto de tamaño; luego difuminado.
      ax2.globalCompositeOperation = 'copy'; ax2.imageSmoothingEnabled = true;
      ax2.filter = 'brightness(0.8) contrast(2.8) saturate(1.35)';
      ax2.drawImage(cv, 0, 0, bw, bh);
      ax2.filter = 'none';
      bx2.globalCompositeOperation = 'copy';
      bx2.filter = 'blur(' + Math.max(2, Math.round(bw / 160)) + 'px)';
      bx2.drawImage(a, 0, 0);
      bx2.filter = 'none';
      ctx.save();
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.globalCompositeOperation = 'lighter';
      ctx.globalAlpha = 0.34;
      ctx.imageSmoothingEnabled = true;
      ctx.drawImage(b, 0, 0, W, Hh);
      ctx.restore();
      ctx.imageSmoothingEnabled = false;
    }
    function free() { G.U.freeCanvas(a); G.U.freeCanvas(b); a = b = ax2 = bx2 = null; }
    return { apply, free };
  })();

  // ---------------- fondo de los menús ----------------

  /**
   * El mundo de verdad, con Pokémon salvajes paseando y la cámara a la deriva.
   * Así el menú enseña desde el primer segundo cómo se ve el juego.
   */
  const Backdrop = (() => {
    let wanderers = [], t = 0, ready = false, biomeT = 0, bi = 0;
    const CAST = [1, 4, 7, 25, 133, 52, 39, 35, 16, 43, 60, 69, 74, 92, 129, 147, 113, 143, 54, 79];

    function init() {
      G.World.reset(4242);
      G.World.setBiome(0, true);
      if (G.Tileset) G.Tileset.warm();          // (bloque 6: los tilesets de todos los biomas a la caché, en reposo)
      G.Camera.x = 0; G.Camera.y = 0;
      wanderers = CAST.map(dex => spawn(dex, true));
      ready = true;
    }

    function spawn(dex, anywhere) {
      const a = new G.Sprites.Animator(dex, 1);
      const r = G.Sprites.bodyRadius(dex);
      let x = 0, y = 0;
      for (let i = 0; i < 20; i++) {
        x = G.Camera.x + G.U.rand(-1, 1) * (anywhere ? G.Camera.w * 0.6 : G.Camera.w * 0.7);
        y = G.Camera.y + G.U.rand(-1, 1) * (anywhere ? G.Camera.h * 0.6 : G.Camera.h * 0.7);
        if (G.World.isFree(x, y, r)) break;
      }
      return { dex, anim: a, x, y, r, vx: 0, vy: 0, t: 0, draw(ctx) {
        G.Sprites.drawShadow(ctx, this.dex, this.x, this.y);
        this.anim.draw(ctx, this.x, this.y);
      } };
    }

    function step(dt) {
      t += dt;
      G.World.update(dt, G.Camera);
      // Deriva lenta de la cámara.
      G.Camera.x += Math.cos(t * 0.05) * 14 * dt;
      G.Camera.y += Math.sin(t * 0.037) * 10 * dt;
      G.Camera.follow(G.Camera.x, G.Camera.y, dt);

      biomeT += dt;
      if (biomeT > 30) { biomeT = 0; bi = (bi + 1) % 3; G.World.setBiome(bi); }

      for (const wd of wanderers) {
        wd.t -= dt;
        if (wd.t <= 0) {
          // Pasea, se para o "ataca" al aire de vez en cuando.
          wd.t = G.U.rand(1, 3.5);
          const r = Math.random();
          if (r < 0.55) {
            const a = Math.random() * 6.2832, s = G.U.rand(25, 55);
            wd.vx = Math.cos(a) * s; wd.vy = Math.sin(a) * s;
          } else {
            wd.vx = wd.vy = 0;
            if (r > 0.85) wd.anim.play(G.U.pick(['Attack', 'Shoot', 'Charge']));
          }
        }
        wd.x += wd.vx * dt; wd.y += wd.vy * dt;
        G.World.collide(wd);
        const moving = Math.abs(wd.vx) + Math.abs(wd.vy) > 1;
        if (moving) wd.anim.dir = G.Sprites.dirFromAngle(Math.atan2(wd.vy, wd.vx));
        wd.anim.loop(moving ? 'Walk' : 'Idle');
        wd.anim.update(dt);
        // Si se queda fuera de cámara, reaparece dentro.
        if (!G.Camera.sees(wd.x, wd.y, 120)) Object.assign(wd, spawn(wd.dex, false));
      }
    }

    // Pantallas grandes con el fondo casi tapado: mientras están abiertas, el
    // fondo se queda quieto (no se repinta). shown: el lienzo tiene el fondo.
    const BIG = ['scr-dex', 'scr-upgrades', 'scr-shop', 'scr-bag'];
    let bigEls = null, shown = false;
    function covered() {
      if (!bigEls) bigEls = BIG.map(id => document.getElementById(id)).filter(Boolean);
      for (const el of bigEls) if (!el.classList.contains('hidden')) return true;
      return false;
    }
    /**
     * ¿Toca repintarlo? Si el lienzo no lo tiene (se acaba de borrar o venimos
     * de una partida), ya; si no, cada 1/30 s y sólo si no lo tapa una pantalla grande.
     */
    function due(acc) { return !shown || (acc >= 1 / 32 && !covered()); }

    function render(ctx, w, h, dpr, dt) {
      if (!ready) return;
      shown = true;
      step(dt);
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.imageSmoothingEnabled = false;
      G.Camera.persp = G.Settings.ultra ? D3.PERSP : 0;
      if (G.Camera.persp) D3.draw(G.Camera, wanderers, false);
      else {
        ctx.save();
        ctx.scale(G.Camera.scale, G.Camera.scale);
        G.Camera.apply(ctx);
        drawScene(G.Camera, wanderers);
        G.Ambient.air(ctx, G.Camera);
        ctx.restore();
      }
      G.World.drawVignette(ctx, w, h);
    }

    /** Al volver de una run, recupera el mundo del menú. */
    function restore() {
      G.World.reset(4242);
      G.World.setBiome(bi, true);
      G.FX.clear(); G.Projectiles.clear(); G.Combat.clearFields(); G.EnemyMgr.clear(); G.Pickups.clear();
      wanderers = CAST.map(dex => spawn(dex, true));
      shown = false;
    }

    return { init, render, restore, due, stale() { shown = false; } };
  })();

  return {
    init, startRun, everyone, levelXp, flash, offerBond, offerMega, offerZ,
    /** Segundos de la partida (para las misiones: progress.js). */
    get time() { return time; },
    /** (1.0, bloque E) Un objeto que te dan (Kecleon, el santuario de reto): como cogerlo del suelo. */
    giveItem(k) { if (pl && state !== 'over' && state !== 'ui') offerItem(k); },
    /**
     * (1.0, bloque E) La pantalla de un encuentro abierta (on) o cerrada: la partida se para mientras.
     * (28-11-2026, lo pidió el dueño) En grupo, para TODOS (G.Coop.holdStart, como el vínculo o el objeto). Antes en
     * grupo seguía: el que elegía vitamina, compraba a Kecleon... se quedaba quieto y los enemigos lo mataban.
     */
    encounterHold(on) {
      if (on) {
        if (encMine || (state !== 'playing' && state !== 'held')) return;
        encMine = true;
        state = 'choice';
        if (G.Coop.active) G.Coop.holdStart();
        return;
      }
      if (!encMine) { if (G.Coop.active) afterLevelUp(); return; }
      encMine = false;
      if (state === 'choice') state = holdBy.length ? 'held' : 'playing';
      if (G.Coop.active) G.Coop.holdEnd();
      afterLevelUp();
    },
    /** Experiencia de un objeto (Huevo Dorado): sube niveles con sus cartas, como recogerla. */
    giveXp(n) { if (pl && n > 0) pendingLevels += pl.gainXp(n); },
    /** Para pruebas: salta el reloj de la run. */
    debugTime(t) { tampered = true; time = t; },
    /** Para grabar vídeos: cámara lenta (0,5 = mitad de velocidad). */
    debugSpeed(k) { if (k > 1) tampered = true; speedK = k; },
    togglePause, cycleWatch,
    /** El compañero al que miras estando caído (o null). */
    get watching() { return watched(); },
    /** Abandona la partida en curso (p. ej. al cerrar sesión desde Ajustes). */
    quit() { if (state !== 'ui' && state !== 'over') quitRun(); },
    /** Llamar antes de recargar o salir a propósito: el navegador no pregunta. */
    allowLeave() { leaving = true; },
    /** Para pruebas: enciende el vigilante de la pantalla negra (fuera de iOS va apagado) y dice cómo va. */
    debugWatch(on = true) { bwOn = on; bwNext = 0; return { step: bwStep, hits: bwHits, world: bwWorld, canvas: cv }; },
    /** Para grabar vídeos: abre las cartas de subir de nivel. */
    debugLevelUp() { tampered = true; pl.level++; pendingLevels++; },
    toUI() { state = 'ui'; if (cv) cv.style.cursor = ''; Backdrop.restore(); },
    get state() { return state; }, get player() { return pl; }, st
  };
})();

/* ============ Flow — transiciones entre pantallas ============ */
G.Flow = {
  boot() {
    G.UI.initChrome();
    G.LoginUI.init(); G.TestUI.init(); G.MenuUI.init(); G.GachaUI.init();
    G.EncounterUI.init();
    G.SocialUI.init(); G.RankingUI.init(); G.ModUI.init(); G.GoalsUI.init(); G.ProfileUI.init(); G.SettingsUI.init(); G.NewsUI.init(); G.RunsUI.init(); G.Updater.init();
    G.Reg.init();          // (la partida que se quedó a medias al cerrar la app, a «cerrada»)
    // Tu nombre arriba a la derecha abre tu perfil.
    document.getElementById('user-pill').onclick = () => G.GoalsUI.open('profile');
    G.Audio.music('village');     // suena tras el primer clic (lo exige el navegador)
    G.Game.init();
    // La base de datos (nube o local) recupera la sesión anterior.
    // (Devuelve la promesa: si falla, main.js ofrece recargar.)
    return G.DB.ready().then(restored => {
      const el = document.getElementById('boot');
      // (12-11-2026, pedido del dueño) La pantalla del título no cambia hasta que la aldea del menú está cargada del todo
      // (world/village.js prepare: three.js, el tileset, la escena y los sprites; como mucho 20 s). Mientras, el plazo de
      // seguridad de boot.js (recargar a los 25 s) espera: data-wait.
      const go = () => {
        delete el.dataset.wait;
        el.classList.add('hidden');
        // En otra tarea: crear el sonido para comprobarlo cuesta ~60 ms y no debe bloquear la carga.
        setTimeout(() => this.tapToStart(() => { if (restored) this.afterLogin(); else this.toLogin(); }), 0);
      };
      if (!G.Village || !G.Village.prepare) { go(); return; }
      el.dataset.wait = '1';
      const ld = el.querySelector('.boot-ld');
      if (ld && !ld.querySelector('button')) ld.textContent = G.T('Preparando la aldea…');
      return G.Village.prepare().then(go, go);
    });
  },
  /**
   * "Pulsa para empezar": los navegadores no dejan que una web suene hasta
   * que se toca algo. Con esta pantalla la música empieza en cuanto entras.
   * (Si el navegador ya deja sonar, no sale.)
   */
  tapToStart(then) {
    G.Audio.unlock();
    if (G.Audio.canPlay()) { then(); return; }
    const el = document.getElementById('tap-start');
    el.classList.remove('hidden');
    const go = e => {
      if (e.type === 'keydown' && ['Shift', 'Control', 'Alt', 'Meta', 'Tab'].includes(e.key)) return;
      e.preventDefault(); e.stopPropagation();
      G.Audio.unlock();
      el.classList.add('hidden');
      el.removeEventListener('click', go); removeEventListener('keydown', go, true);
      then();
    };
    el.addEventListener('click', go);
    addEventListener('keydown', go, true);
  },
  toLogin() { G.Audio.music('village'); G.LoginUI.open(); },
  afterLogin() {
    G.Audio.music('village');
    if (!G.DB.save.partner) G.TestUI.start();
    else this.goMenu();
  },
  goMenu() {
    if (G.Game.state !== 'ui') G.Game.toUI();
    G.Audio.music('village');
    G.MenuUI.open();
    if (!G.LoginUI.updateNotices()) G.LoginUI.offerRecovery();
  },
  /** Al cerrar el resumen: a la sala si sigues en una, si no al menú. */
  afterRun() {
    if (G.Social.room) {
      if (G.Game.state !== 'ui') G.Game.toUI();
      G.Audio.music('village');
      if (G.Social.room.isHost) G.Social.setOpen(true);
      G.LobbyUI.open();
    } else {
      // La sala se cerró durante la partida (la red se mantuvo hasta acabarla).
      if (G.Net.open_) G.Net.close();
      this.goMenu();
    }
  },
  play() { G.Game.startRun(); },
  /** (Calidad de vida, 08-12-2026) «Jugar otra vez» del resumen: otra partida directa. Si entretanto has entrado en una sala
   *  o hay una versión nueva esperando, como «Volver al menú». */
  replay() {
    if (G.Social.room || (G.Updater && G.Updater.pending)) { this.afterRun(); return; }
    if (G.Net.open_) G.Net.close();
    G.Audio.sfx('confirm');
    this.play();
  },
  /**
   * Empieza la partida en grupo (el anfitrión la manda a todos; `from`: quién la
   * manda, si llega por la red). También desde el resumen de la partida
   * anterior: antes se ignoraba y el anfitrión te esperaba para siempre.
   */
  startCoop(cfg, from) {
    const room = G.Social.room, st = G.Game.state;
    if ((st !== 'ui' && st !== 'over') || !room) return;
    if (from !== undefined && (from !== room.host || cfg.host !== room.host)) return;
    if (!Array.isArray(cfg.members) || !cfg.members.some(m => m && m.uid === G.Social.uid)) return;
    // (2.0) Anfitrión con otra versión del mundo (o de antes, sin `wv`): cada uno vería otras paredes. Se sale de la sala.
    if (from !== undefined && cfg.wv !== G.World.WV) {
      G.UI.toast('El anfitrión tiene otra versión del juego: recargad la página para jugar juntos.', 5000);
      G.Social.leaveRoom().finally(() => { G.Net.close(); if (G.Game.state === 'ui') G.MenuUI.open(); });
      return;
    }
    G.LobbyUI.close();
    G.Game.startRun(cfg);
  }
};
