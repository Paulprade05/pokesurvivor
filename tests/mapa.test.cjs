// 1.5, bloque K (03-12-2026): mapa finito con borde natural, límites para los demás (G.World.bounds) y el mapa de lo
// explorado en la pausa (world/explore.js). world.js y explore.js de verdad en vm, con un tiles.js de juguete.
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const source = f => fs.readFileSync(path.join(__dirname, '..', f), 'utf8');

function load(seed = 1234) {
  const G = {};
  G.U = { clamp: (v, a, b) => (v < a ? a : v > b ? b : v), dist2: (a, b, c, d) => (a - c) ** 2 + (b - d) ** 2 };
  G.Sprites = { PX: 2 };
  G.Tiles = { T: 16, RAISE: 8, CAP_H: 24, BIOMES: [{ liquid: 'water', grass: ['#0', '#1', '#2'], rock: ['#0', '#1', '#2'] }],
              ARENA_THEMES: { normal: { pillars: 0.05, pools: 0, props: {} } } };
  const ctx = vm.createContext({ G, Math });
  vm.runInContext(source('js/world/world.js'), ctx, { filename: 'world.js' });
  vm.runInContext(source('js/world/explore.js'), ctx, { filename: 'explore.js' });
  G.World.reset(seed);
  G.Explore.reset();
  return G;
}

test('bloque K/L: world version 6; the map is 250 × 250 tiles around the start; bounds() has both names', () => {
  const { World: W } = load();
  assert.equal(W.WV, 6);
  assert.equal(W.HALF, 125);
  assert.equal(W.LIM, 6000);
  const b = W.bounds();
  assert.deepEqual({ ...b }, { minX: -6000, minY: -6000, maxX: 6000, maxY: 6000, x0: -6000, y0: -6000, x1: 6000, y1: 6000 });
  b.minX = 0;
  assert.equal(W.bounds().minX, -6000, 'each call gives its own object');
});

test('bloque L: size ≈ 33 min walking non-stop at the base speed (starters: median 97 u/s), sweeping what the screen shows', () => {
  // Barrido en zigzag con lo que descubre la pantalla (2·R de ancho): filas a lo ancho del mapa y su giro entre filas.
  const W = load().World, R = 420, side = 2 * W.LIM, rows = Math.ceil(side / (2 * R));
  const walk = rows * side + (rows - 1) * 2 * R;              // unidades
  const min = walk / 97 / 60;                                // andando sin parar
  // (Bloque K, 200 × 200: 21,4 min sin parar, 28-32 con rodeos. Bloque L, 250 × 250: 15 filas, 191 760 u.)
  assert.ok(min > 31 && min < 35, 'andando sin parar: ' + min.toFixed(1) + ' min');
  // Con rodeos (paredes, agua, árboles) y peleas, ×1,3-1,5: unos 43-50 min.
  assert.ok(min * 1.3 > 40 && min * 1.5 < 52, 'con rodeos: ' + (min * 1.3).toFixed(1) + '-' + (min * 1.5).toFixed(1) + ' min');
});

test('bloque K: natural border — always ≥ 2 tiles of wall at the edge, ragged width, some water in front; all wall outside', () => {
  for (const seed of [1, 77, 4242, 99991]) {
    const W = load(seed).World, H = W.HALF, kind = (tx, ty) => W.kindAt(tx * 48 + 24, ty * 48 + 24);
    const widths = new Set();
    let water = 0;
    for (let i = -H; i < H; i += 3) {
      for (const [tx, ty] of [[-H, i], [-H + 1, i], [H - 1, i], [H - 2, i], [i, -H], [i, -H + 1], [i, H - 1], [i, H - 2]]) assert.equal(kind(tx, ty), 'wall', `semilla ${seed}: ${tx},${ty}`);
      for (const d of [1, 5, 30]) assert.equal(kind(-H - d, i), 'wall');
      // El ancho de la pared, desde el borde de la izquierda hacia dentro; y si hay agua justo delante.
      let w = 0;
      while (kind(-H + w, i) === 'wall' && w < 12) w++;
      widths.add(w);
      if (kind(-H + w, i) === 'liquid') water++;
    }
    assert.ok(widths.size >= 3, `semilla ${seed}: el ancho cambia (${[...widths]})`);
    assert.ok(water > 0, `semilla ${seed}: algún tramo con agua delante`);
    assert.ok(!W.isFree(W.LIM + 10, 0, 12) && !W.isFree(0, -W.LIM - 10, 12), 'fuera no se cabe');
  }
});

test('bloque K: the inside is the same old terrain (the starting clearing too)', () => {
  const W = load(4242).World;
  for (let a = 0; a < 6.28; a += 0.3) for (let d = 0; d <= 260; d += 40) assert.equal(W.kindAt(Math.cos(a) * d, Math.sin(a) * d), 'floor');
  // Lejos del borde no hay franja: la misma proporción de pared que antes (6,9 %, world.test.cjs).
  let wall = 0, n = 0;
  for (let y = -3000; y < 3000; y += 48) for (let x = -3000; x < 3000; x += 48) {
    if (Math.hypot(x, y) < 700) continue;
    n++; if (W.kindAt(x, y) === 'wall') wall++;
  }
  assert.ok(wall / n > 0.04 && wall / n < 0.1, 'paredes ' + (wall / n).toFixed(3));
});

