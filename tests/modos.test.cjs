// Modos de partida (1.5, bloque W, 08-12-2026): sin fin y desafío del día (js/systems/modes.js, data/enemies.js).
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const source = f => fs.readFileSync(path.join(__dirname, '..', f), 'utf8');

function load(save = {}) {
  const STARTERS = [1, 4, 7, 152, 155, 158].map(dex => ({ dex }));
  const G = { STARTERS, DEX_BY: Object.fromEntries(STARTERS.map(s => [s.dex, { dex: s.dex, name: 'P' + s.dex }])), DB: { save } };
  const ctx = vm.createContext({ G, Math: Object.create(Math), Date, console });
  vm.runInContext(source('js/systems/modes.js'), ctx, { filename: 'modes.js' });
  return { G, ctx };
}

test('desafío del día: la misma fecha da lo mismo en todos los aparatos; otra fecha, otra cosa', () => {
  const a = load().G.Mode.daily('2026-12-08'), b = load().G.Mode.daily('2026-12-08');
  assert.deepEqual([a.seed, a.dex, a.twist.id, a.world], [b.seed, b.dex, b.twist.id, b.world]);
  const days = new Set();
  for (let d = 1; d <= 28; d++) days.add(load().G.Mode.daily('2026-02-' + String(d).padStart(2, '0')).seed);
  assert.equal(days.size, 28);
  // El azar de la partida, el mismo con la misma semilla.
  const { G } = load(), r1 = G.Mode.rng(a.seed), r2 = G.Mode.rng(a.seed);
  for (let i = 0; i < 50; i++) assert.equal(r1(), r2());
});

test('desafío: Math.random va con la semilla durante la partida y vuelve al acabar', () => {
  const { G, ctx } = load();
  const real = ctx.Math.random;
  G.Mode.next = 'daily';
  const m = G.Mode.begin(null);
  assert.equal(m.mode, 'daily');
  assert.notEqual(ctx.Math.random, real);
  const seq = [ctx.Math.random(), ctx.Math.random()];
  G.Mode.restore();
  assert.equal(ctx.Math.random, real);
  G.Mode.begin(null);
  assert.deepEqual([ctx.Math.random(), ctx.Math.random()], seq);
  G.Mode.finish(10, 3);
  assert.equal(ctx.Math.random, real);
  assert.equal(G.Mode.run, 'normal');
  // En cooperativo, siempre normal.
  assert.equal(G.Mode.begin({ seed: 1 }).mode, 'normal');
});

test('premio del desafío: una vez al día y desde los 10 min; récords aparte', () => {
  const save = {};
  const { G } = load(save);
  G.Mode.next = 'daily';
  G.Mode.begin(null); assert.equal(G.Mode.finish(300, 10).bonus, 0);
  G.Mode.begin(null); const r = G.Mode.finish(700, 30);
  assert.equal(r.bonus, G.Mode.PRIZE); assert.ok(r.record);
  G.Mode.begin(null); const r2 = G.Mode.finish(900, 35);
  assert.equal(r2.bonus, 0); assert.equal(r2.best, 900);
  assert.equal(save.modes.daily.n, 3);
  G.Mode.next = 'endless';
  G.Mode.begin(null); assert.equal(G.Mode.finish(2000, 60).best, 2000);
  G.Mode.begin(null); const e = G.Mode.finish(1900, 55);
  assert.equal(e.record, false); assert.equal(save.modes.endless.t, 2000);
  G.Mode.next = 'normal';
  G.Mode.begin(null); assert.equal(G.Mode.finish(100, 5), null);
});

test('juntar dos copias: el mejor sin fin y, del desafío, el día más nuevo (mismo día: el mejor y el premio cobrado)', () => {
  const { G } = load();
  const r = { modes: { endless: { t: 100 }, daily: { d: '2026-12-08', t: 50, paid: false, n: 1 } } };
  G.Mode.merge(r, { modes: { endless: { t: 300 }, daily: { d: '2026-12-08', t: 40, paid: true, n: 2 } } });
  assert.equal(r.modes.endless.t, 300);
  assert.deepEqual([r.modes.daily.t, r.modes.daily.paid, r.modes.daily.n], [50, true, 2]);
  G.Mode.merge(r, { modes: { daily: { d: '2026-12-09', t: 5 } } });
  assert.equal(r.modes.daily.d, '2026-12-09');
  const empty = {}; G.Mode.merge(empty, {}); assert.ok(empty.modes.endless && empty.modes.daily);
});

test('sin fin: pasado el 30 la dificultad sube cada vez más deprisa y hay jefes hasta el 120', () => {
  const U = { clamp: (v, a, b) => (v < a ? a : v > b ? b : v), rand: (a, b) => (a + b) / 2, pick: a => a[0], pickN: (a, n) => a.slice(0, n), hash: () => 0.5 };
  const DEX = []; for (let i = 0; i < 40; i++) DEX.push({ dex: 1 + i, name: 'P' + i, types: ['normal'], bst: 480 + i * 8, hp: 200, spd: 100, atk: 100 });
  let mode = 'normal';
  const G = { U, DEX, DEX_BY: Object.fromEntries(DEX.map(p => [p.dex, p])), SPRITE_META: Object.fromEntries(DEX.map(p => [p.dex, {}])),
              Mode: { endless: () => mode === 'endless' } };
  vm.runInContext(source('js/data/enemies.js'), vm.createContext({ G, Math, console }), { filename: 'enemies.js' });
  const E = G.Enemies;
  assert.equal(E.eff(1500), (mode = 'endless', E.eff(1500)));          // antes del 30, igual
  mode = 'normal'; const n40 = E.eff(2400); mode = 'endless'; const e40 = E.eff(2400), e50 = E.eff(3000);
  assert.ok(e40 > n40 * 1.5, `sin fin 40: ${e40} vs ${n40}`);
  assert.ok(e50 - e40 > e40 - E.eff(1800), 'se acelera');
  const extra = E.endlessSlots();
  assert.equal(extra[0].at, 1800); assert.equal(extra[extra.length - 1].at, 7200);
  assert.ok(extra.every((s, i) => !i || s.hp > extra[i - 1].hp));
  const { bosses } = E.rollRun();
  assert.ok(bosses.some(b => b.at > 3600), 'jefes pasado el 60');
  assert.ok(bosses.every(b => b.dex), 'aunque se acaben los Pokémon, se repiten');
  mode = 'normal'; assert.ok(E.rollRun().bosses.every(b => b.at < 1800));
});
