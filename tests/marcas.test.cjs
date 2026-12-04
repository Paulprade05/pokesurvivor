// 1.5, bloque D (02-12-2026): marca al verlos y decoración de los Pokémon de encuentro. El dueño juega en Ultra y le costaba
// distinguir a los Pokémon con los que se puede hablar; decidió la Propuesta 1.5 §1 tal cual, más Porygon:
//  - marca: mientras está en tu pantalla, un aro en el suelo y un bocadillo con icono y palabra (se va al usarlo);
//  - decoración: nidos (Chansey), carro (Kecleon), suelo pintado (Smeargle) y terminal (Porygon), en pixel art y en 3D;
//  - todos los encuentros sin usar, con una columna de luz para verlos de lejos (sin flechas).
// node --test tests/marcas.test.cjs
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const { pathToFileURL } = require('node:url');
const root = path.join(__dirname, '..');
const source = f => fs.readFileSync(path.join(root, f), 'utf8');

function load(o = {}) {
  const G = {
    U: { pick: a => a[0], clamp: (v, a, b) => Math.max(a, Math.min(b, v)), dist2: (a, b, c, d) => (a - c) ** 2 + (b - d) ** 2, rand: (a, b) => (a + b) / 2 },
    I18n: { f: s => s }, T: s => s,
    Game: { st: { time: 600 }, player: null, everyone: () => [] },
    Coop: { active: false, isHost: false, toHost() {}, broadcast() {} }, Rift: {}, Judgment: null,
    Reg: { v1: { buy() {}, vitamin() {}, encounter() {} } },
    Audio: { sfx() {} }, FX: { ring() {}, burst() {}, px() {} }, Spawner: { say() {}, challenge() {} },
    Projectiles: { clearOrbs() {} }, Sprites: { preload() {}, Animator: function () { this.update = () => {}; this.loop = () => {}; }, dirFromAngle: () => 0 },
    EncounterUI: { open() {} }, Fortune: { add() {}, of: () => 0 }, Companion: { rollEgg: () => ({ dex: 4, r: 1 }) }, PowerBudget: { VIT: {}, V15: { VIT: {} } },
    Camera: { toScreen: o.screen || (() => ({ x: -9999, y: -9999 })), sees: () => true },
    World: o.world
  };
  const c = { G, Math, console, performance: { now: () => 0 }, innerWidth: 1280, innerHeight: 720, Image: function () { this.complete = false; },
    document: { createElement: () => ({ width: 1, height: 1, getContext: () => new Proxy({}, { get: () => () => ({ addColorStop() {} }) }) }) } };
  vm.createContext(c);
  vm.runInContext(source('js/systems/encounters.js'), c, { filename: 'encounters.js' });
  return { G, E: G.Encounters };
}
const player = () => ({ x: 0, y: 0, dead: false, frozen: false, bodyH: 30, items: [], moves: [], slots: [] });

test('decoración: nidos alrededor de Chansey, carro de Kecleon, terminal de Porygon y pintura (del suelo) de Smeargle', () => {
  const { E, G } = load();
  G.Game.player = player();
  const egg = E.debugPlace('egg', 0), shop = E.debugPlace('shop', 2000), pc = E.debugPlace('machine', 4000), sm = E.debugPlace('smeargle', 6000);
  assert.equal(egg.decor.length, 4);
  for (const d of egg.decor) {
    assert.equal(d.art, 'nest'); assert.equal(d.k3, 'nest'); assert.equal(d.flat, false);
    const r = Math.hypot(d.x - egg.x, (d.y - egg.y) / 0.62);
    assert.ok(r > 55 && r < 80, 'alrededor: ' + r.toFixed(0));
  }
  assert.deepEqual([...shop.decor.map(d => d.k3)], ['cart']);
  assert.ok(shop.decor[0].y < shop.y, 'el carro detrás: Kecleon delante');
  assert.deepEqual([...pc.decor.map(d => d.k3)], ['terminal']);
  assert.ok(sm.decor.length >= 6 && sm.decor.every(d => d.flat && /^paint[0-3]$/.test(d.art) && !d.k3), 'pintura en el suelo, sin 3D');
  for (const t of ['temple', 'challenge', 'curse']) assert.equal(E.debugPlace(t, 9000 + t.length * 900).decor, undefined, t + ': sin decoración');
  // Siempre la misma para el mismo sitio (en grupo todos la ven igual sin mandar nada) y sigue al recolocarlo.
  assert.deepEqual(JSON.stringify(E.decorOf(egg)), JSON.stringify(egg.decor));
  E.debugMove(egg, egg.x + 500, egg.y + 300);
  assert.ok(egg.decor.every(d => Math.abs(d.x - egg.x) < 90 && Math.abs(d.y - egg.y) < 90), 'se mueve con él');
});

