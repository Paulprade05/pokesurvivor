// Encuentros del mapa (1.0, bloque E, 25-11-2026, lo decidió el dueño): systems/encounters.js (G.Vitamins, G.Encounters),
// ui/encounter-ui.js, lo que usa el bot (tools/curve.cjs) y los textos en inglés. node --test tests/encuentros.test.cjs
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const root = path.join(__dirname, '..');
const source = f => fs.readFileSync(path.join(root, f), 'utf8');
const J = o => JSON.parse(JSON.stringify(o));
const seeded = (s = 7) => () => ((s = (s * 1664525 + 1013904223) >>> 0) / 4294967296);

function load() {
  const said = [], bought = [];
  const G = {
    U: { pick: a => a[0], clamp: (v, a, b) => Math.max(a, Math.min(b, v)), dist2: (a, b, c, d) => (a - c) ** 2 + (b - d) ** 2, rand: (a, b) => (a + b) / 2 },
    I18n: { f: (s, ...v) => { let i = 0; return s.replace(/\{x\}/g, () => v[i++]); } }, T: s => s,
    Game: { st: { time: 0 }, player: null, everyone: () => [] },
    Coop: { active: false, isHost: false }, Rift: {}, Judgment: null,
    Reg: { v1: { buy: (...a) => bought.push(a), vitamin() {}, encounter() {} } },
    Audio: { sfx() {} }, FX: { ring() {}, burst() {}, px() {} }, Spawner: { say: t => said.push(t) },
    Projectiles: { clearOrbs() {} }, Sprites: { preload() {} },
    Companion: { rollEgg: () => ({ dex: 4, r: 1 }), give: (pl, g) => { pl.companion = { dex: g.dex, r: g.r, egg: true }; } }   // (bloque G: tests/companero.test.cjs)
  };
  const c = { G, Math, console, window: {} };
  c.window.G = G;
  vm.createContext(c);
  for (const f of ['js/data/items.js', 'js/entities/player.js', 'js/data/power-budget.js', 'js/systems/fortune.js', 'js/data/moves.js', 'js/systems/encounters.js'])
    vm.runInContext(source(f), c, { filename: f });
  G.Items.refresh = () => {};
  return { G, said, bought };
}
const { G, said, bought } = load();
const V = G.Vitamins, E = G.Encounters, PB = G.PowerBudget;

function player(o = {}) {
  const p = Object.create(G.Player.prototype);
  Object.assign(p, { x: 0, y: 0, bodyH: 30, maxHp: 100, hp: 100, kills: 0, bosses: 0, coins: 0, bonusCoins: 0, coinMul: 1, items: [], pass: {}, fortune: 0 }, o);
  if (!p.slots) { p.slots = []; p.moves = []; p.active = 0; }
  return p;
}
const atk = (id, lvl = 1) => Object.assign(G.Moves.instance(id, lvl), { id, lvl });
const countMove = () => G.Moves.ALL.find(m => G.Moves.PASSIVE_RULES[m.kind] && G.Moves.PASSIVE_RULES[m.kind].n && typeof G.Moves.instance(m.id, 1).count === 'number').id;

test('vitaminas: las del presupuesto de poder, sin pasarse (G.PowerBudget.verify)', () => {
  assert.deepEqual(J(PB.verify(G)), []);
  assert.deepEqual(Object.keys(V.VIT).sort(), Object.keys(PB.VIT).sort());
  for (const id in V.VIT) {
    assert.deepEqual([...V.VIT[id].step], [...PB.V15.VIT[id].step], id + ' (1.5: +4 puntos por toma)');
    assert.equal(V.VIT[id].cap, PB.VIT[id].cap, id);
    assert.ok(V.NAME[id], 'nombre de ' + id);
  }
});