test('bloque K: keepIn / outside keep things inside the map, but never touch the rift or Judgment arenas (far away)', () => {
  const W = load().World;
  const e = { x: 6400, y: -7000 };
  assert.equal(W.keepIn(e), true);
  assert.deepEqual(e, { x: 6000, y: -6000 });
  const m = { x: 5990, y: 0 };
  W.keepIn(m, 24);
  assert.equal(m.x, 5976);
  const inside = { x: 100, y: -200 };
  assert.equal(W.keepIn(inside), false);
  assert.deepEqual(inside, { x: 100, y: -200 });
  // La grieta va a 5000-8000 casillas (×48) y la Sentencia a -6000…-8000: ahí, nada.
  for (const p of [{ x: 5000 * 48, y: 6000 * 48 }, { x: -7000 * 48, y: -6500 * 48 }]) {
    const q = { ...p };
    assert.equal(W.keepIn(q), false);
    assert.deepEqual(q, p);
    assert.equal(W.outside(p.x, p.y), false);
  }
  assert.equal(W.outside(6001, 0), true);
  assert.equal(W.outside(0, 5999), false);
  assert.equal(W.outside(0, 5999, 10), true);
});

test('bloque K: every mover is kept inside (player, partner, wild Pokémon, projectiles) and spawns land inside', () => {
  assert.match(source('js/entities/player.js'), /G\.World\.collide\(this\);\s*\}\s*G\.World\.keepIn\(this\);/);
  assert.match(source('js/systems/companion.js'), /G\.World\.collide\(c\);\s*G\.World\.keepIn\(c\);/);
  assert.match(source('js/entities/enemy.js'), /e\.update\(dt, nearestPlayer\(players, e\.x, e\.y\) \|\| pl\); G\.World\.keepIn\(e\);/);
  assert.match(source('js/entities/projectile.js'), /if \(G\.World\.outside\(p\.x, p\.y\)\) \{ list\.splice\(i, 1\); continue; \}/);
  assert.match(source('js/systems/spawner.js'), /function make\(def, x, y, t, o = \{\}\) \{[\s\S]{0,900}G\.World\.keepIn\(at, 24\)/);
});

test('explore: a 125 × 125 grid of 2 × 2-tile cells; reveals what the screen shows, only when the player changes cell', () => {
  const G = load(77), X = G.Explore;
  assert.equal(X.n, 125);
  assert.equal(X.count, 0);
  const pl = { x: 0, y: 0 };
  X.update([pl]);
  const first = X.count;
  // (Bloque Q) Un círculo de R = 720 (7,5 celdas de radio): unas 177 celdas. Más que la pantalla (media diagonal 550).
  assert.ok(first > 160 && first < 195, 'descubiertas ' + first);
  assert.ok(X.explored(0, 0) && X.explored(550, 0) && X.explored(0, -550) && X.explored(450, 300) && !X.explored(1000, 0));
  // Quieto: no vuelve a mirar el terreno.
  let calls = 0;
  const ta = G.World.terrainAt;
  G.World.terrainAt = (a, b) => { calls++; return ta(a, b); };
  for (let i = 0; i < 1000; i++) { pl.x = 10 + (i % 7); X.update([pl]); }
  assert.equal(calls, 0);
  // Una celda más allá: sólo lo nuevo (una franja), mirando 4 casillas por celda.
  pl.x = 96 + 10;
  X.update([pl]);
  assert.ok(X.count > first && X.count - first < 25, 'nuevas ' + (X.count - first));
  assert.equal(calls, (X.count - first) * 4);
  G.World.terrainAt = ta;
  // Lo que guarda cada celda: 1 suelo, 2 pared, 3 líquido. En el claro del inicio, suelo.
  assert.equal(X.seen[62 * 125 + 62], 1);
});

test('explore: several players (co-op) reveal around each one; nothing outside the map or in the rift arena; reset clears', () => {
  const G = load(5), X = G.Explore;
  X.update([{ x: -4000, y: -4000 }, { x: 4000, y: 4000 }, { x: 5000 * 48, y: 6000 * 48 }]);
  assert.ok(X.explored(-4000, -4000) && X.explored(4000, 4000));
  const n = X.count;
  assert.ok(n > 320 && n < 390, 'dos círculos: ' + n);
  // En el borde, la pared descubierta se guarda como pared.
  X.update([{ x: -5960, y: 0 }]);
  assert.equal(X.seen[62 * 125 + 0], 2);
  assert.ok(X.share() > 0 && X.share() < 0.035);
  X.reset();
  assert.equal(X.count, 0);
  assert.ok(!X.explored(-4000, -4000));
});

test('pause: 4th page «Mapa» (LB/RB, mouse, touch), M key, drawn by explore.js; texts in English too', () => {
  const html = source('dev.html');
  assert.match(html, /data-page="stats">Estadísticas<\/button>\s*<button class="fs-page" type="button" role="tab" aria-selected="false" data-page="map">Mapa<\/button>/);
  assert.match(html, /<script defer src="js\/world\/world\.js"><\/script>\s*<script defer src="js\/world\/explore\.js"><\/script>/);
  const ui = source('js/ui/run-ui.js');
  assert.match(ui, /data-pg="map">\$\{pzMap\(pl\)\}/);
  assert.match(ui, /if \(pg === 'map'\) drawPauseMap\(\);/);
  assert.match(source('js/game.js'), /G\.Input\.tap\('keym'\) && G\.RunUI\.mapKey\(/);
  assert.match(source('js/game.js'), /G\.Explore\.update\(all\);/);
  assert.match(source('css/style.css'), /\.fs-scroll\[data-page="map"\] > \[data-pg="map"\] \{ display: flex; \}/);
  const en = {};
  vm.runInContext(source('js/data/lang-en.js'), vm.createContext({ G: { I18n: { add: o => Object.assign(en, o) } } }));
  for (const k of ['Mapa', 'mapa', 'explorado', 'Tu compañero', 'Lo oscuro aún no lo has visto. El mapa acaba en acantilados y agua.']) assert.ok(en[k], k);
});
