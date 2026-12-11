// Bloque 7 del cuestionario (11-12-2026): rarezas del gacha repartidas por región, sólo Pokémon
// con arte, sólo con tickets, y misiones nuevas con los jefes de 3 fases.
// node tests/gacha-misiones.test.cjs
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const root = path.join(__dirname, '..');
const source = f => fs.readFileSync(path.join(root, f), 'utf8');

function boot() {
  const ctx = {
    G: {}, console, setTimeout, clearTimeout, setInterval, clearInterval, Math,
    localStorage: { getItem: () => null, setItem() {}, removeItem() {}, key: () => null, length: 0 },
    location: { protocol: 'file:', hostname: '', href: 'file:///x', search: '' },
    navigator: { onLine: true, language: 'es' },
    document: { addEventListener() {}, visibilityState: 'visible', hidden: false },
    addEventListener() {}, removeEventListener() {}
  };
  ctx.window = ctx;
  vm.createContext(ctx);
  for (const f of ['js/core/util.js', 'js/data/pokedex.js', 'js/data/sprites-meta.js', 'js/data/evolutions.js', 'js/data/families.js',
    'js/data/missions.js', 'js/systems/gacha.js']) vm.runInContext(source(f), ctx, { filename: f });
  ctx.G.Sprites = { hasShiny: d => !!(ctx.G.SPRITE_META[d] && ctx.G.SPRITE_META[d].sh) };
  return ctx.G;
}
const G = boot();

test('gacha: cada región tiene las 5 rarezas y las mismas probabilidades', () => {
  for (const b of G.Gacha.BANNERS) {
    for (const r of [1, 2, 3, 4, 5]) assert.ok(G.Gacha.pool(r, b.gen).length >= 3, b.name + ' rareza ' + r);
    assert.deepEqual(JSON.parse(JSON.stringify(G.Gacha.ratesFor(b.gen))), [[1, 40], [2, 30], [3, 22], [4, 6.5], [5, 1.5]], b.name);
    // Común, Poco común y Rara, por estadísticas base: ninguna Común más fuerte que una Rara.
    const max1 = Math.max(...G.Gacha.pool(1, b.gen).map(p => p.bst)), min3 = Math.min(...G.Gacha.pool(3, b.gen).map(p => p.bst));
    assert.ok(max1 <= min3, b.name);
  }
  // Galar (el caso del cuestionario): antes 0 Poco comunes.
  assert.ok(G.Gacha.pool(2, 8).length >= 5);
  // Las preevoluciones, las Épicas y las Legendarias no cambian: Charizard sigue Épico, Charmander Común.
  assert.equal(G.DEX_BY[6].rarity, 4);
  assert.equal(G.DEX_BY[4].rarity, 1);
  assert.equal(G.DEX_BY[150].rarity, 5);
});

test('gacha: sólo salen Pokémon con arte, y shiny sólo si tienen sprite shiny', () => {
  for (const b of G.Gacha.BANNERS) for (const p of G.Gacha.all(b.gen)) {
    assert.ok(G.SPRITE_META[p.dex], p.name);
    for (const a of ['Idle', 'Walk']) if (G.SPRITE_META[p.dex].a[a]) assert.ok(fs.existsSync(path.join(root, 'assets/pokemon', String(p.dex), a + '.png')), p.name + ' ' + a);
  }
  G.Gacha.debugForceShiny(10000);
  const save = { coins: 0, tickets: { t1: 3000, t10: 0 }, owned: {}, shiny: {}, pity: {}, stats: { pulls: 0 } };
  for (let i = 0; i < 300; i++) for (const r of G.Gacha.pull(save, 10, 8)) if (r.shiny) assert.ok(G.SPRITE_META[r.dex].sh, G.DEX_BY[r.dex].name);
  G.Gacha.debugForceShiny(0);
});

test('gacha: sólo con tickets, nunca con monedas', () => {
  const save = { coins: 1e6, tickets: { t1: 0, t10: 0 }, owned: {}, shiny: {}, pity: {}, stats: { pulls: 0 } };
  assert.equal(G.Gacha.pull(save, 1, 1), null);
  assert.equal(G.Gacha.pull(save, 10, 1), null);
  assert.equal(save.coins, 1e6);
  save.tickets.t1 = 1;
  assert.equal(G.Gacha.pull(save, 1, 1).length, 1);
  assert.equal(save.tickets.t1, 0);
});

test('gacha: los repetidos dan de media lo mismo por tirada que antes (~26)', () => {
  const pct = { 1: 40, 2: 30, 3: 22, 4: 6.5, 5: 1.5 };
  const avg = [1, 2, 3, 4, 5].reduce((a, r) => a + pct[r] / 100 * G.Gacha.REFUND[r], 0);
  assert.ok(avg > 24 && avg < 40, String(avg));
});

test('misiones: nuevas con los jefes de 3 fases y la Sentencia', () => {
  const M = G.MissionDefs;
  const big = M.BY.bossBig;
  assert.equal(big.ev, 'kill');
  assert.equal(M.BIG_MIN, 12);
  assert.equal(big.match({ big: true }), true);
  assert.equal(big.match({ boss: true, big: false }), false);
  assert.equal(big.text(1), 'Derrota a un jefe a partir del minuto 12');
  assert.equal(M.BY.wjudge.ev, 'judge');
  // Todas las de antes siguen (las partidas guardadas las tienen sorteadas).
  for (const id of ['kill', 'killType', 'survive', 'level', 'boss', 'chest', 'coins', 'playType', 'item', 'evolve',
    'wkill', 'wrift', 'wboss', 'wsurvive', 'wevolve', 'wdaily']) assert.ok(M.BY[id], id);
  // Textos en inglés.
  const en = source('js/data/lang-en.js');
  for (const k of ['Derrota a un jefe a partir del minuto {x}', 'Llega a la Sentencia de Arceus']) assert.ok(en.includes(`'${k}'`), k);
});
