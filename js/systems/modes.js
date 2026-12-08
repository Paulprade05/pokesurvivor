/* ============ modes.js — modos de partida (1.5, bloque W, 08-12-2026) ============
 *
 * Al pulsar Jugar (el portal de la aldea o el menú clásico) se elige el modo (js/ui/mode-ui.js):
 *
 *   normal   la de siempre: a las 30:00 llega la Sentencia de Arceus (systems/judgment.js).
 *   endless  Sin fin: tu compañero y tus Mejoras, pero no hay Sentencia. Pasado el minuto 30 la
 *            dificultad sigue subiendo cada vez más deprisa (eff de data/enemies.js) y siguen
 *            saliendo jefes cada 2,5 min, cada uno más fuerte (endlessBosses). Gana quien más aguante.
 *   daily    Desafío del día: la MISMA partida para todos ese día (fecha UTC). De la fecha sale una
 *            semilla y de ella: el mapa, el Pokémon (uno de los iniciales, aunque no lo tengas), un giro
 *            (TWISTS) y todo el azar de la partida (Math.random va con la semilla mientras dura, así
 *            los jefes, el elenco y las cartas del principio son los mismos). Sin Mejoras, naturaleza
 *            neutra y su primera habilidad: todos igual. Lo que pase después depende de cómo juegues.
 *            Premio: +PRIZE monedas la primera vez del día que aguantas PRIZE_AT segundos.
 *
 * Sólo en solitario (en una sala, Jugar abre la sala). Sin fin y el desafío no suben al ranking
 * (sus marcas no se pueden comparar con las normales): su récord va en save.modes (core/db.js, que
 * lo junta al fusionar). «Jugar otra vez» y «Reiniciar run» repiten el mismo modo.
 */
