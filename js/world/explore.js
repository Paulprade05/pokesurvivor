/* ============ explore.js — lo explorado del mapa y su dibujo en la pausa (1.5, bloque K, 03-12-2026) ============
 * El dueño: «quiero meter un mapa en la pausa para ver lo que se ha explorado del mapa». Eligió una página «Mapa» en la
 * pausa (run-ui.js), junto a Ataques / Objetos / Estadísticas.
 *
 * Rejilla de baja resolución: el mapa (world.js bounds, 200 × 200 casillas) en celdas de CELL unidades (2 × 2 casillas):
 * N × N = 100 × 100 bytes. Cada celda guarda 0 (sin ver, niebla) o lo que hay (1 suelo, 2 pared, 3 agua o lava).
 * Se descubre lo que hay a R unidades de cada jugador (más o menos su pantalla), y sólo cuando cambia de celda: casi
 * nunca hace nada (no baja los FPS). En grupo, cada uno descubre alrededor de todos: todos ven el mismo mapa sin
 * mandar nada por la red. Cada partida empieza de cero (reset).
 *
 * Lo que se ve en el mapa: el terreno descubierto, tú, tus compañeros y los encuentros (systems/encounters.js) que
 * están en lo descubierto, con el color de su marca (bloque D) y su icono.
 */
G.Explore = (() => {
  const CELL = 96;                 // unidades de mundo por celda (2 casillas de 48)
  const R = 420;                   // lo que se descubre alrededor de cada jugador (la pantalla: 960 × 540)
  let N = 0, LIM = 0, seen = null, count = 0;
  const last = new Map();          // jugador -> índice de su última celda
  // Colores del dibujo (sin ver: transparente, se pinta la niebla debajo).
  const COL = [null, [104, 150, 86], [96, 102, 118], [62, 118, 196]];
  let img = null, imgCtx = null, imgData = null, dirty = true;

  function reset() {
    LIM = G.World.LIM;
    N = Math.round(2 * LIM / CELL);
    seen = new Uint8Array(N * N);
    count = 0; last.clear(); dirty = true;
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
    for (let j = Math.max(0, cj - r); j <= Math.min(N - 1, cj + r); j++) {
      for (let i = Math.max(0, ci - r); i <= Math.min(N - 1, ci + r); i++) {
        const o = j * N + i;
        if (seen[o] || (i - ci) ** 2 + (j - cj) ** 2 > r2) continue;
        seen[o] = kindOf(i, j);
        count++; dirty = true;
      }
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
    // Encuentros en lo descubierto: un disco de su color con su icono (usados: apagados).
    const E = G.Encounters;
    if (E && E.list) {
      const s = Math.max(14, Math.round(W / 26));
      for (const e of E.list) {
        if (!explored(e.x, e.y)) continue;
        const M = E.MARK && E.MARK[e.type], T = E.TYPES && E.TYPES[e.type];
        const col = (M && M.col) || (T && T.col) || '#ffffff', ico = (M && M.ico) || ICO[e.type] || 'up';
        const x = toX(e.x), y = toY(e.y), off = e.used || e.done;
        ctx.globalAlpha = off ? 0.45 : 1;
        ctx.fillStyle = 'rgba(10,12,20,0.75)';
        ctx.beginPath(); ctx.arc(x, y, s * 0.62, 0, 6.2832); ctx.fill();
        ctx.lineWidth = Math.max(2, s * 0.12); ctx.strokeStyle = col;
        ctx.beginPath(); ctx.arc(x, y, s * 0.58, 0, 6.2832); ctx.stroke();
        if (G.Icons && G.Icons.draw) G.Icons.draw(ctx, ico, x - s * 0.36, y - s * 0.36, s * 0.72);
        ctx.globalAlpha = 1;
      }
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
  // Icono de los encuentros sin marca del bloque D (templos y santuarios): los de su pantalla (encounter-ui.js).
  const ICO = { temple: 'hpup', challenge: 'type:fighting', curse: 'curse' };

  return { CELL, R, reset, update, explored, share, drawMap, cellOf,
           get n() { return N; }, get count() { return count; }, get seen() { return seen; } };
})();
