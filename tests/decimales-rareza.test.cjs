// 1.5, bloque F (03-12-2026, lo decidió el dueño): la rareza agranda lo que sube ese nivel (×1 / ×1,15 / ×1,3 / ×1,6, sin tope),
// la cantidad de proyectiles lleva decimales (se lanza la parte entera) y la carta lo enseña «antes → después» con cuadritos.
// Sustituye al extra de la 1.0 (m.rx / m.ra). data/moves.js (scaleUp, upMods, instance, levelUp, rebake, preview, levelCount),
// systems/fortune.js (G.CardRarity), data/power-budget.js (V15), ui/run-ui.js (carta y pausa).
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const root = path.join(__dirname, '..');
const source = f => fs.readFileSync(path.join(root, f), 'utf8');
const J = o => JSON.parse(JSON.stringify(o));
const near = (a, b, e = 1e-6) => Math.abs(a - b) < e;

function boot() {
  const ctx = { G: { I18n: { f: (s, ...v) => { let i = 0; return s.replace(/\{x\}/g, () => v[i++]); }, locale: 'es' }, T: s => s }, console, Math };
  ctx.window = ctx;
  vm.createContext(ctx);
  for (const f of ['js/core/util.js', 'js/data/items.js', 'js/data/power-budget.js', 'js/systems/fortune.js', 'js/data/moves.js', 'js/systems/levelup.js'])
    vm.runInContext(source(f), ctx, { filename: f });
  return ctx.G;
}
const G = boot(), M = G.Moves, C = G.CardRarity;
const P0 = { area: 1, dur: 1, amt: 0, pspd: 1 };
/** Un ataque cuya escalera tiene «+1 de cantidad» en la primera mejora. */
const withCount = () => Object.keys(M.BY_ID).find(id => { const u = M.BY_ID[id].ups[0]; return u && u.m.count === 1 && !M.nonAttacking(M.BY_ID[id].kind); });