test('cada vitamina llega justo a su tope y de ahí no pasa; Más PS sube la vida en proporción', () => {
  for (const id of V.IDS.filter(i => i !== 'ppup')) {
    const p = player();
    let n = 0;
    while (V.gain(p, id, 3) > 0 && n++ < 50) V.apply(p, id, 3);
    assert.ok(Math.abs(p.vit[id] - V.VIT[id].cap) < 1e-9, id + ' ' + p.vit[id]);
    assert.equal(V.apply(p, id, 3), 0, id + ' al tope no suma');
    assert.ok(!V.offer(p, 7, seeded(3)).some(o => o.id === id), id + ' al tope no se ofrece');
    if (id === 'hpup') assert.ok(Math.abs(p.maxHp - Math.round(100 * (1 + V.VIT.hpup.cap))) <= n, 'vida ' + p.maxHp);
  }
  // Lo que hacen en el combate.
  const p = player({ vit: { protein: 0.1, calcium: 0.2, iron: 0.05, zinc: 0.1, carbos: 0.08 } });
  assert.equal(V.atkK(p, 'physical'), 1.1); assert.equal(V.atkK(p, 'special'), 1.2); assert.equal(V.atkK(p, 'status'), 1);
  assert.equal(V.inK(p, 'physical'), 0.95); assert.equal(V.inK(p, 'special'), 0.9); assert.equal(V.spdK(p), 1.08);
  assert.equal(V.atkK(player(), 'physical'), 1);
});

test('Más PP: +1 de cantidad por toma, por encima del tope de Réplica (EXTRA_MAX), hasta el de la vitamina', () => {
  const id = countMove(), m = atk(id), base = m.count, n = G.Moves.PASSIVE_RULES[m.kind].n;
  const p = player({ slots: [[m]], moves: [m] });
  assert.equal(V.ppTarget(p), m);
  let k = 0;
  while (V.gain(p, 'ppup', 3) > 0 && k++ < 20) V.apply(p, 'ppup', 3, m);
  assert.equal(p.vit.ppup, V.VIT.ppup.cap);
  assert.equal(m.pp, V.VIT.ppup.cap);
  assert.equal(m.count, base + n * m.pp);
  // Con los pasivos ya al tope de Réplica, sigue sumando.
  const full = atk(id); full.pp = 2;
  const P = {}; for (const k2 of G.Moves.passiveKeys(full.kind, 'amt')) P.amt = G.Moves.EXTRA_MAX;
  G.Moves.rebake(full, P);
  const noPP = G.Moves.rebake(atk(id), P).count;
  assert.equal(full.count, noPP + 2 * n, 'Más PP no cuenta para EXTRA_MAX');
});

test('Más PP (bloque U): sólo a un ataque que lance varios, al azar entre ellos; sin ninguno no sale', () => {
  const useful = G.Moves.ALL.filter(d => { const m = G.Moves.instance(d.id, 1); return m && !G.Moves.nonAttacking(m.kind) && V.ppUseful(m); }).map(d => d.id);
  const useless = G.Moves.ALL.find(d => { const m = G.Moves.instance(d.id, 1); return m && !G.Moves.nonAttacking(m.kind) && !V.ppUseful(m); }).id;
  const a = atk(useful[0]), b = atk(useful.find(id => G.Moves.instance(id, 1).kind !== a.kind) || useful[1]), c = atk(useless);
  // Con uno que no sirve y dos que sí: nunca va al que no sirve y va a los dos.
  const p = player({ slots: [[c], [a], [b]], moves: [c, a, b] });
  const hit = new Set();
  const rnd = seeded(5);
  for (let i = 0; i < 40; i++) { const m = V.ppTarget(p, rnd); assert.notEqual(m, c); hit.add(m); }
  assert.equal(hit.size, 2, 'aleatorio entre los que lanzan varios');
  // Si se le pasa el que no sirve, va a otro que sí.
  V.apply(p, 'ppup', 0, c);
  assert.equal(c.pp | 0, 0); assert.equal((a.pp | 0) + (b.pp | 0), 1);
  // Sin ninguno que lance varios: no suma ni se ofrece.
  const q = player({ slots: [[atk(useless)]], moves: [atk(useless)] });
  assert.equal(V.gain(q, 'ppup', 3), 0);
  assert.equal(V.apply(q, 'ppup', 3), 0);
  for (let i = 0; i < 10; i++) assert.ok(!V.offer(q, 7, seeded(i)).some(o => o.id === 'ppup'));
  assert.equal(V.VIT.ppup.cap, 2, 'máximo +2 proyectiles');
});