G.Mode = (() => {
  const PRIZE = 300, PRIZE_AT = 600;
  let next = 'normal';     // el elegido para la siguiente partida
  let run = 'normal';      // el de la partida en curso (al acabar vuelve a 'normal')
  let realRandom = null;   // Math.random de verdad, mientras el desafío lo sustituye

  /** Generador con semilla (mulberry32): mismos números en todos los aparatos. */
  function rng(seed) {
    let a = seed >>> 0;
    return () => {
      a = (a + 0x6D2B79F5) >>> 0;
      let t = Math.imul(a ^ (a >>> 15), 1 | a);
      t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
  }
  function hashStr(s) {
    let h = 2166136261;
    for (let i = 0; i < s.length; i++) { h ^= s.charCodeAt(i); h = Math.imul(h, 16777619); }
    return h >>> 0;
  }
  /** Fecha del desafío: el día UTC (el mismo en todo el mundo a la vez). */
  const today = (now = Date.now()) => new Date(now).toISOString().slice(0, 10);

  /** Giros del desafío: uno por día, sólo sobre tu Pokémon (pl, recién creado). */
  const scaleHp = (pl, k) => { pl.maxHp = Math.max(1, Math.round(pl.maxHp * k)); pl.hp = pl.maxHp; };
  const TWISTS = [
    { id: 'glass', name: 'Cañón de cristal', desc: '+30 % de daño y −30 % de PS', apply(pl) { pl.atkMul *= 1.3; scaleHp(pl, 0.7); } },
    { id: 'tough', name: 'Coraza', desc: '+40 % de PS y −15 % de daño', apply(pl) { scaleHp(pl, 1.4); pl.atkMul *= 0.85; } },
    { id: 'swift', name: 'Viento en cola', desc: '+20 % de velocidad', apply(pl) { pl.spdMul *= 1.2; } },
    { id: 'wise', name: 'Estudioso', desc: '+30 % de experiencia', apply(pl) { pl.xpMul = (pl.xpMul || 1) * 1.3; } },
    { id: 'greed', name: 'Fortuna', desc: '+50 % de monedas', apply(pl) { pl.coinMul = (pl.coinMul || 1) * 1.5; } }
  ];

  let cache = null;
  /** El desafío de una fecha: { date, seed, dex, twist, world }. */
  function daily(date = today()) {
    if (cache && cache.date === date) return cache;
    const seed = hashStr('pokesurvivor-daily:' + date), r = rng(seed);
    const pool = (G.STARTERS || []).map(s => s.dex).filter(d => G.DEX_BY && G.DEX_BY[d]);
    const dex = pool.length ? pool[Math.floor(r() * pool.length)] : 1;
    const twist = TWISTS[Math.floor(r() * TWISTS.length)];
    cache = { date, seed, dex, twist, world: Math.floor(r() * 1e6) };
    return cache;
  }

  // ---------------- récords (save.modes) ----------------
  function rec() {
    const s = G.DB && G.DB.save;
    if (!s) return { endless: {}, daily: {} };
    const m = s.modes = s.modes && typeof s.modes === 'object' ? s.modes : {};
    m.endless = m.endless && typeof m.endless === 'object' ? m.endless : {};
    m.daily = m.daily && typeof m.daily === 'object' ? m.daily : {};
    return m;
  }
  /** Lo tuyo del desafío de hoy: { t, lv, n, paid } (vacío si aún no lo has jugado). */
  function dailyRec(date = today()) { const d = rec().daily; return d.d === date ? d : { d: date, t: 0, lv: 0, n: 0, paid: false }; }

  // ---------------- la partida ----------------
  /** Al empezar una partida (game.js, startRun): fija el modo y, en el desafío, la semilla. → { mode, day } */
  function begin(coop) {
    restore();
    run = coop ? 'normal' : next;
    if (run !== 'daily') return { mode: run, day: null };
    const day = daily();
    realRandom = Math.random;
    Math.random = rng(day.seed ^ 0x5bd1e995);
    return { mode: run, day };
  }
  /** Devuelve Math.random a su sitio (al acabar o abandonar). */
  function restore() { if (realRandom) { Math.random = realRandom; realRandom = null; } }

  /**
   * Al acabar (game.js, endRun): apunta el récord del modo. → { bonus, record, best, label } para el resumen.
   * dead/time/level: los de la partida.
   */
  function finish(time, level) {
    restore();
    const mode = run, t = Math.floor(time);
    run = 'normal';          // (fuera de la partida, la naturaleza y lo demás vuelven a ser las tuyas)
    if (mode === 'normal') return null;
    const m = rec();
    if (mode === 'endless') {
      const e = m.endless, record = t > (+e.t || 0);
      if (record) { e.t = t; e.lv = level | 0; e.at = Date.now(); }
      return { mode, bonus: 0, record, best: +e.t || 0 };
    }
    const day = daily(), d = dailyRec(day.date);
    const record = t > (+d.t || 0);
    let bonus = 0;
    if (!d.paid && t >= PRIZE_AT) { d.paid = true; bonus = PRIZE; }
    d.n = (+d.n || 0) + 1;
    if (record) { d.t = t; d.lv = level | 0; }
    m.daily = Object.assign(d, { d: day.date, at: Date.now() });
    return { mode, bonus, record, best: +d.t || 0 };
  }

  /** Junta save.modes de dos copias (core/db.js, merge): el mejor de cada uno. */
  function merge(r, older) {
    const a = r.modes && typeof r.modes === 'object' ? r.modes : {}, b = older && older.modes && typeof older.modes === 'object' ? older.modes : {};
    const out = {};
    const ea = a.endless || {}, eb = b.endless || {};
    out.endless = (+eb.t || 0) > (+ea.t || 0) ? Object.assign({}, eb) : Object.assign({}, ea);
    const da = a.daily || {}, db = b.daily || {};
    if (da.d && db.d && da.d === db.d) {
      out.daily = Object.assign({}, (+db.t || 0) > (+da.t || 0) ? db : da);
      out.daily.paid = !!(da.paid || db.paid);
      out.daily.n = Math.max(+da.n || 0, +db.n || 0);
    } else out.daily = Object.assign({}, (db.d || '') > (da.d || '') ? db : da);
    r.modes = out;
  }

  return {
    PRIZE, PRIZE_AT, TWISTS, rng, today, daily, dailyRec, begin, restore, finish, merge,
    get next() { return next; },
    set next(m) { next = m === 'endless' || m === 'daily' ? m : 'normal'; },
    get run() { return run; },
    get best() { return rec(); },
    /** ¿La partida en curso es sin fin / el desafío? (Para judgment.js, enemies.js, mons.js...) */
    endless: () => run === 'endless',
    isDaily: () => run === 'daily',
    /** Para pruebas (tests/modos.test.cjs). */
    _setRun(m) { run = m; }
  };
})();
