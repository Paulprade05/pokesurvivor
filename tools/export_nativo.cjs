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
// Cada ataque evolucionado a su nivel máximo (G.Moves.evolve: sus mods o los de su familia), con su nombre, la pasiva que pide y el texto.
if (G.Moves && G.Moves.evolve && G.Moves.EVO) {
  out.EVO_LVL = {};
  for (const m of G.Moves.ALL) {
    const e = G.Moves.EVO[m.id];
    if (!e) continue;
    const s = G.Moves.instance(m.id, m.maxLvl || 1);
    const info = G.Moves.evoInfo ? G.Moves.evoInfo(s, {}, null) : null;
    if (!s || !G.Moves.evolve(s)) continue;
    const nums = {};
    for (const k in s) if (typeof s[k] === 'number') nums[k] = Math.round(s[k] * 1e4) / 1e4;
    out.EVO_LVL[m.id] = { name: e[0], needs: e[1], text: info ? info.text : '', s: nums };
  }
}
// Curva de la horda por reloj (cada 5 s hasta el minuto 30), para no rehacer las cuentas de enemies.js y spawner.js.
// Lo de spawner.js es privado: sus fórmulas van copiadas aquí (CAP_*, DENSITY, DMG_K, hpK, lateHp, lateDmg, capAt, rate).
// Si cambian en spawner.js, hay que cambiarlas también aquí (lo comprueba tests/nativo-curva.test.cjs).
const E = G.Enemies;
if (E && E.scale) {
  const clamp = (v, a, b) => Math.max(a, Math.min(b, v));
  const CAP = 64, CAP_LATE = 78, CAP_EARLY = 50, CAP_START = 28, DENSITY = 0.24, DMG_K = 2.4, LATE_KNEE = 1200, LATE_DMG2 = 0.15;
  const capAt = t => (t < 360 ? Math.round(CAP_START + (CAP_EARLY - CAP_START) * clamp(t / 360, 0, 1)) :
                      t < 1080 ? Math.round(CAP_EARLY + (CAP - CAP_EARLY) * clamp((t - 360) / 720, 0, 1))
                               : CAP + Math.round((CAP_LATE - CAP) * clamp((t - 1080) / 600, 0, 1)));
  const hpK = t => 3.3 + Math.min(1.7, E.eff(t) / 210);
  const lateR = t => Math.pow(clamp((t - 900) / 900, 0, 1), 1.5);
  const lateHp = t => 1 + 0.8 * lateR(t);
  const lateDmg = t => 1 + 0.55 * lateR(Math.min(t, LATE_KNEE)) + LATE_DMG2 * Math.max(0, lateR(t) - lateR(LATE_KNEE));
  const rate = t => (1.6 + t * 0.028 + Math.pow(t / 60, 1.6) * 0.5) * DENSITY;
  const r4 = x => Math.round(x * 1e4) / 1e4;
  out.CURVE = { cols: ['t', 'eff', 'hp', 'dmg', 'spd', 'xp', 'rate', 'cap', 'bossHp', 'bossDmg'], rows: [] };
  const row = t => {
    const sc = E.scale(t), bs = E.bossScale(t);
    return [t, E.eff(t), sc.hp * hpK(t) * lateHp(t) * E.earlyHp(t) * E.hpBase(t), sc.dmg * DMG_K * lateDmg(t) * E.earlyK(t),
      sc.spd, E.xpAt(t), rate(t), capAt(t), bs.hp, bs.dmg * E.earlyK(t)].map(r4);
  };
  for (let t = 0; t <= 1800; t += 5) out.CURVE.rows.push(row(t));
  // (1.5, bloque W) Sin fin: pasado el 30 la horda sigue subiendo cada vez más deprisa (eff de enemies.js con el modo
  //  sin fin); hasta el minuto 120, cada 15 s.
  let endlessOn = false;
  const oldMode = G.Mode;
  G.Mode = { endless: () => endlessOn };
  endlessOn = true;
  out.CURVE_END = { rows: [] };
  for (let t = 1815; t <= 7200; t += 15) out.CURVE_END.rows.push(row(t));
  endlessOn = false;
  G.Mode = oldMode;
}
// Nombre de cada bioma (world/tiles.js, el orden de G.World.setBiome: cambia cada 240 s).
try { load('js/world/tiles.js'); out.BIOME_NAME = G.Tiles.BIOMES.map(b => b.name); out.BIOME_LIQ = G.Tiles.BIOMES.map(b => b.liquid || 'water');
  // Arenas de la grieta (rift.js / world.js setArena): bioma = ARENA + su índice; charcos, columnas, clima y claro.
  out.ARENA = { first: G.Tiles.ARENA, list: G.Tiles.ARENA_TYPES.map(t => { const a = G.Tiles.ARENA_THEMES[t]; return { type: t, pools: a.pools || 0, pillars: a.pillars || 0, weather: a.weather || '', clear: a.clear || 0 }; }) }; } catch (e) { bad.push('tiles.js: ' + e.message); }
out.TYPE_COLOR = G.U && G.U.TYPE_COLOR; out.TYPE_NAME = G.U && G.U.TYPE_NAME;
out.EN = EN;
// Pokémon con sprite (el sorteo de la horda sólo usa esos) y si flotan (hv: enjambres y salir sobre paredes).
out.SPRITES = Object.keys(G.SPRITE_META || {}).map(d => [+d, G.SPRITE_META[d] && G.SPRITE_META[d].hv ? 1 : 0, G.SPRITE_META[d] && G.SPRITE_META[d].sh ? 1 : 0]).filter(x => x[0] > 0);
// La aldea ya construida (village.js build: terreno, caminos, plaza y hierba alta por casilla).
if (out.VILLAGE && G.VILLAGE.build) {
  const b = G.VILLAGE.build();
  out.VILLAGE.terr = Array.from(b.terr); out.VILLAGE.plazaT = Array.from(b.plaza); out.VILLAGE.grassT = Array.from(b.grass);
  out.VILLAGE.pathT = Array.from(b.path, x => Math.round(x * 100) / 100);
}
const dir = path.join(ROOT, 'nativo', 'datos');
fs.mkdirSync(dir, { recursive: true });
const txt = JSON.stringify(out);
fs.writeFileSync(path.join(dir, 'juego.json'), txt);
console.log('nativo/datos/juego.json:', Object.keys(out).length - 1, 'grupos,', (txt.length / 1024).toFixed(0), 'KB' + (bad.length ? '\navisos: ' + bad.join(' | ') : ''));
