/* ============ filters.js — filtros de las listas y elegir Pokémon (28-11-2026) ============
 * Pedido del dueño: «filtrar por cualquier cosa» en la Pokédex, el Compendio y demás listas.
 *
 *   Datos de Pokémon (sin DOM, se prueban en tests/filtros.test.cjs):
 *     G.Filt.mon0()                 filtros vacíos { q, sort, status, gen, types, rar, tags, evo, style, bst }
 *     G.Filt.monMatch(p, f, o)      ¿sale p con f? o.names: 'own' (sólo se busca el nombre de los que tienes) | 'all'
 *     G.Filt.monSort(list, key, o)  ordena (nº, nombre, rareza, recientes, más usados y cada estadística)
 *     G.Filt.statOf(p, key)         el número de esa estadística (para enseñarlo en la casilla al ordenar por ella)
 *   La búsqueda va por palabras (todas tienen que estar): nombre (también de sus preevoluciones), número, tipo, región,
 *   rareza, habilidad, ataque que puede llevar (los de su tipo, los Normal y sus MT), «legendario», «mega», «inicial».
 *
 *   Interfaz (la usan menu.js y compendium-ui.js):
 *     G.Filt.MON_GROUPS(o)          los grupos de filtros de Pokémon para la hoja
 *     G.Filt.sheet({ title, groups, f, count, unit, onDone })
 *                                   la hoja #scr-filt encima de la pantalla: un grupo por fila, se marca al tocar, abajo
 *                                   «Limpiar» y «Ver N». Se aplica al cerrarla (Ver, Volver, Esc o B).
 *     G.Filt.active(groups, f)      lo puesto: [{ k, v, label }]
 *     G.Filt.chips(el, groups, f, onChange)
 *                                   la fila de lo puesto encima de la lista: cada filtro con su ✕ y «Limpiar».
 *     G.Filt.pickMon({ title, dexes, cur, sub, sorts, sortBy, onPick, onClose })
 *                                   ventana #scr-mpick para elegir uno de tus Pokémon (Mejoras), con buscador y filtros.
 *
 * Grupos: { k, label, kind: 'one' | 'many', def (one), max (many), opts: [[valor, texto, { c: color, ico: html }]] }.
 * En 'many' el valor es un Set. Dos tipos: los que tienen los dos (lo eligió el dueño).
 */
