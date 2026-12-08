// Presupuesto de poder de la 1.0 (bloque A, 24-11-2026): js/data/power-budget.js. Falla si una fuente nueva, o lo que
// ya hay en el juego (Sobrefusión, objetos y, cuando existan, rareza de cartas, suerte, vitaminas y compañero), se pasa.
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const source = f => fs.readFileSync(path.join(__dirname, '..', f), 'utf8');
const J = o => JSON.parse(JSON.stringify(o));     // (lo del contexto aislado, a objetos de aquí)

/** El juego con lo que el presupuesto mira: los datos y player.js (lo que exista se carga). */
function load(extra) {
  const G = { U: { pick: a => a[0], clamp: (v, a, b) => Math.max(a, Math.min(b, v)) } };
  const ctx = vm.createContext({ G, Math, console });
  for (const f of ['js/data/items.js', 'js/entities/player.js', 'js/data/power-budget.js']) vm.runInContext(source(f), ctx, { filename: f });
  if (extra) extra(G);
  return G;
}

test('el presupuesto cabe en sus límites y el juego de hoy cabe en el presupuesto', () => {
  const G = load();
  assert.deepEqual(J(G.PowerBudget.verify(G)), []);
  const t = G.PowerBudget.total();
  for (const ax in G.PowerBudget.LIMIT) assert.ok(t[ax] <= G.PowerBudget.LIMIT[ax] + 1e-9, ax);
  // Las cifras que se explican en la nota del vault («Bloque A - Medir»).
  // (Bloque U, 08-12-2026) Vitaminas al doble: antes ×1,979 / ×1,176 / ×1,25.
  assert.ok(Math.abs(t.dmg - 2.238) < 0.01, 'daño ×' + t.dmg);
  assert.ok(Math.abs(t.def - 1.429) < 0.01, 'defensa ×' + t.def);
  assert.equal(t.hp, 1.5);
  for (const ax in G.PowerBudget.EXPECT) assert.ok(G.PowerBudget.EXPECT[ax] <= G.PowerBudget.LIMIT[ax], 'lo esperado dentro del límite: ' + ax);
});

test('decisiones del dueño: Sobrefusión +8 % ×8, compañero 10-15 %, Más PP con tope propio', () => {
  const B = load().PowerBudget;
  assert.equal(B.OVER.K, 0.08); assert.equal(B.OVER.MAX, 8);
  assert.deepEqual(J(B.COMPANION.SHARE), [0.10, 0.15]);
  assert.ok(B.VIT.ppup.cap >= 1);
  for (const id of ['hpup', 'protein', 'calcium', 'iron', 'zinc', 'carbos', 'ppup']) assert.ok(B.VIT[id], id);
  // Rareza con los 4 colores de los objetos: 4 escalones que suben.
  assert.equal(B.CARD.EXTRA.length, 4);
  for (let i = 1; i < 4; i++) assert.ok(B.CARD.EXTRA[i] > B.CARD.EXTRA[i - 1]);
  // La tabla de la suerte al tope es la de jefes de items.js.
  const m = /W_LUCK = \[([\d, ]+)\]/.exec(source('js/data/items.js'));
  assert.deepEqual(m[1].split(",").map(Number), J(B.FORTUNE.TABLE_MAX));
});

test('falla si algo se pasa', () => {
  // Sobrefusión de más (hoy +45 %; la 1.0, +64 %).
  let G = load(g => { Object.defineProperty(g.Player, 'OVER_K', { get: () => 0.15 }); Object.defineProperty(g.Player, 'OVER_MAX', { get: () => 8 }); });
  assert.match(G.PowerBudget.verify(G).join('|'), /Sobrefusión/);
  // Objetos con más tope de daño.
  G = load(g => { g.Items.CAP.atk = 1.2; });
  assert.match(G.PowerBudget.verify(G).join('|'), /CAP\.atk/);
  // Bloques futuros: rareza de cartas, suerte, compañero y vitaminas.
  G = load(g => {
    g.CardRarity = { EXTRA: [0, 0.02, 0.05, 0.07], CAP: 0.2, AREA: 0.1 };
    g.Fortune = { MAX: 2 };
    g.Companion = { SHARE: 0.2 };
    g.Vitamins = { VIT: { protein: { step: [0.02, 0.03, 0.04, 0.06], cap: 0.4 }, rarecandy: { step: [1], cap: 1 } } };
  });
  const bad = G.PowerBudget.verify(G).join('|');
  for (const re of [/EXTRA\[2\]/, /cartas CAP/, /suerte/, /compañero/, /protein cap/, /rarecandy sin presupuesto/]) assert.match(bad, re);
  // Y lo que sí cabe, pasa.
  G = load(g => {
    g.CardRarity = { EXTRA: [0, 0.02, 0.04, 0.07], CAP: 0.15, AREA: 0.15 };
    g.Fortune = { MAX: 1 }; g.Companion = { SHARE: [0.1, 0.15] };
    Object.defineProperty(g.Player, 'OVER_K', { get: () => 0.08 }); Object.defineProperty(g.Player, 'OVER_MAX', { get: () => 8 });
    g.Vitamins = { VIT: JSON.parse(JSON.stringify(g.PowerBudget.VIT)) };
  });
  assert.deepEqual(J(G.PowerBudget.verify(G)), []);
});