test('cuántos (1.5, bloque N: todos fijos desde el minuto 0, sin plan por minutos ni reto al azar)', () => {
  // (Bloque L: mapa de 250 × 250, el dueño eligió ×1,5: templos y Kecleon 5, malditos 10. Bloque N: retos 3, Smeargle y
  //  Porygon 1, y 3 sitios del Pokémon perdido y 3 de los Pokémon con monedas.)
  assert.deepEqual(J(E.COUNT), { temple: 5, shop: 5, curse: 10, challenge: 3, egg: 1, smeargle: 1, machine: 1 });
  assert.deepEqual(J(E.SPOTS), { lost: 3, thief: 3 });
  assert.ok(E.COUNT.curse > E.COUNT.temple);
  for (const t in E.COUNT) assert.ok(E.TYPES[t] && !E.TYPES[t].off, t);
  assert.equal(E.makePlan, undefined, 'ya no hay plan por minutos');
  assert.equal(E.WIN, undefined); assert.equal(E.MAX_ALIVE, undefined, 'no se quita ninguno por haber muchos');
});

test('precios: medios, suben con el minuto, la rareza y la repetición; la máquina por escalón', () => {
  const p = player();
  G.Game.st.time = 0;
  assert.equal(E.price(p, 'heal'), 80); assert.equal(E.price(p, 'vitamin', 0), 200); assert.equal(E.price(p, 'item', 0), 300); assert.equal(E.price(p, 'luck'), 250);
  assert.equal(E.price(p, 'item', 3), 660);
  assert.deepEqual([0, 1, 2].map(E.machinePrice), [400, 800, 1200]);
  G.Game.st.time = 600;
  assert.equal(E.price(p, 'heal'), 120, '+5 %/min');
  p.encBuy = { heal: 1 };
  assert.equal(E.price(p, 'heal'), 150, '+25 % la 2.ª vez');
  G.Game.st.time = 0;
});

test('la bolsa: lo que te llevarías a la cuenta, menos lo gastado; comprar y quedarse corto', () => {
  G.Game.st.time = 600;
  const p = player({ kills: 400, bosses: 1, coins: 50, bonusCoins: 1000, coinMul: 1.5 });
  const want = Math.round((120 + 100 + 80 + 50 + 1000) * 1.5);
  assert.equal(E.purse(p), want);
  const e = { type: 'shop' };
  const offers = E.shopOffers(p, e, () => 0.99);
  assert.deepEqual(J(offers.map(o => o.kind).sort()), ['curse', 'item', 'item', 'luck', 'vitamin', 'vitamin'], 'con la vida llena, sin curarte');
  assert.equal(E.shopOffers(p, e), offers, 'la misma visita, lo mismo');
  const it = offers.find(o => o.kind === 'item'), luck = offers.find(o => o.kind === 'luck');
  const gifts = [], pr = E.price(p, 'item', it.r);
  bought.length = 0;
  assert.equal(E.buy(p, it, k => gifts.push(k)), true);
  assert.equal(p.spent, pr); assert.equal(E.purse(p), want - pr); assert.equal(it.sold, true);
  assert.equal(gifts.length, 1); assert.equal(G.Items.parse(gifts[0]).id, it.id);
  assert.equal(bought[0][0], 'item');
  assert.equal(E.buy(p, it, () => {}), false, 'vendido');
  // Suerte: dos por tienda.
  p.bonusCoins = 5000;
  assert.equal(E.buy(p, luck, () => {}), true); assert.equal(E.buy(p, luck, () => {}), true);
  assert.equal(luck.sold, true); assert.ok(Math.abs(G.Fortune.of(p) - 2 * E.LUCK.shop) < 1e-9);
  // Sin dinero, nada.
  const poor = player();
  assert.equal(E.buy(poor, { kind: 'item', id: it.id, r: 0 }, () => {}), false);
  assert.equal(poor.spent, undefined);
  G.Game.st.time = 0;
});

