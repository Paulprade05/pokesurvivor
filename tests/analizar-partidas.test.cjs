// (1.5, bloque B, 02-12-2026) tools/analizar-partidas.cjs lee lo de la 1.0 que apunta cada partida (r.v1): encuentros,
// compras, vitaminas, maldición y suerte. Así se analizan las partidas que exporte el dueño antes y después de la 1.5.
const { test } = require('node:test');
const assert = require('node:assert/strict');
const A = require('../tools/analizar-partidas.cjs');

const run = (id, v1) => ({ id, dur: 900, ver: 'x', mode: 'solo', state: 'over', lvl: 30, mon: { dex: 6 }, moves: {}, v1 });
const v1 = enc => ({ buy: [[100, 'item', 'lifeorb', 2, 500], [200, 'luck', 'luck', 0, 250]], spent: 750, vit: { protein: 0.04 }, vitT: [[60, 'protein', 2]],
  curse: [[300, 1, 1], [600, 1, 0]], comp: null, fortune: 0.3, enc });

test('encuentros, compras, vitaminas y maldición de r.v1', () => {
  const s = A.analyze([run('a', v1([[50, 'temple'], [400, 'shop'], [700, 'temple']])), run('b', v1([[70, 'temple']])), run('c', null)], {});
  assert.equal(s.v1.partidas, 2, 'la de antes de la 1.0 (sin r.v1) no cuenta aquí');
  assert.deepEqual(s.v1.encuentros.temple, { porPartida: 1.5, partidas: '100%', primerMin: 1 });
  assert.deepEqual(s.v1.encuentros.shop, { porPartida: 0.5, partidas: '50%', primerMin: 6.7 });
  assert.deepEqual(s.v1.compras.item, { porPartida: 1, monedasPorPartida: 500 });
  assert.equal(s.v1.gastado, 750);
  assert.deepEqual(s.v1.maldicion, { ofrecidaPorPartida: 2, aceptada: '50%', nivelMaxMediano: 1 });
  assert.match(A.text(s), /Encontrados .*temple 1\.5\/100%\/1/);
});

test('sin partidas de la 1.0, no sale el apartado', () => {
  const s = A.analyze([run('c', null)], {});
  assert.equal(s.v1, null);
  assert.doesNotMatch(A.text(s), /Encuentros y tienda/);
});
