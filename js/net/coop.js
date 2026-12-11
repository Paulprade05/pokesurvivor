/* ============ coop.js — partida cooperativa (hasta 4 jugadores) ============
 *
 * Quién manda en qué:
 *   ANFITRIÓN   enemigos (aparición, IA, vida, muerte), objetos del suelo,
 *               experiencia y nivel del equipo, reloj, fin de la partida.
 *   CADA UNO    su propio Pokémon: posición, vida, ataques y lo que le golpea.
 *               Sus golpes a enemigos se mandan al anfitrión, que los aplica.
 *
 * Los invitados ven COPIAS de los enemigos del anfitrión (enemy.remote) y los
 * ataques de los compañeros como "fantasmas" que no hacen daño (ver combat.js).
 *
 * Quién está eligiendo (objeto o vínculo) y quién ha elegido carta de nivel va
 * además en CADA envío (no sólo en un aviso suelto): si un aviso se pierde
 * porque la conexión parpadea, el siguiente envío lo arregla y nadie se queda
 * esperando a otro para siempre (pasaba en 2026-10).
 *
 * Mensajes (por net.js, unas 15 veces por segundo; 5 si va por el relé):
 *   invitado -> anfitrión  { k:'f', p:[estado], ev:[eventos] }
 *   anfitrión -> invitado  { k:'f', t, lv, xp, xn, ki, bo, co, p:{uid:[estado]},
 *                            e:[[id,x,y,vida,anim,dir,estados]], ev:[eventos],
 *                            ja:[x,y,anim,dir] (Arceus, sólo en la Sentencia) }
 *   anfitrión -> todos     { k:'start', seed, host, members:[{uid,name,dex,shiny}], wv, curse, diff }   (wv: versión del mundo, 2.0; diff: dificultad, bloque Z)
 *
 * [estado] de un jugador (myState / readState): posición, vida, ataque activo...
 * y en el 19.º (24-10-2026) su fase (dex del sprite: evoluciona en partida, ver
 * G.Evo). Una versión anterior no lo manda: se le ve como el Pokémon que eligió.
 */
