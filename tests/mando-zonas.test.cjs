// (1.5, bloque I) Mando en la Pokédex y Mejoras: dos zonas a la vista (lista y ficha), la cruceta cruza en el borde,
// LB / RB arriba, LT / RT en la ficha y B siempre a la vista. Se maneja el gamepad.js de verdad con un mando de
// mentira sobre un DOM de mentira. node --test tests/mando-zonas.test.cjs
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const root = path.join(__dirname, '..');
const source = f => fs.readFileSync(path.join(root, f), 'utf8');

// ---- Selectores: etiqueta, #id, .clase, [attr], [attr="v"], :not(...), descendiente y «>» ----
function compound(el, s) {
  if (!el || !el.attrs) return false;
  const t = s.match(/^[a-z]+/i);
  if (t && t[0].toLowerCase() !== el.tag) return false;
  const re = /(#[\w-]+)|(\.[\w-]+)|\[([\w-]+)(?:="([^"]*)")?\]|:not\(([^)]*)\)/g;
  let m;
  while ((m = re.exec(s))) {
    if (m[1] && el.attrs.id !== m[1].slice(1)) return false;
    if (m[2] && !el.classList.contains(m[2].slice(1))) return false;
    if (m[3] && (!(m[3] in el.attrs) || (m[4] !== undefined && el.attrs[m[3]] !== m[4]))) return false;
    if (m[5] !== undefined && compound(el, m[5])) return false;
  }
  return true;
}
function complex(el, sel) {
  const parts = sel.trim().split(/\s*(>)\s*|\s+/).filter(Boolean);
  const m = (e, i) => {
    if (!compound(e, parts[i])) return false;
    if (i === 0) return true;
    if (parts[i - 1] === '>') return m(e.parentElement, i - 2);
    for (let a = e.parentElement; a; a = a.parentElement) if (m(a, i - 1)) return true;
    return false;
  };
  return m(el, parts.length - 1);
}
const matches = (el, sel) => sel.split(',').some(s => complex(el, s));

function el(tag, attrs = {}, kids = [], box = { x: 0, y: 0, w: 100, h: 40 }) {
  const n = { tag, attrs: { ...attrs }, children: [], parentElement: null, box, disabled: false, textContent: '', listeners: {}, clicks: 0 };
  const cls = () => (n.attrs.class || '').split(' ').filter(Boolean);
  n.classList = {
    contains: c => cls().includes(c),
    add: c => { if (!cls().includes(c)) n.attrs.class = [...cls(), c].join(' '); },
    remove: c => { n.attrs.class = cls().filter(x => x !== c).join(' '); },
    toggle: (c, on) => { on = on === undefined ? !cls().includes(c) : on; if (on) n.classList.add(c); else n.classList.remove(c); }
  };
  Object.defineProperty(n, 'id', { get: () => n.attrs.id || '' });
  Object.defineProperty(n, 'tagName', { get: () => tag.toUpperCase() });
  Object.defineProperty(n, 'isConnected', { get: () => true });
  Object.defineProperty(n, 'dataset', {
    get: () => Object.fromEntries(Object.entries(n.attrs).filter(([k]) => k.startsWith('data-'))
      .map(([k, v]) => [k.slice(5).replace(/-(\w)/g, (_, c) => c.toUpperCase()), v]))
  });
  n.hasAttribute = a => a in n.attrs;
  n.getAttribute = a => (a in n.attrs ? n.attrs[a] : null);
  n.setAttribute = (a, v) => { n.attrs[a] = String(v); };
  n.removeAttribute = a => { delete n.attrs[a]; };
  n.toggleAttribute = (a, on) => { on = on === undefined ? !(a in n.attrs) : on; if (on) n.attrs[a] = ''; else delete n.attrs[a]; return on; };
  n.matches = sel => matches(n, sel);
  n.closest = sel => { for (let e = n; e; e = e.parentElement) if (e.matches(sel)) return e; return null; };
  n.contains = o => { for (let e = o; e; e = e.parentElement) if (e === n) return true; return false; };
  n.querySelectorAll = sel => { const out = []; const walk = e => { for (const k of e.children) { if (k.matches(sel)) out.push(k); walk(k); } }; walk(n); return out; };
  n.querySelector = sel => n.querySelectorAll(sel)[0] || null;
  n.getElementsByTagName = t => n.querySelectorAll(t.toLowerCase());
  n.getClientRects = () => (n.closest('.hidden') ? [] : [1]);
  n.getBoundingClientRect = () => ({ left: n.box.x, top: n.box.y, width: n.box.w, height: n.box.h, right: n.box.x + n.box.w, bottom: n.box.y + n.box.h });
  n.scrollIntoView = () => {};
  n.addEventListener = (t, f) => { (n.listeners[t] = n.listeners[t] || []).push(f); };
  n.dispatchEvent = ev => { ev.target = n; for (let e = n; e; e = e.parentElement) (e.listeners[ev.type] || []).forEach(f => f(ev)); return true; };
  n.click = () => { n.clicks++; n.dispatchEvent({ type: 'click' }); };
  for (const k of kids) { k.parentElement = n; n.children.push(k); }
  return n;
}
const btn = (id, x, y, extra = {}) => el('button', { id, ...extra }, [], { x, y, w: 80, h: 40 });

/** gamepad.js (y nav.js) sobre la pantalla `scr`, con el mando de mentira y lo de cada pantalla (spec). */
function boot(scr, spec = {}) {
  const body = el('body', {}, [scr], { x: 0, y: 0, w: 1280, h: 720 });
  const all = () => [body, ...body.querySelectorAll('*')];
  const document = {
    body,
    querySelectorAll: sel => body.querySelectorAll(sel),
    getElementById: id => all().find(e => e.id === id) || null
  };
  const fake = { id: 'Xbox Wireless Controller (STANDARD GAMEPAD)', index: 0, connected: true, mapping: 'standard', axes: [0, 0, 0, 0], buttons: Array.from({ length: 17 }, () => ({ pressed: false, value: 0 })) };
  let now = 1000;
  const calls = [];
  const ctx = {
    console, performance: { now: () => now }, navigator: { getGamepads: () => [fake] },
    addEventListener() {}, getComputedStyle: () => ({ zIndex: '0', overflowY: 'visible', cursor: 'auto' }),
    innerWidth: 1280, innerHeight: 720, document,
    CustomEvent: class { constructor(type, o) { this.type = type; this.detail = o && o.detail; } },
    G: {
      Settings: { get: k => (k === 'gamepad' || k === 'padRumble' ? true : null), set() {}, on() {} },
      Input: { virtual: c => calls.push('key:' + c), virtualAct() {}, virtualHold() {} },
      Game: { state: 'ui' },
      I18n: { f: (s, ...v) => { let i = 0; return s.replace(/\{x\}/g, () => v[i++]); } },
      PadUI: { spec: id => spec[id] || null }
    }
  };
  ctx.window = ctx;
  vm.createContext(ctx);
  vm.runInContext(source('js/ui/nav.js'), ctx, { filename: 'nav.js' });
  vm.runInContext(source('js/core/gamepad.js'), ctx, { filename: 'gamepad.js' });
  const P = ctx.G.Pad;
  const frame = (...held) => { now += 200; fake.buttons.forEach((b, i) => { b.pressed = held.includes(i); b.value = b.pressed ? 1 : 0; }); P.poll(0.2); };
  const tap = b => { frame(); frame(b); frame(); };
  const focus = () => { const f = body.querySelector('.pad-focus'); return f ? f.id : null; };
  frame(0); frame(); frame();       // (el primer botón sólo dice que se juega con mando)
  return { P, G: ctx.G, frame, tap, focus, calls, document };
}
const R = 15, L = 14, U = 12, D = 13, B = 1, LB = 4, RB = 5, LT = 6, RT = 7;

/** Una Pokédex: la rejilla (2 filas de 3; la 5.ª elegida) a la izquierda y la ficha (botón, pestañas, panel) a la derecha. */
function dex() {
  const cells = [0, 1, 2, 3, 4, 5].map(i => btn('c' + i, 10 + (i % 3) * 100, 100 + Math.floor(i / 3) * 100, { class: 'cell' + (i === 4 ? ' on' : '') }));
  const tabs = ['t0', 't1', 't2'].map((id, i) => btn(id, 720 + i * 90, 160, { role: 'tab', class: 'dx-tab' + (i ? '' : ' on'), 'aria-selected': String(!i) }));
  for (const t of tabs) t.addEventListener('click', () => tabs.forEach(x => { x.classList.toggle('on', x === t); x.attrs['aria-selected'] = String(x === t); }));
  const scr = el('section', { id: 'scr-dex', class: 'scr' }, [
    el('div', {}, [btn('dex-back', 10, 10, { 'data-back': '' })], { x: 0, y: 0, w: 1280, h: 60 }),
    el('div', { id: 'dex-list', 'data-nav': '', 'data-nav-zone': '', 'data-nav-first': '#dex-grid .cell.on' }, [
      el('div', { id: 'dex-tools', 'data-nav-row': '' }, [btn('dex-more', 10, 70)], { x: 0, y: 60, w: 600, h: 40 }),
      el('div', { id: 'dex-grid', 'data-nav-row': '', 'data-nav-cols': '3' }, cells, { x: 0, y: 100, w: 600, h: 200 })
    ], { x: 0, y: 60, w: 600, h: 600 }),
    el('aside', { id: 'dex-detail', 'data-nav': '', 'data-nav-zone': '', 'data-nav-skip': '' }, [
      el('div', { 'data-nav-row': '' }, [btn('dex-pick', 720, 100)], { x: 700, y: 100, w: 300, h: 40 }),
      el('div', { class: 'dx-tabs', role: 'tablist', 'data-nav-row': '' }, tabs, { x: 700, y: 160, w: 300, h: 40 }),
      el('div', { 'data-nav-row': '', 'data-nav-cols': '1' }, [btn('p0', 720, 220), btn('p1', 720, 270)], { x: 700, y: 220, w: 300, h: 100 })
    ], { x: 620, y: 60, w: 400, h: 600 })
  ], { x: 0, y: 0, w: 1280, h: 720 });
  return { scr, tabs };
}
const DEX_SPEC = { 'scr-dex': { lt: { tab: '.dx-tabs' }, rt: { tab: '.dx-tabs' } } };

test('Pokédex: la cruceta cruza de la lista a la ficha en el borde y vuelve al Pokémon elegido', () => {
  const { scr } = dex();
  const T = boot(scr, DEX_SPEC), zones = [];
  scr.addEventListener('nav-zone', e => zones.push(e.target.id));
  assert.equal(T.focus(), 'dex-more', 'empieza en la lista');
  T.tap(D); assert.equal(T.focus(), 'c0');
  T.tap(R); T.tap(R); assert.equal(T.focus(), 'c2');
  T.tap(R);
  assert.equal(T.focus(), 'dex-pick', 'desde la última columna, a la ficha (lo que cae a su altura)');
  const list = T.document.getElementById('dex-list'), det = T.document.getElementById('dex-detail');
  assert.ok(list.hasAttribute('data-nav-skip') && !det.hasAttribute('data-nav-skip'), 'el cursor está en la ficha');
  assert.deepEqual(zones, ['dex-detail'], 'la pantalla se entera');
  T.tap(D); T.tap(D); assert.equal(T.focus(), 'p0', 'dentro de la ficha, como siempre');
  T.tap(L);
  assert.equal(T.focus(), 'c4', 'desde el borde izquierdo de la ficha, al Pokémon elegido (data-nav-first)');
  assert.ok(!list.hasAttribute('data-nav-skip') && det.hasAttribute('data-nav-skip'));
  assert.deepEqual(zones, ['dex-detail', 'dex-list']);
});

test('Pokédex: sin zona al otro lado, la cruceta se para; volver a la ficha recuerda dónde estabas', () => {
  const { scr } = dex();
  const T = boot(scr, DEX_SPEC);
  T.tap(D); T.tap(L);
  assert.equal(T.focus(), 'c0', 'a la izquierda de la lista no hay nada: quieto');
  T.tap(R); T.tap(R); T.tap(R); T.tap(D); T.tap(D);
  assert.equal(T.focus(), 'p0');
  T.tap(L); assert.equal(T.focus(), 'c4');
  T.tap(R); T.tap(R); assert.equal(T.focus(), 'p0', 'vuelve a lo último elegido en la ficha');
});

test('LT / RT cambian las pestañas de la ficha desde cualquier zona (sin mover el cursor de la lista)', () => {
  const { scr, tabs } = dex();
  const T = boot(scr, DEX_SPEC);
  T.tap(D); assert.equal(T.focus(), 'c0');
  T.tap(RT);
  assert.ok(tabs[1].classList.contains('on'), 'RT: la pestaña siguiente de la ficha');
  assert.equal(T.focus(), 'c0', 'el cursor sigue en la lista');
  T.tap(LT); T.tap(LT);
  assert.ok(tabs[2].classList.contains('on'), 'LT desde la primera: la última');
  assert.equal(tabs.reduce((a, t) => a + t.clicks, 0), 3);
});

test('B: el botón que pulsa se reconoce (para enseñar el del mando encima)', () => {
  const { scr } = dex();
  const T = boot(scr, DEX_SPEC);
  assert.equal(T.P.backTarget().id, 'dex-back');
  T.tap(B);
  assert.equal(T.document.getElementById('dex-back').clicks, 1, 'B pulsa ese mismo');
});

test('Mejoras en el móvil: zona del Pokémon encima de la lista; arriba desde la lista cruza en vez de dar la vuelta', () => {
  const scr = el('section', { id: 'scr-upgrades', class: 'scr' }, [
    el('div', { class: 'upg-mon', 'data-nav': '', 'data-nav-zone': '', 'data-nav-skip': '' }, [
      el('div', { 'data-nav-row': '' }, [btn('upg-pick', 10, 10)], { x: 0, y: 0, w: 300, h: 50 }),
      el('div', { 'data-nav-row': '' }, [btn('m1', 10, 60), btn('m0', 100, 60)], { x: 0, y: 50, w: 300, h: 50 })
    ], { x: 0, y: 0, w: 400, h: 110 }),
    el('div', { id: 'upg-list', 'data-nav': '', 'data-nav-zone': '' }, [
      el('div', { 'data-nav-row': '' }, [btn('u0', 300, 130)], { x: 0, y: 120, w: 400, h: 50 }),
      el('div', { 'data-nav-row': '' }, [btn('u1', 300, 180)], { x: 0, y: 170, w: 400, h: 50 })
    ], { x: 0, y: 120, w: 400, h: 400 })
  ], { x: 0, y: 0, w: 400, h: 720 });
  const T = boot(scr);
  assert.equal(T.focus(), 'u0');
  T.tap(U);
  assert.equal(T.focus(), 'm0', 'arriba: a la última fila del Pokémon, en la columna más cercana');
  T.tap(U); assert.equal(T.focus(), 'upg-pick', 'el botón de elegir Pokémon se alcanza con la cruceta');
  T.tap(D); T.tap(D);
  assert.equal(T.focus(), 'u0', 'abajo desde el Pokémon: a la lista (donde estabas)');
  T.tap(D); T.tap(D);
  assert.equal(T.focus(), 'u0', 'abajo del todo de la lista, sin zona debajo: da la vuelta como siempre');
});

test('la barra dice que se cambia de zona y, en la ficha, que B vuelve a la lista', () => {
  const g = {
    T: s => s, MenuUI: { dexIn: false },
    Pad: { on() {}, glyph: a => '[' + a + ']', context: () => null }
  };
  const c = { G: g, document: { body: { classList: { contains: () => true } } }, setInterval() {}, clearInterval() {} };
  vm.createContext(c);
  vm.runInContext(source('js/ui/pad-ui.js'), c, { filename: 'pad-ui.js' });
  const strip = h => h.replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ').trim();
  const its = ctx => strip(g.PadUI.items(ctx).map(([gl, l]) => gl + ' ' + l).join(' | '));
  const base = { mode: 'ui', top: 'scr-dex', focus: 'btn', zones: true, lb: 'Región', lt: 'Pestaña de la ficha' };
  const list = its(base);
  for (const t of ['[back] Atrás', '◂▸ Cambiar de zona', '[tabPrev] / [tabNext] Región', '[pageUp] / [pageDown] Pestaña de la ficha']) assert.ok(list.includes(t), t + ' en: ' + list);
  g.MenuUI.dexIn = true;
  assert.ok(its(base).includes('[back] A la lista'));
  assert.ok(!its({ ...base, zones: false }).includes('Cambiar de zona'));
  const sp = g.PadUI.spec('scr-dex');
  assert.ok(!sp.lb.when && !sp.x.when, 'LB / RB y X / Y hacen siempre lo mismo, también en la ficha');
  assert.equal(sp.lt.tab, '.dx-tabs');
  const en = source('js/data/lang-en.js');
  for (const k of ['Cambiar de zona', 'Pestaña de la ficha', 'A la lista']) assert.ok(en.includes(JSON.stringify(k) + ':'), 'sin inglés: ' + k);
});

test('dev.html y menu.js: Pokédex, Mejoras y Compendio tienen sus dos zonas; el Pokémon de Mejoras se alcanza', () => {
  const html = source('dev.html'), menu = source('js/ui/menu.js'), cmp = source('js/ui/compendium-ui.js');
  const tagOf = re => { const m = html.match(re); assert.ok(m, String(re)); return m[0]; };
  for (const re of [/<div class="dex-list" id="dex-list"[^>]*>/, /<aside class="dex-detail"[^>]*>/, /<div class="upg-mon"[^>]*>/,
    /<div class="upg-grid" id="upg-list"[^>]*>/, /<div class="cmp-list"[^>]*>/, /<article class="cmp-detail"[^>]*>/]) {
    const t = tagOf(re);
    assert.ok(t.includes('data-nav ') && t.includes('data-nav-zone'), t);
  }
  assert.ok(!/<div class="sheet-body upg-body" data-nav/.test(html), 'Mejoras ya no es una sola zona');
  assert.ok(tagOf(/<aside class="dex-detail"[^>]*>/).includes('data-nav-skip'), 'la ficha empieza sin el cursor');
  assert.match(menu, /face\.setAttribute\('data-nav-row', ''\)/);
  assert.match(menu, /addEventListener\('nav-zone'/);
  assert.match(cmp, /addEventListener\('nav-zone'/);
  assert.match(source('css/style.css'), /body\.pad \[data-nav-zone\]:not\(\[data-nav-skip\]\)/);
});
