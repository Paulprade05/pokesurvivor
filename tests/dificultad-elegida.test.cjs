// Dificultad elegida antes de cada partida (v15, bloque Z, 08-12-2026): systems/difficulty.js (G.Difficulty) y dónde se usa.
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const source = f => fs.readFileSync(path.join(__dirname, '..', f), 'utf8');

function load(saved) {
  const store = { diff: saved };
  const G = { Settings: { get: k => store[k], set: (k, v) => { store[k] = v; } }, T: s => s };
  vm.runInContext(source('js/systems/difficulty.js'), vm.createContext({ G, Math, Promise }), { filename: 'difficulty.js' });
  return { G, store };
}

test('normal es el juego de siempre: todo ×1, sin premios', () => {
  const { G } = load('normal');
  const pl = { coinMul: 1.15, xpMul: 1 };
  G.Difficulty.begin(pl, null);
  assert.equal(G.Difficulty.id(), 'normal');
  for (const k of ['hp', 'dmg', 'rate', 'bossHp']) assert.equal(G.Difficulty[k](), 1, k);
  assert.equal(pl.coinMul, 1.15);
  assert.equal(pl.xpMul, 1);
  assert.ok(G.Difficulty.ranked());
});

test('fácil: enemigos más flojos, menos monedas y sin ranking; difícil: más duros y más premio', () => {
  const { G } = load('easy');
  const pl = { coinMul: 1, xpMul: 1 };
  G.Difficulty.begin(pl, null);
  assert.ok(G.Difficulty.hp() < 1 && G.Difficulty.dmg() < 1 && G.Difficulty.rate() < 1 && G.Difficulty.bossHp() < 1);
  assert.ok(pl.coinMul < 1);
  assert.equal(G.Difficulty.ranked(), false);
  const h = load('hard').G, p2 = { coinMul: 1, xpMul: 1 };
  h.Difficulty.begin(p2, null);
  assert.ok(h.Difficulty.hp() > 1 && h.Difficulty.dmg() > 1 && h.Difficulty.rate() > 1 && h.Difficulty.bossHp() > 1);
  assert.ok(p2.coinMul > 1 && p2.xpMul > 1);
  assert.ok(h.Difficulty.ranked());
  assert.equal(p2.diff, 'hard');
});

test('cooperativo: manda la del anfitrión (cfg.diff); algo raro o guardado roto → normal', () => {
  const { G } = load('easy');
  G.Difficulty.begin({}, 'hard');
  assert.equal(G.Difficulty.id(), 'hard');
  G.Difficulty.begin({}, 'imposible');
  assert.equal(G.Difficulty.id(), 'normal');
  const b = load('???').G;
  b.Difficulty.begin({}, null);
  assert.equal(b.Difficulty.id(), 'normal');
});

test('se aplica: spawner (vida, daño, aparición, jefes), director sin compensarla, ranking, menú, aldea, sala y registro', () => {
  const sp = source('js/systems/spawner.js');
  assert.match(sp, /CK = \(G\.Curse \? G\.Curse\.hp\(\) : 1\) \* \(G\.Difficulty \? G\.Difficulty\.hp\(\) : 1\)/);
  assert.match(sp, /if \(CK !== 1\) e\.curseK = CK/, 'e.curseK la lleva: el director no la compensa');
  assert.equal((sp.match(/G\.Difficulty \? G\.Difficulty\.dmg\(\) : 1/g) || []).length, 2, 'daño de normales y jefes');
  assert.match(sp, /G\.Difficulty \? G\.Difficulty\.rate\(\) : 1/);
  assert.match(sp, /G\.Difficulty \? G\.Difficulty\.bossHp\(\) : 1/);
  const game = source('js/game.js');
  assert.match(game, /G\.Difficulty\.begin\(pl, coop \? coop\.diff : M\.mode === 'daily' \? 'normal' : null\)/, 'desafío del día: siempre normal');
  assert.ok(game.indexOf('G.Difficulty.begin(') < game.indexOf('G.Reg.start('), 'antes del registro (que apunta diff)');
  assert.match(game, /const ok = normal && clean\(\) && \(!G\.Difficulty \|\| G\.Difficulty\.ranked\(\)\)/);
  // (Al juntarlo con el bloque W) Se elige en la ventana del modo (Jugar del menú y portal de la aldea): fila de dificultad.
  const mu = source('js/ui/mode-ui.js');
  assert.match(mu, /G\.Settings\.set\('diff', d\.dataset\.d\)/);
  assert.match(mu, /class="mode-diff-row" data-nav-row data-nav-cols="3"/);
  assert.match(source('js/ui/social-ui.js'), /wv: G\.World\.WV, diff,/);
  assert.match(source('js/core/registro.js'), /diff: \(G\.Difficulty && G\.Difficulty\.id\(\)\) \|\| 'normal'/);
  const h = source('dev.html');
  assert.ok(h.indexOf('js/systems/difficulty.js') > h.indexOf('js/systems/curse.js'));
  const en = source('js/data/lang-en.js');
  for (const k of ['Elige la dificultad', 'Fácil', 'Difícil', 'Dificultad: {x}']) assert.ok(en.includes(`'${k}'`), k);
});