test('Kecleon (1.5, bloque C): 2 objetos distintos que no llevas, 2 vitaminas, suerte y maldición; sin huevos; curarte bajo la mitad', () => {
  assert.ok(!E.CATALOG.some(c => c.kind === 'egg'), 'sin huevos (sólo Chansey)');
  for (let s = 1; s <= 40; s++) {
    const own = G.Items.LIST[s % G.Items.LIST.length].id;
    const p = player({ bonusCoins: 9999, items: [{ id: own, r: 0 }] });
    const o = E.shopOffers(p, { type: 'shop' }, seeded(s)), its = o.filter(x => x.kind === 'item'), vit = o.filter(x => x.kind === 'vitamin');
    assert.equal(its.length, 2); assert.notEqual(its[0].id, its[1].id); assert.ok(its.every(x => x.id !== own), 'que no lleves');
    assert.equal(vit.length, 2); assert.notEqual(vit[0].id, vit[1].id);
    assert.ok(o.some(x => x.kind === 'luck') && o.some(x => x.kind === 'curse'));
    assert.ok(!o.some(x => x.kind === 'heal'), 'con la vida llena, no');
  }
  const hurt = player({ hp: 49 }), ok = player({ hp: 50 });
  assert.ok(E.shopOffers(hurt, { type: 'shop' }).some(x => x.kind === 'heal'), 'por debajo de la mitad, sí');
  assert.ok(!E.shopOffers(ok, { type: 'shop' }).some(x => x.kind === 'heal'), 'justo la mitad, no');
});

test('Kecleon: vínculo de fusión a veces (4 % + 26 % × suerte), 900 (+5 %/min); comprado, un vínculo como el de la grieta', () => {
  assert.equal(E.BOND_P, 0.04); assert.equal(E.BOND_LUCK, 0.26);
  assert.ok(Math.abs(E.bondChance(player()) - 0.04) < 1e-9); assert.ok(Math.abs(E.bondChance(player({ fortune: 1 })) - 0.30) < 1e-9);
  for (const f of [0, 0.5, 1]) {
    let n = 0; const N = 4000, R = seeded(11);
    for (let i = 0; i < N; i++) if (E.shopOffers(player({ fortune: f }), { type: 'shop' }, R).some(x => x.kind === 'bond')) n++;
    assert.ok(Math.abs(n / N - (0.04 + 0.26 * f)) < 0.025, `suerte ${f}: ${n / N}`);
  }
  G.Game.st.time = 0;
  const p = player({ bonusCoins: 2000, bonds: 0, over: 0 });
  assert.equal(E.price(p, 'bond'), 900);
  const o = { kind: 'bond', id: 'bond', r: 0 };
  assert.equal(E.buy(p, o, () => {}), true);
  assert.equal(p.bonds, 1); assert.equal(o.sold, true); assert.equal(p.spent, 900);
  G.Game.st.time = 600; assert.equal(E.price(player(), 'bond'), 1350); G.Game.st.time = 0;
  // No se vende si ya no te serviría (tope de Sobrefusión).
  assert.equal(E.canBuy(player({ bonusCoins: 9999, over: G.Player.OVER_MAX - 1, bonds: 1 }), { kind: 'bond', id: 'bond', r: 0 }), false);
});

test('Smeargle (1.5, bloque C): también los fusionados; sale de su grupo; nunca el último; el 2.º hueco de objeto se queda', () => {
  const a = atk(countMove()), b = { id: 'b', kind: 'aura' }, c = { id: 'c', kind: 'aura' }, d = { id: 'd', kind: 'aura' };
  const p = player({ slots: [[b, c], [a], [d]], active: 2, bonds: 0 });
  p.moves = p.slots.flat();
  assert.deepEqual(E.forgettable(p), [b, c, a, d], 'también los fusionados');
  assert.equal(E.forget(p, b), true);
  assert.deepEqual(p.slots.map(s => s.map(m => m.id)), [['c'], [a.id], ['d']], 'el grupo sigue con los demás');
  assert.equal(p.bonds, 0, 'el vínculo no se devuelve');
  assert.equal(p.slots[p.active], p.slots.find(s => s[0] === d), 'sigue con d');
  assert.equal(E.forget(p, a), true);
  assert.deepEqual(p.moves.map(m => m.id), ['c', 'd']);
  const one = player({ slots: [[a]], active: 0 }); one.moves = [a];
  assert.equal(E.forgettable(one).length, 0);
  assert.equal(E.forget(one, a), false);
  // Romper el grupo de 4: el 2.º hueco de objeto se queda.
  const m4 = ['w', 'x', 'y', 'z'].map(id => ({ id, kind: 'aura' })), e5 = { id: 'e', kind: 'aura' };
  const q = player({ slots: [m4.slice(), [e5]], active: 0, over: 2 });
  q.moves = q.slots.flat();
  assert.equal(q.itemSlots(), 2);
  assert.equal(E.forget(q, m4[1]), true);
  assert.equal(q.fullGroup(), null);
  assert.equal(q.itemSlots(), 2, 'se queda hasta el final');
  assert.equal(q.overK(m4[0]), 1, 'la Sobrefusión no cuenta sin los 4');
  assert.equal(q.over, 2, 'pero no se pierde');
});

