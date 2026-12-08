/* ============ explore.js — lo explorado del mapa y su dibujo en la pausa (1.5, bloque K, 03-12-2026) ============
 * El dueño: «quiero meter un mapa en la pausa para ver lo que se ha explorado del mapa». Eligió una página «Mapa» en la
 * pausa (run-ui.js), junto a Ataques / Objetos / Estadísticas.
 *
 * Rejilla de baja resolución: el mapa (world.js bounds, 250 × 250 casillas desde el bloque L) en celdas de CELL unidades
 * (2 × 2 casillas): N × N = 125 × 125 bytes. Cada celda guarda 0 (sin ver, niebla) o lo que hay (1 suelo, 2 pared, 3 agua o lava).
 * Se descubre lo que hay a R unidades de cada jugador (más que su pantalla desde el bloque Q), y sólo cuando cambia de celda: casi
 * nunca hace nada (no baja los FPS). En grupo, cada uno descubre alrededor de todos: todos ven el mismo mapa sin
 * mandar nada por la red. Cada partida empieza de cero (reset).
 *
 * Lo que se ve en el mapa: el terreno descubierto, tú, tus compañeros y los encuentros (systems/encounters.js) que
 * están en lo descubierto, con el color de su marca (bloque D) y su icono.
 *
 * (1.5, bloque L, 04-12-2026, el dueño: «quiero que en el mapa al descubrirlo se marquen los lugares de interés, templos,
 *  santuarios, pokemon de evento, grietas, cofres etcetc.» y el mapa a 250 × 250 casillas: N 100 → 125) Lugares (PLACE,
 *  places()): todo lo que hay en el mundo, en cuanto su sitio queda descubierto (aunque no te hayas acercado):
 *   - encuentros (templos, santuarios de reto y malditos, Kecleon, Chansey, Smeargle, Porygon; usados, apagados; los
 *     Pokémon que se van, fuera);
 *   - torres de poder, manantiales, cofres y cofres con candado (world.js specialsInRect: se apuntan en `spots` al descubrir
 *     su zona, donde el terreno ya creó sus chunks: nunca se calcula todo el mapa; usados, secos o abiertos, apagados);
 *   - Pokémon con monedas (duendes del tesoro, events.js) mientras siguen en el mapa;
 *   - la grieta (systems/rift.js) y el Pokémon perdido con su marca (events.js), aunque estén en la niebla: el juego ya los
 *     anuncia y los señala en la pantalla. Se van al cerrarse o al acabar.
 *  (1.5, bloque N, 07-12-2026) Todo eso ya está en el mapa desde el minuto 0 en sitios fijos (encounters.js layout): sale en
 *  cuanto descubres su zona. También los Pokémon perdidos y los Pokémon con monedas que esperan en su sitio
 *  (G.Encounters.spots); al tocarlo o despertarlo se van de su sitio (el perdido sigue saliendo mientras te sigue).
 *  Nada de esto mira listas en cada fotograma: places() sólo se llama al dibujar el mapa (con la pausa abierta). En grupo,
 *  todos ven lo mismo sin mandar nada nuevo: los encuentros, la grieta, el perdido y los cofres abiertos ya viajan por la red
 *  y los interactivos salen de la semilla (la torre usada y el manantial seco son de cada uno, como en el juego).
 */
