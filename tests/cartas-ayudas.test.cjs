// Bloque 5 del cuestionario (11-12-2026): cartas simples o detalladas con sinergia, dureza real de la dificultad,
// coste real de Kecleon, ficha de poder en la Pokédex y tablón «Ir a…» en la plaza de la aldea.
const test = require('node:test'), assert = require('node:assert'), fs = require('fs'), path = require('path'), vm = require('vm');
const read = f => fs.readFileSync(path.join(__dirname, '..', f), 'utf8');

test('cartas: ajuste «cards» simple de serie y en Ajustes › Juego', () => {
  assert.match(read('js/core/settings.js'), /cards: 'simple'/);
  assert.match(read('js/ui/settings-ui.js'), /choice\('cards', \[\['simple', 'Simples'\], \['detail', 'Detalladas'\]\]/);
  const ui = read('js/ui/run-ui.js');
  assert.match(ui, /function evoMini\(/, 'línea corta de sinergia');
  // La sinergia sale siempre (antes, sólo si ya llevabas la pasiva).
  assert.doesNotMatch(ui, /ev\.has \|\| ev\.ready \|\| ev\.blocked\) \? evoHtml/);
});

test('ayudas: dureza real, coste de Kecleon y ficha de poder', () => {
  assert.match(read('js/ui/mode-ui.js'), /function hardness\(lv\)/);
  assert.match(read('js/ui/encounter-ui.js'), /Te llevarás \{x\} a la cuenta/);
  assert.match(read('js/ui/menu.js'), /function powerSheet\(dex\)/);
});

test('aldea: el tablón de la plaza abre «Ir a…»', () => {
  const c = vm.createContext({ G: {}, Math });
  vm.runInContext(read('js/data/village.js'), c);
  const p = c.G.VILLAGE.PLACES.find(x => x.id === 'quick');
  assert.ok(p && p.go === 'quick' && p.look.kind === 'board');
  const P = c.G.VILLAGE.PLAZA;
  assert.ok(Math.hypot(p.x - P.x, p.y - P.y) <= P.r, 'en la plaza');
  assert.match(read('js/world/village.js'), /what === 'quick'\) setQuick\(true\)/);
});

test('textos nuevos en inglés', () => {
  const en = {};
  vm.runInContext(read('js/data/lang-en.js'), vm.createContext({ G: { I18n: { add: o => Object.assign(en, o) } } }));
  for (const k of ['Cartas de nivel', 'Simples', 'Detalladas', 'Vida enemigos', 'Daño enemigos', 'Aparición', 'Vida jefes',
    'Te llevarás {x} a la cuenta (−{x})', 'Ficha de poder', 'Total de estadísticas', 'Oficiales', 'Tus Mejoras',
    'Mejoras compradas: {x} de {x} niveles', 'Tablón de la aldea', 'Atajos a cualquier sitio']) assert.ok(en[k], 'falta en inglés: ' + k);
});