test('Porygon: sube un escalón la rareza y cobra; legendario, no', () => {
  G.Game.st.time = 0;
  const p = player({ bonusCoins: 5000, items: [{ id: G.Items.LIST[0].id, r: 0, evo: true }] });
  const it = p.items[0], before = E.purse(p);
  assert.equal(E.upgradeItem(p, it), true);
  assert.equal(it.r, 1); assert.equal(it.evo, true, 'conserva su evolución');
  assert.equal(before - E.purse(p), 400);
  it.r = 3;
  assert.equal(E.upgradeItem(p, it), false);
  const poor = player({ items: [{ id: G.Items.LIST[0].id, r: 0 }] });
  assert.equal(E.upgradeItem(poor, poor.items[0]), false);
  assert.equal(poor.items[0].r, 0);
});

test('suerte: templo 5 %, Kecleon 10 % (×2), reto 15 % (lo decidió el dueño, «media»)', () => {
  assert.deepEqual({ ...E.LUCK }, { temple: 0.05, shop: 0.10, challenge: 0.15 });
  assert.equal(E.LUCK_PER_SHOP, 2);
});

test('pantalla y mando: plantilla Elección, B se va, cartas con el contrato del bot', () => {
  const html = source('dev.html'), ui = source('js/ui/encounter-ui.js'), pad = source('js/ui/pad-ui.js');
  const sec = /<section id="scr-encounter"[\s\S]*?<\/section>/.exec(html)[0];
  assert.match(sec, /class="scr dim fs-scr hidden"/);
  assert.match(sec, /id="enc-cards" class="cards pick-cards" data-nav-row/);
  assert.match(sec, /id="enc-leave"[^>]*data-close[^>]*data-back/);
  assert.match(html, /js\/systems\/encounters\.js/); assert.match(html, /js\/ui\/encounter-ui\.js/);
  assert.match(pad, /'scr-encounter': \{[^}]*back: 'Irse'/);
  for (const k of ['kind', 'id', 'r', 'price']) assert.match(ui, new RegExp('el\\.dataset\\.' + k + ' ='), 'data-' + k);
  assert.match(ui, /classList\.add\('enc-off'\)/);
  const curve = source('tools/curve.cjs');
  assert.match(curve, /kinds\.has\('rarity'\)/, 'el bot usa la máquina');
  assert.match(curve, /pick-card:not\(\.enc-off\)/, 'el bot no pulsa lo que no puede');
  assert.match(curve, /G\.Encounters\.purse\(pl\)/, 'el bot gasta su bolsa');
  for (const f of ['assets/pxl/temple.png', 'assets/pxl/shrine.png']) assert.ok(fs.existsSync(path.join(root, f)), f);
  for (const t of Object.values(E.TYPES)) if (t.art) assert.ok(fs.existsSync(path.join(root, 'assets/pxl', t.art + '.png')), t.art);
});

test('textos en inglés: todos los nuevos', () => {
  const en = {};
  vm.runInContext(source('js/data/lang-en.js'), vm.createContext({ G: { I18n: { add: o => Object.assign(en, o) } } }));
  const keys = new Set();
  for (const f of ['js/systems/encounters.js', 'js/ui/encounter-ui.js']) {
    const s = source(f);
    for (const m of s.matchAll(/(?:G\.T|G\.I18n\.f|fmt)\('([^']+)'/g)) keys.add(m[1]);
    for (const m of s.matchAll(/G\.T\(ok \? '([^']+)' : '([^']+)'\)/g)) { keys.add(m[1]); keys.add(m[2]); }
    for (const m of s.matchAll(/(?:title|leave|act): '([^']+)'/g)) keys.add(m[1]);
  }
  for (const t of Object.values(E.TYPES)) { if (t.act) keys.add(t.act); if (!t.dex) keys.add(t.name); }
  for (const id in V.NAME) if (V.NAME[id] !== 'Zinc') keys.add(V.NAME[id]);
  keys.add('Gastado en la partida');
  const miss = [...keys].filter(k => !/^(Kecleon|Smeargle|Porygon|Chansey)$/.test(k) && en[k] === undefined);
  assert.deepEqual(miss, []);
});
