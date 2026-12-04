// (1.5, bloque M) Auditoría de pantallas: lo que se arregló, para que no vuelva.
// node --test tests/pantallas.test.cjs
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const root = path.join(__dirname, '..');
const source = f => fs.readFileSync(path.join(root, f), 'utf8');
const css = source('css/style.css').replace(/\/\*[\s\S]*?\*\//g, '');

/** Los bloques @media con esta condición exacta: su texto de dentro. */
function media(cond) {
  const out = [];
  let i = 0;
  const head = '@media ' + cond;
  while ((i = css.indexOf(head, i)) >= 0) {
    let j = css.indexOf('{', i) + 1, d = 1;
    const a = j;
    while (d && j < css.length) { if (css[j] === '{') d++; else if (css[j] === '}') d--; j++; }
    out.push(css.slice(a, j - 1));
    i = j;
  }
  return out;
}
/** Las declaraciones de la regla con este selector exacto dentro de un trozo de CSS. */
function rule(text, sel) {
  const re = new RegExp('(?:^|[}\\s])' + sel.replace(/[.*+?^${}()|[\]\\]/g, '\\$&') + '\\s*\\{([^}]*)\\}', 'g');
  return [...text.matchAll(re)].map(m => m[1]).join(';');
}

test('rama con muchas evoluciones (Eevee, 8): en el ordenador las cartas de la rejilla no llevan el alto mínimo', () => {
  const desk = media('(min-width: 600px) and (min-height: 521px)').find(b => b.includes('.t-pick .card.pick-card'));
  assert.ok(desk, 'bloque del ordenador de la plantilla «Elección»');
  assert.match(rule(desk, '.t-pick .card.pick-card'), /min-height:\s*min\(/, 'las de nivel siguen altas');
  // Va después (gana a la de arriba) y deja el alto a lo que pida la carta: dos filas de 4 caben en 720 px.
  const a = desk.indexOf('.t-pick .card.pick-card'), b = desk.indexOf('.t-pick .evo-cards.many .card.pick-card');
  assert.ok(b > a, 'regla de las muchas, detrás');
  assert.match(rule(desk, '.t-pick .evo-cards.many .card.pick-card'), /min-height:\s*0/);
  // evo-ui.js pone .many con más de 3 ramas.
  assert.match(source('js/ui/evo-ui.js'), /classList\.toggle\('many', opts\.length > 3\)/);
});

test('Mejoras en el móvil tumbado: la columna del Pokémon mide lo que la hoja por dentro (no la pantalla)', () => {
  const land = media('(max-height: 520px)').filter(b => /\.upg-mon\s*\{/.test(b));
  assert.ok(land.length, 'bloque del móvil tumbado');
  const mon = land.map(b => rule(b, '.upg-mon')).join(';');
  assert.match(mon, /max-height:\s*100cqh/);
  assert.doesNotMatch(mon, /66px/, 'sin «pantalla − 66 px»: medía más que la hoja y cortaba «Planear build»');
  assert.match(mon, /overflow-y:\s*auto/, 'si no cabe, se desliza');
  assert.match(land.map(b => rule(b, '.upg-box .upg-body')).join(';'), /container-type:\s*size/, 'cqh necesita el contenedor');
});

test('ficha de entrenador: las fichas de las marcas caben «Achievements» (inglés)', () => {
  const m = rule(css, '.tc-stats').match(/minmax\((\d+)px/);
  assert.ok(m, 'minmax de .tc-stats');
  // Icono 34 + hueco 8 + relleno 14 + borde 2 = 58 px; «Achievements» en negrita pequeña mide ~74 px (1280×720).
  assert.ok(+m[1] - 58 >= 75, 'ficha de ' + m[1] + ' px: el nombre sale cortado');
});

/** pad-ui.js con un G.Pad y un documento de mentira: la pantalla de arriba tiene su barra .fs-bar[data-auto]. */
function bootBar(ctx) {
  const bar = { innerHTML: '', hasAttribute: a => a === 'data-auto', getClientRects: () => [1] };
  const scr = { classList: { contains: c => c === 'fs-scr' }, querySelector: s => (s === '.fs-bar' ? bar : null) };
  const made = [];
  const document = {
    body: { classList: { contains: c => c === 'pad' }, appendChild: e => made.push(e) },
    getElementById: id => (id === 'scr-dex' ? scr : null),
    createElement: () => ({ setAttribute() {}, classList: { toggle() {} } }),
    querySelectorAll: () => []
  };
  let fn = null;
  const g = { Pad: { context: () => ctx, glyph: a => '[' + a + ']', on: f => { fn = f; }, backTarget: () => null }, T: s => s };
  const c = { G: g, document, setInterval: () => 0, clearInterval() {} };
  vm.createContext(c);
  vm.runInContext(source('js/ui/pad-ui.js'), c, { filename: 'pad-ui.js' });
  return { P: g.PadUI, bar, made, tick: () => fn(true) };
}
const strip = h => h.replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ').trim();

test('desplegable abierto con mando: sus pistas van en la barra de la pantalla, no en otra encima', () => {
  const b = bootBar({ mode: 'list', top: 'scr-dex', dialog: '' });
  assert.equal(b.P.html(), '', 'sin la barra general (#pad-bar) encima de la de la pantalla');
  b.tick();
  const t = strip(b.bar.innerHTML);
  for (const k of ['Mover', '[ok] Elegir', '[back] Cerrar', 'De 8 en 8']) assert.ok(t.includes(k), k + ' en: ' + t);
  assert.ok(!/Ver ficha|Filtros|Atrás/.test(t), 'ya no dice lo de la pantalla: ' + t);
  // Sin pantalla con barra (un desplegable suelto): la barra general, como antes.
  assert.match(strip(bootBar({ mode: 'list' }).P.html()), /\[ok\] Elegir/);
  // gamepad.js dice qué pantalla hay debajo también con el desplegable abierto.
  assert.match(source('js/core/gamepad.js'), /G\.Dropdown\.open\) return \{ mode: 'list', top: \(topScreen\(\) \|\| \{\}\)\.id/);
});

test('«Colocar los botones»: cada etiqueta se queda dentro de la pantalla', () => {
  const js = source('js/ui/layout-ui.js');
  const a = js.indexOf('function paint()'), b = js.indexOf('function save()');
  const paint = js.slice(a, b);
  // Tras colocar las piezas (la de «Abrir cofre», la última), se mira cada etiqueta y se mete dentro si se sale.
  assert.ok(paint.indexOf(".querySelectorAll('.lay-tag')") > paint.indexOf("place('open'"), 'después de colocar');
  assert.match(paint, /b\.left < m \? m - b\.left : b\.right > w - m \? w - m - b\.right : 0/);
  assert.match(paint, /marginLeft = dx \/ G\.UIScale\.k/, 'en los píxeles del editor (con zoom)');
});
