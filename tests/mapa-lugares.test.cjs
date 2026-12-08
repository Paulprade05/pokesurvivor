// 1.5, bloque L (04-12-2026): lugares de interés en el mapa de la pausa (world/explore.js places, world.js specialsInRect)
// y mapa de 250 × 250. world.js y explore.js de verdad en vm, con un tiles.js de juguete y encuentros, grieta, perdido y
// enemigos de mentira.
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
const SPECIAL = ['altar', 'spring', 'chest', 'bigchest'];
const plain = o => JSON.parse(JSON.stringify(o));     // (los objetos del vm son de otro reino)

test('bloque L: specialsInRect gives the towers, springs and chests exactly where the chunks put them (same seed, same places)', () => {
  const G = load(77), W = G.World;
  const got = W.specialsInRect(-1500, -1500, 1500, 1500);
  assert.ok(got.length >= 4, 'hay ' + got.length);
  for (const s of got) {
    assert.ok(SPECIAL.includes(s.type), s.type);
    assert.equal(s.x, s.tx * 48 + 24);
    assert.equal(s.y, s.ty * 48 + 44);
    // El chunk (al crearse) lo tiene en el mismo sitio.
    const near = W.specialsNear(s.x, s.y, 4).filter(p => p.tx === s.tx && p.ty === s.ty);
    assert.equal(near.length, 1, `${s.type} ${s.tx},${s.ty}`);
    assert.equal(near[0].type, s.type);
  }
  // Las mismas en otra partida con la misma semilla (en grupo, todos igual) y nada fuera del mapa.
  assert.deepEqual(plain(load(77).World.specialsInRect(-1500, -1500, 1500, 1500)), plain(got));
  assert.equal(W.specialsInRect(7000, 7000, 9000, 9000).length, 0);
  for (const s of W.specialsInRect(5000, -6000, 6500, 6000)) assert.ok(s.tx < W.HALF && s.x < W.LIM, 'dentro: ' + s.tx);
});

test('bloque L: specialState — opened chest «gone», used tower «off», unused ""; it never creates chunks', () => {
  const G = load(4242), W = G.World;
  const all = W.specialsInRect(-2500, -2500, 2500, 2500);
  const altar = all.find(s => s.type === 'altar');
  const chest = all.find(s => (s.type === 'chest' || s.type === 'bigchest') && Math.hypot(s.x - altar.x, s.y - altar.y) > 2000);
  assert.ok(chest && altar);
  assert.equal(W.specialState(altar), '', 'sin chunk: por usar');
  const prop = W.specialsNear(altar.x, altar.y, 4).find(p => p.tx === altar.tx);
  prop.used = true;
  assert.equal(W.specialState(altar), 'off');
  // Abierto (en grupo llega por la red: breakAt; con su chunk sin crear, sólo se apunta).
  assert.equal(W.specialState(chest), '');
  W.breakAt(chest.tx, chest.ty);
  assert.equal(W.specialState(chest), 'gone');
});

test('bloque L: exploring fills the places only around the players (never the whole map) and places() lists only discovered ones', () => {
  const G = load(5), W = G.World, X = G.Explore;
  let calls = 0;
  const sir = W.specialsInRect;
  W.specialsInRect = (...a) => { calls++; return sir(...a); };
  assert.equal(X.places().length, 0);
  const pl = { x: 0, y: 0 };
  for (let x = 0; x <= 3000; x += 40) { pl.x = x; X.update([pl]); }
  // Una llamada por celda nueva (no por fotograma), cada una con un rectángulo pequeño.
  assert.ok(calls > 20 && calls < 40, 'llamadas ' + calls);
  W.specialsInRect = sir;
  const list = X.places();
  assert.ok(list.length > 0, 'algo por el camino');
  for (const p of list) {
    assert.ok(SPECIAL.includes(p.kind), p.kind);
    assert.ok(X.explored(p.x, p.y), 'descubierto');
    assert.equal(p.off, false);
  }
  // Los del mapa que no se han descubierto no salen.
  const far = W.specialsInRect(-6000, -6000, -3000, -3000);
  assert.ok(far.length > 5);
  assert.ok(!list.some(p => far.some(f => f.x === p.x && f.y === p.y)));
  X.reset();
  assert.equal(X.places().length, 0);
});