G.Filt = (() => {
  const $ = id => document.getElementById(id);
  const esc = s => String(s == null ? '' : s).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  /** Para buscar: minúsculas y sin tildes. */
  const norm = s => String(s == null ? '' : s).toLowerCase().normalize('NFD').replace(/[̀-ͯ]/g, '');
  const T = s => (G.T ? G.T(s) : s);
  const GEN_NAMES = ['Kanto', 'Johto', 'Hoenn', 'Sinnoh', 'Teselia', 'Kalos', 'Alola', 'Galar', 'Paldea'];

  // ================= Pokémon: datos =================
  const mon0 = () => ({ q: '', sort: 'num', status: 'all', gen: 0, types: new Set(), rar: new Set(), tags: new Set(), evo: '', style: '', bst: 0 });
  const famOn = () => !!(G.Fam && G.Fam.ready && G.Fam.ready());
  const lineOf = d => (famOn() ? G.Fam.lineOf(d) : [+d]);
  const save = () => (G.DB && G.DB.save) || {};
  const owns = d => { const s = save(); return !!(s.owned && s.owned[d]); };
  const megaOf = d => !!(G.Shop && G.Shop.megaId && G.Shop.megaId(d));
  /** Cuántas fases tiene su familia (1: no evoluciona). */
  const stages = d => lineOf(d).length;
  const isStarter = d => lineOf(d).some(x => G.DEX_BY[x] && G.DEX_BY[x].starter);
  /** Cómo ataca: 'phys' (físico), 'spec' (especial) o '' (igual). */
  const styleOf = p => (p.pa > p.sa ? 'phys' : p.sa > p.pa ? 'spec' : '');

  const TAG = {
    fav: d => !!(G.DB && G.DB.isFav && G.DB.isFav(d)),
    shiny: d => !!(save().shiny && save().shiny[d]),
    leg: d => !!(G.DEX_BY[d] && G.DEX_BY[d].leg),
    mega: megaOf,
    starter: isStarter,
    judged: d => +(save().pjudg || {})[d] > 0
  };

  // Lo que se busca de cada Pokémon y no cambia al jugar (nombres de tipos, región, habilidades, ataques...): una vez
  // por idioma. Los nombres van aparte (de los que no tienes no se buscan en la Pokédex).
  let IDX = new Map(), IDX_LANG = '';
  function index(p) {
    const lang = (G.I18n && G.I18n.lang) || 'es';
    if (lang !== IDX_LANG) { IDX = new Map(); IDX_LANG = lang; }
    let s = IDX.get(p.dex);
    if (s != null) return s;
    const w = [];
    const both = x => { if (x) { w.push(x); w.push(T(x)); } };
    for (const t of p.types) both(G.U && G.U.TYPE_NAME[t]);
    both(GEN_NAMES[p.gen - 1]);
    both(G.Gacha && G.Gacha.RARITY_NAME[p.rarity]);
    if (p.leg) { both('Legendario'); both('Singular'); }
    if (isStarter(p.dex)) both('Inicial');
    if (megaOf(p.dex)) {
      both('Mega');
      const id = G.Shop.megaId(p.dex), mg = G.MEGA && G.MEGA[id];
      if (mg && mg.name) w.push(G.Mons ? G.Mons.name(mg.name) : mg.name);
    }
    for (const a of ((G.DEX_ABIL && G.DEX_ABIL[p.dex]) || [])) {
      const n = a && G.ABIL && G.ABIL[a];
      if (n) w.push(...(Array.isArray(n) ? n : [n]));
    }
    if (G.Moves) {
      const ids = new Set(G.Moves.poolFor(p, true));
      if (G.TM_OF) for (const id of G.TM_OF(p.dex)) ids.add(id);
      for (const id of ids) { const m = G.Moves.BY_ID[id]; if (m) both(m.name); }
    }
    s = norm(w.join(' | '));
    IDX.set(p.dex, s);
    return s;
  }
  const nameHit = (d, tok) => lineOf(d).some(x => G.DEX_BY[x] && (norm(G.DEX_BY[x].name).includes(tok) || norm(T(G.DEX_BY[x].name)).includes(tok)));

  /**
   * Palabras de la búsqueda: [{ n: número } | { type } | { gen } | { t: texto }]. Una palabra que es justo un tipo
   * («fuego», «fire») o una región («kanto») busca por eso, no por los ataques que lo llevan en el nombre (Puño Fuego).
   */
  function tokens(q) {
    const types = {}, gens = {};
    for (const t of Object.keys((G.U && G.U.TYPE_NAME) || {})) { types[norm(G.U.TYPE_NAME[t])] = t; types[norm(T(G.U.TYPE_NAME[t]))] = t; types[t] = t; }
    GEN_NAMES.forEach((n, i) => { gens[norm(n)] = i + 1; gens[norm(T(n))] = i + 1; });
    return norm(q).split(/[\s,]+/).filter(Boolean).map(t => (/^#?\d+$/.test(t) ? { n: +t.replace('#', '') }
      : types[t] ? { type: types[t] } : gens[t] ? { gen: gens[t] } : { t }));
  }

  /** ¿Sale p con los filtros f? o.names: 'own' | 'all' (nombre de los que no tienes); o.gen === false: sin región. */
  function monMatch(p, f, o = {}) {
    const own = owns(p.dex);
    if (f.gen && o.gen !== false && p.gen !== +f.gen) return false;
    if (f.status === 'own' && !own) return false;
    if (f.status === 'miss' && own) return false;
    if (f.types && f.types.size) for (const t of f.types) if (!p.types.includes(t)) return false;
    if (f.rar && f.rar.size && !f.rar.has(p.rarity)) return false;
    if (f.tags && f.tags.size) for (const k of f.tags) if (TAG[k] && !TAG[k](p.dex)) return false;
    if (f.evo && (f.evo === '3' ? stages(p.dex) < 3 : stages(p.dex) !== +f.evo)) return false;
    if (f.style && styleOf(p) !== f.style) return false;
    if (f.bst && (p.bst || 0) < +f.bst) return false;
    if (f.q && f.q.trim()) {
      const names = o.names === 'all' || own;
      let idx = null;
      for (const k of (f._tok && f._tokQ === f.q ? f._tok : tokens(f.q))) {
        if (k.n != null) { if (!lineOf(p.dex).includes(k.n)) return false; continue; }
        if (k.type) { if (!p.types.includes(k.type)) return false; continue; }
        if (k.gen) { if (p.gen !== k.gen) return false; continue; }
        if (names && nameHit(p.dex, k.t)) continue;
        if (idx == null) idx = index(p);
        if (!idx.includes(k.t)) return false;
      }
    }
    return true;
  }
  /** Filtra una lista (las palabras de la búsqueda se parten una vez). */
  function monFilter(list, f, o) {
    Object.defineProperty(f, '_tok', { value: tokens(f.q || ''), configurable: true, writable: true });
    Object.defineProperty(f, '_tokQ', { value: f.q, configurable: true, writable: true });
    return list.filter(p => monMatch(p, f, o));
  }

  const SORTS = [['num', 'Nº'], ['name', 'Nombre'], ['rar', 'Rareza'], ['new', 'Recién conseguidos'], ['used', 'Más usados'],
    ['bst', 'Más fuertes'], ['hp', 'PS'], ['atk', 'Ataque'], ['df', 'Defensa'], ['sd', 'Def. Esp.'], ['spd', 'Velocidad']];
  // (1.5, bloque E) Los números oficiales, como en los juegos («Ataque»: el mayor de Ataque y At. Esp., como atk).
  const ST = p => p.st || [0, 0, 0, 0, 0, 0];
  const STAT = { bst: p => p.bst || 0, hp: p => ST(p)[0], atk: p => Math.max(ST(p)[1], ST(p)[3]), df: p => p.df || 0, sd: p => p.sd || 0, spd: p => ST(p)[5] };
  /** El número de esa estadística, como se enseña (o '' si no es una estadística). */
  function statOf(p, key) {
    if (!STAT[key]) return '';
    return String(Math.round(STAT[key](p)));
  }
  /** Ordena list (en su sitio) por key. o.ownFirst: al ordenar por nombre, los que no tienes al final. */
  function monSort(list, key, o = {}) {
    const s = save();
    const at = p => (s.owned && s.owned[p.dex] && s.owned[p.dex].at) || 0, used = p => +(s.pused || {})[p.dex] || 0;
    const loc = G.I18n ? G.I18n.locale : 'es';
    const by = STAT[key] ? (a, b) => STAT[key](b) - STAT[key](a) || a.dex - b.dex : {
      name: (a, b) => T(a.name).localeCompare(T(b.name), loc),
      rar: (a, b) => b.rarity - a.rarity || a.dex - b.dex,
      new: (a, b) => at(b) - at(a) || a.dex - b.dex,
      used: (a, b) => used(b) - used(a) || a.dex - b.dex
    }[key] || ((a, b) => a.dex - b.dex);
    if (key === 'name' && o.ownFirst) list.sort((a, b) => (!owns(a.dex)) - (!owns(b.dex)) || by(a, b)); else list.sort(by);
    return list;
  }

  // ================= grupos de la hoja =================
  const typeCol = t => (G.U && G.U.TYPE_COLOR[t]) || '#9fb1c9';
  /** Los grupos de Pokémon. o.status === false: sin «Mostrar» (sólo los tuyos); o.gen === false: sin región. */
  function MON_GROUPS(o = {}) {
    const ball = r => (G.Icons ? G.Icons.html(G.Icons.RARITY_BALL[r], 30) : '');
    const ico = n => (G.Icons ? G.Icons.html(n, 30) : '');
    return [
      o.status !== false && { k: 'status', label: 'Mostrar', kind: 'one', def: 'all', opts: [['all', 'Todos'], ['own', 'Tengo'], ['miss', 'Me faltan']] },
      { k: 'types', label: 'Tipo', hint: 'Con dos, los que tienen los dos', kind: 'many', max: 2,
        opts: Object.keys((G.U && G.U.TYPE_NAME) || {}).map(t => [t, G.U.TYPE_NAME[t], { c: typeCol(t) }]) },
      o.gen !== false && { k: 'gen', label: 'Región', kind: 'one', def: 0, opts: [[0, 'Todas'], ...GEN_NAMES.map((n, i) => [i + 1, n])] },
      { k: 'rar', label: 'Rareza', kind: 'many', opts: [5, 4, 3, 2, 1].map(r => [r, (G.Gacha && G.Gacha.RARITY_NAME[r]) || r, { ico: ball(r) }]) },
      { k: 'tags', label: 'Marcas', kind: 'many', opts: [
        ['fav', 'Favoritos', { ico: ico('star') }], ['shiny', 'Shiny', { ico: G.Icons ? G.Icons.html('shiny', 16) : '' }],
        ['leg', 'Legendario o singular', { ico: ico('ball4') }], ['mega', 'Con mega', { ico: ico('mring') }],
        ['starter', 'Inicial', { ico: ico('ball') }], ['judged', 'Llegó a la Sentencia', { ico: ico('trophy') }]] },
      { k: 'evo', label: 'Evolución', kind: 'one', def: '', opts: [['', 'Cualquiera'], ['1', 'No evoluciona'], ['2', '2 fases'], ['3', '3 fases']] },
      { k: 'style', label: 'Ataca con', kind: 'one', def: '', opts: [['', 'Cualquiera'], ['phys', 'Físico'], ['spec', 'Especial']] },
      { k: 'bst', label: 'Estadísticas', hint: 'La suma de todas', kind: 'one', def: 0, opts: [[0, 'Cualquiera'], [400, 'Total 400 o más'], [500, 'Total 500 o más'], [600, 'Total 600 o más']] }
    ].filter(Boolean);
  }

  const isDef = (g, v) => String(v == null ? '' : v) === String(g.def == null ? '' : g.def);
  /** Lo puesto en f de esos grupos: [{ k, v, label, c }]. */
  function active(groups, f) {
    const out = [];
    for (const g of groups) {
      const label = v => { const o = g.opts.find(x => String(x[0]) === String(v)); return o ? o[1] : String(v); };
      const color = v => { const o = g.opts.find(x => String(x[0]) === String(v)); return o && o[2] && o[2].c; };
      if (g.kind === 'many') { for (const v of (f[g.k] || [])) out.push({ k: g.k, v, label: label(v), c: color(v) }); }
      else if (!isDef(g, f[g.k])) out.push({ k: g.k, v: f[g.k], label: label(f[g.k]) });
    }
    return out;
  }
  /** Quita uno (o todos, sin v) de f. */
  function drop(groups, f, k, v) {
    for (const g of groups) {
      if (k != null && g.k !== k) continue;
      if (g.kind === 'many') { if (!f[g.k]) f[g.k] = new Set(); if (k == null) f[g.k].clear(); else f[g.k].delete(v); }
      else f[g.k] = g.def;
    }
  }

  // ================= la hoja de filtros =================
  let sh = null;            // { groups, f, count, unit, onDone }
  let ready = false;
  function init() {
    if (ready) return;
    ready = true;
    const scr = $('scr-filt');
    scr.querySelector('[data-back]').onclick = () => close();
    $('flt-ok').onclick = () => close();
    $('flt-clear').onclick = () => { if (!sh) return; drop(sh.groups, sh.f); G.Audio.sfx('select'); paint(); };
    $('flt-body').addEventListener('click', e => {
      const b = e.target.closest('[data-fk]');
      if (!b || !sh) return;
      const g = sh.groups.find(x => x.k === b.dataset.fk);
      if (!g) return;
      const v = g.opts.find(o => String(o[0]) === b.dataset.fv)[0];
      if (g.kind === 'one') sh.f[g.k] = v;
      else {
        const set = sh.f[g.k] || (sh.f[g.k] = new Set());
        if (set.has(v)) set.delete(v);
        else {
          // Con un máximo (dos tipos): el más antiguo deja sitio.
          if (g.max && set.size >= g.max) set.delete(set.values().next().value);
          set.add(v);
        }
      }
      G.Audio.sfx('select');
      paint();
    });
    addEventListener('keydown', e => {
      if (e.key !== 'Escape' || !isOpen() || !onTop(scr)) return;
      e.stopPropagation(); e.preventDefault(); close();
    }, true);
  }
  const isOpen = () => !!$('scr-filt') && !$('scr-filt').classList.contains('hidden');
  function onTop(el) {
    const z = x => parseInt(getComputedStyle(x).zIndex, 10) || 0, mine = z(el);
    for (const x of document.querySelectorAll('.scr:not(.hidden)')) {
      if (x !== el && (z(x) > mine || (z(x) === mine && (el.compareDocumentPosition(x) & Node.DOCUMENT_POSITION_FOLLOWING)))) return false;
    }
    return true;
  }

  function chipHtml(g, o, on) {
    const [v, label, x = {}] = o;
    const st = x.c ? ` style="--c:${x.c}"` : '';
    return `<button type="button" class="chip flt-o${x.c ? ' flt-ty' : ''}${on ? ' on' : ''}" data-fk="${esc(g.k)}" data-fv="${esc(v)}" aria-pressed="${on}"${st}>`
      + (x.c ? '<i class="flt-dot" aria-hidden="true"></i>' : '') + (x.ico || '') + `<span>${esc(label)}</span></button>`;
  }
  const isOn = (g, f, v) => (g.kind === 'many' ? !!(f[g.k] && f[g.k].has(v)) : String(f[g.k] == null ? '' : f[g.k]) === String(v));

  /** Abre la hoja. f se cambia en vivo; onDone(f) al cerrarla. */
  function sheet(o) {
    init();
    sh = o;
    for (const g of o.groups) if (g.kind === 'many' && !(o.f[g.k] instanceof Set)) o.f[g.k] = new Set(o.f[g.k] || []);
    $('flt-title').textContent = T(o.title || 'Filtros');
    $('flt-body').innerHTML = o.groups.map(g => `<section class="flt-g" data-nav-row data-nav-auto>`
      + `<h3 class="flt-h">${esc(T(g.label))}${g.hint ? `<small>${esc(T(g.hint))}</small>` : ''}</h3>`
      + `<div class="flt-c${g.k === 'types' ? ' flt-types' : ''}">${g.opts.map(x => chipHtml(g, x, isOn(g, o.f, x[0]))).join('')}</div></section>`).join('');
    const scr = $('scr-filt');
    scr.classList.remove('hidden');
    $('flt-body').scrollTop = 0;
    paint();
    if (G.Pad && G.Pad.refocus) G.Pad.refocus();
  }
  /** Marca lo puesto (sin rehacer los botones: el foco del mando no se mueve) y el «Ver N». */
  function paint() {
    if (!sh) return;
    $('flt-body').querySelectorAll('[data-fk]').forEach(b => {
      const g = sh.groups.find(x => x.k === b.dataset.fk);
      const on = isOn(g, sh.f, g.opts.find(o => String(o[0]) === b.dataset.fv)[0]);
      b.classList.toggle('on', on);
      b.setAttribute('aria-pressed', String(on));
    });
    const n = sh.count ? sh.count(sh.f) : null, a = active(sh.groups, sh.f).length;
    $('flt-ok').innerHTML = n == null ? esc(T('Listo')) : `${G.UI.svg('check', 18)}<span>${esc(G.I18n.f('Ver {x}', (sh.unit || (x => x))(n)))}</span>`;
    $('flt-ok').classList.toggle('none', n === 0);
    $('flt-clear').disabled = !a;
  }
  function close() {
    if (!isOpen()) return;
    $('scr-filt').classList.add('hidden');
    const o = sh;
    sh = null;
    if (o && o.onDone) o.onDone(o.f);
  }

  /**
   * La fila de lo puesto (encima de la lista): un botón por filtro con su ✕ y «Limpiar». Vacía si no hay nada.
   * onChange() tras quitar algo.
   */
  function chips(el, groups, f, onChange) {
    if (!el) return;
    const act = active(groups, f);
    el.classList.toggle('hidden', !act.length);
    if (!act.length) { el.innerHTML = ''; return; }
    el.innerHTML = act.map((a, i) => `<button type="button" class="chip on flt-a${a.c ? ' flt-ty' : ''}" data-i="${i}"${a.c ? ` style="--c:${a.c}"` : ''}`
      + ` aria-label="${esc(G.I18n.f('Quitar {x}', T(a.label)))}">${a.c ? '<i class="flt-dot" aria-hidden="true"></i>' : ''}<span>${esc(T(a.label))}</span>${G.UI.svg('close', 14)}</button>`).join('')
      + (act.length > 1 ? `<button type="button" class="chip flt-clr" data-all>${esc(T('Limpiar'))}</button>` : '');
    el.querySelectorAll('button').forEach(b => {
      b.onclick = () => {
        if (b.hasAttribute('data-all')) drop(groups, f);
        else { const a = act[+b.dataset.i]; drop(groups, f, a.k, a.v); }
        G.Audio.sfx('select');
        onChange();
      };
    });
  }

  // ================= elegir uno de tus Pokémon (Mejoras) =================
  const PAGE = 40;
  let pk = null, pkReady = false, pkIO = null;
  function pkInit() {
    if (pkReady) return;
    pkReady = true;
    const scr = $('scr-mpick');
    scr.querySelector('[data-back]').onclick = () => pkClose();
    let qT = 0;
    $('mpk-q').oninput = () => { clearTimeout(qT); qT = setTimeout(() => { if (pk) { pk.f.q = $('mpk-q').value; pkRender(); } }, 120); };
    $('mpk-q').onkeydown = e => { if (e.key === 'Escape' && $('mpk-q').value) { e.stopPropagation(); $('mpk-q').value = ''; pk.f.q = ''; pkRender(); } };
    $('mpk-more').onclick = () => {
      if (!pk) return;
      G.Audio.sfx('select');
      sheet({ title: 'Filtros', groups: pk.groups, f: pk.f, count: f => monFilter(pk.list, f).length, unit: pkUnit, onDone: () => pkRender() });
    };
    $('mpk-sort').onchange = () => { if (pk) { pk.f.sort = $('mpk-sort').value; pkRender(); } };
    addEventListener('keydown', e => {
      if (e.key !== 'Escape' || !pkOpen() || !onTop(scr)) return;
      const a = document.activeElement;
      if (a && a.id === 'mpk-q' && a.value) return;
      e.stopPropagation(); e.preventDefault(); pkClose();
    }, true);
  }
  const pkOpen = () => !!$('scr-mpick') && !$('scr-mpick').classList.contains('hidden');
  const pkUnit = n => (n === 1 ? G.T('1 Pokémon') : G.I18n.f('{x} Pokémon', n));

  /** Abre la ventana: dexes (los que se pueden elegir), cur (el de ahora), sub(d) (texto bajo el nombre), onPick(d). */
  function pickMon(o) {
    pkInit();
    // Lo puesto se recuerda (hasta recargar); la primera vez, ordenado por lo primero que pida quien la abre.
    const f = pk ? pk.f : Object.assign(mon0(), { sort: o.sorts && o.sorts.length ? o.sorts[0][0] : 'num' });
    pk = { ...o, f, groups: MON_GROUPS({ status: false }), list: o.dexes.map(d => G.DEX_BY[d]).filter(Boolean) };
    $('mpk-title').textContent = T(o.title || 'Elige Pokémon');
    $('mpk-q').value = f.q;
    const so = $('mpk-sort');
    so.innerHTML = [...(o.sorts || []), ...SORTS.filter(([k]) => k !== 'new')].map(([k, l]) => `<option value="${k}">${esc(T(l))}</option>`).join('');
    if (![...so.options].some(x => x.value === f.sort)) f.sort = so.options[0].value;
    so.value = f.sort;
    $('scr-mpick').classList.remove('hidden');
    pkRender(true);
  }
  function pkClose() {
    if (!pkOpen()) return;
    $('scr-mpick').classList.add('hidden');
    if (pk && pk.onClose) pk.onClose();
  }
  function pkRender(toCur) {
    const f = pk.f, grid = $('mpk-grid');
    let list = monFilter(pk.list, f, { names: 'all' });
    if (pk.sortBy && pk.sortBy[f.sort]) list.sort(pk.sortBy[f.sort]); else monSort(list, f.sort);
    pk.shown = list;
    $('mpk-count').textContent = list.length;
    const n = active(pk.groups, f).length;
    $('mpk-more').innerHTML = `${G.UI.svg('filter', 16)}<span>${esc(T('Filtros'))}</span>${n ? `<b class="dx-badge">${n}</b>` : ''}`;
    $('mpk-more').classList.toggle('on', n > 0);
    $('mpk-sort').parentElement.classList.toggle('on', f.sort !== $('mpk-sort').options[0].value);
    chips($('mpk-act'), pk.groups, f, () => pkRender());
    grid.innerHTML = '';
    pk.n = 0;
    if (!list.length) {
      grid.innerHTML = `<div class="empty-state dx-empty"><span class="ico-tile l">${G.Icons.html('ball', 60)}</span><b>${esc(T('Ninguno con estos filtros.'))}</b></div>`;
      return;
    }
    const at = toCur ? list.findIndex(p => p.dex === pk.cur) : -1;
    pkMore(Math.max(PAGE, at + 8));
    grid.scrollTop = 0;
    const cur = grid.querySelector('.mpk-cell.on');
    if (cur && toCur && cur.scrollIntoView) cur.scrollIntoView({ block: 'center' });
    if (G.Pad && G.Pad.refocus) G.Pad.refocus();
  }
  function pkMore(n = PAGE) {
    const grid = $('mpk-grid'), list = pk.shown;
    const old = grid.querySelector('.dex-more');
    if (old) { if (pkIO) pkIO.unobserve(old); old.remove(); }
    const end = Math.min(list.length, pk.n + n), s = save(), small = innerHeight < 521 || innerWidth < 600;
    for (let i = pk.n; i < end; i++) {
      const p = list[i];
      const b = document.createElement('button');
      b.type = 'button';
      b.className = `cell dx-cell mpk-cell r${p.rarity}` + (p.dex === pk.cur ? ' on' : '');
      b.dataset.dex = p.dex;
      b.setAttribute('aria-label', p.name);
      const shiny = p.dex === s.partner && !!s.partnerShiny && G.DB.ownsShiny(p.dex);
      const stat = statOf(p, f0().sort);
      b.innerHTML = `<span class="no">${String(p.dex).padStart(3, '0')}</span>` + (stat ? `<span class="dx-sv">${stat}</span>` : '');
      b.appendChild(G.UI.spriteCanvas(p.dex, small ? 64 : 76, small ? 52 : 62, { scale: 2, shadow: true, shiny }));
      const sub = pk.sub ? pk.sub(p.dex) : '';
      b.insertAdjacentHTML('beforeend', `<b>${esc(p.name)}</b>${sub ? `<small>${esc(sub)}</small>` : ''}`);
      b.onclick = () => { const cb = pk.onPick, d = p.dex; pkClose(); if (cb) cb(d); };
      grid.appendChild(b);
    }
    pk.n = end;
    if (pk.n >= list.length) return;
    const more = document.createElement('div');
    more.className = 'dex-more';
    grid.appendChild(more);
    if (!('IntersectionObserver' in window)) { pkMore(list.length); return; }
    pkIO = pkIO || new IntersectionObserver(es => { if (pk && es.some(e => e.isIntersecting)) pkMore(); }, { root: null, rootMargin: '300px' });
    pkIO.observe(more);
  }
  const f0 = () => (pk ? pk.f : mon0());

  return { mon0, monMatch, monFilter, monSort, statOf, tokens, SORTS, GEN_NAMES, MON_GROUPS, active, drop, sheet, chips, pickMon,
           norm, stages, styleOf, get open() { return isOpen(); } };
})();
