// Tamaño de la interfaz (1.5, bloque H; js/core/uiscale.js y el ajuste uiScale de settings.js).
// node --test tests/uiscale.test.cjs
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const root = path.join(__dirname, '..');
const source = f => fs.readFileSync(path.join(root, f), 'utf8');

/** uiscale.js sin ventana (sólo las cuentas). */
function bootScale() {
  const ctx = { G: {} };
  vm.createContext(ctx);
  vm.runInContext(source('js/core/uiscale.js'), ctx, { filename: 'uiscale.js' });
  return ctx.G.UIScale;
}

/** settings.js con lo guardado `stored`; devuelve G.Settings y lo que queda guardado. */
function bootSettings(stored) {
  const mem = { 'ps.settings': stored == null ? null : JSON.stringify(stored) };
  const ctx = {
    G: {}, console, Math, JSON, Object, Set,
    localStorage: { getItem: k => mem[k] ?? null, setItem: (k, v) => { mem[k] = v; } },
    matchMedia: () => ({ matches: false }), window: {}
  };
  vm.createContext(ctx);
  vm.runInContext(source('js/core/settings.js'), ctx, { filename: 'settings.js' });
  return { S: ctx.G.Settings, saved: () => JSON.parse(mem['ps.settings'] || '{}') };
}

test('Automático crece con la pantalla: lo que cabe de 1280×720, de 1 a 3', () => {
  const U = bootScale();
  assert.equal(U.pick(1280, 720, 'auto'), 1);
  assert.equal(U.pick(1366, 768, 'auto'), 1.05);
  assert.equal(U.pick(1920, 1080, 'auto'), 1.5);      // el dueño (1080p, app de Windows a pantalla completa)
  assert.equal(U.pick(1920, 960, 'auto'), 1.3);       // 1080p con la barra del navegador: manda el alto
  assert.equal(U.pick(2560, 1440, 'auto'), 2);
  assert.equal(U.pick(3840, 2160, 'auto'), 3);
  assert.equal(U.pick(7680, 4320, 'auto'), 3);        // tope
  assert.equal(U.pick(1024, 700, 'auto'), 1);         // nunca más pequeño que antes
});

test('Normal es como antes y Grande un 20 % más, sin dejar menos de 1000×560 de sitio', () => {
  const U = bootScale();
  assert.equal(U.pick(1920, 1080, 'normal'), 1);
  assert.equal(U.pick(2560, 1440, 'normal'), 1);
  assert.equal(U.pick(1920, 1080, 'big'), 1.8);
  assert.equal(U.pick(1280, 720, 'big'), 1.2);
  assert.equal(U.pick(1100, 640, 'big'), 1.1);        // 1,2 dejaría menos de 1000 de ancho
  for (const [w, h] of [[1280, 720], [1100, 640], [1920, 1080], [2560, 1440], [1024, 768]]) {
    const k = U.pick(w, h, 'big');
    assert.ok(k === 1 || (w / k >= 1000 - 1e-9 && h / k >= 560 - 1e-9), `${w}×${h} ×${k}`);
  }
});

test('En el móvil (modo compacto) siempre ×1, con cualquier ajuste', () => {
  const U = bootScale();
  for (const mode of ['auto', 'normal', 'big']) {
    assert.equal(U.pick(844, 390, mode), 1);          // tumbado
    assert.equal(U.pick(390, 844, mode), 1);          // de pie
    assert.equal(U.pick(1366, 500, mode), 1);         // ventana muy baja
    assert.equal(U.pick(0, 0, mode), 1);
  }
});

test('La escala nunca deja la interfaz en modo móvil ni por debajo de 1000×560', () => {
  const U = bootScale();
  for (let w = 600; w <= 4000; w += 37) {
    for (let h = 521; h <= 2400; h += 41) {
      for (const mode of ['auto', 'big']) {
        const k = U.pick(w, h, mode);
        assert.ok(k >= 1 && k <= 3, `${w}×${h} ${mode} ×${k}`);
        if (k > 1) assert.ok(w / k >= 1000 - 1e-9 && h / k >= 560 - 1e-9, `${w}×${h} ${mode} ×${k}`);
        assert.equal(Math.round(k * 20), k * 20);   // de 0,05 en 0,05
      }
    }
  }
});

test('Las @media pasan a píxeles de la pantalla con la escala', () => {
  const U = bootScale();
  assert.equal(U.scaleMedia('(min-width: 1200px) and (min-height: 860px)', 1.5), '(min-width: 1800px) and (min-height: 1290px)');
  assert.equal(U.scaleMedia('(max-width: 599px), (max-height: 520px)', 2), '(max-width: 1198px), (max-height: 1040px)');
  assert.equal(U.scaleMedia('(max-width: 599px)', 1), '(max-width: 599px)');
  assert.equal(U.scaleMedia('(hover: hover) and (pointer: fine)', 1.5), '(hover: hover) and (pointer: fine)');
  assert.equal(U.scaleMedia('(min-width: 600px) and (orientation: landscape)', 1.25), '(min-width: 750px) and (orientation: landscape)');
});

test('Ajuste «Tamaño de la interfaz»: Automático de serie y se guarda', () => {
  const a = bootSettings(null);
  assert.equal(a.S.get('uiScale'), 'auto');
  a.S.set('uiScale', 'big');
  assert.equal(a.saved().uiScale, 'big');
  const b = bootSettings(a.saved());
  assert.equal(b.S.get('uiScale'), 'big');
});

test('El ajuste está en Ajustes › Pantalla, en español y en inglés', () => {
  const ui = source('js/ui/settings-ui.js'), en = source('js/data/lang-en.js');
  assert.match(ui, /choice\('uiScale', \[\['auto', 'Automático'\], \['normal', 'Normal'\], \['big', 'Grande'\]\], 'Tamaño de la interfaz'/);
  assert.match(en, /"Tamaño de la interfaz": "Interface size"/);
  const desc = ui.match(/'Tamaño de la interfaz',\s*'([^']+)'/)[1];
  assert.ok(en.includes(JSON.stringify(desc) + ':'), 'falta la descripción en inglés');
});

test('El CSS escala la interfaz y no el lienzo del juego; vw / vh por --vw / --vh', () => {
  const css = source('css/style.css'), dev = source('dev.html');
  assert.match(css, /body > :not\(#game, #boot, #rotate, script, noscript\) \{ zoom: var\(--uiz\); \}/);
  assert.match(css, /--vw: calc\(1vw \/ var\(--uiz\)\); --vh: calc\(1vh \/ var\(--uiz\)\);/);
  // Fuera de comentarios, del giro del iPhone (body, sin zoom), de la carga (#boot, sin zoom) y de la definición de --vw / --vh,
  // ningún vw / vh suelto: con zoom se multiplicarían.
  const loose = css.replace(/\/\*[\s\S]*?\*\//g, '').split('\n')
    .filter(l => !/rot-ready|^\.boot-in h1|--vw: calc/.test(l) && /(?<![\w.-])\d+(\.\d+)?(vw|vh|dvh)\b/.test(l));
  assert.deepEqual(loose, []);
  assert.ok(dev.indexOf('js/core/uiscale.js') > dev.indexOf('js/core/settings.js'), 'uiscale.js va detrás de settings.js');
});