G.Coop = (() => {
  const ANIMS = ['Idle', 'Walk', 'Attack', 'Shoot', 'Charge', 'Hurt', 'Faint'];
  const COLORS = ['#ffcb3d', '#5fc8ff', '#7ee07a', '#ff8ad8'];
  // Mensajes por segundo: 15 por la conexión directa y 3 por el relé de la
  // Realtime Database (apagado: 1 $ el GB).
  const RATE_FAST = 1 / 15, RATE_SLOW = 1 / 3;
  const rateFor = u => (G.Net.slow(u) ? RATE_SLOW : RATE_FAST);
  const NEAR = 950;                     // radio de enemigos que se mandan a cada uno

  let active = false, host = false, me = null, hostUid = null;
  let local = null;                     // tu Player
  const mates = new Map();              // uid -> { uid, name, color, pl, connected, q:[], flushT, xpMul }
  let outEv = [];                       // invitado: eventos para el anfitrión
  let flushT = 0;
  let hitFrom = null;                   // invitado cuyo golpe se está aplicando (no repetirle el número)
  let api = {};                         // callbacks del juego (game.js)
  let waiting = new Set();              // subida de nivel: quién falta por elegir
  let holds = new Set();                // quién está eligiendo una fusión (la partida se para para todos)
  // El anfitrión mueve a los enemigos: si cambia de pestaña (o se le congela),
  // todo se para para todos. Antes los enemigos se quedaban quietos y los demás
  // seguían jugando con una ventaja enorme.
  let hostAway = false, stalled = false, lastHostAt = 0;
  // Cartas de nivel: número de la ronda (anfitrión), la última que te ha llegado
  // y la última que has elegido (invitado). Y el último "quién elige" aplicado.
  let levelSeq = 0, levelNow = 1, seenSeq = 0, doneSeq = 0, lastHo = '';
  const STALL_MS = 2500;
  // Anfitrión: a quien no manda nada no se le espera para siempre en las cartas,
  // objetos o vínculos. Si no ha mandado nada desde que empezó (se quedó en otra
  // pantalla y no entró), START_MS; si dejó de mandar (móvil bloqueado, una
  // llamada...), IDLE_MS. Si vuelve, cuenta otra vez.
  const START_MS = 10000, IDLE_MS = 45000;
  // (28-11-2026) Y a un invitado que sí responde pero lleva HOLD_MAX_MS con una elección abierta (objeto, vínculo,
  // evolución, mega, Kecleon, templo...), tampoco: los demás siguen y él sigue eligiendo a salvo (su partida está
  // parada mientras tenga la pantalla abierta). holdAt: cuándo empezó cada uno; slowHold: a quién ya no se espera
  // en esta elección (hasta que la cierre). Al anfitrión no se le puede dejar atrás: él mueve el mundo.
  const HOLD_MAX_MS = 60000;
  const holdAt = new Map(), slowHold = new Set();
  let beganAt = 0;
  let members = [];

  // ---------------- escalado de dificultad ----------------

  const scaleRate = n => 1 + 0.75 * Math.max(0, n - 1);
  /*
   * (01-11-2026, lo pidió el dueño: «si son dos, que cueste el doble subir de nivel y que los enemigos tengan el
   * doble de vida y ataque, incluidos los legendarios de grieta») Con N jugadores, la vida y el daño de TODOS los
   * enemigos (normales, jefes, legendarios de grieta y de la Sentencia, duende) van ×N respecto a solitario, y la
   * experiencia que se gana, ÷N (xpFactor). Cuenta N al crear cada enemigo: si alguien se va o vuelve, los que ya
   * están siguen igual y los nuevos salen con la N de ese momento. Antes: vida ×(1 + 0,3 por cada uno más), los
   * jefes y legendarios ×1,4 encima, y el daño sin tocar.
   */
  const scale = n => Math.max(1, Math.floor(n) || 1);

  // ---------------- arranque / fin ----------------

  /**
   * @param cfg   { seed, host, members }
   * @param pl    tu Player (ya creado)
   * @param cb    { levelStart(lv), resume(), waiting(names), over(data), lost(msg), team(t), shiny(dex) }
   */
  function begin(cfg, pl, cb) {
    active = true;
    me = G.Net.uid; hostUid = cfg.host;
    host = me === hostUid;
    local = pl;
    api = cb;
    members = cfg.members;
    mates.clear();
    outEv = []; flushT = 0; waiting = new Set(); holds = new Set(); holdAt.clear(); slowHold.clear();
    hostAway = false; stalled = false; lastHostAt = beganAt = performance.now();
    levelSeq = 0; levelNow = 1; seenSeq = 0; doneSeq = 0; lastHo = '';
    cfg.members.forEach((m, i) => {
      const x = (i - (cfg.members.length - 1) / 2) * 34, y = 0;
      if (m.uid === me) { pl.x = x; pl.y = y; pl.uid = me; pl.coopHost = host; pl.tagColor = COLORS[i]; return; }
      const mon = G.DEX_BY[m.dex] || G.DEX_BY[25];
      // Empieza con la primera fase de su línea (si manda otra, se cambia al llegar su envío).
      const first = G.Evo ? G.Evo.base(mon.dex) : mon.dex;
      const p = new G.Player(Object.assign({}, mon, { form: G.DEX_BY[first] ? first : mon.dex }), {}, !!m.shiny);
      p.remote = true; p.uid = m.uid; p.tag = m.name; p.tagColor = COLORS[i]; p.revLabel = 'Quédate a su lado';
      p.x = x; p.y = y;
      p.net = { x, y, ang: Math.PI / 2, walk: 0, hp: p.maxHp, maxHp: p.maxHp, dead: 0, mv: G.baseStartOf(mon.dex), ml: 1, mag: 78, aim: Math.PI / 2, rev: 0, fm: p.form };
      G.Sprites.preload([p.form], 8000, !!m.shiny);       // (su siguiente fase, al llegar: player.js netUpdate)
      // seen: ya ha mandado algo · lastAt: cuándo · away: no responde y no se le espera
      mates.set(m.uid, { uid: m.uid, name: m.name, color: COLORS[i], pl: p, connected: true, q: [], flushT: 0, xpMul: 1,
                         seen: false, lastAt: 0, away: false });
    });
  }

  function end() {
    for (const u of [...graceT.keys()]) stopGrace(u);
    clearTimeout(probeT); aliveAt.clear(); pastHosts.clear(); moving = false;
    active = false; host = false; local = null;
    mates.clear(); outEv = []; waiting = new Set(); holds = new Set(); holdAt.clear(); slowHold.clear();
  }

  /** Te vas de la partida (los demás siguen). */
  function leave() {
    if (!active) return;
    if (host) {
      // (Bloque 8, 11-12-2026) Si se va el anfitrión, sigue el siguiente ('nh': cambio de anfitrión). Sólo si no hay
      //  nadie con quien seguir, o estáis en la grieta o en la Sentencia (no se pueden pasar), acaba para todos.
      const next = canMove() ? successorAsHost() : null;
      if (next) emit(['nh', next]);
      else emit(['ov', Object.assign(api.summary ? api.summary() : {}, { why: 'host' })]);
      flushAll();
    } else {
      outEv.push(['bye']);
      flushClient(true);
    }
    end();
  }

  // ---------------- lista de jugadores ----------------

  function players() {
    const out = [local];
    for (const m of mates.values()) if (m.connected) out.push(m.pl);
    return out;
  }
  function puppets() { const out = []; for (const m of mates.values()) if (m.connected) out.push(m.pl); return out; }

  /**
   * Multiplicador de la experiencia del equipo: la media de los bonus de
   * cada uno, y repartida entre los que sois: con N jugadores cada nivel
   * cuesta N veces lo de solitario (antes ÷(1 + 0,6 por cada uno más)).
   */
  function xpFactor() {
    let s = local.xpMul, n = 1;
    for (const m of mates.values()) if (m.connected) { s += m.xpMul || 1; n++; }
    return (s / n) / local.xpMul / scale(n);
  }

  // ---------------- estado de un jugador ----------------

  const r1 = v => Math.round(v), r2 = v => Math.round(v * 100) / 100;

  function myState() {
    // Con un vínculo se manda la órbita si la hay (es lo único que los demás no ven por los 'c').
    const g = local.activeGroup();
    const m = g.find(x => x.kind === 'orbit') || g[0];
    return [r1(local.x), r1(local.y), r2(local.moveAngle), local.walking ? 1 : 0, r1(local.hp), r1(local.maxHp),
            local.dead ? 1 : 0, m ? m.id : '', m ? m.lvl : 1, r1(local.magnet), r2(local.aim), r2(local.xpMul),
            r2(local.reviveT || 0), api.choosing && api.choosing() ? 1 : 0, doneSeq, api.watching ? api.watching() : '',
            r1(G.Camera ? G.Camera.spawnW : 0), r1(G.Camera ? G.Camera.spawnH : 0),   // lo que ve (de pie o tumbado): el anfitrión no saca enemigos dentro
            local.form || 0,                                                    // su fase (evoluciones en partida)
            G.Companion ? G.Companion.netState(local) : 0];                     // (1.0, bloque G) su compañero del huevo
  }

  /** Número que llega por la red: si no es un número de verdad vale `def`, y si se pasa se queda en el tope. */
  const num = (v, def, lo, hi) => typeof v === 'number' && Number.isFinite(v) ? Math.min(hi, Math.max(lo, v)) : def;

  // Lo que manda otro jugador no se cree a ciegas: un xpMul de 1e309 colgaba al anfitrión al subir de nivel.
  function readState(a) {
    if (!Array.isArray(a)) a = [];
    return { x: num(a[0], 0, -1e6, 1e6), y: num(a[1], 0, -1e6, 1e6), ang: num(a[2], 0, -10, 10), walk: a[3] ? 1 : 0,
             hp: num(a[4], 0, 0, 1e6), maxHp: num(a[5], 1, 1, 1e6), dead: a[6] ? 1 : 0,
             mv: typeof a[7] === 'string' ? a[7].slice(0, 40) : '', ml: num(a[8], 1, 1, 99),
             mag: num(a[9], 0, 0, 5000), aim: num(a[10], 0, -10, 10), xpMul: num(a[11], 1, 0.1, 20),
             rev: num(a[12], 0, 0, 60), ch: a[13] === undefined ? undefined : a[13] ? 1 : 0, ld: num(a[14], 0, 0, 1e9),
             wa: typeof a[15] === 'string' ? a[15].slice(0, 64) : '',
             vw: num(a[16], 0, 0, 5000), vh: num(a[17], 0, 0, 5000),
             // Fase: sólo un Pokémon o una mega que exista (si no, o de una versión anterior, 0: el que eligió).
             fm: Number.isInteger(a[18]) && (G.DEX_BY[a[18]] || (G.MEGA && G.MEGA[a[18]])) ? a[18] : 0,
             cp: G.Companion ? G.Companion.readNet(a[19]) : null };
  }

  /** Anfitrión: dónde mira un invitado (él mismo, o el compañero vivo que mira estando caído). */
  function viewOf(m) {
    const w = m.pl.dead && m.pl.net && m.pl.net.wa;
    if (!w) return m.pl;
    if (w === me) return local.dead ? m.pl : local;
    const o = mates.get(w);
    return o && o.connected && !o.pl.dead ? o.pl : m.pl;
  }

  // ---------------- envío ----------------

  /** Anfitrión: evento para todos los invitados (menos `except`). */
  function emit(ev, except) {
    if (!host) return;
    for (const m of mates.values()) if (m.connected && m.uid !== except) m.q.push(ev);
  }

  /** Anfitrión: evento sólo para los que están cerca (números de daño). */
  function emitNear(ev, x, y, except) {
    for (const m of mates.values()) {
      if (!m.connected || m.uid === except) continue;
      const v = viewOf(m);
      if (G.U.dist2(v.x, v.y, x, y) > 700 * 700) continue;
      if (m.q.length > 400) continue;
      m.q.push(ev);
    }
  }

  function enemyList(near) {
    const out = [];
    const r2n = NEAR * NEAR;
    for (const e of G.EnemyMgr.all()) {
      if (e.dead || G.U.dist2(e.x, e.y, near.x, near.y) > r2n) continue;
      const a = ANIMS.indexOf(e.anim.cur);
      out.push([e.id, r1(e.x), r1(e.y), Math.ceil(e.hp), a < 0 ? 0 : a, e.anim.dir,
                (e.burn > 0 ? 1 : 0) | (e.poison > 0 ? 2 : 0) | (e.shield > 0 ? 4 : 0) | (e.slow > 0 ? 8 : 0) |
                (e.ai && e.ai.fury ? 16 : 0) |        // 16: jefe enfurecido (fase 2, aura roja; una versión vieja no lo mira)
                // (2.0, bloque 4) 32 bajo tierra (no se dibuja ni entra en la rejilla del invitado), 64 nadando (medio
                // hundido), 128 fantasma dentro de una pared (medio transparente). Una versión vieja no los mira.
                (e.under ? 32 : 0) | (e.swimming ? 64 : 0) | (e.inWall ? 128 : 0)]);
    }
    return out;
  }

  function hostFrame(m) {
    const st = api.team();
    const p = { [me]: myState() };
    for (const o of mates.values()) {
      if (o.connected && o.uid !== m.uid && o.state) p[o.uid] = o.state;
    }
    const ev = m.q; m.q = [];
    const f = { k: 'f', t: r2(st.time), lv: st.level, xp: r2(st.xp), xn: st.xpNext, ki: st.kills, bo: st.bosses, co: st.coins, tk: [st.t1, st.t10],
                p, e: enemyList(viewOf(m)), ev, cb: st.cboss | 0 };     // (cb: jefes del calendario vencidos, para el reloj de tickets)
    const ja = G.Judgment.netState();       // Arceus en la Sentencia
    if (ja) f.ja = ja;
    // Siempre: quién está eligiendo y, si hay cartas de nivel, cuáles (ver arriba).
    f.ho = holdNames();
    if (waiting.size) f.lu = [levelSeq, levelNow];
    return f;
  }

  function flushAll() { for (const m of mates.values()) if (m.connected) G.Net.send(m.uid, hostFrame(m)); }

  function flushClient(force) {
    if (!force && !outEv.length && flushT > 0) return;
    G.Net.toHost({ k: 'f', p: myState(), ev: outEv });
    outEv = [];
  }

  /** Cada fotograma (también en la pantalla de subida de nivel). */
  function tick(dt) {
    if (!active) return;
    if (host) {
      if (waiting.size || holds.size) checkAbsent();
      for (const m of mates.values()) {
        if (!m.connected) continue;
        m.flushT -= dt;
        if (m.flushT > 0) continue;
        m.flushT = rateFor(m.uid);
        G.Net.send(m.uid, hostFrame(m));
      }
    } else {
      if (!stalled && performance.now() - lastHostAt > STALL_MS) { stalled = true; updateAway(); }
      flushT -= dt;
      if (flushT <= 0) {
        flushT = rateFor(hostUid);
        G.Net.toHost({ k: 'f', p: myState(), ev: outEv });
        outEv = [];
      }
    }
  }

  // ---------------- recepción ----------------

  G.Net.on((from, msg) => {
    if (!msg) return;
    if (msg.k === 'start') { if (G.Flow.startCoop) G.Flow.startCoop(msg, from); return; }
    if (!active || msg.k !== 'f') return;
    if (host) onClientFrame(from, msg); else if (from === hostUid) onHostFrame(msg);
  });

  /*
   * Cortes de la conexión directa en plena partida (22-10-2026). Antes, al
   * primer fallo del canal (un bache de la wifi o de los datos), al invitado se
   * le acababa la partida al momento, aunque el anfitrión ya lo estuviera
   * reintentando. Ahora se espera GRACE_MS a que vuelva: el invitado se queda
   * en pausa («esperando al anfitrión») y el anfitrión sigue jugando.
   */
  const GRACE_MS = 45000;
  const graceT = new Map();             // uid -> temporizador de la espera

  function stopGrace(u) { clearTimeout(graceT.get(u)); graceT.delete(u); }

  G.Net.onPeer((u, mode) => {
    if (!active) return;
    if (mode === 'direct') {
      if (!graceT.has(u)) return;
      stopGrace(u);
      const m = mates.get(u);
      if (host && m && m.connected) G.Spawner.say(m.name + ' ha vuelto', 2);
      return;
    }
    if (mode !== 'closed' && mode !== 'failed') return;
    const ours = host ? !!(mates.get(u) && mates.get(u).connected) : u === hostUid;
    if (mode === 'failed' && ours) {
      if (graceT.has(u)) return;                  // ya se le está esperando
      if (host) G.Spawner.say(nameOf(u) + ': reconectando…', 3);
      startGrace(u);
      if (!host) probeHost(u);
      return;
    }
    gone(u);
  });

  function startGrace(u) {
    if (graceT.has(u)) return;
    graceT.set(u, setTimeout(() => {
      graceT.delete(u);
      if (!active || G.Net.mode(u) === 'direct' || (host && !keeps(u))) return;   // volvió, o se fue ('bye')
      if (host) G.Social.dropMember(u);         // no volvió: fuera de la sala
      gone(u);
    }, GRACE_MS));
  }

  function gone(u) {
    stopGrace(u);
    if (host) mateGone(u);
    else if (u === hostUid) hostLost(u);
  }

  // ---------------- cambio de anfitrión (bloque 8, 11-12-2026) ----------------
  /*
   * Antes, si el anfitrión se iba (o se le cortaba del todo), la partida acababa para todos. Ahora sigue el siguiente
   * jugador de la sala (por orden de llegada): sus copias de los enemigos pasan a ser de verdad (mismos números), toma
   * el reloj, el nivel y la experiencia que ya tenía del anfitrión, crea una sala nueva (G.Social.hostRoom) y los demás
   * se conectan a él (G.Social.followRoom). Mientras, la partida de cada uno espera («esperando al anfitrión»).
   *   · Se va a propósito: manda ['nh', siguiente] y ya está.
   *   · Se corta: los demás le esperan como siempre (GRACE_MS), pero si su sala ya no existe (se cerró su navegador)
   *     no se espera más. El siguiente sale de los que el anfitrión decía que seguían (aliveAt), igual para todos.
   * Dentro de la grieta o en la Sentencia no se puede (arena y Arceus son sólo del anfitrión): acaba como antes.
   * Sin probar con personas de verdad.
   */
  const aliveAt = new Map();            // invitado: uid -> cuándo salió por última vez en un envío del anfitrión
  const pastHosts = new Set();          // anfitriones que ya se fueron en esta partida (no se vuelve a ellos)
  let moving = false;                   // cambio de anfitrión en marcha
  let probeT = 0;                       // invitado: mira si la sala del anfitrión sigue (se cortó o se fue)

  const canMove = () => !(G.Rift && G.Rift.inArena) && !(G.Judgment && G.Judgment.active) && !!G.Social.room;

  /** Anfitrión que se va: el primero de la sala (por orden) que sigue conectado y responde. */
  function successorAsHost() {
    for (const x of members) {
      const m = x.uid !== me && mates.get(x.uid);
      if (m && m.connected && !m.away && G.Net.mode(x.uid) === 'direct') return x.uid;
    }
    return null;
  }

  /** Invitado, con el anfitrión perdido: el primero de la sala que el anfitrión aún veía (o tú). */
  function successorAsGuest() {
    for (const x of members) {
      if (x.uid === hostUid || pastHosts.has(x.uid)) continue;
      if (x.uid === me) return me;
      const m = mates.get(x.uid);
      if (m && m.connected && lastHostAt - (aliveAt.get(x.uid) || -1e9) < 3000) return x.uid;
    }
    return null;
  }

  function lostHost() {
    const cb = api.lost; end();
    if (cb) cb('Se ha perdido la conexión con el anfitrión.');
  }

  /** Invitado: el anfitrión no está (se fue o no volvió). */
  function hostLost(u) {
    if (!active || moving) return;
    const next = canMove() ? successorAsGuest() : null;
    if (!next) { lostHost(); return; }
    takeOver(next, u);
  }

  /** Invitado, esperando al anfitrión cortado: si su sala ya no existe, se ha ido de verdad (no hace falta esperar más). */
  function probeHost(u) {
    clearTimeout(probeT);
    const id = G.Social.room && G.Social.room.id;
    if (!active || host || u !== hostUid || !graceT.has(u) || !id) return;
    probeT = setTimeout(async () => {
      if (!active || host || u !== hostUid || !graceT.has(u)) return;
      const alive = await G.Social.roomAlive(id);
      if (!active || u !== hostUid || !graceT.has(u)) return;
      if (alive === false) { stopGrace(u); hostLost(u); } else probeHost(u);
    }, 5000);
  }

  async function takeOver(next, old) {
    if (!active || moving || host) return;
    moving = true;
    pastHosts.add(old);
    stopGrace(old);
    hostUid = next;
    members = members.filter(x => x.uid !== old);
    const om = mates.get(old);
    if (om && om.connected) { om.connected = false; G.Projectiles.clearOrbs(om.pl); om.pl.wardN = null; }
    G.Spawner.say(next === me ? T('{x} se ha ido: ahora eres el anfitrión', om ? om.name : '?')
                              : T('{x} se ha ido: {x} es el anfitrión', om ? om.name : '?', nameOf(next)), 3.5);
    stalled = true; updateAway();
    try {
      if (next === me) {
        const list = members.filter(x => x.uid === me || (mates.get(x.uid) && mates.get(x.uid).connected));
        const id = await G.Social.hostRoom(list);
        if (!active) return;
        if (!id) { lostHost(); return; }
        becomeHost(list);
      } else {
        const ok = await G.Social.followRoom(next);
        if (!active) return;
        if (!ok) { lostHost(); return; }
        G.Net.open(G.Social.room.id, false, next);
        lastHostAt = performance.now();
      }
    } finally { moving = false; }
  }

  /** Pasas a ser el anfitrión: el mundo es tuyo desde aquí. */
  function becomeHost(list) {
    host = true; local.coopHost = true;
    const now = performance.now();
    let n = 1;
    for (const m of mates.values()) {
      if (!m.connected) continue;
      n++;
      Object.assign(m, { seen: false, away: false, lastAt: now, q: [], flushT: 0, state: null });
    }
    beganAt = now;
    waiting = new Set(); holds = new Set(); holdAt.clear(); slowHold.clear();
    const t = api.team().time;
    G.EnemyMgr.promoteRemote(t, scale(n));
    if (G.Spawner.adopt) G.Spawner.adopt(t);
    // Las cartas de nivel siguen la cuenta del anfitrión anterior (los demás ya la conocen).
    levelSeq = Math.max(levelSeq, seenSeq); levelNow = local.level;
    if (api.inLevelUp && api.inLevelUp() && doneSeq < seenSeq) waiting.add(me);
    G.Net.open(G.Social.room.id, true, me);
    G.Net.syncMembers(list.map(x => x.uid), true);
    // A quien no se conecte en GRACE_MS se le da por ido (como un corte normal).
    for (const x of list) if (x.uid !== me) startGrace(x.uid);
    stalled = false; hostAway = false; updateAway();
  }

  const T = (es, ...v) => (G.I18n && G.I18n.f ? G.I18n.f(es, ...v) : v.reduce((s, x) => s.replace('{x}', x), es));

  /** Anfitrión: ¿`u` sigue en esta partida (aunque se esté reconectando)? */
  function keeps(u) { const m = active && host && mates.get(u); return !!(m && m.connected); }

  function mateGone(u) {
    const m = mates.get(u);
    if (!m || !m.connected) return;
    m.connected = false;
    G.Projectiles.clearOrbs(m.pl);
    m.pl.wardN = null;             // sus escudos (combat.js) no se quedan flotando donde estaba
    G.Spawner.say(m.name + ' ha dejado la partida', 2.6);
    if (waiting.has(u)) picked(u);
    if (holds.has(u)) holdOff(u);
    if (api.mateLeft) api.mateLeft(m);
  }

  /**
   * Anfitrión, mientras se elige algo: deja de esperar a quien no manda nada
   * (ver START_MS). Antes, un invitado que no entró en la partida (seguía en el
   * resumen de la anterior) o con el móvil bloqueado dejaba a todos parados.
   */
  function checkAbsent() {
    const now = performance.now();
    for (const m of mates.values()) {
      if (!m.connected || m.away || !(waiting.has(m.uid) || holds.has(m.uid))) continue;
      if (m.seen ? now - m.lastAt < IDLE_MS : now - beganAt < START_MS) continue;
      m.away = true;
      if (waiting.has(m.uid)) picked(m.uid);
      if (holds.has(m.uid)) holdOff(m.uid);
      // (Después: holdOff rehace el aviso de quién elige y borraría éste.)
      G.Spawner.say(m.name + ' no responde: seguimos sin esperar', 3);
    }
    for (const u of [...holds]) {
      const m = u !== me && mates.get(u);
      if (!m || now - (holdAt.get(u) || now) < HOLD_MAX_MS) continue;
      slowHold.add(u);
      holdOff(u);
      G.Spawner.say(m.name + ' tarda mucho: seguimos sin esperar', 3);
    }
  }

  // --- en el anfitrión ---

  function onClientFrame(from, msg) {
    const m = mates.get(from);
    if (!m || !m.connected) return;
    const back = m.away;
    m.seen = true; m.away = false; m.lastAt = performance.now();
    if (msg.p) {
      m.state = msg.p; m.pl.net = readState(msg.p); m.xpMul = m.pl.net.xpMul || 1;
      // Vuelve uno al que se dejó de esperar: si aún no ha elegido la carta de esta
      // ronda, se le espera otra vez (sólo versiones que dicen qué ronda eligieron).
      if (back && waiting.size && m.pl.net.ch !== undefined && m.pl.net.ld < levelSeq && !waiting.has(from)) { waiting.add(from); sendWaiting(); }
      reconcile(from, m.pl.net);
    }
    for (const ev of msg.ev || []) {
      switch (ev[0]) {
        case 'h': {
          const e = G.EnemyMgr.get(ev[1]);
          if (!e || e.dead || e.remote) break;
          hitFrom = from;
          e.hurt(ev[2], ev[3], ev[4], ev[5], ev[6]);
          hitFrom = null;
          break;
        }
        case 's': {
          const e = G.EnemyMgr.get(ev[1]);
          if (!e || e.dead) break;
          if (ev[2] === 'b') e.applyBurn(ev[3]);
          else if (ev[2] === 'p') e.applyPoison(ev[3]);
          else if (ev[2] === 's') e.applySlow(ev[3]);
          else if (ev[2] === 't') e.applyStun(ev[3]);
          break;
        }
        case 'c': {
          const pas = passIn(ev[5]), va = ev[6] === 1 ? 1 : 0;
          G.Combat.ghostCast(m.pl, ev[1], ev[2], ev[3], ev[4], pas, va);
          const out = ['c', from, ev[1], ev[2], ev[3], ev[4]];
          if (pas || va) out.push(pas, va);
          emit(out, from);
          break;
        }
        case 'pb':
          G.World.breakAt(ev[1], ev[2]);
          emit(['pb', ev[1], ev[2]], from);
          break;
        case 'lp': picked(from); break;
        case 'hs': holdOn(from); break;
        case 'he': slowHold.delete(from); holdOff(from); break;
        case 're': G.Rift.enterRequest(); break;
        case 'enc': if (G.Encounters && (ev[1] === 'c' || ev[1] === 'k' || ev[1] === 'tw')) G.Encounters.onNet(ev, from); break;   // (1.0, bloques E y F) un invitado activa el reto o acepta la maldición; (templos 3D) pide una oleada del templo
        case 'bye': mateGone(from); break;
      }
    }
  }

  /** Anfitrión: lo que dice cada envío del invitado manda sobre avisos que se hayan perdido. */
  function reconcile(from, n) {
    if (n.ch === undefined) return;                        // versión vieja del juego
    if (!n.ch) slowHold.delete(from);
    if (n.ch && !holds.has(from)) holdOn(from);
    else if (!n.ch && holds.has(from)) holdOff(from);
    if (waiting.has(from) && n.ld >= levelSeq) picked(from);
  }

  // --- en el invitado ---

  /** Invitado: se para (o sigue) según si el anfitrión está. */
  function updateAway() { if (api.away) api.away(hostAway || stalled ? nameOf(hostUid) : null); }

  // Anfitrión: al irse de la pestaña avisa a todos al momento (después ya no
  // podrá mandar nada) y al volver, que sigue.
  document.addEventListener('visibilitychange', () => {
    if (!active || !host) return;
    emit(['ha', document.hidden ? 1 : 0]);
    flushAll();
  });

  function onHostFrame(msg) {
    lastHostAt = performance.now();
    if (stalled) { stalled = false; updateAway(); }
    for (const ev of msg.ev || []) applyHostEvent(ev);
    if (msg.ja) G.Judgment.netApply(msg.ja);
    // Quién elige y las cartas de nivel, aunque se haya perdido algún aviso.
    if (msg.ho) {
      const k = msg.ho.join('|');
      if (k !== lastHo) { lastHo = k; api.hold && api.hold(msg.ho); }
      // Hay cartas abiertas que aún no has elegido y no las tienes delante (eran
      // nuevas, o algo te las cerró al elegir muy deprisa): se abren otra vez.
      // Antes sólo se miraba si eran nuevas y te podías quedar fuera de la ronda
      // con los demás esperándote.
      const showing = api.inLevelUp && api.inLevelUp();
      if (msg.lu && msg.lu[0] > doneSeq && (msg.lu[0] > seenSeq || !showing)) { seenSeq = msg.lu[0]; api.levelStart(msg.lu[1]); }
      else if (!msg.lu && showing) api.resume();
    }
    api.syncTeam({ time: msg.t, level: msg.lv, xp: msg.xp, xpNext: msg.xn, kills: msg.ki, bosses: msg.bo, coins: msg.co,
                   t1: (msg.tk || [])[0], t10: (msg.tk || [])[1], cboss: msg.cb });
    for (const u in msg.p || {}) {
      const m = mates.get(u);
      if (m) { m.pl.net = readState(msg.p[u]); aliveAt.set(u, lastHostAt); }
    }
    const now = performance.now();
    for (const a of msg.e || []) {
      const e = G.EnemyMgr.get(a[0]);
      if (!e || !e.remote || e.dead) continue;
      const n = e.net;
      const dts = (now - (n.last || now)) / 1000;
      if (dts > 0.02 && dts < 1) {
        n.vx = G.U.clamp((a[1] - n.x) / dts, -600, 600);
        n.vy = G.U.clamp((a[2] - n.y) / dts, -600, 600);
      } else { n.vx = 0; n.vy = 0; }
      n.x = a[1]; n.y = a[2]; n.age = 0; n.last = now;
      e.hp = Math.min(e.maxHp, a[3]);
      n.anim = a[4]; n.dir = a[5]; n.st = a[6];
    }
  }

  function applyHostEvent(ev) {
    switch (ev[0]) {
      case 'ne':
        G.EnemyMgr.addRemote({ id: ev[1], dex: ev[2], x: ev[3], y: ev[4], boss: !!ev[5], shiny: !!ev[6], hp: ev[7], dmg: ev[8], beh: ev[9], champ: !!ev[10] });
        break;
      case 'ed': G.EnemyMgr.removeRemote(ev[1], true); break;
      case 'eg': G.EnemyMgr.removeRemote(ev[1], false); break;
      case 'hn': { const e = G.EnemyMgr.get(ev[1]); if (e && !e.dead) e.showHurt(ev[2], ev[3]); break; }
      case 'es':
        G.Projectiles.spawn({ x: ev[1], y: ev[2], vx: ev[3], vy: ev[4], dmg: ev[5], r: ev[6], life: ev[7],
                              friendly: false, color: '#ff7a9e', vis: G.VFX.forType(ev[8]), mtype: ev[8], cat: ev[9] });
        break;
      case 'c': { const m = mates.get(ev[1]); if (m) G.Combat.ghostCast(m.pl, ev[2], ev[3], ev[4], ev[5], ev[6], ev[7]); break; }
      case 'item': api.item(ev[1]); break;
      case 'pk': G.Pickups.addRemote(ev[1], ev[2], ev[3], ev[4], ev[5]); break;
      case 'pc': G.Pickups.removeId(ev[1]); break;
      case 'mag': G.Pickups.pullAll(); G.FX.ring(local.x, local.y, 10, 420, '#ff9ed8', 0.6, 4); break;
      case 'bomb':
        G.FX.ring(ev[1], ev[2], 20, G.Camera.outerRadius(), '#ff7b3d', 0.5, 6);
        if (G.U.dist2(ev[1], ev[2], local.x, local.y) < 500 * 500) G.Camera.kick(0.8);
        G.Audio.sfx('break');
        break;
      case 'pb': G.World.breakAt(ev[1], ev[2]); break;
      case 'say': G.Spawner.say(ev[1], ev[2]); break;
      case 'heal': if (!local.dead) { local.heal(local.maxHp * ev[1], 'grupo'); G.FX.ring(local.x, local.y, 6, 60, '#5fe08a', 0.4, 3); } break;
      case 'lu': if (!ev[2] || ev[2] > seenSeq) { seenSeq = ev[2] || seenSeq; api.levelStart(ev[1]); } break;
      case 'lw': api.waiting(ev[1]); break;
      case 'lr': api.resume(); break;
      case 'hp': lastHo = (ev[1] || []).join('|'); api.hold && api.hold(ev[1]); break;
      case 'ha': hostAway = !!ev[1]; updateAway(); break;
      case 'sh': api.shiny(ev[1]); break;
      case 'ov': { const cb = api.over; const d = ev[1]; end(); cb(d); break; }
      // (Bloque 8) El anfitrión se va y sigue `ev[1]`. Una versión anterior no lo conoce (y se queda esperando).
      case 'nh': if (typeof ev[1] === 'string' && ev[1] !== hostUid && members.some(x => x.uid === ev[1])) takeOver(ev[1], hostUid); break;
      case 'rift': case 'riftx': case 'arena': case 'aw': case 'al': G.Rift.onEvent(ev); break;
      // (26-10-2026) Viaje por la grieta: el anfitrión lo salta ('rk') y dónde aparecen los legendarios ('lgi').
      // (Bloque H de la 1.0) El anfitrión salta la llegada de los legendarios ('lk'). Una versión anterior no lo conoce.
      case 'rk': case 'lgi': case 'lk': G.Rift.onEvent(ev); break;
      // (26-10-2026) Firmas de los jefes: campos y marcas (G.BossSig). Una versión anterior no lo conoce y lo ignora.
      case 'bsg': if (G.BossSig) G.BossSig.onNet(ev[1]); break;
      case 'jd': case 'jk': G.Judgment.onEvent(ev); break;
      case 'wx': G.Weather.onEvent(ev); break;
      case 'ev': G.Events.onNet(ev); break;
      // (1.0, bloque E) Encuentros del mapa: dónde los pone el anfitrión y el santuario de reto. Una versión anterior lo ignora.
      case 'enc': if (G.Encounters) G.Encounters.onNet(ev); break;
      case 'hz': G.Hazards.add(ev[1], true); break;
      // (20-11-2026) Su dueño murió o se le inmovilizó antes de que cayeran: sus avisos se borran (hazards.js cut).
      case 'hzx': if (typeof ev[1] === 'number' && G.Hazards.cut) G.Hazards.cut(ev[1]); break;
      case 'fxr':
        if (typeof ev[4] === 'string') G.FX.ring(num(ev[1], 0, -1e6, 1e6), num(ev[2], 0, -1e6, 1e6), 8, num(ev[3], 8, 0, 2000), ev[4], 0.5, 3);
        break;
    }
  }

  // ---------------- ganchos que llaman los módulos del juego ----------------

  /**
   * Tu ataque: los demás lo repiten como fantasma. Con pasivos (Amplitud...) o
   * una variante (1 = escudo que para un golpe) van dos campos más al final;
   * una versión vieja los ignora.
   */
  function cast(pl, m, variant = 0) {
    if (!active || pl !== local) return;
    const ev = host ? ['c', me, m.id, m.lvl, r2(pl.aim), m.evolved ? 1 : 0] : ['c', m.id, m.lvl, r2(pl.aim), m.evolved ? 1 : 0];
    const pas = passOut(pl.pass);
    if (pas || variant) ev.push(pas, variant ? 1 : 0);
    if (host) emit(ev); else outEv.push(ev);
  }

  /** Pasivos para la red: [área·100, duración·100, cantidad, propulsión·100], o 0 si no hay. */
  function passOut(P) {
    if (!P || (P.area === 1 && P.dur === 1 && !P.amt && P.pspd === 1)) return 0;
    return [Math.round(P.area * 100), Math.round(P.dur * 100), P.amt | 0, Math.round(P.pspd * 100)];
  }
  /** Los de un invitado, antes de repetirlos a los demás: 4 números con tope (los valida ghostCast). */
  const passIn = v => (Array.isArray(v) ? v.slice(0, 4).map(x => num(x, 0, 0, 1000)) : 0);

  // invitado
  function hit(e, d, color, dx, dy, knock) { outEv.push(['h', e.id, d, color, r1(dx), r1(dy), knock || 0]); }
  function status(e, kind, val) { outEv.push(['s', e.id, kind, val]); }

  // anfitrión
  function hurtShown(e, d, color) { emitNear(['hn', e.id, d, color], e.x, e.y, hitFrom); }
  // (11.º campo, 23-10-2026: campeón, más grande y con aura. Una versión vieja no lo lee y lo ve normal.)
  function enemyAdded(e) {
    emit(['ne', e.id, e.dex, r1(e.x), r1(e.y), e.boss ? 1 : 0, e.shiny ? 1 : 0, Math.ceil(e.maxHp), r2(e.dmg), e.behavior, e.champ ? 1 : 0]);
  }
  function enemyGone(e, died) { emit([died ? 'ed' : 'eg', e.id]); }
  function enemyShot(p, type) { emit(['es', r1(p.x), r1(p.y), r1(p.vx), r1(p.vy), r2(p.dmg), p.r, p.life, type, p.cat]); }
  function pickupAdded(o) { emit(['pk', o.id, o.kind, r1(o.x), r1(o.y), o.value]); }
  function pickupGone(id) { emit(['pc', id]); }
  function say(text, secs) { emit(['say', text, secs]); }

  function propBroken(p) {
    if (host) emit(['pb', p.tx, p.ty]);
    else outEv.push(['pb', p.tx, p.ty]);
  }

  /** Anfitrión: alguien ha cogido un objeto. Devuelve true si es para ti. */
  function collected(p, who) {
    emit(['pc', p.id]);
    if (p.kind === 'magnet') emit(['mag']);
    if (p.kind === 'bomb') emit(['bomb', r1(who.x), r1(who.y)]);
    if ((p.kind === 'heal' || p.kind === 'item') && who !== local) {
      const m = mates.get(who.uid);
      if (m) m.q.push(p.kind === 'heal' ? ['heal', 0.3] : ['item', p.value]);
    }
  }

  function shinyCaught(e) { emit(['sh', e.dex]); }

  // ---------------- subida de nivel compartida ----------------

  function levelStart(level) {
    waiting = new Set([me]);
    // (A quien no responde no se le espera: si vuelve, se le añade al llegar su envío.)
    for (const m of mates.values()) if (m.connected && !m.away) waiting.add(m.uid);
    levelSeq++; levelNow = level;
    emit(['lu', level, levelSeq]);
    flushAll();
    api.levelStart(level);
    sendWaiting();
  }

  function nameOf(u) { return u === me ? (G.Social.me ? G.Social.me.name : 'Tú') : (mates.get(u) || {}).name || '?'; }

  function sendWaiting() {
    const names = [...waiting].map(nameOf);
    emit(['lw', names]);
    api.waiting(names);
  }

  /** Alguien ha elegido carta (anfitrión). */
  function picked(u) {
    if (!waiting.delete(u)) return;
    if (waiting.size) { sendWaiting(); return; }
    emit(['lr']);
    flushAll();
    api.resume();
  }

  // ---------------- fusiones: pausa para todos ----------------
  // Mientras alguien elige qué movimientos fusiona (vínculo de un legendario),
  // la partida se para para todos, como con las cartas de nivel.

  function holdNames() { return [...holds].map(nameOf); }

  /** Anfitrión: `u` empieza a elegir. */
  function holdOn(u) {
    if (slowHold.has(u) || holds.has(u)) return;           // (ya no se le espera en esta elección / ya contado)
    holds.add(u); holdAt.set(u, performance.now());
    emit(['hp', holdNames()]); flushAll();
    api.hold && api.hold(holdNames());
  }

  /** Anfitrión: `u` ha terminado (o se ha ido). */
  function holdOff(u) {
    if (!holds.delete(u)) return;
    holdAt.delete(u);
    emit(['hp', holdNames()]); flushAll();
    api.hold && api.hold(holdNames());
  }

  /** Tú empiezas / terminas de elegir fusión. */
  function holdStart() { if (host) holdOn(me); else { outEv.push(['hs']); flushClient(true); } }
  function holdEnd() { if (host) holdOff(me); else { outEv.push(['he']); flushClient(true); } }

  /** Has elegido tu carta. */
  function localPicked() {
    if (host) picked(me);
    else { doneSeq = seenSeq; outEv.push(['lp']); flushClient(true); }
  }

  /** Anfitrión: se acabó para todos. */
  function over(data) {
    emit(['ov', data]);
    flushAll();
    end();
  }

  return {
    ANIMS, COLORS, begin, end, leave, keeps, tick, players, puppets, xpFactor, scaleRate, scale,
    cast, hit, status, hurtShown, enemyAdded, enemyGone, enemyShot, pickupAdded, pickupGone, say,
    propBroken, collected, shinyCaught, levelStart, localPicked, over, holdStart, holdEnd,
    /** Anfitrión: evento para todos. Invitado: evento para el anfitrión. */
    broadcast(ev) { emit(ev); },
    toHost(ev) { if (active && !host) { outEv.push(ev); flushClient(true); } },
    mate(u) { return mates.get(u); },
    get mates() { return [...mates.values()]; },
    get members() { return members; },
    get active() { return active; },
    get isHost() { return active && host; },
    /** Anfitrión: de quién es el golpe que se está aplicando (uid; el director cuenta quién pega a cada enemigo). */
    get hitter() { return hitFrom || me; },
    get local() { return local; }
  };
})();
