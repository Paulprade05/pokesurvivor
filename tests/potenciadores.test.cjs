// 1.5, bloque G (03-12-2026): Danza Dragón con pilas nuevas (decidido por el dueño: ataque 3 → 5, velocidad 2 → 4;
// evolucionada 6 / 5 y 5 pilas de Defensa o Def. Esp. —la misma defensa— o At. Esp. al azar) y Danza Espada y Maquinación
// como ella (3 → 5 pilas, 11 % por pila; evolucionadas 6). Con moves.js y combat.js de verdad en vm (como tools/balance.cjs).
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const source = f => fs.readFileSync(path.join(__dirname, '..', f), 'utf8');

const any = () => new Proxy(function () {}, { get: (t, k) => (k === Symbol.toPrimitive ? () => 0 : any()), apply: () => any() });
function load() {
  const sandbox = { G: {}, console, Math, performance: { now: () => 0 } };
  sandbox.window = sandbox;
  vm.createContext(sandbox);
  for (const f of ['js/core/util.js', 'js/core/registro.js', 'js/data/types.js', 'js/systems/stats.js', 'js/data/moves.js',
                   'js/data/power-budget.js', 'js/systems/levelup.js', 'js/entities/projectile.js', 'js/systems/combat.js']) {
    vm.runInContext(source(f), sandbox, { filename: f });
  }
  const G = sandbox.G;
  G.FX = any(); G.Audio = any(); G.Camera = any(); G.VFX = { forMove: () => ({}) };
  G.Coop = { active: false }; G.Game = { st: { time: 0 } }; G.EnemyMgr = { all: () => [], queryCircle: () => [] };
  return G;
}
const G = load();
const at = (id, lvl, evo) => { const m = G.Moves.instance(id, lvl); if (evo) G.Moves.evolve(m); return m; };
const r2 = v => Math.round(v * 100) / 100;
const J = x => JSON.parse(JSON.stringify(x));          // (los objetos del vm son de otro «reino»)

/** Un jugador de juguete con los potenciadores de player.js (cada origen sus pilas; ver Player.addBuff). */
function player(m) {
  const b = () => ({ n: 0, t: 0, amount: 0, src: [] });
  return {
    x: 0, y: 0, r: 12, bodyH: 30, aim: 0, hp: 100, maxHp: 100, dead: false, cdMul: 1, abil: null, swapLock: 0,
    moves: [m], slots: [[m]], activeGroup() { return this.slots[0]; }, cast() {},
    buffs: { atk: b(), patk: b(), satk: b(), spd: b(), def: b(), regen: b() },
    addBuff(stat, amount, dur, max, src) {
      const B = this.buffs[stat];
      if (!B) return;
      let s = B.src.find(o => o.id === src);
      if (!s) B.src.push(s = { id: src, n: 0, t: 0, amount: 0 });
      s.amount = amount; s.n = Math.min(max, s.n + 1); s.t = dur;
      B.n = B.src.reduce((a, o) => a + o.n, 0);
    }
  };
}
const stacks = (pl, stat) => pl.buffs[stat].n;
/** 20 s de partida: el ataque se lanza solo con su recarga (combat.js de verdad: tick → MECH['dragon-dance'].cast). */
function play(pl) { for (let i = 0; i < 200; i++) G.Combat.tick(0.1, pl, i * 0.1); }

test('Danza Dragón: pilas de ataque y velocidad por nivel (3/2 → 4/2 → 4/3 → 5/3 → 5/4) y evolucionada 6/5 + 5', () => {
  const want = [[3, 2], [4, 2], [4, 3], [5, 3], [5, 4]];
  want.forEach(([a, s], i) => {
    const m = at('dragon-dance', i + 1);
    assert.deepEqual([m.stacks, m.stacks2], [a, s], 'nivel ' + (i + 1));
  });
  const V = G.PowerBudget.V15.DRAGON_DANCE, m5 = at('dragon-dance', 5), e = at('dragon-dance', 5, true);
  assert.deepEqual([at('dragon-dance', 1).stacks, m5.stacks], J(V.atk));
  assert.deepEqual([at('dragon-dance', 1).stacks2, m5.stacks2], J(V.spd));
  assert.deepEqual([e.stacks, e.stacks2, e.stacks3], [V.evo.atk, V.evo.spd, V.evo.other]);
  // Con la potencia por pila de siempre: nivel 5, ataque ×1,78 (antes ×2,10) y velocidad ×1,47 (antes ×1,82).
  assert.equal(r2(1 + m5.stacks * m5.amount), 1.78);
  assert.equal(r2(1 + m5.stacks2 * m5.amount * m5.k2), 1.47);
  assert.equal(r2(1 + at('dragon-dance', 1).stacks * 0.08), 1.24);
});