test('rareza suave del dueño, sin tope, y el presupuesto 1.5 lo cuenta (límite ×2,15 aceptado)', () => {
  assert.deepEqual(J(C.MULT), [1, 1.15, 1.3, 1.6]);
  assert.deepEqual(J(C.NONNUM), [0, 0.02, 0.04, 0.07]);
  assert.equal(C.CAP15, null, 'sin tope (decisión del dueño 03-12-2026)');
  const B = G.PowerBudget;
  assert.deepEqual(J(B.verify15(G)), []);
  assert.ok(B.total15().dmg <= B.V15.LIMIT.dmg + 1e-9 && B.total15().dmg > B.LIMIT.dmg, 'sin tope pasa del ×2,0 de la 1.0: ' + B.total15().dmg);
  // Ya no hay extra aparte de la 1.0.
  assert.equal(C.EXTRA, undefined); assert.equal(C.gain, undefined);
  assert.doesNotMatch(source('js/entities/player.js'), /m\.rx/);
  assert.doesNotMatch(source('js/data/moves.js'), /rarityArea\(|if \(m\.ra\)/);
});

test('scaleUp: lo que multiplica va de v a 1 + (v − 1)·k, lo que suma ×k; sólo lo que mejora; ni abanico ni 360°', () => {
  const s = M.scaleUp({ count: 1, spread: 1.4, dmg: 1.4, cd: 0.75, arc: 9, pierce: 1 }, 1.6);
  assert.ok(s.num);
  assert.ok(near(s.m.count, 1.6) && near(s.m.dmg, 1.64) && near(s.m.cd, 0.6) && near(s.m.pierce, 1.6));
  assert.equal(s.m.spread, 1.4); assert.equal(s.m.arc, 9);
  // Una pega no crece.
  assert.equal(M.scaleUp({ dmg: 0.9 }, 1.6).m.dmg, 0.9);
  assert.equal(M.scaleUp({ count: 1 }, 1).m.count, 1, 'común, igual');
  // Sin números que agrandar: daño de más.
  assert.equal(M.scaleUp({ arc: 9 }, 1.3).num, false);
  const def = { ups: [{ m: { arc: 9 } }] };
  assert.ok(near(M.upMods(def, 0, 3).dmg, 1.07) && near(M.upMods(def, 0, 2).dmg, 1.04));
  assert.equal(M.upMods(def, 0, 0), def.ups[0].m);
  // Ninguna recarga de la escalera baja de la mitad con la legendaria.
  for (const id in M.BY_ID) for (const u of M.BY_ID[id].ups) {
    const x = M.scaleUp(u.m, 1.6).m;
    for (const k of ['cd', 'rate', 'charge']) if (x[k] != null) assert.ok(x[k] >= 0.5, id + ' ' + k + ' ' + x[k]);
  }
});

test('decimales: +1 proyectil épico da +1,3; dos épicos lanzan uno más (se lanza la parte entera)', () => {
  const id = withCount();
  assert.ok(id, 'hay un ataque con +1 de cantidad');
  const m = M.instance(id, 1), c0 = m.count;
  M.levelUp(m, 2);
  assert.equal(m.lvl, 2, 'un nivel, nunca dos');
  assert.ok(near(m.count, c0 + 1.3), m.count);
  assert.deepEqual(J(m.rr), [2]);
  M.rebake(m, P0);
  assert.ok(near(m.count, c0 + 1.3), 'rebake conserva la rareza: ' + m.count);
  assert.ok(near(M.levelCount(m), c0 + 1.3));
  // El combate lanza la parte entera: `count | 0` en todas las familias.
  const cb = source('js/systems/combat.js');
  assert.ok(!/Math\.max\(\d, m\.count\)/.test(cb), 'nada lanza m.count con decimales');
  // instance con la misma rareza = lo mismo.
  assert.ok(near(M.instance(id, 2, [2]).count, c0 + 1.3));
  // Común: como siempre.
  const k = M.instance(id, 1); M.levelUp(k, 0); assert.equal(k.count, c0 + 1); assert.equal(k.rr, undefined);
});

test('preview: «antes → después» de la carta con su rareza, igual que lo que queda al cogerla', () => {
  const id = withCount(), m = M.instance(id, 1);
  M.rebake(m, P0);
  const pv = M.preview(m, 3, P0);
  M.levelUp(m, 3); M.rebake(m, P0);
  assert.ok(near(pv.b.count, m.count) && near(pv.b.dmg, m.dmg), 'la carta dice lo que da');
  assert.ok(near(pv.a.count + 1.6, pv.b.count));
  const top = M.instance(id, M.BY_ID[id].maxLvl);
  assert.equal(M.preview(top, 1, P0), null, 'al máximo, nada');
});

test('cartas: la de subir un ataque lleva su rareza, la aplica y la cuenta (m.rc); texto «Mejora ×1,3»', () => {
  assert.equal(C.text(0), '');
  assert.equal(C.text(2), 'Mejora ×1,3');
  assert.equal(C.text(3, false), '+7 % de daño');
  const id = withCount(), m = M.instance(id, 1);
  const pl = { mon: { dex: 1, types: [m.type] }, moves: [m], slots: [[m]], maxMoves: 4, statsTaken: {}, banned: new Set(), fortune: 1,
               pass: P0, hasMove: x => x === id };
  G.Stats = { fit: () => 1, NAME: {}, sideOf: () => 'physical' };
  G.Coop = { active: false };
  let up;
  for (let i = 0; i < 500 && !(up && up.r === 3); i++) up = G.LevelUp.offer(pl, 99).find(x => x.type === 'up');
  assert.equal(up.r, 3);
  assert.equal(up.rx, 'Mejora ×1,6');
  const c0 = m.count;
  up.apply(pl);
  assert.ok(near(m.count, c0 + 1.6) && m.lvl === 2);
  assert.deepEqual(J(m.rc), [0, 0, 0, 1]);
  assert.equal(C.best(m), 3);
});

test('se ve: caja «antes → después» con cuadritos en la carta, pausa, CSS, bot e inglés', () => {
  const ui = source('js/ui/run-ui.js');
  // (al juntar con el bloque G) Los potenciadores enseñan sus pilas (buffBox); el resto, upRows.
  assert.match(ui, /cl: m && m\.kind === 'buff' \? buffBox\(m\) : m \? G\.Classic\.box\(upRows\(m, r\)\) : ''/);
  assert.match(ui, /function qBoxes\(a, b, MAXB = 10\)/);
  assert.match(ui, /'Proyectiles' : 'Cantidad'/);
  assert.match(source('css/style.css'), /\.qb\.part \{/);
  assert.match(source('tools/bot-decide.js'), /V15 = \{ rareza: true, decimales: true,/);
  const en = source('js/data/lang-en.js');
  for (const s of ['Mejora ×{x}', 'Rareza de sus mejoras', 'Cantidad {x}', 'Proyectiles', 'Cadencia', 'Pilas', 'Ancho', 'Empuje', 'Círculo'])
    assert.ok(en.includes(`'${s}'`), s);
});
