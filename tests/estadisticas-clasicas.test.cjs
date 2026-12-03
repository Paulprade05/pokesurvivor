// Estadísticas clásicas (1.5, bloque E, js/systems/classic.js): «Ataque 125» en vez de «×2,89».
// Parten del número oficial y suben en la misma proporción que el valor real del juego (sin cambiar nada del
// equilibrio). Aquí: los oficiales guardados, que «sin nada» se vea el oficial, que lo enseñado cuadre con el
// multiplicador de verdad de player.js y que las cartas «antes → después» no toquen al jugador.
// node --test tests/estadisticas-clasicas.test.cjs
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const root = path.join(__dirname, '..');
const source = f => fs.readFileSync(path.join(root, f), 'utf8');

function boot() {
  const ctx = { console, Math };
  ctx.window = ctx;
  ctx.G = {};
  vm.createContext(ctx);
  const run = f => vm.runInContext(source(f), ctx, { filename: f });
  run('js/core/util.js');
  const G = ctx.G;
  Object.assign(G, {
    T: s => s, I18n: { locale: 'es', f: (t, ...x) => x.reduce((a, v) => a.replace('{x}', v), t) },
    Weather: { speedFor: () => 1 }, World: { liquidEffect: () => ({}) }, Judgment: { active: false },
    Moves: { BY_ID: {}, EVO: {}, NO_PASS: {}, poolFor: () => [], nonAttacking: () => false, evoInfo: () => null, passiveKeys: () => [], rebake() {}, rebakeAll() {} },
    Coop: { active: false }, Game: { st: { time: 0 } }
  });
  for (const f of ['js/data/pokedex.js', 'js/data/megas.js', 'js/systems/stats.js', 'js/data/power-budget.js', 'js/entities/player.js',
    'js/systems/levelup.js', 'js/systems/classic.js']) run(f);
  // G.Vitamins vive al principio de encounters.js (lo demás de ese archivo no hace falta).
  const enc = source('js/systems/encounters.js');
  vm.runInContext(enc.slice(enc.indexOf('G.Vitamins = (() => {'), enc.indexOf('G.Encounters = (() => {')), ctx, { filename: 'encounters.js' });
  return G;
}
const G = boot(), C = G.Classic;

/** Un G.Player sin sprites (sólo lo que usan los stats), de la fase mon. */
function player(mon, perks = {}) {
  const pl = Object.create(G.Player.prototype);
  Object.assign(pl, {
    mon, form: mon.form || mon.dex, atkMul: perks.atkMul || 1, spdMul: perks.spdMul || 1, dmgReduce: perks.dmgReduce || 0,
    maxHp: mon.hp + (perks.hp || 0), baseSpd: mon.spd, baseAtk: mon.atk, slowT: 0, inLiquid: false, abil: null, over: 0, moves: [], statsTaken: {},
    buffs: { atk: { n: 0, amount: 0 }, patk: { n: 0, amount: 0 }, satk: { n: 0, amount: 0 }, spd: { n: 0, amount: 0 }, def: { n: 0, amount: 0 }, regen: { n: 0, amount: 0 } }
  });
  pl.hp = pl.maxHp;
  return pl;
}
/** Como G.Mons.formFor: una copia con la naturaleza (+10 % up, −10 % down). */
function withNature(dex, up, down) {
  const base = G.DEX_BY[dex], m = Object.assign({}, base);
  if (up) m[up] = base[up] * 1.1;
  if (down) m[down] = base[down] * 0.9;
  m.atk = Math.max(m.pa, m.sa); m.dex = dex; m.form = dex;
  return m;
}

test('los seis oficiales están guardados (PokeAPI) y las defensas del juego son las oficiales', () => {
  assert.deepEqual([...G.DEX_BY[6].st], [78, 84, 78, 109, 85, 100], 'Charizard');
  assert.deepEqual([...G.DEX_BY[25].st], [35, 55, 40, 50, 50, 90], 'Pikachu');
  assert.deepEqual([...G.DEX_BY[242].st], [255, 10, 10, 75, 135, 55], 'Blissey');
  for (const p of G.DEX) {
    assert.equal(p.st.length, 6, p.name);
    assert.equal(p.st[2], p.df, p.name + ' Defensa');
    assert.equal(p.st[4], p.sd, p.name + ' Def. Esp.');
    // Los números del juego salen de los oficiales con las fórmulas de tools/fetch_pokedex.py.
    // (Python redondea los ,5 al par: Metapod 92,5 → 92.)
    assert.ok(Math.abs(p.hp - (70 + p.st[0] * 0.45)) <= 0.5 + 1e-9, p.name + ' PS');
    assert.ok(Math.abs(p.spd - (78 + p.st[5] * 0.42)) <= 0.5 + 1e-9, p.name + ' Velocidad');
  }
});

test('redondeo normal: desde ,5 hacia arriba', () => {
  assert.equal(C.round(2.5), 3);
  assert.equal(C.round(242.49), 242);
  assert.equal(C.round(242.5), 243);
});

test('sin nada (Pokédex, sin naturaleza ni Mejoras) se ve el número oficial, en todos', () => {
  for (const p of G.DEX) {
    const s = C.ofMon(p, {});
    assert.deepEqual([...C.KEYS].map(k => s[k]), [...p.st], p.name);
  }
  for (const id in G.MEGA) {
    const s = C.ofMon(G.MEGA[id], {});
    assert.deepEqual([...C.KEYS].map(k => s[k]), [...G.MEGA[id].st], G.MEGA[id].name[0]);
  }
});

