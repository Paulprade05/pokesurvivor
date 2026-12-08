// (v15-pulir-mando, 08-12-2026) Parpadeo de la selección del mando, mapa grande, gacha «Ver todos» y tienda Kecleon.
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const root = path.join(__dirname, '..');
const source = f => fs.readFileSync(path.join(root, f), 'utf8');

test('la selección del mando no lleva animación (pisaba la entrada de cada carta y la repetía: parpadeo)', () => {
  const css = source('css/style.css');
  for (const m of css.matchAll(/([^{}]*\.pad-focus[^{}]*)\{([^}]*)\}/g)) assert.ok(!/animation\s*:/.test(m[2]) || /animation:\s*none/.test(m[2]), m[1].trim());
  assert.ok(!/@keyframes pad-(pulse|lock)/.test(css));
});

test('mapa grande: lo que ya se pulsaba al abrirlo no mueve la vista hasta soltarlo', () => {
  const js = source('js/ui/bigmap.js');
  assert.match(js, /padLock = keyLock = true/);
  assert.match(js, /if \(padLock && still\) padLock = false;/);
  assert.match(js, /if \(!padLock && !still\) pan\(/);
  assert.match(js, /if \(\(kx \|\| ky\) && !keyLock\) pan\(/);
});

test('gacha: «Ver todos» con Y y la colección ajustada a su hueco', () => {
  assert.match(source('dev.html'), /id="gacha-all-btn"/);
  assert.match(source('js/ui/pad-ui.js'), /y: \{ sel: '#gacha-all-btn', label: 'Ver todos' \}/);
  const js = source('js/ui/gacha-ui.js');
  assert.match(js, /function fitCol\(\)/);
  assert.match(js, /function showAll\(\)/);
  assert.match(source('js/data/lang-en.js'), /'Ver todos': 'See all'/);
});

test('tienda Kecleon: Mochila junto al puesto y ventana de Jugar empieza en el modo marcado', () => {
  assert.match(source('dev.html'), /id="shop-side"/);
  assert.match(source('js/ui/shop-ui.js'), /function sideHtml\(\)/);
  assert.match(source('js/ui/pad-ui.js'), /'scr-mode': \{ first: '#mode-list \.mode-opt\.on/);
});
