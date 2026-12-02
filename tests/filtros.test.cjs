// Filtros de las listas (28-11-2026, js/ui/filters.js): «filtrar por cualquier cosa» en la Pokédex, el Compendio y
// «Elige Pokémon» de Mejoras; la Pokédex se abre siempre en «Todas».
// node --test tests/filtros.test.cjs
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const root = path.join(__dirname, '..');
const source = f => fs.readFileSync(path.join(root, f), 'utf8');

function boot() {
  const store = {};
  const ctx = {
    G: {}, console, setTimeout, clearTimeout, setInterval, clearInterval, Math,
    localStorage: { getItem: k => (k in store ? store[k] : null), setItem: (k, v) => { store[k] = String(v); }, removeItem: k => { delete store[k]; },
      key: i => Object.keys(store)[i], get length() { return Object.keys(store).length; } },
    location: { protocol: 'file:', hostname: '', href: 'file:///x', search: '' },
    navigator: { onLine: true, language: 'es' },
    document: { addEventListener() {}, visibilityState: 'visible', hidden: false },
    addEventListener() {}, removeEventListener() {}
  };
  ctx.window = ctx;
  vm.createContext(ctx);
  for (const f of ['js/core/util.js', 'js/data/pokedex.js', 'js/data/sprites-meta.js', 'js/core/db.js', 'js/data/moves.js',
    'js/data/natures.js', 'js/data/abilities.js', 'js/data/tms.js', 'js/data/evolutions.js', 'js/data/families.js',
    'js/data/starters.js', 'js/data/upgrades.js', 'js/data/megas.js', 'js/data/shop.js', 'js/systems/mons.js', 'js/systems/gacha.js',
    'js/ui/filters.js']) {
    vm.runInContext(source(f), ctx, { filename: f });
  }
  ctx.G.Sprites = { hasShiny: () => false };
  return ctx.G;
}
const G = boot();
const F = G.Filt;
const finals = () => G.Fam.FINALS.map(d => G.DEX_BY[d]);
const run = (f, o = { names: 'all' }) => [...F.monFilter(finals(), Object.assign(F.mon0(), f), o).map(p => p.dex)];
// (Una partida a mano: tres Pokémon, Charizard shiny y Mewtwo favorito.)
const SAVE = { owned: { 6: { at: 2 }, 150: { at: 5 }, 128: { at: 1 } }, shiny: { 6: { at: 1 } }, dfav: { 150: 1 }, pjudg: {}, pused: { 128: 9 } };
G.DB = { save: SAVE, isFav: d => !!SAVE.dfav[d] };

test('tipos: con dos, los que tienen los dos', () => {
  const ff = run({ types: new Set(['fire', 'flying']) });
  assert.ok(ff.includes(6), 'Charizard');
  assert.ok(!ff.includes(59), 'Arcanine no vuela');
  assert.ok(ff.every(d => G.DEX_BY[d].types.includes('fire') && G.DEX_BY[d].types.includes('flying')));
  assert.ok(run({ types: new Set(['fire']) }).includes(59));
});

test('región, rareza, tengo / me faltan, marcas', () => {
  assert.ok(run({ gen: 1 }).every(d => G.DEX_BY[d].gen === 1));
  assert.deepEqual(run({ status: 'own' }).sort((a, b) => a - b), [6, 128, 150]);
  assert.ok(!run({ status: 'miss' }).includes(6));
  assert.ok(run({ rar: new Set([5]) }).every(d => G.DEX_BY[d].rarity === 5));
  assert.deepEqual(run({ tags: new Set(['shiny']) }), [6]);
  assert.deepEqual(run({ tags: new Set(['fav']) }), [150]);
  const leg = run({ tags: new Set(['leg']) });
  assert.ok(leg.includes(150) && leg.every(d => G.DEX_BY[d].leg));
  assert.ok(run({ tags: new Set(['starter']) }).includes(6), 'Charizard viene de un inicial');
  assert.ok(run({ tags: new Set(['mega']) }).includes(6), 'Charizard tiene mega');
});

test('fases de evolución, cómo ataca y total de estadísticas', () => {
  const three = run({ evo: '3' }), one = run({ evo: '1' });
  assert.ok(three.includes(6) && !three.includes(128));
  assert.ok(one.includes(128) && !one.includes(6), 'Tauros no evoluciona');
  assert.ok(run({ style: 'phys' }).every(d => G.DEX_BY[d].pa > G.DEX_BY[d].sa));
  assert.ok(run({ bst: 600 }).every(d => G.DEX_BY[d].bst >= 600));
  assert.ok(run({ bst: 600 }).includes(150));
});