G.Explore = (() => {
  const CELL = 96;                 // unidades de mundo por celda (2 casillas de 48)
  // Lo que se descubre alrededor de cada jugador. (1.5, bloque Q, 07-12-2026, el dueño: «que la zona de niebla se quite
  // más fácil, que en el mapa se pueda ver más de lo que se ve en cámara») 420 → 720: más que la pantalla entera
  // (960 × 540, media diagonal 550), unas 3 veces más superficie por paso. Sigue siendo sólo al cambiar de celda.
  const R = 720;
  let N = 0, LIM = 0, seen = null, count = 0;
  const last = new Map();          // jugador -> índice de su última celda
  const spots = new Map();         // (bloque L) torres, manantiales y cofres de lo descubierto: "tx,ty" -> { type, tx, ty, x, y }
  // Colores del dibujo (sin ver: transparente, se pinta la niebla debajo).
  const COL = [null, [104, 150, 86], [96, 102, 118], [62, 118, 196]];
  let img = null, imgCtx = null, imgData = null, dirty = true;

  function reset() {
    LIM = G.World.LIM;
    N = Math.round(2 * LIM / CELL);
    seen = new Uint8Array(N * N);
    count = 0; last.clear(); spots.clear(); dirty = true;
    if (img) { img.width = N; img.height = N; imgCtx = img.getContext('2d'); imgData = imgCtx && imgCtx.createImageData(N, N); }
  }

  /** La celda de un punto del mapa ([i, j]) o null fuera. */
  function cellOf(x, y) {
    if (!seen || !G.World.inMap(x, y)) return null;
    const i = Math.floor((x + LIM) / CELL), j = Math.floor((y + LIM) / CELL);
    return i < 0 || j < 0 || i >= N || j >= N ? null : [i, j];
  }

  /** Lo que hay en una celda: mira sus cuatro casillas (2 × 2): pared o agua si son al menos dos, si no suelo. */
  function kindOf(i, j) {
    const TS = G.World.TS, t0x = Math.floor((i * CELL - LIM) / TS), t0y = Math.floor((j * CELL - LIM) / TS), k = CELL / TS;
    let wall = 0, liq = 0;
    for (let b = 0; b < k; b++) for (let a = 0; a < k; a++) {
      const t = G.World.terrainAt(t0x + a, t0y + b);
      if (t === 1) wall++; else if (t === 2) liq++;
    }
    const h = (k * k) / 2;
    return wall >= h ? 2 : liq >= h ? 3 : 1;
  }

  /** Descubre el círculo de radio R alrededor de la celda (ci, cj). */
  function reveal(ci, cj) {
    const r = Math.ceil(R / CELL), r2 = (R / CELL) ** 2;
    let added = false;
    for (let j = Math.max(0, cj - r); j <= Math.min(N - 1, cj + r); j++) {
      for (let i = Math.max(0, ci - r); i <= Math.min(N - 1, ci + r); i++) {
        const o = j * N + i;
        if (seen[o] || (i - ci) ** 2 + (j - cj) ** 2 > r2) continue;
        seen[o] = kindOf(i, j);
        count++; dirty = true; added = true;
      }
    }
    // (Bloque L) Los interactivos de la zona: sus chunks ya existen (kindOf), así que sólo es leer lo ya repartido.
    if (added && G.World.specialsInRect) {
      const x0 = (ci - r) * CELL - LIM, y0 = (cj - r) * CELL - LIM;
      for (const s of G.World.specialsInRect(x0, y0, x0 + (2 * r + 1) * CELL, y0 + (2 * r + 1) * CELL)) spots.set(s.tx + ',' + s.ty, s);
    }
  }

  /** Cada fotograma (game.js): descubre alrededor de los jugadores que han cambiado de celda. */
  function update(players) {
    if (!seen) return;
    for (const p of players) {
      if (!p) continue;
      const c = cellOf(p.x, p.y);
      if (!c) continue;
      const o = c[1] * N + c[0];
      if (last.get(p) === o) continue;
      last.set(p, o);
      reveal(c[0], c[1]);
    }
  }

  /** ¿Se ha visto ya este punto? */
  function explored(x, y) {
    const c = cellOf(x, y);
    return !!c && seen[c[1] * N + c[0]] > 0;
  }
  /** Parte descubierta del mapa (0-1). */
  const share = () => (N ? count / (N * N) : 0);

  /** La imagen del terreno descubierto (N × N píxeles, uno por celda), al día. */
  function terrainImage() {
    if (!img) {
      img = document.createElement('canvas');
      img.width = N; img.height = N;
      imgCtx = img.getContext('2d');
      imgData = imgCtx && imgCtx.createImageData(N, N);
      dirty = true;
    }
    if (dirty && imgData) {
      const d = imgData.data;
      for (let o = 0; o < N * N; o++) {
        const c = COL[seen[o]], p = o * 4;
        if (c) { d[p] = c[0]; d[p + 1] = c[1]; d[p + 2] = c[2]; d[p + 3] = 255; } else d[p + 3] = 0;
      }
      imgCtx.putImageData(imgData, 0, 0);
      dirty = false;
    }
    return img;
  }

  /**
   * Dibuja el mapa en un lienzo (la página «Mapa» de la pausa). El lienzo se ajusta a su tamaño en pantalla (nítido).
   * me: tu jugador; others: los demás jugadores.
   */
  function drawMap(cv, me, others = []) {
    if (!seen || !cv) return;
    const dpr = Math.min(2, window.devicePixelRatio || 1);
    const CW = Math.round(cv.clientWidth * dpr), CH = Math.round(cv.clientHeight * dpr);
    if (!(CW > 0) || !(CH > 0)) return;
    if (cv.width !== CW || cv.height !== CH) { cv.width = CW; cv.height = CH; }
    const ctx = cv.getContext('2d');
    if (!ctx) return;
    // El mapa es cuadrado: W de lado, centrado en el lienzo (por si la caja no sale cuadrada del todo).
    const W = Math.min(CW, CH), ox = Math.round((CW - W) / 2), oy = Math.round((CH - W) / 2);
    const k = W / N;                                     // píxeles por celda
    const toX = x => ox + (x + LIM) / CELL * k, toY = y => oy + (y + LIM) / CELL * k;
    // Niebla: lo no visto, oscuro con una trama suave.
    ctx.fillStyle = '#141824';
    ctx.fillRect(0, 0, CW, CH);
    ctx.fillStyle = 'rgba(255,255,255,0.035)';
    const step = Math.max(6, Math.round(k * 4));
    for (let y = 0; y < CH; y += step) for (let x = (y / step) % 2 ? step / 2 : 0; x < CW; x += step) ctx.fillRect(x, y, 1.5 * dpr, 1.5 * dpr);
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(terrainImage(), ox, oy, W, W);
    // (Bloque L) Lugares: un disco de su color con su icono (usados o abiertos: apagados, con el aro gris). Los muchos y
    //  pequeños (torres, manantiales, cofres) debajo y algo menores; encima, encuentros y sucesos.
    const s = Math.max(14, Math.round(W / 26)), list = places();
    for (const pass of [1, 0]) for (const p of list) {
      const P = PLACE[p.kind];
      if (!P || !!P.small !== !!pass) continue;
      const z = P.small ? s * 0.78 : s, x = toX(p.x), y = toY(p.y);
      ctx.globalAlpha = p.off ? 0.42 : 1;
      ctx.fillStyle = 'rgba(10,12,20,0.78)';
      ctx.beginPath(); ctx.arc(x, y, z * 0.62, 0, 6.2832); ctx.fill();
      ctx.lineWidth = Math.max(2, z * 0.12); ctx.strokeStyle = p.off ? '#8a8f9c' : colorOf(p.kind);
      ctx.beginPath(); ctx.arc(x, y, z * 0.58, 0, 6.2832); ctx.stroke();
      if (G.Icons && G.Icons.draw) G.Icons.draw(ctx, P.ico, x - z * 0.36, y - z * 0.36, z * 0.72);
      ctx.globalAlpha = 1;
    }
    // Jugadores: los demás en azul; tú, en dorado con tu dirección y un halo.
    const dot = (p, col, r) => {
      const x = toX(p.x), y = toY(p.y);
      ctx.fillStyle = 'rgba(0,0,0,0.55)';
      ctx.beginPath(); ctx.arc(x, y, r + 2 * dpr, 0, 6.2832); ctx.fill();
      ctx.fillStyle = col;
      ctx.beginPath(); ctx.arc(x, y, r, 0, 6.2832); ctx.fill();
      ctx.lineWidth = 1.5 * dpr; ctx.strokeStyle = '#fff'; ctx.stroke();
    };
    const pr = Math.max(4 * dpr, W / 80);
    for (const p of others) if (p && p !== me && G.World.inMap(p.x, p.y)) dot(p, p.dead ? '#8a8f9c' : '#5fb4ff', pr * 0.85);
    if (me && G.World.inMap(me.x, me.y)) {
      const x = toX(me.x), y = toY(me.y), a = me.moveAngle || 0;
      ctx.strokeStyle = 'rgba(255,210,63,0.45)'; ctx.lineWidth = 2 * dpr;
      ctx.beginPath(); ctx.arc(x, y, R / CELL * k, 0, 6.2832); ctx.stroke();
      ctx.fillStyle = '#ffd23f';
      ctx.beginPath();
      ctx.moveTo(x + Math.cos(a) * pr * 2.2, y + Math.sin(a) * pr * 2.2);
      ctx.lineTo(x + Math.cos(a + 2.5) * pr * 1.2, y + Math.sin(a + 2.5) * pr * 1.2);
      ctx.lineTo(x + Math.cos(a - 2.5) * pr * 1.2, y + Math.sin(a - 2.5) * pr * 1.2);
      ctx.closePath(); ctx.fill();
      dot(me, '#ffd23f', pr);
    }
  }
  /*
   * (1.5, bloque L) Qué es cada lugar del mapa: color del aro, icono (G.Icons) y nombre de la leyenda, en el orden de la
   * leyenda. Los encuentros, con el color y el icono de su marca (bloque D) o de su zona y los de su pantalla (encounter-ui.js).
   * small: los que hay a montones (se dibujan algo menores y debajo).
   */
  const PLACE = {
    temple:    { col: '#ffd23f', ico: 'hpup', name: 'Templo de vitaminas' },
    challenge: { col: '#ff6b6b', ico: 'type:fighting', name: 'Santuario de reto' },
    curse:     { col: '#b56cff', ico: 'curse', name: 'Santuario maldito' },
    shop:      { col: '#ffc23a', ico: 'shop', name: 'Kecleon (tienda)' },
    egg:       { col: '#ff8ab4', ico: 'egg', name: 'Chansey (huevo)' },
    smeargle:  { col: '#3ad8c8', ico: 'book', name: 'Smeargle (olvidar)' },
    machine:   { col: '#6ab4ff', ico: 'up', name: 'Porygon (mejora)' },
    rift:      { col: '#c88cff', ico: 'rift', name: 'Grieta (legendarios)' },
    lost:      { col: '#7dffb0', ico: 'friends', name: 'Pokémon perdido' },
    goal:      { col: '#7dffb0', ico: 'flag', name: 'Marca del perdido' },
    thief:     { col: '#f2c35a', ico: 'coin', name: 'Pokémon con monedas' },
    bigchest:  { col: '#ff9a3d', ico: 'lock', name: 'Cofre con candado', small: true },
    chest:     { col: '#f2c443', ico: 'bag', name: 'Cofre', small: true },
    altar:     { col: '#e07bff', ico: 'star', name: 'Torre de poder', small: true },
    spring:    { col: '#4fd0ff', ico: 'fresh-water', name: 'Manantial', small: true }
  };
  // (Los encuentros, con el color de su marca si cambia en encounters.js.)
  function encCol(type) {
    const E = G.Encounters, M = E && E.MARK && E.MARK[type], T = E && E.TYPES && E.TYPES[type];
    return (M && M.col) || (T && T.col) || PLACE[type].col;
  }

  /**
   * (1.5, bloque L) Los lugares que se ven ahora en el mapa: [{ kind, x, y, off }] (off: usado, abierto o seco). Sólo al
   * dibujar el mapa o su leyenda (con la pausa abierta): nunca en cada fotograma.
   */
  function places() {
    const out = [];
    if (!seen) return out;
    const W = G.World, E = G.Encounters;
    for (const s of spots.values()) {
      if (!explored(s.x, s.y)) continue;
      const st = W.specialState ? W.specialState(s) : '';
      out.push({ kind: s.type, x: s.x, y: s.y, off: !!st });
    }
    if (E && E.list) for (const e of E.list) if (PLACE[e.type] && explored(e.x, e.y)) out.push({ kind: e.type, x: e.x, y: e.y, off: !!(e.used || e.done) });
    if (E && Array.isArray(E.spots)) for (const s of E.spots) if (!s.used && PLACE[s.type] && explored(s.x, s.y)) out.push({ kind: s.type, x: s.x, y: s.y, off: false });
    const M = G.EnemyMgr && G.EnemyMgr.all ? G.EnemyMgr.all() : [];
    for (const e of M) if (e.behavior === 'thief' && !e.dead && W.inMap(e.x, e.y) && explored(e.x, e.y)) out.push({ kind: 'thief', x: e.x, y: e.y, off: false });
    const rift = G.Rift && G.Rift.rift;
    if (rift && W.inMap(rift.x, rift.y)) out.push({ kind: 'rift', x: rift.x, y: rift.y, off: false });
    const L = G.Events && G.Events.lostAt;
    if (L && W.inMap(L.x, L.y)) {
      out.push({ kind: 'goal', x: L.tx, y: L.ty, off: false });
      out.push({ kind: 'lost', x: L.x, y: L.y, off: false });
    }
    return out;
  }
  /**
   * (Calidad de vida, 08-12-2026) El lugar fijo descubierto y sin usar más cercano a (x, y) de los tipos `kinds` (Set), o null.
   * Para la flecha del HUD (hud.js), que lo pide una vez por segundo: sólo los sitios fijos, sin mirar enemigos.
   */
  function nearest(x, y, kinds) {
    if (!seen) return null;
    const W = G.World, E = G.Encounters;
    let best = null, bd = Infinity;
    const take = (kind, px, py) => { const d = (px - x) * (px - x) + (py - y) * (py - y); if (d < bd) { bd = d; best = { kind, x: px, y: py }; } };
    for (const s of spots.values()) if (kinds.has(s.type) && explored(s.x, s.y) && !(W.specialState && W.specialState(s))) take(s.type, s.x, s.y);
    if (E && E.list) for (const e of E.list) if (kinds.has(e.type) && !(e.used || e.done) && explored(e.x, e.y)) take(e.type, e.x, e.y);
    if (E && Array.isArray(E.spots)) for (const s of E.spots) if (!s.used && kinds.has(s.type) && explored(s.x, s.y)) take(s.type, s.x, s.y);
    return best;
  }
  /** El color de un lugar (los encuentros, el de su marca). */
  const colorOf = kind => (G.Encounters && G.Encounters.TYPES && G.Encounters.TYPES[kind] ? encCol(kind) : PLACE[kind] ? PLACE[kind].col : '#ffffff');

  return { CELL, R, reset, update, explored, share, drawMap, cellOf, PLACE, places, nearest, colorOf,
           get n() { return N; }, get count() { return count; }, get seen() { return seen; } };
})();
