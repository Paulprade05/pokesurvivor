/* ============ power-budget.js — presupuesto de poder de la 1.0 (bloque A, 24-11-2026) ============
 * Cuánto pueden crecer COMO MUCHO el daño, la defensa y la vida del jugador al final de una partida de 30 min
 * con todo lo nuevo de la 1.0, sobre lo que se tiene hoy (0.10) con el mismo Pokémon y las mismas mejoras.
 * Lo pidió el dueño (idea 2 de la propuesta 1.0). Nota del vault: «Bloque A - Medir».
 *
 * Tres ejes, cada uno un multiplicador sobre hoy:
 *   dmg  daño que haces              def  1 / (daño que recibes)          hp  vida máxima
 * Cada fuente nueva tiene su trozo (SOURCES[x].k) y sus topes; el producto de los trozos no puede pasar de LIMIT.
 * Los enemigos no cambian con el tope de 4 ataques (decisión del dueño): lo que se pierda ahí lo compensan las
 * rarezas y la Sobrefusión, dentro de este presupuesto.
 *
 * Quien haga cada sistema LEE sus topes de aquí (G.PowerBudget.VIT, .CARD, ...) en vez de copiarlos, y
 * tests/power-budget.test.cjs comprueba que nada se pasa (verify).
 *
 * Contrato para los bloques (verify lo mira si existe):
 *   G.Player.OVER_K, OVER_MAX               Sobrefusión (bloque C)
 *   G.CardRarity.EXTRA [4], .CAP, .AREA     rareza en las mejoras de ataque (bloque D)
 *   G.Fortune.MAX                           suerte (bloque D; no se llama «luck»: ya es Puntería)
 *   G.Vitamins.VIT                          vitaminas del templo y de la tienda (bloque E): { id: { stat, step[4], cap } }
 *   G.Companion.SHARE                       trozo del daño del compañero (bloque G)
 *   G.Items.DMG_CAP, CAP                    objetos (ya existen; la tienda de Kecleon y la máquina no los suben)
 *
 * 1.5 (bloque B, 02-12-2026): V15 es el presupuesto de la 1.5 con lo que decidió el dueño («Decisiones del dueño», 1.5;
 * nota del vault «Bloque B - Medir»; docs/1.5-MEDIDA-ANTES.md). El juego lee de V15 sólo lo que ya ha hecho su bloque (F: CARD_*; C: VIT). Cada
 * bloque (C encuentros, F decimales y rareza, G Danza Dragón) toma de aquí sus números al implementarlo y
 * tests/power-budget.test.cjs comprueba que caben (total15 y verify15). Dos clases de límite:
 *   - por fuentes (como la 1.0, sobre la 0.10): lo máximo con todo a la vez, total15() ≤ LIMIT;
 *   - por resultados (OUTCOME), medidos con el bot (tools/curve.cjs) contra la medida «antes» de la 1.5: lo que no puede
 *     cruzar una tanda con todo lo de la 1.5 encendido (primera caída, nivel m29, vida al final, jefes del final…).
 */