test('decoración: nada en pared ni en agua', () => {
  const world = { isFree: (x, y) => x < 1030, isLiquid: () => false };
  const { E, G } = load({ world });
  G.Game.player = player();
  const egg = E.debugPlace('egg', 1000);
  assert.ok(egg.decor.length < 4 && egg.decor.every(d => d.x < 1030), 'sin los nidos de la pared');
  const shop = E.debugPlace('shop', 1000);
  assert.equal(shop.decor.length, 0, 'el carro caería en la pared');
});

test('marca: sólo los Pokémon sin usar que están en tu pantalla, con su color, palabra e icono; no los templos', () => {
  let on = true;
  const { E, G } = load({ screen: () => on ? { x: 300, y: 300 } : { x: -9999, y: -9999 } });
  G.Game.player = player();
  const shop = E.debugPlace('shop', 0), egg = E.debugPlace('egg', 900); E.debugPlace('temple', 1800);
  let m = E.marks();
  assert.deepEqual([...m.map(x => x.word)].sort(), ['Huevo', 'Tienda']);
  assert.ok(m.every(x => /^#[0-9a-f]{6}$/i.test(x.col) && x.ico && x.y < x.e.y), 'color, icono y encima de la cabeza');
  assert.deepEqual([...Object.keys(E.MARK)].sort(), ['egg', 'machine', 'shop', 'smeargle'], 'también Porygon');
  assert.equal(new Set(Object.values(E.MARK).map(x => x.col)).size, 4, 'un color por encuentro');
  shop.used = true;
  assert.deepEqual([...E.marks().map(x => x.e)], [egg], 'al usarlo se va');
  on = false;
  assert.equal(E.marks().length, 0, 'fuera de la pantalla, nada (sin flechas)');
});

test('dibujo: decoración por Y, columna de luz en los encuentros sin usar (también templos), aro y pintura en el suelo; 3D', () => {
  const { E, G } = load();
  G.Game.player = player();
  const egg = E.debugPlace('egg', 0), sm = E.debugPlace('smeargle', 900), tp = E.debugPlace('temple', 2000), cu = E.debugPlace('curse', 3000);
  cu.used = true;
  const d = E.drawables();
  const n = egg.decor.length + tp.ring.length + cu.ring.length + 4 /* los cuatro */ + 3 /* columnas: Chansey, Smeargle, templo */;
  assert.equal(d.length, n);
  assert.ok(d.every(x => Number.isFinite(x.x) && Number.isFinite(x.y)));
  const drawn = [];
  const ctx = new Proxy({}, { get: (o, k) => k === 'drawImage' ? im => drawn.push(im) : k in o ? o[k] : () => {}, set: (o, k, v) => { o[k] = v; return true; } });
  E.drawGround(ctx);
  assert.equal(drawn.length, 2, 'el aro de Chansey y el de Smeargle (una imagen cada uno; la pintura aún sin cargar)');
  assert.ok(drawn[0] !== drawn[1], 'cada uno de su color');
  E.drawGround(ctx);
  assert.equal(drawn[2], drawn[0], 'el aro se pinta una vez y se reusa');
  const m = E.models(), dec = m.filter(x => /d\d+$/.test(x.id));
  assert.deepEqual([...dec.map(x => x.key)], [...egg.decor.map(() => 'nest')], 'los nidos en 3D; la pintura no');
  assert.ok(dec.every(x => x.id.startsWith('e' + egg.id + 'd')), 'ids de texto propios');
  assert.ok(E.keys3d().includes('nest'));
  assert.ok(E.COL_H >= 400, 'alta: asoma desde fuera de la pantalla');
});

test('3D: nido, carro y terminal se hacen con sus atributos y medidas; la pantalla del terminal brilla', async () => {
  const THREE = await import(pathToFileURL(path.join(root, 'js/vendor/three/three.module.min.js')).href);
  const g2 = { fillRect() {}, drawImage() {}, getContext() { return this; } };
  const B = { trunk: ['#5b3a22', '#87582f'], leaf: ['#1d5a2c', '#2e7d36'], rock: ['#7a818b', '#a1a8b2'], grass: ['#1f7434'], ground: 'grass', prop: 'tree' };
  const G = { U: { freeCanvas() {} }, Tileset: { pal: () => null }, Tiles: { BIOMES: [B] } };
  const ctx = vm.createContext({ G, Math, document: { createElement: () => ({ width: 1, height: 1, getContext: () => g2 }) } });
  vm.runInContext(source('js/world/props3d.js'), ctx, { filename: 'props3d.js' });
  G.Props3D.init(THREE, false, () => new THREE.Texture(), { time: { value: 0 } });
  for (const k of ['nest', 'cart', 'terminal']) {
    const o = G.Props3D.geo(0, k);
    assert.ok(o && o.g && o.hg, k);
    for (const a of ['position', 'normal', 'uv', 'color', 'flex', 'glow']) assert.ok(o.g.attributes[a], k + ': ' + a);
    assert.ok(o.g.attributes.position.array.every(Number.isFinite), k);
    const bb = o.g.boundingBox;
    assert.ok(bb.min.z > -4 && bb.max.z <= o.h + 2 && bb.max.z > o.h * 0.75, k + ': de su alto (' + bb.max.z.toFixed(1) + ' / ' + o.h + ')');
    assert.ok(Math.max(-bb.min.x, bb.max.x) < o.w * 1.25 + 4, k + ': de su ancho (' + bb.max.x.toFixed(1) + ')');
  }
  assert.ok(G.Props3D.geo(0, 'terminal').g.attributes.glow.array.some(v => v > 1), 'la pantalla y las luces brillan');
  G.Props3D.free(false);
});

test('arte y textos: pixel art de pxl (nido, carro, terminal, 4 manchas), bocadillo en el HUD, palabras en inglés', () => {
  const size = f => { const b = fs.readFileSync(path.join(root, 'assets/pxl', f + '.png')); return [b.readUInt32BE(16), b.readUInt32BE(20)]; };
  assert.ok(size('cart')[0] >= 40 && size('cart')[1] >= 36, 'carro ' + size('cart'));
  assert.ok(size('terminal')[1] >= 30, 'terminal ' + size('terminal'));
  assert.ok(size('nest')[0] >= 20, 'nido ' + size('nest'));
  for (let i = 0; i < 4; i++) assert.ok(size('paint' + i)[0] >= 16, 'paint' + i);
  const px = source('tools/pxl/marcas.px.js');
  for (const f of ['nest', 'cart', 'terminal']) assert.match(px, new RegExp('sprite\\("' + f + '"'), f + ' en su fuente pxl');
  const hud = source('js/ui/hud.js');
  assert.match(hud, /function drawMarks\(ctx, near\)/);
  assert.match(hud, /G\.Encounters\.marks\(\)/);
  assert.match(hud, /if \(m\.e === near\) continue;/, 'el que tienes al alcance ya lleva su aviso');
  const en = source('js/data/lang-en.js');
  for (const w of ['Tienda', 'Huevo', 'Pintor', 'Mejora']) assert.match(en, new RegExp('[\'"]' + w + '[\'"]\\s*:'), w + ' en inglés');
});
