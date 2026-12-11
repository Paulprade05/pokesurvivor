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

// (topes-rarezas, 09-12-2026) El tope de valor es el doble del de cartas (VAL_K): las legendarias cuentan enteras.
test('el tope de valor es el doble: 10 legendarias de Potencia dan +200 %', () => {
  const pl = mkPl(1);
  for (let i = 0; i < 9; i++) card(pl, 'stat:atk', 3).apply(pl);
  assert.ok(!L.isFull('atk', pl));
  card(pl, 'stat:atk', 3).apply(pl);
  assert.ok(near(pl.atkMul, 3), 'Potencia +200 %: ' + pl.atkMul);
  assert.ok(L.isFull('atk', pl));
  assert.ok(!L.offer(pl, 99).some(x => x.key === 'stat:atk'), 'ya no sale');
  assert.ok(L.evoHas('atk', pl.statsTaken, pl), 'llega al nivel que piden las evoluciones');
});

test('con 10 cartas comunes también se acaba (el número de cartas no cambia)', () => {
  const pl = mkPl(0);
  pl.maxHp = 100; pl.hp = 100; pl.addMaxHp = function (a) { this.maxHp += a; this.hp += a; };
  for (let i = 0; i < 10; i++) card(pl, 'stat:hp', 0).apply(pl);
  assert.equal(pl.maxHp, 300);
  assert.ok(L.isFull('hp', pl));
  assert.ok(!L.offer(pl, 99).some(x => x.key === 'stat:hp'));
});

test('Réplica con decimales hasta 4 y EXTRA_MAX 4 (bloque 2, 10-12-2026); la Baya Zidra no lleva rareza', () => {
  const pl = mkPl(1);
  card(pl, 'stat:amt', 2).apply(pl);
  assert.ok(near(pl.pass.amt, 1.5));
  card(pl, 'stat:amt', 3).apply(pl);
  assert.ok(near(pl.pass.amt, 3.5));
  const c = card(pl, 'stat:amt', 3);
  c.apply(pl);
  assert.ok(near(pl.pass.amt, 4), 'la legendaria sólo suma lo que cabe: ' + pl.pass.amt);
  assert.ok(L.isFull('amt', pl));
  assert.ok(!L.offer(pl, 99).some(x => x.key === 'stat:amt'), 'tope de valor: +4');
  assert.equal(G.Moves.EXTRA_MAX, 4);
  assert.equal(G.Moves.extraMax(), 4);
  const h = card(pl, 'stat:heal');
  assert.equal(h.r, 0); assert.equal(h.rx, '');
});

test('modo sin fin: ningún tope (cartas, valor, Coraza) salvo Réplica, +6', () => {
  G.Mode = { endless: () => true };
  try {
    const pl = mkPl(1);
    for (let i = 0; i < 15; i++) card(pl, 'stat:atk', 3).apply(pl);
    assert.ok(near(pl.atkMul, 4), 'Potencia +300 %: ' + pl.atkMul);
    assert.equal(L.statMax('atk', pl), 0);
    assert.ok(!L.isFull('atk', pl));
    for (let i = 0; i < 3; i++) card(pl, 'stat:amt', 3).apply(pl);
    assert.ok(near(pl.pass.amt, 6), 'Réplica +6: ' + pl.pass.amt);
    assert.ok(!L.offer(pl, 99).some(x => x.key === 'stat:amt'), 'Réplica llena en el sin fin');
    assert.equal(G.Moves.extraMax(), 6);
    const m = G.Moves.applyPassives(G.Moves.instance('fairy-wind', 1), { area: 1, dur: 1, amt: 12, pspd: 1 });
    assert.equal(m.count, G.Moves.levelCount(m) + 6, 'como mucho 6 proyectiles más');
    pl.dmgReduce = 0.9;
    assert.ok(L.offer(pl, 99).some(x => x.key === 'stat:def') || card(pl, 'stat:def'), 'Coraza sigue saliendo');
    assert.equal(L.evoLvl('atk', pl), 5, 'las evoluciones piden lo mismo');
  } finally { delete G.Mode; }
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