test('el ejemplo de la propuesta: Charizard con su At. Esp. de ×1,30 a ×2,89 enseña 242', () => {
  const pl = player(withNature(6), { atkMul: 2.89 / 1.3 });
  assert.equal(C.of(pl).sa, 242);
});

test('lo enseñado cuadra con el multiplicador real de player.js (Mejoras, cartas, naturaleza y vitaminas)', () => {
  const raw = G.DEX_BY[6];
  const ref = player(withNature(6));                    // sin nada (Charizard de la Pokédex, naturaleza neutra)
  const pl = player(withNature(6, 'sa', 'pa'), { atkMul: 1.4, spdMul: 1.24, hp: 80, dmgReduce: 0.16 });
  pl.vit = { protein: 0.08, calcium: 0.12, iron: 0.06, zinc: 0.1, carbos: 0.09 };
  pl.addMaxHp(60);
  const c = C.of(pl);
  const sa = pl.atkFor({ cat: 'special' }) / ref.atkFor({ cat: 'special' });
  const pa = pl.atkFor({ cat: 'physical' }) / ref.atkFor({ cat: 'physical' });
  assert.equal(c.sa, C.round(raw.st[3] * sa), 'At. Esp. = oficial × (multiplicador de ahora / sin nada)');
  assert.equal(c.pa, C.round(raw.st[1] * pa), 'Ataque');
  assert.equal(c.spd, C.round(raw.st[5] * pl.spd / ref.spd), 'Velocidad');
  assert.equal(c.hp, C.round(raw.st[0] * pl.maxHp / ref.maxHp), 'PS');
  // Defensa: sube lo que baja el daño que recibes (lo mismo que multiplica hurt(): su defensa, Hierro y la reducción).
  const inNow = cat => G.Stats.taken(pl.mon, cat) * G.Vitamins.inK(pl, cat) * (1 - pl.dmgReduce);
  assert.equal(c.df, C.round(raw.st[2] * G.Stats.taken(raw, 'physical') / inNow('physical')), 'Defensa');
  assert.equal(c.sd, C.round(raw.st[4] * G.Stats.taken(raw, 'special') / inNow('special')), 'Def. Esp.');
  assert.ok(c.sa > c.pa && c.df > raw.st[2] && c.spd > raw.st[5], 'todo sube');
});

test('las danzas (pasajeras) no cambian el número, como en la ficha de los juegos', () => {
  const pl = player(withNature(6));
  const a = C.of(pl);
  pl.buffs.satk = { n: 5, amount: 0.08 }; pl.buffs.spd = { n: 3, amount: 0.06 };
  assert.equal(JSON.stringify(C.of(pl)), JSON.stringify(a));
});

test('al megaevolucionar parte del oficial de la mega', () => {
  const mg = Object.assign({}, G.MEGA[10035], { dex: 6, form: 10035 });       // Mega-Charizard Y
  const pl = player(mg);
  assert.equal(C.of(pl).sa, 159);
});

test('cartas «antes → después»: Potencia, Coraza, Vigor y vitaminas, sin tocar al jugador', () => {
  const pl = player(withNature(6));
  pl.moves = [{ cat: 'special' }, { cat: 'special' }, { cat: 'physical' }];
  pl.statsTaken = { atk: 2 };
  pl.atkMul = 1.2;
  const before = JSON.stringify([pl.atkMul, pl.maxHp, pl.hp, pl.dmgReduce, pl.statsTaken, pl.vit]);
  const pot = C.cardDelta(pl, 'atk');
  assert.equal(pot.length, 1);
  assert.equal(pot[0].k, 'sa', 'el lado de la mayoría de tus ataques');
  assert.equal(pot[0].a, C.of(pl).sa);
  assert.equal(pot[0].b, C.round(109 * 1.2 * (1 + 0.1 * 3) / (1 + 0.1 * 2)), 'Potencia: +10 % de lo de partida');
  const cor = C.cardDelta(pl, 'def');
  assert.deepEqual([...cor.map(x => x.k)], ['df', 'sd']);
  assert.ok(cor.every(x => x.b > x.a));
  const vig = C.cardDelta(pl, 'hp');
  assert.equal(vig[0].b, C.round(78 * (pl.maxHp + 20) / 105));
  const cal = C.vitDelta(pl, 'calcium', 3);
  assert.equal(cal[0].k, 'sa');
  assert.ok(cal[0].b > cal[0].a);
  assert.equal(C.cardDelta(pl, 'cd').length, 0, 'Reflejos no tiene número clásico');
  assert.equal(C.vitDelta(pl, 'ppup', 0).length, 0);
  assert.equal(JSON.stringify([pl.atkMul, pl.maxHp, pl.hp, pl.dmgReduce, pl.statsTaken, pl.vit]), before, 'el jugador no cambia');
});

test('el formato «antes → después» admite textos (para los decimales del bloque F)', () => {
  const h = C.change('Proyectiles', '2', '3¼', { up: 1, extra: '<i class="q"></i>' });
  assert.match(h, /<b class="cl-a">2<\/b>.*→.*<b class="cl-b">3¼<\/b><i class="q"><\/i>/);
  assert.match(C.change('Ataque', 84, 92), /class="cl-ch up"/);
  assert.equal(C.box([]), '');
  assert.match(C.box([{ k: 'sa', a: 211, b: 230 }]), /At\. Esp\..*211.*230/);
});