test('si el presupuesto mismo se pasa de su límite, también falla', () => {
  const G = load();
  G.PowerBudget.VIT.protein.cap = 0.4;      // (SOURCES se calculó al cargar: se cambia el trozo a mano)
  G.PowerBudget.SOURCES.vitamins.k.dmg = 1.4;
  assert.match(G.PowerBudget.verify(null).join('|'), /total dmg/);
});

test('va en el juego: dev.html la carga detrás de items.js', () => {
  const h = source('dev.html');
  const a = h.indexOf('js/data/items.js'), b = h.indexOf('js/data/power-budget.js');
  assert.ok(a > 0 && b > a);
});

// ---- 1.5, bloque B (02-12-2026): presupuesto de la 1.5 (G.PowerBudget.V15, sólo datos) ----
test('1.5: lo decidido por el dueño está en V15', () => {
  const B = load().PowerBudget, V = B.V15;
  // Vitaminas: +4 puntos por toma, topes igual.
  assert.deepEqual(J(V.VIT.protein.step), [0.06, 0.07, 0.08, 0.10]);
  assert.deepEqual(J(V.VIT.hpup.step), [0.07, 0.09, 0.11, 0.14]);
  for (const id in B.VIT) assert.equal(V.VIT[id].cap, B.VIT[id].cap, 'tope igual: ' + id);
  assert.deepEqual(J(V.VIT.ppup.step), J(B.VIT.ppup.step), 'Más PP: +1, como hoy');
  assert.deepEqual(J(V.CARD_MULT), [1, 1.2, 1.5, 2], 'rareza del bloque P');
  assert.deepEqual(J(V.SHOP.bond), { p0: 0.04, pLuck: 0.26, price: 900 });
  assert.equal(V.SHOP.items, 2); assert.equal(V.SHOP.vitamins, 2); assert.equal(V.SHOP.egg, false);
  assert.deepEqual(J(V.CHALLENGE), { max: 3, picks: [1, 2, 3], epic1: 0.75 });
  assert.deepEqual(J(V.TRAP), { secs: 10, coins: 100, perMin: 10 });
  assert.deepEqual(J(V.DRAGON_DANCE.atk), [3, 5]); assert.deepEqual(J(V.DRAGON_DANCE.spd), [2, 4]);
  // El juego de hoy no lee V15: sus vitaminas siguen siendo las de la 1.0.
  assert.deepEqual(J(B.VIT.protein.step), [0.02, 0.03, 0.04, 0.06]);
});

test('1.5: el presupuesto cabe y falla si algo se pasa', () => {
  const G = load(), B = G.PowerBudget;
  assert.deepEqual(J(B.verify15(G)), []);
  const t = B.total15();
  // (bloque F) Sin tope de rareza (dueño, 03-12-2026): el daño de la 1.5 tiene su propio límite, el que aceptó (×2,15).
  for (const ax in B.V15.LIMIT) assert.ok(t[ax] <= B.V15.LIMIT[ax] + 1e-9, ax + ' ×' + t[ax]);
  assert.equal(B.V15.LIMIT.dmg, 2.7); assert.equal(B.V15.CARD_CAP, null);
  for (const ax of ['def', 'hp', 'spd']) assert.equal(B.V15.LIMIT[ax], B.LIMIT[ax]);
  for (const k in B.V15.OUTCOME) assert.ok(B.V15.OUTCOME[k].max != null || B.V15.OUTCOME[k].min != null, k);
  // Rareza cargada en el juego (cuando la haga el bloque F) por encima de lo decidido.
  G.CardRarity = { MULT: [1, 1.25, 1.5, 2], CAP15: 0.5 };
  assert.match(B.verify15(G).join('|'), /MULT\[1\]/);
});
