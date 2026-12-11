/* ============ run-ui.js — cartas de nivel, pausa y fin de run ============
 * Subir de nivel, objeto y vínculo usan la misma carta (cardEl: baldosa con el
 * icono a 60 px, insignia, nombre, chips de tipo / categoría / familia y
 * descripción). La pausa y el resumen comparten la lista de ataques
 * (movesTable). Los estilos, en «pantallas: partida» de css/style.css.
 * (1.0, bloque B) Las cinco son plantillas a pantalla completa (ui/nav.js): la pausa y el resumen, «Menú» (botones a la
 * izquierda; a la derecha, páginas para leer con LB / RB: setPage); las cartas, «Elección».
 */
G.RunUI = (() => {
  const $ = G.UI.$;
  let offers = null, offerCb = null, coopMode = false, discarding = false;

  /*
   * Al aparecer unas cartas (nivel, vínculo, objeto) no se pueden elegir
   * durante GUARD s y se ven apagadas: en plena pelea se pulsa 1-4 (o se toca
   * la pantalla) para cambiar de ataque y se elegía una carta sin querer.
   * Cambiar las cartas o el 2.º paso del vínculo no lo vuelven a poner: ahí ya
   * estás eligiendo a propósito.
   */
  const GUARD = 0.6;
  let guardUntil = 0, guardT = 0;
  function guard(box) {
    guardUntil = performance.now() + GUARD * 1000;
    box.classList.add('guard');
    clearTimeout(guardT);
    guardT = setTimeout(() => document.querySelectorAll('.cards.guard').forEach(b => b.classList.remove('guard')), GUARD * 1000);
  }
  const guarded = () => performance.now() < guardUntil;

  // ---------------- piezas comunes de las cartas ----------------

  /*
   * Nombre de cada familia de movimiento (kind de data/moves.js), para la chip
   * de las cartas, la pausa y el resumen. Las 23 de siempre y las 12 nuevas.
   * («Chaparrón» y no «Lluvia», que ya es el clima en los diccionarios.)
   */
  const KIND_NAME = {
    projectile: 'Proyectil', melee: 'Golpe', beam: 'Haz', orbit: 'Órbita', nova: 'Estallido', aura: 'Aura',
    buff: 'Potenciador', boomerang: 'Bumerán', chain: 'Cadena', mine: 'Minas', meteor: 'Meteoro',
    turret: 'Torreta', dash: 'Embestida', trail: 'Estela', cone: 'Abanico', homing: 'Teledirigido',
    bounce: 'Rebote', charge: 'Carga', spin: 'Giro', quake: 'Temblor', vortex: 'Vórtice', shove: 'Empujón',
    stun: 'Aturdimiento',
    // al estilo de Vampire Survivors (22-10-2026)
    lob: 'Parábola', knife: 'Ráfaga', cross: 'Aspas', column: 'Columna', sweep: 'Aguja', ricochet: 'Carambola',
    wipe: 'Barrido', ward: 'Escudo', ally: 'Aliados', wings: 'Aves', puddle: 'Charcos', dusting: 'Chaparrón'
  };
  // Las cartas de pasivo (afectan a todos los ataques) llevan «Pasivo» en vez de «Mejora».
  const PASSIVE = new Set(['area', 'dur', 'amt', 'pspd', 'luck']);

  /** Físico o Especial (los potenciadores, el lado que suben; si no, ''). */
  const catOf = m => G.Stats.NAME[m.cat || (m.stat === 'patk' ? 'physical' : m.stat === 'satk' ? 'special' : '')] || '';
  const typeCol = m => G.U.TYPE_COLOR[m.type] || '#9fb1c9';

  /** Chips de un movimiento: tipo, categoría (si withCat) y familia. */
  function moveChips(m, withCat = true) {
    const cat = withCat ? catOf(m) : '';
    return `<span class="tag-chip" style="background:${typeCol(m)}">${G.U.TYPE_NAME[m.type] || ''}</span>`
      + (cat ? `<span class="tag-chip cat">${cat}</span>` : '')
      + (KIND_NAME[m.kind] ? `<span class="fam-chip">${KIND_NAME[m.kind]}</span>` : '');
  }

  // ---------------- evoluciones a la vista (23-10-2026) ----------------

  /**
   * «Evoluciona con [icono] Potencia 2/5 · Nv. 5»: lo que pide un ataque para
   * evolucionar (ev: G.LevelUp.evoNeed): su pasiva al nivel ev.need (la mitad de su
   * máximo; 2/5 = la llevas a 2 de 5) y el ataque a su nivel máximo. Con la pasiva a
   * ese nivel, su nombre lleva ✓; con el ataque al máximo, el nivel también; con las dos, la
   * línea es dorada: lista para evolucionar (sale su carta dorada al subir; en
   * la píldora de la pausa y el resumen lo dice, más corto para que quepa).
   * m.evolved: nada. Sin evolución (potenciadores): «No evoluciona».
   */
  function evoHtml(m, ev, cls) {
    if (!m || m.evolved) return '';
    if (!ev) return `<span class="${cls} evo-none"><span class="evo-k">No evoluciona</span></span>`;
    const ok = `<span class="evo-ok">${G.UI.svg('check', 12)}</span>`;
    if (ev.ready && cls === 'mv-evo') {
      return `<span class="${cls} ready"><span class="evo-k">¡Lista para evolucionar!</span><span class="evo-need">${G.Icons.html(ev.icon, 18)}${ok}</span></span>`;
    }
    // Te falta esa pasiva y tus 4 huecos de pasiva ya están llenos: así no evolucionará.
    const blocked = ev.blocked && !ev.has;
    return `<span class="${cls}${ev.ready ? ' ready' : ev.has ? ' has' : blocked ? ' blocked' : ''}">`
      + `<span class="evo-k">Evoluciona con</span>`
      + `<span class="evo-need">${G.Icons.html(ev.icon, 18)}<b>${ev.title}</b><span class="evo-pn">${Math.min(ev.n || 0, ev.need || 1)}/${ev.need || 1}</span>${ev.has ? ok : ''}</span>`
      + (blocked ? '<span class="evo-no">Sin hueco de pasiva</span></span>'
                 : `<span class="evo-lv">· <span>Nv.</span> ${ev.lvl}${ev.max ? ok : ''}</span></span>`);
  }

  // ---------------- huecos de ataque y de pasiva (24-10-2026) ----------------

  /**
   * Como en Vampire Survivors: tus 4 huecos de ataque y tus 4 de pasiva (G.LevelUp.MAX_PASSIVES),
   * cada uno con su icono y su nivel (las pasivas, las veces que la has cogido); los
   * vacíos, «Libre». Lo enseñan la pausa (arriba del todo) y, en pequeño y sin niveles
   * (mini), la cabecera de las cartas de nivel.
   */
  /** Huecos de ataque vacíos que aún pueden llenarse (1.0, bloque C: fusionar no libera ninguno). */
  const freeAtk = pl => Math.max(0, pl.maxMoves - pl.moves.length);
  function slotsHtml(pl, mini = false) {
    const SZ = mini ? 20 : 30;
    const free = mini ? '<span class="sl sl-free"></span>' : '<span class="sl sl-free"><span>Libre</span></span>';
    const atk = [], pas = [];
    // (1.0, bloque C) Libres, sólo los que aún pueden llenarse: con 4 ataques (fusionados o no) no queda ninguno.
    for (let i = 0; i < pl.slots.length + freeAtk(pl); i++) {
      const g = pl.slots[i];
      if (!g || !g[0]) { atk.push(free); continue; }
      const m = g[0];
      atk.push(`<span class="sl ico-tile tint${m.evolved ? ' evo' : ''}${g.length > 1 ? ' bond' : ''}" style="--tile-c:${typeCol(m)}" title="${g.map(x => G.T(x.name)).join(' + ')}">`
        + G.Icons.html('move:' + m.id, SZ) + (mini ? '' : `<i class="sl-lv">${m.lvl}</i>`) + rarGems(slotRar(g), 'sl-rar')
        + (g.length > 1 ? `<i class="sl-plus">+${g.length - 1}</i>` : '') + '</span>');
    }
    const mine = G.LevelUp.passivesOf(pl), MAX = G.LevelUp.MAX_PASSIVES;
    for (let i = 0; i < Math.max(MAX, mine.length); i++) {
      const p = mine[i];
      if (!p) { pas.push(free); continue; }
      // (2.0: con su tope, «3/10» o «Máx.»; statMax: Réplica de Mejoras ya pone uno de los 4.)
      const cap = G.LevelUp.statMax(p.id, pl), lv = cap && G.LevelUp.isFull(p.id, pl) ? G.T('Máx.') : cap ? p.n + '/' + cap : p.n;
      pas.push(`<span class="sl ico-tile ${PASSIVE.has(p.id) ? 't-purple' : 't-blue'}" title="${p.def.title}">`
        + G.Icons.html(p.def.icon, SZ) + (mini ? '' : `<i class="sl-lv${cap && p.n >= cap ? ' max' : ''}">${lv}</i>`) + '</span>');
    }
    const group = (lbl, used, max, tiles, cls) => `<div class="sl-group ${cls}${used >= max ? ' full' : ''}">`
      + `<span class="sl-lbl"><b>${lbl}</b><span class="sl-n">${used}/${max}</span></span><span class="sl-row">${tiles.join('')}</span></div>`;
    return group('Ataques', pl.moves.length, pl.maxMoves, atk, 'sl-atk') + group('Pasivas', mine.length, MAX, pas, 'sl-pas');
  }

  /** Carta nueva (ataque o pasiva): qué hueco ocupa, «Hueco de ataque 3/4», o si es el último. */
  function slotNote(kind, used, max) {
    const last = used + 1 >= max, atk = kind === 'atk';
    const txt = last ? (atk ? 'Último hueco de ataque' : 'Último hueco de pasiva')
                     : (atk ? 'Hueco de ataque ' : 'Hueco de pasiva ') + (used + 1) + '/' + max;
    return `<span class="pc-slot${last ? ' last' : ''}">${txt}</span>`;
  }

  /**
   * Carta de mejora o pasivo: los ataques que hace evolucionar (e: G.LevelUp.evolvesWith).
   * Los tuyos, con su nombre y destacados (dorados si ya están al máximo: la
   * evolución sale al cogerla); los que aún puedes aprender, sólo el icono.
   */
  const MORE = 5;
  function evolvesHtml(e, onlyMine = false) {
    if (onlyMine && e) e = Object.assign({}, e, { more: [] });     // (cartas de nivel: sólo los tuyos)
    if (!e || (!e.mine.length && !e.more.length)) return '';
    const mine = e.mine.map(m => `<span class="evo-mv mine${m.ready ? ' ready' : ''}">${G.Icons.html('move:' + m.id, 24)}<b>${G.T(m.name)}</b></span>`).join('');
    const more = e.more.slice(0, MORE).map(id => `<span class="evo-mv">${G.Icons.html('move:' + id, 24)}</span>`).join('')
      + (e.more.length > MORE ? `<span class="evo-more">+${e.more.length - MORE}</span>` : '');
    return `<span class="pc-evo evo-for${e.mine.some(m => m.ready) ? ' ready' : e.mine.length ? ' has' : ''}">`
      + `<span class="evo-k">Hace evolucionar</span>${mine}${more}</span>`;
  }

  /**
   * (28-11-2026) Rareza de un ataque, para que se vea de un vistazo y sin depender del color: rombos de su color
   * (1 raro, 2 épico, 3 legendario; común, ninguno) y, en la chapa, su nombre. best: la más alta que cogió (−1 nada).
   */
  const rarGems = (r, cls = '') => (r > 0 ? `<span class="rar-gems${cls ? ' ' + cls : ''}" style="--rc:${G.Rarity.color(r)}">${'<i></i>'.repeat(r)}</span>` : '');
  const atkRar = (r, extra = '', cls = '', tip = '') => `<span class="atk-rar r${r}${cls ? ' ' + cls : ''}" style="--rc:${G.Rarity.color(r)}"${tip ? ` title="${tip}"` : ''}>`
    + `${rarGems(r)}<span>${G.Rarity.name(r)}</span>${extra}</span>`;
  /** La rareza más alta de un hueco (con su vínculo). */
  const slotRar = g => (G.CardRarity ? Math.max(-1, ...g.map(x => G.CardRarity.best(x))) : -1);

  const badge = (txt, cls = '') => `<span class="badge pc-badge${cls ? ' ' + cls : ''}">${txt}</span>`;
  /** «Nv. 2 → 3» (o «Nv. 2»): «Nv.» en su propio nodo para que se traduzca. */
  const lvBadge = (lvl, up, cls = 'blue') => badge(`<span>Nv.</span> ${lvl}${up ? ' → ' + (lvl + 1) : ''}`, cls);

  /**
   * Sello «Build» (21-11-2026, systems/build.js): lo que es de la build que planeaste lleva el marcapáginas turquesa
   * colgado de su baldosa, «Build» debajo y el borde turquesa (.in-build). Sólo ayuda visual.
   */
  const buildMark = () => `<span class="pc-build" title="${G.T('De tu build')}">${G.Icons.html('build', 30)}<b>Build</b></span>`;

  /**
   * Una carta. o: { cls, icon, tile (clase de la baldosa), tileC (color para .tint),
   * badge, eyebrow, title, chips, desc, evo (línea de evolución, abajo), build (es de tu build) }. i: su número (tecla 1-4).
   */
  function cardEl(o, i, onPick, ownSfx = true) {
    const el = document.createElement('div');
    el.className = 'card pick-card' + (o.cls ? ' ' + o.cls : '') + (o.build ? ' in-build' : '');
    el.style.setProperty('--i', i);
    if (o.tileC) el.style.setProperty('--pc', o.tileC);
    if (o.rc) el.style.setProperty('--rc', o.rc);
    el.innerHTML = `<span class="key">${i + 1}</span>
      <span class="pc-art"><span class="ico-tile pc-ico${o.tile ? ' ' + o.tile : ''}"${o.tileC ? ` style="--tile-c:${o.tileC}"` : ''}>${G.Icons.html(o.icon, 60)}</span>${o.build ? buildMark() : ''}${o.badge || ''}</span>
      <span class="pc-txt">${o.eyebrow ? `<span class="pc-eyebrow">${o.eyebrow}</span>` : ''}<span class="nm">${o.title}</span>`
      + `${o.chips ? `<span class="pc-chips">${o.chips}</span>` : ''}<span class="ds">${o.desc || ''}</span>${o.cl || ''}${o.evo || ''}</span>`;
    if (ownSfx) el.dataset.sfx = 'none';             // el juego pone su propio sonido al elegir
    el.onclick = onPick;
    return el;
  }

  /** Iconos de la cabecera (data-item-ico), la primera vez que se abre. */
  function headIcons(id) {
    $(id).querySelectorAll('[data-item-ico]').forEach(el => { if (!el.firstChild) el.innerHTML = G.Icons.html(el.dataset.itemIco, 30); });
  }

  // ---------------- subir de nivel ----------------

  /** @param coop  en grupo: tras elegir, se queda esperando a los demás */
  function showLevelUp(level, list, cb, coop = false) {
    offerCb = cb; coopMode = coop;
    headIcons('scr-levelup');
    $('lvl-num').textContent = level;
    $('lvl-wait').textContent = '';
    $('lvl-wait').classList.toggle('hidden', !coop);
    $('cards').classList.remove('done');
    levelSlots();
    renderCards(list);
    $('lvl-reroll').onclick = reroll;
    $('lvl-discard').onclick = toggleDiscard;
    G.UI.show('scr-levelup');
    fitSoon($('cards'));
    guard($('cards'));
  }

  /*
   * Carta con todo (hueco, chip Z, texto largo, nota de «rinde un N %» y línea de evolución)
   * en un móvil tumbado bajo (667x375): si no cabe, más apretada (.crowded), luego sin la nota
   * de «rinde» (.crowded2) y, si aun así no cabe, lo de dentro se desplaza (.crowded3): nunca se
   * corta. Se mira una vez al sacarlas (con la pantalla ya a la vista), no en cada fotograma.
   */
  const CROWD = ['crowded', 'crowded2', 'crowded3'];
  function fitCards(box) {
    for (const c of box.children) {
      for (let i = 0; i < CROWD.length && c.scrollHeight > c.clientHeight + 1; i++) c.classList.add(CROWD[i]);
    }
  }
  /**
   * (Bloque S, 08-12-2026) Se mira al sacarlas y otra vez cuando han acabado de entrar y de cargar los
   * iconos: medidas antes, una carta rara con mucho texto se quedaba sin apretar y su última línea
   * («Sin hueco de pasiva») salía cortada por el borde.
   */
  function fitSoon(box) {
    fitCards(box);
    setTimeout(() => { if (box.isConnected) fitCards(box); }, 450);
  }

  /** Cabecera de las cartas: cuántos huecos de ataque y de pasiva llevas (la tira la pone run-ui.js). */
  function levelSlots() {
    const pl = G.Game.player, head = document.querySelector('#scr-levelup .pick-head');
    if (!head) return;
    let el = $('lvl-slots');
    if (!el) { el = document.createElement('div'); el.id = 'lvl-slots'; el.className = 'lvl-slots'; head.appendChild(el); }
    el.innerHTML = pl ? slotsHtml(pl, true) : '';
  }

  /**
   * Cambiar las cartas: 1 vez gratis por partida y 1 más por cada jefe
   * derrotado (en grupo cuentan los jefes del equipo; cada uno tiene los suyos).
   */
  function rerollsLeft() {
    const p = G.Game.player;
    // 1 gratis + los comprados en Mejoras (antes, 1 más por cada jefe).
    return p ? Math.max(0, 1 + (p.rerollBonus || 0) - (p.rerolls || 0)) : 0;
  }

  function reroll() {
    if (!offers || rerollsLeft() <= 0) return;
    const p = G.Game.player;
    p.rerolls = (p.rerolls || 0) + 1;
    G.Audio.sfx('select');
    renderCards(G.LevelUp.offer(p));
    fitSoon($('cards'));
  }

  /*
   * Descartar (2.0): 2 por partida. Se pulsa el botón (o X, también en el mando) y luego la
   * carta: ese ataque o esa pasiva ya no sale en esta partida y las cartas se cambian.
   */
  function toggleDiscard() {
    const p = G.Game.player;
    if (!offers || !G.LevelUp.discardsLeft(p) || guarded()) return;
    setDiscarding(!discarding);
    G.Audio.sfx('select');
  }
  function setDiscarding(on) {
    discarding = on;
    $('lvl-discard').setAttribute('aria-pressed', on ? 'true' : 'false');
    $('cards').classList.toggle('discarding', on);
  }

  /*
   * (1.5, bloque F, 03-12-2026) «Antes → después» de la carta de subir un ataque: lo que sube ese nivel, ya agrandado por su
   * rareza (G.Moves.preview), en números («Proyectiles 2 → 3,3», «Recarga 0,52 s → 0,39 s»). La cantidad lleva decimales (se
   * lanza la parte entera) y unos cuadritos: uno por proyectil y el último a medias con lo que falta para el siguiente.
   * Daño: el de cada golpe con tu ataque; recarga, duración y demás tiempos, en segundos; el resto, en % del nivel 1.
   */
  const UP_KEYS = {
    count: { l: 'Cantidad', d: 1 }, pierce: { l: 'Perforación', d: 1 }, bounce: { l: 'Rebotes', d: 1 }, stacks: { l: 'Pilas', d: 1 },
    dmg: { l: 'Daño' }, cd: { l: 'Recarga', s: 2 }, rate: { l: 'Cadencia', s: 2 }, dur: { l: 'Duración', s: 1 }, stun: { l: 'Aturdimiento', s: 1 },
    pct: { l: 'Efecto', p: 1 }, radius: { l: 'Área' }, size: { l: 'Tamaño' }, width: { l: 'Ancho' }, height: { l: 'Alto' }, life: { l: 'Alcance' },
    speed: { l: 'Velocidad' }, turn: { l: 'Giro' }, pull: { l: 'Atracción' }, knock: { l: 'Empuje' }, amount: { l: 'Potencia' },
    charge: { l: 'Carga' }, heal: { l: 'Curación' }, ring: { l: 'Círculo' }, blast: { l: 'Explosión' }, grav: { l: 'Caída' }, curl: { l: 'Espiral' }
  };
  const nf = (v, d = 0) => (Math.round(v * Math.pow(10, d)) / Math.pow(10, d)).toLocaleString(G.I18n.locale);
  /** Cuadritos de una cantidad b (a: la de antes, para marcar los nuevos): enteros llenos y el último a medias. */
  function qBoxes(a, b, MAXB = 10) {
    const n = Math.floor(b + 1e-6), fr = b - n, old = Math.floor(a + 1e-6);
    const part = fr > 0.005, from = Math.max(0, n - (MAXB - (part ? 1 : 0)));
    let out = from > 0 ? '<i class="qb-more">…</i>' : '';
    for (let i = from; i < n; i++) out += `<i class="qb${i >= old ? ' new' : ''}"></i>`;
    if (part) out += `<i class="qb part" style="--f:${Math.round(fr * 100)}%"></i>`;
    return `<span class="qboxes" aria-hidden="true">${out}</span>`;
  }
  /** Las líneas «antes → después» de la carta de subir el ataque m con rareza r (para G.Classic.box). */
  function upRows(m, r) {
    const pl = G.Game.player, pv = m && m.def && G.Moves.preview ? G.Moves.preview(m, r, pl && pl.pass) : null;
    if (!pv) return [];
    const { a, b } = pv, lv1 = G.Moves.instance(m.id, 1) || {}, rows = [];
    const keys = Object.keys(pv.mods).filter(k => UP_KEYS[k] && typeof a[k] === 'number' && typeof b[k] === 'number' && Math.abs(b[k] - a[k]) > 1e-9);
    keys.sort((x, y) => (y === 'count') - (x === 'count'));
    for (const k of keys) {
      const K = UP_KEYS[k];
      let label = K.l, va, vb, extra = '';
      if (k === 'count') {
        label = G.Moves.passiveAffects(m.kind, 'amt') ? 'Proyectiles' : 'Cantidad';
        va = nf(a.count, 1); vb = nf(b.count, 1); extra = qBoxes(a.count, b.count);
      } else if (K.d) { va = nf(a[k], K.d); vb = nf(b[k], K.d); }
      else if (k === 'dmg') {
        const atk = pl ? pl.atkFor(m) : 1, x = a.dmg * atk, y = b.dmg * atk, d = y < 10 ? 1 : 0;
        va = nf(x, d); vb = nf(y, d);
      } else if (K.s) { va = nf(a[k], K.s) + ' s'; vb = nf(b[k], K.s) + ' s'; }
      else if (K.p) { va = nf(a[k] * 100) + ' %'; vb = nf(b[k] * 100) + ' %'; }
      else {
        const base = lv1[k];
        if (!(base > 0)) continue;
        va = nf(a[k] / base * 100) + ' %'; vb = nf(b[k] / base * 100) + ' %';
      }
      if (va === vb) continue;
      rows.push({ label, a: va, b: vb, up: 1, extra });
    }
    return rows.slice(0, 2);          // (v15-pulir-mando) las 2 que más cuentan: la carta no se llena de números
  }

  /** El movimiento de una carta de nivel (definición o el tuyo), o null. */
  function moveOf(c) {
    const id = String(c.key || '').split(':')[1] || '';
    const pl = G.Game.player;
    if (c.type === 'new') return G.Moves.BY_ID[id] || null;
    if (c.type === 'up' || c.type === 'evo') return (pl && pl.moves.find(m => m.id === id)) || G.Moves.BY_ID[id] || null;
    return null;
  }

  /**
   * (1.5, bloque G) «Antes → después» de un potenciador (Danza Dragón, Danza Espada, Maquinación...): lo que da con todas
   * sus pilas, «Ataque ×1,24 → ×1,32 (3 → 4 pilas)»; la defensa, lo que frena del daño. evo: al evolucionar.
   */
  const BUFF_NAME = { atk: 'Ataque', patk: 'Ataque', satk: 'At. Esp.', spd: 'Velocidad', def: 'Defensa', regen: 'Regeneración',
                      dd3: 'Defensa o At. Esp.' };
  function buffBox(m, evo) {
    const rows = (m ? G.Moves.buffRows(m, evo) : []).filter(r => r.a[0] !== r.b[0] || r.a[1] !== r.b[1]);     // (lo que no cambia, fuera)
    const n2 = v => v.toLocaleString(G.I18n.locale, { minimumFractionDigits: 2, maximumFractionDigits: 2 });
    const val = (k, [n, v]) => !n ? '—' : k === 'def' ? '−' + Math.round(v * 100) + ' %' : k === 'regen' ? '+' + n2(v) + '/s'
      : k === 'dd3' ? G.I18n.f('{x} pilas', n) : '×' + n2(1 + v);
    return G.Classic.box(rows.map(r => ({ label: BUFF_NAME[r.k], a: val(r.k, r.a), b: val(r.k, r.b), up: 1,
      extra: r.k !== 'dd3' && r.a[0] !== r.b[0] ? `<span class="cl-l">${G.I18n.f('({x} pilas)', r.a[0] + ' → ' + r.b[0])}</span>` : '' })));
  }

  /** Lo que lleva cada carta de nivel según su clase (ver systems/levelup.js). */
  /*
   * (v15-pulir-mando, 08-12-2026) Cartas más sencillas: sólo el tipo (sin categoría ni familia), el hueco sólo si es el
   * último, la rareza sólo si no es común, la evolución sólo si ya llevas su pareja (o la pierdes), el texto o los
   * números (no los dos) y como mucho 2 líneas de «antes → después». Lo completo sigue en la pausa.
   */
  const typeChip = m => `<span class="tag-chip" style="background:${typeCol(m)}">${G.U.TYPE_NAME[m.type] || ''}</span>`;
  /*
   * (Bloque 5 del cuestionario, 11-12-2026) El dueño pidió cartas «más simples» con un ajuste (Ajustes › Juego › Cartas de
   * nivel: 'simple' de serie o 'detail') y que avisen de la sinergia («evoluciona con X»). Simples: sin los cuadros de
   * «antes → después», sin la nota de «rinde un N %» ni la línea de la rareza; el texto corto y una línea de sinergia.
   * Detalladas: lo de antes, y además las pasivas enseñan también los ataques que aún puedes aprender y evoluciona con ella.
   * La sinergia sale siempre (antes, en las de ataque sólo si ya llevabas su pasiva).
   */
  const simpleCards = () => G.Settings.get('cards') !== 'detail';
  /** Simple: «Evoluciona con [icono] Potencia» (marcada si ya la llevas; tachada si ya no te cabe). */
  function evoMini(m, ev) {
    if (!m || m.evolved || !ev) return '';
    const ok = `<span class="evo-ok">${G.UI.svg('check', 12)}</span>`, blocked = ev.blocked && !ev.has;
    return `<span class="pc-evo evo-mini${ev.ready ? ' ready' : ev.has ? ' has' : blocked ? ' blocked' : ''}">`
      + `<span class="evo-k">${ev.ready ? '¡Lista para evolucionar!' : 'Evoluciona con'}</span>`
      + `<span class="evo-need">${G.Icons.html(ev.icon, 18)}<b>${ev.title}</b>${ev.has ? ok : ''}</span>`
      + (blocked ? '<span class="evo-no">Sin hueco de pasiva</span>' : '') + '</span>';
  }
  const evoShort = (m, ev) => (!ev ? '' : simpleCards() ? evoMini(m, ev) : evoHtml(m, ev, 'pc-evo'));
  const stripFit = d => String(d || '').replace(/ ?<span class="fit-low">[\s\S]*?<\/span>/, '');
  const lastSlot = (kind, used, max) => (used + 1 >= max ? slotNote(kind, used, max) : '');
  function levelCard(c) {
    const o = levelCardFull(c);
    if (!simpleCards()) return o;
    // Simple: fuera los números de «antes → después» (salvo si es todo lo que dice), la nota de «rinde» y la línea de la rareza.
    const out = Object.assign({}, o, { desc: stripFit(String(o.desc || '').replace(/<span class="pc-rar">[\s\S]*?<\/span><\/span>/, '')) });
    if (out.desc.trim() || c.type === 'evo') out.cl = '';
    if (!out.desc.trim() && c.desc) { out.desc = stripFit(c.desc); out.cl = ''; }
    return out;
  }
  function levelCardFull(c) {
    const m = moveOf(c);
    const chips = m ? typeChip(m) : '';
    // Con qué evoluciona (las cartas de antes de esta versión no lo traen: se calcula aquí).
    let ev = m && (c.evo !== undefined ? c.evo : G.LevelUp.evoNeed(m, G.Game.player));
    // La mejora que lo deja al máximo con la carta ya cogida: al elegirla, queda listo.
    if (ev && c.type === 'up' && ev.has && m.lvl + 1 >= ev.lvl) ev = Object.assign({}, ev, { max: true, ready: true });
    const evo = m && c.type !== 'evo' ? evoShort(m, ev) : '';
    const pl = G.Game.player;
    if (c.type === 'evo') return { cls: 'evo', icon: c.icon, tile: 't-gold', badge: badge('EVOLUCIÓN', 'gold'), title: c.title, chips, desc: c.desc, evo,
                                   cl: buffBox(m, true) };
    // (El que hace evolucionar a tu Pokémon —Tangela con Poder Pasado—, dorado y lo dice arriba.)
    if (c.type === 'new') return { cls: 'is-new' + (c.evoTo ? ' unlocks' : ''), icon: c.icon, tile: 'tint', tileC: c.color, badge: badge('¡Nuevo!'), title: c.title, chips: chips + zChip(m), desc: c.desc, evo,
                                   eyebrow: c.evoTo && G.DEX_BY[c.evoTo] ? `<span class="pc-slot evo-mon">${G.I18n.f('¡Evoluciona a {x}!', G.T(G.DEX_BY[c.evoTo].name))}</span>`
                                     : pl ? lastSlot('atk', pl.moves.length, pl.maxMoves) : '' };
    // (1.0, bloque D) Con rareza: su chapa arriba, el borde con su brillo y el extra que da, del color de la rareza.
    // (28-11-2026) Más a la vista: carta teñida y marco grueso de su color, chapa con rombos y nombre (la común, en gris).
    if (c.type === 'up') {
      const r = c.r | 0, rc = G.Rarity.color(r);
      // (1.5, bloque F) Lo que sube, en números y ya con su rareza: «Proyectiles 2 → 3,3» con cuadritos.
      // (1.5, bloque G) Los potenciadores, con sus pilas: «Ataque ×1,24 → ×1,32 (3 → 4 pilas)».
      const cl = m && m.kind === 'buff' ? buffBox(m) : m ? G.Classic.box(upRows(m, r)) : '';
      return { cls: 'is-up rar-on r' + r, rc, icon: c.icon, tile: 'tint', tileC: c.color, badge: lvBadge(m ? m.lvl : 1, true), title: c.title, chips: '',
               eyebrow: r > 0 ? atkRar(r) : '',
               desc: (cl ? '' : c.desc) + (c.rx ? `<span class="pc-rar">${G.Icons.html('luck', 20)}<span>${c.rx}</span></span>` : ''), evo, cl };
    }
    // Mejora de la run (stat o pasivo): los ataques que hace evolucionar. Si
    // desbloquea ya una evolución (el ataque está al máximo), dorada. Una pasiva que
    // ya llevas sube de nivel («Nv. 2 → 3»); una nueva dice qué hueco de pasiva ocupa.
    const id = String(c.key || '').slice(5), unlocks = !!c.tag && c.tag !== 'Mejora', passive = PASSIVE.has(id);
    const n = (pl && pl.statsTaken && pl.statsTaken[id]) || 0, slot = pl && G.LevelUp.isPassive(id);
    // Pasiva nueva que llena el último hueco mientras un ataque tuyo pide otra: lo avisa (en rojo).
    const lost = slot && !n ? G.LevelUp.wouldBlock(pl, id) : [];
    const warn = lost.length ? `<span class="pc-warn">${G.I18n.f('Te quedarás sin la evolución de {x}',
      lost.slice(0, 2).map(m => G.T(m.name)).join(', ') + (lost.length > 2 ? '…' : ''))}</span>` : '';
    // (1.5) Las pasivas, con rareza como las mejoras de ataque: su chapa arriba, el marco de su color y lo que agranda.
    const rar = slot && c.r != null, r = c.r | 0;
    return {
      cls: 'is-stat' + (unlocks ? ' unlocks' : '') + (rar ? ' rar-on r' + r : ''), rc: rar ? G.Rarity.color(r) : '', icon: c.icon, tile: unlocks ? 't-gold' : passive ? 't-purple' : 't-blue',
      badge: slot && n > 0 ? lvBadge(n, true, passive ? 'purple' : 'ghost') : passive ? badge('Pasivo', 'purple') : badge('Mejora', 'ghost'),
      eyebrow: (rar && r > 0 ? atkRar(r) : '') + (slot && !n ? lastSlot('pas', G.LevelUp.passivesOf(pl).length, G.LevelUp.MAX_PASSIVES) : ''),
      title: c.title, chips: '', desc: c.desc + (c.rx ? `<span class="pc-rar">${G.Icons.html('luck', 20)}<span>${c.rx}</span></span>` : ''),
      // (1.5, bloque E) Lo que sube en número clásico: «At. Esp. 211 → 230» (Vigor, Potencia, Carrera, Coraza).
      cl: pl ? G.Classic.box(G.Classic.cardDelta(pl, id, c.x || 1)) : '',
      evo: (c.evolves ? evolvesHtml(c.evolves, simpleCards()) : unlocks ? `<span class="evo-hint">${c.tag}</span>` : '') + warn
    };
  }

  function renderCards(list) {
    offers = list;
    G.Reg.offered(list);              // (registro de la partida: qué cartas salieron y cuál elegiste)
    const left = rerollsLeft();
    $('lvl-rr-n').textContent = left;
    $('lvl-reroll').classList.toggle('hidden', left <= 0);
    const rr = $('lvl-reroll').querySelector('.rr-ico');
    if (rr && !rr.firstChild) rr.innerHTML = G.Icons.html('reroll', 30);
    const box = $('cards'), p = G.Game.player;
    box.innerHTML = '';
    list.forEach((c, i) => {
      const el = cardEl(Object.assign(levelCard(c), { build: G.Build.card(p, c) }), i, () => pick(i));
      if (!G.LevelUp.canDiscard(p, c)) el.classList.add('no-discard');
      if (c.r != null) el.dataset.r = c.r;          // (rareza 0-3: la lee el bot, tools/curve.cjs)
      box.appendChild(el);
    });
    const dc = G.LevelUp.discardsLeft(p);
    $('lvl-dc-n').textContent = dc;
    $('lvl-discard').classList.toggle('hidden', !dc || !list.some(c => G.LevelUp.canDiscard(p, c)));
    const di = $('lvl-discard').querySelector('.dc-ico');
    if (di && !di.firstChild) di.innerHTML = G.UI.svg('close', 20);
    setDiscarding(false);
    // Todo al máximo (curarte un poco o monedas): la casilla para que se elija sola desde ahora.
    const full = list.length > 0 && list.every(c => c.full);
    $('lvl-always').classList.toggle('hidden', !full);
    $('lvl-always-cb').checked = false;
  }

  /** @param auto  la elige el juego (Ajustes → «Al subir con todo al máximo»): sin la espera anti-toques */
  function pick(i, auto = false) {
    if (!offers || !offers[i] || (!auto && guarded())) return;
    if (discarding) {
      const p = G.Game.player;
      if (!G.LevelUp.discard(p, offers[i])) return;
      G.Audio.sfx('select');
      renderCards(G.LevelUp.offer(p));
      fitSoon($('cards'));
      return;
    }
    const c = offers[i], cb = offerCb;
    offers = null; offerCb = null;
    G.Reg.picked(c);
    // «Elegir siempre esta opción»: se guarda en Ajustes y ya no se pregunta.
    if (c.full && !auto && $('lvl-always-cb').checked) {
      G.Settings.set('maxPick', c.full);
      G.UI.toast(G.T('Se elegirá sola a partir de ahora. Puedes cambiarlo en Ajustes.'), 3200);
    }
    $('lvl-reroll').classList.add('hidden');
    $('lvl-discard').classList.add('hidden');
    $('lvl-always').classList.add('hidden');
    if (coopMode) {
      // Se queda la carta elegida a la vista mientras eligen los demás.
      $('cards').querySelectorAll('.card').forEach((el, j) => el.classList.toggle('picked', j === i));
      $('cards').classList.add('done');
    } else G.UI.hide('scr-levelup');
    cb(c);
  }

  /** Cooperativo: quién falta por elegir. */
  function setWaiting(names) {
    const me = G.Social.me ? G.Social.me.name : '';
    const others = names.filter(n => n !== me);
    const list = a => new Intl.ListFormat(G.I18n.locale, { style: 'long', type: 'conjunction' }).format(a);
    $('lvl-wait').setAttribute('translate', 'no');
    $('lvl-wait').textContent = !names.length ? ''
      : !others.length ? G.T('Elige tu carta')
      : names.includes(me) ? G.I18n.f('Faltan por elegir: {x}', list([...others, G.T('tú')]))
      : G.I18n.f('Esperando a {x}…', list(others));
  }

  function closeLevelUp() {
    offers = null; offerCb = null;
    $('cards').classList.remove('done');
    G.UI.hide('scr-levelup');
  }

  // ---------------- resumen final ----------------
  // (26-10-2026: sin el aviso de Ko-fi ni la tarjeta de Guardar —la partida se sube sola—, y
  //  en una rejilla en vez de columnas CSS: en el iPhone la tarjeta de la 2.ª columna salía
  //  cortada y montada sobre «Movimientos».)

  /** Baldosa de una cifra del resumen: icono, número y qué es (full: la cifra entera, si se ha acortado). */
  const ovTile = (icon, label, value, full = '') =>
    `<div class="ov-tile"${full ? ` title="${full}"` : ''}><span class="ico-tile s">${G.Icons.html(icon, 30)}</span><b>${value}</b><span>${label}</span></div>`;

  /**
   * (1.5, bloque E) Sus estadísticas clásicas al empezar → al acabar (G.Classic). (Bloque S, 08-12-2026) En la
   * columna de la izquierda, debajo de «Volver al menú» y con su sprite: antes iba al final del resumen y la
   * columna se quedaba vacía (en PC, media pantalla).
   */
  function ovClassic(cl) {
    if (!cl || !G.Classic) return '';
    const C = G.Classic, name = G.Mons && G.Mons.name ? G.Mons.name(cl.name) : cl.name;
    return `<div class="ov-cl"><div class="ov-cl-head"><span class="ov-cl-av" aria-hidden="true"></span><span class="ov-lbl">${G.T('Tu Pokémon')}<b translate="no">${name}</b><small>${G.T('al empezar → al acabar')}</small></span></div>
      <div class="ov-cl-grid">${C.KEYS.map(k => C.change(C.NAME[k], cl.a[k], cl.b[k])).join('')}</div></div>`;
  }
  function showOver(r, onBack, onReplay) {
    $('over-title').textContent = r.dead ? 'Has caído…' : 'Run terminada';
    $('scr-over').classList.toggle('is-dead', !!r.dead);
    $('over-ico').innerHTML = G.Icons.html(r.dead ? 'revive' : 'star', 60);
    $('over-record').classList.toggle('hidden', !r.record);
    // (1.5, bloque W) Sin fin y desafío del día: su nombre y tu mejor marca en ese modo, encima del título.
    const md = r.mode, eyebrow = $('over-title').parentNode.querySelector('.eyebrow');
    if (eyebrow) eyebrow.textContent = !md ? 'Resumen de la partida'
      : G.I18n.f(md.mode === 'daily' ? 'Desafío del día · tu mejor marca: {x}' : 'Modo sin fin · tu récord: {x}', G.U.mmss(md.best));
    const n = v => Math.round(v || 0).toLocaleString(G.I18n.locale);
    // Daño de millones: abreviado («1,2 M») para que quepa en su baldosa (la cifra entera, al pasar el ratón).
    const big = v => {
      if ((v || 0) < 1e6) return n(v);
      try { return new Intl.NumberFormat(G.I18n.locale, { notation: 'compact', maximumFractionDigits: 1 }).format(v); } catch (e) { return n(v); }
    };
    const dmg = (icon, label, v) => ovTile(icon, label, big(v), (v || 0) >= 1e6 ? n(v) : '');
    const tickets = r.t1 || r.t10 ? `<div class="ov-tickets"><span class="ov-lbl">Tickets del gacha</span>
        ${r.t1 ? `<span class="ov-tk"><span class="ico-tile s">${G.Icons.html('ticket', 30)}</span><b>+${r.t1}</b></span>` : ''}
        ${r.t10 ? `<span class="ov-tk"><span class="ico-tile s t-purple">${G.Icons.html('ticket10', 30)}</span><b>+${r.t10}</b></span>` : ''}</div>` : '';
    // (1.0) Plantilla «Menú»: las monedas y «Volver al menú» a la izquierda; a la derecha, en páginas (LB / RB), el
    // resumen, los movimientos y los shinies.
    $('over-coins').innerHTML = `<div class="ov-coins">
          <span class="ico-tile l round t-gold">${G.Icons.html('coin', 60)}</span>
          <div class="ov-coins-txt"><span class="ov-lbl">Pokémonedas ganadas</span><b class="ov-big">+${n(r.coins)}</b><small>${r.breakdown}</small></div>
          ${tickets}
        </div>`;
    // (Repaso, 08-12-2026) Daño por minuto, nivel y vida y momentos clave de esta partida (ui/review-ui.js).
    let review = '';
    try { if (G.Reg.lastRun && G.Review) review = G.Review.html(G.Reg.lastRun); } catch (e) { console.warn('[Repaso]', e); }
    $('over-stats').innerHTML = `
      <div class="fs-pg ov-top" data-pg="sum">
        <div class="ov-figs">
          <div class="ov-tiles">${ovTile('clock', 'Tiempo', G.U.mmss(r.time))}${ovTile('up', 'Nivel', r.level)}${ovTile('ball', 'Derrotados', n(r.kills))}${ovTile('crown', 'Jefes', r.bosses)}${r.megas ? ovTile('mring', 'Megas', r.megas) : ''}</div>
          ${r.judge ? `<div class="ov-judge"><span class="ico-tile s t-gold">${G.Icons.html('ball4', 30)}</span>
            <div class="grow"><span class="ov-lbl">Ante Arceus</span><b>${G.U.mmss(r.judge.time)} · ${r.judge.bosses} ${r.judge.bosses === 1 ? 'legendario' : 'legendarios'}</b></div></div>` : ''}
          <div class="ov-tiles ov-dmg">${dmg('choiceband', 'Daño total', r.dealt)}${dmg('rockyhelmet', 'Daño recibido', r.taken)}${dmg('berry', 'Curación', r.healed)}</div>
        </div>
      </div>
      <section class="fs-pg ov-sec ov-moves" data-pg="moves"><h3>Movimientos</h3>
        ${r.moves.length ? movesTable(r.moves, r.time, false) : '<p class="muted">—</p>'}</section>
      ${review ? `<section class="fs-pg ov-sec ov-review" data-pg="review"><h3>Repaso de la partida</h3>${review}</section>` : ''}
      ${r.caught && r.caught.length ? `<section class="fs-pg ov-sec caught" data-pg="caught"><h3>${G.Icons.html('shiny', 18)}<span>${r.caught.length} Shinies conseguidos</span></h3>
        <div class="caught-row" id="over-caught"></div></section>` : ''}`;
    $('over-pg-caught').classList.toggle('hidden', !(r.caught && r.caught.length));
    $('over-pg-review').classList.toggle('hidden', !review);
    $('btn-again').onclick = onBack;
    // (Calidad de vida, 08-12-2026) «Jugar otra vez»: otra partida con el mismo Pokémon sin pasar por el menú. En una sala
    //  de cooperativo no sale (manda el anfitrión), ni con una versión nueva esperando (al menú, para recargar).
    const again = !!onReplay && !G.Social.room && !(G.Updater && G.Updater.pending);
    $('btn-replay').classList.toggle('hidden', !again);
    $('btn-replay').onclick = again ? onReplay : null;
    if (r.caught && r.caught.length) {
      const row = $('over-caught');
      for (const c of r.caught) {
        const w = document.createElement('div');
        w.appendChild(G.UI.spriteCanvas(c.dex, 90, 72, { shiny: true, lively: true, scale: 2 }));
        w.insertAdjacentHTML('beforeend', `<small><b>${G.DEX_BY[c.dex].name}</b>${c.isNew ? '<span class="gold"> · ¡nuevo!</span>' : ''}</small>`);
        row.appendChild(w);
      }
    }
    $('over-mon').innerHTML = ovClassic(r.cl);
    const av = $('over-mon').querySelector('.ov-cl-av');
    if (av && r.cl.dex && G.DEX_BY[r.cl.dex]) av.appendChild(G.UI.spriteCanvas(r.cl.dex, 56, 56, { scale: 2, shiny: r.cl.shiny }));
    headIcons('scr-over');
    G.UI.show('scr-over');
    setPage('scr-over', 'over-stats', 'sum');
  }

  // ---------------- objeto ----------------

  // (21-11-2026, objetos con rareza y evolución: data/items.js.)
  const mmss = s => { s = Math.max(0, Math.ceil(s)); return Math.floor(s / 60) + ':' + String(s % 60).padStart(2, '0'); };
  /** Chapita de la rareza (con ★ si ha evolucionado). */
  const rarBadge = (r, evo) => `<span class="rar-badge${evo ? ' evo' : ''}" style="--rc:${G.Items.color(r)}">${G.Items.rarName(r)}${evo ? ' ★' : ''}</span>`;
  /** Lo que hace, una frase por línea (cada una se traduce sola). */
  const itemLines = (id, r, evo) => G.Items.lines(id, r, evo).map(l => `<span class="it-ln">${l}</span>`).join('');
  /** Cómo va su evolución: «Evoluciona en 6:20» o «Evolucionado». */
  // (who: el nombre delante, cuando la carta habla de dos objetos.)
  const itemProg = (it, who) => (who ? `<span class="it-who">${who}:</span> ` : '') + (it.evo ? `<span class="it-prog done">${G.T('Evolucionado')}</span>`
    : `<span class="it-prog"><span>Evoluciona en</span> <b>${mmss(G.Items.EVO_T - it.t)}</b></span>`);
  /** Lo que ganará al evolucionar (para el que aún no lo ha hecho). */
  const itemEvo = (id, r) => `<span class="pc-evo it-evo"><span>A los 10 min llevándolo evoluciona a</span> <b>${G.Items.BY[id].evo}</b>: `
    + G.Items.evoLines(id, r).map(l => `<span>${l}</span>`).join(' ') + '</span>';

  /**
   * Has encontrado un objeto (clave 'id:r') y no tienes hueco libre: ¿con cuál te quedas?
   * Una carta para quedarte con lo que llevas y una por cada objeto que puedes cambiar (same: el mismo
   * objeto de menos rareza, sólo ése). cb(hueco) o cb(-1) para quedarte como estabas.
   */
  function showItemChoice(pl, k, same, cb) {
    headIcons('scr-item');
    const o = G.Items.parse(k), N = G.Items.BY[o.id], two = pl.itemSlots() > 1;
    $('item-sub-t').textContent = two ? 'Llevas dos: elige cuál cambias' : 'Sólo puedes llevar uno';
    const box = $('item-cards');
    box.innerHTML = '';
    const mine = pl.items, names = mine.map(i => G.Items.nameOf(i));
    const cards = [{ slot: -1, cls: 'is-cur', icon: mine[0].id, tile: 'tint', tileC: G.Items.color(mine[0].r), eyebrow: 'Quedarme con',
      build: mine.length === 1 && G.Build.item(pl, mine[0].id),
      title: names.join(' + '), badge: mine.length === 1 ? rarBadge(mine[0].r, mine[0].evo) : '',
      desc: (mine.length === 1 ? itemLines(mine[0].id, mine[0].r, mine[0].evo) + itemProg(mine[0]) : mine.map((it, j) => `<span class="it-ln">${itemProg(it, names[j])}</span>`).join('')) }];
    for (const i of same >= 0 ? [same] : mine.map((_, j) => j)) {
      const lost = !mine[i].evo && mine[i].t >= 30 ? `<span class="it-lost">${G.T('Pierdes el progreso de')} ${names[i]}</span>` : '';
      cards.push({ slot: i, cls: 'is-next', icon: o.id, tile: 'tint', tileC: G.Items.color(o.r), eyebrow: mine.length > 1 || same >= 0 ? 'Cambiar ' + names[i] + ' por' : 'Cambiar a',
        title: N.name, badge: rarBadge(o.r), desc: itemLines(o.id, o.r, false) + lost, evo: itemEvo(o.id, o.r), build: G.Build.item(pl, o.id) });
    }
    cards.forEach((c, i) => box.appendChild(cardEl(c, i, () => { if (guarded()) return; G.UI.hide('scr-item'); cb(c.slot); }, false)));
    $('item-keys').innerHTML = cards.map((_, i) => '<kbd>' + (i + 1) + '</kbd>').join(' ');
    G.UI.show('scr-item');
    fitSoon(box);              // (bloque S: en 667 el texto de la evolución salía cortado)
    guard(box);
  }

  // ---------------- vínculo: qué movimientos se fusionan ----------------

  let bond = null;          // { opt, cb, first, list }

  /**
   * @param opt  pl.bondOptions(): 'add' (uno suelto al grupo) o 'pair' (dos sueltos, en dos pasos)
   * @param cb   recibe la lista de movimientos que se juntan
   */
  function showBond(opt, cb) {
    bond = { opt, cb, first: null, list: [] };
    headIcons('scr-bond');
    $('bond-back').onclick = bondBack;
    renderBond();
    G.UI.show('scr-bond');
    guard($('bond-cards'));
  }

  function renderBond() {
    const { opt, first } = bond;
    const names = ms => ms.map(m => G.T(m.name)).join(' + ');
    const step2 = opt.mode === 'pair' && first;
    $('bond-sub').textContent = opt.mode === 'add' ? 'Elige qué movimiento se une a ' + names(opt.group)
      : step2 ? '¿Con cuál unes ' + G.T(first.name) + '?' : 'Elige el primer movimiento que vas a unir';
    if (opt.over && !step2) $('bond-sub').textContent = 'Une movimientos o elige la Sobrefusión';
    $('bond-back').classList.toggle('hidden', !step2);
    bond.list = step2 ? opt.loose.filter(m => m !== first) : opt.loose;
    const box = $('bond-cards');
    box.innerHTML = '';
    bond.list.forEach((m, i) => {
      const desc = opt.mode === 'add' ? 'Se lanzará a la vez que ' + names(opt.group) + '.'
        : step2 ? 'Se lanzará a la vez que ' + G.T(first.name) + '.'
        : m.desc || '';
      box.appendChild(cardEl({ cls: opt.mode === 'add' || step2 ? 'bond' : '', icon: 'move:' + m.id, tile: 'tint', tileC: typeCol(m),
        badge: lvBadge(m.lvl, false, 'ghost'), title: G.T(m.name), chips: moveChips(m, false), desc, build: G.Build.fuse(G.Game.player, m.id),
        evo: evoHtml(m, G.LevelUp.evoNeed(m, G.Game.player), 'pc-evo') }, i, () => pickBond(i)));
    });
    // (07-11-2026) Sobrefusión: con un grupo de 4 ya hecho, la última carta sube su daño en vez de unir ataques nuevos.
    if (opt.over && !step2) {
      const o = opt.over, pct = Math.round(o.k * 100);
      box.appendChild(cardEl({ cls: 'bond', icon: 'bond', tile: 'tint', tileC: '#ff8ad8',
        badge: badge('★' + o.n + ' → ★' + (o.n + 1), 'ghost'), title: G.T('Sobrefusión'),
        desc: G.I18n.f('{x} pegan un {x} % más (en total, +{x} %).', names(o.group), pct, pct * (o.n + 1)) },
        bond.list.length, () => pickBond('over')));
      box.lastChild.dataset.over = '1';
    }
  }

  function pickBond(i) {
    if (bond && bond.opt.over && !(bond.opt.mode === 'pair' && bond.first) && (i === 'over' || i === bond.list.length) && !guarded()) {
      const cb = bond.cb;
      bond = null;
      G.UI.hide('scr-bond');
      cb('over');
      return;
    }
    if (!bond || !bond.list[i] || guarded()) return;
    const m = bond.list[i];
    if (bond.opt.mode === 'pair' && !bond.first) {
      bond.first = m;
      G.Audio.sfx('select');
      renderBond();
      return;
    }
    const picked = bond.opt.mode === 'add' ? [m] : [bond.first, m];
    const cb = bond.cb;
    bond = null;
    G.UI.hide('scr-bond');
    cb(picked);
  }

  function bondBack() {
    if (!bond) return;
    bond.first = null;
    renderBond();
  }

  // ---------------- pausa ----------------

  /*
   * Tus ataques, del que más daño ha hecho al que menos: icono, nivel, tipo,
   * familia, daño, parte del total (con su barra) y daño por segundo (desde que
   * lo aprendiste). La usan la pausa y el resumen final. withCat: con la
   * categoría (físico o especial). Los que no hacen daño (potenciadores...), al final.
   */
  function movesTable(moves, t, withCat = true) {
    const n = v => Math.round(v).toLocaleString(G.I18n.locale), pl = G.Game.player;
    const dealt = m => (m.cat ? m.dealt || 0 : -1);
    const total = moves.reduce((a, m) => a + Math.max(0, dealt(m)), 0);
    const rows = moves.slice().sort((a, b) => dealt(b) - dealt(a)).map(m => {
      const secs = Math.max(5, t - (m.since || 0)), col = typeCol(m), d = m.dealt || 0;
      const pct = m.cat && total ? Math.round(d / total * 100) : 0;
      const nums = m.cat ? `<b>${n(d)}</b><small>${total ? pct + ' %' : '—'} · ${n(d / secs)}/s</small>` : '<b>—</b>';
      const rb = G.CardRarity ? G.CardRarity.best(m) : -1;   // (28-11-2026: su rareza, con rombos y nombre)
      return `<div class="mv-row${m.evolved ? ' evolved' : ''}">
        <span class="ico-tile s tint" style="--tile-c:${col}">${G.Icons.html('move:' + m.id, 30)}${rarGems(rb, 'sl-rar')}</span>
        <div class="mv-main"><div class="mv-name"><b>${G.T(m.name)}</b><span class="badge ghost"><span>Nv.</span> ${m.lvl}</span>${rb > 0 ? atkRar(rb, '', 'sm') : ''}</div>
          <div class="mv-tags">${moveChips(m, withCat)}${evoHtml(m, G.LevelUp.evoNeed(m, pl), 'mv-evo')}</div></div>
        <div class="mv-num">${nums}</div>
        ${m.cat ? `<i class="mv-bar"><i style="width:${pct}%;background:${col}"></i></i>` : ''}</div>`;
    }).join('');
    return `<div class="mv-legend"><span>Daño</span><small><span>%</span> · <span>Por segundo</span></small></div><div class="mv-list">${rows}</div>`;
  }

  /**
   * El movimiento Z en la pausa (24-10-2026). Se activa con la Pulsera Z de tu
   * Pokémon, el Cristal Z de un tipo y 2 ataques de ese tipo en tus huecos
   * (G.Shop.zState). Listo, activo o recargando: el cristal, su nombre, cómo está,
   * tipo, categoría y familia, qué hace y el daño que lleva hecho (× las veces
   * usado). Apagado: qué le falta. Debajo, tus cristales con los ataques que llevas
   * de su tipo (el que va, resaltado). Sin Pulsera Z pero con cristales: dónde se
   * compra. Sin nada de esto, no sale.
   */
  function zCard(pl) {
    if (G.Mega && G.Mega.of(pl)) return megaCard(pl);
    const z = G.Combat.zOf(pl), owned = G.Shop.zOwned(), NEED = G.Shop.Z_NEED;
    const name = G.DEX_BY[pl.mon.dex] ? G.DEX_BY[pl.mon.dex].name : '';
    const ring = `<span class="ico-tile s t-gold">${G.Icons.html('zring', 30)}</span>`;
    if (!z) {
      if (!owned.length) return '';
      return `<section class="ps-card ps-z"><h3>Movimiento Z</h3>
        <div class="z-off">${ring}<div><b>${G.I18n.f('{x} no lleva la Pulsera Z', name)}</b>
          <small>Cómprala en la Tienda Kecleon o en sus Mejoras para usar tus Cristales Z.</small></div></div></section>`;
    }
    // Tus cristales: cuántos ataques de su tipo llevas (de los 2 que hacen falta).
    const have = z.have.length ? `<div class="z-have">${z.have.map(h => `<span class="z-cr${h.t === z.type ? ' on' : h.n >= NEED ? ' ok' : !z.type && h.t === z.need ? ' near' : ''}" style="--z-c:${G.U.TYPE_COLOR[h.t]}" title="${G.T(G.Shop.Z_NAME[h.t])}">`
      + `${G.Icons.html('z:' + h.t, 30)}<b>${h.n >= NEED ? h.n + G.UI.svg('check', 12) : h.n + '/' + NEED}</b></span>`).join('')}</div>` : '';
    const rule = `<small class="z-rule">${G.T('Se activa con el Cristal Z de un tipo y 2 ataques de ese tipo en tus huecos. Si cumplen varios, la partida te pregunta cuál quieres.')}</small>`;
    if (!z.type) {
      const what = !z.need ? G.T('Tienes la Pulsera Z, pero ningún Cristal Z: cómpralos en la Tienda Kecleon.')
        : z.needN >= NEED - 1 ? G.I18n.f('Apagado: te falta 1 ataque {x}.', G.T(G.U.TYPE_NAME[z.need]))
        : G.I18n.f('Apagado: te faltan 2 ataques {x}.', G.T(G.U.TYPE_NAME[z.need]));
      return `<section class="ps-card ps-z"><h3>Movimiento Z</h3>
        <div class="z-off">${ring}<div><b>${what}</b>${rule}</div></div>${have}</section>`;
    }
    const d = z.def, n = v => Math.round(v).toLocaleString(G.I18n.locale);
    const m = z.m || Object.assign({}, d, { cat: G.Stats.sideOf(pl.mon) });
    const state = z.t > 0 ? `<span class="z-state on">${G.I18n.f('Activo: {x}', G.U.mmss(z.t))}</span>`
      : z.cd > 0 ? `<span class="z-state">${G.I18n.f('Se recarga: {x}', G.U.mmss(z.cd))}</span>`
      : `<span class="z-state ready">${G.Touch.active ? G.T('Listo: toca el botón Z') : G.I18n.f('Listo: pulsa {x}', G.Input.keyLabel('zmove'))}</span>`;
    return `<section class="ps-card ps-z"><h3>Movimiento Z</h3>
      <div class="mv-row z-mv${z.t > 0 ? ' on' : ''}" style="--z-c:${typeCol(d)}">
        <span class="ico-tile s tint" style="--tile-c:${typeCol(d)}">${G.Icons.html('z:' + z.type, 30)}</span>
        <div class="mv-main"><div class="mv-name"><b>${G.T(d.name)}</b>${state}</div>
          <div class="mv-tags">${moveChips(m)}</div><small class="z-desc">${G.T(d.desc)}</small></div>
        <div class="mv-num"><b>${n(z.dealt + (z.m ? z.m.dealt || 0 : 0))}</b><small>×${z.uses}</small></div>
      </div>${owned.length > 1 ? have : ''}</section>`;
  }

  /**
   * La megaevolución en la pausa: va en el sitio del Z (lleva una cosa u otra). Con dos (X e Y)
   * y sin estar activa, las dos, y que se elige al megaevolucionar.
   */
  function megaCard(pl) {
    const g = G.Mega.of(pl), M = G.Mega, n = v => Math.round(v).toLocaleString(G.I18n.locale);
    const state = g.t > 0 ? `<span class="z-state on">${G.I18n.f('Activa: {x}', G.U.mmss(g.t))}</span>`
      : M.ready(pl, g) ? `<span class="z-state ready">${G.Touch.active ? G.T('Lista: toca su botón') : G.I18n.f('Lista: pulsa {x}', G.Input.keyLabel('zmove'))}</span>`
      : !M.final(pl) ? `<span class="z-state">${G.I18n.f('Llega a {x}', G.DEX_BY[pl.dex].name)}</span>`
      : `<span class="z-state">${G.I18n.f('Energía: {x}', Math.floor(M.energy(pl, g) * 100) + ' %')}</span>`;
    const ids = g.t > 0 ? [g.id] : [g.id, ...g.ids.filter(i => i !== g.id)];   // (la última usada, primero: la del botón)
    const row = (d, first) => {
      const ab = d.abil ? G.Mons.abilityName(d.abil) : '', fx = d.abil && G.AbilityFX ? G.AbilityFX.of(d.abil, d) : null;
      return `<div class="mv-row z-mv${g.t > 0 ? ' on' : ''}" style="--z-c:${M.COL}">
        <span class="ico-tile s tint" style="--tile-c:${M.COL}">${G.Icons.html('mg:' + d.ico, 30)}</span>
        <div class="mv-main"><div class="mv-name"><b translate="no">${G.Mons.name(d.name)}</b>${first ? state : ''}</div>
          <div class="mv-tags">${G.UI.typeChips(d.types)}</div>
          <small class="z-desc">${ab ? `<b translate="no">${ab}</b>: ${G.T(fx.d)}` : G.T('Se queda con tu habilidad.')}</small>
          ${first ? `<small class="z-rule">${G.I18n.f('Se carga con {x} enemigos derrotados y dura {x} s.', M.need(), M.DUR)}${ids.length > 1 ? ' ' + G.T('Con las dos megapiedras, eliges cuál al megaevolucionar.') : ''}</small>` : ''}</div>
        ${first ? `<div class="mv-num"><b>${n(M.dealt(pl, g))}</b><small>×${g.uses}</small></div>` : ''}
      </div>`;
    };
    return `<section class="ps-card ps-z"><h3>Megaevolución</h3>
      ${ids.map((id, i) => row(G.MEGA[id], i === 0)).join('')}</section>`;
  }

  /**
   * Carta de un ataque nuevo de un tipo con Cristal Z (y tu Pokémon con la Pulsera Z,
   * sin el Z de ese tipo ya listo): «Z 1/2» o, si con él llegas, «Z 2/2» en dorado.
   */
  function zChip(m) {
    const pl = G.Game.player, z = pl && G.Combat.zOf(pl);
    if (!z || !m || !G.Shop.zHas(m.type) || z.type === m.type) return '';
    const h = z.have.find(x => x.t === m.type), k = Math.min(G.Shop.Z_NEED, (h ? h.n : 0) + 1);
    return `<span class="z-chip${k >= G.Shop.Z_NEED && !z.type ? ' go' : ''}" style="--z-c:${G.U.TYPE_COLOR[m.type]}">${G.Icons.html('z:' + m.type, 30)}<b>Z ${k}/${G.Shop.Z_NEED}</b></span>`;
  }

  /*
   * Pausa «mesa de combinaciones» (13-11-2026, pedido del dueño: «poder ver bien los
   * ataques que tengo, las pasivas que tengo y cuál evoluciona con cuál, el daño que han
   * hecho y las estadísticas de mi Pokémon; aprovecha mejor el espacio»).
   *  - A la izquierda, una fila por hueco de ataque: el ataque (con su vínculo), su nivel
   *    con rombos, su daño (total, parte y por segundo) y, unida con una flecha, la pasiva
   *    que pide para evolucionar, a qué nivel la llevas y lo que falta.
   *  - A la derecha, tus pasivas (con lo que evolucionan), tu Pokémon (todas sus
   *    estadísticas), el objeto y el movimiento Z o la megaevolución.
 *  (1.0) A pantalla completa y en tres páginas (LB / RB): Ataques y pasivas · Objetos y build · Estadísticas (1.5, bloque H). Los botones
 *  (Continuar, Planear build, Compendio, Ajustes, Abandonar) van en la columna de la izquierda.
   * Es una rejilla: con columnas CSS y column-span, WebKit montaba unas tarjetas encima
   * de otras. El sonido ya no está aquí: va en Ajustes (botón de la propia pausa).
   */
  const pzN = v => Math.round(v).toLocaleString(G.I18n.locale);
  /** Rombos de nivel: los que llevas, del color del tipo; los que faltan, apagados. */
  function pzPips(a, b, c) {
    if (!b || b > 12) return '';
    let h = '';
    for (let i = 0; i < b; i++) h += `<i${i < a ? ' class="on"' : ''}></i>`;
    return `<span class="pz-pips" style="--pc:${c}" aria-hidden="true">${h}</span>`;
  }
  /** Lo que le falta a un ataque para evolucionar (ev: G.LevelUp.evoNeed), en una línea. */
  function pzStatus(m, ev) {
    if (m.evolved) return `<span class="pz-st done">${G.T('Ya evolucionó')}</span>`;
    if (!ev) return `<span class="pz-st none">${G.T('No evoluciona')}</span>`;
    if (ev.ready) return `<span class="pz-st ready">${G.T('¡Lista! Sale al subir de nivel')}</span>`;
    if (ev.blocked && !ev.has) return `<span class="pz-st blocked">${G.I18n.f('Sin hueco para {x}', G.T(ev.title))}</span>`;
    const f = [];
    if (!ev.max) f.push(G.I18n.f('ataque a Nv. {x}', ev.lvl));
    if (!ev.has) f.push(G.I18n.f('pasiva a Nv. {x}', ev.need));
    return `<span class="pz-st">${G.I18n.f('Falta: {x}', f.length > 1 ? G.I18n.f('{x} y {x}', f[0], f[1]) : f[0])}</span>`;
  }
  /** Una fila de la mesa: el hueco de ataque g (con su vínculo) y la pasiva que pide. */
  function pzRow(g, pl, total, t) {
    const m = g[0], ev = G.LevelUp.evoNeed(m, pl), c = typeCol(m), max = m.def ? m.def.maxLvl : m.lvl;
    const dealt = g.reduce((a, x) => a + (x.cat ? x.dealt || 0 : 0), 0), hits = g.some(x => x.cat);
    const secs = Math.max(5, t - Math.min(...g.map(x => x.since || 0)));
    const pct = hits && total ? Math.round(dealt / total * 100) : 0;
    const bond = g.length > 1 ? `<i class="pz-bond" title="${g.map(x => G.T(x.name)).join(' + ')}">+${g.length - 1}</i>` : '';
    const names = `<b>${G.T(m.name)}</b>` + (g.length > 1 ? g.slice(1).map(x => `<span class="pz-also">+ ${G.T(x.name)}</span>`).join('') : '');
    const tags = (m.evolved ? `<span class="pz-tag evo">${G.T('Evolucionado')}</span>` : '') + (g.length > 1 ? `<span class="pz-tag bond">${G.T('Vínculo')}</span>` : '') + pzRar(m);
    const dmg = hits
      ? `<b>${pzN(dealt)}</b><small>${pct} % · ${pzN(dealt / secs)}/s</small><i class="pz-bar"><i style="width:${pct}%;background:${c}"></i></i>`
      : `<b>—</b><small>${G.T('no hace daño')}</small>`;
    const need = ev
      ? `<span class="pz-link${ev.ready ? ' ready' : ev.has ? ' has' : ''}" aria-hidden="true"></span>
        <div class="pz-need"><span class="pz-med s${ev.has ? ' has' : ''}${ev.ready ? ' ready' : ''}">${G.Icons.html(ev.icon, 30)}<i class="pz-n">${Math.min(ev.n, ev.need)}/${ev.need}</i></span>
          <div class="pz-nt"><b>${G.T(ev.title)}</b>${pzStatus(m, ev)}<small class="pz-into">→ ${G.T(ev.name)}</small></div></div>`
      : `<span class="pz-link none" aria-hidden="true"></span><div class="pz-need">${pzStatus(m, ev)}</div>`;
    return `<div class="pz-row${ev && ev.ready ? ' ready' : ''}${m.evolved ? ' evolved' : ''}">
      <span class="pz-med" style="--tc:${c}">${G.Icons.html('move:' + m.id, 30)}${bond}${rarGems(slotRar(g), 'sl-rar')}</span>
      <div class="pz-info"><div class="pz-name">${names}${tags}</div>
        <div class="pz-lv"><span><span>Nv.</span> ${m.lvl}/${max}</span>${pzPips(m.lvl, max, c)}</div>
        <div class="pz-dmg">${dmg}</div></div>
      ${need}</div>`;
  }
  /**
   * (1.0, bloque D) La rareza de sus cartas de mejora, del color de la más alta que cogió. (1.5, bloque F) Ya no es un extra
   * aparte (va en sus números): dice cuántas de cada una («Épico ×1 · Raro ×2») y, si su cantidad lleva decimales, cuánta
   * con sus cuadritos («Cantidad 3,3»).
   */
  function pzRar(m) {
    const CR = G.CardRarity, b = CR ? CR.best(m) : -1;
    const q = typeof m.count === 'number' && m.count % 1 > 0.005 && !G.Moves.nonAttacking(m.kind)
      ? `<span class="pz-tag qty">${G.I18n.f(G.Moves.passiveAffects(m.kind, 'amt') ? 'Proyectiles {x}' : 'Cantidad {x}', nf(m.count, 1))}${qBoxes(m.count, m.count, 6)}</span>` : '';
    if (b < 1) return q;
    const txt = [3, 2, 1].filter(i => m.rc[i]).map(i => `${G.T(G.Rarity.name(i))} ×${m.rc[i]}`).join(' · ');
    // (28-11-2026) Delante, su chapa con rombos y nombre (cada una puede bajar de línea si no cabe).
    return atkRar(b, '', 'sm', G.T('Rareza de sus mejoras')) + `<span class="pz-tag rar" style="--rc:${G.Rarity.color(b)}">${txt}</span>` + q;
  }
  /** Tus pasivas: su nivel y qué ataques tuyos evolucionan con ella (los que la usan, en verde). */
  function pzPassives(pl, used) {
    const L = G.LevelUp, mine = L.passivesOf(pl), MAX = L.MAX_PASSIVES, out = [];
    for (const p of mine) {
      const cap = L.statMax(p.id, pl), full = cap && L.isFull(p.id, pl), e = L.evolvesWith(p.id, pl);
      const what = e.mine.length ? G.I18n.f('Evoluciona: {x}', e.mine.map(x => G.T(x.name)).join(', '))
        : e.more.length ? G.I18n.f(e.more.length > 1 ? 'Puede evolucionar {x} ataques que no llevas' : 'Puede evolucionar {x} ataque que no llevas', e.more.length)
        : G.T('No evoluciona ninguno de tus ataques');
      out.push(`<div class="pz-pas${used.has(p.id) ? ' linked' : ''}">
        <span class="pz-med s ${PASSIVE.has(p.id) ? 'purple' : 'blue'}">${G.Icons.html(p.def.icon, 30)}<i class="pz-n${full ? ' max' : ''}">${full ? G.T('Máx.') : p.n + (cap ? '/' + cap : '')}</i></span>
        <div class="pz-pt"><b>${G.T(p.def.title)}</b>${cap ? pzPips(p.n, cap, '#b9f07a') : ''}<small>${what}</small></div></div>`);
    }
    for (let i = mine.length; i < MAX; i++) out.push(`<div class="pz-pas empty"><span class="pz-med s empty"></span><small>${G.T('Libre')}</small></div>`);
    return `<section class="ps-card pz-card pz-pases"><h3><span>Pasivas</span> <small>${mine.length}/${MAX}</small></h3><div class="pz-plist">${out.join('')}</div></section>`;
  }
  /**
   * (1.5, bloque E) Las seis estadísticas «clásicas» de tu Pokémon (G.Classic), como en los juegos: el número grande,
   * su barra y, al lado, lo que tenía al empezar la partida → lo que ha subido. PS: la barra es tu vida de verdad.
   */
  function pzClassic(pl) {
    const C = G.Classic, c = C.of(pl), c0 = pl.cl0 || null, n = pzN;
    const rows = C.KEYS.map(k => {
      const life = k === 'hp', d = c0 ? c[k] - c0[k] : 0;
      const w = life ? pl.hp / Math.max(1, pl.maxHp) : Math.min(1, c[k] / C.BAR);
      const from = c0 ? `<span class="pz-cl-from">${n(c0[k])} → <em class="${d > 0 ? 'up' : d < 0 ? 'down' : ''}">${d > 0 ? '+' : d < 0 ? '−' : '±'}${n(Math.abs(d))}</em></span>` : '';
      return `<div class="pz-cl-row${life ? ' life' : ''}"><span class="pz-si">${G.Icons.html(C.ICON[k], 30)}</span><span class="pz-sl">${C.NAME[k]}</span>`
        + `<b class="pz-cl-v">${n(c[k])}</b><i class="pz-cl-bar"><i style="width:${(Math.max(0, w) * 100).toFixed(1)}%;background:${C.COLOR[k]}"></i></i>`
        + `<small>${life ? `<span class="pz-cl-life">${n(pl.hp)} / ${n(pl.maxHp)}</span>` : ''}${from}</small></div>`;
    }).join('');
    return `<div class="pz-cl"><p class="pz-cl-h"><span>Como en los juegos</span>${c0 ? ` <small>· <span>al empezar → ahora</span></small>` : ''}</p>${rows}</div>`;
  }
  /** Las estadísticas de tu Pokémon: las clásicas arriba y lo demás (en %), en filas cortas de dos en dos (icono, nombre y cifra). */
  function pzStats(pl) {
    const n = pzN, pct = v => Math.round(v * 100) + ' %';
    const P = pl.pass || G.Moves.NO_PASS;
    const rows = [
      ['scope-lens', 'Crítico', pct(pl.critChance || 0)],
      // (1.0, bloque D) Suerte: sube la rareza de las cartas de mejora y de los objetos que coges (systems/fortune.js).
      ['luck', 'Suerte', (G.Fortune ? G.Fortune.pct(pl) : 0) + ' %'],
      // (1.0, bloque F) Maldición: su nivel y lo que les suma a los enemigos (systems/curse.js).
      ['curse', 'Maldición', (G.Curse ? G.Curse.level : 0) + ' / ' + (G.Curse ? G.Curse.MAX : 5),
        G.Curse && G.Curse.level ? G.I18n.f('vida de los enemigos +{x} %', Math.round(G.Curse.at(G.Curse.level).hp * 100)) : ''],
      ['shield', 'Reducción de daño', pct(pl.reduction)],
      ['clock', 'Recarga', pl.cdMul < 0.995 ? '−' + pct(1 - pl.cdMul) : '0 %'],
      ['sprout', 'Regeneración', pl.regen.toFixed(1).replace('.', ',') + ' /s'],
      ['area', 'Área', '+' + pct(P.area - 1)],
      ['duration', 'Duración', '+' + pct(P.dur - 1)],
      ['loaded-dice', 'Cantidad', '+' + (P.amt | 0)],
      ['zoom-lens', 'Vel. de proyectiles', '+' + pct(P.pspd - 1)],
      // Recogida: radio del imán (78 de base, player.js); experiencia y monedas, sus multiplicadores.
      ['magnet', 'Recogida', '+' + pct((pl.magnet || 78) / 78 - 1)],
      ['exp', 'Experiencia', '+' + pct((pl.xpMul || 1) - 1)]
    ].map(([ico, a, b, s]) => `<div class="pz-st-row"><span class="pz-si">${G.Icons.html(ico, 30)}</span><span class="pz-sl" title="${G.T(a)}">${a}</span><b>${b}${s ? `<small>${s}</small>` : ''}</b></div>`).join('');
    const name = G.Mons && pl.mon ? `<small class="pz-mon">${G.Mons.name ? G.Mons.name(pl.mon.name) : pl.mon.name} · <span>Nv.</span> ${pl.level}</small>` : '';
    return `<section class="ps-card pz-card pz-stats"><h3><span>Tu Pokémon</span> ${name}</h3>${pzClassic(pl)}<div class="pz-sgrid">${rows}</div></section>`;
  }
  /**
   * Tu build en la pausa (21-11-2026, systems/build.js): cuánto llevas («5/8») y cada cosa planeada, encendida si ya la
   * llevas (con ✓) y apagada si aún no; los ataques que quieres fusionar, con la cadena. «Editar» abre el planificador.
   * Sin build, una frase y «Planear build».
   */
  function pzBuild(pl) {
    if (pl.buildDex == null) return '';
    const b = G.Build.get(pl.buildDex), pr = G.Build.progress(pl, b);
    // (1.0) «Planear build» / «Editar build» va en la columna de botones de la pausa (#pause-build).
    if (!pr || !pr.total) {
      return `<section class="ps-card pz-card pz-build empty"><h3><span>Tu build</span></h3>
        <p class="pzb-txt">${G.T('Planea qué ataques, pasivas y objetos quieres: en las cartas y en el suelo verás su sello.')}</p></section>`;
    }
    const mine = new Set(pl.moves.map(m => m.id)), pas = new Set(G.LevelUp.passivesOf(pl).map(p => p.id)), its = new Set(pl.items.map(i => i.id));
    const ok = `<i class="pzb-ok">${G.UI.svg('check', 12)}</i>`;
    const tile = (on, ico, name, cls = '', extra = '') => `<span class="pzb-t${on ? ' on' : ''}${cls ? ' ' + cls : ''}" title="${G.T(name)}${on ? '' : ' · ' + G.T('aún no')}">`
      + `${G.Icons.html(ico, 30)}${on ? ok : ''}${extra}</span>`;
    const fz = `<i class="pzb-fz">${G.Icons.html('bond', 20)}</i>`;
    const row = (lbl, n, tiles) => tiles.length ? `<div class="pzb-row"><span class="pzb-l">${lbl} <small>${n[0]}/${n[1]}</small></span><span class="pzb-ts">${tiles.join('')}</span></div>` : '';
    const mv = b.m.map(id => tile(mine.has(id), 'move:' + id, G.Moves.BY_ID[id].name, '', b.f.length >= 2 && b.f.includes(id) ? fz : ''));
    const ps = b.p.map(id => { const s = G.LevelUp.STATS.find(x => x.id === id); return tile(pas.has(id), s.icon, s.title); });
    const it = b.i.map(id => tile(its.has(id), id, G.Items.BY[id].name));
    return `<section class="ps-card pz-card pz-build"><h3><span class="pzb-h">${G.Icons.html('build', 20)}<span>Tu build</span></span> <small>${pr.done}/${pr.total}</small></h3>
      ${row(G.T('Ataques'), pr.m, mv)}${row(G.T('Pasivas'), pr.p, ps)}${row(G.T('Objetos'), pr.i, it)}</section>`;
  }

  function pauseSummary() {
    const pl = G.Game.player;
    if (!pl) return '';
    const t = G.Game.st.time, total = pl.moves.reduce((a, m) => a + (m.cat ? m.dealt || 0 : 0), 0);
    const rows = pl.slots.filter(g => g && g[0]).map(g => pzRow(g, pl, total, t));
    for (let i = 0, free = freeAtk(pl); i < free; i++) rows.push(`<div class="pz-row empty"><span class="pz-med empty"></span><span class="pz-free">${G.T('Hueco de ataque libre')}</span></div>`);
    const used = new Set(pl.moves.map(m => { const e = G.LevelUp.evoNeed(m, pl); return e && e.needs; }).filter(Boolean));
    // Su habilidad (17-11-2026): qué hace, para verla también en partida (las de legendario, en dorado).
    const fx = pl.abil, abName = pl.abilId && G.Mons.abilityName(pl.abilId);
    const abil = fx && abName ? `<section class="ps-card pz-card ps-gear"><h3>Habilidad</h3>
        <div class="ps-item"><div><b translate="no"${fx.leg ? ' class="gold"' : ''}>${abName}</b><small>${G.T(fx.d)}${fx.d2 ? ' ' + G.T(fx.d2) : ''}</small></div></div></section>` : '';
    // Objetos (21-11-2026): cada uno con su rareza, lo que hace y cuánto le falta para evolucionar.
    const slots = pl.itemSlots ? pl.itemSlots() : 1;
    const item = pl.items && pl.items.length ? `<section class="ps-card pz-card ps-gear"><h3><span>${slots > 1 ? 'Objetos' : 'Objeto'}</span> <small>${pl.items.length}/${slots}</small></h3>
        ${pl.items.map(i => `<div class="ps-item"><span class="ico-tile tint${i.evo ? ' it-evo-ico' : ''}" style="--tile-c:${G.Items.color(i.r)}">${G.Icons.html(i.id, 30)}</span>`
          + `<div><b>${G.Items.nameOf(i)}</b> ${rarBadge(i.r, i.evo)}<small>${itemLines(i.id, i.r, i.evo)}${itemProg(i)}</small></div></div>`).join('')}</section>` : '';

    // (1.5, bloque H) Página 1: ataques y pasivas juntos (se ve qué pasiva pide cada uno). Página 2: build, habilidad, objetos y Z.
    return `<div class="fs-pg pz-main" data-pg="atk"><section class="ps-card pz-card pz-atk"><h3><span>Ataques y evoluciones</span> <small>${pl.moves.length}/${pl.maxMoves}</small>
        <span class="pz-legend"><span>Daño</span> · <span>%</span> · <span>Por segundo</span></span></h3><div class="pz-rows">${rows.join('')}</div></section>${pzPassives(pl, used)}</div>
      <div class="fs-pg pz-side" data-pg="pas">${pzBuild(pl)}${abil}${item}${zCard(pl)}</div>
      <div class="fs-pg" data-pg="stats">${pzStats(pl)}</div>
      <div class="fs-pg pz-map" data-pg="map">${pzMap(pl)}</div>`;
  }

  /*
   * (1.5, bloque K) Página «Mapa»: lo explorado del mapa (world/explore.js dibuja el lienzo al enseñarla: drawPauseMap) y,
   * al lado, qué es cada cosa y cuánto llevas descubierto.
   * (1.5, bloque L) La leyenda, con los lugares que ya salen en el mapa (G.Explore.places: encuentros, torres, manantiales,
   * cofres, grieta, Pokémon de evento), en el orden de G.Explore.PLACE, y «Usado o abierto» si alguno lo está.
   */
  function pzMap(pl) {
    const X = G.Explore, coop = G.Coop.active && G.Game.everyone().length > 1;
    const key = (col, txt, ico, off) => `<li${off ? ' class="off"' : ''}><span class="pzm-dot" style="--c:${col}">${ico ? G.Icons.html(ico, 18) : ''}</span><span>${G.T(txt)}</span></li>`;
    const list = X.places(), kinds = new Set(list.map(p => p.kind));
    const spots = Object.keys(X.PLACE).filter(k => kinds.has(k)).map(k => key(X.colorOf(k), X.PLACE[k].name, X.PLACE[k].ico));
    if (list.some(p => p.off)) spots.push(key('#8a8f9c', 'Usado o abierto', '', true));
    const pct = Math.round(X.share() * 100);
    return `<div class="pzm-box"><canvas id="pause-map" aria-label="${G.T('Mapa de lo explorado')}"></canvas></div>
      <section class="ps-card pz-card pzm-key"><h3><span>${G.T('Mapa')}</span></h3>
        <p class="pzm-pct"><b>${pct} %</b> <span>${G.T('explorado')}</span></p>
        <button class="btn pzm-big" type="button" data-bigmap>${G.Icons.html('search', 18)}<span>${G.T('Pantalla grande')}</span><kbd class="kbd-hint">M</kbd></button>
        <ul>${key('#ffd23f', 'Tú')}${coop ? key('#5fb4ff', 'Compañeros') : ''}${pl.companion && !pl.companion.egg ? key('#7be08a', 'Tu compañero') : ''}${spots.join('')}</ul>
        <p class="pzm-tip">${G.T('Lo oscuro aún no lo has visto. El mapa acaba en acantilados y agua.')}</p></section>`;
  }
  /** Dibuja el mapa de la pausa (si su página se ve). */
  function drawPauseMap() {
    const cv = $('pause-map');
    if (!cv || $('pause-sum').dataset.page !== 'map' || !G.UI.isOpen('scr-pause')) return;
    G.Explore.drawMap(cv, G.Game.player, G.Game.everyone());
  }
  addEventListener('resize', () => requestAnimationFrame(drawPauseMap));
  /**
   * (1.5, bloque K) Tecla M (game.js). (Bloque V, 08-12-2026) Abre el mapa grande (ui/bigmap.js): con la pausa arriba del
   * todo, encima de ella (al cerrarlo, sigue la pausa en su mapa); jugando (open: la función que abre la pausa), para la
   * partida con la pausa debajo y al cerrarlo se vuelve a jugar. true si ha hecho algo.
   */
  function mapKey(open) {
    const others = [...document.querySelectorAll('.scr:not(.hidden)')].some(s => s.id !== 'scr-pause');
    if (others) return false;
    if (G.UI.isOpen('scr-pause')) {
      setPage('scr-pause', 'pause-sum', 'map');
      G.BigMap.show(false);
      return true;
    }
    if (!open) return false;
    open();
    if (!G.UI.isOpen('scr-pause')) return false;
    setPage('scr-pause', 'pause-sum', 'map');
    G.BigMap.show(true);
    return true;
  }

  /** Pista de teclas de la pausa, con las que haya elegido el jugador (Ajustes > Controles). */
  function keyHint() {
    const I = G.Input, k = s => '<kbd>' + String(s).replace(/[&<>"]/g, c => '&#' + c.charCodeAt(0) + ';') + '</kbd>';
    const sl = ['m1', 'm2', 'm3', 'm4'].map(a => I.keyLabel(a));
    const pl = G.Game.player, z = pl && G.Combat.zOf(pl);
    return k(I.moveLabel()) + ' moverse · ' + (sl.join() === '1,2,3,4' ? k(1) + '–' + k(4) : sl.map(k).join(' '))
      + ' movimiento · ' + k(I.keyLabel('prev')) + '/' + k(I.keyLabel('next')) + ' ciclar · '
      + (z ? k(I.keyLabel('zmove')) + ' movimiento Z · ' : G.Mega && G.Mega.of(pl) ? k(I.keyLabel('zmove')) + ' megaevolución · ' : '') + k('Esc') + ' pausa · ' + k('M') + ' mapa';
  }

  /** (mando, 21-11-2026) La misma pista con los botones del mando elegidos (Ajustes > Controles > Con mando). */
  function padHint() {
    const P = G.Pad, g = a => P.glyph(a), pl = G.Game.player, z = pl && G.Combat.zOf(pl);
    const ms = ['m1', 'm2', 'm3', 'm4'].filter(a => P.label(a));
    return '<span class="pbtn pb-sh" translate="no">Stick</span> moverse · ' + (ms.length ? ms.map(g).join(' ') + ' movimiento · ' : '')
      + g('prev') + '/' + g('next') + ' ciclar · '
      + (!P.label('zmove') ? '' : z ? g('zmove') + ' movimiento Z · ' : G.Mega && G.Mega.of(pl) ? g('zmove') + ' megaevolución · ' : '')
      + g('pause') + ' pausa';
  }
  function hints() {
    const kh = document.querySelector('#scr-pause .kbd-hint');
    if (kh) kh.innerHTML = keyHint();
    const ph = $('pause-pad-hint');
    if (ph) ph.innerHTML = padHint();
  }
  // Al coger o soltar el mando con la pausa abierta, o al cambiar sus botones.
  G.Pad.on(() => { if (G.Game.state === 'paused' && G.UI.isOpen('scr-pause')) hints(); });

  /*
   * (1.0, bloque B) Cabecera de la pausa: el tiempo, el nivel, los derrotados y las monedas; a la izquierda, tu Pokémon
   * con su vida. En grupo la partida no se para (game.js: sólo se congela tu Pokémon): aviso, la vida al día y, si te
   * dan, el borde rojo un momento (el mando ya vibra al recibir un golpe, player.js).
   */
  let coopT = 0, coopHp = 0;
  function pauseHead() {
    const pl = G.Game.player;
    if (!pl) return;
    const n = v => Math.round(v || 0).toLocaleString(G.I18n.locale);
    $('pause-info').innerHTML = `<span class="fs-pill">${G.Icons.html('clock', 20)}<b>${G.U.mmss(G.Game.st.time)}</b></span>`
      + `<span class="fs-pill"><span>Nv.</span> <b>${pl.level}</b></span>`
      + `<span class="fs-pill">${G.Icons.html('ball', 20)}<b>${n(pl.kills)}</b></span>`
      + `<span class="fs-pill gold">${G.Icons.html('coin', 20)}<b>${n(pl.coins)}</b></span>`;
    const who = $('pause-who'), pct = Math.max(0, Math.min(100, pl.hp / pl.maxHp * 100));
    if (!who.firstChild || who.dataset.dex !== String(pl.dex)) {
      who.dataset.dex = pl.dex;
      const nm = pl.mon ? (G.Mons.name ? G.Mons.name(pl.mon.name) : pl.mon.name) : '';
      who.innerHTML = `<span class="fs-face"></span><div class="fs-who-t"><b translate="no">${nm}</b>`
        + `<i class="fs-hp"><i></i></i><small><span>Vida</span> <b class="fs-hp-n"></b></small></div>`;
      who.querySelector('.fs-face').appendChild(G.UI.spriteCanvas(pl.dex, 64, 64, { scale: 2 }));
    }
    who.querySelector('.fs-hp > i').style.width = pct + '%';
    who.querySelector('.fs-hp-n').textContent = n(Math.max(0, pl.hp)) + ' / ' + n(pl.maxHp);
    who.classList.toggle('low', pct < 35);
  }
  /** En grupo, con la pausa abierta: la vida al día y el borde rojo si te dan. */
  function coopTick() {
    const pl = G.Game.player;
    if (!pl || !G.UI.isOpen('scr-pause')) { clearInterval(coopT); coopT = 0; return; }
    if (pl.hp < coopHp - 0.5) {
      const s = $('scr-pause');
      s.classList.remove('hit'); void s.offsetWidth; s.classList.add('hit');
    }
    coopHp = pl.hp;
    pauseHead();
    drawPauseMap();                 // (1.5, bloque K) en grupo la partida sigue: el mapa, al día
  }

  function showPause(coop = false) {
    hints();
    renderPauseSum();
    pauseHead();
    const scr = $('scr-pause');
    scr.classList.toggle('coop', coop);
    scr.classList.remove('hit');
    $('pause-coop').classList.toggle('hidden', !coop);
    $('btn-quit').querySelector('.quit-t').textContent = coop ? 'Salir de la partida' : 'Abandonar run';
    // (Con poca altura, como el móvil tumbado, no cabe un botón más: ahí Reiniciar no sale.)
    $('btn-restart').classList.toggle('hidden', coop || innerHeight < 520);
    headIcons('scr-pause');
    G.UI.show('scr-pause');
    setPage('scr-pause', 'pause-sum', $('pause-sum').dataset.page || 'atk');
    clearInterval(coopT); coopT = 0;
    if (coop && G.Game.player) { coopHp = G.Game.player.hp; coopT = setInterval(coopTick, 200); }
  }

  /** La mesa de la pausa y el botón de la build (al cerrar el planificador se redibuja con lo nuevo). */
  function renderPauseSum() {
    const pl = G.Game.player, b = $('pause-build'), has = !!pl && pl.buildDex != null;
    $('pause-sum').innerHTML = pauseSummary();
    const big = $('pause-sum').querySelector('[data-bigmap]');   // (1.5, bloque V) el mapa grande
    if (big) big.onclick = () => G.BigMap.show(false);
    b.classList.toggle('hidden', !has);
    $('pause-y-hint').classList.toggle('hidden', !has);
    if (!has) return;
    const pr = G.Build.progress(pl, G.Build.get(pl.buildDex));
    $('pause-build-t').textContent = G.T(pr && pr.total ? 'Editar build' : 'Planear build');
    b.onclick = () => G.BuildUI.open(pl.buildDex, { host: 'scr-pause', onClose: () => { if (G.UI.isOpen('scr-pause')) renderPauseSum(); } });
  }

  /**
   * (1.0) Páginas de lo que se lee a la derecha (pausa y resumen): LB / RB (gamepad.js: son [role=tab]), el ratón o el
   * dedo. Enseña sólo lo de esa página (.fs-pg[data-pg], CSS) y la lista vuelve arriba.
   */
  function setPage(scr, box, pg) {
    const tabs = [...$(scr).querySelectorAll('.fs-page')].filter(t => !t.classList.contains('hidden'));
    if (!tabs.some(t => t.dataset.page === pg)) pg = tabs[0] ? tabs[0].dataset.page : pg;
    for (const t of tabs) {
      const on = t.dataset.page === pg;
      t.classList.toggle('on', on);
      t.setAttribute('aria-selected', on ? 'true' : 'false');
    }
    $(box).dataset.page = pg;
    $(box).scrollTop = 0;
    if (pg === 'map') drawPauseMap();
  }
  for (const [scr, box] of [['scr-pause', 'pause-sum'], ['scr-over', 'over-stats']]) {
    $(scr).querySelectorAll('.fs-page').forEach(t => { t.onclick = () => setPage(scr, box, t.dataset.page); });
  }

  function wirePause(onResume, onQuit) {
    $('btn-resume').onclick = onResume;
    // (Calidad de vida, 08-12-2026) Antes se abandonaba con un clic sin preguntar.
    $('btn-quit').onclick = async () => {
      const coop = $('scr-pause').classList.contains('coop');
      const ok = await G.UI.ask(coop ? '¿Salir de la partida? Los demás seguirán sin ti.' : '¿Abandonar la run? Acaba aquí y te quedas con lo ganado.',
        { yes: coop ? 'Salir de la partida' : 'Abandonar run', no: 'Seguir jugando', danger: true });
      if (ok && G.UI.isOpen('scr-pause')) onQuit();
    };
    // (Calidad de vida, 08-12-2026) Reiniciar: acaba esta run (con lo ganado, como Abandonar) y empieza otra con el mismo
    //  Pokémon, sin pasar por el resumen. Si «Jugar otra vez» no puede salir (sala, versión nueva), te quedas en el resumen.
    $('btn-restart').onclick = async () => {
      const ok = await G.UI.ask('¿Reiniciar la run? Esta acaba aquí (te quedas con lo ganado) y empieza otra con el mismo Pokémon.',
        { yes: 'Reiniciar run', no: 'Seguir jugando', danger: true });
      if (!ok || !G.UI.isOpen('scr-pause')) return;
      onQuit();
      const re = $('btn-replay');
      if (G.UI.isOpen('scr-over') && !re.classList.contains('hidden')) re.click();
    };
    $('btn-pause-cmp').onclick = () => G.CompendiumUI.openInPause();
  }

  return { showLevelUp, reroll, toggleDiscard, showItemChoice, showBond, pickBond, bondBack, pick, setWaiting, closeLevelUp, showOver, wirePause, showPause, KIND_NAME,
           mapKey, drawPauseMap,
           // (1.0, bloque E) Piezas de las cartas para las pantallas de los encuentros (ui/encounter-ui.js).
           parts: { cardEl, headIcons, guard, guarded, fitCards, badge, lvBadge, rarBadge, itemLines, itemEvo, itemProg, moveChips, atkRar, rarGems, slotRar } };
})();
