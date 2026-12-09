// 1.5 (08-12-2026, lo pidió el dueño): las pasivas también salen con rareza, como las mejoras de ataque (×1 / ×1,2 / ×1,5 / ×2,
// la misma tabla con la suerte). Cada carta suma su valor (pl.statsVal) hasta el tope de siempre: con suerte se llega antes,
// nunca más alto. statsTaken sigue contando cartas (nivel y evoluciones). systems/levelup.js, ui/run-ui.js.
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const root = path.join(__dirname, '..');
const source = f => fs.readFileSync(path.join(root, f), 'utf8');
const near = (a, b, e = 1e-6) => Math.abs(a - b) < e;

function boot() {
  const ctx = { G: { I18n: { f: (s, ...v) => { let i = 0; return s.replace(/\{x\}/g, () => v[i++]); }, locale: 'es' }, T: s => s }, console, Math };
  ctx.window = ctx;
  vm.createContext(ctx);
  for (const f of ['js/core/util.js', 'js/data/items.js', 'js/data/power-budget.js', 'js/systems/fortune.js', 'js/data/moves.js', 'js/systems/levelup.js'])
    vm.runInContext(source(f), ctx, { filename: f });
  ctx.G.Stats = { fit: () => 1, NAME: {}, sideOf: () => 'physical' };
  ctx.G.Coop = { active: false };
  return ctx.G;
}
const G = boot(), L = G.LevelUp;
const mkPl = fortune => {
  const id = Object.keys(G.Moves.BY_ID).find(x => !G.Moves.nonAttacking(G.Moves.BY_ID[x].kind)), m = G.Moves.instance(id, 1);
  return { mon: { dex: 1, types: [m.type] }, moves: [m], slots: [[m]], maxMoves: 1, statsTaken: {}, statsVal: {}, banned: new Set(), fortune,
           pass: { area: 1, dur: 1, amt: 0, pspd: 1 }, hasMove: x => x === id, atkMul: 1, critChance: 0, critDmg: 0 };
};
const card = (pl, key, r) => { for (let i = 0; i < 3000; i++) { const c = L.offer(pl, 99).find(x => x.key === key && (r == null || x.r === r)); if (c) return c; } return null; };

test('la carta de pasiva sale con rareza, dice «Mejora ×2» y suma el doble', () => {
  const pl = mkPl(1), c = card(pl, 'stat:area', 3);
  assert.ok(c, 'sale una Amplitud legendaria');
  assert.equal(c.rx, 'Mejora ×2');
  c.apply(pl);
  assert.ok(near(pl.pass.area, 1.2));
  assert.equal(pl.statsTaken.area, 1);
  assert.equal(pl.statsVal.area, 2);
  assert.deepEqual(Array.from(pl.statsRc.area), [0, 0, 0, 1]);
  const c0 = card(pl, 'stat:area', 0);
  assert.equal(c0.rx, '');
  c0.apply(pl);
  assert.ok(near(pl.pass.area, 1.3));
});

test('el valor tiene el tope de siempre: con legendarias se llega en 5 cartas y no pasa', () => {
  const pl = mkPl(1);
  for (let i = 0; i < 5; i++) card(pl, 'stat:atk', 3).apply(pl);
  assert.ok(near(pl.atkMul, 2), 'Potencia +100 %: ' + pl.atkMul);
  assert.ok(L.isFull('atk', pl));
  assert.ok(!L.offer(pl, 99).some(x => x.key === 'stat:atk'), 'ya no sale');
  assert.ok(L.evoHas('atk', pl.statsTaken, pl), 'llega al nivel que piden las evoluciones');
});

test('recorta al tope: la última carta suma lo que falta', () => {
  const pl = mkPl(1);
  pl.maxHp = 100; pl.hp = 100; pl.addMaxHp = function (a) { this.maxHp += a; this.hp += a; };
  for (let i = 0; i < 4; i++) card(pl, 'stat:hp', 3).apply(pl);
  card(pl, 'stat:hp', 0).apply(pl);
  assert.equal(pl.maxHp, 280);
  const c = card(pl, 'stat:hp', 3);
  assert.equal(c.x, 1); assert.equal(c.rx, '');
  c.apply(pl);
  assert.equal(pl.maxHp, 300);
  assert.ok(L.isFull('hp', pl));
});

test('Réplica con decimales hasta 4; la Baya Zidra no lleva rareza', () => {
  const pl = mkPl(1);
  card(pl, 'stat:amt', 2).apply(pl);
  assert.ok(near(pl.pass.amt, 1.5));
  card(pl, 'stat:amt', 3).apply(pl);
  card(pl, 'stat:amt', 3).apply(pl);
  assert.ok(near(pl.pass.amt, 4));
  assert.ok(!L.offer(pl, 99).some(x => x.key === 'stat:amt'));
  const h = card(pl, 'stat:heal');
  assert.equal(h.r, 0); assert.equal(h.rx, '');
});

test('la suerte sube las rarezas de las pasivas', () => {
  const avg = f => { const pl = mkPl(f); let s = 0, n = 0; for (let i = 0; i < 400; i++) for (const c of L.offer(pl, 99)) if (c.type === 'stat' && L.isPassive(c.key.slice(5))) { s += c.r; n++; } return s / n; };
  assert.ok(avg(1) > avg(0) + 0.3);
});

test('la carta enseña la rareza como las de ataque (con rombos para el modo daltónico) y en inglés', () => {
  const ui = source('js/ui/run-ui.js');
  assert.match(ui, /eyebrow: \(rar && r > 0 \? atkRar\(r\) : ''\)/);     // (con pulir-mando: la común no lleva chapa)
  assert.match(ui, /cardDelta\(pl, id, c\.x \|\| 1\)/);
  assert.match(source('js/data/lang-en.js'), /'Mejora ×\{x\}': 'Upgrade ×\{x\}'/);
});
