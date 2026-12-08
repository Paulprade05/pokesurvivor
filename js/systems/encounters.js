/* ============ encounters.js — encuentros del mapa (1.0, bloque E, 25-11-2026) ============
 * Lo decidió el dueño (nota del vault «Bloque E - Encuentros», «Decisiones del dueño», 1.0):
 *
 * Ritmo: 1-2 encuentros por tramo de 5 min, COLOCADOS EN EL MUNDO ESPERÁNDOTE: aparecen fuera de la vista y se
 *   encuentran andando. Sin avisos, sin flechas ni marcas en el borde. Sólo al tenerlos al alcance sale
 *   su botón, como el de los cofres (interact.js). Se quedan hasta que los usas (como mucho MAX_ALIVE sin usar: si sobran,
 *   se va el más viejo que no se ve).
 *   (28-11-2026, el dueño: «no me han salido nunca, parece que no existen») Antes salían a 760-1300 px en cualquier
 *   dirección: una persona, que sólo ve su pantalla, casi nunca daba con ellos (el bot sí: los ve a 620 px + su radio).
 *   Ahora salen DELANTE de por donde vas, justo fuera de la vista (spotFor), y si en MOVE_T s nadie los ha tenido en la
 *   pantalla (found) se recolocan otra vez delante (relocate; en grupo, 'enc' 'm'). (1.5, bloque C: ya no; ver abajo.)
 *
 *   shop       Kecleon, tendero ambulante. Gasta LAS MONEDAS QUE TE LLEVARÍAS A LA CUENTA (purse: tiempo, derrotados,
 *              jefes y recogidas, con tu Fortuna, menos lo gastado: endRun lo descuenta). Vende un objeto con rareza,
 *              curarte, una vitamina, suerte, un huevo (bloque G) y maldición (bloque F).
 *              No vende cambiar cartas. Una visita por Kecleon: al irte, se va.
 *   temple     Templo de vitaminas: quedarte en su círculo lo carga (salir lo vuelve a 0) mientras salen oleadas de enemigos
 *              que te presionan; lleno, eliges 1 de 3 vitaminas con rareza (G.Vitamins) y te da suerte. Una vez por jugador.
 *   smeargle   Smeargle: olvidas un ataque SUELTO (no fusionado; 1.5: también fusionados). El olvidado puede volver a salir en las cartas.
 *   challenge  Santuario de reto: lo activas y salen enemigos de élite CHALLENGE_T s. Si aguantas en su círculo, objeto
 *              épico (70 %) o legendario (30 %) y suerte (1.5: 1, 2 o 3 para elegir). Si te alejas más de AWAY_T s seguidos o caes, nada.
 *   machine    Porygon: sube un escalón la rareza de uno de tus objetos (conserva su evolución). Una vez por máquina.
 *   egg        Chansey (bloque G, systems/companion.js): una vez por partida, en el 2.º tramo después de la grieta; te da un
 *              huevo (eliges si te lo quedas). Kecleon también los vende. Una visita: al irte, se va.
 *   curse      Santuario maldito (bloque F, systems/curse.js): lo tocas (dentro de su círculo) y eliges si aceptas un nivel más de maldición (enemigos
 *              más duros el resto de la partida, a cambio de experiencia, monedas y suerte). Uno por tramo desde el minuto 5 (1.5: 7 al azar).
 *              Si dices que no, se apaga para ti. En grupo, la maldición es del grupo (la sube el anfitrión).
 *
 * Precios (dueño, 25-11-2026, «medios»): curar 80, vitamina 200, objeto 300, suerte 250, +5 % por minuto de partida,
 *   ×1,3 / ×1,7 / ×2,2 si es raro / épico / legendario y +25 % cada vez que compras lo mismo. Máquina: a raro 400, a épico
 *   800, a legendario 1.200 (+5 %/min). Suerte (dueño, «media»): templo +5 %, Kecleon +10 % (hasta 2 por tienda), reto +15 %.
 *
 * (Templos 3D, 27-11-2026, el dueño: «los templos y santuarios quiero que sean en 3d y abarquen una zona más grande para
 *  tener que quedarme en ellos o interactuar con ellos»; lo eligió entre propuestas) Templo, santuario de reto y santuario
 *  maldito tienen una zona grande (ZONE_R, media pantalla) marcada en el suelo y con piedras de runa en el borde. Templo:
 *  quedarse TEMPLE_T s; si sales, vuelve a empezar; mientras, oleadas (TEMPLE_WAVE). Reto y maldito: su botón sale en
 *  cualquier sitio de la zona (interact.js). Se ven en 3D en PC (world/props3d.js, ultra3d.js) y en pixel art grande con
 *  volumen en móvil (tools/pxl/encuentros.px.js, maldicion.px.js).
 *
 * (1.5, bloque D, 02-12-2026; el dueño juega en Ultra y le costaba distinguir a los Pokémon con los que se puede hablar; decidió
 *  la Propuesta 1.5 §1 tal cual, más Porygon) Cada Pokémon de encuentro lleva su decoración (sólo dibujo, no choca): Chansey,
 *  nidos de huevos alrededor; Kecleon, su carro de madera con toldo y cajas; Smeargle, el suelo pintado y el rastro de su cola;
 *  Porygon, su terminal (pixel art con pxl, tools/pxl/marcas.px.js; en PC, 3D en world/props3d.js). Y la MARCA AL VERLOS: mientras
 *  está en tu pantalla, un aro suave en el suelo de su color y, encima, un bocadillo con su icono y una palabra (hud.js
 *  drawMarks; se va al usarlo). Sin flechas: hay que encontrarlos. Para verlos de lejos, todos los encuentros sin usar (también
 *  templos y santuarios) levantan una columna de luz sutil de su color (column): asoma desde fuera de la pantalla por abajo.
 *
 * (1.5, bloque C, 03-12-2026; el dueño: «quiero que todos los encuentros, templos, santuarios, retos pokemons de evento como
 *  porygon kekleon y mas sean aleatorios en el mapa para que yo tenga que buscarlos pero que sea facil de encontrar»; eligió
 *  «zona fija del inicio») Ya no salen delante ni se recolocan: cada uno, en CUALQUIER MINUTO (makePlan: momentos al azar
 *  repartidos por la partida) y en un sitio al azar de un círculo de MAP_R alrededor de donde empezó la partida (home), fuera de
 *  la vista de todos. Se quedan ahí: hay que dar vueltas. Las columnas de luz y la marca del bloque D los hacen fáciles de ver.
 *  Por partida: templos 3, Kecleon 3, santuarios malditos 7 (el dueño: «más, pero sin pasarse»; bloque L, con el mapa de
 *  250 × 250: 5, 5 y 10), Chansey 1, Smeargle y Porygon
 *  a veces (RARE). El reto no va en el plan: sale al azar en cualquier minuto (más con suerte), como mucho 3 (CH).
 *  Además (Propuesta 1.5 §2-§6):
 *   - Reto más difícil según el minuto (élites con más vida, oleadas mayores con sitio guardado, campeón desde el 15) y premio
 *     según cuál sea: el 1.º, 1 objeto (épico 75 % / legendario 25 %); el 2.º, elegir entre 2; el 3.º, entre 3 (que no lleves).
 *   - Santuario maldito con la maldición al tope: la «Ofrenda» (trampa): 10 s encerrado en su zona con oleadas; si aguantas,
 *     100 + 10 monedas por minuto (× el extra de monedas de la maldición). Uno por santuario.
 *   - Kecleon: 2 objetos, 2 vitaminas, suerte y maldición, sin huevos; curarte sólo con menos de la mitad de vida; a veces
 *     (4 % + 26 % × suerte) un vínculo de fusión por 900.
 *   - Smeargle: también ataques fusionados (sale de su grupo; el vínculo no se devuelve; el 2.º hueco de objeto se queda).
 *   - Vitaminas +4 puntos por toma (G.PowerBudget.V15.VIT, topes igual); Más PP sale aunque no sirva y va a un ataque al azar.
 *
 * (1.5, bloque N, 07-12-2026; el dueño: «no quiero que nada tenga un tiempo minimo de salida salvo los jefes o las grietas el
 *  resto quiero que tenga una posicion fija y yo los tenga que encontrar por el mapa») Ya no hay plan por minutos ni reto al
 *  azar: al empezar la partida (primer update), layout() los coloca TODOS en sitios fijos que salen de la semilla del mundo
 *  (G.World.seed): en grupo, cada ordenador saca lo mismo sin esperar a la red (y el anfitrión, además, los dice con 'enc' 'a').
 *  Repartidos por el mapa (una rejilla de GRID × GRID trozos: cada lugar en un trozo distinto mientras queden), a SEP como
 *  poco entre ellos, fuera de paredes y agua y a HOME_MIN del inicio. Existen y se usan desde el minuto 0; no vuelven a salir.
 *  Cuántos (COUNT; lo de una partida larga con el mapa de 250 × 250): templos 5, Kecleon 5, malditos 10, retos 3, Chansey,
 *  Smeargle y Porygon 1. Además, los sitios del Pokémon perdido y de los Pokémon con monedas (SPOTS, los usa events.js).
 *  El reto: su número (1.º, 2.º, 3.º: su premio) es el orden en que los empiezas.
 *
 * Cooperativo: el anfitrión los coloca y avisa ('enc', 'a': el invitado los pone en el mismo sitio). Lo demás es de cada
 *   uno (cada ordenador lo suyo, nada por la red): tu bolsa, tu templo, tu Smeargle, tu máquina. El reto es compartido: lo
 *   lleva el anfitrión (salen sus enemigos), y al acabar cada uno cobra si estaba en el círculo. Las oleadas del templo
 *   también las crea el anfitrión (el invitado que lo carga se las pide: 'enc', 'tw').
 *
 * El bot de tools/curve.cjs los juega por su contrato: tipos en G.World.specialsNear, used/done, p.r y p.charge del
 *   templo, y la pantalla #scr-encounter (ui/encounter-ui.js) con sus cartas data-kind / data-id / data-r / data-price.
 * Registro: G.Reg.v1.encounter (al verlo), .buy, .vitamin; la suerte, G.Fortune.add.
 */