test('bloque L: encounters, thieves, rift and the lost Pokémon on the map; used ones dimmed, gone ones removed', () => {
  const G = load(9), X = G.Explore;
  X.update([{ x: 0, y: 0 }]);
  const enc = [
    { type: 'temple', x: 100, y: 0, used: true }, { type: 'shop', x: -100, y: 50 }, { type: 'curse', x: 0, y: 200, done: true },
    { type: 'egg', x: 3000, y: 3000 }      // en la niebla: no sale
  ];
  G.Encounters = { list: enc, TYPES: { temple: { col: '#ffd23f' }, shop: {}, curse: { col: '#b56cff' }, egg: {} }, MARK: { shop: { col: '#ffc23a', ico: 'shop' } } };
  G.EnemyMgr = { all: () => [{ behavior: 'thief', x: 60, y: 60 }, { behavior: 'thief', x: 4000, y: 0 }, { behavior: 'chase', x: 10, y: 10 }, { behavior: 'thief', x: 30, y: 0, dead: true }] };
  G.Rift = { rift: { x: 5000, y: -5000, ttl: 30 } };               // anunciada: sale aunque esté en la niebla
  G.Events = { lostAt: { dex: 25, x: 80, y: 0, tx: 900, ty: 0, follow: false } };
  const P = plain(X.places()), by = k => P.filter(p => p.kind === k);
  assert.deepEqual(by('temple').map(p => p.off), [true]);
  assert.deepEqual(by('shop').map(p => p.off), [false]);
  assert.deepEqual(by('curse').map(p => p.off), [true]);
  assert.equal(by('egg').length, 0);
  assert.deepEqual(by('thief').map(p => [p.x, p.y]), [[60, 60]]);
  assert.deepEqual(by('rift').map(p => [p.x, p.y]), [[5000, -5000]]);
  assert.deepEqual(by('lost').map(p => [p.x, p.y]), [[80, 0]]);
  assert.deepEqual(by('goal').map(p => [p.x, p.y]), [[900, 0]]);
  // Los colores: el de su marca o su zona (bloque D), si no el de PLACE.
  assert.equal(X.colorOf('shop'), '#ffc23a');
  assert.equal(X.colorOf('curse'), '#b56cff');
  assert.equal(X.colorOf('rift'), X.PLACE.rift.col);
  // Se cierra la grieta, se va Kecleon, se rescata al perdido: fuera del mapa.
  G.Rift.rift = null; enc.splice(1, 1); G.Events.lostAt = null;
  const Q = X.places();
  for (const k of ['rift', 'shop', 'lost', 'goal']) assert.ok(!Q.some(p => p.kind === k), k);
  // La grieta en su arena (lejos del mapa) no sale.
  G.Rift.rift = { x: 5000 * 48, y: 6000 * 48 };
  assert.ok(!X.places().some(p => p.kind === 'rift'));
});

test('bloque L: every encounter type has its place; every icon exists in G.Icons; names translated', () => {
  const G = load(), X = G.Explore;
  const enc = source('js/systems/encounters.js'), types = [...enc.match(/const TYPES = \{([\s\S]*?)\n  \};/)[1].matchAll(/^\s+(\w+):\s+\{/gm)].map(m => m[1]);
  assert.ok(types.length >= 7);
  for (const t of types) assert.ok(X.PLACE[t], 'falta ' + t);
  for (const k of [...SPECIAL, 'rift', 'lost', 'goal', 'thief']) assert.ok(X.PLACE[k], 'falta ' + k);
  const ico = source('js/ui/icons.js');
  for (const k in X.PLACE) {
    const n = X.PLACE[k].ico;
    if (n.startsWith('type:')) continue;
    assert.ok(new RegExp(`(^|[\\s{,'])'?${n.replace(/-/g, '\\-')}'?:\\s`, 'm').test(ico) || ico.includes(`'${n}'`), 'icono ' + n);
  }
  assert.match(ico, /rift: '<ellipse/);
  const en = {};
  vm.runInContext(source('js/data/lang-en.js'), vm.createContext({ G: { I18n: { add: o => Object.assign(en, o) } } }));
  for (const k in X.PLACE) assert.ok(en[X.PLACE[k].name], 'inglés: ' + X.PLACE[k].name);
  assert.ok(en['Usado o abierto']);
});

test('bloque L: the pause legend comes from G.Explore.places; places() is only called when drawing (pause open), never per frame', () => {
  const ui = source('js/ui/run-ui.js');
  assert.match(ui, /const list = X\.places\(\), kinds = new Set\(list\.map\(p => p\.kind\)\);/);
  assert.match(ui, /Object\.keys\(X\.PLACE\)\.filter\(k => kinds\.has\(k\)\)/);
  assert.match(ui, /'Usado o abierto'/);
  // Nadie más llama a places(): ni game.js ni el bucle.
  for (const f of ['js/game.js', 'js/ui/hud.js', 'js/systems/encounters.js']) assert.doesNotMatch(source(f), /Explore\.places/);
  const ex = source('js/world/explore.js');
  // (Bloque V) drawView: la lista que le dé el mapa grande (cada 330 ms) o places() al dibujar.
  assert.match(ex, /const z0 = o\.icon \|\| 18, list = o\.list \|\| places\(\), hits = \[\];/);
  assert.doesNotMatch(ex.slice(ex.indexOf('function update('), ex.indexOf('function explored(')), /places\(\)/);
  assert.match(source('js/systems/events.js'), /get lostAt\(\) \{ return lost && \{ dex: lost\.dex, x: lost\.x, y: lost\.y, tx: lost\.tx, ty: lost\.ty/);
  assert.match(source('css/style.css'), /\.pzm-key li\.off \{ color: var\(--muted\); \}/);
});
