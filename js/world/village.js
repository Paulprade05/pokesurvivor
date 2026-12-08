/* ============ village.js — la aldea del menú: andar, hablar con los Pokémon y entrar en las carpas ============
 * Pedido del dueño (11-11-2026): al entrar al juego se ve a tu Pokémon y lo mueves por una aldea con los controles de la
 * partida (teclado, joystick táctil y mando). Cada carpa abre un apartado del menú de siempre (las mismas pantallas, con
 * los mismos botones: se pulsa el del menú clásico, que sigue en la página, oculto). Para jugar, el Árbol del Portal.
 * Pokémon que pasean, hablan, reaccionan y a veces te siguen un rato; ciclo de día corto (~10 min); un desplegable
 * («Ir a…») abre cualquier apartado sin andar.
 *
 * Cómo encaja:
 *   - Es la pantalla del menú (#scr-menu con la clase .village): menu.js la abre como siempre y aquí se decide si va la
 *     aldea o el menú clásico. El clásico sale sólo si falla el 3D (sin WebGL, three.js no carga, sin el tileset o se
 *     pierde el contexto): decisión del dueño. Con ?clasico en la dirección, también (para probar).
 *   - Dibuja en el lienzo del juego en lugar del fondo del menú (game.js frame: si esto devuelve true, no va Backdrop).
 *     El 3D lo hace village3d.js en un lienzo pequeño que aquí se pasa a la pantalla, y encima los nombres, los bocadillos
 *     y el joystick.
 *   - Sigue siendo «fuera de partida» (G.Game.state 'ui'): el actualizador avisa y recarga igual.
 *   - Al empezar una partida, en iPhone y táctiles se suelta todo lo de la GPU (sleep) y al volver se rehace; en PC se queda
 *     montada (1.5, bloque A: sin tirón al volver).
 * (12-11-2026, pedido del dueño) «Que siempre cargue directamente la aldea»: la pantalla del título no cambia hasta que la
 * aldea está lista (prepare, desde Flow.boot: three.js, el tileset, la escena y los sprites). Mientras se rehace (al
 * volver de una partida) se ve un velo como el del título, nunca el menú clásico ni una aldea a medio montar: el clásico
 * sólo sale si falla el 3D. Tu choza se personaliza con monedas (data/home.js, ui/home-ui.js) y se ve aquí.
 */
