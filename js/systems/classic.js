/* ============ classic.js — estadísticas «clásicas», como en los juegos (1.5, bloque E) ============
 * Sólo cómo se enseñan: no cambia el daño, la vida ni nada del equilibrio.
 * Cada estadística parte del número OFICIAL del Pokémon (st, en data/pokedex.js y data/megas.js) y sube
 * en la misma proporción que su valor del juego respecto al Pokémon «sin nada» (la entrada de la Pokédex,
 * sin naturaleza, Mejoras ni nada de la partida):
 *     lo que ves = oficial × (valor de ahora / valor sin nada)      redondeo normal (desde ,5 hacia arriba)
 *   PS          vida máxima (Mejoras, Vigor, Más PS, objetos...)
 *   Ataque      daño de los ataques físicos: pa × atkMul × Proteína (Mejoras, Potencia, objetos, naturaleza...)
 *   At. Esp.    lo mismo con los especiales: sa × atkMul × Calcio
 *   Defensa     al revés que el daño físico que recibes: su defensa (G.Stats), Hierro, la mega y la reducción
 *   Def. Esp.   lo mismo con el especial (Zinc)
 *   Velocidad   baseSpd × spdMul × Carburante
 * Lo pasajero (danzas, frenazos, el clima, el agua) no cuenta, como en la ficha de los juegos.
 * Al evolucionar o megaevolucionar parte del oficial de la fase nueva. Las Mejoras ya se ven en el minuto 0.
 *
 * «antes → después» (change/box): el mismo formato para las cartas de nivel, las vitaminas, Mejoras y el
 * fin de partida. El bloque F lo usará también para los proyectiles con decimales («2 → 3¼»): a y b
 * pueden ser números o textos ya hechos.
 */