test('Danza Dragón en combate: nunca pasa de sus pilas y, evolucionada, la del azar se queda toda la partida', () => {
  const m = at('dragon-dance', 2), pl = player(m);
  play(pl);
  assert.equal(stacks(pl, 'patk'), m.stacks);
  assert.equal(stacks(pl, 'spd'), m.stacks2);
  assert.equal(stacks(pl, 'satk') + stacks(pl, 'def'), 0, 'sin evolucionar, sólo ataque y velocidad');

  const seen = { def: 0, satk: 0 };
  for (let run = 0; run < 300; run++) {
    const e = at('dragon-dance', 5, true), p = player(e);
    play(p);
    assert.equal(stacks(p, 'patk'), 6); assert.equal(stacks(p, 'spd'), 5);
    assert.ok(e.dd3 === 'def' || e.dd3 === 'satk', e.dd3);
    assert.equal(stacks(p, e.dd3), 5);
    assert.equal(stacks(p, e.dd3 === 'def' ? 'satk' : 'def'), 0, 'sólo una de las dos, la misma en cada uso');
    seen[e.dd3]++;
  }
  // Defensa o Def. Esp. (la misma) 2 de cada 3; At. Esp. 1 de cada 3.
  assert.ok(seen.def > 160 && seen.def < 240, JSON.stringify(seen));
});

test('Danza Espada y Maquinación como Danza Dragón: 3 → 5 pilas, ×1,33 → ×2,08; evolucionadas 6 pilas', () => {
  for (const id of ['swords-dance', 'nasty-plot']) {
    const a = at(id, 1), b = at(id, 5);
    assert.deepEqual([a.stacks, b.stacks], [3, 5], id);
    assert.equal(r2(1 + a.stacks * a.amount), 1.33, id);
    assert.equal(r2(1 + b.stacks * b.amount), 2.08, id);
  }
  assert.equal(at('swords-dance', 5, true).stacks, 6);
  assert.ok(/pl\.addBuff\('satk', m\.amount, 8, 1, 'geomancy'\)/.test(source('js/systems/combat.js')), 'Geocontrol: 1 pila de golpe');
});

test('cartas «antes → después» de los potenciadores (G.Moves.buffRows)', () => {
  const m = at('dragon-dance', 1);
  const rows = G.Moves.buffRows(m);
  assert.deepEqual(J(rows.map(r => [r.k, r.a[0], r.b[0]])), [['patk', 3, 4], ['spd', 2, 2]]);
  const ev = G.Moves.buffRows(at('dragon-dance', 5), true);
  assert.deepEqual(J(ev.map(r => [r.k, r.a[0], r.b[0]])), [['patk', 5, 6], ['spd', 4, 5], ['dd3', 0, 5]]);
  assert.deepEqual(J(G.Moves.buffRows(at('dragon-dance', 5))), [], 'al máximo no hay siguiente carta');
  assert.deepEqual(J(G.Moves.buffRows(at('ember', 1))), [], 'sólo potenciadores');
  assert.deepEqual(J(G.Moves.buffRows(G.Moves.BY_ID['swords-dance'])), [], 'la definición (carta de nuevo), no');
  const sd = G.Moves.buffRows(at('swords-dance', 2));
  assert.deepEqual(J(sd.map(r => [r.k, r.a[0], r.b[0], r2(r.a[1]), r2(r.b[1])])), [['patk', 4, 4, 0.44, 0.62]]);
});

test('textos nuevos en inglés', () => {
  const en = source('js/data/lang-en.js');
  for (const s of ['+1 pila de ataque', '+1 pila de velocidad y +40% potencia', '+1 pila de ataque y +50% duración', '({x} pilas)',
                   '{x} pilas', 'Defensa o At. Esp.', G.Moves.BY_ID['dragon-dance'].desc, G.Moves.BY_ID['ancient-power'].desc,
                   G.Moves.EVO['dragon-dance'][2].t, G.Moves.EVO['swords-dance'][2].t, G.Moves.EVO['nasty-plot'][2].t]) {
    assert.ok(en.includes(JSON.stringify(s).slice(1, -1)) || en.includes(`'${s}'`), s);
  }
});
