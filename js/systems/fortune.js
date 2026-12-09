/* ============ fortune.js — suerte del jugador y rareza en las mejoras de ataque (1.0, bloque D, 25-11-2026) ============
 * Lo decidió el dueño (nota del vault «Bloque D - Rareza y suerte»):
 *
 * Suerte (G.Fortune): una estadística del jugador, pl.fortune de 0 a MAX (1 = 100 %). Un solo número que mueve TODAS las
 *   tiradas de rareza con la tabla única (G.Rarity, data/items.js): con 0 salen como siempre (55/30/12/3) y con 1 como
 *   hoy los jefes y los cofres grandes (30/40/23/7), que no suben más. No es un objeto. Se gana en los encuentros del
 *   bloque E (templo, tienda de Kecleon, santuarios) con G.Fortune.add(pl, x). Es de cada jugador (en cooperativo no se
 *   manda: las cartas son de cada uno y los objetos los sube la suerte de quien los coge, game.js offerItem).
 *   No se llama «luck»: ese nombre ya es la pasiva Puntería.
 *
 * Rareza en las mejoras de ataque (G.CardRarity): la carta de subir de nivel un ataque (sólo ésa: ni aprender ni
 *   evolucionar) sale con rareza. La subida es la de siempre (un nivel, nunca dos).
 *   1.5, bloque F (03-12-2026, lo decidió el dueño): la rareza AGRANDA LO QUE SUBE ESE NIVEL, ×1 / ×1,15 / ×1,3 / ×1,6
 *   (común, raro, épico, legendario; G.PowerBudget.V15.CARD_MULT), sin tope: «+1 proyectil» legendario da +1,6 (la cantidad
 *   lleva decimales y se lanza la parte entera), «−25 % recarga» épico da −32,5 %. Una mejora sin números que agrandar: la
 *   rareza da daño (+2 / +4 / +7 %, V15.CARD_DMG_NONNUM). Cómo se agranda: G.Moves.scaleUp / upMods (data/moves.js).
 *   Sustituye al extra aparte de la 1.0 (+2-7 % de daño y área, m.rx / m.ra, con tope +15 %), que ya no existe.
 *   En el ataque: m.rr (la rareza de la carta de cada nivel; G.Moves.instance / rebake la usan) y m.rc (cartas de cada
 *   rareza, para la pausa, el HUD y el registro). En cooperativo el invitado manda su golpe ya hecho y la rareza no viaja
 *   (el fantasma de un compañero se ve a su nivel, sin ella): nada nuevo por la red.
 */
G.Fortune = (() => {
  const B = G.PowerBudget.FORTUNE;
  const MAX = B.MAX;
  const clamp = v => Math.max(0, Math.min(MAX, +v || 0));
  /** La suerte de un jugador (0-MAX). */
  const of = pl => clamp(pl && pl.fortune);
  /** En porcentaje redondeado, para la pausa y el HUD. */
  const pct = pl => Math.round(of(pl) * 100);
  /**
   * Sube (o baja, con x < 0) la suerte de pl, con su tope. Lo usarán el templo, Kecleon y los santuarios (bloque E).
   * Devuelve lo que ha cambiado de verdad.
   */
  function add(pl, x) {
    if (!pl) return 0;
    const a = of(pl);
    pl.fortune = clamp(a + (+x || 0));
    if (G.Reg && G.Reg.v1 && G.Game && pl === G.Game.player) G.Reg.v1.fortune(pl.fortune);
    return pl.fortune - a;
  }
  return { MAX, of, pct, add };
})();

G.CardRarity = (() => {
  const V = G.PowerBudget.V15;
  /** Lo que se agranda la mejora del nivel, según la rareza de su carta (común, raro, épico, legendario). */
  const MULT = V.CARD_MULT.slice();
  /** Mejoras sin números que agrandar: daño de más. */
  const NONNUM = V.CARD_DMG_NONNUM.slice();
  /** Tope de lo que suma a un ataque: ninguno (dueño, 03-12-2026). */
  const CAP15 = V.CARD_CAP;
  const rOf = r => Math.max(0, Math.min(3, r | 0));

  /** Rareza de una carta de mejora para pl (con su suerte). */
  const roll = (pl, rnd) => G.Rarity.roll(G.Fortune.of(pl), rnd);

  /** Se la queda el ataque (lo que sube ya lo ha hecho G.Moves.levelUp(m, r)): cuenta las cartas de cada rareza. */
  function apply(m, r) {
    r = rOf(r);
    if (!m.rc) m.rc = [0, 0, 0, 0];
    m.rc[r]++;
  }
  /** La rareza más alta que ha cogido (−1: ninguna por encima de común). */
  const best = m => { const c = m && m.rc; if (!c) return -1; for (let i = 3; i > 0; i--) if (c[i]) return i; return -1; };

  const fmt = (t, ...x) => (G.I18n ? G.I18n.f(t, ...x) : t.replace(/\{x\}/g, () => x.shift()));
  const dec = v => (Math.round(v * 100) / 100).toLocaleString(G.I18n ? G.I18n.locale : 'es');
  /**
   * Texto de la rareza de una carta (vacío si es común): «Mejora ×1,3» o, si la mejora no tiene números (num false),
   * «+4 % de daño».
   */
  function text(r, num = true) {
    r = rOf(r);
    if (!r) return '';
    return num ? fmt('Mejora ×{x}', dec(MULT[r])) : fmt('+{x} % de daño', Math.round(NONNUM[r] * 100));
  }
  /** (1.5, pasivas) «Mejora ×1,5» con lo que suma de verdad la carta (recortado al tope de la pasiva). */
  const textMul = x => fmt('Mejora ×{x}', dec(x));
  return { MULT, NONNUM, CAP15, roll, apply, best, text, textMul };
})();
