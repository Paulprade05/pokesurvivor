/* ============ levelup.js — las tres cartas de subida de nivel ============
 * Tipos de carta:
 *   new   aprender un movimiento nuevo (sólo con menos de 4 ataques distintos; fusionar no libera huecos: 1.0, bloque C)
 *   up    mejorar un movimiento que ya tienes (con rareza: r 0-3 y su extra, 1.0 bloque D, systems/fortune.js)
 *   stat  mejora permanente de la run (pasiva: como mucho 4 distintas, ver MAX_PASSIVES)
 */
G.LevelUp = (() => {

  /*
   * Topes de la 2.0 (bloque 1, 31-10-2026): antes Potencia llegaba a ×45 (×1,1 compuesto,
   * 40 veces) y Vigor y Síntesis no tenían tope (vida casi infinita). Ahora las que
   * multiplicaban suman (+10 % de lo de partida cada una, no del total) y todas tienen tope.
   * (6-11-2026, lo pidió el dueño para que el final sea más fácil: todas las pasivas llegan a 10
   * niveles, Réplica a 4. Antes: Vigor 8, Reflejos 6, Imán y Aprendizaje 4, Réplica 3 y las demás 5.)
   * `add(k, id, key)`: multiplica pl[key] para que, con n cartas, quede ×(1 + k·n);
   * statsTaken se suma después de apply, así que aquí n = las que ya llevabas.
   */
  // (1.5, rarezas en pasivas, 08-12-2026) Las pasivas también salen con rareza (lo pidió el dueño): cada carta suma x «cartas
  // de valor» (×1 / ×1,2 / ×1,5 / ×2, G.CardRarity.MULT) en vez de 1. pl.statsVal[id] lleva ese valor; pl.statsTaken sigue
  // contando cartas (el nivel de la pasiva y lo que piden las evoluciones). El valor tiene el tope de siempre (max): con
  // suerte se llega antes, nunca más alto (el presupuesto de daño ×2,7 no cambia). apply(pl, x): x = valor de la carta (1 por defecto).
  const vOf = (pl, id) => { const v = pl && pl.statsVal && pl.statsVal[id]; return v != null ? v : ((pl && pl.statsTaken && pl.statsTaken[id]) || 0); };
  const add = (k, id, key) => (pl, x = 1) => { const n = vOf(pl, id); pl[key] *= (1 + k * (n + x)) / (1 + k * n); };
  // (topes-rarezas, 09-12-2026, lo pidió el dueño) Para que la rareza cuente de verdad, el tope de VALOR de cada pasiva es
  // VAL_K veces su tope de cartas (×2 = la legendaria): 10 cartas legendarias de Potencia dan +200 %, no +100 %. El número
  // de cartas (nivel, lo que piden las evoluciones) no cambia. En el modo sin fin no hay ningún tope (noCap).
  const VAL_K = 2;
  const noCap = () => !!(G.Mode && G.Mode.endless && G.Mode.endless());
  /** Techo de la reducción de daño con cartas y mejoras (los potenciadores llegan a 0,85: Player.reduction). Antes 0,6. */
  const DEF_CAP = 0.75;
  const defCap = () => noCap() ? Infinity : DEF_CAP;
  const STATS = [
    { id: 'hp',   icon: 'hpup', title: 'Vigor',        desc: '+20 de vida máxima (y la recupera).',
      apply: (pl, x = 1) => pl.addMaxHp(Math.round(20 * x)), max: 10 },
    { id: 'atk',  icon: 'fist', title: 'Potencia',     desc: '+10% de daño con todos los movimientos.',
      apply: add(0.10, 'atk', 'atkMul'), max: 10 },
    { id: 'spd',  icon: 'boot', title: 'Carrera',      desc: '+7% de velocidad de movimiento.',
      apply: add(0.07, 'spd', 'spdMul'), max: 10 },
    { id: 'cd',   icon: 'clock', title: 'Reflejos',     desc: '-8% de recarga en todos los movimientos.',
      apply: (pl, x = 1) => pl.cdMul *= Math.pow(0.92, x), max: 10 },
    { id: 'def',  icon: 'shield', title: 'Coraza',       desc: '+6% de reducción de daño recibido.',
      apply: (pl, x = 1) => pl.dmgReduce = Math.min(defCap(), pl.dmgReduce + 0.06 * x), max: 10 },
    { id: 'rgn',  icon: 'sprout', title: 'Síntesis',     desc: '+0.9 de vida regenerada por segundo.',
      apply: (pl, x = 1) => pl.regenFlat += 0.9 * x, max: 10 },
    { id: 'mag',  icon: 'magnet', title: 'Imán',         desc: '+30% de radio de recogida de experiencia.',
      apply: add(0.30, 'mag', 'magnet'), max: 10 },
    { id: 'xp',   icon: 'exp', title: 'Aprendizaje',  desc: '+12% de experiencia ganada.',
      apply: add(0.12, 'xp', 'xpMul'), max: 10 },
    { id: 'heal', icon: 'berry', title: 'Baya Zidra',   desc: 'Recupera el 45% de tu vida ahora mismo.',
      apply: pl => pl.heal(pl.maxHp * 0.45) }
  ];
  /*
   * Con todo al tope sólo quedaría la Baya Zidra del 45 % en cada subida (casi inmortal
   * del minuto 22 en adelante): entonces salen dos cartas, «Curarte un poco» (el 20 % de la
   * vida máxima: a ~2 niveles por minuto al final son ~0,7 % por segundo, menos que una sola
   * Síntesis) y «Monedas» (20 + 1,5 por minuto, de 5 en 5: 50 en el minuto 20, 65 en el 30,
   * 80 en el 40; se suman a «Recogidas», así que también las multiplica Fortuna).
   * (1-11-2026) Antes eran 40 fijas y sólo en solitario: en cooperativo el anfitrión pisa
   * pl.coins del invitado, así que ahora van aparte, en pl.bonusCoins (de cada uno, no se
   * sincroniza) y se suman al acabar. Ajustes → «Al subir con todo al máximo» (maxPick:
   * 'ask' | 'heal' | 'coin') las elige solas sin abrir las cartas (ver auto).
   */
  const FULL_HEAL = 0.20;
  const fmt = (t, x) => G.I18n ? G.I18n.f(t, x) : t.replace('{x}', x);
  const fullCoins = (t = (G.Game && G.Game.st ? G.Game.st.time : 0)) => 5 * Math.round((20 + 1.5 * t / 60) / 5);
  const FULL_CARDS = [
    { id: 'heal', icon: 'berry', title: 'Curarte un poco', desc: () => 'Recupera el 20% de tu vida ahora mismo.',
      apply: pl => pl.heal(pl.maxHp * FULL_HEAL) },
    { id: 'coin', icon: 'coin', title: 'Monedas', desc: () => fmt('+{x} monedas al acabar la partida.', fullCoins()),
      apply: pl => { pl.bonusCoins = (pl.bonusCoins || 0) + fullCoins(); } }
  ];

  // Pasivos al estilo de Vampire Survivors (22-10-2026): valen para TODOS los
  // ataques, los nuevos y los de siempre (ver G.Moves.applyPassives). Al
  // cogerlos se rehacen los movimientos (candidates, al final). Iconos: Lupa,
  // Refleluz, Dado Trucado, Telescopio y Periscopio (nombres de G.Icons).
  const r2 = v => Math.round(v * 100) / 100;
  const PASSIVES = [
    { id: 'area', icon: 'area', title: 'Amplitud', desc: '+10% de área en todos los ataques: radio, grosor y tamaño.',
      apply: (pl, x = 1) => { pl.pass.area = r2(pl.pass.area + 0.10 * x); }, max: 10 },
    { id: 'dur', icon: 'duration', title: 'Persistencia', desc: '+12% de duración: charcos, aliados, aves, rayos que giran, minas, torretas, potenciadores y aturdir.',
      apply: (pl, x = 1) => { pl.pass.dur = r2(pl.pass.dur + 0.12 * x); }, max: 10 },
    // Réplica (23-10-2026): +1 en todas las familias (antes +2 en las ráfagas radiales y
    // los abanicos y +3 en las lluvias) y hasta 4 cartas (3 hasta el 6-11-2026): como mucho 4 más de lo normal
    // de cada ataque, contando lo que suma su evolución (el tope, G.Moves.EXTRA_MAX: +4; +6 en el sin fin desde el 10-12-2026).
    { id: 'amt', icon: 'loaded-dice', title: 'Réplica', desc: '+1 a la cantidad de todos los ataques: proyectiles, orbes, minas, aliados... Hasta +4 por ataque, contando la evolución (+6 en Sin fin).',
      apply: (pl, x = 1) => { pl.pass.amt = r2(pl.pass.amt + x); }, max: 4 },
    { id: 'pspd', icon: 'zoom-lens', title: 'Propulsión', desc: '+10% de velocidad de los proyectiles y de todo lo que gira.',
      apply: (pl, x = 1) => { pl.pass.pspd = r2(pl.pass.pspd + 0.10 * x); }, max: 10 },
    // Puntería (23-10-2026): con +4 % de críticos daba un +2 % de daño por carta (Potencia, +10 %);
    // ahora +5 % de críticos y +10 % al daño de cada crítico (pl.critDmg): un +5 % por carta.
    { id: 'luck', icon: 'scope-lens', title: 'Puntería', desc: '+5% de probabilidad de golpe crítico y +10% de daño de los críticos.',
      apply: (pl, x = 1) => { pl.critChance += 0.05 * x; pl.critDmg = r2((pl.critDmg || 0) + 0.10 * x); }, max: 10 }
  ];
  STATS.push(...PASSIVES);

  /*
   * Huecos de pasiva (24-10-2026, como en Vampire Survivors): como mucho 4 pasivas
   * distintas por partida. Cuenta como pasiva cada carta de mejora que se queda
   * (todas las de STATS menos la Baya Zidra, que sólo cura); el objeto va aparte
   * y los ataques siguen teniendo sus 4 huecos. Con las 4 cogidas sólo salen
   * subidas de las que ya llevas (y la Baya Zidra).
   */
  const MAX_PASSIVES = 4;
  const ONE_SHOT = new Set(['heal']);
  const isPassive = id => !ONE_SHOT.has(id) && STATS.some(s => s.id === id);
  /** Tus pasivas, en el orden en que las cogiste: [{ id, n (veces), def }]. */
  function passivesOf(pl) {
    const out = [];
    for (const id in (pl && pl.statsTaken) || {}) {
      if (!isPassive(id) || !(pl.statsTaken[id] > 0)) continue;
      out.push({ id, n: pl.statsTaken[id], def: STATS.find(s => s.id === id) });
    }
    return out;
  }
  /** ¿Puede coger esta carta de mejora? (una pasiva nueva necesita un hueco libre) */
  const canTake = (pl, id) => !isPassive(id) || (pl.statsTaken[id] || 0) > 0 || passivesOf(pl).length < MAX_PASSIVES;

  /*
   * Nivel de pasiva que pide una evolución (3-11-2026, lo pidió el dueño): la mitad de su
   * máximo, redondeando hacia arriba (tope 10 → 5; 11 → 6; 5 → 3). Antes bastaba cogerla una vez.
   * El máximo es el de esta partida (statMax): Réplica de Mejoras ya pone uno de los 4, así que
   * con ella el tope de cartas es 3 y siguen haciendo falta 2. Lo usan las cartas, la pausa, el compendio y el bot.
   */
  const evoLvlFor = max => Math.ceil(Math.max(0, max) / 2);
  /** Cuántas cartas de la mejora `id` se pueden coger en esta partida (0: sin tope; en el modo sin fin, siempre 0). */
  const statMax = (id, pl) => noCap() ? 0 : cardMax(id, pl);
  /** El tope de cartas sin mirar el modo (lo que piden las evoluciones también en el sin fin). */
  function cardMax(id, pl) {
    const s = STATS.find(x => x.id === id);
    if (!s || !s.max) return 0;
    if (id === 'amt' && pl && pl.pass) return Math.max(0, s.max - Math.round((pl.pass.amt || 0) - vOf(pl, 'amt')));   // (lo de Mejoras: lo que no viene de cartas)
    return s.max;
  }
  /** Nivel de la pasiva `id` que hace falta para evolucionar (sin tope: 1). */
  const evoLvl = (id, pl) => { const max = cardMax(id, pl); return max ? evoLvlFor(max) : 1; };
  /** ¿Llega ya la pasiva `id` (cogida `taken[id]` veces) al nivel que pide la evolución? */
  const evoHas = (id, taken, pl) => ((taken && taken[id]) || 0) >= evoLvl(id, pl);
  /** Valor que le queda a la pasiva id hasta su tope (en cartas de valor; Infinity sin tope). */
  function valRoom(id, pl) {
    const s = STATS.find(x => x.id === id);
    // (Bloque 2, 10-12-2026) Réplica: su valor llega como mucho al tope de cantidad (+4; +6 en el sin fin), también en el sin fin.
    if (id === 'amt' && s && G.Moves && G.Moves.extraMax) return Math.max(0, G.Moves.extraMax() - ((pl.pass && pl.pass.amt) || 0));
    if (!s || !s.max || noCap()) return Infinity;
    const top = s.max * VAL_K;
    return id === 'amt' ? Math.max(0, top - ((pl.pass && pl.pass.amt) || 0)) : Math.max(0, top - vOf(pl, id));
  }
  /** Lo que suma de verdad una carta de la pasiva id con rareza r (su multiplicador, recortado al tope). */
  const gainOf = (id, pl, r) => Math.min(G.CardRarity ? G.CardRarity.MULT[r | 0] : 1, valRoom(id, pl));
  /** ¿La pasiva id ya está al tope (por cartas o por valor)? Para la pausa: «Máx.». */
  const isFull = (id, pl) => { const c = statMax(id, pl); return (!!c && ((pl.statsTaken && pl.statsTaken[id]) || 0) >= c) || valRoom(id, pl) < 1e-6; };

  /*
   * Repertorio sorteado por partida (2.0, bloque 1): de los ataques que puede aprender tu
   * Pokémon sólo salen en las cartas el 70 % (como mínimo 10), para que no sean siempre
   * las mismas builds. Cada ataque recibe un número al azar la primera vez que se mira
   * (pl.poolRank), así el sorteo aguanta aunque tu Pokémon evolucione en plena partida.
   * Entran siempre los iniciales (los que llevas la primera vez), las MT compradas y los
   * que hacen evolucionar a tu Pokémon (esos se añaden aparte, en candidates). Sólo local.
   */
  const POOL_K = 0.7, POOL_MIN = 10;
  function runPool(pl) {
    const ids = G.Moves.poolFor(G.Mega ? G.Mega.cardMon(pl) : pl.mon);
    if (!pl.poolRank) { pl.poolRank = {}; pl.poolKeep = new Set(pl.moves.map(m => m.id)); }
    const r = pl.poolRank;
    for (const id of ids) if (!(id in r)) r[id] = Math.random();
    const keep = new Set(ids.filter(id => pl.poolKeep.has(id) || pl.hasMove(id)));
    if (G.Mons && G.Mons.taught && pl.mon.dex) for (const id of G.Mons.taught(pl.mon.dex)) if (ids.includes(id)) keep.add(id);
    const n = Math.max(POOL_MIN, Math.ceil(ids.length * POOL_K));
    for (const id of ids.slice().sort((a, b) => r[a] - r[b])) { if (keep.size >= n) break; keep.add(id); }
    return ids.filter(id => keep.has(id));
  }

  /*
   * Descartar en partida (2.0, bloque 1): 2 por partida. Un ataque descartado va a
   * pl.banned (como el Veto de Mejoras) y una pasiva a pl.bannedStats: no vuelven a salir.
   */
  const DISCARDS = 2;
  const discardsLeft = pl => pl ? Math.max(0, DISCARDS - (pl.discards || 0)) : 0;
  /** ¿Se puede descartar esta carta? Los ataques nuevos y las mejoras que aún no llevas. */
  const canDiscard = (pl, c) => !!c && (c.type === 'new' || (c.type === 'stat' && STATS.some(s => s.id === c.key.slice(5) && !ONE_SHOT.has(s.id)) && !(pl.statsTaken[c.key.slice(5)] > 0)));
  function discard(pl, c) {
    if (!discardsLeft(pl) || !canDiscard(pl, c)) return false;
    const id = c.key.slice(c.key.indexOf(':') + 1);
    if (c.type === 'new') { if (!pl.banned) pl.banned = new Set(); pl.banned.add(id); }
    else { if (!pl.bannedStats) pl.bannedStats = new Set(); pl.bannedStats.add(id); }
    pl.discards = (pl.discards || 0) + 1;
    return true;
  }

  /** n elementos distintos de list, cada uno con probabilidad según weight(x). */
  function pickWeighted(list, n, weight) {
    const rest = list.map(x => [x, weight(x)]), out = [];
    while (out.length < n && rest.length) {
      let r = Math.random() * rest.reduce((a, [, w]) => a + w, 0), i = 0;
      while (i < rest.length - 1 && (r -= rest[i][1]) > 0) i++;
      out.push(rest.splice(i, 1)[0][0]);
    }
    return out;
  }

  // ---- con qué evoluciona cada ataque (23-10-2026): lo enseñan las cartas, la pausa y el resumen ----

  /**
   * Lo que pide un ataque (definición o el tuyo) para evolucionar:
   * { name, needs, icon, title, lvl (su nivel máximo), need (nivel de la pasiva que pide: evoLvl),
   * n (el que llevas), has (ya llegas a need), max (el tuyo ya está al máximo), ready (las dos
   * cosas) }, o null si no evoluciona (potenciadores) o ya ha evolucionado.
   */
  function evoNeed(m, pl) {
    const def = m && (m.def || m);
    if (!def || m.evolved) return null;
    const taken = (pl && pl.statsTaken) || {};
    const ev = G.Moves.evoInfo({ id: def.id, def, kind: def.kind, lvl: def.maxLvl }, taken, pl);
    if (!ev) return null;
    const s = STATS.find(x => x.id === ev.needs);
    const max = !!m.def && m.lvl >= def.maxLvl;
    // blocked: te falta esa pasiva y ya no te quedan huecos para cogerla.
    return { name: ev.name, needs: ev.needs, icon: s ? s.icon : 'tm', title: s ? s.title : ev.needName, lvl: def.maxLvl,
             need: evoLvl(ev.needs, pl), n: taken[ev.needs] || 0, has: ev.ready, max, ready: ev.ready && max, blocked: !ev.ready && !!pl && !canTake(pl, ev.needs) };
  }

  /** ¿Puede aprender otro ataque? Menos de maxMoves ataques distintos (fusionados o no): 1.0, bloque C. */
  const canLearn = pl => pl.moves.length < pl.maxMoves;

  /**
   * Ataques que evolucionan con la carta `id`: los tuyos (sin evolucionar; ready si
   * ya están al máximo y con esta carta la pasiva llega justo al nivel que piden) y,
   * si te quedan huecos, los que aún puedes aprender.
   */
  function evolvesWith(id, pl) {
    const E = G.Moves.EVO, mine = [], more = [], n = (pl.statsTaken && pl.statsTaken[id]) || 0;
    const reach = n + 1 === evoLvl(id, pl);
    for (const m of pl.moves) if (!m.evolved && E[m.id] && E[m.id][1] === id) mine.push({ id: m.id, name: m.name, ready: reach && m.lvl >= m.def.maxLvl });
    if (canLearn(pl)) {
      for (const mid of runPool(pl)) {
        if (E[mid] && E[mid][1] === id && !pl.hasMove(mid) && !(pl.banned && pl.banned.has(mid))) more.push(mid);
      }
    }
    return { mine, more };
  }

  /**
   * Pasivas que piden tus ataques para evolucionar (estén o no al máximo) y que aún no
   * llegan al nivel que piden, si te queda hueco para cogerlas: { id de la pasiva: [tus ataques] }.
   */
  function neededPassives(pl) {
    const out = {};
    for (const m of pl.moves) {
      const ev = evoNeed(m, pl);
      if (!ev || ev.has || !canTake(pl, ev.needs)) continue;
      (out[ev.needs] = out[ev.needs] || []).push(m);
    }
    return out;
  }
  /**
   * Si coges la pasiva nueva `id` y con ella llenas el último hueco: tus ataques que se
   * quedarían sin evolucionar (piden otra pasiva que no llevas). → [ataques] (vacío si nada).
   */
  function wouldBlock(pl, id) {
    if (!isPassive(id) || (pl.statsTaken[id] || 0) > 0 || passivesOf(pl).length + 1 < MAX_PASSIVES) return [];
    const out = [];
    for (const m of pl.moves) {
      const ev = evoNeed(m, pl);
      if (ev && !ev.n && ev.needs !== id) out.push(m);
    }
    return out;
  }

  /** Construye el conjunto de cartas candidatas, con pesos. */
  function candidates(pl) {
    const out = [];

    // --- movimientos nuevos ---
    // (1.0, bloque C) Cuentan los ataques, no los huecos: con 4 (fusionados o no) ya no salen más.
    if (canLearn(pl)) {
      // Con 2 potenciadores ya no se ofrecen más: los buff no hacen daño y
      // llenar los 4 huecos con ellos deja la run sin salida. (Desde el 22-10-2026
      // cuentan juntos con los escudos y los barridos de pantalla: G.Moves.nonAttacking.)
      const buffs = pl.moves.filter(m => G.Moves.nonAttacking(m.kind)).length;
      // Si es de su lado flojo, cuánto rinde (Machamp con Bola Sombra...).
      const fitNote = (mon, cat) => {
        const f = G.Stats.fit(mon, cat);
        return f < 0.95 ? ` <span class="fit-low">Con ${mon.name} rinde un ${Math.round(f * 100)} %: pega mejor con ataques ${G.Stats.sideOf(mon) === 'special' ? 'especiales' : 'físicos'}.</span>` : '';
      };
      // Evolución por movimiento pendiente (Tangela → Poder Pasado...): ese movimiento entra
      // en las cartas aunque no sea de sus tipos, y sale mucho más (G.Evo.wantedMoves).
      const wm = G.Evo ? G.Evo.wantedMoves(pl) : null, want = wm ? wm.ids : [];
      const pool = [...new Set(runPool(pl).concat(want))].filter(id =>
        !pl.hasMove(id) && !(pl.banned && pl.banned.has(id)) && !(buffs >= 2 && G.Moves.nonAttacking(G.Moves.BY_ID[id].kind)));
      // Los de su lado bueno (y los empatados y mejoras) salen el doble; los que le hacen
      // evolucionar, entre todos como 4 de los de su lado bueno (uno solo: casi siempre entre los 6).
      const wantW = want.length ? Math.max(1, 8 / want.length) : 0;
      const weight = id => { const d = G.Moves.BY_ID[id]; return want.includes(id) ? wantW : G.Stats.fit(pl.mon, d.cat) >= 0.999 ? 2 : 1; };
      for (const id of pickWeighted(pool, 6, weight)) {
        const d = G.Moves.BY_ID[id], evoTo = want.includes(id) ? wm.to : 0;
        out.push({
          w: evoTo ? 16 : 10, type: 'new', key: 'new:' + id, evoTo,
          icon: 'move:' + id, color: G.U.TYPE_COLOR[d.type],
          // (Físico o especial va en su propia etiqueta, con borde: ver run-ui.js. Los
          // potenciadores no tienen categoría, pero Danza Espada y Danza Dragón suben el
          // ataque físico y Maquinación el especial: llevan la del lado que suben.)
          tag: G.U.TYPE_NAME[d.type],
          cat: G.Stats.NAME[d.cat || (d.stat === 'patk' ? 'physical' : d.stat === 'satk' ? 'special' : '')] || '',
          title: G.T(d.name), desc: d.desc + fitNote(pl.mon, d.cat), evo: evoNeed(d, pl),
          apply: p => p.addMove(id)
        });
      }
    }

    // --- evoluciones: movimiento al máximo + su pasiva a la mitad de su máximo (evoLvl) ---
    const waiting = {};                   // stat -> movimientos que la esperan para evolucionar
    for (const m of pl.moves) {
      const ev = G.Moves.evoInfo(m, pl.statsTaken, pl);
      if (!ev) continue;
      if (!ev.ready) { (waiting[ev.needs] = waiting[ev.needs] || []).push(m); continue; }
      out.push({
        w: 40, type: 'evo', key: 'evo:' + m.id,
        icon: 'move:' + m.id, color: '#ffd23f', tag: 'EVOLUCIÓN',
        title: G.T(m.name) + ' → ' + G.T(ev.name), desc: ev.text, evo: evoNeed(m, pl),
        apply: p => {
          G.Moves.evolve(m);
          G.FX.ring(p.x, p.y, 8, 120, '#ffd23f', 0.8, 6);
          G.FX.burst(p.x, p.y - p.bodyH * 0.5, '#ffe14d', 40, 240);
          G.Audio.sfx('legend');
          G.Progress.event('evolve', { move: m.id });
        }
      });
    }

    // --- mejoras de movimientos que ya tienes ---
    // (1.0, bloque D) Cada una sale con rareza (la tabla única con tu suerte, systems/fortune.js): sube el nivel de
    // siempre (uno, nunca dos). (1.5, bloque F) La rareza agranda lo que sube ese nivel (G.Moves.levelUp(m, r)); rx: lo dice.
    for (const m of pl.moves) {
      const txt = G.Moves.nextUpText(m);
      if (!txt) continue;
      const CR = G.CardRarity, r = CR ? CR.roll(pl) : 0;
      const num = !r || !G.Moves.scaleUp || G.Moves.scaleUp(m.def.ups[m.lvl - 1].m, CR.MULT[r]).num;
      const rx = CR && r ? CR.text(r, num) : '';
      out.push({
        w: 8, type: 'up', key: 'up:' + m.id, r,
        icon: 'move:' + m.id, color: G.U.TYPE_COLOR[m.type],
        tag: 'Nv.' + m.lvl + ' > ' + (m.lvl + 1),
        title: G.T(m.name), desc: txt, rx, evo: evoNeed(m, pl),
        apply: () => { G.Moves.levelUp(m, r); if (CR && r) CR.apply(m, r); }
      });
    }

    // --- stats ---
    // Las que desbloquean una evolución salen siempre y con aviso.
    // Cada mejora tiene un tope de veces (`max`): en partidas muy largas se
    // acumulaban sin fin (velocidad, recarga y experiencia por las nubes) y el
    // juego acababa colgándose. Las que piden una evolución salen siempre.
    // Con los 4 huecos de pasiva llenos, sólo las que ya llevas (canTake).
    // (Réplica cuenta también la permanente de Mejoras, que ya va en pl.pass.amt: con ella, la última carta no sumaba nada.)
    // (Coraza, en su techo DEF_CAP con las Mejoras o el objeto: la carta ya no sumaría nada; sólo sale si la pide una evolución.)
    // (Una pasiva descartada en esta partida, pl.bannedStats, ya no sale.)
    const room = s => (!statMax(s.id, pl) || (pl.statsTaken[s.id] || 0) < statMax(s.id, pl)) && valRoom(s.id, pl) > 1e-6 && canTake(pl, s.id) &&
                      !(s.id === 'def' && pl.dmgReduce >= defCap() && !must(s)) &&
                      !(pl.bannedStats && pl.bannedStats.has(s.id));
    // Las pasivas que piden tus ataques para evolucionar (aunque aún no estén al máximo) y que
    // no llevas: mientras queden huecos de pasiva salen siempre y mucho más (24-10-2026: antes
    // los huecos se llenaban de pasivas al azar y luego no cabía la que hacía falta).
    const needed = neededPassives(pl);
    const must = s => waiting[s.id] || needed[s.id];
    const pickStats = G.U.pickN(STATS.filter(s => !must(s) && room(s)), 5).concat(STATS.filter(s => must(s) && room(s)));
    for (const s of pickStats) {
      // evoFor: tus ataques al máximo que esperan esta pasiva; done, si con esta carta llega al
      // nivel que piden (dorada: «Evoluciona ...»). Si aún le faltan más, sale igual, sin dorar.
      const evoFor = waiting[s.id], done = evoFor && (pl.statsTaken[s.id] || 0) + 1 >= evoLvl(s.id, pl);
      // Un pasivo que no le sirve a ninguno de tus movimientos (Réplica con sólo
      // cuerpo a cuerpo...) sale la mitad. Con huecos libres no: aún puede servir.
      const idle = !evoFor && s.id !== 'luck' && PASSIVES.includes(s) && !canLearn(pl) &&
                   !pl.moves.some(m => G.Moves.passiveAffects(m.kind, s.id));
      // (1.5) Las pasivas salen con rareza, como las mejoras de ataque (la misma tabla con tu suerte); la Baya Zidra no.
      const CR = G.CardRarity, pas = isPassive(s.id), r = pas && CR ? CR.roll(pl) : 0, x = pas ? gainOf(s.id, pl, r) : 1;
      out.push({
        w: evoFor ? 14 : needed[s.id] ? 11 : (canLearn(pl) ? 4 : 7) * (idle ? 0.5 : 1),
        type: 'stat', key: 'stat:' + s.id, r, x, rx: CR && x > 1 + 1e-6 ? CR.textMul(x) : '',
        icon: s.icon, color: done ? '#ffd23f' : '#8fa3c4', tag: done ? 'Evoluciona ' + evoFor.map(m => G.T(m.name)).join(', ') : 'Mejora',
        title: s.title, desc: s.desc, evolves: evolvesWith(s.id, pl),
        apply: p => {
          if (!pas) { s.apply(p); return; }
          const g = gainOf(s.id, p, r), v = vOf(p, s.id);
          s.apply(p, g);
          if (!p.statsVal) p.statsVal = {};
          p.statsVal[s.id] = r2(v + g);
          p.statsTaken[s.id] = (p.statsTaken[s.id] || 0) + 1;
          if (!p.statsRc) p.statsRc = {};
          (p.statsRc[s.id] = p.statsRc[s.id] || [0, 0, 0, 0])[r]++;
        }
      });
    }

    // Todo al tope (sólo queda la Baya Zidra): curarte un poco o monedas (ver FULL_CARDS).
    if (out.every(c => c.key === 'stat:heal')) {
      out.length = 0;
      for (const s of FULL_CARDS) {
        out.push({ w: 10, type: 'stat', key: 'stat:' + s.id, full: s.id, icon: s.icon, color: '#8fa3c4', tag: 'Mejora',
                   title: s.title, desc: s.desc(), evolves: { mine: [], more: [] }, apply: p => s.apply(p) });
      }
    }

    // Cualquier carta (aprender, mejorar, evolucionar o un pasivo) rehace los
    // movimientos con los pasivos de la run: así la pausa y el HUD ven los números de verdad.
    for (const c of out) { const f = c.apply; c.apply = p => { f(p); G.Moves.rebakeAll(p); }; }
    return out;
  }

  /** Devuelve 3 cartas distintas, elegidas por peso. */
  function offer(pl, n = 3) {
    const pool = candidates(pl);
    const picked = [];
    const used = new Set();
    // Si hay una evolución lista, su carta dorada sale siempre.
    const evo = pool.findIndex(c => c.type === 'evo');
    if (evo >= 0) { const c = pool.splice(evo, 1)[0]; used.add(c.key); picked.push(c); }

    while (picked.length < n && pool.length) {
      const total = pool.reduce((a, c) => a + c.w, 0);
      let r = Math.random() * total, idx = 0;
      for (let i = 0; i < pool.length; i++) { r -= pool[i].w; if (r <= 0) { idx = i; break; } }
      const c = pool.splice(idx, 1)[0];
      if (used.has(c.key)) continue;
      used.add(c.key);
      picked.push(c);
    }
    return picked;
  }

  /** Ajuste «Al subir con todo al máximo»: 'ask' (sacar las cartas), 'heal' o 'coin'. */
  const maxPick = () => { const v = G.Settings && G.Settings.get('maxPick'); return v === 'heal' || v === 'coin' ? v : 'ask'; };
  /**
   * Con todo al máximo y el ajuste fijado: la carta que se aplica sola (sin abrir la
   * pantalla), o null si hay que sacar las cartas como siempre.
   */
  function auto(pl) {
    const pick = maxPick();
    if (pick === 'ask') return null;
    const list = candidates(pl);
    return list.length && list.every(c => c.full) ? list.find(c => c.full === pick) || null : null;
  }
  /** Lo que ha dado una carta de las de todo al máximo, para el aviso: «+12 PV» / «+50 monedas». */
  function fullGain(pl, c) {
    const hp = pl.hp, co = pl.bonusCoins || 0;
    c.apply(pl);
    return c.full === 'coin' ? fmt('+{x} monedas', (pl.bonusCoins || 0) - co) : fmt('+{x} PV', Math.round(pl.hp - hp));
  }

  return { offer, auto, fullGain, maxPick, fullCoins, FULL_HEAL, STATS, FULL_CARDS, DEF_CAP, runPool, discard, discardsLeft, canDiscard, DISCARDS, evoNeed, evolvesWith, neededPassives, wouldBlock, MAX_PASSIVES, isPassive, passivesOf, canTake,
           statMax, cardMax, evoLvl, evoLvlFor, evoHas, valRoom, gainOf, isFull, noCap, VAL_K, defCap };
})();
