// Los encuentros salen de verdad en una partida normal (28-11-2026, el dueño: «los templos, santuarios y más cosas como la
// tienda y el cambiamovimientos no me han salido nunca, parece que no existen»).
// (1.5, bloque C, 03-12-2026) El dueño: «quiero que todos los encuentros ... sean aleatorios en el mapa para que yo tenga que
// buscarlos pero que sea facil de encontrar»; eligió «zona fija del inicio». Ya no salen delante ni se recolocan: en cualquier
// minuto, en un sitio al azar de la zona (G.World.bounds() si el mapa tiene límites; si no, MAP_R alrededor del inicio).
// Aquí: partidas de 31 min de una persona que busca (va de un sitio a otro de la zona y, si ve uno o su columna de luz, va a él),
// con una pantalla de PC; el reto, al azar y con suerte; y la zona con y sin límites.
// node --test tests/encuentros-salen.test.cjs
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const root = path.join(__dirname, '..');
const source = f => fs.readFileSync(path.join(root, f), 'utf8');

/** Azar con semilla (mulberry32): la misma partida cada vez. */
function rng(seed) {
  let a = seed >>> 0;
  return () => { a = (a + 0x6D2B79F5) >>> 0; let t = a; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
}

// Lo que se ve en PC (1280×720 con el zoom del juego: unidades de mundo, medido en la partida: outerRadius 529).
const HW = 425, HH = 240, VIEW = Math.hypot(HW * 2, HH * 2) / 2 + 40;

function load(seed, coop = { active: false, isHost: false }) {
  const R = rng(seed), M = Object.create(Math);
  M.random = R;
  const sent = [];
  const cam = { x: 0, y: 0 };
  const G = {
    U: { pick: a => a[Math.floor(R() * a.length)], clamp: (v, a, b) => Math.max(a, Math.min(b, v)), dist2: (a, b, c, d) => (a - c) ** 2 + (b - d) ** 2, rand: (a, b) => a + R() * (b - a) },
    I18n: { f: s => s }, T: s => s,
    Game: { st: { time: 0 }, player: null, everyone: () => [G.Game.player] },
    Coop: Object.assign({ toHost: m => sent.push(m), broadcast: m => sent.push(m) }, coop), Rift: {}, Judgment: null,
    Reg: { v1: { buy() {}, vitamin() {}, encounter() {} } },
    Audio: { sfx() {} }, FX: { ring() {}, burst() {}, px() {} },
    Spawner: { say() {}, challenge() {} },
    Projectiles: { clearOrbs() {} },
    Sprites: { preload() {}, Animator: class { constructor() { this.dir = 0; } update() {} loop() {} }, dirFromAngle: () => 0 },
    EncounterUI: { open() {} }, PowerBudget: { VIT: {}, V15: { VIT: {} } }, Fortune: { add() {}, of: () => 0 }, Curse: { level: 0, MAX: 5 },
    World: { isFree: () => true, isLiquid: () => false },
    Camera: {
      outerRadius: () => VIEW, sees: (x, y, pad = 60) => Math.abs(x - cam.x) < HW + pad && Math.abs(y - cam.y) < HH + pad,
      toScreen: (x, y) => ({ x: (x - cam.x) * 640 / HW + 640, y: (y - cam.y) * 360 / HH + 360 })
    }
  };
  const c = { G, Math: M, console, performance: { now: () => 0 }, innerWidth: 1280, innerHeight: 720 };
  vm.createContext(c);
  vm.runInContext(source('js/systems/encounters.js'), c, { filename: 'encounters.js' });
  return { G, E: G.Encounters, R, cam, sent };
}

/**
 * (1.5, bloque C) Una partida de `min` minutos de una persona que BUSCA (el dueño: «tenga que dar vueltas para encontrarlos»):
 * va hacia un punto al azar de la zona y lo cambia cada pocos segundos; si ve un encuentro sin usar o su columna de luz
 * (asoma desde abajo de la pantalla, bloque D), va a él y lo usa. Devuelve lo planeado, lo visto y lo usado.
 */
function play(seed, min = 31) {
  const { G, E, R, cam } = load(seed);
  const pl = G.Game.player = { x: 0, y: 0, dead: false, frozen: false, moveAngle: 0, walking: true, items: [], moves: [], slots: [] };
  E.reset();
  const planned = E.plan.map(p => p.type);
  const seen = new Set(), shown = [], used = [];
  let goal = null, turn = 0;
  const dt = 0.1;
  for (let t = 0; t < min * 60; t += dt) {
    G.Game.st.time = t;
    const vis = E.list.filter(e => !e.used && !e.done && Math.abs(e.x - pl.x) < HW + 60 && e.y - pl.y > -HH - 60 && e.y - pl.y < HH + E.COL_H / 2);
    if (vis.length) goal = vis[0];
    else if ((turn -= dt) <= 0 || !goal || goal.enc) { turn = 4 + R() * 4; const a = R() * 6.2832, d = E.MAP_R * Math.sqrt(R()); goal = { x: Math.cos(a) * d, y: Math.sin(a) * d }; }   // (empieza en 0,0: el centro de la zona)
    const dx = goal.x - pl.x, dy = goal.y - pl.y, l = Math.hypot(dx, dy);
    if (l > 30) { pl.moveAngle = Math.atan2(dy, dx); pl.x += dx / l * 120 * dt; pl.y += dy / l * 120 * dt; }
    else if (goal.enc && !goal.used) { goal.used = true; used.push(goal.type); goal = null; }
    cam.x = pl.x; cam.y = pl.y;
    E.update(dt, pl);
    for (const e of E.list) {
      const z = (e.zone || 0) * 0.5;
      if (seen.has(e.id) || Math.abs(e.x - pl.x) > HW + z || Math.abs(e.y - pl.y) > HH + z) continue;
      seen.add(e.id); shown.push(e.type);
    }
  }
  return { planned, shown, used, left: E.plan.length, placed: E.list.length, challenges: E.challenges };
}

test('buscando por la zona se encuentran la gran mayoría (al menos el 75 %), de todos los tipos', () => {
  let want = 0, got = 0; const types = new Set();
  for (let s = 1; s <= 8; s++) {
    const r = play(s);
    assert.equal(r.left, 0, 'semilla ' + s + ': se colocan todos');
    want += r.planned.length + r.challenges; got += r.shown.length;
    r.shown.forEach(t => types.add(t));
  }
  assert.ok(got / want >= 0.75, `encontrados ${got} de ${want}`);
  for (const t of ['temple', 'shop', 'challenge', 'egg', 'curse']) assert.ok(types.has(t), t);
});

test('salen en cualquier sitio de la zona (alrededor del inicio, todas las direcciones), nunca en la pantalla de nadie', () => {
  const { G, E } = load(3);
  const pl = G.Game.player = { x: 0, y: 0, dead: false, moveAngle: 0, walking: true };
  E.reset(); E.update(0.1, pl);
  assert.deepEqual({ ...E.home }, { x: 0, y: 0 });
  const quad = new Set();
  for (const type of ['shop', 'temple', 'challenge', 'curse', 'smeargle']) {
    for (let i = 0; i < 40; i++) {
      const e = E.debugSpot(type);
      assert.ok(e, type);
      const d = Math.hypot(e[0], e[1]), z = E.TYPES[type].zone || 0;
      assert.ok(d >= VIEW + z, type + ': fuera de la vista (' + Math.round(d) + ')');
      assert.ok(d <= E.MAP_R, type + ': dentro de la zona (' + Math.round(d) + ')');
      quad.add((e[0] > 0 ? 1 : 0) + (e[1] > 0 ? 2 : 0));
    }
  }
  assert.equal(quad.size, 4, 'no sólo delante');
  // Se quedan donde salen (ya no se recolocan aunque te vayas).
  E.plan.length = 0; E.plan.push({ t: 0, type: 'shop' });
  E.update(0.1, pl);
  const k = E.list[0], x = k.x;
  for (let t = 0; t < 120; t += 0.5) { G.Game.st.time = t; pl.x -= 100; E.update(0.5, pl); }
  assert.equal(k.x, x, 'no se mueve');
});

test('con un mapa con límites (G.World.bounds), por todo el mapa y sin caer en el borde', () => {
  const { G, E } = load(4);
  const B = { x0: -6000, y0: -4000, x1: 6000, y1: 4000 };
  G.World.bounds = () => B;
  const pl = G.Game.player = { x: 0, y: 0, dead: false };
  E.reset(); E.update(0.1, pl);
  let far = 0;
  for (let i = 0; i < 400; i++) {
    const [x, y] = E.randomPoint(Math.random, E.ZONE_R);
    assert.ok(x >= B.x0 + E.ZONE_R && x <= B.x1 - E.ZONE_R && y >= B.y0 + E.ZONE_R && y <= B.y1 - E.ZONE_R, x + ',' + y);
    if (Math.hypot(x, y) > E.MAP_R) far++;
  }
  assert.ok(far > 100, 'por todo el mapa, no sólo cerca del inicio: ' + far);
  G.World.bounds = () => null;
  const [x, y] = E.randomPoint(Math.random, 0);
  assert.ok(Math.hypot(x, y) <= E.MAP_R, 'sin límites: el círculo del inicio');
});

test('el reto: al azar en cualquier minuto, más con suerte, como mucho 3 y uno esperando a la vez; numerados (1.º, 2.º, 3.º)', () => {
  const per = luck => {
    let n = 0, at3 = 0; const N = 300;
    for (let s = 1; s <= N; s++) {
      const { G, E } = load(100 + s);
      G.Fortune.of = () => luck;
      const pl = G.Game.player = { x: 0, y: 0, dead: false };
      E.reset(); E.plan.length = 0;
      for (let t = 0; t < 1800; t += 1) {
        G.Game.st.time = t; E.update(1, pl);
        for (const e of E.list) if (e.type === 'challenge' && !e.used) { e.used = true; e.done = true; }   // (lo juega en seguida)
      }
      const c = E.list.filter(e => e.type === 'challenge');
      assert.ok(c.length <= 3);
      assert.deepEqual(c.map(e => e.nth), c.map((_, i) => i + 1));
      n += c.length; if (c.length === 3) at3++;
    }
    return n / N;
  };
  const a = per(0), b = per(0.6);
  assert.ok(a > 1.3 && a < 2.1, 'sin suerte ' + a);
  assert.ok(b > a + 0.3, 'con suerte, más: ' + b);
  // Uno esperando a la vez: sin usarlo, no sale otro.
  const { G, E } = load(9); G.Fortune.of = () => 1;
  const pl = G.Game.player = { x: 0, y: 0, dead: false };
  E.reset(); E.plan.length = 0;
  for (let t = 0; t < 1800; t += 1) { G.Game.st.time = t; E.update(1, pl); }
  assert.equal(E.list.filter(e => e.type === 'challenge').length, 1);
});

test('en grupo el anfitrión dice dónde y qué reto es (enc a, con su número)', () => {
  const { G, E, sent } = load(5, { active: true, isHost: true });
  G.Fortune.of = () => 1;
  const pl = G.Game.player = { x: 0, y: 0, dead: false };
  E.reset(); E.plan.length = 0;
  // (Bloque L: 1800 s, no 600: con más encuentros en el plan el azar sembrado es otro y el reto puede tardar más.)
  for (let t = 0; t < 1800 && !E.list.length; t += 1) { G.Game.st.time = t; E.update(1, pl); }
  const e = E.list[0];
  assert.ok(e && e.type === 'challenge' && e.nth === 1);
  assert.ok(sent.some(m => m[0] === 'enc' && m[1] === 'a' && m[2] === e.id && m[6] === 1));
  const g = load(6, { active: true, isHost: false });
  g.G.Game.player = { x: 0, y: 0 }; g.E.reset();
  g.E.onNet(['enc', 'a', 4, 'challenge', 900, 0, 2]);
  assert.equal(g.E.list[0].nth, 2);
});