G.Vitamins = (() => {
  // (1.5, bloque C) Las tomas de la 1.5: +4 puntos (6/7/8/10 %, Más PS 7/9/11/14 %). Topes al doble desde el bloque U
  // (Más PS 50 %, el resto 30 %, Más PP 2).
  const B = G.PowerBudget.V15.VIT;
  /** Lo que suma cada toma según su rareza y el tope de cada vitamina (del presupuesto de poder). */
  const VIT = {};
  for (const id in B) VIT[id] = { stat: B[id].stat, step: B[id].step.slice(), cap: B[id].cap };
  const NAME = { hpup: 'Más PS', protein: 'Proteína', calcium: 'Calcio', iron: 'Hierro', zinc: 'Zinc', carbos: 'Carburante', ppup: 'Más PP' };
  const IDS = Object.keys(VIT);
  const r3 = v => Math.round(v * 1000) / 1000;
  const taken = (pl, id) => (pl && pl.vit && pl.vit[id]) || 0;
  const left = (pl, id) => Math.max(0, r3(VIT[id].cap - taken(pl, id)));
  /** Lo que sumaría una toma de rareza r (ya con el tope). */
  // (Bloque U) Más PP no suma nada si no tienes ningún ataque que lance varios.
  const gain = (pl, id, r) => id === 'ppup' && !ppMoves(pl).length ? 0 : Math.min(left(pl, id), VIT[id].step[Math.max(0, Math.min(3, r | 0))]);
  const full = pl => IDS.every(id => left(pl, id) <= 1e-9);

  /** ¿Le sirve Más PP a ese ataque (lanza varios)? */
  const ppUseful = m => !!m && typeof m.count === 'number' && G.Moves.passiveKeys(m.kind, 'amt').includes('count');
  /** Tus ataques a los que les sirve Más PP. */
  const ppMoves = pl => pl && pl.moves ? pl.moves.filter(m => !G.Moves.nonAttacking(m.kind) && ppUseful(m)) : [];
  /**
   * Más PP (bloque U, 08-12-2026; el dueño: «que solo se pueda aplicar a ataques que le afecten los proyectiles pero que sea
   * aleatorio entre esos»): uno al azar, con la misma probabilidad, entre tus ataques que lanzan varios. Sin ninguno, null
   * (y no se ofrece). Antes (bloque C) iba a cualquiera y podía no hacer nada.
   */
  const ppTarget = (pl, rnd = Math.random) => {
    const a = ppMoves(pl);
    return a.length ? a[Math.floor(rnd() * a.length) % a.length] : null;
  };

  const fmt = (t, ...x) => G.I18n.f(t, ...x);
  const pc = v => Math.round(v * 100);
  /** Qué hace (con lo que sumaría de verdad). */
  function desc(pl, id, r, m) {
    const g = gain(pl, id, r);
    if (id === 'ppup') return m ? fmt('+1 de cantidad a {x}', G.T(m.name)) : G.T('+1 proyectil a uno de tus ataques que lanzan varios, al azar');
    if (g <= 0) return G.T('Ya la tienes al tope');
    switch (id) {
      case 'hpup': return fmt('+{x} % de vida máxima', pc(g));
      case 'protein': return fmt('+{x} % de daño de tus ataques físicos', pc(g));
      case 'calcium': return fmt('+{x} % de daño de tus ataques especiales', pc(g));
      case 'iron': return fmt('−{x} % de daño de los golpes físicos', pc(g));
      case 'zinc': return fmt('−{x} % de daño de los golpes especiales', pc(g));
      case 'carbos': return fmt('+{x} % de velocidad', pc(g));
    }
    return '';
  }
  /** Lo que llevas y su tope: «8 / 15 %», «1 / 2». */
  const progress = (pl, id) => id === 'ppup' ? taken(pl, id) + ' / ' + VIT[id].cap : pc(taken(pl, id)) + ' / ' + pc(VIT[id].cap) + ' %';

  /** Te tomas una vitamina. Devuelve lo sumado (0 si ya estaba al tope). */
  function apply(pl, id, r, m) {
    const g = gain(pl, id, r);
    if (!(g > 0)) return 0;
    pl.vit = pl.vit || {};
    const before = taken(pl, id);
    pl.vit[id] = r3(before + g);
    if (id === 'hpup') {
      // Vida ×(1 + lo sumado) sobre la que tendrías sin Más PS (a la vez que la cura de lo ganado).
      const add = Math.round(pl.maxHp * ((1 + pl.vit.hpup) / (1 + before) - 1));
      if (add > 0) pl.addMaxHp(add);
    } else if (id === 'ppup') {
      // (Bloque U) Sólo a un ataque que lance varios; si el elegido ya no sirve (lo olvidaste), otro al azar de los que sí.
      if (!ppUseful(m) || !(pl.moves || []).includes(m)) m = ppTarget(pl);
      const live = G.Game && pl === G.Game.player && G.Spawner;
      if (ppUseful(m)) {
        m.pp = (m.pp | 0) + 1;
        G.Moves.rebake(m, pl.pass);
        if (live) G.Spawner.say(fmt('Más PP: +1 de cantidad a {x}', G.T(m.name)), 2.6, true);
      } else if (live) G.Spawner.say(m ? fmt('Más PP: {x} no lanza varios, no hace nada', G.T(m.name)) : G.T('Más PP: no hace nada'), 2.6, true);
    }
    if (G.Reg && G.Reg.v1 && G.Game && pl === G.Game.player) G.Reg.v1.vitamin(id, r, g);
    return g;
  }

  /**
   * n vitaminas para elegir, distintas y sin las que están al tope, con su rareza (con tu suerte). Sobre todo las que te
   * sirven: Proteína si tus ataques son físicos, Calcio si son especiales. [{ id, r, m (Más PP: su ataque) }]
   */
  function offer(pl, n = 3, rnd = Math.random) {
    const atks = (pl.moves || []).filter(m => !G.Moves.nonAttacking(m.kind));
    const phys = atks.length ? atks.filter(m => m.cat === 'physical').length / atks.length : 0.5;
    const W = { hpup: 1.5, protein: 0.4 + 2 * phys, calcium: 0.4 + 2 * (1 - phys), iron: 1, zinc: 1, carbos: 0.8, ppup: 1.4 };
    // (Bloque U) Más PP sólo si tienes algún ataque que lance varios; a cuál va se sortea al tomarla (apply).
    const pool = IDS.filter(id => left(pl, id) > 1e-9 && (id !== 'ppup' || ppMoves(pl).length > 0));
    const out = [];
    while (out.length < n && pool.length) {
      const tot = pool.reduce((a, id) => a + W[id], 0);
      let u = rnd() * tot, i = 0;
      for (; i < pool.length - 1; i++) { u -= W[pool[i]]; if (u <= 0) break; }
      const id = pool.splice(i, 1)[0];
      out.push({ id, r: G.Rarity.roll(G.Fortune.of(pl), rnd), m: null });
    }
    return out;
  }

  // ---- lo que usan player.js (daño, golpes recibidos y velocidad) ----
  /** Daño de un ataque de ese lado (Proteína / Calcio). */
  const atkK = (pl, cat) => { const v = pl && pl.vit; return v ? 1 + ((cat === 'physical' ? v.protein : cat === 'special' ? v.calcium : 0) || 0) : 1; };
  /** Golpes recibidos de ese lado (Hierro / Zinc). */
  const inK = (pl, cat) => { const v = pl && pl.vit; return v ? 1 - ((cat === 'physical' ? v.iron : cat === 'special' ? v.zinc : 0) || 0) : 1; };
  const spdK = pl => 1 + ((pl && pl.vit && pl.vit.carbos) || 0);

  return { VIT, NAME, IDS, taken, left, gain, full, ppTarget, ppUseful, ppMoves, desc, progress, apply, offer, atkK, inK, spdK };
})();