G.Classic = (() => {
  const KEYS = ['hp', 'pa', 'df', 'sa', 'sd', 'spd'];          // el orden de st: PS, Ataque, Defensa, At. Esp., Def. Esp., Velocidad
  const NAME = { hp: 'PS', pa: 'Ataque', df: 'Defensa', sa: 'At. Esp.', sd: 'Def. Esp.', spd: 'Velocidad' };
  const ICON = { hp: 'hpup', pa: 'fist', df: 'rockyhelmet', sa: 'lifeorb', sd: 'assaultvest', spd: 'boot' };
  const COLOR = { hp: '#6fdc8c', pa: '#ff9b6a', df: '#ffd36a', sa: '#ff86c8', sd: '#9be07a', spd: '#7cc8ff' };
  /** Lo más alto para las barras (como en los juegos). */
  const BAR = 255;
  /** Redondeo «de toda la vida»: desde ,5 hacia arriba. */
  const round = v => Math.floor(v + 0.5);

  /** La entrada «sin nada» de la fase de mon (Pokédex o mega), sin naturaleza. */
  function rawOf(mon) {
    if (!mon) return mon;
    const f = mon.form || mon.id || mon.dex;                       // (una mega de G.MEGA lleva id, no form)
    return G.DEX_BY[f] || (G.MEGA && G.MEGA[f]) || G.DEX_BY[mon.dex] || mon;
  }
  /** Los seis oficiales [PS, At, Def, AtE, DefE, Vel] (sin st, desde los números del juego: tools/fetch_pokedex.py). */
  function official(raw) {
    if (!raw) return [0, 0, 0, 0, 0, 0];
    if (raw.st) return raw.st;
    return [(raw.hp - 70) / 0.45, (raw.pa - 0.7) / 0.0055, raw.df, (raw.sa - 0.7) / 0.0055, raw.sd, (raw.spd - 78) / 0.42].map(v => Math.max(1, round(v)));
  }

  /** Lo que cuenta de un jugador (o de un Pokémon con unas Mejoras): ver exact. */
  function stateOf(pl) {
    return { mon: pl.mon, maxHp: pl.maxHp, hp: pl.hp, atkMul: pl.atkMul, spdMul: pl.spdMul, dmgReduce: pl.dmgReduce, baseSpd: pl.baseSpd,
             vit: pl.vit ? Object.assign({}, pl.vit) : null, statsTaken: pl.statsTaken || {}, statsVal: pl.statsVal || {},
             megaK: G.Mega && G.Mega.active(pl) ? G.Mega.IN_K : 1,
             addMaxHp(a) { this.maxHp += a; this.hp += a; } };
  }
  /** Un Pokémon (ya con su naturaleza: G.Mons.monFor) con unas Mejoras (G.Upgrades.perks): la Pokédex y Mejoras. */
  function stateFor(mon, perks = {}) {
    return { mon, maxHp: mon.hp + (perks.hp || 0), atkMul: perks.atkMul || 1, spdMul: perks.spdMul || 1, dmgReduce: perks.dmgReduce || 0,
             baseSpd: mon.spd, vit: null, megaK: 1, statsTaken: {} };
  }

  /** Sin redondear: { hp, pa, df, sa, sd, spd }. */
  function exact(s) {
    const m = s.mon, r = rawOf(m), o = official(r), V = G.Vitamins;
    const atkK = cat => (s.vit && V ? V.atkK(s, cat) : 1), inK = cat => (s.vit && V ? V.inK(s, cat) : 1);
    const guard = (cat, i) => o[i] * G.Stats.taken(r, cat) / (G.Stats.taken(m, cat) * inK(cat) * (s.megaK || 1) * (1 - (s.dmgReduce || 0)));
    return {
      hp: o[0] * s.maxHp / r.hp,
      pa: o[1] * m.pa * (s.atkMul || 1) * atkK('physical') / r.pa,
      df: guard('physical', 2),
      sa: o[3] * m.sa * (s.atkMul || 1) * atkK('special') / r.sa,
      sd: guard('special', 4),
      spd: o[5] * (s.baseSpd || m.spd) * (s.spdMul || 1) * (s.vit && V ? V.spdK(s) : 1) / r.spd
    };
  }
  const rounded = e => { const out = {}; for (const k of KEYS) out[k] = round(e[k]); return out; };
  /** Las de tu Pokémon ahora, en enteros. */
  const of = pl => rounded(exact(stateOf(pl)));
  /** Las de un Pokémon con unas Mejoras (Pokédex, Mejoras). */
  const ofMon = (mon, perks) => rounded(exact(stateFor(mon, perks)));
  /** Las de otra fase con lo que lleva tu Pokémon (la carta de elegir evolución): la vida sube lo que sube la de la fase. */
  function ofForm(pl, mon) {
    const s = stateOf(pl), hk = (pl.abil && pl.abil.hpMul) || 1;
    s.maxHp = Math.max(1, s.maxHp + Math.round(((mon.hp || 0) - (pl.mon.hp || 0)) * hk));
    s.mon = mon; s.baseSpd = mon.spd;
    return rounded(exact(s));
  }

  /** El lado con el que pegas: el de la mayoría de tus ataques (sin ataques, el fuerte de tu Pokémon). */
  function side(pl) {
    const atks = (pl.moves || []).filter(m => m.cat === 'physical' || m.cat === 'special');
    const ph = atks.filter(m => m.cat === 'physical').length;
    if (atks.length && ph * 2 !== atks.length) return ph * 2 > atks.length ? 'pa' : 'sa';
    return G.Stats.sideOf(pl.mon) === 'special' ? 'sa' : 'pa';
  }

  /** Qué estadísticas toca cada carta de mejora (systems/levelup.js) y cada vitamina (systems/encounters.js). */
  const CARD = { hp: ['hp'], atk: null, spd: ['spd'], def: ['df', 'sd'] };
  const VIT = { hpup: ['hp'], protein: ['pa'], calcium: ['sa'], iron: ['df'], zinc: ['sd'], carbos: ['spd'] };

  /** [{ k, a, b }]: antes y después de coger la carta de mejora id (o [] si no toca ninguna). */
  function cardDelta(pl, id, x = 1) {
    if (!pl || !(id in CARD)) return [];
    const def = G.LevelUp.STATS.find(x => x.id === id);
    if (!def) return [];
    const keys = CARD[id] || [side(pl)], s = stateOf(pl), a = of(pl);
    def.apply(s, x);
    const b = rounded(exact(s));
    return keys.map(k => ({ k, a: a[k], b: b[k] }));
  }
  /** Lo mismo con una vitamina de rareza r. */
  function vitDelta(pl, id, r) {
    if (!pl || !VIT[id] || !G.Vitamins) return [];
    const s = stateOf(pl), a = of(pl);
    if (!(G.Vitamins.apply(s, id, r) > 0)) return [];
    const b = rounded(exact(s));
    return VIT[id].map(k => ({ k, a: a[k], b: b[k] }));
  }

  // ---------------- «antes → después» (también para el bloque F) ----------------
  const fmt = v => (typeof v === 'number' ? v.toLocaleString(G.I18n ? G.I18n.locale : 'es') : String(v));
  /**
   * Una línea «Ataque 84 → 92». label: el nombre (ya traducido o no: se traduce); a, b: números o textos
   * («3¼»); o.up: si sube (con números se sabe solo); o.extra: HTML detrás (los cuadritos del bloque F).
   */
  function change(label, a, b, o = {}) {
    const up = o.up != null ? o.up : typeof a === 'number' && typeof b === 'number' ? (b > a ? 1 : b < a ? -1 : 0) : 1;
    return `<span class="cl-ch${up > 0 ? ' up' : up < 0 ? ' down' : ''}">${label ? `<span class="cl-l">${G.T(label)}</span>` : ''}`
      + `<b class="cl-a">${fmt(a)}</b><i class="cl-arr" aria-hidden="true">→</i><b class="cl-b">${fmt(b)}</b>${o.extra || ''}</span>`;
  }
  /** La caja de una carta con sus líneas (rows: [{ k, a, b }] o [{ label, a, b }]); '' si no hay. */
  function box(rows, title = '') {
    if (!rows || !rows.length) return '';
    return `<span class="cl-box">${title ? `<span class="cl-t">${G.T(title)}</span>` : ''}`
      + rows.map(x => change(x.label || NAME[x.k], x.a, x.b, x)).join('') + '</span>';
  }

  return { KEYS, NAME, ICON, COLOR, BAR, round, rawOf, official, exact, of, ofMon, ofForm, stateOf, stateFor, side,
           CARD, VIT, cardDelta, vitDelta, change, box };
})();