test('búsqueda por palabras: nombre, número, tipo, región, ataque, habilidad', () => {
  assert.ok(run({ q: 'charmander' }).includes(6), 'por su preevolución');
  assert.deepEqual(run({ q: '#6' }), [6]);
  assert.deepEqual(run({ q: '4' }), [6], 'el número de su preevolución');
  const fl = run({ q: 'lanzallamas' });
  assert.ok(fl.includes(6) && fl.length > 10, 'quien puede llevar Lanzallamas');
  assert.ok(run({ q: 'fuego kanto' }).every(d => G.DEX_BY[d].gen === 1 && G.DEX_BY[d].types.includes('fire')));
  const ab = G.ABIL[G.DEX_ABIL[6][0]];
  assert.ok(run({ q: (Array.isArray(ab) ? ab[0] : ab).toLowerCase() }).includes(6), 'por habilidad');
  assert.ok(run({ q: 'legendario' }).includes(150));
  assert.deepEqual(run({ q: 'zzzzqq' }), []);
});

test('de los que no tienes no se busca el nombre (Pokédex); en el Compendio, sí', () => {
  assert.ok(!run({ q: 'pikachu' }, { names: 'own' }).length, 'Pikachu no es tuyo: en silueta');
  assert.ok(run({ q: 'pikachu' }, { names: 'all' }).length);
  assert.ok(run({ q: 'charizard' }, { names: 'own' }).includes(6));
  assert.ok(run({ q: 'eléctrico' }, { names: 'own' }).length > 10, 'el tipo sí');
});

test('orden: estadísticas, nombre, recientes, más usados; y el número que se enseña', () => {
  const l = F.monSort(finals(), 'bst');
  for (let i = 1; i < l.length; i++) assert.ok(l[i - 1].bst >= l[i].bst);
  const sp = F.monSort(finals(), 'spd');
  assert.ok(sp[0].spd >= sp[sp.length - 1].spd);
  assert.equal(F.monSort(finals(), 'new')[0].dex, 150);
  assert.equal(F.monSort(finals(), 'used')[0].dex, 128);
  const nm = F.monSort(finals(), 'name', { ownFirst: true });
  assert.ok([6, 128, 150].includes(nm[0].dex) && [6, 128, 150].includes(nm[2].dex), 'los tuyos primero');
  assert.equal(F.statOf(G.DEX_BY[150], 'bst'), String(G.DEX_BY[150].bst));
  assert.equal(F.statOf(G.DEX_BY[150], 'num'), '');
});

test('lo puesto y quitarlo (la fila con ✕ y «Limpiar»)', () => {
  const g = F.MON_GROUPS(), f = Object.assign(F.mon0(), { types: new Set(['fire']), gen: 1, evo: '3' });
  const a = F.active(g, f);
  assert.deepEqual([...a.map(x => x.k)], ['types', 'gen', 'evo']);
  F.drop(g, f, 'types', 'fire');
  assert.equal(f.types.size, 0);
  F.drop(g, f);
  assert.equal(F.active(g, f).length, 0);
  assert.equal(f.gen, 0);
  assert.ok(!F.MON_GROUPS({ status: false }).some(x => x.k === 'status'), 'Elige Pokémon: sólo los tuyos');
});

test('rápido con todos: 40 búsquedas y filtros sobre la Pokédex entera', () => {
  run({ q: 'a' });                                   // (el índice se hace la primera vez)
  const t0 = Date.now();
  for (const q of ['fuego', 'lanzallamas', 'kanto agua', 'legendario', 'rayo', 'mega', 'pika', '#25'])
    for (let i = 0; i < 5; i++) run({ q, types: new Set(i % 2 ? ['water'] : []), rar: new Set(i % 3 ? [] : [4, 5]) });
  assert.ok(Date.now() - t0 < 1500, (Date.now() - t0) + ' ms');
});

test('pantallas: hoja de filtros y «Elige Pokémon» con plantilla; la Pokédex sin el panel viejo y siempre en «Todas»', () => {
  const html = source('dev.html');
  for (const id of ['scr-filt', 'scr-mpick']) {
    const i = html.indexOf('<section id="' + id + '"');
    assert.ok(i >= 0, id);
    const sec = html.slice(i, i + html.slice(i).search(/\n<\/section>/));
    assert.match(sec.slice(0, sec.indexOf('>')), /\bfs-scr\b/);
    assert.match(sec, /data-nav[\s>]/);
    assert.match(sec, /class="fs-bar"/);
    assert.match(sec, /data-back/);
  }
  assert.ok(html.indexOf('<section id="scr-filt"') > html.indexOf('<section id="scr-mpick"'), 'la hoja, por encima');
  assert.ok(html.indexOf('js/ui/filters.js') < html.indexOf('js/ui/compendium-ui.js'));
  assert.doesNotMatch(html, /id="dex-panel"|id="dex-type"|id="dex-gen"/);
  assert.match(html, /id="dex-act"/);
  assert.match(html, /id="cmp-act"/);
  const menu = source('js/ui/menu.js');
  assert.match(menu, /if \(first\) \{[^}]*dexF\.gen = 0;/, 'al abrir, «Todas»');
  assert.match(menu, /G\.Filt\.pickMon\(/, 'Mejoras elige con «Elige Pokémon»');
  const pad = source('js/ui/pad-ui.js');
  assert.match(pad, /'scr-filt':/);
  assert.match(pad, /'scr-mpick':/);
  assert.match(pad, /#cmp-more/);
  assert.match(source('js/ui/ui.js'), /'scr-mpick', 'scr-filt'\]/);
});