G.Village = (() => {
  const $ = id => document.getElementById(id);
  const V = () => G.VILLAGE;
  const TS = 48, SPEED = 200, CYCLE = 600, RUN = 1.75, COUNTER_LIFT = 26;
  let three = 'idle', threeErr = '', T = null;
  let active = false, failed = '', forceClassic = false, glOk = null;
  let pl = null, npcs = [], followers = [], trail = [];
  let view = { cx: 0, cy: 0, w: 960, h: 525, scale: 1, K: 0.18 };
  let t = 0, quick = false, walkPrev = false, saveT = 0, hover = null, near = null, renderAcc = 0, lastShot = null;
  let target = null;                     // andar hasta un sitio (toque o clic): { x, y, then }
  let solids = [];                       // lo que choca: { id, pts } (cascos convexos de los modelos, village3d.js solids) o { x, y, r }
  let solidIx = null, reach = null, pondSolid = false;      // su índice por casillas y lo que se alcanza andando (se rehacen al cambiar)
  let tileWait = 0, lastPartner = '';
  let pet = null, holo = null, homeKey = '', homeOpen = false, homePreview = null, prepP = null;
  let intro = null, flashPending = false, zoom = 1;     // la entrada a la partida (startIntro)
  let outro = null, back = false;                       // la vuelta de la partida por el portal (bloque H: startOutro)
  let curL = null, frameDt = 0;                         // la luz de este fotograma (ciclo y lluvia) y su dt
  let guestsOut = [], guestKey = '';                    // tus invitados de la choza, paseando por el barrio (syncGuestsOut)
  let runHold = false, runLatch = false, runShown = null; // sprint: el botón táctil (mantener o tocar para dejarlo puesto)

  // ---------------- ¿aldea o menú clásico? ----------------
  function webgl() {
    if (glOk === null) glOk = !!(G.Village3D && G.Village3D.probe());
    return glOk;
  }
  /** ¿Se intenta la aldea? (si no, el menú clásico) */
  function wanted() {
    if (forceClassic || failed || typeof document === 'undefined' || !$('scr-menu')) return false;
    if (location.protocol === 'file:') return false;
    if (!G.Tileset || !G.Tileset.enabled() || !G.VILLAGE) return false;
    return webgl();
  }

  function loadThree() {
    if (three !== 'idle') return;
    three = 'loading';
    if (window.PS_THREE) { T = window.PS_THREE; three = 'ready'; return; }
    const done = () => { if (three !== 'loading' || !window.PS_THREE) return; T = window.PS_THREE; three = 'ready'; clearInterval(iv); clearTimeout(t0); if (G.UI.isOpen('scr-menu')) show(); };
    const t0 = setTimeout(() => { if (three === 'loading') { three = 'fail'; threeErr = 'three.js no carga'; clearInterval(iv); if (G.UI.isOpen('scr-menu')) show(); } }, 20000);
    // (Ultra 3D usa el mismo módulo: si ya lo ha pedido, el aviso llega una sola vez; por eso también se mira cada poco.)
    addEventListener('ps-three', done, { once: true });
    const iv = setInterval(done, 150);
    if (!document.querySelector('script[src="js/vendor/three/three-boot.js"]')) {
      const s = document.createElement('script');
      s.type = 'module';
      s.src = 'js/vendor/three/three-boot.js';
      s.onerror = () => { three = 'fail'; threeErr = 'three.js no carga'; clearInterval(iv); clearTimeout(t0); if (G.UI.isOpen('scr-menu')) show(); };
      document.head.appendChild(s);
    }
  }

  /** La llama menu.js al abrir el menú (y aquí, cuando acaba de cargar algo). */
  function show() {
    const scr = $('scr-menu');
    if (!scr) return;
    if (!wanted()) { classic(false); return; }
    loadThree();
    if (three === 'fail') { fail(threeErr || 'three.js'); return; }
    if (three !== 'ready') { waiting(); return; }
    const BI = V().BI;
    if (!G.Tileset.ready(BI)) {
      G.Tileset.preload([BI]);
      waiting();
      if (!tileWait) {
        const t1 = performance.now();
        tileWait = setInterval(() => {
          if (G.Tileset.ready(BI) || performance.now() - t1 > 15000) {
            clearInterval(tileWait); tileWait = 0;
            if (!G.Tileset.ready(BI)) fail('sin tileset'); else if (G.UI.isOpen('scr-menu')) show();
          }
        }, 150);
      }
      return;
    }
    try {
      if (!G.Village3D.started) G.Village3D.start(T);
      if (!G.Village3D.ready) {
        const err = G.Village3D.build();
        if (err) { fail(err, true); return; }
        spawnAll();
      }
    } catch (e) { fail(String(e && e.message || e), true); return; }
    enter();
  }

  /*
   * soft: un fallo que puede pasarse solo (al construir la escena o al perder el contexto: en el iPhone, sin memoria justo
   * al acabar la partida). Antes cualquier fallo dejaba el menú clásico para toda la sesión, y el dueño volvía de cada
   * partida al menú antiguo (12-11-2026). Ahora se reintenta con el velo del título puesto (hasta SOFT_TRIES veces seguidas);
   * sólo si sigue fallando, o si es un fallo de verdad (sin WebGL, sin three.js, sin tileset), sale el clásico.
   */
  const SOFT_TRIES = 3;
  let softTries = 0, softT = 0;
  function fail(why, soft) {
    try { G.Village3D.free(); } catch (e) { /* nada */ }
    if (soft && softTries < SOFT_TRIES) {
      softTries++;
      console.warn('[Aldea] se reintenta (' + softTries + '/' + SOFT_TRIES + '):', why);
      for (const n of npcs) { try { G.Village3D.unsprite(n); } catch (e) { /* nada */ } }
      npcs = []; pl = null; pet = null; holo = null; followers = []; lastPartner = ''; homeKey = ''; prepP = null; guestsOut = []; guestKey = '';
      waiting();
      clearTimeout(softT);
      softT = setTimeout(() => { softT = 0; if (G.UI.isOpen('scr-menu') && !active) show(); }, 700 * softTries);
      return;
    }
    failed = why || 'error';
    console.warn('[Aldea] menú clásico:', failed);
    classic(false);
  }

  /** Menú clásico (sólo si falla el 3D). */
  function classic() {
    active = false;
    const scr = $('scr-menu');
    if (!scr) return;
    scr.classList.remove('village');
    setQuick(false);
    veil(false);
    if (G.MenuUI && G.MenuUI.fitTiles) requestAnimationFrame(() => G.MenuUI.fitTiles());
  }
  /** Mientras se prepara la aldea: el velo del título (nada del menú clásico por debajo). */
  function waiting() {
    active = false;
    const scr = $('scr-menu');
    if (!scr) return;
    scr.classList.add('village');
    setQuick(false);
    veil(true);
  }
  let veilOn = false;
  function veil(on) { veilOn = !!on; const v = $('vil-loading'); if (v) v.classList.toggle('hidden', !on); }

  function enter() {
    const scr = $('scr-menu');
    const was = active;
    active = true;
    softTries = 0;
    scr.classList.add('village');
    veil(false);
    // Tu Pokémon (si lo has cambiado en la Pokédex, el nuevo).
    const s = G.DB.save, dex = s && G.DEX_BY[s.partner] ? s.partner : 25, shiny = !!(s && s.partnerShiny && G.DB.ownsShiny(dex));
    if (dex + '/' + shiny !== lastPartner) {
      lastPartner = dex + '/' + shiny;
      const old = pl;
      pl = mon(dex, shiny, G.Sprites.playerScale(dex));
      pl.r = Math.min(16, G.Sprites.playerRadius(dex));
      if (old) { pl.x = old.x; pl.y = old.y; pl.anim.dir = old.anim.dir; G.Village3D.unsprite(old); }
      else { const p = savedPos(); pl.x = p[0]; pl.y = p[1]; pl.anim.dir = 0; }
      G.Sprites.warm(dex, shiny);
      snapCam();
    }
    if (!was) { snapCam(); renderAcc = 1; walkPrev = false; target = null; buildQuick(); }
    syncHome();
    refreshQuick();
  }

  // ---------------- tu choza (data/home.js) ----------------
  /** Pone la choza como la tienes (o como la estás probando en la tienda de la choza), su mascota y su holograma. */
  function syncHome() {
    if (!G.Home || !G.Village3D.ready) return;
    const cfg = Object.assign({}, G.Home.current(), homePreview || {});
    const s = G.DB.save, pd = s && G.DEX_BY[s.partner] ? s.partner : 25;
    const key = JSON.stringify(cfg) + pd;
    if (key === homeKey) return;
    homeKey = key;
    const info = G.Village3D.setHome(cfg) || {};
    // Lo que no se puede pisar sale de los modelos (también tu choza, su tótem y su decoración).
    setSolids();
    if (pl) unstick(pl);
    // Mascota: uno de tus Pokémon, quieto en su cojín.
    if (pet && pet.anim.dex !== cfg.pet) { G.Village3D.unsprite(pet); npcs = npcs.filter(n => n !== pet); pet = null; }
    if (cfg.pet && !pet) {
      pet = mon(cfg.pet, false);
      const still = G.Sprites.can(cfg.pet, 'Sleep') ? 'Sleep' : 'Idle';
      Object.assign(pet, { home: [tile(V().PET[0]), tile(V().PET[1])], wander: 0, mode: 'still', tt: 1, li: 0, isPet: true,
        lines: ['(Descansa feliz en su cojín.)', '(Se alegra de verte en casa.)', '(Vigila tu choza mientras estás fuera.)'],
        cast: { still, emote: '♥' } });
      pet.x = pet.home[0]; pet.y = pet.home[1]; pet.anim.dir = 0;
      pet.foot = V().npcFoot(true, pet.body);
      if (still === 'Sleep') G.Sprites.sheet(cfg.pet, 'Sleep');
      npcs.push(pet);
    }
    syncGuestsOut(cfg.pet, pd);
    // Holograma: tu Pokémon, de luz, girando sobre el proyector.
    if (holo && (!info.holo || holo.anim.dex !== pd)) { G.Village3D.unsprite(holo); holo = null; }
    if (info.holo && !holo) { holo = mon(pd, false); holo.holo = true; holo.x = info.holo[0]; holo.y = info.holo[1]; }
  }
  /*
   * (17-11-2026) Tus invitados (data/home.js room().guests) también se ven fuera: pasean por el barrio, delante de tu choza,
   * y te siguen un rato si les hablas (como los paseantes). Sin tu compañero (eres tú) ni la mascota del cojín (ya está).
   */
  const GUEST_SPOTS = [[13.8, 33.2], [9.2, 33.2], [16.2, 32.6], [7.6, 32]];
  function syncGuestsOut(petDex, partner) {
    const want = G.Home && G.Home.room ? G.Home.room().guests.filter(d => G.DEX_BY[d] && d !== partner && d !== petDex) : [];
    const key = want.join(',');
    if (key === guestKey) return;
    guestKey = key;
    for (const n of guestsOut) { G.Village3D.unsprite(n); npcs = npcs.filter(o => o !== n); followers = followers.filter(o => o !== n); }
    guestsOut = want.map((d, i) => {
      const n = mon(d, false), at = GUEST_SPOTS[i % GUEST_SPOTS.length];
      Object.assign(n, { home: [tile(at[0]), tile(at[1])], wander: tile(2), mode: 'idle', tt: rnd(0.5, 2.5), li: 0, isGuest: true,
        lines: ['(Vive en tu choza. Se le ve contento.)', '¡Qué bien se vive en tu choza!', '(Te saluda desde el barrio.)'],
        cast: { follow: true, emote: '♥' } });
      n.x = n.home[0]; n.y = n.home[1];
      if (blocked(n.x, n.y, n.r)) unstick(n);
      npcs.push(n);
      return n;
    });
  }

  // ---------------- dentro de tu choza (world/home-in.js) ----------------
  function enterHome() {
    if (!G.HomeIn || !active || !pl) return false;
    target = null; setQuick(false); near = null; prompt();
    followers.forEach(n => { n.mode = 'home'; }); followers = [];
    G.HomeIn.enter();
    shown = '';
    return true;
  }
  /** Sale de la choza: tu Pokémon aparece delante de su puerta, mirando al sur. */
  function exitHome() {
    if (!G.HomeIn || !G.HomeIn.on) return;
    G.HomeIn.leave();
    const h = V().PLACES.find(p => p.id === 'home');
    if (pl && h) { pl.x = tile(h.door[0]); pl.y = tile(h.door[1] + 0.6); pl.anim.dir = 0; unstick(pl); snapCam(); }
    { const s = G.DB.save; syncGuestsOut(G.Home.current().pet, s && G.DEX_BY[s.partner] ? s.partner : 25); }
    shown = ''; near = null; prompt();
    walkPrev = false;
  }

  /** La tienda de la choza (ui/home-ui.js): abierta o cerrada (la cámara va a tu choza) y la pieza que se prueba. */
  function homePanel(on) {
    homeOpen = !!on && active;
    if (!homeOpen) homePreview = null;
    if (homeOpen) { target = null; setQuick(false); }
    syncHome();
  }
  function previewHome(cfg) { homePreview = cfg || null; syncHome(); }

  /*
   * Carga directa (pedido del dueño): Flow.boot espera a esto antes de quitar la pantalla del título.
   * → promesa: true si la aldea queda lista; false si no se usa (falla el 3D: menú clásico) o si tarda más de maxMs
   * (entonces se sigue cargando y, hasta que esté, se ve el velo del título).
   */
  function prepare(maxMs = 20000) {
    if (prepP) return prepP;
    prepP = new Promise(res => {
      if (!wanted()) { res(false); return; }
      const t0 = performance.now();
      let iv = 0;
      const end = v => { clearInterval(iv); res(v); };
      loadThree();
      G.Tileset.preload([V().BI]);
      const step = () => {
        const late = performance.now() - t0 > maxMs;
        if (three === 'fail') { fail(threeErr || 'three.js'); end(false); return; }
        if (failed) { end(false); return; }
        if (three !== 'ready' || !G.Tileset.ready(V().BI)) { if (late) end(false); return; }
        if (!G.Village3D.ready) {
          try {
            if (!G.Village3D.started) G.Village3D.start(T);
            const err = G.Village3D.build();
            if (err) { fail(err, true); end(false); return; }
            spawnAll();
            // Un dibujo de prueba (sin enseñarlo): sube las texturas y prepara los shaders mientras sigue el título.
            const VG = V();
            G.Village3D.render({ cx: VG.W * TS / 2, cy: VG.H * TS / 2, w: 960, h: 540, scale: 1, K: 0.18 }, 0, 0, light(phase()));
          } catch (e) { fail(String(e && e.message || e), true); end(false); return; }
        }
        if (spritesReady() || late) end(true);
      };
      iv = setInterval(step, 100);
      step();
    });
    return prepP;
  }
  /** ¿Están cargados los sprites de tu Pokémon y de los de la aldea? (si no, empiezan a cargarse) */
  function spritesReady() {
    const s = G.DB && G.DB.save, dex = s && G.DEX_BY[s.partner] ? s.partner : 25, shiny = !!(s && s.partnerShiny && G.DB.ownsShiny(dex));
    let ok = G.Sprites.ready(dex, 'Idle', shiny) && G.Sprites.ready(dex, 'Walk', shiny);
    for (const n of npcs) if (!G.Sprites.ready(n.anim.dex, 'Idle')) ok = false;
    return ok;
  }

  // ---------------- entidades ----------------
  function mon(dex, shiny, scale = 1) {
    const anim = new G.Sprites.Animator(dex, scale, shiny);
    // r: para andar (con tope: que quepan por los caminos); body: lo que abulta de verdad (tu Pokémon choca con eso).
    const body = G.Sprites.bodyRadius(dex, scale);
    return { anim, x: 0, y: 0, z: 0, r: Math.min(14, body), body, vx: 0, vy: 0 };
  }
  const tile = v => v * TS;

  function spawnAll() {
    for (const n of npcs) G.Village3D.unsprite(n);
    npcs = []; followers = []; trail = []; guestsOut = []; guestKey = '';
    if (holo) G.Village3D.unsprite(holo);
    pet = null; holo = null; homeKey = '';
    if (pl) { G.Village3D.unsprite(pl); }
    lastPartner = '';
    pl = null;
    setSolids();
    const low = G.Settings.fx === 0;
    // Tenderos: uno en cada sitio que lo tenga, quietos junto a la puerta (mirando al sur).
    for (const p of V().PLACES) {
      if (!p.npc) continue;
      const n = mon(p.npc.dex, false);
      Object.assign(n, { home: [tile(p.npc.at[0]), tile(p.npc.at[1])], wander: p.npc.counter ? 0 : 14, lines: p.npc.lines, place: p, keeper: true, li: 0, mode: 'idle', tt: rnd(1, 3) });
      n.x = n.home[0]; n.y = n.home[1];
      npcs.push(n);
    }
    for (const c of V().CAST) {
      if (low && !c.lowq) continue;
      const n = mon(c.dex, false);
      Object.assign(n, { home: [tile(c.at[0]), tile(c.at[1])], wander: c.still ? 0 : tile(c.r || 2), lines: c.lines, cast: c, li: 0, mode: c.still ? 'still' : 'idle', tt: rnd(0.5, 3), fly: !!c.fly, water: !!c.water });
      n.x = n.home[0]; n.y = n.home[1];
      if (c.dir != null) n.anim.dir = c.dir;
      if (c.still === 'Sleep' || c.nap) G.Sprites.sheet(c.dex, 'Sleep');
      // (Bloque H) Los de una hora (when): fuera hasta que les toque (npcTick, timed).
      if (c.when) { n.when = c.when; n.away = true; n.hide = true; }
      // Los quietos (Snorlax dormido...) abultan lo que su dibujo de ahora (tumbado es más ancho que de pie).
      if (c.still) { const m = G.Sprites.animMeta(c.dex, c.still); if (m) n.body = Math.max(n.body, Math.min(40, m.w * 0.3 * 2)); }
      n.foot = V().npcFoot(!!c.still && !c.water, n.body);
      npcs.push(n);
    }
  }
  const rnd = (a, b) => a + Math.random() * (b - a);

  // ---------------- choques ----------------
  /*
   * (Pulido 12-11-2026, «el personaje atraviesa ciertas cosas») Antes chocaban un rectángulo por sitio (su w × h) y un
   * círculo por decorado (r), que no casaban con lo que se ve: la valla, las setas, el banco o las raíces no chocaban y
   * a las carpas se entraba por los lados. Ahora chocan los propios modelos (G.Village3D.solids: el casco convexo de cada
   * pieza en el suelo), el bosque del borde y la charca (por casillas) y los Pokémon de la aldea que no te siguen.
   * Nunca se queda uno atascado: si ya estás metido en algo, puedes salir (VILLAGE.hits, from), y si acabas en un sitio
   * al que no se llega andando (un hueco entre cosas), unstick te lleva al punto libre más cercano que sí.
   */
  function setSolids() {
    solids = (G.Village3D.solids && G.Village3D.solids()) || [];
    solidIx = V().index(solids);
    pondSolid = solids.some(o => o.id === 'pond');
    reach = null;
  }
  /** ¿Choca el círculo (x, y, r)? who: quién se mueve (su sitio de ahora es de donde viene; agua: vuela o nada). */
  function blocked(x, y, r, who) {
    const VG = V(), from = who && who.x != null ? [who.x, who.y] : null;
    const tx0 = Math.floor((x - r) / TS), tx1 = Math.floor((x + r) / TS), ty0 = Math.floor((y - r) / TS), ty1 = Math.floor((y + r) / TS);
    for (let ty = ty0; ty <= ty1; ty++) for (let tx = tx0; tx <= tx1; tx++) {
      const tr = VG.terrainAt(tx, ty);
      // (La charca choca por su elipse, de los modelos: sus casillas, no.)
      if (!tr || (tr === 2 && (pondSolid || (who && (who.fly || who.water))))) continue;
      // círculo contra casilla (si ya estaba dentro, puede salir)
      const d = boxDist(tx, ty, x, y);
      if (d < r && !(from && d > boxDist(tx, ty, from[0], from[1]) + 1e-3)) return true;
    }
    if (who && (who.water || who.fly)) return false;
    if (solidIx && VG.hits(solidIx, x, y, r, from)) return true;
    // (13-11-2026, «hay veces que me choco con los Pokémon») Tu Pokémon sólo choca con los quietos y grandes (Snorlax
    // dormido...), y con una huella pequeña (VILLAGE.npcFoot); a los demás los apartas con un empujón suave (npcTick).
    if (who && who === pl) for (const n of npcs) {
      if (!n.foot || n.hide) continue;
      const R = r + n.foot, d = Math.hypot(x - n.x, y - n.y);
      if (d < R && d < Math.hypot(from[0] - n.x, from[1] - n.y) - 1e-3) return true;
    }
    return false;
  }
  function boxDist(tx, ty, x, y) {
    const cx = Math.max(tx * TS, Math.min(x, tx * TS + TS)), cy = Math.max(ty * TS, Math.min(y, ty * TS + TS));
    return Math.hypot(cx - x, cy - y);
  }
  /** Mueve con choques (resbala por las paredes). → lo que se ha movido. */
  function move(e, dx, dy) {
    const x0 = e.x, y0 = e.y;
    if (!blocked(e.x + dx, e.y + dy, e.r, e)) { e.x += dx; e.y += dy; }
    else if (!blocked(e.x + dx, e.y, e.r, e)) e.x += dx;
    else if (!blocked(e.x, e.y + dy, e.r, e)) e.y += dy;
    return Math.hypot(e.x - x0, e.y - y0);
  }
  /** Lo que se alcanza andando desde la entrada (rejilla de 12; con el radio más grande de un Pokémon tuyo). */
  const REACH_R = 16;
  function reachMap() {
    if (!reach) { const VG = V(); reach = VG.flood((x, y) => !blocked(x, y, REACH_R), tile(VG.SPAWN[0]), tile(VG.SPAWN[1]), 12); }
    return reach;
  }
  function nearReach(x, y, d) {
    for (let k = 0; k <= d; k += 6) for (let a = 0; a < 6.283; a += 0.5) if (reachable(x + Math.cos(a) * k, y + Math.sin(a) * k)) return true;
    return false;
  }
  function reachable(x, y) {
    const m = reachMap(), cx = Math.floor(x / m.step), cy = Math.floor(y / m.step);
    return cx >= 0 && cy >= 0 && cx < m.cw && cy < m.ch && !!m.seen[cy * m.cw + cx];
  }
  /** Si e está metido en algo o en un hueco al que no se llega, lo saca al punto alcanzable más cercano. → si lo ha movido. */
  function unstick(e) {
    if (!blocked(e.x, e.y, e.r) && reachable(e.x, e.y)) return false;
    const m = reachMap();
    let best = null, bd = 1e18;
    const cx = Math.floor(e.x / m.step), cy = Math.floor(e.y / m.step);
    for (let rr = 0; rr < 40 && !best; rr++) for (let y = cy - rr; y <= cy + rr; y++) for (let x = cx - rr; x <= cx + rr; x++) {
      if (Math.max(Math.abs(x - cx), Math.abs(y - cy)) !== rr || x < 0 || y < 0 || x >= m.cw || y >= m.ch || !m.seen[y * m.cw + x]) continue;
      const px = (x + 0.5) * m.step, py = (y + 0.5) * m.step, d = (px - e.x) ** 2 + (py - e.y) ** 2;
      if (d < bd && !blocked(px, py, e.r)) { bd = d; best = [px, py]; }
    }
    if (!best) return false;
    e.x = best[0]; e.y = best[1];
    return true;
  }

  // ---------------- cámara ----------------
  function camSize() {
    const C = G.Camera;
    view.scale = C.scale || 1;
    view.w = C.w || innerWidth / view.scale;
    view.h = C.h || innerHeight / view.scale;
    view.K = C.ULTRA || 0.18;
    if (zoom !== 1) { view.scale *= zoom; view.w /= zoom; view.h /= zoom; }
  }
  function camTarget() {
    const VG = V(), W = VG.W * TS, Hh = VG.H * TS;
    // Que no se salga del plano (con lo que se ve de más por arriba con la perspectiva).
    const hw = view.w / 2, hh = view.h / 2;
    // Con la tienda de la choza abierta, la cámara mira tu choza (a la izquierda: el panel va a la derecha).
    let fx0 = pl.x, fy0 = pl.y;
    if (homeOpen) { const h = V().PLACES.find(p => p.id === 'home'); fx0 = tile(h.x) + Math.min(view.w * 0.22, 300); fy0 = tile(h.y) + 40; }
    // Cerca del Altar del Portal la cámara sube un poco: se ve el altar entero (tu Pokémon queda más abajo).
    const tree = V().PLACES[0], kx = Math.max(0, 1 - Math.abs(fx0 - tile(tree.x)) / tile(7)), ky = Math.max(0, 1 - Math.abs(fy0 - tile(tree.door[1] + 1)) / tile(5));
    // (Que tu Pokémon quede por encima del botón de abajo: en el móvil en horizontal, la pantalla es baja y sube menos.)
    const upMax = Math.max(0, (innerHeight / 2 - 130) / view.scale - 20);
    const up = Math.min(150, upMax) * Math.min(1, kx * 1.4) * Math.min(1, ky * 1.4);
    const x = Math.max(hw, Math.min(W - hw, fx0)), y = Math.max(hh * 1.02, Math.min(Hh - hh * 0.9, fy0 - 20 - up));
    return [W < view.w ? W / 2 : x, Hh < view.h ? Hh / 2 : y];
  }
  function snapCam() { if (!pl) return; camSize(); const [x, y] = camTarget(); view.cx = x; view.cy = y; }

  function savedPos() {
    try {
      const p = JSON.parse(sessionStorage.getItem('ps.vil.pos') || 'null');
      if (Array.isArray(p) && isFinite(p[0]) && isFinite(p[1]) && !blocked(p[0], p[1], 14) && reachable(p[0], p[1])) return p;
    } catch (e) { /* nada */ }
    return [tile(V().SPAWN[0]), tile(V().SPAWN[1])];
  }

  // ---------------- ciclo del día ----------------
  // (12-11-2026) Bosque bioluminiscente: casi siempre de noche (luz de luna azul y violeta). Un rato del ciclo amanece
  // con bruma verde (algo más de luz y más niebla) y vuelve la noche; lo que brilla, brilla siempre (más de noche).
  // [fase, luz ambiente rgb, su fuerza, luna rgb, su fuerza, altura, noche 0..1, bruma 0..1, niebla]
  // (13-11-2026, el dueño: «se ve demasiado oscuro») Más luz de ambiente y de luna en todo el ciclo, con la luz menos azul
  // (de noche se distinguen los colores); sigue siendo de noche: lo que brilla, brilla igual (más los faroles, que
  // ahora alumbran: village3d.js lamp).
  const KEYS = [
    [0.00, [0.54, 0.6, 0.88], 0.9, [0.68, 0.76, 1], 0.38, 0.9, 1, 0, 1],
    [0.40, [0.54, 0.6, 0.88], 0.9, [0.68, 0.76, 1], 0.38, 0.9, 1, 0, 1],
    [0.52, [0.6, 0.74, 0.82], 0.94, [0.78, 0.98, 0.92], 0.42, 0.65, 0.65, 1, 1.4],
    [0.66, [0.64, 0.8, 0.8], 0.98, [0.9, 1, 0.92], 0.46, 0.75, 0.5, 0.6, 1.2],
    [0.78, [0.58, 0.6, 0.88], 0.92, [0.74, 0.74, 1], 0.4, 0.85, 0.85, 0.2, 1],
    [1.00, [0.54, 0.6, 0.88], 0.9, [0.68, 0.76, 1], 0.38, 0.9, 1, 0, 1]
  ];
  let phaseOverride = null;
  function phase() {
    if (phaseOverride != null) return phaseOverride;
    let t0 = 0;
    try { t0 = +localStorage.getItem('ps.vil.t0') || 0; } catch (e) { /* nada */ }
    const now = Date.now();
    if (!t0) { t0 = now - 0.12 * CYCLE * 1000; try { localStorage.setItem('ps.vil.t0', String(t0)); } catch (e) { /* nada */ } }
    return (((now - t0) / 1000) % CYCLE) / CYCLE;
  }
  function light(ph) {
    let i = 0;
    while (i < KEYS.length - 2 && KEYS[i + 1][0] <= ph) i++;
    const a = KEYS[i], b = KEYS[i + 1], k = Math.max(0, Math.min(1, (ph - a[0]) / Math.max(1e-6, b[0] - a[0])));
    const L = (u, v) => u + (v - u) * k, L3 = (u, v) => u.map((x, j) => L(x, v[j]));
    // La luna va despacio de un lado a otro (las sombras se rehacen sólo cuando cambia: ver village3d.js setLight).
    return { amb: L3(a[1], b[1]), ai: L(a[2], b[2]), sun: L3(a[3], b[3]), si: L(a[4], b[4]), el: L(a[5], b[5]), night: L(a[6], b[6]), dusk: L(a[7], b[7]),
      mist: L(a[8], b[8]), az: -1.1 - Math.round(ph * 12) / 12 * 1.2 };
  }

  // ---------------- cada fotograma ----------------
  const BIG = ['scr-dex', 'scr-upgrades', 'scr-shop', 'scr-bag', 'scr-gacha', 'scr-compendium', 'scr-goals', 'scr-rank', 'scr-friends', 'scr-lobby'];
  /** ¿Hay otra pantalla por encima de la aldea? → 0 no, 1 una ventana, 2 una grande (casi tapa la aldea). */
  // (Rendimiento, 13-11-2026) Se pregunta varias veces por fotograma (frame y walking): una consulta al DOM por fotograma
  //  (covN sube al empezar cada uno, en frame).
  let covN = 0, covT = -1, covV = 0;
  function covered() {
    if (covN === covT) return covV;
    covT = covN;
    const other = document.querySelector('.scr:not(.hidden):not(#scr-menu)');
    if (!other) return (covV = document.querySelector('.ask-scr') ? 1 : 0);
    return (covV = BIG.some(id => G.UI.isOpen(id)) ? 2 : 1);
  }
  /** ¿Se está paseando? (la aldea a la vista, sin nada encima ni el desplegable abierto) */
  function walking() {
    if (!active || quick || homeOpen || !G.Game || G.Game.state !== 'ui' || !G.UI.isOpen('scr-menu')) return false;
    const tap = $('tap-start'), boot = $('boot');
    if ((tap && !tap.classList.contains('hidden')) || (boot && !boot.classList.contains('hidden'))) return false;
    return !covered();
  }

  /** game.js: el fondo del menú. → true si lo ha dibujado la aldea (y entonces no va Backdrop). */
  function frame(ctx, w, h, dpr, real) {
    covN++;
    if (!active || !G.UI.isOpen('scr-menu') || !pl) return false;
    if (G.Village3D.lost) { fail('contexto WebGL perdido', true); return false; }
    const dt = Math.min(1 / 20, Math.max(0, real || 0));
    const cov = covered(), walk = walking();
    if (cov === 2) { walkPrev = false; return true; }          // tapada: se queda quieta (como el fondo del menú)
    t += dt;
    // Dentro de tu choza: la dibuja home-in.js (nada de 3D).
    if (G.HomeIn && G.HomeIn.on) {
      const inWalk = active && !quick && G.Game && G.Game.state === 'ui' && G.UI.isOpen('scr-menu') && !covered();
      if (inWalk && walkPrev && !homeOpen && (G.Input.tap('escape') || G.Input.tap('keym'))) { exitHome(); walkPrev = false; return true; }
      runBtn(inWalk && !homeOpen);
      // (mando, 21-11-2026) Con el editor abierto (homeOpen) también valen las teclas (mover el mueble con las flechas,
      //  Intro para dejarlo): antes walkPrev era siempre false con él abierto y no se podía colocar sin ratón.
      G.HomeIn.frame(ctx, w, h, dpr, dt, inWalk && !homeOpen, walkPrev || (inWalk && homeOpen), running());
      walkPrev = inWalk && !homeOpen;
      return true;
    }
    camSize();
    curL = light(phase()); frameDt = dt;
    if (G.VillageLife) { const ev = G.VillageLife.tick(dt, view, curL.night); if (ev.rainStart) rainTalk(); }
    // (Bloque H) Al volver de una partida, primero sales por el portal (en cuanto la aldea se ve sin nada encima).
    if (back && walk && !intro && !outro) startOutro();
    if (intro) introTick(dt);
    else if (outro) outroTick(dt);
    else if (walk) { update(dt, walkPrev); G.Village3D.tune && G.Village3D.tune(real); } else idle(dt);
    runBtn(walk && !intro && !outro);
    if (!active || !pl) return true;                // (la entrada ha acabado: ya ha empezado la partida y la aldea duerme)
    walkPrev = walk;
    // Con una ventana encima, a 20 FPS (casi no se ve y calienta menos).
    renderAcc += dt;
    if (cov && renderAcc < 1 / 20 && lastShot) return true;
    renderAcc = 0;
    draw(ctx, w, h, dpr, dt);
    return true;
  }

  function update(dt, keysOk) {
    // --- tu Pokémon ---
    const ax = G.Input.axis();
    let mx = ax[0], my = ax[1];
    if (mx || my) target = null;
    else if (target) {
      const dx = target.x - pl.x, dy = target.y - pl.y, d = Math.hypot(dx, dy);
      if (d < 8) { const then = target.then; target = null; if (then) then(); }
      else { mx = dx / d; my = dy / d; }
    }
    // (17-11-2026, pedido del dueño) Sprint: Mayús en el PC, B en el mando y el botón de correr en el móvil.
    const run = running();
    const sp = SPEED * (run ? RUN : 1) * Math.min(1, Math.hypot(mx, my));
    let moved = 0;
    if (sp > 1) {
      moved = move(pl, mx / Math.hypot(mx, my) * sp * dt, my / Math.hypot(mx, my) * sp * dt);
      pl.anim.dir = G.Sprites.dirFromAngle(Math.atan2(my, mx));
      if (target && moved < sp * dt * 0.2) { target.stuck = (target.stuck || 0) + dt; if (target.stuck > 0.45) { const then = target.then; target = null; if (then && near && near.goal === then.goal) then(); } }
      const last = trail[0];
      if (!last || Math.hypot(last[0] - pl.x, last[1] - pl.y) > 10) { trail.unshift([pl.x, pl.y]); if (trail.length > 60) trail.pop(); }
    }
    pl.anim.loop(moved > 0.2 ? 'Walk' : 'Idle', run && moved > 0.2 ? 1.6 : 1);
    pl.anim.update(dt);
    // (Si algo se le ha puesto encima, p. ej. una pieza nueva de tu choza, sale de ahí.)
    if (!moved && blocked(pl.x, pl.y, pl.r)) unstick(pl);
    // --- cámara ---
    const [tx, ty] = camTarget();
    view.cx = G.U.damp(view.cx, tx, 8, dt); view.cy = G.U.damp(view.cy, ty, 8, dt);
    npcTick(dt);
    // --- qué hay cerca: una puerta o un Pokémon ---
    near = nearest();
    prompt();
    // --- teclas (no en el fotograma en que se vuelve a la aldea: el Esc de cerrar una pantalla no abre el desplegable) ---
    if (keysOk) {
      if (G.Input.tap('escape') || G.Input.tap('keym')) { setQuick(true); return; }
      if (G.Input.tap('keye') || G.Input.tap('enter') || G.Input.tap('space') || G.Input.act('open')) act();
    }
    saveT += dt;
    if (saveT > 1) { saveT = 0; try { sessionStorage.setItem('ps.vil.pos', JSON.stringify([Math.round(pl.x), Math.round(pl.y)])); } catch (e) { /* nada */ } }
  }
  /** Con algo encima: los demás siguen a lo suyo; tu Pokémon, quieto. */
  function idle(dt) {
    pl.anim.loop('Idle'); pl.anim.update(dt);
    if (homeOpen) { const [tx, ty] = camTarget(); view.cx = G.U.damp(view.cx, tx, 5, dt); view.cy = G.U.damp(view.cy, ty, 5, dt); }
    npcTick(dt);
    if (near) { near = null; prompt(); }
  }

  // ---------------- los Pokémon de la aldea ----------------
  function npcTick(dt) {
    for (const n of npcs) {
      if (n.when && !timed(n, dt)) continue;
      n.tt -= dt;
      if (n.bubble && (n.bubble.t -= dt) <= 0) n.bubble = null;
      if (n.emote && (n.emote.t -= dt) <= 0) n.emote = null;
      const dP = Math.hypot(pl.x - n.x, pl.y - n.y);
      let moving = false;
      if (n.mode === 'still') {
        const c = n.cast;
        n.anim.loop(c.still === 'Sleep' && G.Sprites.ready(n.anim.dex, 'Sleep') ? 'Sleep' : 'Idle');
        // Magikarp salta de vez en cuando; Snorlax, dormido.
        if (n.water && n.tt <= 0) { n.tt = rnd(2.5, 6); n.anim.play('Hop'); }
      } else if (n.mode === 'nap') {
        // (Bloque H) Duerme de noche en su sitio; se despierta con el amanecer.
        if (!(curL && curL.night > 0.95)) { n.mode = 'idle'; n.tt = rnd(0.5, 2); emote(n, '!'); }
        else if (n.tt <= 0) { n.tt = rnd(5, 9); if (dP < 160) emote(n, 'z'); }
      } else if (n.mode === 'wait') {
        // Espera a que llegue el que viene a charlar (mirándolo).
        const m = n.chatWith;
        if (!m || m.chatWith !== n || m.mode !== 'walk' || n.tt <= 0) endChat(n);
        else n.anim.dir = G.Sprites.dirFromAngle(Math.atan2(m.y - n.y, m.x - n.x));
      } else if (n.mode === 'chat') {
        chatTick(n, dt);
      } else if (n.mode === 'follow') {
        const i = followers.indexOf(n), p = trail[Math.min(trail.length - 1, 4 + i * 5)] || [pl.x, pl.y];
        const dx = p[0] - n.x, dy = p[1] - n.y, d = Math.hypot(dx, dy);
        if (d > 14 && dP > 40) {
          const sp = Math.min(SPEED * (running() ? RUN + 0.05 : 1.05), d * 4);
          moving = move(n, dx / d * sp * dt, dy / d * sp * dt) > 0.2;
          if (moving) n.anim.dir = G.Sprites.dirFromAngle(Math.atan2(dy, dx));
          // Si se queda atrás o atascado, aparece a tu lado.
          if (d > 360) { n.x = p[0]; n.y = p[1]; }
        } else if (dP < 60) n.anim.dir = G.Sprites.dirFromAngle(Math.atan2(pl.y - n.y, pl.x - n.x));
        if (n.tt <= 0) { n.mode = 'home'; followers = followers.filter(f => f !== n); say(n, G.U.pick(V().BYE), 2.4); }
      } else if (n.mode === 'home' || n.mode === 'walk') {
        const [hx, hy] = n.mode === 'home' ? n.home : n.goal;
        const dx = hx - n.x, dy = hy - n.y, d = Math.hypot(dx, dy);
        if (d < 6 || n.tt < -6) { n.mode = 'idle'; n.tt = rnd(1.4, 4); if (n.chatWith) { if (d < 16) startChat(n); else endChat(n); } }
        else {
          const sp = n.keeper ? 40 : n.mode === 'home' ? 110 : 55;
          const m = move(n, dx / d * sp * dt, dy / d * sp * dt);
          moving = m > 0.15;
          if (moving) n.anim.dir = G.Sprites.dirFromAngle(Math.atan2(dy, dx));
          else if (n.mode === 'walk') { n.mode = 'idle'; n.tt = rnd(0.8, 2); if (n.chatWith) endChat(n); }
          else if (n.mode === 'home' && n.tt < -3) { n.x = n.home[0]; n.y = n.home[1]; }
        }
      } else if (n.mode === 'idle') {
        // Te mira si pasas cerca (y a veces se sorprende).
        if (dP < 96) {
          n.anim.dir = G.Sprites.dirFromAngle(Math.atan2(pl.y - n.y, pl.x - n.x));
          if (!n.seen && n.cast && Math.random() < 0.35) { n.seen = true; emote(n, n.cast.emote || '!'); }
        } else { n.seen = false; if (n.keeper && n.tt <= 0) n.anim.dir = 0; }
        if (n.tt <= 0) {
          n.tt = rnd(1.5, 4.5);
          // (Bloque H) Los que duermen de noche (nap), a dormir; y a veces dos se juntan a charlar.
          if (n.cast && n.cast.nap === 'night' && curL && curL.night > 0.95 && dP > 80 && G.Sprites.can(n.anim.dex, 'Sleep')) { n.mode = 'nap'; n.tt = rnd(2, 5); }
          else if (dP > 90 && Math.random() < 0.22 && proposeChat(n)) { /* va a charlar */ }
          else if (n.wander > 0 && dP > 70 && Math.random() < 0.7) {
            for (let k = 0; k < 6; k++) {
              const a = Math.random() * 6.2832, r = Math.random() * n.wander;
              const gx = n.home[0] + Math.cos(a) * r, gy = n.home[1] + Math.sin(a) * r;
              if (!blocked(gx, gy, n.r, n) && !V().doorLane(gx, gy, n.r)) { n.goal = [gx, gy]; n.mode = 'walk'; n.tt = 0; break; }
            }
          } else if (Math.random() < 0.25) n.anim.play(G.U.pick(['Attack', 'Charge']));
          // Si lo han empujado lejos de su sitio o se ha quedado en el pasillo de una puerta, vuelve a casa.
          if (n.mode === 'idle' && (Math.hypot(n.x - n.home[0], n.y - n.home[1]) > n.wander + 30 || (V().doorLane(n.x, n.y) && !V().doorLane(n.home[0], n.home[1])))) { n.mode = 'home'; n.tt = 0; }
        }
      }
      // Empujón suave: si pasas por encima de uno que no choca, se aparta (sin frenarte); los quietos, no se mueven.
      if (!n.foot && n.mode !== 'still' && !n.holo && dP < pl.r + n.r && dP > 0.1) {
        const push = Math.min(pl.r + n.r - dP, 150 * dt) + 0.5;
        if (move(n, (n.x - pl.x) / dP * push, (n.y - pl.y) / dP * push) < 0.1) move(n, -(n.y - pl.y) / dP * push, (n.x - pl.x) / dP * push);
      }
      n.anim.loop(n.mode === 'still' ? n.anim.base : n.mode === 'nap' ? 'Sleep' : moving ? 'Walk' : 'Idle');
      n.anim.update(dt);
    }
  }

  // ---------------- vida de la aldea (bloque H de la 1.0, 24-11-2026) ----------------
  /*
   * Pedido del dueño: «Pokémon que pasean y hacen cosas» y «Pokémon de día y de noche». Además de pasear, mirarte y seguirte:
   *   - charlan: dos paseantes cerca y quietos se juntan, se miran y se dicen cosas (VILLAGE.CHAT) o se ríen;
   *   - duermen: los de día (cast.nap) se echan a dormir en noche cerrada y se despiertan con el amanecer;
   *   - los de una hora (cast.when): llegan andando cuando les toca (noche cerrada o la bruma del amanecer) y se van al
   *     cambiar (se desvanecen mientras se alejan); mientras no están, no se ven, no chocan y no se les habla (hide);
   *   - con la lluvia, alguno lo comenta (rainTalk); al volver tú de una partida, el guardián del altar te saluda (welcome).
   */
  const nightNow = () => (curL ? curL.night : 1);
  const hourOk = when => (when === 'night' ? nightNow() > 0.95 : nightNow() < 0.75);
  /** Los de una hora: llegan, están o se van. → false si ahora no está (no se hace nada más con él). */
  function timed(n, dt) {
    const want = hourOk(n.when);
    if (n.away) {
      if (!want) return false;
      n.away = false; n.hide = false; n.leaving = false;
      // La primera vez (al abrir la aldea) ya está en su sitio; después, llega andando desde algo lejos.
      if (!n.seenOnce) { n.seenOnce = true; n.fade = 1; n.mode = 'idle'; n.tt = rnd(0.5, 2); return true; }
      for (let k = 0; k < 10; k++) {
        const a = Math.random() * 6.2832, d = tile(3 + Math.random() * 2), x = n.home[0] + Math.cos(a) * d, y = n.home[1] + Math.sin(a) * d;
        if ((n.fly || !blocked(x, y, n.r, n)) && reachable(x, y)) { n.x = x; n.y = y; break; }
      }
      n.mode = 'home'; n.tt = 0; n.fade = 0;
      return true;
    }
    n.seenOnce = true;
    if (!want && !n.leaving && n.mode !== 'follow') {
      n.leaving = true;
      if (n.chatWith) endChat(n);
      const a = Math.random() * 6.2832, d = tile(4);
      n.goal = [n.home[0] + Math.cos(a) * d, n.home[1] + Math.sin(a) * d]; n.mode = 'walk'; n.tt = 0;
      if (Math.hypot(pl.x - n.x, pl.y - n.y) < tile(6)) say(n, G.U.pick(V().BYE), 2.2);
    }
    if (n.leaving) {
      n.fade = Math.max(0, (n.fade == null ? 1 : n.fade) - dt * 0.45);
      if (n.fade <= 0) { n.away = true; n.hide = true; n.leaving = false; n.mode = 'idle'; n.bubble = null; n.emote = null; n.x = n.home[0]; n.y = n.home[1]; return false; }
    } else if (n.fade != null && n.fade < 1) n.fade = Math.min(1, n.fade + dt * 1.2);
    return true;
  }
  /** Paseante libre (puede charlar): ni tendero, ni quieto, ni mascota, ni siguiéndote, ni yéndose. */
  const free = o => !o.hide && !o.leaving && !!o.cast && !o.keeper && !o.isPet && !o.cast.still && o.wander > 0 && !o.chatWith && o.mode === 'idle';
  function proposeChat(n) {
    if (!free(n)) return false;
    const m = npcs.find(o => o !== n && free(o) && Math.hypot(o.x - n.x, o.y - n.y) < tile(5));
    if (!m) return false;
    const gx = m.x + (n.x < m.x ? -34 : 34), gy = m.y + 4;
    if (!n.fly && blocked(gx, gy, n.r, n)) return false;
    n.goal = [gx, gy]; n.mode = 'walk'; n.tt = 0; n.chatWith = m;
    m.chatWith = n; m.mode = 'wait'; m.tt = 8;
    return true;
  }
  function startChat(n) {
    const m = n.chatWith;
    if (!m || m.chatWith !== n || m.hide || m.mode !== 'wait') { endChat(n); return; }
    const c = { t: 0.6, turn: 0, a: n, b: m };
    n.chat = m.chat = c; n.mode = m.mode = 'chat';
    n.anim.dir = G.Sprites.dirFromAngle(Math.atan2(m.y - n.y, m.x - n.x));
    m.anim.dir = G.Sprites.dirFromAngle(Math.atan2(n.y - m.y, n.x - m.x));
  }
  function chatTick(n, dt) {
    const c = n.chat;
    if (!c || c.a.mode !== 'chat' || c.b.mode !== 'chat') { endChat(n); return; }
    if (n !== c.a) return;                           // (lo lleva el que vino)
    c.t -= dt;
    if (c.t > 0) return;
    if (c.turn >= 4) { endChat(n); return; }
    const who = c.turn % 2 ? c.b : c.a;
    c.turn++; c.t = 1.4;
    if (Math.random() < 0.55) say(who, G.U.pick(V().CHAT), 1.5);
    else emote(who, G.U.pick(['♪', '!', '♥', '?', '…']));
    const k = G.Sprites.choose(who.anim.dex, false, ['Nod', 'Hop', 'Pose']);
    if (k) who.anim.play(k);
  }
  /** Acaba la charla (o la espera) de n y de con quien estaba. */
  function endChat(n) {
    const c = n.chat, list = c ? [c.a, c.b] : [n, n.chatWith];
    for (const o of list) {
      if (!o) continue;
      if (o.mode === 'chat' || o.mode === 'wait') { o.mode = 'idle'; o.tt = rnd(2, 5); }
      o.chatWith = null; o.chat = null;
    }
  }
  /** Empieza a llover: alguno cerca lo comenta. */
  function rainTalk() {
    if (!pl) return;
    const near = npcs.filter(n => !n.hide && n.mode !== 'still' && n.mode !== 'nap' && Math.hypot(pl.x - n.x, pl.y - n.y) < tile(8));
    if (near.length) say(G.U.pick(near), G.U.pick(V().RAIN), 3);
  }
  /** Al volver de una partida: el guardián del altar te saluda y los de cerca se alegran. */
  function welcome() {
    for (const n of npcs) {
      if (n.hide) continue;
      if (n.place && n.place.id === 'play') { n.anim.dir = G.Sprites.dirFromAngle(Math.atan2(pl.y - n.y, pl.x - n.x)); say(n, G.U.pick(V().WELCOME), 3.2); }
      else if (n.mode !== 'still' && n.mode !== 'nap' && Math.hypot(pl.x - n.x, pl.y - n.y) < tile(6)) emote(n, Math.random() < 0.5 ? '!' : '♥');
    }
  }

  function say(n, text, secs = 3.6) { n.bubble = { text: G.T(text), t: secs, at: t }; }
  function emote(n, sym) { n.emote = { sym, t: 1.6 }; }

  function talk(n) {
    n.anim.dir = G.Sprites.dirFromAngle(Math.atan2(pl.y - n.y, pl.x - n.x));
    pl.anim.dir = G.Sprites.dirFromAngle(Math.atan2(n.y - pl.y, n.x - pl.x));
    const line = n.lines[n.li % n.lines.length];
    n.li++;
    G.Audio.sfx('click');
    G.Sprites.warm(n.anim.dex);
    if (n.mode === 'nap') { say(n, G.U.pick(V().NAP)); emote(n, 'z'); return; }
    if (n.chatWith) endChat(n);
    if (n.mode === 'still') {
      say(n, line);
      if (n.cast.still === 'Sleep') emote(n, 'z');
      else if (n.water) n.anim.play('Hop');
      return;
    }
    // Reacciona: salta, asiente o hace lo suyo (lo que tenga cargado; si no, su ataque).
    n.anim.play(G.Sprites.choose(n.anim.dex, false, ['Hop', 'Nod', 'Pose', 'Attack']) || 'Attack');
    emote(n, (n.cast && n.cast.emote) || '!');
    // Los que pueden, te siguen un rato (la segunda vez que les hablas, seguro).
    if (n.cast && n.cast.follow && n.mode !== 'follow' && followers.length < 3 && (n.li >= 2 || Math.random() < 0.4)) {
      n.mode = 'follow'; n.tt = 25; followers.push(n);
      say(n, G.U.pick(V().FOLLOW), 2.6);
      return;
    }
    say(n, line);
    if (n.mode !== 'follow') { n.mode = 'idle'; n.tt = Math.max(n.tt, 3); }
  }

  // ---------------- puertas y avisos ----------------
  function nearest() {
    let best = null, bd = 1e9;
    // (13-11-2026) La zona de entrar es más grande (ENTER) y la puerta gana al Pokémon que tengas al lado (antes, con un
    // tendero o la mascota cerca, salía «Hablar» y no había forma de entrar).
    for (const p of V().PLACES) {
      const d = Math.hypot(pl.x - tile(p.door[0]), pl.y - tile(p.door[1]));
      if (d < V().ENTER && d < bd) { best = { place: p, goal: 'p:' + p.id }; bd = d; }
    }
    for (const n of npcs) {
      if (n.hide) continue;
      const d = Math.hypot(pl.x - n.x, pl.y - n.y);
      if (d < 60 && d + (best ? 44 : 14) < bd) { best = { npc: n, goal: 'n:' + npcs.indexOf(n) }; bd = d; }
    }
    return best;
  }
  let shown = '';
  function prompt() {
    const b = $('vil-act');
    if (!b) return;
    const k = !near ? '' : near.place ? 'p' + near.place.id + (G.Social && G.Social.room ? 'r' : '') : 'n' + near.goal;
    if (k === shown) return;
    shown = k;
    b.classList.toggle('hidden', !near);
    if (!near) return;
    const p = near.place;
    const actTxt = p ? (p.go === 'play' && G.Social && G.Social.room ? 'A tu sala' : p.act) : 'Hablar';
    const name = p ? p.name : (G.DEX_BY[near.npc.anim.dex] || {}).name || '';
    $('vil-act-t').textContent = G.T(actTxt);
    $('vil-act-s').textContent = p ? G.T(p.name) : name;
    $('vil-act-ico').innerHTML = p ? G.Icons.html(p.icon, 24) : G.UI.svg('heart', 20);
    b.classList.toggle('play', !!(p && p.go === 'play'));
    keyHint();
  }
  function keyHint() {
    const k = $('vil-key');
    if (!k) return;
    const pad = G.Pad && G.Pad.recent, touch = G.Touch && G.Touch.active;
    // (mando, 21-11-2026) Con mando, el botón elegido para «Abrir cofres · entrar y hablar».
    k.textContent = pad ? G.Pad.label('open') || '—' : 'E';
    k.classList.toggle('hidden', !!touch && !pad);
  }

  function act() {
    if (G.HomeIn && G.HomeIn.on) { G.HomeIn.act(); return; }
    if (!near) return;
    if (near.npc) { talk(near.npc); return; }
    go(near.place.go);
  }

  // Lo que abre cada sitio. Los del menú clásico pulsan su botón (oculto, pero en la página): así se abren igual que
  // siempre (Jugar: tu sala si estás en una; si no, la partida). Los demás, su pantalla con su pestaña.
  const CLASSIC = ['play', 'dex', 'upgrades', 'shop', 'bag', 'gacha', 'friends', 'rank', 'compendium'];
  /** Abre el apartado de un sitio (también desde el desplegable). → true si lo ha abierto. */
  function go(what) {
    // Desde dentro de tu choza, a cualquier otro sitio: primero se sale.
    if (G.HomeIn && G.HomeIn.on && what !== 'home') exitHome();
    // Jugar (sin sala): primero la entrada por el portal; al acabar, el botón de siempre.
    // (v15, bloque Z) Antes, la dificultad (y el botón de siempre ya no la vuelve a preguntar: arm).
    if (what === 'play' && active && pl && !(G.Social && G.Social.room) && !covered()) {
      if (!intro) G.Difficulty.pick().then(d => { if (d && !intro && active && pl) { G.Difficulty.arm(); startIntro(); } });
      return true;
    }
    if (CLASSIC.includes(what)) {
      const b = document.querySelector('#scr-menu .menu-right [data-go="' + what + '"]');
      if (!b) return false;
      b.click();
      return true;
    }
    G.Audio.sfx('click');
    if (what === 'goals') G.GoalsUI.open('missions');
    else if (what === 'ach') G.GoalsUI.open('ach');
    else if (what === 'profile') G.GoalsUI.open('profile');
    else if (what === 'home') { if (!enterHome()) { if (G.HomeUI) G.HomeUI.open(); else return false; } }
    else if (what === 'settings') { const b = $('btn-settings'); if (b) b.click(); else return false; }
    else if (what === 'news') { const b = $('btn-news'); if (b) b.click(); else return false; }
    else if (what === 'partner') { const b = $('menu-stage'); if (b) b.click(); else return false; }
    else return false;
    return true;
  }

  // ---------------- tocar o hacer clic en la aldea ----------------
  function pointer(e) {
    if (intro) { skipIntro(); return; }
    if (outro) { skipOutro(); return; }
    if (G.HomeIn && G.HomeIn.on) {
      if (e.target === document.getElementById('game') && active && !quick && !covered() && (!e.button || e.button === 0)) G.HomeIn.pointer(e, !homeOpen);
      return;
    }
    if (!walking() || e.target !== document.getElementById('game')) return;
    if (e.pointerType !== 'mouse' && G.Touch && G.Touch.stick && G.Touch.stick.id === e.pointerId) return;   // ha cogido el joystick
    if (e.button && e.button !== 0) return;
    const hit = pick(e.clientX, e.clientY);
    if (hit && hit.npc) {
      const n = hit.npc;
      target = { x: n.x + (pl.x < n.x ? -34 : 34), y: n.y + 10, goal: 'n:' + npcs.indexOf(n) };
      target.then = () => { if (Math.hypot(pl.x - n.x, pl.y - n.y) < 90) talk(n); };
      target.then.goal = target.goal;
    } else if (hit && hit.place) {
      const p = hit.place;
      target = { x: tile(p.door[0]), y: tile(p.door[1]), goal: 'p:' + p.id };
      target.then = () => { if (Math.hypot(pl.x - tile(p.door[0]), pl.y - tile(p.door[1])) < V().ENTER) go(p.go); };
      target.then.goal = target.goal;
    } else {
      const w = G.Village3D.toWorld(view, e.clientX, e.clientY);
      target = { x: w.x, y: w.y };
    }
  }
  /** Lo que hay bajo el punto de la pantalla: un Pokémon o un sitio (null: el suelo). */
  function pick(sx, sy) {
    let best = null, bd = 1e9;
    for (const n of npcs) {
      if (n.hide) continue;
      const hgt = G.Sprites.bodyHeight(n.anim.dex) + 6, s0 = G.Village3D.toScreen(view, n.x, n.y, 0), s1 = G.Village3D.toScreen(view, n.x, n.y, hgt);
      const half = Math.max(14, (n.r + 6) * view.scale);
      if (sx > s0.x - half && sx < s0.x + half && sy < s0.y + 6 && sy > s1.y) { const d = Math.abs(sx - s0.x); if (d < bd) { bd = d; best = { npc: n }; } }
    }
    if (best) return best;
    for (const p of V().PLACES) {
      const a = G.Village3D.toScreen(view, tile(p.x - p.w / 2), tile(p.y + p.h / 2), 0), b = G.Village3D.toScreen(view, tile(p.x + p.w / 2), tile(p.y - p.h / 2), labelZ(p));
      if (sx > a.x && sx < b.x && sy < a.y && sy > b.y) return { place: p };
    }
    return null;
  }

  // ---------------- dibujo ----------------
  /** Alto (mundo) de lo que hay encima de un sitio: ahí va su nombre. */
  function labelZ(p) {
    return (G.Village3D.top && G.Village3D.top(p.id)) || 110;
  }

  function draw(ctx, w, h, dpr, dt) {
    const hz = G.Village3D.heightAt || (() => 0);
    // (17-11-2026, auditoría) Kecleon, detrás de su mostrador, sube a una tarima: si no, el mostrador y el toldo lo tapaban entero.
    for (const n of npcs) { n.gz = n.z = hz(n.x, n.y) + (n.place && n.place.npc.counter ? COUNTER_LIFT : 0); G.Village3D.sprite(n); }
    pl.gz = hz(pl.x, pl.y); pl.z = pl.gz + (pl.lift || 0); pl.lit = true;
    G.Village3D.sprite(pl);
    const A = G.Village3D.altar ? G.Village3D.altar() : null;
    view.onPad = !!intro || !!outro || !!(A && Math.hypot(pl.x - A.pad[0], pl.y - A.pad[1]) < A.padR + 8);
    view.boost = intro ? intro.boost : outro ? outro.boost : 0;
    if (holo) { holo.z = 16 + Math.sin(t * 1.6) * 4; holo.anim.dir = Math.floor(t * 1.3) % 8; holo.anim.loop('Idle'); holo.anim.update(dt); G.Village3D.sprite(holo); }
    view.player = pl;
    view.mail = mailUnread();
    const L = curL || light(phase());
    const r = G.Village3D.render(view, t, dt, G.VillageLife ? G.VillageLife.light(L) : L);
    if (!r) return;
    lastShot = r;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    // (Pulido) A la resolución nativa se copia tal cual; si la calidad automática ha bajado la resolución, se amplía suave
    // (ampliar sin suavizar daba los píxeles gordos de antes).
    ctx.imageSmoothingEnabled = !!r.smooth;
    if (r.smooth) ctx.imageSmoothingQuality = 'high';
    ctx.drawImage(r.cv, 0, 0, r.Wl, r.Hl, r.ox, r.oy, r.Wl * r.k, r.Hl * r.k);
    ctx.imageSmoothingEnabled = false;
    overlay(ctx, w, h);
  }
  function mailUnread() { const b = $('btn-news'); return !!(b && b.classList.contains('new')); }

  const FONT = '700 13px Nunito, "Segoe UI", system-ui, sans-serif';
  function overlay(ctx, w, h) {
    ctx.save();
    // (Bloque H) El ambiente: ondas, hojas, luciérnagas y lluvia; y el remolino del portal al entrar y al volver.
    if (G.VillageLife) {
      G.VillageLife.draw(ctx, w, h, view, curL ? curL.night : 1, frameDt);
      if (intro) G.VillageLife.portal(ctx, view, intro.A.ring, Math.min(0.999, intro.t / (intro.W + intro.E + intro.F)), 1);
      else if (outro) G.VillageLife.portal(ctx, view, outro.A.ring, Math.min(0.999, outro.t / outro.T), -1);
    }
    // Nombres de los sitios: el que tienes cerca, el de debajo del ratón y, a lo lejos, nada (sin llenar la pantalla).
    const m = G.Input.mouse(), mouseOn = !(G.Touch && G.Touch.active) && performance.now() - G.Input.mouseMovedAt < 4000;
    hover = mouseOn && walking() ? pick(m.x, m.y) : null;
    document.getElementById('game').style.cursor = hover ? 'pointer' : '';
    const named = new Set();
    if (near && near.place) named.add(near.place);
    if (hover && hover.place) named.add(hover.place);
    for (const p of V().PLACES) if (Math.hypot(pl.x - tile(p.x), pl.y - tile(p.y)) < tile(3.4)) named.add(p);
    if (intro || outro) named.clear(); else altarHint(ctx);
    for (const p of named) {
      const s = G.Village3D.toScreen(view, tile(p.x), tile(p.y), labelZ(p));
      pill(ctx, s.x, s.y, G.T(p.name), p === (near && near.place) || p === (hover && hover.place));
    }
    // Bocadillos y emoticonos de los Pokémon.
    for (const n of npcs) {
      if (n.hide) continue;
      const top = G.Sprites.bodyHeight(n.anim.dex) + 10;
      if (n.bubble) { const s = G.Village3D.toScreen(view, n.x, n.y, top); bubble(ctx, s.x, s.y, n.bubble.text, w); }
      else if (n.emote) { const s = G.Village3D.toScreen(view, n.x, n.y, top); emo(ctx, s.x, s.y, n.emote.sym, n.emote.t); }
      if (hover && hover.npc === n) { const s = G.Village3D.toScreen(view, n.x, n.y, 0); pill(ctx, s.x, s.y + 18, (G.DEX_BY[n.anim.dex] || {}).name || '', true); }
    }
    // Joystick (táctil), como en la partida.
    if (G.Touch && G.Touch.active && walking() && !intro && !outro) G.Touch.draw(ctx);
    if (intro) introFlash(ctx, w, h);
    else if (outro) outroFlash(ctx, w, h);
    ctx.restore();
  }
  /*
   * El altar dice dónde ponerse y qué pulsar (13-11-2026): cerca, una flecha que bota sobre el círculo («Ponte aquí»);
   * encima del círculo, con qué se entra (E, A del mando o el botón «Jugar» en el móvil).
   */
  function altarHint(ctx) {
    if (!walking() || !G.Village3D.altar) return;
    const A = G.Village3D.altar(), d = Math.hypot(pl.x - A.pad[0], pl.y - A.pad[1]);
    if (d > tile(7)) return;
    const on = near && near.place && near.place.go === 'play';
    if (on) {
      const pad = G.Pad && G.Pad.recent, touch = G.Touch && G.Touch.active && !pad;
      const s = G.Village3D.toScreen(view, pl.x, pl.y, G.Sprites.bodyHeight(pl.anim.dex) + 34 + (pl.z || 0));
      const txt = touch ? G.T('Toca «Jugar» para empezar') : pad ? G.I18n.f('Pulsa {x} para jugar', G.Pad.label('open') || '—') : G.T('Pulsa E para jugar');
      ctx.globalAlpha = 0.85 + 0.15 * Math.sin(t * 5);
      pill(ctx, s.x, s.y, txt, true);
      ctx.globalAlpha = 1;
      return;
    }
    const s = G.Village3D.toScreen(view, A.pad[0], A.pad[1], 40 + Math.sin(t * 4) * 5);
    ctx.globalAlpha = Math.min(1, (tile(7) - d) / tile(1.5));
    pill(ctx, s.x, s.y - 10, G.T('Ponte aquí'), false);
    ctx.beginPath(); ctx.moveTo(s.x - 9, s.y - 6); ctx.lineTo(s.x + 9, s.y - 6); ctx.lineTo(s.x, s.y + 6); ctx.closePath();
    ctx.fillStyle = '#ffcb05'; ctx.fill(); ctx.lineWidth = 1.5; ctx.strokeStyle = 'rgba(120,86,0,.8)'; ctx.stroke();
    ctx.globalAlpha = 1;
  }

  // ---------------- la entrada a la partida (13-11-2026, pedido del dueño) ----------------
  /*
   * «Haz una pequeña animación de entrada a partida»: tu Pokémon va al círculo del altar, entra en el portal (se encoge,
   * sube y brilla mientras el portal se aviva y la cámara se acerca), un destello de luz, y la partida se abre desde ese
   * destello (game.js drawIris, con el color de la luz). Dura ~1,6 s más la apertura; se salta con cualquier tecla, botón
   * o toque. Mientras, se precargan los sprites de tu Pokémon y los primeros suelos de la partida. En una sala de grupo
   * no hay animación (Jugar abre la sala; la partida la empieza el anfitrión para todos a la vez).
   */
  function startIntro() {
    const A = G.Village3D.altar && G.Village3D.altar();
    if (!A) { fire(); return; }
    target = null; setQuick(false);
    near = null; prompt();
    let d = Math.hypot(pl.x - A.pad[0], pl.y - A.pad[1]);
    // Lejos (desde el desplegable «Ir a…»): aparece junto al altar.
    if (d > tile(4)) { pl.x = A.pad[0]; pl.y = A.pad[1] + 56; d = 56; snapCam(); }
    // (Bloque H) También con «Menos sacudidas y destellos» de los ajustes, no sólo con reducir movimiento del sistema.
    const c = calm();
    intro = { t: 0, x0: pl.x, y0: pl.y, A, s0: pl.anim.scale, boost: 0, fl: 0, held: true, fired: false,
      W: c ? 0 : Math.max(0.18, Math.min(0.6, d / 230)), E: c ? 0.2 : 0.62, F: c ? 0.25 : 0.42 };
    G.Audio.sfx('rift');
    // Precarga (sin esperar): las hojas de tu Pokémon de la partida y los suelos del principio.
    try {
      const s = G.DB.save, ch = s.partner;
      G.Sprites.preload([G.Mons.formFor(ch, G.Evo.base(ch))], 8000, !!s.partnerShiny && G.DB.ownsShiny(ch));
    } catch (e) { /* nada */ }
    try { if (G.Tileset) G.Tileset.preload([0, 1]); } catch (e) { /* nada */ }
  }
  function skipIntro() {
    const I = intro;
    if (!I || I.fired || I.t < 0.12) return;
    if (I.t < I.W + I.E) I.t = I.W + I.E;
    I.F = Math.min(I.F, 0.16);
  }
  const ease = k => k * k * (3 - 2 * k);
  function introTick(dt) {
    const I = intro, A = I.A;
    I.t += dt;
    // Saltar: una tecla o un botón nuevos (no el que la ha empezado).
    const any = G.Input.tap('escape') || G.Input.tap('enter') || G.Input.tap('space') || G.Input.tap('keye'), held = !!G.Input.act('open');
    if (any || (held && !I.held)) skipIntro();
    I.held = held;
    const { W, E, F } = I;
    if (I.t < W) {
      const k = ease(I.t / W);
      pl.x = I.x0 + (A.pad[0] - I.x0) * k; pl.y = I.y0 + (A.pad[1] - I.y0) * k;
      pl.anim.dir = G.Sprites.dirFromAngle(Math.atan2(A.pad[1] - I.y0, A.pad[0] - I.x0));
      pl.anim.loop('Walk');
    } else {
      const k = Math.min(1, (I.t - W) / Math.max(0.01, E)), e = ease(k);
      pl.x = A.pad[0]; pl.y = A.pad[1] + (A.ring[1] + 8 - A.pad[1]) * e;
      pl.lift = e * (A.ring[2] - 40);
      pl.anim.scale = I.s0 * (1 - 0.5 * e);
      pl.flash = e * 1.4;
      pl.fade = 1 - ease(Math.max(0, (k - 0.6) / 0.4));
      pl.anim.dir = G.Sprites.dirFromAngle(-Math.PI / 2);
      pl.anim.loop(k < 0.5 ? 'Walk' : 'Idle');
    }
    pl.anim.update(dt);
    I.boost = Math.min(1, Math.max(0, (I.t - W * 0.5) / (W * 0.5 + E)));
    zoom = 1 + 0.2 * ease(Math.min(1, I.t / Math.max(0.01, W + E)));
    I.fl = Math.min(1, Math.max(0, (I.t - (W + E * 0.7)) / (E * 0.3 + F)));
    const [tx, ty] = camTarget();
    view.cx = G.U.damp(view.cx, tx, 10, dt); view.cy = G.U.damp(view.cy, ty, 10, dt);
    npcTick(dt);
    if (I.t >= W + E + F && !I.fired) fire();
  }
  /** El destello: luz blanca y rosa que sale del portal y llena la pantalla (la partida se abre desde ahí). */
  function introFlash(ctx, w, h) {
    const I = intro, fl = I.fl;
    if (fl <= 0) return;
    const s = G.Village3D.toScreen(view, I.A.ring[0], I.A.ring[1], I.A.ring[2]), R = Math.hypot(w, h);
    const g = ctx.createRadialGradient(s.x, s.y, 0, s.x, s.y, R * (0.25 + fl));
    g.addColorStop(0, 'rgba(255,255,255,' + Math.min(1, fl * 2) + ')');
    g.addColorStop(0.5, 'rgba(248,236,255,' + Math.min(1, fl * 1.5) + ')');
    g.addColorStop(1, 'rgba(232,190,255,' + fl * 0.6 + ')');
    ctx.fillStyle = g; ctx.fillRect(0, 0, w, h);
    ctx.globalAlpha = fl * fl; ctx.fillStyle = 'rgb(248,236,255)'; ctx.fillRect(0, 0, w, h); ctx.globalAlpha = 1;
  }
  /** Fin de la entrada: se pulsa el Jugar de siempre (la partida empieza: sleep lo suelta todo). */
  function fire() {
    const I = intro;
    if (I) I.fired = true;
    if (pl && I) { pl.anim.scale = I.s0; pl.fade = null; pl.flash = 0; pl.lift = 0; }
    flashPending = !!I;
    const b = document.querySelector('#scr-menu .menu-right [data-go="play"]');
    if (b) b.click();
    // (Si no ha empezado la partida, todo como estaba.)
    if (intro) { intro = null; zoom = 1; flashPending = false; if (pl && I) { pl.x = I.A.pad[0]; pl.y = I.A.pad[1] + 30; } snapCam(); }
  }
  /** game.js (al empezar la partida): ¿viene del destello del portal? (y se olvida) */
  function takeFlash() { const f = flashPending; flashPending = false; return f; }

  // ---------------- la vuelta de la partida (bloque H de la 1.0, 24-11-2026, pedido del dueño) ----------------
  /*
   * «Aldea: salida a la partida por el portal y vuelta». Al volver (sleep marca `back`), en cuanto la aldea se ve sin nada
   * encima: un destello en el portal, tu Pokémon sale de él pequeño y brillante, baja al círculo del altar recuperando su
   * tamaño (con un remolino de luz que sale del portal: VillageLife.portal), el guardián del altar te saluda y das un paso
   * fuera del círculo. ~1,5 s; se salta con cualquier tecla, botón o toque. Con «Menos sacudidas y destellos» (o reducir
   * movimiento del sistema), 0,5 s y sin destello fuerte.
   */
  const calm = () => !!(G.Settings && G.Settings.get && G.Settings.get('calm')) ||
    (typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches);
  function startOutro() {
    back = false;
    const A = G.Village3D.altar && G.Village3D.altar();
    if (!A || !pl) return;
    const c = calm();
    target = null; setQuick(false); near = null; prompt();
    outro = { t: 0, A, s0: pl.anim.scale, boost: 1, T: c ? 0.5 : 1.5, D: c ? 0.3 : 0.95, held: true, landed: false, c };
    pl.x = A.pad[0]; pl.y = A.ring[1] + 8; pl.anim.dir = 0;
    pl.lift = A.ring[2] - 40; pl.anim.scale = outro.s0 * 0.5; pl.fade = 0; pl.flash = 1.4;
    zoom = 1.2; snapCam();
    G.Audio.sfx('rift');
  }
  function outroTick(dt) {
    const O = outro, A = O.A;
    O.t += dt;
    const any = G.Input.tap('escape') || G.Input.tap('enter') || G.Input.tap('space') || G.Input.tap('keye'), held = !!G.Input.act('open');
    if (any || (held && !O.held)) skipOutro();
    if (!outro) return;
    O.held = held;
    const k = Math.min(1, O.t / O.D), e = ease(k);
    if (k < 1) {
      // Baja del portal al círculo: de pequeño, brillante y arriba a su tamaño.
      pl.x = A.pad[0]; pl.y = A.ring[1] + 8 + (A.pad[1] - A.ring[1] - 8) * e;
      pl.lift = (1 - e) * (A.ring[2] - 40);
      pl.anim.scale = O.s0 * (0.5 + 0.5 * e);
      pl.flash = (1 - e) * 1.4;
      pl.fade = Math.min(1, k * 3);
      pl.anim.dir = 0;
      pl.anim.loop('Idle');
    } else {
      if (!O.landed) { O.landed = true; land(); }
      // Un paso fuera del círculo, hacia ti.
      const s = Math.min(1, (O.t - O.D) / Math.max(0.01, O.T - O.D));
      pl.y = A.pad[1] + 24 * ease(s);
      pl.anim.loop('Walk');
    }
    pl.anim.update(dt);
    O.boost = 1 - ease(Math.min(1, O.t / O.T));
    zoom = 1 + 0.2 * O.boost;
    const [tx, ty] = camTarget();
    view.cx = G.U.damp(view.cx, tx, 10, dt); view.cy = G.U.damp(view.cy, ty, 10, dt);
    npcTick(dt);
    if (O.t >= O.T) endOutro();
  }
  function land() {
    pl.anim.scale = outro.s0; pl.fade = 1; pl.flash = 0; pl.lift = 0;
    pl.x = outro.A.pad[0]; pl.y = outro.A.pad[1];
    G.Audio.sfx('land');
    welcome();
  }
  function skipOutro() { if (outro && outro.t > 0.12) endOutro(); }
  function endOutro() {
    if (!outro) return;
    if (!outro.landed) { outro.landed = true; land(); }
    pl.fade = null; pl.y = outro.A.pad[1] + 24;
    outro = null; zoom = 1; walkPrev = false;
    snapCam();
  }
  /** Destello al abrirse el portal (los primeros 0,4 s). */
  function outroFlash(ctx, w, h) {
    const O = outro, fl = (1 - Math.min(1, O.t / 0.4)) * (O.c ? 0.3 : 0.85);
    if (fl <= 0) return;
    const s = G.Village3D.toScreen(view, O.A.ring[0], O.A.ring[1], O.A.ring[2]), R = Math.hypot(w, h);
    const g = ctx.createRadialGradient(s.x, s.y, 0, s.x, s.y, R * 0.7);
    g.addColorStop(0, 'rgba(255,255,255,' + fl + ')');
    g.addColorStop(0.4, 'rgba(248,236,255,' + fl * 0.7 + ')');
    g.addColorStop(1, 'rgba(232,190,255,0)');
    ctx.fillStyle = g; ctx.fillRect(0, 0, w, h);
  }
  function rr(ctx, x, y, w, h, r) {
    ctx.beginPath();
    ctx.moveTo(x + r, y); ctx.arcTo(x + w, y, x + w, y + h, r); ctx.arcTo(x + w, y + h, x, y + h, r);
    ctx.arcTo(x, y + h, x, y, r); ctx.arcTo(x, y, x + w, y, r); ctx.closePath();
  }
  function pill(ctx, x, y, text, on) {
    ctx.font = FONT;
    const tw = ctx.measureText(text).width, W = Math.round(tw + 18), Hh = 22, X = Math.round(x - W / 2), Y = Math.round(y - Hh);
    rr(ctx, X, Y, W, Hh, 11);
    ctx.fillStyle = on ? 'rgba(255,203,5,.95)' : 'rgba(11,21,48,.78)';
    ctx.fill();
    ctx.lineWidth = 1.5; ctx.strokeStyle = on ? 'rgba(120,86,0,.8)' : 'rgba(244,247,255,.35)'; ctx.stroke();
    ctx.fillStyle = on ? '#2a1d00' : '#f4f7ff';
    ctx.textAlign = 'center'; ctx.textBaseline = 'middle';
    ctx.fillText(text, X + W / 2, Y + Hh / 2 + 0.5);
  }
  function wrap(ctx, text, max) {
    const out = [];
    let line = '';
    for (const wd of text.split(/\s+/)) {
      const tst = line ? line + ' ' + wd : wd;
      if (ctx.measureText(tst).width > max && line) { out.push(line); line = wd; } else line = tst;
    }
    if (line) out.push(line);
    return out.slice(0, 4);
  }
  function bubble(ctx, x, y, text, sw) {
    ctx.font = FONT;
    const max = Math.min(230, sw * 0.42), lines = wrap(ctx, text, max), lh = 17;
    const tw = Math.max(...lines.map(l => ctx.measureText(l).width)), W = Math.round(tw + 22), Hh = lines.length * lh + 14;
    let X = Math.round(x - W / 2);
    X = Math.max(8, Math.min(sw - W - 8, X));
    const Y = Math.round(y - Hh - 10);
    rr(ctx, X, Y, W, Hh, 10);
    ctx.fillStyle = '#fbfaf4'; ctx.fill();
    ctx.lineWidth = 2; ctx.strokeStyle = '#1f2a3a'; ctx.stroke();
    // colita
    const tx = Math.max(X + 12, Math.min(X + W - 12, Math.round(x)));
    ctx.beginPath(); ctx.moveTo(tx - 7, Y + Hh - 1); ctx.lineTo(tx, Y + Hh + 9); ctx.lineTo(tx + 6, Y + Hh - 1); ctx.closePath();
    ctx.fillStyle = '#fbfaf4'; ctx.fill();
    ctx.beginPath(); ctx.moveTo(tx - 7, Y + Hh); ctx.lineTo(tx, Y + Hh + 9); ctx.lineTo(tx + 6, Y + Hh); ctx.strokeStyle = '#1f2a3a'; ctx.stroke();
    ctx.fillStyle = '#1f2a3a'; ctx.textAlign = 'left'; ctx.textBaseline = 'middle';
    lines.forEach((l, i) => ctx.fillText(l, X + 11, Y + 7 + lh / 2 + i * lh + 0.5));
  }
  function emo(ctx, x, y, sym, life) {
    const k = Math.min(1, (1.6 - life) * 6), bob = Math.sin(t * 8) * 2;
    ctx.globalAlpha = Math.min(1, life * 3);
    const R = 13 * k, X = Math.round(x), Y = Math.round(y - 14 + bob);
    ctx.beginPath(); ctx.arc(X, Y, R, 0, 6.2832);
    ctx.fillStyle = '#fbfaf4'; ctx.fill(); ctx.lineWidth = 2; ctx.strokeStyle = '#1f2a3a'; ctx.stroke();
    ctx.fillStyle = sym === '♥' ? '#e0406a' : sym === '!' ? '#e05a20' : sym === 'z' ? '#3a6ad8' : '#1f2a3a';
    ctx.font = '800 ' + Math.round(15 * k) + 'px Nunito, system-ui, sans-serif';
    ctx.textAlign = 'center'; ctx.textBaseline = 'middle';
    ctx.fillText(sym === 'z' ? 'Zz' : sym, X, Y + 1);
    ctx.globalAlpha = 1;
  }

  // ---------------- desplegable «Ir a…» ----------------
  // (21-11-2026, pedido del dueño: «hazla más fácil de leer y de localizar cada apartado») Por grupos, cada uno con su
  // color, y con el nombre corto de lo que hay (el del sitio, en la pista del ratón). Jugar va aparte, arriba.
  const GROUPS = [
    { name: 'Prepara tu run', color: '#f2c35a', items: [['upgrades', 'Mejoras'], ['gacha', 'Gacha'], ['shop', 'Tienda'], ['bag', 'Mochila']] },
    { name: 'Colección y progreso', color: '#c49bff', items: [['dex', 'Pokédex'], ['goals', 'Misiones'], ['ach', 'Logros'], ['compendium', 'Compendio']] },
    { name: 'Jugadores', color: '#6fd8f2', items: [['friends', 'Grupo'], ['rank', 'Ranking'], ['profile', 'Tu perfil']] },
    { name: 'Aldea y ajustes', color: '#9be36a', items: [['home', 'Tu choza'], ['news', 'Novedades'], ['settings', 'Ajustes']] }
  ];
  // (1.0, escritorio) En la app de Windows, que va siempre a pantalla completa, se sale del juego desde aquí (también con mando).
  const QUIT = typeof window !== 'undefined' && window.pokeEscritorio && typeof window.pokeEscritorio.salir === 'function';
  if (QUIT) GROUPS[GROUPS.length - 1].items.push(['quit', 'Salir del juego']);
  const ORDER = ['play'].concat(...GROUPS.map(g => g.items.map(i => i[0])));
  /** Lo del desplegable que no es un sitio de la aldea. */
  const EXTRA = { profile: { name: 'Tu perfil', sub: 'Tu perfil y tus partidas', icon: 'crown' },
    quit: { name: 'Salir del juego', sub: 'Cierra PokéSurvivor; tu partida se guarda', icon: 'logout' } };
  function buildQuick() {
    const box = $('vil-quick');
    if (!box || box.dataset.built) return;
    box.dataset.built = '1';
    const byGo = Object.assign(Object.fromEntries(V().PLACES.map(p => [p.go, p])), EXTRA);
    const here = '<span class="vq-here">' + G.T('Estás aquí') + '</span>';
    const item = (go, label, cls, attr = '') => {
      const p = byGo[go];
      return `<button class="vq-item${cls}" type="button" data-vgo="${go}" title="${G.T(p.name)}"${attr}><span class="vq-ico" aria-hidden="true">${G.Icons.html(p.icon, 28)}</span>` +
        `<span class="vq-t">${G.T(label)}</span><small class="vq-s" data-vsub="${go}">${G.T(p.sub)}</small>${here}</button>`;
    };
    // (1.0, bloque J) A pantalla completa y en orden fijo para el mando (ui/nav.js): Jugar; cada grupo, una fila (← →);
    // tu compañero, abajo. B (o la flecha de arriba) cierra. La barra de abajo la pone pad-ui.js.
    box.innerHTML = '<header class="vq-head"><button class="icon-btn" id="vil-quick-close" type="button" aria-label="' + G.T('Cerrar') + '" title="' + G.T('Cerrar') + '">' + G.UI.svg('back') + '</button>' +
      '<div class="vq-htxt"><h2 class="vq-title">' + G.T('Ir a') + '</h2><small class="vq-hint">' + G.T('Elige un sitio y apareces allí') + '</small></div></header>' +
      '<div class="vq-body" data-nav>' + item('play', 'Jugar', ' play', ' data-nav-row') +
      '<div class="vq-groups">' + GROUPS.map((g, i) =>
        `<section class="vq-grp" style="--g:${g.color}" aria-labelledby="vq-g${i}" data-nav-row data-nav-cols="9"><h3 class="vq-gh" id="vq-g${i}">${G.T(g.name)}</h3>` +
        `<div class="vq-glist">${g.items.map(([go, label]) => item(go, label, '')).join('')}</div></section>`).join('') + '</div>' +
      '<div class="vq-foot"><button class="vq-partner" id="vq-partner" type="button" data-nav-row></button><div class="vq-stats" id="vq-stats"></div></div></div>' +
      '<footer class="fs-bar" data-auto aria-hidden="true"></footer>';
    box.querySelectorAll('[data-vgo]').forEach(b => { b.onclick = () => { setQuick(false); if (b.dataset.vgo === 'quit') quitGame(); else go(b.dataset.vgo); }; });
    $('vil-quick-close').onclick = () => { G.Audio.sfx('click'); setQuick(false); };
    $('vq-partner').onclick = () => { setQuick(false); go('partner'); };
    $('vil-go').onclick = () => { G.Audio.sfx('click'); setQuick(!quick); };
    $('vil-act').onclick = () => { if (walking() || (G.HomeIn && G.HomeIn.on && !homeOpen)) act(); };
    // Correr (móvil): mantenido corre; un toque corto lo deja puesto hasta el siguiente toque.
    const rb = $('vil-run');
    if (rb) {
      let t0 = 0;
      const up = () => { if (!runHold) return; runHold = false; if (performance.now() - t0 < 260) runLatch = !runLatch; rb.classList.toggle('on', runLatch); rb.setAttribute('aria-pressed', runLatch ? 'true' : 'false'); };
      rb.addEventListener('pointerdown', e => { e.preventDefault(); e.stopPropagation(); runHold = true; t0 = performance.now(); rb.classList.add('on'); try { rb.setPointerCapture(e.pointerId); } catch (er) { /* nada */ } });
      rb.addEventListener('pointerup', up); rb.addEventListener('pointercancel', up); rb.addEventListener('lostpointercapture', up);
    }
    const dec = $('vil-deco'), out = $('vil-out');
    if (dec) dec.onclick = () => { if (G.HomeUI) G.HomeUI.open('in'); };
    if (out) out.onclick = () => exitHome();
  }
  /** «Salir del juego» (sólo en la app de Windows): pregunta y la app se cierra guardando, como al cerrar su ventana. */
  async function quitGame() {
    G.Audio.sfx('click');
    if (await G.UI.ask('¿Salir de PokéSurvivor? Tu partida se guarda.', { yes: 'Salir del juego', no: 'Seguir jugando' })) window.pokeEscritorio.salir();
  }
  /** ¿Se corre? (Mayús, B del mando o el botón táctil) */
  function running() {
    return runHold || runLatch || G.Input.held('shiftleft') || G.Input.held('shiftright') || G.Input.actHeld('run');
  }
  /** El botón de correr: sólo en el móvil y mientras se pasea. */
  function runBtn(v) {
    const show = !!v && !!(G.Touch && G.Touch.active);
    if (show === runShown) return;
    runShown = show;
    const b = $('vil-run');
    if (b) b.classList.toggle('hidden', !show);
  }
  /** Los textos del desplegable, con lo mismo que dice el menú clásico (Pokédex, mochila, premios, amigos, sala). */
  function refreshQuick() {
    const box = $('vil-quick');
    if (!box || !box.dataset.built) return;
    const copy = { dex: 'menu-dex-count', upgrades: 'menu-upg-sub', gacha: 'menu-gacha-sub', bag: 'menu-bag-sub', goals: 'menu-goals-sub', friends: 'menu-friends-sub' };
    for (const go in copy) {
      const src = $(copy[go]), dst = box.querySelector('[data-vsub="' + go + '"]');
      if (src && dst) { dst.textContent = src.textContent; dst.classList.toggle('gold', src.classList.contains('gold')); }
    }
    const play = document.querySelector('#scr-menu [data-go=play] small'), dp = box.querySelector('[data-vsub="play"]');
    if (play && dp) dp.textContent = play.textContent;
    const s = G.DB.save, mon = s && G.DEX_BY[s.partner];
    if (mon) {
      const shiny = !!s.partnerShiny && G.DB.ownsShiny(mon.dex);
      $('vq-partner').innerHTML = `<span class="vq-pn">${mon.name}${shiny ? ' ' + G.Icons.html('shiny', 16) : ''}</span>` +
        `<span class="vq-pi">${G.UI.typeChips(mon.types)} ${G.UI.stars(mon.rarity)}</span><small>${G.T('Ver en la Pokédex')}</small>`;
    }
    const st = $('menu-stats');
    if (st) $('vq-stats').innerHTML = st.innerHTML;
    // El sitio donde estás (dentro de tu choza, o junto a uno de la aldea: lo bastante cerca para ver su nombre), marcado.
    let at = G.HomeIn && G.HomeIn.on ? 'home' : null;
    if (!at && pl) {
      let bd = tile(3.4);
      for (const p of V().PLACES) { const d = Math.hypot(pl.x - tile(p.x), pl.y - tile(p.y)); if (d < bd) { bd = d; at = p.go; } }
    }
    box.querySelectorAll('[data-vgo]').forEach(b => b.classList.toggle('here', b.dataset.vgo === at));
  }
  /** Teclado con «Ir a…» abierto: flechas (en el mismo orden fijo que el mando, ui/nav.js), Tab y Mayús+Tab, Intro o
   *  espacio. → true si la tecla era suya. */
  function quickKey(e) {
    const box = $('vil-quick'), k = e.key;
    const dir = { ArrowLeft: 'l', ArrowRight: 'r', ArrowUp: 'u', ArrowDown: 'd' }[k];
    if (!dir && k !== 'Tab' && k !== 'Enter' && k !== ' ') return false;
    const rs = G.Nav.rows(G.Nav.zone(box)), all = rs.flat();
    const cur = all.indexOf(document.activeElement);
    if (k === 'Enter' || k === ' ') { if (cur < 0) return false; all[cur].click(); return true; }
    let to = null;
    if (cur < 0) to = box.querySelector('.vq-item.here') || box.querySelector('.vq-item.play');
    else if (k === 'Tab') to = all[(cur + (e.shiftKey ? -1 : 1) + all.length) % all.length];
    else {
      const at = G.Nav.locate(rs, all[cur]), [r, c] = G.Nav.step(rs.map(x => x.length), at[0], at[1], dir);
      to = rs[r][c];
    }
    if (to) { to.focus(); try { to.scrollIntoView({ block: 'nearest' }); } catch (er) { /* nada */ } }
    return true;
  }
  function setQuick(on) {
    quick = !!on && active;
    const box = $('vil-quick'), b = $('vil-go');
    if (!box) return;
    box.classList.toggle('hidden', !quick);
    if (b) b.setAttribute('aria-expanded', quick ? 'true' : 'false');
    if (quick) { refreshQuick(); target = null; box.scrollTop = 0; }
    else if (document.activeElement && box.contains(document.activeElement)) document.activeElement.blur();
  }

  // ---------------- arranque y fin ----------------
  function init() {
    forceClassic = /[?&]clasico\b/.test(location.search);
    addEventListener('pointerdown', pointer);
    // Fuera del desplegable, un clic lo cierra.
    addEventListener('pointerdown', e => { if (quick && !e.target.closest('#vil-quick, #vil-go')) setQuick(false); }, true);
    // Esc con el desplegable abierto lo cierra (y no llega a otra cosa).
    addEventListener('keydown', e => {
      if (!quick) return;
      if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); setQuick(false); walkPrev = false; }
      else if (quickKey(e)) { e.preventDefault(); e.stopPropagation(); }
    }, true);
    addEventListener('resize', () => { if (active) snapCam(); });
    // (mando, 21-11-2026) Al pasar del mando al teclado (o al cambiar sus botones), la pista del botón de entrar, al día.
    if (G.Pad && G.Pad.on) G.Pad.on(keyHint);
    // En reposo, three.js a la caché (si va a hacer falta): así la aldea sale antes.
    if (wanted()) setTimeout(() => { if (three === 'idle') loadThree(); }, 1500);
  }
  /*
   * Al empezar una partida. (1.5, bloque A, decisión del dueño: «vuelta a la aldea sin soltar la aldea en PC») En PC la aldea
   * se queda montada en la GPU (hay memoria de sobra): al volver no se rehace de golpe (arrancar el 3D, la escena, texturas,
   * sombreados y el dibujo de prueba, justo mientras bajas por el portal: el tirón). En iPhone y en lo táctil (pantalla
   * principal con el dedo: móviles y tabletas) se suelta todo como antes: allí soltarla evita quedarse sin memoria al jugar
   * (pantalla negra, 02-11-2026). force: soltarla también en PC (game.js purgeGfx: sin memoria de lienzos).
   */
  const keepGPU = () => !(G.U && G.U.IOS) &&
    !(typeof matchMedia === 'function' && matchMedia('(pointer: coarse)').matches);
  function sleep(force = false) {
    if (!G.Village3D) return;
    intro = null; zoom = 1; outro = null; back = true;      // (al volver, la salida por el portal: startOutro)
    if (!force && keepGPU() && G.Village3D.ready && pl) {
      followers.forEach(n => { n.mode = 'home'; }); followers = []; trail = [];
    } else {
      for (const n of npcs) G.Village3D.unsprite(n);
      if (pl) G.Village3D.unsprite(pl);
      if (holo) G.Village3D.unsprite(holo);
      npcs = []; pl = null; followers = []; lastPartner = ''; pet = null; holo = null; homeKey = '';
      if (G.VillageLife) G.VillageLife.reset();
      G.Village3D.free();
    }
    active = false; quick = false; lastShot = null;
    if (homeOpen && G.HomeUI) G.HomeUI.close(true);
    homeOpen = false; homePreview = null;
    if (G.HomeIn) G.HomeIn.leave(true);
    guestsOut = []; guestKey = ''; runHold = false; runLatch = false;
  }

  /** game.js (purgeGfx, en partida y sin memoria de lienzos): la aldea que se quedó montada, también fuera. */
  function release() { if (!active && G.Village3D && G.Village3D.started) sleep(true); }

  return { init, show, frame, sleep, release, go, walking, wanted, prepare, homePanel, previewHome, syncHome, nearest: () => near, takeFlash,
    enterHome, exitHome, running, paint: { pill, bubble, emo },
    get inside() { return !!(G.HomeIn && G.HomeIn.on); },
    get intro() { return !!intro; }, get outro() { return !!outro; },
    get homeOpen() { return homeOpen; },
    get active() { return active; }, get mode() { return active ? 'village' : failed ? 'classic' : (three === 'loading' || veilOn) ? 'loading' : 'classic'; },
    get failed() { return failed; }, get quickOpen() { return quick; },
    places: () => V().PLACES.map(p => ({ id: p.id, go: p.go, name: p.name })), ORDER,
    /** Para pruebas y capturas. */
    debug: {
      phase(p) { phaseOverride = p == null ? null : p; }, get player() { return pl; }, get npcs() { return npcs; }, get view() { return view; },
      teleport(x, y) { if (pl) { pl.x = tile(x); pl.y = tile(y); snapCam(); } }, quick: setQuick, act, blocked: (x, y, r) => blocked(tile(x), tile(y), r || 14),
      fail, stats: () => G.Village3D.stats(), quality: q => G.Village3D.quality && G.Village3D.quality(q),
      /** Choques: cuántas figuras, cuánto se alcanza y qué puertas y Pokémon quedan fuera (debería ser nada). */
      audit() {
        const m = reachMap(), VG = V(), bad = [];
        for (const p of VG.PLACES) { const dx = tile(p.door[0]), dy = tile(p.door[1]); if (!nearReach(dx, dy, 30)) bad.push('puerta ' + p.id); }
        for (const n of npcs) if (!n.water && !(n.place && n.place.npc.counter) && !nearReach(n.home[0], n.home[1], 40)) bad.push('pokémon ' + n.anim.dex);
        let free = 0, seen = 0;
        for (let i = 0; i < m.seen.length; i++) { if (m.ok[i] === 1) free++; if (m.seen[i]) seen++; }
        return { solids: solids.length, free, seen, pockets: free - seen, bad };
      },
      unstick: () => pl && unstick(pl), get solids() { return solids; }
    } };
})();
