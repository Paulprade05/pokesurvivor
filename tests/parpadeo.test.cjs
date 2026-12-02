// Parpadeo en 3D (1.5, bloque A, 02-12-2026; el dueño: «a veces desaparecen y aparecen sin parar», sólo con Arceus y la escolta).
// En Alta/Ultra todo lo de pie se coloca con su x y su y (game.js, place: setTransform con la escala del sitio). Lo que llegaba
// sin x daba NaN, setTransform no hacía nada y se dibujaba con la colocación de lo anterior: encogido, fuera de sitio o sin verse.
// Ya pasó con la llegada de los legendarios (rift.js, 25-11-2026). Aquí: Arceus (judgment.js), el Pokémon perdido y su marca
// (events.js) y el portal de la grieta (rift.js) deben dar x e y numéricas.
// node --test tests/parpadeo.test.cjs
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const root = path.join(__dirname, '..');
const source = f => fs.readFileSync(path.join(root, f), 'utf8');

// Un objeto que acepta cualquier llamada o propiedad (lo que el módulo usa y aquí no importa).
function stub() {
  const f = function () {};
  return new Proxy(f, { get(t, k) { if (k in t) return t[k]; if (typeof k === 'symbol') return undefined; return (t[k] = stub()); }, apply() {} });
}
function makeG(own) {
  const base = Object.assign({
    U: { pick: a => a[0], clamp: (v, a, b) => Math.max(a, Math.min(b, v)), rand: (a, b) => (a + b) / 2, dist2: (a, b, c, d) => (a - c) ** 2 + (b - d) ** 2 },
    Sprites: { Animator: class { constructor(dex) { this.dex = dex; this.dir = 0; } play() {} draw() {} update() {} }, bodyRadius: () => 20, bodyHeight: () => 40, preload() {}, hovers: () => false },
    Coop: { active: false, isHost: false, broadcast() {} },
    World: { TS: 48, isFree: () => true, setArena() {}, setBiome() {} },
    Game: { player: { x: 0, y: 0 }, everyone: () => [{ x: 0, y: 0 }], st: { time: 600 } },
    DEX: [{ dex: 25, rarity: 1 }, { dex: 144, rarity: 5, leg: true }], DEX_BY: { 25: { name: 'Pikachu' } }, SPRITE_META: { 25: {}, 144: {}, 493: {} },
    DB: { save: { stats: { judged: 1 } } }
  }, own);
  return new Proxy(base, { get(t, k) { if (!(k in t)) t[k] = stub(); return t[k]; } });
}
const run = (G, f) => vm.runInContext(source(f), vm.createContext({ G, console, Math, performance: { now: () => 0 } }), { filename: f });
function hasPos(d, what) {
  assert.ok(d, what + ': no se entrega');
  assert.ok(Number.isFinite(d.x), what + ': sin x (' + d.x + ')');
  assert.ok(Number.isFinite(d.y), what + ': sin y (' + d.y + ')');
}

test('Arceus se entrega con su x (si no, en 3D sale con la colocación de lo anterior)', () => {
  const G = makeG({ Rift: { traveling: false, presenting: false, reset() {} } });
  run(G, 'js/systems/judgment.js');
  G.Judgment.debugStart();
  G.Judgment.skip();                         // se salta la animación: ya está en la arena
  hasPos(G.Judgment.drawable(), 'Arceus');
});

test('el Pokémon perdido que escoltas y su marca de llegada se entregan con su x', () => {
  const G = makeG({ Rift: { inArena: false } });
  run(G, 'js/systems/events.js');
  G.Events.onNet(['ev', 'lp', 25, 300, 200, 100, 1, 900, 700, 0, 1]);
  const list = G.Events.drawables();
  assert.equal(list.length, 2);
  list.forEach((d, i) => hasPos(d, i ? 'Pokémon perdido' : 'marca de llegada'));
  // La marca, en su sitio de verdad (antes y - 4000: en 3D, 4000 más arriba y fuera de la pantalla) y ordenada debajo de todo.
  assert.deepEqual([list[0].x, list[0].y, list[0].flat], [900, 700, true]);
  assert.equal((source('js/game.js').match(/items\.push\(\{ y: d\.flat \? d\.y - 4000 : d\.y, ent: d \}\)/g) || []).length, 2);
});

test('el portal de la grieta se entrega con su x', () => {
  const G = makeG({});
  run(G, 'js/systems/rift.js');
  G.Rift.reset();
  G.Rift.debugOpen();
  hasPos(G.Rift.drawable(), 'grieta');
});

test('game.js: en 3D todo lo de pie va por place(), que necesita x', () => {
  const g = source('js/game.js');
  assert.match(g, /const fx = o\.wallrow \? cx : o\.x/);
});