G.PowerBudget = (() => {
  /** Lo máximo que puede crecer cada eje sobre hoy, sumando todo lo de la 1.0. */
  // (1.5, bloque U, 08-12-2026) El dueño pidió el doble de tope en las vitaminas («pasa de un 15 % de ataque físico a un 30 %,
  //  con el resto haz lo mismo de forma proporcional»): los límites suben para que quepan (antes ×2 / ×1,25 / ×1,35 / ×1,2).
  const LIMIT = { dmg: 2.25, def: 1.43, hp: 1.5, spd: 1.3 };
  /** Lo que se espera ver en las partidas del bot (mediana del final): si se pasa, hay que mirar. */
  const EXPECT = { dmg: 1.5, def: 1.15, hp: 1.2 };

  // ---- Rareza en las mejoras de ataque (bloque D): un extra de daño por carta, sin saltar niveles ----
  // Común, raro, épico, legendario (los 4 colores de los objetos). Suma por ataque con tope CAP.
  // AREA: el épico y el legendario dan además algo de área, con tope (el anfitrión rechaza áreas > ×1,5: netPass).
  const CARD = { EXTRA: [0, 0.02, 0.04, 0.07], CAP: 0.15, AREA: 0.15, AREA_NET: 1.5 };

  // ---- Vitaminas (templo y tienda, bloque E): cada toma suma step[rareza] hasta cap (tope por vitamina) ----
  // Más PP: +1 a la cantidad de un ataque, sin el tope de Réplica (dueño, 24-11-2026); su tope es el suyo (cap).
  //   Su daño «equivalente» (dmgEq): +1 proyectil en 1 de 4 ataques que lanza ~4 → +6,25 % por toma.
  // (Bloque U, 08-12-2026, dueño) Topes al doble: Más PS 25 → 50 %, el resto 15 → 30 %. Más PP sigue en 2 (+2 proyectiles).
  const VIT = {
    hpup:    { stat: 'hp',     step: [0.03, 0.05, 0.07, 0.10], cap: 0.50 },
    protein: { stat: 'atkP',   step: [0.02, 0.03, 0.04, 0.06], cap: 0.30 },
    calcium: { stat: 'atkS',   step: [0.02, 0.03, 0.04, 0.06], cap: 0.30 },
    iron:    { stat: 'redP',   step: [0.02, 0.03, 0.04, 0.06], cap: 0.30 },
    zinc:    { stat: 'redS',   step: [0.02, 0.03, 0.04, 0.06], cap: 0.30 },
    carbos:  { stat: 'spd',    step: [0.02, 0.03, 0.04, 0.06], cap: 0.30 },
    ppup:    { stat: 'amount', step: [1, 1, 1, 1], cap: 2, dmgEq: 0.0625 }
  };

  // ---- Suerte (bloque D): un solo número para todas las rarezas; al tope, la tabla de jefes y cofres grandes ----
  // No da poder por sí misma: mueve las rarezas, y cada rareza ya tiene su tope (objetos, cartas, vitaminas).
  const FORTUNE = { MAX: 1, TABLE_MAX: [30, 40, 23, 7] };

  // ---- Compañero del huevo (bloque G): un trozo fijo del daño total ----
  // Su objetivo va de SHARE[0] (+1 % por rareza del huevo) a SHARE[1] con su última evolución, y G.Companion.strike recorta
  // cada golpe para que nunca pase de SHARE[1]: ni en los últimos 20 s ni en toda la partida (systems/companion.js).
  const COMPANION = { SHARE: [0.10, 0.15] };

  // ---- Sobrefusión (bloque C): +8 % cada una, hasta 8, también las 3 primeras (dueño, 24-11-2026) ----
  const OVER = { K: 0.08, MAX: 8, TODAY: 0.15 * 3 };

  // ---- Objetos (ya existen): la 1.0 no sube sus topes; la tienda y la máquina de rareza venden dentro de ellos ----
  const ITEMS = { DMG_CAP: 2, CAP: { atk: 0.9, red: 0.35, hp: 0.6, spd: 0.6 }, LEGEND_MAX: 0.07 };

  // ---- 1.5 (bloque B): lo decidido, sólo datos (ver cabecera) ----
  const V15 = (() => {
    const ADD = 0.04;                                   // vitaminas: +4 puntos por toma, topes igual (dueño, §18)
    const VIT15 = {};
    for (const id in VIT) VIT15[id] = id === 'ppup' ? { stat: VIT[id].stat, step: VIT[id].step.slice(), cap: VIT[id].cap, dmgEq: VIT[id].dmgEq }
      : { stat: VIT[id].stat, step: VIT[id].step.map(x => Math.round((x + ADD) * 100) / 100), cap: VIT[id].cap };
    return {
      VIT_ADD: ADD, VIT: VIT15,
      // Más PP: +1 de cantidad, tope 2 tomas; va a un ataque al azar (misma probabilidad) entre los que lanzan varios.
      // (Bloque U, 08-12-2026, dueño: «que solo se pueda aplicar a ataques que le afecten los proyectiles».) Antes salía
      // aunque no sirviera; ahora sólo se ofrece si tienes alguno.
      PPUP: { random: true, noEffectOk: false },
      // Rareza: multiplica lo que sube el nivel (común, raro, épico, legendario); sustituye CARD.EXTRA de la 1.0. Las mejoras que
      // no son números: la rareza da daño (CARD_DMG_NONNUM, el extra de la 1.0). La lee G.CardRarity (bloque F, 03-12-2026).
      // CARD_CAP: lo que puede sumar la rareza a UN ataque. El dueño eligió SIN TOPE (03-12-2026, bloque F): null. Para el máximo
      // se cuenta entonces CARD_REAL, lo que suma en una racha buena con la suerte al tope (el 10 % de ataques más afortunados:
      // ×1,24, medido con tools/balance.cjs --ups-k en el bloque B) y el límite de daño de la 1.5 sube a lo que el dueño aceptó
      // (LIMIT.dmg ×2,15: «sin tope, con suerte alta llega a ×2,1»).
      // Bloque P (07-12-2026, lo pidió el dueño: «una épica sobre una rara o una legendaria sobre las otras no sirve de mucho»):
      // ×1,15 / ×1,3 / ×1,6 → ×1,2 / ×1,5 / ×2 y, sin números, +2 / +4 / +7 % → +3 / +6 / +10 %. CARD_REAL escala con el
      // percentil 90 de lo que suma un ataque de 7 cartas con la suerte al tope (0,257 → 0,400, simulación): 0,24 → 0,37, y el
      // límite de daño de la 1.5 sube de ×2,15 a ×2,4 para que quepa (el dueño lo aceptó el 07-12-2026).
      CARD_MULT: [1, 1.2, 1.5, 2], CARD_DMG_NONNUM: [0, 0.03, 0.06, 0.10], CARD_CAP: null, CARD_REAL: 0.37,
      // (Bloque U) ×2,4 → ×2,7 para que quepan las vitaminas al doble.
      LIMIT: Object.assign({}, LIMIT, { dmg: 2.7 }),
      // Proyectiles con decimales: se lanza la parte entera; el anfitrión acepta cantidades con decimales (netPass).
      DECIMALS: { floor: true },
      // Kecleon: 2 objetos, 2 vitaminas, suerte, maldición; curarte sólo con menos de la mitad de vida; sin huevos;
      // vínculo de fusión con probabilidad 4 % + 26 % × suerte por visita, 900 monedas (+5 %/min). Cuenta dentro del tope de
      // Sobrefusión (OVER.MAX).
      SHOP: { items: 2, vitamins: 2, healBelow: 0.5, egg: false, bond: { p0: 0.04, pLuck: 0.26, price: 900 } },
      // Reto: al azar en cualquier minuto, máximo 3 por partida; premio 1.º 1 objeto (épico 75 % / legendario 25 %), 2.º elegir
      // de 2, 3.º elegir de 3 (objetos que no llevas, épico o legendario con tu suerte). Dentro de los topes de los objetos.
      CHALLENGE: { max: 3, picks: [1, 2, 3], epic1: 0.75 },
      // Trampa del santuario maldito al tope: 10 s encerrado, 100 + 10 monedas por minuto (× el extra de monedas de la maldición).
      TRAP: { secs: 10, coins: 100, perMin: 10 },
      // Danza Dragón: pilas de ataque 3 → 5, velocidad 2 → 4; evolucionada 6 / 5 y 5 pilas de Defensa, Def. Esp. o At. Esp.
      DRAGON_DANCE: { atk: [3, 5], spd: [2, 4], evo: { atk: 6, spd: 5, other: 5 } },
      /**
       * Límites de resultado: medianas de una tanda del bot con mejoras al máximo (12+ partidas) contra la medida «antes»
       * (docs/1.5-MEDIDA-ANTES.md), con todo lo de la 1.5 encendido. Cociente después / antes. min: no puede bajar de eso.
       */
      OUTCOME: {
        dealt:     { max: 1.5 },     // daño total de la partida
        atkEnd:    { max: 1.35 },    // multiplicador de ataque (pw) al minuto 29
        hpEnd:     { max: 1.15 },    // vida máxima al minuto 29
        lvl29:     { max: 1.15 },    // nivel al minuto 29
        first:     { max: 2.0 },     // primera caída (más tarde es más fácil; el dueño quiere ≥ 15 min, sin pasarse)
        bossLate:  { min: 0.67 },    // segundos para tumbar a los jefes del final (24-27): como mucho 1,5 veces más rápido
        arena:     { min: 0.67 },    // segundos en la arena de la grieta (legendarios)
        q29:       { max: 1.3 },     // cantidad de proyectiles al minuto 29 (FPS en móvil)
        purse:     { max: 1.35 }     // bolsa (monedas) al final
      },
      /** Reparto entre bloques del límite de daño total (producto ≤ OUTCOME.dealt.max). */
      SHARE: { C: 1.15, F: 1.25, G: 1 }
    };
  })();

  const vitMax = id => VIT[id].cap;
  /** Trozo de cada fuente en cada eje (1 = no cambia ese eje). */
  const SOURCES = {
    cardRarity: { name: 'Rareza en mejoras de ataque', block: 'D', k: { dmg: 1 + CARD.CAP } },
    vitamins:   { name: 'Vitaminas (Proteína/Calcio, Hierro/Zinc, Más PS, Carburante)', block: 'E',
                  k: { dmg: 1 + Math.max(vitMax('protein'), vitMax('calcium')), def: 1 / (1 - Math.max(vitMax('iron'), vitMax('zinc'))),
                       hp: 1 + vitMax('hpup'), spd: 1 + vitMax('carbos') } },
    ppup:       { name: 'Más PP (sin el tope de Réplica)', block: 'E', k: { dmg: 1 + VIT.ppup.cap * VIT.ppup.dmgEq } },
    fortune:    { name: 'Suerte', block: 'D', k: {} },
    shop:       { name: 'Tienda de Kecleon', block: 'E', k: {} },
    companion:  { name: 'Compañero del huevo', block: 'G', k: { dmg: 1 / (1 - COMPANION.SHARE[1]) } },
    overfusion: { name: 'Sobrefusión (+8 % ×8)', block: 'C', k: { dmg: (1 + OVER.K * OVER.MAX) / (1 + OVER.TODAY) } },
    fourMoves:  { name: 'Tope de 4 ataques', block: 'C', k: {} }
  };

  /** Producto de los trozos en cada eje: lo máximo que puede crecer con todo. */
  function total() {
    const t = { dmg: 1, def: 1, hp: 1, spd: 1 };
    for (const id in SOURCES) for (const ax in SOURCES[id].k) t[ax] *= SOURCES[id].k[ax];
    return t;
  }

  const r3 = x => Math.round(x * 1000) / 1000;
  /**
   * Lo que se pasa del presupuesto, en el presupuesto mismo y en lo que el juego tenga cargado (g = G).
   * Devuelve una lista de textos; vacía si todo cabe.
   */
  function verify(g) {
    const bad = [], t = total();
    for (const ax in LIMIT) if (t[ax] > LIMIT[ax] + 1e-9) bad.push(`total ${ax} ×${r3(t[ax])} > ×${LIMIT[ax]}`);
    for (const id in VIT) { const v = VIT[id]; if (v.step.some(s => s > v.cap)) bad.push(`vitamina ${id}: una toma pasa de su tope`); }
    if (!g) return bad;
    const P = g.Player;
    if (P && P.OVER_K != null && P.OVER_K * P.OVER_MAX > OVER.K * OVER.MAX + 1e-9) bad.push(`Sobrefusión ${r3(P.OVER_K * P.OVER_MAX)} > ${r3(OVER.K * OVER.MAX)}`);
    const I = g.Items;
    if (I) {
      if (I.DMG_CAP > ITEMS.DMG_CAP) bad.push(`objetos DMG_CAP ${I.DMG_CAP} > ${ITEMS.DMG_CAP}`);
      for (const k in ITEMS.CAP) if (I.CAP && I.CAP[k] > ITEMS.CAP[k]) bad.push(`objetos CAP.${k} ${I.CAP[k]} > ${ITEMS.CAP[k]}`);
    }
    const C = g.CardRarity;
    if (C) {
      if (C.CAP > CARD.CAP) bad.push(`rareza de cartas CAP ${C.CAP} > ${CARD.CAP}`);
      if (C.AREA > CARD.AREA) bad.push(`rareza de cartas AREA ${C.AREA} > ${CARD.AREA}`);
      (C.EXTRA || []).forEach((x, i) => { if (x > CARD.EXTRA[i]) bad.push(`rareza de cartas EXTRA[${i}] ${x} > ${CARD.EXTRA[i]}`); });
    }
    if (g.Fortune && g.Fortune.MAX > FORTUNE.MAX) bad.push(`suerte MAX ${g.Fortune.MAX} > ${FORTUNE.MAX}`);
    if (g.Companion && g.Companion.SHARE != null) {
      const s = [].concat(g.Companion.SHARE);
      if (Math.max(...s) > COMPANION.SHARE[1]) bad.push(`compañero ${Math.max(...s)} > ${COMPANION.SHARE[1]}`);
    }
    // (1.5, bloque C) El juego ya toma las vitaminas de la 1.5 (V15.VIT: +4 puntos por toma, mismos topes).
    const V = g.Vitamins && g.Vitamins.VIT;
    if (V) for (const id in V) {
      const b = V15.VIT[id];
      if (!b) { bad.push(`vitamina ${id} sin presupuesto`); continue; }
      if (V[id].cap > b.cap) bad.push(`vitamina ${id} cap ${V[id].cap} > ${b.cap}`);
      (V[id].step || []).forEach((s, i) => { if (s > b.step[i]) bad.push(`vitamina ${id} step[${i}] ${s} > ${b.step[i]}`); });
    }
    return bad;
  }

  /**
   * (1.5) Lo máximo con todo lo de la 1.5, sobre la 0.10 (como total()): la rareza nueva sustituye a la de la 1.0, con su tope
   * por ataque (CARD_CAP) o, sin tope (decisión del dueño), lo que suma en una racha buena (CARD_REAL). El resto de lo nuevo (vitaminas más grandes, 2.ª vitamina y vínculo de Kecleon, reto con 3 objetos,
   * trampa, Smeargle con fusionados, decimales) va dentro de topes que ya existen: no mueve el máximo, sí lo esperado. Danza
   * Dragón baja (≤ 1).
   */
  function total15() {
    const t = total();
    t.dmg = t.dmg / SOURCES.cardRarity.k.dmg * (1 + (V15.CARD_CAP != null ? V15.CARD_CAP : V15.CARD_REAL));
    return t;
  }
  /** (1.5) Lo que no cabe: el presupuesto 1.5 y, si se le pasa (o), lo que el juego tenga cargado de la 1.5. */
  function verify15(g) {
    const bad = [], t = total15();
    for (const ax in V15.LIMIT) if (t[ax] > V15.LIMIT[ax] + 1e-9) bad.push(`1.5 total ${ax} ×${r3(t[ax])} > ×${V15.LIMIT[ax]}`);
    for (const id in V15.VIT) { const v = V15.VIT[id]; if (v.cap !== VIT[id].cap) bad.push(`1.5 vitamina ${id}: el tope cambia`); if (v.step.some(s => s > v.cap)) bad.push(`1.5 vitamina ${id}: una toma pasa de su tope`); }
    let k = 1; for (const b in V15.SHARE) k *= V15.SHARE[b];
    if (k > V15.OUTCOME.dealt.max + 1e-9) bad.push(`1.5 reparto ×${r3(k)} > ×${V15.OUTCOME.dealt.max}`);
    const C = g && g.CardRarity;
    if (C && C.MULT) C.MULT.forEach((x, i) => { if (x > V15.CARD_MULT[i]) bad.push(`1.5 rareza MULT[${i}] ${x} > ${V15.CARD_MULT[i]}`); });
    if (C && C.CAP15 != null && V15.CARD_CAP != null && C.CAP15 > V15.CARD_CAP) bad.push(`1.5 rareza CAP15 ${C.CAP15} > ${V15.CARD_CAP}`);
    return bad;
  }

  return { LIMIT, EXPECT, CARD, VIT, FORTUNE, COMPANION, OVER, ITEMS, SOURCES, V15, total, verify, total15, verify15 };
})();
