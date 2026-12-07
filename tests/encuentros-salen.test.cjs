// Lugares fijos (1.5, bloque N, 07-12-2026; el dueño: «no me salen templos ni las tiendas ni los santuarios… quiero que sus
// posiciones en el mapa se fijen al empezar la partida y yo solo tenga que buscarlos, no quiero que nada tenga un tiempo minimo
// de salida salvo los jefes o las grietas»). Antes (bloques C y L) salían en minutos al azar (makePlan) y el reto con suerte;
// ahora encounters.js layout() los coloca todos en el primer fotograma con la semilla del mundo, y events.js usa los sitios
// del Pokémon perdido y de los Pokémon con monedas (G.Encounters.spots).
// node --test tests/encuentros-salen.test.cjs
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const root = path.join(__dirname, '..');
const source = f => fs.readFileSync(path.join(root, f), 'utf8');
const J = o => JSON.parse(JSON.stringify(o));

/** Azar con semilla (mulberry32). */
function rng(seed) {
  let a = seed >>> 0;
  return () => { a = (a + 0x6D2B79F5) >>> 0; let t = a; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
}

const LIM = 6000, TS = 48;
// Un mundo de mentira de 250 × 250 casillas: paredes y charcos sueltos (según la semilla) y un lago grande.
function world(seed) {
  const h = (x, y) => { let v = Math.imul(x * 374761393 + y * 668265263 + seed * 982451653, 1274126177); v ^= v >>> 13; return ((v >>> 0) % 1000) / 1000; };
  const tile = (x, y) => {
    const tx = Math.floor(x / TS), ty = Math.floor(y / TS);
    if (Math.abs(x) >= LIM || Math.abs(y) >= LIM) return 1;
    if (Math.hypot(x - 2600, y + 2600) < 1100) return 2;            // lago
    const v = h(tx, ty);
    return v < 0.06 ? 1 : v < 0.1 ? 2 : 0;
  };
  return {
    seed, TS,
    bounds: () => ({ minX: -LIM, minY: -LIM, maxX: LIM, maxY: LIM, x0: -LIM, y0: -LIM, x1: LIM, y1: LIM }),
    isFree: (x, y, r = 12) => [[0, 0], [r, 0], [-r, 0], [0, r], [0, -r]].every(([a, b]) => tile(x + a, y + b) === 0),
    isLiquid: (x, y) => tile(x, y) === 2,
    outside: (x, y, m = 0) => Math.abs(x) > LIM - m || Math.abs(y) > LIM - m, collide() {},
    tile
  };
}

const HW = 425, HH = 240;   // media pantalla de PC en unidades de mundo
function load(seed = 1, coop = { active: false, isHost: false }) {
  const R = rng(seed), M = Object.create(Math);
  M.random = R;
  const sent = [], cam = { x: 0, y: 0 };
  const G = {
    U: { pick: a => a[Math.floor(R() * a.length)], clamp: (v, a, b) => Math.max(a, Math.min(b, v)), dist2: (a, b, c, d) => (a - c) ** 2 + (b - d) ** 2,
         dist: (a, b, c, d) => Math.hypot(a - c, b - d), rand: (a, b) => a + R() * (b - a), norm: (x, y) => { const l = Math.hypot(x, y) || 1; return [x / l, y / l]; } },
    I18n: { f: s => s }, T: s => s,
    Game: { st: { time: 0 }, player: null, everyone: () => [G.Game.player] },
    Coop: Object.assign({ toHost: m => sent.push(m), broadcast: m => sent.push(m), scale: () => 1 }, coop), Rift: {}, Judgment: null,
    Reg: { v1: { buy() {}, vitamin() {}, encounter() {} } },
    Audio: { sfx() {} }, FX: { ring() {}, burst() {}, px() {} },
    Spawner: { say() {}, challenge() {} },
    Projectiles: { clearOrbs() {} },
    Sprites: { preload() {}, Animator: class { constructor(dex) { this.dex = dex; this.dir = 0; } update() {} loop() {} draw() {} }, dirFromAngle: () => 0,
               bodyRadius: () => 14, bodyHeight: () => 30, hovers: () => false, drawShadow() {} },
    EncounterUI: { open() {} }, UI: { isOpen: () => false }, PowerBudget: { VIT: {}, V15: { VIT: {} } }, Fortune: { add() {}, of: () => 0 }, Curse: { level: 0, MAX: 5 },
    World: world(seed),
    Camera: { sees: (x, y, pad = 60) => Math.abs(x - cam.x) < HW + pad && Math.abs(y - cam.y) < HH + pad, toScreen: (x, y) => ({ x: (x - cam.x) * 1.5 + 640, y: (y - cam.y) * 1.5 + 360 }) },
    // events.js
    DEX: Array.from({ length: 40 }, (_, i) => ({ dex: 10 + i, name: 'P' + i, rarity: 1 + (i % 3), leg: false })),
    SPRITE_META: new Proxy({}, { get: () => ({}) }),
    EnemyMgr: { list: [], add(e) { this.list.push(e); }, all() { return this.list; }, bossAlive: () => false, queryCircle: () => [] },
    Enemy: class { constructor(def, x, y) { this.def = def; this.x = x; this.y = y; this.behavior = def.behavior; } },
    Icons: { draw() {} }, Pickups: { drop() {} }
  };
  G.DEX_BY = Object.fromEntries(G.DEX.map(p => [p.dex, p]));
  G.DEX_BY[52] = { name: 'Meowth' }; G.DEX_BY[1000] = { name: 'Gholdengo' };
  const c = { G, Math: M, console, performance: { now: () => 0 }, innerWidth: 1280, innerHeight: 720 };
  vm.createContext(c);
  vm.runInContext(source('js/systems/encounters.js'), c, { filename: 'encounters.js' });
  vm.runInContext(source('js/systems/events.js'), c, { filename: 'events.js' });
  G.Rift.inArena = false; G.Judgment = { active: false };
  return { G, E: G.Encounters, V: G.Events, R, cam, sent };
}
const player = (o = {}) => Object.assign({ x: 0, y: 0, r: 14, spd: 120, dead: false, frozen: false, items: [], moves: [], slots: [] }, o);
/** Empieza una partida: el primer fotograma, en el minuto 0. */
function start(w, pl = player()) {
  w.G.Game.player = pl;
  w.G.Game.st.time = 0;
  w.E.reset(); w.V.reset();
  w.E.update(0.016, pl);
  w.V.update(0.016, [pl], 0);
  return pl;
}
const all = E => E.list.map(e => ({ type: e.type, x: e.x, y: e.y, zone: e.zone || 0 })).concat(E.spots.map(s => ({ type: s.type, x: s.x, y: s.y, zone: 0 })));

test('minuto 0: todos los tipos ya están en el mapa, en su número (también los sitios del perdido y del de las monedas)', () => {
  for (let s = 1; s <= 30; s++) {
    const w = load(s); start(w);
    const n = {};
    for (const p of all(w.E)) n[p.type] = (n[p.type] || 0) + 1;
    assert.deepEqual(n, { ...w.E.COUNT, ...w.E.SPOTS }, 'semilla ' + s);
    assert.ok(w.E.list.every(e => !e.used && !e.done), 'sin usar');
    assert.ok(w.E.spots.every(p => !p.used));
  }
});

test('dentro del mapa, separados, fuera de agua y paredes, lejos del inicio y repartidos por todo el mapa', () => {
  for (let s = 1; s <= 30; s++) {
    const w = load(s); start(w);
    const E = w.E, W = w.G.World, ps = all(E), cells = new Set(), quad = new Set();
    for (const p of ps) {
      const m = 200 + p.zone;
      assert.ok(p.x >= -LIM + m && p.x <= LIM - m && p.y >= -LIM + m && p.y <= LIM - m, `semilla ${s}: ${p.type} dentro (${p.x}, ${p.y})`);
      assert.ok(Math.hypot(p.x, p.y) >= E.HOME_MIN + p.zone, `${p.type} lejos del inicio`);
      assert.ok(W.isFree(p.x, p.y, 40) && !W.isLiquid(p.x, p.y), `${p.type} sin pared ni agua`);
      cells.add(Math.floor((p.x + LIM) / (2 * LIM / E.GRID)) + ',' + Math.floor((p.y + LIM) / (2 * LIM / E.GRID)));
      quad.add((p.x > 0 ? 1 : 0) + (p.y > 0 ? 2 : 0));
    }
    for (let i = 0; i < ps.length; i++) for (let j = i + 1; j < ps.length; j++) {
      const a = ps[i], b = ps[j], d = Math.hypot(a.x - b.x, a.y - b.y);
      assert.ok(d >= Math.max(E.SEP, a.zone + b.zone + 200), `semilla ${s}: ${a.type} y ${b.type} a ${Math.round(d)}`);
    }
    assert.equal(quad.size, 4, 'en las cuatro partes del mapa');
    assert.equal(cells.size, ps.length, 'cada uno en su trozo de la rejilla');
  }
});

test('la misma semilla da los mismos sitios (también al invitado, sin red); otra semilla, otros', () => {
  const pos = w => JSON.stringify([w.E.list.map(e => [e.id, e.type, e.x, e.y]), w.E.spots.map(p => [p.id, p.type, p.x, p.y, p.k])]);
  const a = load(7); start(a);
  const b = load(7, { active: true, isHost: false }); start(b, player({ x: 300, y: -200 }));   // (el invitado empieza a un lado)
  assert.equal(pos(a), pos(b));
  const c = load(8); start(c);
  assert.notEqual(pos(a), pos(c));
  // El anfitrión, además, los dice ('enc' 'a') con los mismos números: al invitado no le cambia nada…
  const h = load(7, { active: true, isHost: true }); start(h);
  const msgs = h.sent.filter(m => m[0] === 'enc' && m[1] === 'a');
  assert.equal(msgs.length, h.E.list.length);
  for (const m of msgs) b.E.onNet(m);
  assert.equal(pos(b), pos(a));
  // …y si alguno no coincidiera, manda el anfitrión (y si llega antes de colocarlos, no se duplica).
  b.E.onNet(['enc', 'a', 1, b.E.list[0].type, 123, 456, 0]);
  assert.deepEqual([b.E.list.find(e => e.id === 1).x, b.E.list.find(e => e.id === 1).y], [123, 456]);
  const g = load(7, { active: true, isHost: false });
  g.G.Game.player = player(); g.E.reset(); g.V.reset();
  for (const m of msgs) g.E.onNet(m);
  g.E.update(0.016, g.G.Game.player);
  assert.equal(pos(g), pos(a));
});

test('se quedan: en 30 minutos no se mueven, no salen más y ninguno se quita por haber muchos', () => {
  const w = load(3), pl = start(w), E = w.E;
  const at = () => JSON.stringify(E.list.map(e => [e.id, e.type, e.x, e.y]).concat(E.spots.map(p => [p.id, p.x, p.y])));
  const before = at(), n = E.list.length;
  E.list.forEach(e => { if (e.type === 'temple') e.used = true; });   // (usados: siguen, apagados)
  for (let t = 0; t < 1800; t += 1) { w.G.Game.st.time = t; pl.x = Math.sin(t / 50) * 3000; E.update(1, pl); }
  assert.equal(at(), before);
  assert.equal(E.list.length, n);
});

test('el reto: su número (y su premio) es el orden en que los empiezas; viaja con «cs»', () => {
  const w = load(5, { active: true, isHost: true }), pl = start(w);
  const rs = w.E.list.filter(e => e.type === 'challenge');
  assert.equal(rs.length, 3);
  w.G.Game.everyone = () => [pl];
  pl.x = rs[2].x; pl.y = rs[2].y;
  w.E.press(rs[2]);
  assert.equal(rs[2].nth, 1, 'el primero que empiezas es el 1.º');
  assert.deepEqual(J(w.sent.at(-1)), ['enc', 'cs', rs[2].id, 1]);
  const g = load(5, { active: true, isHost: false }); start(g);
  g.E.onNet(['enc', 'cs', rs[2].id, 2]);
  assert.equal(g.E.list.find(e => e.id === rs[2].id).nth, 2);
  assert.equal(g.E.challenges, 2);
});

test('Pokémon perdido: espera en su sitio desde el minuto 0; al tocarlo te sigue (uno a la vez) y el sitio se gasta', () => {
  const w = load(11, { active: true, isHost: true }), pl = start(w);
  const ls = w.E.spots.filter(s => s.type === 'lost');
  assert.equal(ls.length, 3);
  assert.equal(w.V.lostAt, null, 'nadie lo ha tocado aún');
  pl.x = ls[0].x; pl.y = ls[0].y;
  w.V.update(0.1, [pl], 5);
  assert.ok(ls[0].used, 'se gasta');
  assert.deepEqual(J(w.sent.at(-1)), ['ev', 'lu', ls[0].id]);
  const L = w.V.lostAt;
  assert.ok(L && L.follow && L.x === ls[0].x, 'te sigue desde su sitio');
  assert.ok(Math.hypot(L.tx - L.x, L.ty - L.y) >= 690, 'su marca, lejos');
  pl.x = ls[1].x; pl.y = ls[1].y;
  w.V.update(0.1, [pl], 6);
  assert.ok(!ls[1].used, 'con uno siguiéndote, el otro espera');
  const g = load(11, { active: true, isHost: false }); start(g);
  g.V.onNet(['ev', 'lu', ls[0].id]);
  assert.ok(g.E.spots.find(s => s.id === ls[0].id).used, 'el invitado lo sabe');
});

test('Pokémon con monedas: dormido en su sitio; al acercarte despierta y huye (una vez); con un jefe vivo, espera', () => {
  const w = load(12, { active: true, isHost: true }), pl = start(w);
  const ts = w.E.spots.filter(s => s.type === 'thief');
  assert.equal(ts.length, 3);
  w.G.EnemyMgr.bossAlive = () => true;
  pl.x = ts[0].x + 100; pl.y = ts[0].y;
  w.V.update(0.1, [pl], 60);
  assert.ok(!ts[0].used && !w.G.EnemyMgr.list.length, 'con un jefe vivo, no');
  w.G.EnemyMgr.bossAlive = () => false;
  w.V.update(0.1, [pl], 61);
  assert.ok(ts[0].used);
  const th = w.G.EnemyMgr.list[0];
  assert.ok(th && th.behavior === 'thief' && th.x === ts[0].x && th.y === ts[0].y, 'sale en su sitio');
  assert.deepEqual(J(w.sent.at(-1)), ['ev', 'tu', ts[0].id]);
  w.V.update(0.1, [pl], 62);
  assert.equal(w.G.EnemyMgr.list.length, 1, 'una vez');
});

test('la horda y la hora dorada siguen por tiempo (no son lugares); jefes y grietas, con su calendario de siempre', () => {
  const ev = source('js/systems/events.js'), rf = source('js/systems/rift.js'), sp = source('js/systems/spawner.js');
  assert.match(ev, /const ids = \['horde', 'gold'\]\.filter/);
  assert.doesNotMatch(ev, /spawnLost|THIEF_FIRST|thiefT/);
  assert.match(rf, /const RIFT_EVERY = 300, RIFT_JIT = 22\.5, RIFT_LATE = 150/);
  assert.match(rf, /else if \(due\(time\)\) \{ if \(open\(sched\[schedI\]\.mark\)\)/);
  assert.match(rf, /G\.Encounters\.near\(x, y, 120\)/, 'la grieta no se abre encima de un encuentro');
  assert.match(sp, /const group = b && t >= b\.at && !G\.Rift\.rift/);
  const en = source('js/systems/encounters.js');
  assert.doesNotMatch(en, /function makePlan|function rollChallenge|plan\.shift|MAX_ALIVE &&/);
});

test('el mapa de la pausa: los sitios que esperan salen al descubrir su zona y se van al usarlos', () => {
  const w = load(4); start(w);
  const G = w.G, seen = new Set();
  G.World.LIM = LIM; G.World.inMap = () => true; G.World.terrainAt = () => 0;
  G.World.specialsInRect = () => []; G.World.specialState = () => '';
  vm.runInContext(source('js/world/explore.js'), vm.createContext({ G, Math, console, document: {}, window: {} }), { filename: 'explore.js' });
  G.Explore.reset();
  assert.equal(G.Explore.places().length, 0, 'sin descubrir, nada');
  const s = w.E.spots[0], e = w.E.list[0];
  G.Explore.update([{ x: s.x, y: s.y }, { x: e.x, y: e.y }]);
  for (const p of G.Explore.places()) seen.add(p.kind + ':' + p.x + ',' + p.y);
  assert.ok(seen.has(s.type + ':' + s.x + ',' + s.y), 'el sitio, al descubrirlo');
  assert.ok(seen.has(e.type + ':' + e.x + ',' + e.y), 'el encuentro, al descubrirlo');
  s.used = true; e.used = true;
  const after = G.Explore.places();
  assert.ok(!after.some(p => p.kind === s.type && p.x === s.x), 'el sitio gastado se va');
  assert.ok(after.some(p => p.kind === e.type && p.x === e.x && p.off), 'el encuentro usado, apagado');
});
