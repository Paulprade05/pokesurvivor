/* ============ shop-ui.js — Tienda Kecleon y Mochila ============
 * (20-10-2026, del PR #236 de TheAdro7, adaptado.)
 *   Tienda   en pestañas (24-10-2026): Objetos (Menta, Cápsulas), Pulsera Z (para el
 *            Pokémon que elijas), Cristales Z (los 18) y las 8 MT del día (data/shop.js);
 *            el puesto de los dos Kecleon (Scene) arriba o, en el móvil (26-10-2026), a
 *            pantalla completa sólo al entrar y luego escondido (showStall / hideStall)
 *   Mochila  desde el menú principal (openBag)
 * Lo de la Mochila se usa desde la ficha de cada Pokémon en la colección.
 */
G.ShopUI = (() => {
  const $ = G.UI.$;
  const KECLEON = 352;

  // =====================================================================
  //   El puesto, en pixel art (como en Mundo Misterioso), en un lienzo:
  //   paisaje (cielo, nubes, colinas con árboles, camino y hojas que caen),
  //   toldo de rayas, postes, pared de tablas, estanterías con género,
  //   farolillos, mostrador con su paño y, delante, la persiana de tablas.
  //   Se dibuja a 1/P de resolución (lo/fr) y se amplía sin suavizar; los
  //   Kecleon van entre las dos capas (detrás del mostrador).
  //
  //   Entrada (se salta con un toque; sin ella con "Menos sacudidas"):
  //     la persiana tiembla dos veces y se enrolla soltando polvo, el género
  //     aparece en las estanterías, se encienden los farolillos, los Kecleon
  //     salen de su camuflaje (Cambio Color) ondulando, giran sobre sí mismos,
  //     saltan con confeti, cae el cartel balanceándose y el morado saluda.
  //   Después: pasean, se miran, saltan, giran, a veces se camuflan un
  //   momento; si pasas por algo, el más cercano lo señala; al comprar, el
  //   objeto sale de la estantería y vuela a la Mochila (y lo reponen).
  // =====================================================================
  const Scene = (() => {
    const P = 3;                                  // píxeles de pantalla por píxel del dibujo
    const PURPLE = [70, 175, 288];                // el hermano: lo verde del sprite, a morado
    const GRAV = 380, WALK = 55, KS = 168;        // gravedad y paso (píxeles del dibujo), lienzo de cada Kecleon
    let cv = null, ctx = null, back = null, bg = null, front = null, fg = null, kc = null, kcx = null;
    let raf = 0, last = 0, W = 0, H = 0, LW = 0, LH = 0, T = 0, seed = 1;
    let L = {}, ks = [], parts = [], clouds = [], trees = [], pebbles = [], slots = [], timers = [];
    let intro = false, shutter = 0, shutterV = 0, shake = 0, lit = [false, false], shown = 0;
    const calm = () => !!G.Settings.get('calm');
    const at = (ms, fn) => timers.push(setTimeout(fn, ms));
    const rnd = () => { seed = (seed * 16807) % 2147483647; return seed / 2147483647; };
    const SHELF = ['mint', 'zring', 'tm', 'capsule', 'ball', 'capsuleh', 'tm', 'mint', 'berry', 'zring', 'capsule', 'tm', 'ball', 'mint', 'capsuleh'];

    // ---------------- tamaño y escenario ----------------

    function layout() {
      const groundY = LH - 9, SW = Math.min(LW - 8, 178), x0 = Math.floor((LW - SW) / 2);
      // (Con sitio, el toldo baja y queda cielo arriba: ahí va la barra de monedas.)
      // (v15-pulir-mando) En un lienzo alto (PC: el puesto en su columna) el puesto mide lo de siempre y arriba queda cielo.
      L = { groundY, SW, x0, x1: x0 + SW, roofY: LH >= 90 ? Math.max(16, groundY - 73) : 4, roofH: 15 };
      L.openTop = L.roofY + L.roofH + 3;
      L.counterTop = groundY - 17;
      L.feet = L.counterTop + 1;
      const sx0 = x0 + Math.round(SW * 0.27), sx1 = L.x1 - Math.round(SW * 0.27);
      L.shelves = [L.openTop + 15, L.openTop + 30].filter(y => y < L.counterTop - 1);
      L.sx0 = sx0; L.sx1 = sx1;
      slots = [];
      const n = Math.max(1, Math.floor((sx1 - sx0 - 2) / 14));
      L.shelves.forEach((y, r) => {
        for (let i = 0; i < n; i++) slots.push({ x: sx0 + 2 + i * 14 + Math.floor((sx1 - sx0 - 2 - n * 14) / 2), y: y - 12, icon: SHELF[(i + r * 5) % SHELF.length], pop: -1, gone: 0 });
      });
      // Paisaje fijo (con semilla): árboles del fondo, piedrecitas del camino y nubes.
      seed = 4242; trees = []; pebbles = []; clouds = [];
      for (let x = -6; x < LW + 6; x += 7 + Math.floor(rnd() * 6)) trees.push({ x, r: 4 + Math.floor(rnd() * 3), h: Math.floor(rnd() * 4) });
      for (let i = 0; i < LW / 5; i++) pebbles.push({ x: Math.floor(rnd() * LW), y: groundY + 2 + Math.floor(rnd() * 6) });
      for (let i = 0; i < 4; i++) clouds.push({ x: rnd() * LW, y: 2 + Math.floor(rnd() * 12), w: 10 + Math.floor(rnd() * 10), v: 1.5 + rnd() * 2 });
    }

    function resize() {
      // (El tamaño de la caja, sin transformaciones: en el móvil el puesto entra y sale deslizándose.)
      const w = cv.clientWidth, h = cv.clientHeight;
      if (!w || !h) return false;
      if (w === W && h === H) return true;
      const oldLW = LW;
      W = w; H = h; cv.width = W; cv.height = H;
      LW = Math.ceil(W / P); LH = Math.ceil(H / P);
      for (const c of [back, front]) { c.width = LW; c.height = LH; }
      layout();
      if (oldLW) for (const k of ks) k.x = k.x / oldLW * LW;
      return true;
    }

    // ---------------- los Kecleon ----------------

    function mk(purple) {
      const a = new G.Sprites.Animator(KECLEON, P / G.Sprites.PX, false);
      return { a, purple, x: 0, hop: 0, vy: 0, tx: null, then: null, think: 1 + Math.random() * 2, cam: 1, camTo: 1, spin: 0 };
    }
    const zone = k => (k.purple ? [L.x1 - L.SW * 0.3, L.x1 - 10] : [L.x0 + 10, L.x0 + L.SW * 0.3]);
    const home = k => (k.purple ? L.x1 - L.SW * 0.13 : L.x0 + L.SW * 0.13);
    const other = k => ks[k.purple ? 0 : 1];
    /** Mira hacia x (2 derecha, 6 izquierda) o al frente, un poco hacia el otro. */
    function face(k, x) { k.a.dir = x == null ? (k.purple ? 7 : 1) : x > k.x ? 2 : 6; }
    function walkTo(k, x, then) {
      const [a, b] = zone(k);
      k.tx = G.U.clamp(x, a, b); k.then = then || null;
      k.a.loop('Walk', 1.3); face(k, k.tx);
    }
    function hop(k, v) { if (k.hop === 0) k.vy = -v; }
    function spin(k, s = 0.5) { k.spin = s; }

    // ---------------- partículas (en píxeles del dibujo) ----------------

    function confetti(x, y, n) {
      if (calm()) return;
      const cols = ['#ffd23f', '#ff5f6d', '#5fe08a', '#4fb4ff', '#ff8ad8', '#fff4b0'];
      for (let i = 0; i < n; i++) {
        const a = -Math.PI / 2 + (Math.random() - 0.5) * 2.2, v = 40 + Math.random() * 70;
        parts.push({ k: 'conf', x, y, vx: Math.cos(a) * v, vy: Math.sin(a) * v, t: 0, life: 1.4 + Math.random() * 0.8, c: G.U.pick(cols), w: Math.random() < 0.5 ? 2 : 1 });
      }
    }
    function dust(x0, x1, y) {
      if (calm()) return;
      for (let x = x0; x < x1; x += 7) parts.push({ k: 'dust', x: x + Math.random() * 3, y, vx: (Math.random() - 0.5) * 12, vy: -4 - Math.random() * 8, t: 0, life: 0.7 + Math.random() * 0.5, r: 1 + Math.random() * 2 });
    }
    function sparkle(x, y, n = 6) {
      if (calm()) return;
      for (let i = 0; i < n; i++) parts.push({ k: 'spark', x: x + (Math.random() - 0.5) * 22, y: y - Math.random() * 26, t: -Math.random() * 0.3, life: 0.5 + Math.random() * 0.3 });
    }
    function leaf() {
      parts.push({ k: 'leaf', x: Math.random() * LW, y: -3, vx: 4 + Math.random() * 6, vy: 6 + Math.random() * 5, t: 0, life: 12, ph: Math.random() * 6, c: G.U.pick(['#7fd06a', '#f0c64a', '#e08a3a']) });
    }

    // ---------------- arranque, salto de la entrada, parada ----------------

    /**
     * Arranca el puesto. mode:
     *   true / 'full'  la entrada entera (4,7 s; ordenador y tableta)
     *   'fast'         la misma, en algo más de la mitad (2,6 s): la del móvil la primera vez
     *   'hello'        sin persiana: salen los Kecleon, giran, saltan y saludan (1,4 s; el móvil, las demás veces)
     *   false          ya montado, sin entrada
     * done: se llama al acabar la entrada (no si se salta).
     */
    function start(mode, done) {
      cv = $('shop-scene'); ctx = cv.getContext('2d');
      if (!back) {
        back = document.createElement('canvas'); bg = back.getContext('2d');
        front = document.createElement('canvas'); fg = front.getContext('2d');
        kc = document.createElement('canvas'); kc.width = kc.height = KS; kcx = kc.getContext('2d');
      }
      W = 0;
      timers.forEach(clearTimeout); timers = [];
      parts = []; ks = [mk(false), mk(true)];
      if (!resize()) { timers.push(setTimeout(() => start(mode, done), 50)); return; }
      for (const k of ks) { k.x = home(k); k.a.loop('Idle'); face(k); }
      intro = !!mode;
      const end = () => { $('shop-sign').classList.add('lit'); intro = false; greet(); if (done) done(); };
      if (!mode) { finish(); }
      else if (mode === 'hello') {
        // Puesto ya abierto: los Kecleon salen del camuflaje, giran, saltan con confeti y saludan.
        finish(true); intro = true;
        for (const k of ks) { k.cam = 0; k.camTo = 0; }
        const sg = $('shop-sign'); sg.classList.remove('shown', 'lit', 'show');
        at(120, () => { ks[0].camTo = 1; sparkle(ks[0].x, L.feet - 6); G.Audio.sfx('shiny'); });
        at(300, () => { ks[1].camTo = 1; sparkle(ks[1].x, L.feet - 6); });
        at(560, () => { for (const k of ks) spin(k, 0.4); });
        at(900, () => {
          for (const k of ks) { hop(k, 95); k.a.play('Attack'); }
          confetti(LW / 2, L.openTop + 6, 50);
          G.Audio.sfx('levelup');
          sg.classList.add('show');
        });
        at(1400, end);
      } else {
        // Todo cerrado. (Con 'fast', todo antes: los tiempos por q y la persiana, más rápida.)
        const q = mode === 'fast' ? 0.55 : 1, tq = (ms, fn) => at(ms * q, fn);
        shutter = 1; shutterV = 0; shake = 0; lit = [false, false]; shown = 0;
        for (const k of ks) { k.cam = 0; k.camTo = 0; }
        tq(250, () => G.Audio.sfx('descend'));
        tq(850, () => { shake = 1; G.Audio.sfx('shake'); });
        tq(1200, () => { shake = 1; G.Audio.sfx('shake'); });
        tq(1550, () => { shutterV = -1.6 / q; G.Audio.sfx('chest'); });
        tq(2150, () => {
          // El género, uno a uno.
          slots.forEach((s, i) => tq(i * 55, () => { shown = i + 1; s.pop = T; if (i % 3 === 0) G.Audio.sfx('coin'); }));
        });
        tq(2450, () => { lit[0] = true; G.Audio.sfx('select'); });
        tq(2620, () => { lit[1] = true; G.Audio.sfx('select'); });
        tq(2750, () => { ks[0].camTo = 1; sparkle(ks[0].x, L.feet - 6); G.Audio.sfx('shiny'); });
        tq(3000, () => { ks[1].camTo = 1; sparkle(ks[1].x, L.feet - 6); });
        tq(3550, () => { for (const k of ks) spin(k, 0.5); G.Audio.sfx('reveal', { rarity: 4 }); });
        tq(4050, () => {
          for (const k of ks) { hop(k, 95); k.a.play('Attack'); }
          confetti(LW / 2, L.openTop + 6, 70);
          G.Audio.sfx('levelup');
          const sg = $('shop-sign'); sg.classList.remove('shown'); sg.classList.add('show');
        });
        tq(4700, end);
      }
      // El primer fotograma ya, para que no se vea la caja vacía ni un instante.
      cancelAnimationFrame(raf);
      last = performance.now();
      frame(last);
    }

    /** Todo ya montado (sin entrada, o al saltarla). quiet: sin saludar (lo hará la entrada corta). */
    function finish(quiet) {
      timers.forEach(clearTimeout); timers = [];
      intro = false; shutter = 0; shutterV = 0; shake = 0; lit = [true, true];
      shown = slots.length; slots.forEach(s => { s.pop = -1; });
      for (const k of ks) { k.cam = k.camTo = 1; k.spin = 0; k.x = home(k); k.tx = null; k.then = null; k.a.loop('Idle'); face(k); }
      const sg = $('shop-sign'); sg.classList.remove('show'); sg.classList.add('shown', 'lit');
      if (quiet !== true) greet();
    }
    function greet() { say(G.U.pick(['¡Bienvenido a la Tienda Kecleon!', '¡Hola! Echa un vistazo, ¿eh?'])); }

    function stop() { cancelAnimationFrame(raf); raf = 0; timers.forEach(clearTimeout); timers = []; }

    // ---------------- lo que hacen solos ----------------

    function think(k) {
      const r = Math.random(), [a, b] = zone(k);
      if (r < 0.34) walkTo(k, a + Math.random() * (b - a), () => face(k));
      else if (r < 0.5) hop(k, 70);
      else if (r < 0.64) face(k, other(k).x);                 // se miran
      else if (r < 0.74) { spin(k, 0.6); }                     // una vuelta
      else if (r < 0.84) { k.camTo = 0.2; at(1300, () => { k.camTo = 1; sparkle(k.x, L.feet - 6, 4); }); }   // ¡camuflaje!
      else { face(k); k.a.play('Attack'); }                    // saluda
      if (k.purple && Math.random() < 0.18) say(G.U.pick(['¡Hola! Echa un vistazo, ¿eh?', '¡Bienvenido a la Tienda Kecleon!']));
      k.think = 1.6 + Math.random() * 2.8;
    }

    /** Alguien señala lo que miras (x en px de la pantalla). */
    function point(screenX) {
      if (!cv || intro) return;
      const r = cv.getBoundingClientRect(), x = (screenX - r.left) / G.UIScale.k / P;   // (P: px de la interfaz; con zoom, la pantalla lo multiplica)
      const k = x > LW / 2 ? ks[1] : ks[0];
      k.think = 3.5; k.camTo = 1;
      walkTo(k, x, () => { face(k); k.a.play('Attack'); });
    }

    /**
     * ¡Compra! Saltan los dos y el objeto sale de la estantería (luego lo
     * reponen). → dónde está ese objeto en la pantalla (para que vuele de ahí).
     */
    function cheer(icon) {
      for (const k of ks) { hop(k, 85); spin(k, 0.45); k.a.play('Attack'); k.think = 2.2; k.camTo = 1; }
      const list = slots.filter(s => s.icon === icon && !s.gone);
      const s = list.length ? G.U.pick(list) : G.U.pick(slots);
      if (!s || !cv) return null;
      s.gone = 1;
      at(1400, () => { s.gone = 0; s.pop = T; sparkle(s.x + 6, s.y + 10, 3); });
      confetti(s.x + 6, s.y + 4, 24);
      const r = cv.getBoundingClientRect();
      return { x: r.left + (s.x + 6) * P * G.UIScale.k, y: r.top + (s.y + 6) * P * G.UIScale.k };
    }

    // ---------------- bucle ----------------

    function frame(now) {
      raf = 0;
      if (!G.UI.isOpen('scr-shop') || !cv) return;
      const dt = Math.min(0.2, (now - last) / 1000); last = now; T += dt;   // (con el aparato lento, a saltos pero a su ritmo)
      resize();
      if (shutterV) { shutter = G.U.clamp(shutter + shutterV * dt, 0, 1); if (shutter === 0 && shutterV < 0) { shutterV = 0; dust(L.x0 + 3, L.x1 - 4, L.openTop + 1); } }
      if (shutterV < 0 && !calm()) for (let i = 0; i < 2; i++) parts.push({ k: 'dust', x: L.x0 + 4 + Math.random() * (L.SW - 8), y: L.openTop + (L.counterTop - L.openTop) * shutter, vx: (Math.random() - 0.5) * 10, vy: -3 - Math.random() * 6, t: 0, life: 0.5 + Math.random() * 0.4, r: 1 });
      shake = Math.max(0, shake - dt * 3);
      for (const c of clouds) { c.x += c.v * dt; if (c.x > LW + 4) c.x = -c.w - 4; }
      if (!calm() && Math.random() < dt * 0.6) leaf();
      for (const k of ks) {
        k.a.update(dt);
        k.cam += (k.camTo - k.cam) * Math.min(1, dt * 4);
        if (k.spin > 0) {
          k.spin -= dt;
          k.a.dir = Math.floor(T * 18) % 8;
          if (k.spin <= 0) { k.spin = 0; face(k); }
        }
        if (k.tx != null) {
          const d = k.tx - k.x, step = WALK * dt;
          if (Math.abs(d) <= step) { k.x = k.tx; k.tx = null; k.a.loop('Idle'); const t = k.then; k.then = null; if (t) t(); }
          else k.x += Math.sign(d) * step;
        } else if (!intro && k.spin === 0 && (k.think -= dt) <= 0) think(k);
        if (k.vy || k.hop) {
          k.vy += GRAV * dt; k.hop -= k.vy * dt;
          if (k.hop <= 0) { k.hop = 0; k.vy = 0; }
        }
      }
      for (let i = parts.length - 1; i >= 0; i--) {
        const p = parts[i];
        p.t += dt; if (p.t >= p.life) { parts.splice(i, 1); continue; }
        if (p.t < 0) continue;
        if (p.k === 'conf') { p.vy += 90 * dt; p.vx *= 0.99; p.x += p.vx * dt; p.y += p.vy * dt; }
        else if (p.k === 'dust') { p.x += p.vx * dt; p.y += p.vy * dt; p.r += dt * 3; }
        else if (p.k === 'leaf') { p.x += (p.vx + Math.sin(T * 2 + p.ph) * 8) * dt; p.y += p.vy * dt; if (p.y > L.groundY + 3) p.life = 0; }
      }
      drawBack(); drawFront();
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.imageSmoothingEnabled = false;
      ctx.clearRect(0, 0, W, H);
      ctx.drawImage(back, 0, 0, LW * P, LH * P);
      for (const k of ks) drawKecleon(k);
      ctx.drawImage(front, 0, 0, LW * P, LH * P);
      drawGlow();
      drawParts();
      placeBubble();
      raf = requestAnimationFrame(frame);
    }

    // ---------------- dibujo: fondo ----------------

    const R = (g, x, y, w, h, c) => { g.fillStyle = c; g.fillRect(Math.round(x), Math.round(y), w, h); };
    function disc(g, cx, cy, r, c) {
      g.fillStyle = c;
      for (let y = -r; y <= r; y++) { const w = Math.round(Math.sqrt(r * r - y * y)); g.fillRect(cx - w, cy + y, w * 2 + 1, 1); }
    }

    function drawBack() {
      const g = bg, { groundY } = L;
      g.clearRect(0, 0, LW, LH);
      // Cielo (degradado en franjas) y sol.
      const top = [111, 184, 240], bot = [191, 230, 255];
      for (let y = 0; y < groundY - 8; y++) {
        const t = y / (groundY - 8);
        R(g, 0, y, LW, 1, `rgb(${top.map((v, i) => Math.round(v + (bot[i] - v) * t)).join(',')})`);
      }
      disc(g, Math.round(LW * 0.86), 10, 5, '#fff4b0'); disc(g, Math.round(LW * 0.86), 10, 4, '#ffe066');
      // Nubes.
      for (const c of clouds) {
        const x = Math.round(c.x), y = c.y;
        R(g, x + 2, y, c.w - 4, 1, '#ffffff'); R(g, x, y + 1, c.w, 3, '#ffffff'); R(g, x + 1, y + 4, c.w - 2, 1, '#dcefff');
        R(g, x + Math.round(c.w * 0.3), y - 1, Math.round(c.w * 0.35), 1, '#ffffff');
      }
      // Colinas lejanas y árboles.
      const hillY = groundY - 14;
      for (let x = 0; x < LW; x++) { const h = Math.round(4 + Math.sin(x * 0.07) * 3 + Math.sin(x * 0.19 + 1) * 1.5); R(g, x, hillY - h, 1, groundY - hillY + h, '#6fae76'); }
      for (const t of trees) {
        const cy = hillY + 3 - t.h;
        R(g, t.x - 1, cy, 2, 8, '#5a3a24');
        disc(g, t.x, cy - 2, t.r, '#2f7a45'); disc(g, t.x - 1, cy - 3, t.r - 2, '#3f9a55'); R(g, t.x - 2, cy - t.r - 1, 2, 1, '#6fc47a');
      }
      // Hierba y camino.
      R(g, 0, groundY - 2, LW, 2, '#4f9a4a');
      R(g, 0, groundY, LW, LH - groundY, '#c9a46a');
      R(g, 0, groundY, LW, 1, '#8f6a3a');
      for (const p of pebbles) R(g, p.x, p.y, 1, 1, '#9e7a48');
      for (let x = 3; x < LW; x += 9) R(g, x, groundY - 3, 1, 1, '#7fd06a');
      // Sombra del puesto en el suelo.
      g.globalAlpha = 0.25; R(g, L.x0 - 2, groundY, L.SW + 4, 3, '#000'); g.globalAlpha = 1;
      // Pared de tablas del puesto.
      const wx0 = L.x0 + 3, wx1 = L.x1 - 3, wy0 = L.openTop - 1;
      R(g, wx0, wy0, wx1 - wx0, L.counterTop - wy0 + 2, '#4a2e1c');
      for (let y = wy0 + 3; y < L.counterTop; y += 4) {
        R(g, wx0, y, wx1 - wx0, 1, '#3a2214');
        for (let x = wx0 + ((y / 4) % 2 ? 6 : 12); x < wx1; x += 17) R(g, x, y - 3, 1, 3, '#3a2214');
      }
      // Cortinilla roja arriba.
      R(g, wx0, wy0, wx1 - wx0, 2, '#b8283a');
      for (let x = wx0; x < wx1; x += 4) R(g, x + 1, wy0 + 2, 2, 1, '#b8283a');
      // Estanterías y género.
      for (const y of L.shelves) {
        R(g, L.sx0, y, L.sx1 - L.sx0, 2, '#9a6538'); R(g, L.sx0, y, L.sx1 - L.sx0, 1, '#c88a52'); R(g, L.sx0, y + 2, L.sx1 - L.sx0, 1, '#2a1a10');
        R(g, L.sx0 + 2, y + 2, 1, 3, '#7a4c22'); R(g, L.sx1 - 3, y + 2, 1, 3, '#7a4c22');
      }
      slots.forEach((s, i) => {
        if (i >= shown || s.gone) return;
        // Al aparecer: cae y bota un poco.
        let dy = 0;
        if (s.pop >= 0) { const t = T - s.pop; dy = t < 0.35 ? -Math.round((1 - t / 0.35) * 8 * Math.abs(Math.cos(t * 9))) : 0; if (t > 0.6) s.pop = -1; }
        G.Icons.draw(g, s.icon, s.x, s.y + dy, 12);
      });
    }

    // ---------------- dibujo: delante de los Kecleon ----------------

    function drawFront() {
      const g = fg, { x0, x1, roofY, roofH, groundY, counterTop } = L;
      g.clearRect(0, 0, LW, LH);
      // Postes.
      for (const px of [x0, x1 - 3]) { R(g, px, roofY + roofH, 3, groundY - roofY - roofH, '#7a4c22'); R(g, px, roofY + roofH, 1, groundY - roofY - roofH, '#a8733f'); }
      // Persiana de tablas (cerrada al empezar; tiembla y se enrolla).
      if (shutter > 0) {
        const sx0 = x0 + 3, sx1 = x1 - 3, top = L.openTop - 1, hgt = Math.round((counterTop - top + 1) * shutter);
        const jx = shake ? Math.round(Math.sin(T * 60) * shake * 1.5) : 0;
        for (let y = 0; y < hgt; y += 3) {
          R(g, sx0 + jx, top + y, sx1 - sx0, 3, (y / 3) % 2 ? '#b07a4a' : '#9a6538');
          R(g, sx0 + jx, top + y + 2, sx1 - sx0, 1, '#5a3412');
        }
        R(g, sx0 + jx, top + hgt - 1, sx1 - sx0, 1, '#3a1f08');
        if (shutter < 1) { R(g, sx0, top - 1, sx1 - sx0, 3, '#7a4c22'); R(g, sx0, top - 1, sx1 - sx0, 1, '#c88a52'); }
      }
      // Mostrador.
      R(g, x0 - 2, counterTop, L.SW + 4, groundY - counterTop, '#b07a4a');
      for (let x = x0 + 4; x < x1; x += 8) R(g, x, counterTop + 3, 1, groundY - counterTop - 3, '#8a5528');
      R(g, x0 - 2, counterTop, L.SW + 4, 2, '#e0a868'); R(g, x0 - 2, counterTop + 2, L.SW + 4, 1, '#5a3412');
      R(g, x0 - 2, groundY - 1, L.SW + 4, 1, '#5a3412');
      // (Delante, en el centro, cuelga el cartel: .shop-sign, lo coloca placeBubble.)
      for (const cx of [x0 + 6, x1 - 18]) G.Icons.draw(g, 'coin', cx, counterTop + 4, 12);
      // Toldo de rayas con el borde ondulado.
      const rx0 = x0 - 4, rx1 = x1 + 4;
      for (let x = rx0; x < rx1; x++) {
        const green = Math.floor((x - rx0) / 8) % 2 === 0;
        R(g, x, roofY, 1, roofH, green ? '#3fae5c' : '#f0f6e8');
        R(g, x, roofY + roofH - 3, 1, 3, green ? '#2d8f4a' : '#cfdcc4');
      }
      R(g, rx0, roofY, rx1 - rx0, 2, '#2d7f43'); R(g, rx0, roofY + 2, rx1 - rx0, 1, '#5fd07a');
      for (let x = rx0; x < rx1; x += 8) {
        const green = Math.floor((x - rx0) / 8) % 2 === 0;
        disc(g, x + 4, roofY + roofH, 3, green ? '#2d8f4a' : '#cfdcc4');
        R(g, x + 1, roofY + roofH, 7, 1, green ? '#2d8f4a' : '#cfdcc4');
      }
      // Farolillos (se mecen; encendidos, brillan: drawGlow).
      lanterns().forEach(({ x, y }, i) => {
        R(g, Math.round(x), y - 4, 1, 4, '#3a1f08');
        const c = lit[i] ? '#ff7a3d' : '#8a4a32', b = lit[i] ? '#ffd23f' : '#5a2a1a';
        R(g, Math.round(x) - 2, y, 5, 7, c); R(g, Math.round(x) - 2, y + 2, 5, 1, b); R(g, Math.round(x) - 2, y + 4, 5, 1, b);
        R(g, Math.round(x) - 1, y - 1, 3, 1, '#3a1f08'); R(g, Math.round(x) - 1, y + 7, 3, 1, '#3a1f08');
      });
    }

    function lanterns() {
      const y = L.roofY + L.roofH + 5;
      return [L.x0 + 8, L.x1 - 9].map((x, i) => ({ x: x + Math.sin(T * 1.7 + i * 2) * 1.2, y }));
    }

    function drawGlow() {
      lanterns().forEach(({ x, y }, i) => {
        if (!lit[i]) return;
        const cx = x * P, cy = (y + 3) * P, r = 34 + Math.sin(T * 6 + i) * 3;
        const gr = ctx.createRadialGradient(cx, cy, 2, cx, cy, r);
        gr.addColorStop(0, 'rgba(255,200,90,.45)'); gr.addColorStop(1, 'rgba(255,200,90,0)');
        ctx.fillStyle = gr; ctx.fillRect(cx - r, cy - r, r * 2, r * 2);
      });
    }

    // ---------------- dibujo: Kecleon (con camuflaje y el morado) ----------------

    function drawKecleon(k) {
      const x = Math.round(k.x * P), y = Math.round((L.feet - k.hop) * P);
      // Sombra en el suelo del puesto (se encoge al saltar).
      const sk = Math.max(0.4, 1 - k.hop / 30);
      ctx.fillStyle = 'rgba(0,0,0,.3)';
      ctx.beginPath(); ctx.ellipse(x, L.feet * P, 30 * sk, 8 * sk, 0, 0, 6.2832); ctx.fill();
      if (k.cam < 0.02) return;
      kcx.setTransform(1, 0, 0, 1, 0, 0);
      kcx.clearRect(0, 0, KS, KS);
      kcx.imageSmoothingEnabled = false;
      k.a.draw(kcx, KS / 2, KS - 12);
      if (k.purple) G.UI.hueSwap(kcx, kc, PURPLE);
      const ox = x - KS / 2, oy = y - KS + 12;
      if (k.cam > 0.98) { ctx.drawImage(kc, ox, oy); return; }
      // Camuflado: casi transparente y ondulando, en franjas.
      const amp = (1 - k.cam) * 7;
      ctx.globalAlpha = 0.12 + k.cam * 0.88;
      for (let r = 0; r < KS; r += 3) ctx.drawImage(kc, 0, r, KS, 3, ox + Math.round(Math.sin(r * 0.22 + T * 14) * amp), oy + r, KS, 3);
      ctx.globalAlpha = 1;
    }

    // ---------------- dibujo: partículas y bocadillo ----------------

    function drawParts() {
      for (const p of parts) {
        if (p.t < 0) continue;
        const a = 1 - p.t / p.life, x = Math.round(p.x) * P, y = Math.round(p.y) * P;
        if (p.k === 'conf') { ctx.globalAlpha = Math.min(1, a * 2); ctx.fillStyle = p.c; ctx.fillRect(x, y, p.w * P, (Math.sin(p.t * 12) > 0 ? 1 : 2) * P); }
        else if (p.k === 'dust') { ctx.globalAlpha = a * 0.6; ctx.fillStyle = '#d8c4a8'; const s = Math.round(p.r) * P; ctx.fillRect(x - s / 2, y - s / 2, s, s); }
        else if (p.k === 'leaf') { ctx.globalAlpha = 1; ctx.fillStyle = p.c; ctx.fillRect(x, y, 2 * P, P); }
        else if (p.k === 'spark') { ctx.globalAlpha = 1; G.Icons.twinkle(ctx, x, y, p.t / p.life, P); }
      }
      ctx.globalAlpha = 1;
    }

    function placeBubble() {
      $('shop-sign').style.top = (L.counterTop + 4) * P + 'px';
      const b = $('shop-bubble'), pk = ks[1];
      if (!b || !pk) return;
      const bw = b.offsetWidth, left = Math.max(6, Math.min(W - bw - 6, pk.x * P - bw - 30));
      b.style.left = left + 'px';
      b.style.top = Math.max(4, (L.feet - 32 - pk.hop) * P) + 'px';
    }

    return { start, stop, skip: finish, point, cheer, get intro() { return intro; } };
  })();

  // ---------------- abrir ----------------

  /**
   * Abre la tienda. go: la pestaña ('items', 'ring', 'z' o 'tm'; si no, la última que
   * miraste) y, para la Pulsera Z, el Pokémon (dex; si no, tu compañero o el último elegido).
   */
  function open(go, dex) {
    G.UI.show('scr-shop', true);
    const s = G.DB.save;
    if (go && TABS.some(t => t[0] === go)) tab = go;
    if (dex != null && s.owned[dex]) ringDex = +dex;
    else if (ringDex == null || !s.owned[ringDex] || s.partner !== ringPartner) ringDex = s.partner;
    ringPartner = s.partner;
    $('shop-stall').parentElement.scrollTop = 0;          // siempre se entra viendo el puesto
    $('shop-stall').nextElementSibling.scrollTop = 0;
    const sg = $('shop-sign');
    sg.classList.remove('lit', 'show', 'shown');
    $('shop-bubble').classList.add('hide');
    render();
    const st = $('shop-stall'), withIntro = !G.Settings.get('calm');
    const btn = $('shop-stall-btn');
    if (!btn.firstChild) btn.innerHTML = G.Icons.html('shop', 30);
    btn.onclick = () => { if (stallUp()) hideStall(); else showStall('hello'); };
    $('shop-go').onclick = e => { e.stopPropagation(); hideStall(); };
    clearTimeout(stallT);
    st.classList.remove('opening');
    if (small()) {
      // Móvil: el puesto, a pantalla completa, sólo para la entrada; luego se esconde y queda la tienda.
      if (!withIntro) { hideStall(true); return; }
      showStall(seenIntro ? 'hello' : 'fast', true);
      seenIntro = true;
      return;
    }
    $('scr-shop').classList.remove('stall-off');
    if (withIntro) { void st.offsetWidth; st.classList.add('opening'); setTimeout(() => st.classList.remove('opening'), 4800); }
    // (Si el lienzo aún no tiene tamaño, start lo vuelve a intentar enseguida.)
    Scene.start(withIntro);
    st.onclick = () => {
      if (!Scene.intro) return;
      st.classList.remove('opening');
      Scene.skip();
    };
  }

  // ---------------- el puesto en el móvil (26-10-2026) ----------------
  // Tumbado (también con el móvil de pie: el juego va girado) el puesto ya no se queda a
  // un lado ocupando media pantalla: sale a pantalla completa con la entrada (la persiana,
  // los Kecleon saludando, el género...), corta, y se esconde deslizándose hacia arriba;
  // la tienda queda entera. Con el botón del puesto de la cabecera se vuelve a ver (y un
  // toque, o «Ir a la tienda», lo esconde). Escondido no se dibuja.
  const MOB = matchMedia('(max-height: 520px)');
  const small = () => MOB.matches;
  let stallT = 0, seenIntro = false;
  const stallUp = () => !$('scr-shop').classList.contains('stall-off');
  /** Saca el puesto. auto: al entrar (al acabar la entrada, un momento para el saludo y fuera); con el botón, hasta que lo toques. */
  function showStall(mode, auto) {
    const scr = $('scr-shop'), st = $('shop-stall');
    clearTimeout(stallT);
    scr.classList.remove('stall-off');
    st.setAttribute('aria-hidden', 'false');
    $('shop-stall-btn').setAttribute('aria-pressed', 'true');
    Scene.start(mode, auto ? () => { stallT = setTimeout(hideStall, 1000); } : null);
    st.onclick = () => hideStall();
  }
  function hideStall(now) {
    const scr = $('scr-shop'), st = $('shop-stall');
    clearTimeout(stallT);
    if (Scene.intro) Scene.skip();
    scr.classList.add('stall-off');
    st.classList.remove('opening');
    st.setAttribute('aria-hidden', 'true');
    $('shop-stall-btn').setAttribute('aria-pressed', 'false');
    $('shop-bubble').classList.add('hide');
    // Cuando acaba de irse, se para (no se dibuja escondido).
    stallT = setTimeout(() => { if (scr.classList.contains('stall-off')) Scene.stop(); }, now === true ? 0 : 500);
  }
  // Si la ventana pasa de móvil a tableta u ordenador con la tienda abierta (o al revés).
  const onMob = () => {
    if (!G.UI.isOpen('scr-shop')) return;
    if (small()) { hideStall(true); return; }
    clearTimeout(stallT);
    $('scr-shop').classList.remove('stall-off');
    $('shop-stall').onclick = null;
    Scene.start(false);
  };
  if (MOB.addEventListener) MOB.addEventListener('change', onMob); else if (MOB.addListener) MOB.addListener(onMob);

  /**
   * Mochila desde el menú principal. Arriba a la derecha, la tienda; abajo,
   * «Ir a la colección» (donde se usa). Vacía: sólo el botón de ir a comprar.
   */
  function openBag() {
    G.UI.show('scr-bag', true);
    const r = bagHtml(), body = $('bag-body');
    body.innerHTML = r.html;
    body.scrollTop = 0;
    $('bag-foot').classList.toggle('hidden', r.empty);
    const dex = $('bag-foot').querySelector('[data-go-dex]');
    dex.innerHTML = `${G.Icons.html('book', 30)}<span>${G.T('Ir a la Pokédex')}</span>`;
    dex.onclick = () => G.MenuUI.openDex();
    const top = $('scr-bag').querySelector('.sheet-acts [data-go-shop]');
    if (!top.firstChild) top.innerHTML = G.Icons.html('shop', 30);
    $('scr-bag').querySelectorAll('[data-go-shop]').forEach(b => { b.onclick = () => open(); });
  }

  /** Lo que dice el Kecleon morado en el bocadillo (se va solo a los 6 s). */
  let sayT = 0;
  function say(text) {
    const b = $('shop-bubble');
    b.textContent = G.T(text);
    b.classList.remove('hide', 'pop');
    void b.offsetWidth;
    b.classList.add('pop');
    clearTimeout(sayT);
    sayT = setTimeout(() => b.classList.add('hide'), 6000);
  }

  /** El objeto comprado sale de la estantería (from) y vuela hasta su fila de la lista
   *  (key, donde pone cuántos tienes), que bota al recibirlo. */
  function flyToBag(iconHtml, from, key) {
    // (La baldosa de cada cosa lleva data-fly: también la de un Cristal Z o una Pulsera Z ya comprados.)
    const target = $('shop-body').querySelector(`[data-fly="${key}"]`);
    if (!target) return;
    const to = target.getBoundingClientRect();
    if (!from) { const r = $('shop-stall').getBoundingClientRect(); from = { x: r.left + r.width / 2, y: r.bottom - 50 }; }
    const el = document.createElement('div');
    el.className = 'shop-fly';
    el.innerHTML = iconHtml;
    document.body.appendChild(el);
    // (1.5, bloque H) Medidas de la pantalla; el que vuela cuelga de <body> con el zoom de la interfaz: en sus píxeles.
    const z = G.UIScale.k, x0 = from.x / z - 15, y0 = from.y / z - 15, x1 = (to.left + to.width / 2) / z - 15, y1 = (to.top + to.height / 2) / z - 15;
    const mid = { x: (x0 + x1) / 2, y: Math.min(y0, y1) - 70 };
    const anim = el.animate([
      { transform: `translate(${x0}px, ${y0}px) scale(.5)`, opacity: 0 },
      { transform: `translate(${x0}px, ${y0 - 30}px) scale(1.3) rotate(-10deg)`, opacity: 1, offset: 0.25 },
      { transform: `translate(${mid.x}px, ${mid.y}px) scale(1.2) rotate(8deg)`, opacity: 1, offset: 0.6 },
      { transform: `translate(${x1}px, ${y1}px) scale(.7) rotate(0)`, opacity: 1 }
    ], { duration: 950, easing: 'cubic-bezier(.3,.6,.4,1)' });
    anim.onfinish = () => {
      el.remove();
      target.classList.remove('bump'); void target.offsetWidth; target.classList.add('bump');
    };
  }

  const moveName = id => G.T(G.Moves.BY_ID[id].name);
  // Baldosa de cada objeto teñida con su color (las MT, con el de su tipo: ver tmTile).
  const TINT = { mint: 't-green', cap: 't-red', caph: 't-purple' };
  const tmTile = (id, size, cls = '') => {
    const m = G.Moves.BY_ID[id];
    return `<span class="ico-tile tint${cls}" style="--tile-c:${G.U.TYPE_COLOR[m.type]}">${G.Icons.html('move:' + id, size)}</span>`;
  };
  /** Tipo y físico / especial de una MT, en etiquetas. */
  function tmTags(id) {
    const m = G.Moves.BY_ID[id];
    const cat = G.Stats.NAME[m.cat || (m.stat === 'patk' ? 'physical' : m.stat === 'satk' ? 'special' : '')];
    return `<span class="tag-chip" style="background:${G.U.TYPE_COLOR[m.type]}">${G.U.TYPE_NAME[m.type]}</span>${cat ? `<span class="tag-chip cat">${cat}</span>` : ''}`;
  }

  /**
   * Fila de la tienda: baldosa con el objeto, nombre (y etiquetas, y cuántos
   * tienes), descripción y, a la derecha, el precio, que es el botón de comprar.
   */
  /** El botón de comprar: el precio (dorado), desactivado si no te llega. */
  const buyBtn = (key, price, cls = '') => `<button class="btn small gold ic shop-buy${cls}" type="button" data-buy="${key}" data-sfx="none" ${G.DB.save.coins < price ? 'disabled' : ''}>`
    + `${G.Icons.html('coin', 30)}<span>${price.toLocaleString(G.I18n.locale)}</span></button>`;
  /** «Comprado» / «Ya la lleva»: lo que es para siempre no se vuelve a vender. */
  const gotBadge = txt => `<span class="badge shop-got">${G.UI.svg('check', 14)}<span>${G.T(txt)}</span></span>`;

  function row(key, tile, title, tags, desc, price) {
    return `<div class="list-row shop-row">${tile.replace('class="ico-tile', `data-fly="${key}" class="ico-tile`)}
      <div class="grow shop-txt"><b>${title}</b>${tags ? `<span class="shop-tags">${tags}</span>` : ''}<small>${desc}</small></div>
      ${buyBtn(key, price)}</div>`;
  }

  // Qué hay en la estantería de cada cosa que se compra (para que salga de ahí).
  const SHELF_ICON = { mint: 'mint', cap: 'capsule', caph: 'capsuleh' };

  /*
   * Lo que se vende, en pestañas (24-10-2026), como la tienda de un juego de móvil:
   *   Objetos      Menta y Cápsulas (van a la Mochila)
   *   Pulsera Z    para el Pokémon que elijas (selector; de serie, tu compañero)
   *   Cristales Z  los 18 en una rejilla; el elegido, abajo con su movimiento y el botón
   *   MT de hoy    las 8 del día
   * En el móvil tumbado, a pantalla completa (el puesto sale sólo al entrar: showStall),
   * con las pestañas siempre arriba (CSS, «Tienda Kecleon» en la sección de la colección).
   */
  const TABS = [['items', 'mint', 'Objetos'], ['ring', 'zring', 'Pulsera Z'], ['z', '', 'Cristales Z'], ['tm', 'tm', 'MT de hoy']];
  // Lo que dice el Kecleon al cambiar de pestaña.
  const TAB_SAY = { items: '¡Mentas y Cápsulas para tus Pokémon!', ring: '¡Una Pulsera Z para tu Pokémon!', z: '¡Cristales Z de todos los tipos!', tm: '¡MT nuevas cada día!' };
  let tab = 'items', ringDex = null, ringPartner = null, zSel = null;

  /** (v15-pulir-mando) PC: lo que llevas en la Mochila, en corto, debajo del puesto (así ves lo que tienes mientras compras). */
  function sideHtml() {
    const s = G.DB.save, chip = (icon, name, n, cls = '') => `<li class="ss-it${cls}"><span class="ico-tile s">${G.Icons.html(icon, 30)}</span><span class="grow">${name}</span><b>${n}</b></li>`;
    let li = '';
    for (const id of G.Shop.ORDER) { const n = G.Shop.count(id); if (n) li += chip(G.Shop.ITEMS[id].icon, G.T(G.Shop.ITEMS[id].name), '×' + n); }
    const tms = Object.values(s.tms || {}).reduce((a, n) => a + (n > 0 ? n : 0), 0);
    if (tms) li += chip('tm', G.T('MT'), '×' + tms);
    const rings = Object.keys(s.pz || {}).filter(d => G.DEX_BY[d] && s.owned[d]).length;
    if (rings) li += chip('zring', G.T('Pulsera Z'), '×' + rings);
    const zs = G.Shop.zOwned().length;
    if (zs) li += chip('z:' + G.Shop.zOwned()[0], G.T('Cristales Z'), zs + '/' + G.Shop.Z_TYPES.length);
    return `<h3 class="shop-h">${G.Icons.html('bag', 30)}<span>${G.T('Tu Mochila')}</span></h3>`
      + (li ? `<ul class="ss-list">${li}</ul><p class="sub">${G.T('Úsalo desde la ficha de cada Pokémon en la Pokédex.')}</p>`
            : `<p class="sub">${G.T('Tu Mochila está vacía.')}</p>`);
  }

  function render() {
    const box = $('shop-body'), s = G.DB.save;
    if ($('shop-side')) $('shop-side').innerHTML = sideHtml();
    const zIco = 'z:' + ((G.DEX_BY[s.partner] && G.DEX_BY[s.partner].types[0]) || 'normal');
    const nz = G.Shop.zOwned().length;
    box.innerHTML = `<div class="tab-row shop-tab-row">${G.Pad.hintHtml('tabPrev')}<nav class="tabs shop-tabs" role="tablist">${TABS.map(([k, ico, label]) =>
      `<button class="tab shop-tab${k === tab ? ' on' : ''}" type="button" role="tab" data-tab="${k}" aria-selected="${k === tab}">`
        + `${G.Icons.html(ico || zIco, 30)}<span>${G.T(label)}</span>${k === 'z' && nz ? `<i class="shop-tab-n">${nz}/${G.Shop.Z_TYPES.length}</i>` : ''}</button>`).join('')}</nav>${G.Pad.hintHtml('tabNext')}</div>`
      + `<div class="shop-pane pane-${tab}" role="tabpanel" data-nav>${tab === 'ring' ? ringHtml() : tab === 'z' ? zHtml() : tab === 'tm' ? tmHtml() : itemsHtml()}</div>`;
    // (1.0, bloque J) Orden del mando (ui/nav.js): cada rejilla y cada bloque con botones, una fila; las pestañas, con LB / RB.
    box.querySelectorAll(['.shop-grid', '.z-grid', '.z-detail', '.ring-card', '.ring-worn'].map(c => '.shop-pane ' + c).join()).forEach(r => r.setAttribute('data-nav-row', ''));
    box.querySelectorAll('.shop-pane .shop-buy').forEach(b => { b.dataset.padOk = 'Comprar'; });
    box.querySelectorAll('[data-tab]').forEach(b => {
      b.onclick = () => {
        if (b.dataset.tab === tab) return;
        tab = b.dataset.tab;
        G.Audio.sfx('select');
        render();
        if (!Scene.intro && stallUp()) say(TAB_SAY[tab]);
      };
    });
    box.querySelectorAll('[data-zt]').forEach(b => {
      b.onclick = () => { zSel = b.dataset.zt; G.Audio.sfx('click'); render(); };
    });
    const sel = box.querySelector('#shop-ring-mon');
    if (sel) {
      sel.value = ringDex;
      sel.onchange = () => { ringDex = +sel.value; G.Audio.sfx('select'); render(); };
      // (El lienzo, del tamaño de su recuadro: los píxeles del sprite, enteros.)
      const cv = box.querySelector('#shop-ring-cv');
      if (cv && G.DEX_BY[ringDex]) {
        if (cv.clientWidth) { cv.width = cv.clientWidth; cv.height = cv.clientHeight; }
        G.UI.sprite(cv, ringDex, { hero: true, scale: 2, lively: true });
      }
    }
    box.querySelectorAll('[data-ring]').forEach(b => {
      b.onclick = () => { ringDex = +b.dataset.ring; G.Audio.sfx('select'); render(); };
    });
    box.querySelectorAll('[data-buy]').forEach(b => {
      b.onclick = () => {
        const key = b.dataset.buy, r = G.Shop.buy(key);
        if (!r.ok) { if (r.error) G.UI.toast(r.error); G.Audio.sfx('error'); return; }
        G.Audio.sfx('buy');
        G.UI.refreshCoins();
        const t = box.querySelector(`[data-fly="${key}"]`), icon = t ? t.innerHTML : '';
        let from;
        if (!stallUp()) {
          // Móvil con el puesto escondido: el objeto sale del botón y el puesto de la cabecera bota.
          const r = b.getBoundingClientRect();
          from = { x: r.left + r.width / 2, y: r.top + r.height / 2 };
          const sb = $('shop-stall-btn');
          sb.classList.remove('bump'); void sb.offsetWidth; sb.classList.add('bump');
        } else {
          from = Scene.cheer(key.startsWith('tm:') ? 'tm' : key.startsWith('z') ? 'zring' : SHELF_ICON[key] || 'ball');
          say(key.startsWith('zr:') ? '¡Ya puede usar movimientos Z!' : G.U.pick(['¡Muchas gracias!', '¡Gracias, vuelve pronto!']));
        }
        render();
        if (icon) flyToBag(icon, from, key);
      };
    });
    // Pasar por algo de la tienda: el Kecleon más cercano va a señalarlo.
    box.querySelectorAll('.shop-row, .z-cell').forEach(it => {
      it.addEventListener('pointerenter', () => { if (!stallUp()) return; const r = it.getBoundingClientRect(); Scene.point(r.left + r.width / 2); });
    });
  }

  /** Nota corta de cada pestaña (arriba). */
  const note = txt => `<p class="sub shop-note">${G.T(txt)}</p>`;
  const mine = n => (n ? `<span class="shop-own">${G.I18n.f('tienes {x}', n)}</span>` : '');

  function itemsHtml() {
    let h = note('Lo que compres va a tu Mochila: úsalo desde la ficha de cada Pokémon en la Pokédex.') + '<div class="shop-grid">';
    for (const id of G.Shop.ORDER) {
      const it = G.Shop.ITEMS[id];
      h += row(id, `<span class="ico-tile ${TINT[id] || ''}">${G.Icons.html(it.icon, 30)}</span>`, G.T(it.name), mine(G.Shop.count(id)), G.T(it.desc), it.price);
    }
    return h + '</div>';
  }

  function tmHtml() {
    const partner = G.DB.save.partner;
    let h = note('Cada día hay otras 8. Una MT enseña su ataque a un Pokémon que lo aprenda en los juegos, para siempre (se gasta al usarla).') + '<div class="shop-grid tm-grid">';
    for (const id of G.Shop.dailyTms()) {
      const m = G.Moves.BY_ID[id];
      const fits = partner && G.Mons.canLearn(partner, id);
      const txt = fits ? `<span class="gold">${G.I18n.f('{x} la puede aprender', G.DEX_BY[partner].name)}</span>`
        : partner && G.Mons.taught(partner).includes(id) ? G.I18n.f('{x} ya la sabe', G.DEX_BY[partner].name) : G.T(m.desc);
      h += row('tm:' + id, tmTile(id, 30), `${G.T('MT')} ${moveName(id)}`, tmTags(id) + mine(G.Shop.tmCount(id)), txt, G.Shop.tmPrice(id));
    }
    return h + '</div>';
  }

  // ---------------- Pulsera Z (24-10-2026: los movimientos Z son de cada Pokémon) ----------------

  /** Tus Pokémon para el selector: el compañero, los que no la llevan y luego los que sí; por nombre. */
  function ringMons() {
    const s = G.DB.save, has = d => G.Shop.ringHas(d);
    return Object.keys(s.owned).map(Number).filter(d => G.DEX_BY[d])
      .sort((a, b) => (b === s.partner) - (a === s.partner) || has(a) - has(b) || G.DEX_BY[a].name.localeCompare(G.DEX_BY[b].name));
  }

  function ringHtml() {
    const s = G.DB.save, d = ringDex, mon = G.DEX_BY[d];
    if (!mon) return note('Aún no tienes Pokémon.');
    const has = G.Shop.ringHas(d), key = 'zr:' + d;
    const opts = ringMons().map(x => `<option value="${x}">${G.DEX_BY[x].name}${x === s.partner ? ' ' + G.T('(compañero)') : ''}${G.Shop.ringHas(x) ? ' · ✓' : ''}</option>`).join('');
    // Quiénes la llevan ya (fichas pequeñas; toca una para verla).
    const worn = Object.keys(s.pz || {}).map(Number).filter(x => G.DEX_BY[x] && s.owned[x]);
    const wornHtml = worn.length ? `<div class="ring-worn"><span class="ring-worn-k">${G.I18n.f('La llevan {x}:', worn.length)}</span>${worn.slice(0, 24).map(x =>
      `<button class="chip ring-mon${x === d ? ' on' : ''}" type="button" data-ring="${x}">${G.DEX_BY[x].name}</button>`).join('')}${worn.length > 24 ? `<span class="ring-more">+${worn.length - 24}</span>` : ''}</div>` : '';
    const n = G.Shop.zOwned().length, t0 = mon.types[0];
    // La receta: Pulsera Z + Cristal Z + 2 ataques de su tipo = movimiento Z (lo que ya tiene, en verde).
    const step = (ok, ico, title, sub, cls = '') => `<span class="zr-step${ok ? ' ok' : ''}${cls}"><span class="ico-tile s${ok ? ' t-green' : ''}">${G.Icons.html(ico, 30)}</span>`
      + `<span class="zr-txt"><b>${G.T(title)}</b><small>${sub}</small></span></span>`;
    const start = G.startMoveOf ? G.startMoveOf(d) : null;
    const recipe = `<div class="z-recipe">${step(has, 'zring', 'Pulsera Z', G.T(has ? 'Ya la lleva' : 'De este Pokémon'))}<i>+</i>`
      + `${step(n > 0, 'z:' + t0, 'Cristal Z', n + '/' + G.Shop.Z_TYPES.length)}<i>+</i>`
      + `${step(false, start && G.Moves.BY_ID[start] ? 'move:' + start : 'cards', '2 ataques', G.T('del tipo del cristal'))}<i>=</i>`
      // («1 min · recarga 4 min»: antes «recarga 4», sin unidad. El número, pegado a su «min» al partir la línea.)
      + `${step(has && n > 0, 'z:' + t0, 'Movimiento Z', G.I18n.f('{x} min · recarga {x} min', Math.round(G.Moves.Z_DUR / 60), Math.round(G.Moves.Z_CD / 60)).replace(/(\d) /g, '$1\u00a0'), ' zr-end')}</div>`;
    return note('Con la Pulsera Z, ese Pokémon puede usar movimientos Z en la partida: necesita también el Cristal Z de un tipo y llevar 2 ataques de ese tipo en sus huecos. Es para siempre.')
      + `<div class="list-row shop-row ring-card${has ? ' got' : ''}" style="--stage-c:${G.U.TYPE_COLOR[mon.types[0]]}">
        <span class="ring-stage"><canvas id="shop-ring-cv" width="88" height="80"></canvas>
          <span data-fly="${key}" class="ico-tile s ring-badge${has ? ' t-gold' : ''}">${G.Icons.html('zring', 30)}</span></span>
        <div class="grow ring-main">
          <label class="ring-for"><span>${G.T('Para')}</span><select class="field" id="shop-ring-mon">${opts}</select></label>
          <span class="shop-tags">${G.UI.typeChips(mon.types)}<span class="ring-cr">${G.Icons.html('z:' + mon.types[0], 30)}<b>${G.I18n.f('Cristales Z: {x}', n + '/' + G.Shop.Z_TYPES.length)}</b></span></span>
          <small>${has ? G.I18n.f('{x} ya lleva la Pulsera Z.', mon.name) : G.I18n.f('Pulsera Z para {x}: podrá usar tus Cristales Z.', mon.name)}</small>
        </div>
        ${has ? gotBadge('Ya la lleva') : buyBtn(key, G.Shop.RING_PRICE, ' ring-buy')}</div>` + recipe + wornHtml;
  }

  // ---------------- Cristales Z (24-10-2026) ----------------
  const zTile = (t, size, cls = '', fly = false) =>
    `<span${fly ? ` data-fly="z:${t}"` : ''} class="ico-tile tint z-tile${cls}" style="--tile-c:${G.U.TYPE_COLOR[t]}">${G.Icons.html('z:' + t, size)}</span>`;
  /** Tipo del cristal y su movimiento Z, en etiquetas. */
  const zTags = t => `<span class="tag-chip" style="background:${G.U.TYPE_COLOR[t]}">${G.U.TYPE_NAME[t]}</span>`
    + `<span class="z-move">${G.Icons.html('zring', 18)}<b>${G.T(G.Moves.Z[t].name)}</b></span>`;

  /**
   * Los 18 en una rejilla (el cristal y su nombre; los tuyos, con ✓) y, debajo, el
   * elegido: su movimiento Z, qué hace, qué pide y el botón de comprar (o «Comprado»).
   * De serie se elige el primero que no tengas de los tipos de tu compañero.
   */
  function zHtml() {
    const s = G.DB.save, types = (G.DEX_BY[s.partner] ? G.DEX_BY[s.partner].types : []);
    if (!zSel || !G.Shop.Z_NAME[zSel]) zSel = types.find(t => G.Shop.Z_NAME[t] && !G.Shop.zHas(t)) || G.Shop.Z_TYPES.find(t => !G.Shop.zHas(t)) || G.Shop.Z_TYPES[0];
    const cells = G.Shop.Z_TYPES.map(t => {
      const got = G.Shop.zHas(t);
      return `<button class="z-cell${got ? ' got' : ''}${t === zSel ? ' on' : ''}" type="button" data-zt="${t}" aria-pressed="${t === zSel}" style="--z-c:${G.U.TYPE_COLOR[t]}">`
        + `${zTile(t, 30, '', true)}<b>${G.T(G.Shop.Z_NAME[t])}</b>${got ? `<i class="z-got">${G.UI.svg('check', 12)}</i>` : ''}</button>`;
    }).join('');
    const t = zSel, d = G.Moves.Z[t], got = G.Shop.zHas(t);
    const rule = G.I18n.f('Se activa con la Pulsera Z y 2 ataques {x}.', G.T(G.U.TYPE_NAME[t]));
    return `<p class="sub shop-note">${G.I18n.f('Uno por tipo y para siempre: {x} cada uno. En la partida, pulsa Z (o su botón) y su movimiento Z se lanza solo 1 minuto; luego se recarga 4 min.', G.Shop.Z_PRICE.toLocaleString(G.I18n.locale))}</p>`
      + `<div class="z-grid">${cells}</div>
      <div class="list-row shop-row z-detail${got ? ' got' : ''}" style="--z-c:${G.U.TYPE_COLOR[t]}">${zTile(t, 30)}
        <div class="grow shop-txt"><b>${G.T(G.Shop.Z_NAME[t])}</b><span class="shop-tags">${zTags(t)}</span><small><span class="gold">${rule}</span> ${G.T(d.desc)}</small></div>
        ${got ? gotBadge('Comprado') : buyBtn('z:' + t, G.Shop.Z_PRICE)}</div>`;
  }

  /** La Mochila: tarjetas con el objeto grande y cuántos tienes. → { html, empty } */
  function bagHtml() {
    const s = G.DB.save;
    const items = G.Shop.ORDER.filter(id => G.Shop.count(id) > 0);
    const tms = Object.keys(s.tms || {}).filter(id => G.Moves.BY_ID[id] && s.tms[id] > 0).sort((a, b) => moveName(a).localeCompare(moveName(b)));
    const zs = G.Shop.zOwned(), rings = Object.keys(s.pz || {}).map(Number).filter(d => G.DEX_BY[d] && s.owned[d]);
    if (!items.length && !tms.length && !zs.length && !rings.length) {
      return { empty: true, html: `<div class="empty-state bag-empty"><span class="ico-tile l t-gold">${G.Icons.html('bag', 60)}</span>
        <b>${G.T('Tu Mochila está vacía.')}</b><span>${G.T('Compra Mentas, Cápsulas y MT en la Tienda Kecleon.')}</span>
        <button class="btn gold ic" type="button" data-go-shop>${G.Icons.html('shop', 30)}<span>${G.T('Ir a la Tienda Kecleon')}</span></button></div>` };
    }
    const card = (tile, title, tags, desc) => `<div class="bag-item">${tile}
      <div class="grow"><b>${title}</b>${tags ? `<span class="shop-tags">${tags}</span>` : ''}<small>${desc}</small></div></div>`;
    const count = n => `<span class="bag-n">×${n}</span>`;
    const head = (title, n) => `<h3 class="shop-h">${title}<span class="badge ghost">${n}</span></h3>`;
    let h = items.length || tms.length ? `<p class="sub bag-hint">${G.T('Para usarlo, abre la Pokédex, elige un Pokémon y pulsa Menta, Cápsula o Enseñar MT en su ficha.')}</p>` : '';
    if (items.length) {
      h += `<section class="shop-sec">${head(G.T('Objetos'), items.reduce((a, id) => a + G.Shop.count(id), 0))}<div class="bag-grid">`;
      for (const id of items) {
        const it = G.Shop.ITEMS[id];
        h += card(`<span class="ico-tile bag-tile ${TINT[id] || ''}">${G.Icons.html(it.icon, 60)}${count(G.Shop.count(id))}</span>`, G.T(it.name), '', G.T(it.desc));
      }
      h += '</div></section>';
    }
    if (tms.length) {
      h += `<section class="shop-sec">${head(G.T('MT'), tms.reduce((a, id) => a + s.tms[id], 0))}<div class="bag-grid">`;
      for (const id of tms) {
        // Cuántos de tus Pokémon la pueden aprender.
        const n = Object.keys(s.owned).filter(d => G.DEX_BY[d] && G.Mons.canLearn(+d, id)).length;
        const tile = tmTile(id, 60, ' bag-tile').replace(/<\/span>$/, count(s.tms[id]) + '</span>');
        h += card(tile, `${G.T('MT')} ${moveName(id)}`, tmTags(id),
          n ? G.I18n.f('La pueden aprender {x} de tus Pokémon', n) : G.T('Ninguno de tus Pokémon la puede aprender'));
      }
      h += '</div></section>';
    }
    // Movimientos Z: no se gastan. La Pulsera Z es de cada Pokémon; los cristales, de todos.
    if (zs.length || rings.length) {
      h += `<section class="shop-sec">${head(G.T('Movimientos Z'), zs.length + rings.length)}
        <p class="sub bag-hint">${G.T('Son para siempre y no se gastan. En la partida, con la Pulsera Z de tu Pokémon y 2 ataques del tipo de uno de tus Cristales Z, pulsa Z o su botón.')}</p><div class="bag-grid">`;
      if (rings.length) {
        const names = rings.map(d => G.DEX_BY[d].name).sort((a, b) => a.localeCompare(b));
        h += card(`<span class="ico-tile bag-tile t-gold">${G.Icons.html('zring', 60)}${count(rings.length)}</span>`, G.T('Pulsera Z'), '',
          G.I18n.f('La llevan: {x}', names.slice(0, 6).join(', ') + (names.length > 6 ? ' +' + (names.length - 6) : '')));
      }
      for (const t of zs) h += card(zTile(t, 60, ' bag-tile'), G.T(G.Shop.Z_NAME[t]), zTags(t), G.I18n.f('Se activa con la Pulsera Z y 2 ataques {x}.', G.T(G.U.TYPE_NAME[t])));
      h += '</div></section>';
    }
    return { empty: false, html: h };
  }

  return { open, openBag, render };
})();