G.Encounters = (() => {
  /*
   * (1.5, bloque C) Dónde y cuándo. MAP_R: radio del círculo alrededor de donde empezó la partida (home) en el que salen, al
   * azar (unas 5 pantallas de PC de lado a lado: con 2600 una persona que busca sólo encontraba el 61 % en 31 min; con 2000, el
   * 83 %, tests/encuentros-salen.test.cjs). GAP: lo que tienen que quedar fuera de la vista de todos al salir. SEP: entre
   * dos encuentros. MAX_ALIVE: sin usar a la vez (si sobran, se va el más viejo que no se ve).
   * COUNT: cuántos de cada uno por partida y WIN: entre qué segundos (repartidos: uno al azar en cada trozo de la ventana).
   * RARE: Smeargle y Porygon salen o no (como antes, ~0,45 por partida; el dueño no quiso asegurarlos).
   * CH: el reto, cada every s se sortea si sale uno (p por minuto: p0 + pLuck × suerte), como mucho max por partida y uno
   *     esperando a la vez.
   * (1.5, bloque L, 04-12-2026) Con el mapa de 250 × 250 (1,56 veces el de 200 × 200) el bot encontraba casi la mitad
   *  (4,6 → 2,6 por partida); el dueño eligió subir ×1,5 para la misma densidad: templos 3 → 5, Kecleon 3 → 5, malditos
   *  7 → 10 y MAX_ALIVE 10 → 15. Chansey, reto, Smeargle y Porygon, igual.
   */
  /*
   * (1.5, bloque N) Todos fijos desde el minuto 0 (layout). COUNT: los de cada tipo; el reto, 3 (antes, al azar y como mucho 3);
   *  Smeargle y Porygon, 1 (antes salían el 45 % de las partidas). SPOTS: sitios del Pokémon perdido y de los Pokémon con
   *  monedas (events.js; antes, uno cada 4-5 min y 2 por partida). SEP: separación mínima entre dos; HOME_MIN: del inicio;
   *  GRID: trozos por lado de la rejilla con la que se reparten.
   */
  const MAP_R = 2000, SEP = 900, HOME_MIN = 1400, GRID = 6, FOUND_R = 260;   // FOUND_R: un compañero (su pantalla no se sabe)
  const COUNT = { temple: 5, shop: 5, curse: 10, challenge: 3, egg: 1, smeargle: 1, machine: 1 };
  const SPOTS = { lost: 3, thief: 3 };
  const CH = { picks: [1, 2, 3], epic: 0.75 };
  const SEEN_R = 420;                    // a esta distancia cuenta como «encontrado» (registro)
  // (Templos 3D) Zona grande para los tres (antes, templo 88 y reto 170), templo más largo (antes 8 s) y sus oleadas.
  const ZONE_R = 220, TEMPLE_R = ZONE_R, TEMPLE_T = 12, CHALLENGE_R = ZONE_R, CHALLENGE_T = 30, AWAY_T = 6;
  const TEMPLE_WAVE = 3, RING_N = 12;     // cada cuánto sale una oleada mientras cargas; piedras del borde de la zona
  const LUCK = { temple: 0.05, shop: 0.10, challenge: 0.15 }, LUCK_PER_SHOP = 2;
  const PRICE = { heal: 80, vitamin: 200, item: 300, luck: 250, curse: 250, bond: 900 };
  const RAR_K = [1, 1.3, 1.7, 2.2], MIN_K = 0.05, AGAIN_K = 1.25, MACHINE = [0, 400, 800, 1200];
  /*
   * Qué vende Kecleon (1.5, bloque C; dueño, Propuesta 1.5 §2): 2 objetos, 2 vitaminas, suerte y maldición; sin huevos (sólo
   * Chansey). Curarte, sólo si tienes menos de HEAL_BELOW de la vida. El vínculo de fusión, a veces: BOND_P + BOND_LUCK × suerte.
   */
  const CATALOG = [
    { kind: 'item' }, { kind: 'item' }, { kind: 'heal' }, { kind: 'vitamin', n: 2 }, { kind: 'luck' }, { kind: 'curse' }, { kind: 'bond' }
  ];
  const HEAL_BELOW = 0.5, BOND_P = 0.04, BOND_LUCK = 0.26;
  // (1.5) Ofrenda (santuario maldito con la maldición al tope): TRAP_T s encerrado, oleadas cada TRAP_WAVE s, monedas al acabar.
  const TRAP_T = 10, TRAP_WAVE = 2.5, TRAP_COINS = 100, TRAP_PER_MIN = 10;
  /** Los encuentros. dex: el Pokémon que lo lleva (sprite de siempre); art: dibujo hecho con pxl (assets/pxl). */
  const TYPES = {
    shop:      { dex: 352, name: 'Kecleon', act: 'Hablar' },
    temple:    { art: 'temple', name: 'Templo de vitaminas', zone: TEMPLE_R, col: '#ffd23f', stone: 'zst_t' },
    smeargle:  { dex: 235, name: 'Smeargle', act: 'Hablar' },
    challenge: { art: 'shrine', name: 'Santuario de reto', act: 'Retar', zone: CHALLENGE_R, col: '#ff6b6b', stone: 'zst_c' },
    machine:   { dex: 137, name: 'Porygon', act: 'Hablar' },
    curse:     { art: 'curse', name: 'Santuario maldito', act: 'Tocar', zone: ZONE_R, col: '#b56cff', stone: 'zst_k' },   // bloque F (systems/curse.js)
    egg:       { dex: 113, name: 'Chansey', act: 'Hablar' }      // bloque G
  };
  /*
   * (1.5, bloque D) Marca y decoración de los Pokémon: color (el mismo en el aro, el bocadillo y la columna), palabra e icono del
   * bocadillo (los de su pantalla, encounter-ui.js), radio y centro del aro (dx: el carro y el terminal van a un lado).
   */
  const MARK = {
    shop:     { col: '#ffc23a', word: 'Tienda', ico: 'shop', R: 96, dx: 44 },
    egg:      { col: '#ff8ab4', word: 'Huevo', ico: 'egg', R: 92, dx: 0 },
    smeargle: { col: '#3ad8c8', word: 'Pintor', ico: 'book', R: 84, dx: 0 },
    machine:  { col: '#6ab4ff', word: 'Mejora', ico: 'up', R: 64, dx: 20 }
  };
  const authority = () => !G.Coop.active || G.Coop.isHost;
  const now = () => (G.Game.st ? G.Game.st.time || 0 : 0);
  const minute = () => now() / 60;

  let list = [], nextId = 1, ch = null;              // ch: el reto en marcha { e, t, away, wave }
  let home = null, chN = 0;                           // home: donde empezó la partida; chN: retos empezados (su número)
  let laid = false, spots = [];                       // (bloque N) ya colocados; sitios de events.js: { id, type, x, y, k, used }
  let trap = null;                                    // (1.5) la Ofrenda en marcha (de tu jugador): { e, t, wt, coins }
  let pend = null;                                    // (1.5) premio del reto esperando a que no haya otra pantalla: { e, items }
  const imgs = {};

  function reset() {
    list = []; nextId = 1; ch = null; home = null; chN = 0; trap = null; pend = null; laid = false; spots = [];
    for (const k in TYPES) if (TYPES[k].dex && !TYPES[k].off) G.Sprites.preload([TYPES[k].dex]);
  }

  // ---------------- dónde va cada uno (1.5, bloque N) ----------------
  /** Azar con semilla (mulberry32): lo mismo en cada ordenador con la misma semilla. */
  function seeded(s) {
    let a = s >>> 0;
    return () => { a = (a + 0x6D2B79F5) >>> 0; let t = a; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
  }
  function shuffle(a, rnd) {
    for (let i = a.length - 1; i > 0; i--) { const j = Math.floor(rnd() * (i + 1)); const t = a[i]; a[i] = a[j]; a[j] = t; }
    return a;
  }
  /** ¿Cabe uno de zona `zone` en (x, y)? Dentro del mapa, lejos del inicio, sin pared ni agua y lejos de los ya puestos. */
  function fits(x, y, zone, put, B) {
    const m = EDGE + zone, cx = (B.x0 + B.x1) / 2, cy = (B.y0 + B.y1) / 2;
    if (x < B.x0 + m || x > B.x1 - m || y < B.y0 + m || y > B.y1 - m) return false;
    if (G.U.dist2(x, y, cx, cy) < (HOME_MIN + zone) ** 2) return false;
    if (put.some(p => G.U.dist2(p.x, p.y, x, y) < Math.max(SEP, p.zone + zone + 200) ** 2)) return false;
    if (!G.World.isFree(x, y, 40) || !G.World.isFree(x + 30, y, 20) || !G.World.isFree(x - 30, y, 20)) return false;
    if (G.World.isLiquid && G.World.isLiquid(x, y)) return false;
    return !zone || zoneOk(x, y, zone);
  }
  /**
   * (1.5, bloque N) Coloca todo lo fijo de la partida con la semilla del mundo: [{ type, x, y, zone, k }] (k: un número al azar
   * de la semilla para lo que lo necesite, como qué Pokémon es el perdido). El mapa se parte en GRID × GRID trozos barajados y
   * cada lugar va a un sitio al azar del siguiente trozo (si no cabe tras unos intentos, prueba el siguiente): así quedan
   * repartidos por todo el mapa y nunca dos juntos. Sin límites (G.World.bounds() null) no hay sitio fijo: [].
   */
  function layoutOf(seed) {
    const B = G.World.bounds ? G.World.bounds() : null;
    if (!B || !(B.x1 > B.x0 && B.y1 > B.y0)) return [];
    const rnd = seeded(((seed | 0) * 2654435761 + 0x5eed) | 0);
    const want = [];
    for (const t in COUNT) for (let i = 0; i < COUNT[t]; i++) want.push(t);
    for (const t in SPOTS) for (let i = 0; i < SPOTS[t]; i++) want.push(t);
    shuffle(want, rnd);
    const cells = [], cw = (B.x1 - B.x0) / GRID, chh = (B.y1 - B.y0) / GRID;
    for (let j = 0; j < GRID; j++) for (let i = 0; i < GRID; i++) cells.push([i, j]);
    shuffle(cells, rnd);
    const put = [];
    for (const type of want) {
      const zone = (TYPES[type] && TYPES[type].zone) || 0;
      let at = null;
      for (let c = 0; c < cells.length && !at; c++) {
        const cell = cells.shift();
        cells.push(cell);                                 // (el trozo usado o sin sitio, al final de la cola)
        for (let a = 0; a < 20 && !at; a++) {
          const x = Math.round(B.x0 + (cell[0] + rnd()) * cw), y = Math.round(B.y0 + (cell[1] + rnd()) * chh);
          if (fits(x, y, zone, put, B)) at = { type, x, y, zone, k: rnd() };
        }
      }
      if (at) put.push(at);
    }
    return put;
  }
  /** Al empezar: los encuentros, a la lista (ids 1, 2, 3… en el mismo orden en todos); los sitios de events.js, a spots. */
  function layout() {
    laid = true;
    let id = 1;
    for (const p of layoutOf(G.World.seed)) {
      if (!TYPES[p.type]) { spots.push({ id: spots.length + 1, type: p.type, x: p.x, y: p.y, k: p.k, used: false }); continue; }
      const e = list.find(o => o.id === id) || make({ id, type: p.type, x: p.x, y: p.y });
      id++;
      if (G.Coop.isHost) G.Coop.broadcast(['enc', 'a', e.id, e.type, e.x, e.y, 0]);
    }
    nextId = Math.max(nextId, id);
  }

  // ---------------- colocarlos ----------------
  /*
   * (1.5, bloque C) La zona donde salen los encuentros. Si el mundo tiene límites (mapa finito: G.World.bounds() devuelve
   * { x0, y0, x1, y1 } en unidades de mundo), por todo el mapa, dejando un margen (EDGE + su zona) para que no caigan en el borde.
   * Si no los tiene (mundo infinito, o bounds() devuelve null), el círculo de MAP_R alrededor de donde empezó la partida (home).
   * Es lo único que hay que tocar para cambiar dónde salen: randomPoint.
   */
  const EDGE = 200;
  function area(who) {
    const b = G.World.bounds ? G.World.bounds() : null;
    if (b && b.x1 > b.x0 && b.y1 > b.y0) return b;
    const c = home || (who && who[0]) || { x: 0, y: 0 };
    return { cx: c.x, cy: c.y, r: MAP_R };
  }
  /** Un punto al azar repartido por igual en toda la zona (sin mirar paredes ni jugadores: eso lo hace spotFor). [x, y] */
  function randomPoint(rnd = Math.random, zone = 0, who = null) {
    const A = area(who);
    if (A.r) {
      const a = rnd() * 6.2832, d = A.r * Math.sqrt(rnd());
      return [Math.round(A.cx + Math.cos(a) * d), Math.round(A.cy + Math.sin(a) * d)];
    }
    const m = Math.min(EDGE + zone, (A.x1 - A.x0) / 2 - 1, (A.y1 - A.y0) / 2 - 1);
    return [Math.round(A.x0 + m + rnd() * (A.x1 - A.x0 - 2 * m)), Math.round(A.y0 + m + rnd() * (A.y1 - A.y0 - 2 * m))];
  }

  /** (Templos 3D) Con zona: casi toda por donde se puede andar (6 de 8 puntos a 0,6 del radio, sin pared ni agua). */
  function zoneOk(x, y, R) {
    let ok = 0;
    for (let i = 0; i < 8; i++) {
      const a = i / 8 * 6.2832, px = x + Math.cos(a) * R * 0.6, py = y + Math.sin(a) * R * 0.6;
      if (G.World.isFree(px, py, 16) && !(G.World.isLiquid && G.World.isLiquid(px, py))) ok++;
    }
    return ok >= 6;
  }

  /** (Templos 3D) Las piedras del borde de la zona (sólo dibujo): RING_N, sin las que caen en pared o agua. */
  function ringOf(e) {
    const out = [], W = G.World, R = e.zone;
    for (let i = 0; i < RING_N; i++) {
      const j = ((e.x * 7 + e.y * 13 + i * 31) % 17 + 17) % 17 / 17 - 0.5;
      const a = (i + j * 0.3) / RING_N * 6.2832, x = Math.round(e.x + Math.cos(a) * R), y = Math.round(e.y + Math.sin(a) * R);
      if (W && W.isFree && (!W.isFree(x, y, 10) || (W.isLiquid && W.isLiquid(x, y)))) continue;
      out.push({ x, y, i });
    }
    return out;
  }

  /**
   * (1.5, bloque D) La decoración de un Pokémon de encuentro: [{ x, y, i, art, k3 (modelo 3D o null), flat (del suelo) }], sin las
   * piezas que caen en pared o agua. Siempre la misma para el mismo sitio (en grupo, todos la ven igual sin mandar nada).
   */
  function decorOf(e) {
    const out = [], W = G.World;
    const ok = (x, y) => !(W && W.isFree && (!W.isFree(x, y, 10) || (W.isLiquid && W.isLiquid(x, y))));
    const h = i => ((e.x * 7 + e.y * 13 + i * 31) % 17 + 17) % 17 / 17;          // 0..1, fijo por sitio
    const put = (dx, dy, art, k3, flat) => {
      const x = Math.round(e.x + dx), y = Math.round(e.y + dy);
      if (ok(x, y)) out.push({ x, y, i: out.length, art, k3, flat: !!flat });
    };
    switch (e.type) {
      case 'egg':        // 4 nidos alrededor (más anchos que hondos: se ve el suelo así)
        for (let i = 0; i < 4; i++) { const a = (i + 0.15 + h(i) * 0.4) / 4 * 6.2832, d = 62 + h(i + 4) * 14; put(Math.cos(a) * d, Math.sin(a) * d * 0.62, 'nest', 'nest'); }
        break;
      case 'shop': put(48, -10, 'cart', 'cart'); break;              // el carro detrás y a la derecha: Kecleon, delante
      case 'machine': put(36, -6, 'terminal', 'terminal'); break;
      case 'smeargle':   // pintura alrededor y un rastro detrás (su cola)
        for (let i = 0; i < 5; i++) { const a = (i + h(i) * 0.6) / 5 * 6.2832, d = 34 + h(i + 5) * 30; put(Math.cos(a) * d, Math.sin(a) * d * 0.6 + 6, 'paint' + (i % 4), null, true); }
        for (let i = 0; i < 3; i++) put(-58 - i * 26, 14 + i * 9 - h(i + 9) * 8, 'paint' + ((i + 1) % 4), null, true);
        break;
    }
    return out;
  }

  function make(o) {
    const T = TYPES[o.type];
    const e = Object.assign({ id: nextId++, r: 18, used: false, done: false, charge: 0, seen: false, fade: 0, t0: now() }, o);
    e.enc = true;
    // (El bot lee p.r como el radio del círculo; interact.js saca el botón de reto y maldito en toda la zona.)
    if (T.zone) { e.zone = T.zone; e.r = T.zone; e.ring = ringOf(e); e.wt = 0; }
    if (T.dex) { e.dex = T.dex; e.anim = new G.Sprites.Animator(T.dex, 1); e.anim.dir = 0; e.decor = decorOf(e); }
    list.push(e);
    // (1.5, bloque N) Ya no se quita ninguno por haber muchos: son los fijos de la partida.
    return e;
  }

  function moveTo(e, x, y) { e.x = x; e.y = y; if (e.zone) e.ring = ringOf(e); if (e.decor) e.decor = decorOf(e); }

  function onScreen(e) {
    const p = G.Camera.toScreen(e.x, e.y), w = innerWidth, h = innerHeight;
    return p.x > -60 && p.x < w + 60 && p.y > -80 && p.y < h + 60;
  }

  // ---------------- cada fotograma ----------------
  function update(dt, pl) {
    if (!pl) return;
    if (!home) home = { x: pl.x, y: pl.y };              // (1.5) donde empieza la partida
    if (!laid && G.World && G.World.isFree) layout();     // (1.5, bloque N) todos, fijos, al empezar (también el invitado)
    if (authority() && !G.Rift.inArena && !G.Rift.rift && !(G.Judgment && G.Judgment.active)) {
      let who = G.Game.everyone().filter(p => !p.dead);
      if (!who.length) who = [pl];
      // (28-11-2026) Encontrado: lo has tenido en la pantalla (de su zona, la mitad) o un compañero lo ha tenido cerca.
      for (const e of list) {
        const z = (e.zone || 0) * 0.5, R = FOUND_R + z;
        if (!e.found && ((G.Camera.sees && G.Camera.sees(e.x, e.y, z)) || who.some(p => p !== pl && G.U.dist2(p.x, p.y, e.x, e.y) < R * R))) e.found = true;
      }
    }
    if (trap) trapTick(dt, pl);
    if (pend && free()) { const p = pend; pend = null; open(p.e, { kind: 'reward', items: p.items }); }
    for (const e of list) {
      if (e.anim) { e.anim.update(dt); e.anim.loop('Idle'); }
      // (1.5, bloque C) Al tope de maldición ya no se apagan: su pantalla trae la Ofrenda (trampa).
      if (e.done || e.used) { e.fade = Math.min(1, e.fade + dt); continue; }
      const d2 = G.U.dist2(pl.x, pl.y, e.x, e.y);
      if (!e.seen && d2 < SEEN_R * SEEN_R) { e.seen = true; G.Reg.v1.encounter(e.type); }
      if (e.dex && d2 < 200 * 200) e.anim.dir = G.Sprites.dirFromAngle(Math.atan2(pl.y - e.y, pl.x - e.x));
      if (e.type === 'temple') temple(dt, pl, e, d2);
    }
    // Los que ya se han ido (Kecleon, Smeargle, Porygon) desaparecen; templo y santuario se quedan apagados.
    list = list.filter(e => !(e.fade >= 1 && e.dex));
    if (ch) challengeTick(dt);
  }
  /** Ninguna otra pantalla de elección abierta (para abrir el premio del reto). */
  const free = () => !['scr-bond', 'scr-pause', 'scr-item', 'scr-levelup', 'scr-encounter'].some(id => G.UI.isOpen(id)) &&
    !(G.EvoUI && G.EvoUI.isOpen()) && !(G.Game.player && G.Game.player.dead);

  // ---------------- Ofrenda (santuario maldito al tope; 1.5, bloque C) ----------------
  /** Monedas de la Ofrenda ahora (sin el extra de la maldición: lo pone la bolsa, pl.coinMul). */
  const trapCoins = () => Math.round(TRAP_COINS + TRAP_PER_MIN * minute());
  /** Aceptas la Ofrenda de ese santuario: TRAP_T s encerrado en su zona (sólo tu jugador; las oleadas las crea quien manda). */
  function startTrap(e) {
    if (trap || e.used) return false;
    e.used = true;
    trap = { e, t: 0, wt: 0, coins: trapCoins() };            // (lo que dice su carta)
    G.Spawner.say(G.I18n.f('¡Ofrenda! Aguanta {x} s encerrado', TRAP_T), 3, true, { col: G.Curse.COL });
    G.Audio.sfx('boss');
    if (G.Reg && G.Reg.ev) G.Reg.ev('ofrenda', 0);
    return true;
  }
  function trapTick(dt, pl) {
    const e = trap.e;
    if (pl.dead) {
      trap = null;
      G.Spawner.say(G.T('Ofrenda fallida'), 2.6, true);
      return;
    }
    trap.t += dt;
    // La pared: no te deja salir de la zona (el borde de las piedras).
    const R = e.zone - 18, dx = pl.x - e.x, dy = pl.y - e.y, d = Math.hypot(dx, dy);
    if (d > R) { pl.x = e.x + dx / d * R; pl.y = e.y + dy / d * R; }
    if ((trap.wt -= dt) <= 0 && trap.t < TRAP_T) { trap.wt = TRAP_WAVE; zoneWave(e, true); }
    if (trap.t < TRAP_T) return;
    const c = trap.coins;
    trap = null;
    pl.bonusCoins = (pl.bonusCoins || 0) + c;
    G.Audio.sfx('coin');
    G.FX.ring(e.x, e.y - 20, 10, e.zone, G.Curse.COL, 0.6, 5);
    G.Spawner.say(G.I18n.f('¡Ofrenda superada! +{x} monedas', Math.round(c * (pl.coinMul || 1))), 3, true, { col: '#ffd23f' });
    if (G.Reg && G.Reg.ev) G.Reg.ev('ofrenda', c);
  }

  // ---------------- templo ----------------
  function temple(dt, pl, e, d2) {
    const inside = !pl.dead && !pl.frozen && d2 < TEMPLE_R * TEMPLE_R;
    // (Templos 3D, el dueño: «se reinicia») Si sales a medias, vuelve a empezar.
    if (!inside) {
      if (e.charge > 0.12) G.Spawner.say(G.T('Has salido del templo: vuelve a empezar'), 2.2, true, { col: '#ffd23f' });
      e.charge = 0; e.wt = 0;
      return;
    }
    e.charge = Math.min(1, e.charge + dt / TEMPLE_T);
    // Mientras cargas, oleadas que te presionan (la primera nada más entrar).
    if ((e.wt -= dt) <= 0 && e.charge < 1) { e.wt = TEMPLE_WAVE; zoneWave(e); }
    if (Math.random() < dt * 10) G.FX.px(e.x + G.U.rand(-30, 30), e.y - G.U.rand(10, 60), '#ffe9a8', { vy: -40, life: 0.6 });
    if (e.charge < 1) return;
    e.used = true; e.charge = 1;
    G.Audio.sfx('legend');
    G.FX.ring(e.x, e.y - 20, 10, TEMPLE_R, '#ffd23f', 0.6, 5);
    G.Fortune.add(pl, LUCK.temple);
    const opts = G.Vitamins.offer(pl, 3);
    if (!opts.length) { G.Spawner.say(G.I18n.f('Ya tienes todas las vitaminas al tope · +{x} % de suerte', Math.round(LUCK.temple * 100)), 3, true); return; }
    open(e, { kind: 'temple', vit: opts });
  }

  /**
   * Una oleada del templo: enemigos normales del elenco de ahora, desde fuera de la zona. La crea el anfitrión.
   * (1.5, bloque C) La de la Ofrenda (santuario maldito, e.type 'curse'): más fuerte, de élite y desde el borde de dentro.
   */
  function zoneWave(e) {
    if (!authority()) { G.Coop.toHost(['enc', 'tw', e.id]); return; }
    const t = now(), curse = e.type === 'curse';
    if (e.lastWave && t - e.lastWave < (curse ? TRAP_WAVE : TEMPLE_WAVE) * 0.6) return;   // (dos a la vez: una oleada, no dos)
    e.lastWave = t;
    if (curse) G.Spawner.challenge(e.x, e.y, 4 + Math.floor(minute() / 4), undefined, { d: [ZONE_R * 0.55, ZONE_R - 30], reserve: true });
    else G.Spawner.challenge(e.x, e.y, 3 + Math.floor(minute() / 5), undefined, { plain: true, d: [ZONE_R + 30, ZONE_R + 110] });
  }

  // ---------------- abrir uno (botón 'open', desde interact.js) ----------------
  /** ¿Se puede pulsar ahora? (para el botón de los cofres: interact.js) */
  const pressable = e => !e.used && !e.done && !!TYPES[e.type].act && !(e.type === 'challenge' && ch);

  function press(e) {
    const pl = G.Game.player;
    if (!pl || !pressable(e)) return;
    G.Audio.sfx('select');
    switch (e.type) {
      case 'shop': open(e, { kind: 'shop', offers: shopOffers(pl, e) }); break;
      case 'smeargle': open(e, { kind: 'forget', moves: forgettable(pl) }); break;
      case 'machine': open(e, { kind: 'machine' }); break;
      case 'egg': open(e, { kind: 'egg', egg: e.egg || (e.egg = G.Companion.rollEgg(pl)) }); break;
      case 'curse': open(e, { kind: G.Curse.level >= G.Curse.MAX ? 'trap' : 'curse', coins: trapCoins() }); break;
      case 'challenge':
        if (authority()) startChallenge(e);
        else G.Coop.toHost(['enc', 'c', e.id]);
        break;
    }
  }

  function open(e, o) { G.EncounterUI.open(e, o); }

  // ---------------- Kecleon ----------------
  /** Las monedas que te llevarías a la cuenta ahora mismo (lo que gastas en Kecleon y en la máquina). */
  function purse(pl) {
    if (!pl) return 0;
    const parts = Math.floor(now() / 5) + Math.floor((pl.kills || 0) * 0.25) + (pl.bosses || 0) * 80 + (pl.coins || 0) + (pl.bonusCoins || 0);
    return Math.max(0, Math.round(parts * (pl.coinMul || 1)) - (pl.spent || 0));
  }
  const r5 = v => Math.max(5, Math.round(v / 5) * 5);
  /** Precio de lo que vende (sube con el minuto, la rareza y cada vez que compras lo mismo). */
  function price(pl, kind, r = 0) {
    const n = (pl && pl.encBuy && pl.encBuy[kind]) || 0;
    const rk = kind === 'item' || kind === 'vitamin' || kind === 'egg' ? RAR_K[r | 0] : 1;
    return r5(PRICE[kind] * (1 + MIN_K * minute()) * rk * Math.pow(AGAIN_K, n));
  }
  const machinePrice = r => r5(MACHINE[Math.min(3, (r | 0) + 1)] * (1 + MIN_K * minute()));

  /** (1.5) Probabilidad del vínculo de fusión en una visita a Kecleon, con tu suerte. */
  const bondChance = pl => BOND_P + BOND_LUCK * G.Fortune.of(pl);
  /**
   * Lo de esta visita (se sortea al abrirla; una visita por Kecleon): 2 objetos distintos que no llevas y 2 vitaminas, con su
   * rareza (con tu suerte), curarte si vas por debajo de la mitad de vida, suerte, maldición y, a veces, el vínculo de fusión.
   */
  function shopOffers(pl, e, rnd = Math.random) {
    if (e.offers) return e.offers;
    const out = [], all = G.Items.LIST.map(i => i.id);
    for (const c of CATALOG) {
      if (c.kind === 'item') {
        const ids = all.filter(id => !pl.items.some(i => i.id === id) && !out.some(o => o.kind === 'item' && o.id === id));
        out.push({ kind: 'item', id: G.U.pick(ids.length ? ids : all), r: G.Rarity.roll(G.Fortune.of(pl), rnd) });
      } else if (c.kind === 'vitamin') {
        for (const v of G.Vitamins.offer(pl, c.n || 1, rnd)) out.push({ kind: 'vitamin', id: v.id, r: v.r, m: v.m });
      } else if (c.kind === 'heal') { if (pl.hp < pl.maxHp * HEAL_BELOW) out.push({ kind: 'heal', id: 'heal', r: 0 }); }
      else if (c.kind === 'luck') out.push({ kind: 'luck', id: 'luck', r: 0, left: LUCK_PER_SHOP });
      else if (c.kind === 'curse') out.push({ kind: 'curse', id: 'curse', r: 0 });
      else if (c.kind === 'bond') { if (rnd() < bondChance(pl)) out.push({ kind: 'bond', id: 'bond', r: 0, p: bondChance(pl) }); }
    }
    return (e.offers = out);
  }

  /** Compra o (false) no te llega. Los objetos se te dan al despedirte de Kecleon (G.EncounterUI.close). */
  /** ¿Se puede comprar ahora? (te llega, no está vendido y te sirve: con la vida llena no te curas). */
  function canBuy(pl, o) {
    if (o.sold || purse(pl) < price(pl, o.kind, o.r)) return false;
    if (o.kind === 'heal' && pl.hp >= pl.maxHp) return false;
    if (o.kind === 'luck' && G.Fortune.of(pl) >= G.Fortune.MAX) return false;
    if (o.kind === 'vitamin' && !(G.Vitamins.gain(pl, o.id, o.r) > 0)) return false;
    if (o.kind === 'curse' && G.Curse.level >= G.Curse.MAX) return false;
    // (1.5) El vínculo, mientras te pueda servir (cuenta dentro del tope de Sobrefusión).
    if (o.kind === 'bond' && (pl.over || 0) + (pl.bonds || 0) >= G.Player.OVER_MAX) return false;
    return true;
  }
  function buy(pl, o, give) {
    if (!canBuy(pl, o)) return false;
    const p = price(pl, o.kind, o.r);
    pl.spent = (pl.spent || 0) + p;
    pl.encBuy = pl.encBuy || {};
    pl.encBuy[o.kind] = (pl.encBuy[o.kind] || 0) + 1;
    G.Reg.v1.buy(o.kind, o.id, o.r, p);
    switch (o.kind) {
      case 'item': o.sold = true; give(G.Items.key(o.id, o.r, true)); break;
      case 'heal': o.sold = true; pl.heal(pl.maxHp * 0.5, 'tienda'); break;
      case 'vitamin': o.sold = true; G.Vitamins.apply(pl, o.id, o.r, o.m); break;
      case 'luck': G.Fortune.add(pl, LUCK.shop); if (--o.left <= 0) o.sold = true; break;
      case 'egg': o.sold = true; G.Companion.give(pl, { dex: +o.id, r: o.r }); break;
      case 'curse': o.sold = true; G.Curse.accept(null); break;
      // (1.5) Igual que ganarlo en la grieta: al despedirte de Kecleon sale la pantalla del vínculo (game.js offerBond).
      case 'bond': o.sold = true; pl.bonds = (pl.bonds || 0) + 1; break;
    }
    G.Audio.sfx('coin');
    return true;
  }

  // ---------------- Smeargle ----------------
  /**
   * Los ataques que puedes olvidar (si te queda alguno más). (1.5, bloque C; dueño, Propuesta 1.5 §3) También los fusionados:
   * sale de su grupo y el grupo sigue con los demás. El vínculo gastado no se devuelve. Si rompe el grupo de 4, el 2.º hueco
   * de objeto se queda hasta el final (pl.slot2) y la Sobrefusión deja de contar hasta que vuelvas a tener los 4 juntos.
   */
  function forgettable(pl) {
    if (!pl || pl.moves.length < 2) return [];
    return pl.slots.flat();
  }
  function forget(pl, m) {
    const i = pl.slots.findIndex(s => s.includes(m));
    if (i < 0 || pl.moves.length < 2) return false;
    const cur = pl.slots[pl.active], s = pl.slots[i];
    if (s.length >= G.Player.BOND_MAX) pl.slot2 = true;
    s.splice(s.indexOf(m), 1);
    if (!s.length) pl.slots.splice(i, 1);
    pl.moves.splice(pl.moves.indexOf(m), 1);
    const a = pl.slots.indexOf(cur);
    pl.active = a >= 0 ? a : 0;
    G.Projectiles.clearOrbs(pl);
    G.Spawner.say(G.I18n.f('Has olvidado {x}', G.T(m.name)), 2.6, true);
    return true;
  }

  // ---------------- máquina (Porygon) ----------------
  function upgradeItem(pl, it) {
    if (!it || it.r >= 3) return false;
    const p = machinePrice(it.r);
    if (purse(pl) < p) return false;
    pl.spent = (pl.spent || 0) + p;
    it.r++; it.v = null;
    G.Items.refresh(pl);
    G.Reg.v1.buy('rarity', it.id, it.r, p);
    G.Audio.sfx('levelup');
    G.FX.burst(pl.x, pl.y - pl.bodyH * 0.6, G.Rarity.color(it.r), 18, 150);
    return true;
  }

  // ---------------- santuario de reto ----------------
  function startChallenge(e) {
    if (ch || e.used) return;
    e.used = true;
    // (1.5, bloque N) Su número (y su premio) es el orden en que los empiezas: el 1.º, el 2.º, el 3.º.
    e.nth = e.nth || ++chN;
    ch = { e, t: 0, away: 0, wave: 0, inT: 0 };
    G.Spawner.say(G.I18n.f('¡Reto! Aguanta {x} s en el círculo', CHALLENGE_T), 3, true, { col: '#ff6b6b' });
    G.Audio.sfx('boss');
    if (G.Coop.isHost) G.Coop.broadcast(['enc', 'cs', e.id, e.nth]);
  }
  function challengeTick(dt) {
    ch.t += dt;
    const e = ch.e;
    // (1.5, bloque A) En cada ordenador, cuánto rato está dentro tu jugador: el premio mira la mayor parte del reto,
    //  no el último instante (las élites salen en el borde y esquivándolas era fácil acabar fuera).
    const me = G.Game.player;
    if (me && !me.dead && G.U.dist2(me.x, me.y, e.x, e.y) < (CHALLENGE_R + 40) ** 2) ch.inT += dt;
    if (!authority()) return;                 // el invitado sólo lo ve; manda el anfitrión
    const in2 = CHALLENGE_R * CHALLENGE_R, all = G.Game.everyone();
    const someone = all.some(p => !p.dead && G.U.dist2(p.x, p.y, e.x, e.y) < in2);
    ch.away = someone ? 0 : ch.away + dt;
    // (1.5, bloque C) Más difícil según el minuto: élites con vida ×(1,6 + 0,05 por minuto), 5 + 1 cada 3 minutos por oleada,
    //  con su sitio guardado (no se quedan sin salir con el mapa lleno) y, desde el minuto 15, un campeón en la última.
    if (ch.wave * 6 <= ch.t && ch.wave < CHALLENGE_T / 6) {
      ch.wave++;
      const m = minute();
      G.Spawner.challenge(e.x, e.y, 5 + Math.floor(m / 3), undefined, { hpK: 1.6 + 0.05 * m, reserve: true, champ: m >= 15 && ch.wave >= CHALLENGE_T / 6 });
    }
    if (ch.away > AWAY_T || all.every(p => p.dead)) return endChallenge(false);
    if (ch.t >= CHALLENGE_T) endChallenge(true);
  }
  function endChallenge(ok) {
    const e = ch.e, share = ch.t > 0 ? ch.inT / ch.t : null;
    ch = null;
    e.done = true;
    if (G.Coop.isHost) G.Coop.broadcast(['enc', 'ce', e.id, ok ? 1 : 0]);
    reward(e, ok, share);
  }
  /** En cada ordenador: si estabas en el círculo, el premio es tuyo. */
  // share: la parte del reto que estuviste dentro (null si no se sabe: entraste a la partida a mitad; entonces, el final).
  function reward(e, ok, share = null) {
    const pl = G.Game.player;
    if (!pl) return;
    const inside = !pl.dead && (share != null ? share >= 0.5 : G.U.dist2(pl.x, pl.y, e.x, e.y) < (CHALLENGE_R + 40) ** 2);
    if (!ok || !inside) { G.Spawner.say(G.T(ok ? 'Reto superado, pero estabas fuera del círculo' : 'Reto fallido'), 2.6, true); return; }
    G.Audio.sfx('legend');
    G.FX.ring(e.x, e.y - 20, 10, CHALLENGE_R, '#ffd23f', 0.6, 5);
    G.Fortune.add(pl, LUCK.challenge);
    G.Spawner.say(G.I18n.f('¡Reto superado! +{x} % de suerte', Math.round(LUCK.challenge * 100)), 3, true, { col: '#ffd23f' });
    // (1.5, bloque C) El premio según qué reto sea: el 1.º, 1 objeto; el 2.º, eliges entre 2; el 3.º, entre 3. Se abre en cuanto
    //  no haya otra pantalla (update).
    pend = { e, items: rewardItems(pl, CH.picks[Math.max(0, Math.min(CH.picks.length, e.nth || 1) - 1)]) };
  }
  /**
   * n objetos distintos para el premio del reto, cada uno épico (CH.epic) o legendario. (1.5, bloque A) Que no lleves; si los
   * llevas todos, uno que lleves con menos rareza (sube); si no queda ninguno, cualquiera. [{ id, r }]
   */
  function rewardItems(pl, n, rnd = Math.random) {
    const out = [], ids = G.Items.LIST.map(i => i.id);
    for (let k = 0; k < n; k++) {
      const r = rnd() < CH.epic ? 2 : 3, ok = id => !out.some(o => o.id === id);
      const free = ids.filter(id => ok(id) && !pl.items.some(i => i.id === id)), up = ids.filter(id => ok(id) && pl.items.some(i => i.id === id && i.r < r));
      const pool = free.length ? free : up.length ? up : ids.filter(ok);
      if (!pool.length) break;
      out.push({ id: pool[Math.floor(rnd() * pool.length) % pool.length], r });
    }
    return out;
  }

  // ---------------- red ----------------
  function onNet(ev, from) {
    const byId = id => list.find(e => e.id === id);
    switch (ev[1]) {
      // (1.5, bloque N) El invitado ya los ha colocado con la semilla: si alguno no coincide, manda el anfitrión.
      case 'a': {
        const e = byId(ev[2]);
        if (e && e.type !== ev[3]) list.splice(list.indexOf(e), 1);
        if (e && e.type === ev[3]) { if (e.x !== ev[4] || e.y !== ev[5]) moveTo(e, ev[4], ev[5]); }
        else { make({ id: ev[2], type: ev[3], x: ev[4], y: ev[5], nth: ev[6] | 0 }); nextId = Math.max(nextId, ev[2] + 1); }
        break;
      }
      case 'c': { const e = byId(ev[2]); if (e && G.Coop.isHost) startChallenge(e); break; }            // (de un invitado)
      case 'cs': { const e = byId(ev[2]); if (e && !ch) { e.used = true; e.nth = (ev[3] | 0) || e.nth; chN = Math.max(chN, e.nth | 0); ch = { e, t: 0, away: 0, wave: 0, inT: 0 }; G.Spawner.say(G.I18n.f('¡Reto! Aguanta {x} s en el círculo', CHALLENGE_T), 3, true, { col: '#ff6b6b' }); } break; }
      case 'ce': { const e = byId(ev[2]); if (e) { const share = ch && ch.e === e && ch.t > 0 ? ch.inT / ch.t : null; ch = null; e.done = true; reward(e, !!ev[3], share); } break; }
      // (Bloque F) La maldición: un invitado la acepta (k, al anfitrión) y el anfitrión dice el nivel nuevo a todos (ku).
      case 'k': if (G.Coop.isHost && G.Curse.level < G.Curse.MAX) { const e = byId(ev[2]); if (e) e.used = true; G.Curse.setLevel(G.Curse.level + 1); G.Coop.broadcast(['enc', 'ku', G.Curse.level, ev[2] | 0]); } break;
      case 'ku': { const e = byId(ev[3]); if (e) e.used = true; G.Curse.setLevel(ev[2]); break; }
      // (Templos 3D) Un invitado carga su templo (o, 1.5, aguanta su Ofrenda): la oleada la crea el anfitrión.
      case 'tw': { const e = byId(ev[2]); if (e && (e.type === 'temple' || e.type === 'curse') && G.Coop.isHost) zoneWave(e); break; }
    }
  }

  // ---------------- consultas ----------------
  /** Los que caen en el círculo (x, y, r): para G.World.specialsNear (el bot, interact.js). */
  function near(x, y, r) {
    const out = [];
    for (const e of list) if (!e.fade && G.U.dist2(x, y, e.x, e.y) <= (r + e.r) ** 2) out.push(e);
    return out;
  }

  // ---------------- dibujo ----------------
  function img(name) {
    let im = imgs[name];
    if (!im) { im = imgs[name] = new Image(); im.src = 'assets/pxl/' + name + '.png'; }
    return im.complete && im.naturalWidth ? im : null;
  }
  const live = e => (!!ch && ch.e === e) || (!!trap && trap.e === e);   // el reto o la Ofrenda (1.5) en marcha
  const dead = e => (e.used || e.done) && !live(e);           // ya usado: apagado
  const sees = (x, y, p) => !G.Camera.sees || G.Camera.sees(x, y, p);

  /*
   * (Templos 3D) La zona, en el suelo (game.js: después de los avisos del suelo y antes de lo que está de pie). Un círculo de
   * verdad (el mismo que cuenta para jugar), con su color, el borde a trazos y, encima, lo que llevas: la carga del templo o
   * lo que queda del reto.
   */
  function drawGround(ctx) {
    const t = performance.now() / 1000;
    for (const e of list) {
      if (!e.zone || dead(e) || !sees(e.x, e.y, e.zone + 40)) continue;
      const on = live(e), R = e.zone, col = on && e.type === 'challenge' ? '#ff6b6b' : TYPES[e.type].col;
      const k = on ? (e.type === 'curse' ? 1 - trap.t / TRAP_T : 1 - ch.t / CHALLENGE_T) : e.type === 'temple' ? e.charge : 0;
      ctx.save();
      ctx.fillStyle = col;
      ctx.globalAlpha = 0.09 + 0.03 * Math.sin(t * 2.4) + 0.12 * k;
      ctx.beginPath(); ctx.arc(e.x, e.y, R, 0, 6.2832); ctx.fill();
      ctx.globalAlpha = 0.1;
      ctx.beginPath(); ctx.arc(e.x, e.y, R * 0.42, 0, 6.2832); ctx.fill();
      ctx.strokeStyle = col; ctx.lineWidth = 3; ctx.globalAlpha = 0.75; ctx.setLineDash([14, 10]);
      ctx.beginPath(); ctx.arc(e.x, e.y, R, 0, 6.2832); ctx.stroke();
      ctx.setLineDash([]); ctx.lineWidth = 2; ctx.globalAlpha = 0.35;
      ctx.beginPath(); ctx.arc(e.x, e.y, R - 10, 0, 6.2832); ctx.stroke();
      if (k > 0) {
        ctx.lineWidth = 8; ctx.globalAlpha = 0.95;
        ctx.beginPath(); ctx.arc(e.x, e.y, R, -Math.PI / 2, -Math.PI / 2 + k * 6.2832); ctx.stroke();
      }
      ctx.restore();
    }
    // (1.5, bloque D) Los Pokémon: la pintura de Smeargle (del suelo) y el aro de la marca mientras se ven.
    for (const e of list) {
      const M = MARK[e.type];
      if (!M || !sees(e.x, e.y, 200)) continue;
      ctx.save();
      if (e.decor) for (const d of e.decor) {
        if (!d.flat) continue;
        const im = img(d.art);
        if (!im) continue;
        ctx.globalAlpha = 0.92 * (1 - e.fade);
        ctx.imageSmoothingEnabled = false;
        ctx.drawImage(im, Math.round((d.x - im.width) / 2) * 2, Math.round((d.y - im.height) / 2) * 2, im.width * 2, im.height * 2);
      }
      if (!e.used && !e.done) {
        const im = ringImg(M.col, M.R);
        ctx.globalAlpha = 0.85 + 0.15 * Math.sin(t * 2.4);
        ctx.imageSmoothingEnabled = true;
        ctx.drawImage(im, e.x + M.dx - im.width / 2, e.y - 4 - im.height / 2);
      }
      ctx.restore();
    }
  }
  /** (1.5, bloque D) El aro de la marca (óvalo suave con el borde a trazos), pintado una vez por color: una imagen, no un
   *  trazado (con el motor WebGL2 un trazado se pinta en la CPU y se sube entero en cada fotograma). */
  const ringImgs = {};
  function ringImg(col, R) {
    const key = col + R;
    let c = ringImgs[key];
    if (c) return c;
    c = ringImgs[key] = document.createElement('canvas');
    c.width = Math.ceil(R * 2 + 8); c.height = Math.ceil(R * 1.24 + 8);
    const g = c.getContext('2d'), cx = c.width / 2, cy = c.height / 2;
    g.fillStyle = col; g.globalAlpha = 0.1;
    g.beginPath(); g.ellipse(cx, cy, R, R * 0.62, 0, 0, 6.2832); g.fill();
    g.strokeStyle = col; g.lineWidth = 3; g.globalAlpha = 0.75; g.setLineDash([12, 9]);
    g.beginPath(); g.ellipse(cx, cy, R, R * 0.62, 0, 0, 6.2832); g.stroke();
    return c;
  }

  /** Para ordenarlos por Y con el resto (game.js drawScene y D3): el encuentro, las piedras de su zona, la decoración de los
   *  Pokémon (1.5, bloque D) y su columna de luz. */
  function drawables() {
    const out = [], u3 = !!(G.Ultra3D && G.Ultra3D.floraOn);
    for (const e of list) {
      const T = TYPES[e.type];
      if (e.ring) for (const s of e.ring) {
        if (!sees(s.x, s.y - 40, 60) || (u3 && G.Ultra3D.owns({ id: 'e' + e.id + 's' + s.i }))) continue;
        out.push({ x: s.x, y: s.y, draw: ctx => drawStone(ctx, e, s) });
      }
      if (e.decor) for (const d of e.decor) {
        if (d.flat || !sees(d.x, d.y - 40, 100) || (u3 && G.Ultra3D.owns({ id: 'e' + e.id + 'd' + d.i }))) continue;
        out.push({ x: d.x, y: d.y, draw: ctx => drawDecor(ctx, e, d) });
      }
      const own = u3 && !T.dex && G.Ultra3D.owns({ id: 'e' + e.id });     // (en 3D: aquí sólo su texto)
      out.push({ x: e.x, y: e.y, draw: ctx => drawOne(ctx, e, own) });
      // La columna, detrás de lo que está en su sitio (asoma por arriba). Desde abajo de la pantalla también se ve.
      if (!dead(e) && sees(e.x, e.y - COL_H / 2, COL_H / 2 + 40)) {
        const y = e.y - (OFF[e.type] || 0) - 1;
        out.push({ x: e.x, y, draw: ctx => column(ctx, e, y) });
      }
    }
    return out;
  }

  function drawDecor(ctx, e, d) {
    const im = img(d.art);
    if (!im) return;
    const w = im.width * 2, h = im.height * 2;
    ctx.save();
    if (e.fade) ctx.globalAlpha = 1 - e.fade;
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(im, Math.round((d.x - w / 2) / 2) * 2, Math.round((d.y - h + 4) / 2) * 2, w, h);
    ctx.restore();
  }

  /*
   * (1.5, bloque D) Columna de luz sutil del color del encuentro (el dueño: que se encuentren dando vueltas, pero «fáciles de
   * encontrar»; sin flechas). Alta (COL_H): asoma desde fuera de la pantalla por abajo y se ve entre árboles y rocas. Se suma a
   * la luz (lighter) y se apaga al acercarte para no tapar la pelea. Un lienzo pequeño por color, hecho una vez.
   */
  const COL_H = 560, COL_W = 30, colImgs = {};
  function colImg(col) {
    let c = colImgs[col];
    if (c) return c;
    c = colImgs[col] = document.createElement('canvas');
    c.width = 16; c.height = 128;
    const g = c.getContext('2d');
    const v = g.createLinearGradient(0, 0, 0, 128);
    v.addColorStop(0, 'rgba(255,255,255,0)'); v.addColorStop(0.55, 'rgba(255,255,255,.5)'); v.addColorStop(0.93, 'rgba(255,255,255,1)'); v.addColorStop(1, 'rgba(255,255,255,0)');
    g.fillStyle = v; g.fillRect(0, 0, 16, 128);
    // De lado, más fuerte en el centro; y el color, encima de lo que queda.
    g.globalCompositeOperation = 'destination-in';
    const hz = g.createLinearGradient(0, 0, 16, 0);
    hz.addColorStop(0, 'rgba(0,0,0,0)'); hz.addColorStop(0.5, 'rgba(0,0,0,1)'); hz.addColorStop(1, 'rgba(0,0,0,0)');
    g.fillStyle = hz; g.fillRect(0, 0, 16, 128);
    g.globalCompositeOperation = 'source-in';
    g.fillStyle = col; g.fillRect(0, 0, 16, 128);
    return c;
  }
  function column(ctx, e, y) {
    const pl = G.Game.player, d = pl ? Math.sqrt(G.U.dist2(pl.x, pl.y, e.x, e.y)) : 1e9;
    const near = (e.zone || 0) + 140, k = G.U.clamp((d - near) / 260, 0.25, 1);
    const t = performance.now() / 1000;
    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    ctx.globalAlpha = (0.5 + 0.1 * Math.sin(t * 1.7 + e.id)) * k;
    ctx.drawImage(colImg(MARK[e.type] ? MARK[e.type].col : TYPES[e.type].col), e.x - COL_W / 2, y - COL_H, COL_W, COL_H + 8);
    ctx.restore();
  }

  function drawStone(ctx, e, s) {
    const im = img(dead(e) ? 'zst_u' : TYPES[e.type].stone);
    if (!im) return;
    const w = im.width * 2, h = im.height * 2;
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(im, Math.round((s.x - w / 2) / 2) * 2, Math.round((s.y - h + 4) / 2) * 2, w, h);
  }

  function label(ctx, txt, x, y, col) {
    ctx.font = '700 18px Grenze,"Segoe UI",system-ui,sans-serif'; ctx.textAlign = 'center'; ctx.lineJoin = 'round';
    ctx.lineWidth = 4; ctx.strokeStyle = 'rgba(10,4,4,.9)'; ctx.strokeText(txt, x, y);
    ctx.fillStyle = col; ctx.fillText(txt, x, y);
  }

  function drawOne(ctx, e, own) {
    const T = TYPES[e.type];
    ctx.save();
    if (e.fade && !own) ctx.globalAlpha = T.dex ? 1 - e.fade : 0.55;
    if (T.dex) {
      G.Sprites.drawShadow(ctx, e.dex, e.x, e.y, 1);
      e.anim.draw(ctx, e.x, e.y, {});
    } else {
      const im = !own && img(T.art);
      if (im) {
        const w = im.width * 2, h = im.height * 2;
        ctx.imageSmoothingEnabled = false;
        ctx.drawImage(im, Math.round((e.x - w / 2) / 2) * 2, Math.round((e.y - h + 6) / 2) * 2, w, h);
      }
      // Lo que queda: del reto, y del templo mientras lo cargas.
      if (live(e) && e.type === 'curse') label(ctx, Math.max(0, Math.ceil(TRAP_T - trap.t)) + ' s', e.x, e.y - 146, '#d9a8ff');
      else if (live(e)) label(ctx, Math.max(0, Math.ceil(CHALLENGE_T - ch.t)) + ' s', e.x, e.y - 146, '#ff8b8b');
      else if (e.type === 'temple' && !dead(e) && e.charge > 0) label(ctx, Math.max(1, Math.ceil(TEMPLE_T * (1 - e.charge))) + ' s', e.x, e.y - 152, '#ffd23f');
    }
    ctx.restore();
  }

  /**
   * (1.5, bloque D) La marca al verlos (hud.js la dibuja encima de todo): los Pokémon de encuentro sin usar que están en tu
   * pantalla. [{ e, x, y (mundo: encima de su cabeza), col, word, ico }]. Al usarlo, deja de salir.
   */
  function marks() {
    const out = [];
    for (const e of list) {
      const M = MARK[e.type];
      if (!M || e.used || e.done || e.fade || !onScreen(e)) continue;
      out.push({ e, x: e.x, y: e.y - 64, col: M.col, word: M.word, ico: M.ico });
    }
    return out;
  }

  /*
   * (Templos 3D) Lo que va en 3D en PC (ultra3d.js collect): el modelo de cada templo y santuario (props3d.js; U: apagado) y
   * las piedras de su zona, con su luz en el suelo. y: donde va el centro del modelo (sus pies, un poco al norte de e.y).
   */
  const OFF = { temple: 18, challenge: 6, curse: 7 };
  // (El halo va detrás del modelo: en lo alto, alrededor de lo que brilla arriba.)
  const GLOW = { temple: [104, '#ff8ab4', 70], challenge: [95, '#ffa020', 90], curse: [92, '#b56cff', 96] };
  function models() {
    const out = [];
    for (const e of list) {
      const T = TYPES[e.type];
      // (1.5, bloque D) La decoración de los Pokémon que tiene modelo (nidos, carro, terminal); la pintura es del suelo.
      if (e.decor) for (const d of e.decor) if (d.k3) out.push({ id: 'e' + e.id + 'd' + d.i, key: d.k3, x: d.x, y: d.y - 2 });
      if (T.dex || !e.zone) continue;
      const off = dead(e);
      out.push({ id: 'e' + e.id, key: T.art + (off ? 'U' : ''), x: e.x, y: e.y - OFF[e.type], glow: off ? null : GLOW[e.type] });
      for (const s of e.ring) out.push({ id: 'e' + e.id + 's' + s.i, key: off ? 'zst_u' : T.stone, x: s.x, y: s.y - 2 });
    }
    return out;
  }
  /** Los modelos que pueden hacer falta pronto (ultra3d.js los prepara de uno en uno antes de verse: sin tirones). */
  function keys3d() {
    const out = [];
    for (const e of list) {
      const T = TYPES[e.type];
      if (e.decor) for (const d of e.decor) if (d.k3 && !out.includes(d.k3)) out.push(d.k3);
      if (T.dex || !e.zone) continue;
      for (const k of [T.art, T.art + 'U', T.stone, 'zst_u']) if (!out.includes(k)) out.push(k);
    }
    return out;
  }

  return {
    TYPES, MARK, COL_H, CATALOG, PRICE, RAR_K, MACHINE, LUCK, LUCK_PER_SHOP, ZONE_R, TEMPLE_R, TEMPLE_T, TEMPLE_WAVE, CHALLENGE_R, CHALLENGE_T, SEEN_R,
    MAP_R, COUNT, SPOTS, SEP, HOME_MIN, GRID, CH, HEAL_BELOW, BOND_P, BOND_LUCK, TRAP_T, TRAP_COINS, TRAP_PER_MIN,
    reset, update, layoutOf, press, pressable, purse, price, machinePrice, shopOffers, canBuy, buy, forgettable, forget, upgradeItem,
    near, drawables, drawGround, models, keys3d, onNet, marks, decorOf, randomPoint, area, bondChance, rewardItems, startTrap, trapCoins,
    get list() { return list; }, get spots() { return spots; }, get challenge() { return ch; }, get trap() { return trap; },
    get home() { return home; }, get challenges() { return chN; },
    /** Para pruebas: lo lleva a (x, y) como si se recolocara (con su zona y su decoración). */
    debugMove(e, x, y) { moveTo(e, x, y); return e; },
    debugPlace(type, d = 160) { const pl = G.Game.player; return make({ type, x: Math.round(pl.x + d), y: Math.round(pl.y) }); }
  };
})();
