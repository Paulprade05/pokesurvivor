/* Exporta los datos del juego para la versión nativa de Windows (nativo/, ruta A del bloque 10).
 *   node tools/export_nativo.cjs  ->  nativo/datos/juego.json
 * Carga js/data como el juego, en un contexto aislado (igual que export_data.js), y guarda todo lo que
 * es dato (las funciones se quedan fuera). Así los números no se copian a mano: el nativo lee lo mismo que la web.
 * Lo llama tools/build.js en cada compilación. */
const fs = require('fs'), path = require('path'), vm = require('vm');
const ROOT = path.join(__dirname, '..');
const noop = () => {};
const fakeCtx = new Proxy({}, { get: () => noop });
const G = {};
// Math.random con semilla fija: enemies.js sortea la lista de la horda y los jefes al cargarse.
// Así el archivo sale igual en cada compilación (el nativo sorteará su propia lista en la fase 2).
let seed = 20261211;
const SeededMath = Object.create(Math);
SeededMath.random = () => { seed = (seed + 0x6D2B79F5) | 0; let t = Math.imul(seed ^ (seed >>> 15), 1 | seed); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
const sandbox = {
  G, console, Math: SeededMath, JSON, Date, Map, Set, Object, Array, Number, String, RegExp, Promise, Symbol, Infinity, NaN, isFinite, parseInt, parseFloat,
  location: { pathname: '/', protocol: 'file:', search: '' }, navigator: { language: 'es', languages: ['es'], userAgent: '' },
  localStorage: { getItem: () => null, setItem: noop, removeItem: noop },
  document: { documentElement: {}, createElement: () => ({ getContext: () => fakeCtx, width: 0, height: 0, style: {} }), addEventListener: noop, querySelector: () => null, getElementById: () => null, body: {} },
  addEventListener: noop, matchMedia: () => ({ matches: false }), CanvasRenderingContext2D: function () {}, Image: function () {}, performance: { now: () => 0 },
  setTimeout: noop, setInterval: noop, requestAnimationFrame: noop
};
sandbox.window = sandbox;
vm.createContext(sandbox);
const load = f => vm.runInContext(fs.readFileSync(path.join(ROOT, f), 'utf8'), sandbox, { filename: f });
for (const f of ['js/core/locales.js', 'js/core/util.js', 'js/core/i18n.js']) load(f);
const EN = {};
const add = G.I18n.add;
G.I18n.add = (d, language = 'en') => { if (language === 'en') Object.assign(EN, d); add(d, language); };
const SKIP = new Set(['changelog.js']); // las novedades no hacen falta
const files = fs.readdirSync(path.join(ROOT, 'js/data')).filter(f => f.endsWith('.js') && !SKIP.has(f)).sort();
// lang-en primero y el resto en orden: algunos archivos usan lo de otros al cargarse.
const order = ['lang-en.js', 'sprites-meta.js', 'types.js', 'pokedex.js', 'moves.js', ...files];
const bad = [];
for (const f of [...new Set(order)]) {
  try { load('js/data/' + f); } catch (e) { bad.push(f + ': ' + e.message); }
}
// Fuera: lo de la base, lo repetido (DEX_BY = DEX por número) y los sprites (el nativo lee sprites-meta.js).
const BASE = new Set(['I18n', 'U', 'L', 'LOCALES', 'DEX_BY', 'SPRITE_META', 'SPRITE_EXT']);
const out = { _: { generado: 'tools/export_nativo.cjs', aviso: 'No editar: se rehace en cada compilación' } };
for (const k of Object.keys(G).sort()) {
  if (BASE.has(k) || typeof G[k] === 'function') continue;
  try {
    const v = JSON.parse(JSON.stringify(G[k], (kk, x) => (typeof x === 'function' ? undefined : x)));
    if (v !== undefined && !(v && typeof v === 'object' && Object.keys(v).length === 0)) out[k] = v;
  } catch (e) { bad.push(k + ': ' + e.message); }
}
// Cada ataque ya calculado en cada nivel (G.Moves.instance: escalera de mejoras y equilibrio DMG_K), sólo los números.
if (G.Moves && G.Moves.instance) {
  out.MOVE_LVL = {};
  for (const m of G.Moves.ALL) {
    out.MOVE_LVL[m.id] = [];
    for (let l = 1; l <= (m.maxLvl || 1); l++) {
      const s = G.Moves.instance(m.id, l), nums = {};
      for (const k in s) if (typeof s[k] === 'number') nums[k] = Math.round(s[k] * 1e4) / 1e4;
      out.MOVE_LVL[m.id].push(nums);
    }
  }
}
out.TYPE_COLOR = G.U && G.U.TYPE_COLOR; out.TYPE_NAME = G.U && G.U.TYPE_NAME;
out.EN = EN;
const dir = path.join(ROOT, 'nativo', 'datos');
fs.mkdirSync(dir, { recursive: true });
const txt = JSON.stringify(out);
fs.writeFileSync(path.join(dir, 'juego.json'), txt);
console.log('nativo/datos/juego.json:', Object.keys(out).length - 1, 'grupos,', (txt.length / 1024).toFixed(0), 'KB' + (bad.length ? '\navisos: ' + bad.join(' | ') : ''));
