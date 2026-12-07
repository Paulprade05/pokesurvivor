/* ============ events.js — eventos a mitad de partida y duendes del tesoro ============
 *
 * Cada 4-5 minutos (nunca con un jefe vivo ni en la grieta) pasa uno de estos:
 *
 *   horde   Horda de un tipo: 30 s en los que todos los que salen son de un
 *           mismo tipo (si tu tipo les gana, es tu momento)
 *   gold    Hora dorada: 30 s de enemigos dorados que dan el doble de
 *           experiencia y a veces sueltan monedas
 *   lost    Pokémon perdido: lo tocas, te sigue y lo llevas hasta la marca.
 *           Los enemigos le hacen daño; si cae (o tardas más de 2 min), se va.
 *           Premio: cura la mitad de la vida, monedas, un ticket y, 1 de cada
 *           5 veces, se une a tu colección.
 *
 * Duendes del tesoro (1-2 por partida, ver Enemy behavior 'thief'): un
 * Meowth cargado de monedas (o, 1 de cada 4, un Gholdengo con muchas más; antes de la 2.0, un ticket ×10)
 * que huye y se escapa a los 15 s si no lo atrapas.
 *
 * Cooperativo: decide el anfitrión y avisa con 'ev' (ver coop.js). Todos ven lo
 * mismo y el premio es para todos.
 *
 * (1.5, bloque N, 07-12-2026; el dueño: «no quiero que nada tenga un tiempo minimo de salida salvo los jefes o las grietas el
 *  resto quiero que tenga una posicion fija y yo los tenga que encontrar por el mapa») El Pokémon perdido y los Pokémon con
 *  monedas ya no salen por tiempo: esperan desde el minuto 0 en sus sitios fijos (G.Encounters.spots, de la semilla: lost y
 *  thief, 3 de cada). El perdido, quieto con su «!» hasta que lo tocas: entonces te sigue (uno a la vez) y tienes LOST_TIME s
 *  para llevarlo a su marca. El de las monedas, dormido hasta que alguien se acerca a THIEF_WAKE: entonces huye THIEF_LIFE s.
 *  Cada sitio, una vez. En grupo, el anfitrión decide y lo dice ('lu' / 'tu' con el número del sitio). La horda y la hora
 *  dorada no son lugares: siguen cada 4-5 minutos.
 */
G.Events = (() => {
  const EVERY = [240, 300], DUR = 30, LOST_TIME = 120;
  const THIEF_LIFE = 15, THIEF_WAKE = 320, THIEF_GOLD = 0.25;
  const authority = () => !G.Coop.active || G.Coop.isHost;

  let nextT = 0, cur = null, last = null;
  const anims = new Map();   // (bloque N) los que esperan en su sitio: id del sitio -> Animator
  let lost = null;      // { dex, name, x, y, hp, maxHp, state, follow, tx, ty, t, anim, r, hitCd, netT, grant }

  function reset() {
    nextT = G.U.rand(EVERY[0], EVERY[1]);
    cur = null; last = null; lost = null; anims.clear();
  }

  // ---------------- sitios fijos (1.5, bloque N) ----------------
  /** Los sitios de G.Encounters (lost / thief): { id, type, x, y, k, used }. */
  const spots = () => { const s = G.Encounters && G.Encounters.spots; return Array.isArray(s) ? s : []; };
  const lostPool = () => G.DEX.filter(p => p.rarity <= 3 && !p.leg && G.SPRITE_META[p.dex] && !G.Sprites.hovers(p.dex));
  /** Qué Pokémon espera en un sitio (sale de su número k: igual en todos los ordenadores). */
  function spotDex(s) {
    if (s.dex) return s.dex;
    if (s.type === 'thief') return (s.dex = s.k < THIEF_GOLD ? 1000 : 52);
    const pool = lostPool();
    return (s.dex = pool.length ? pool[Math.floor(s.k * pool.length) % pool.length].dex : 25);
  }
  function animOf(s) {
    let a = anims.get(s.id);
    if (!a) { G.Sprites.preload([spotDex(s)]); a = new G.Sprites.Animator(spotDex(s), 1); a.dir = 0; anims.set(s.id, a); }
    return a;
  }
  /** Cada fotograma: los que esperan (su animación) y, quien manda, si alguien toca al perdido o despierta al de las monedas. */
  function spotsTick(dt, players, time) {
    const alive = players.filter(p => !p.dead);
    for (const s of spots()) {
      if (s.used || (s.type !== 'lost' && s.type !== 'thief')) continue;
      if (G.Camera.sees && G.Camera.sees(s.x, s.y, 120)) { const a = animOf(s); a.update(dt); a.loop('Idle'); }
      if (!authority()) continue;
      if (s.type === 'lost') {
        if (lost) continue;                                // uno a la vez: los demás esperan
        const r = G.Sprites.bodyRadius(spotDex(s));
        const p = alive.find(o => G.U.dist2(o.x, o.y, s.x, s.y) < (o.r + r + 18) ** 2);
        if (p && takeLost(s, p)) { s.used = true; if (G.Coop.isHost) G.Coop.broadcast(['ev', 'lu', s.id]); }
      } else if (!G.EnemyMgr.bossAlive() && alive.some(o => G.U.dist2(o.x, o.y, s.x, s.y) < THIEF_WAKE * THIEF_WAKE)) {
        s.used = true;
        spawnThief(players, time, s);
        if (G.Coop.isHost) G.Coop.broadcast(['ev', 'tu', s.id]);
      }
    }
  }
  /** Lo tocas: te sigue y su marca sale a 700-850 de él. */
  function takeLost(s, p) {
    let to = null;
    for (let i = 0; i < 30 && !to; i++) {
      const a = Math.random() * 6.2832, d = G.U.rand(700, 850);
      const x = s.x + Math.cos(a) * d, y = s.y + Math.sin(a) * d * 0.85;
      if (G.World.isFree(x, y, 30) && !(G.World.outside && G.World.outside(x, y, 300))) to = [x, y];
    }
    if (!to) return false;
    makeLost({ dex: spotDex(s), x: s.x, y: s.y, tx: to[0], ty: to[1], state: 'follow', follow: p, hp: 100, grant: Math.random() < 0.2 });
    say('¡' + lost.name + ' te sigue! Llévalo a la marca verde', 3, '#7dffb0');
    G.Audio.sfx('confirm');
    return true;
  }

  // ---------------- ciclo ----------------

  function update(dt, players, time) {
    // En la grieta y en la Sentencia el evento espera a que volváis: antes la
    // horda y la hora dorada se gastaban sin enemigos y el Pokémon perdido se
    // cansaba (o se iba andando hacia la arena).
    if (G.Rift.inArena || G.Judgment.active) return;
    if (cur) {
      cur.t += dt;
      if (cur.id !== 'lost' && cur.t >= cur.dur && authority()) end();
    }
    if (lost) lostTick(dt, players);
    spotsTick(dt, players, time);
    if (!authority()) return;

    if (cur) return;
    nextT -= dt;
    if (nextT > 0) return;
    if (G.EnemyMgr.bossAlive()) { nextT = 10; return; }
    nextT = G.U.rand(EVERY[0], EVERY[1]);
    const ids = ['horde', 'gold'].filter(id => id !== last);     // (bloque N: el perdido ya no va por tiempo)
    start(G.U.pick(ids), time, players);
  }

  function start(id, time, players) {
    last = id;
    if (id === 'horde') {
      const types = G.Enemies.hordeTypes(time);
      if (!types.length) return start('gold', time, players);
      const type = G.U.pick(types);
      const defs = G.Enemies.hordeDefs(type, time);
      G.Sprites.preload(defs.map(d => d.dex));
      cur = { id, t: 0, dur: DUR, type, defs };
      G.Spawner.burst(Math.round(6 * G.Coop.scaleRate(players.length)));
    } else {
      cur = { id: 'gold', t: 0, dur: DUR };
      for (const e of G.EnemyMgr.all()) if (!e.remote) e.makeGolden();
    }
    announce();
    if (G.Coop.isHost) G.Coop.broadcast(['ev', 's', id, cur.type || '']);
  }

  function announce() {
    if (!cur) return;
    if (cur.id === 'horde') say('¡Horda de tipo ' + G.U.TYPE_NAME[cur.type] + '!', 3, G.U.TYPE_COLOR[cur.type]);
    else say('¡Hora dorada! Doble de experiencia', 3, '#ffd23f');
    G.Audio.sfx(cur.id === 'gold' ? 'shiny' : 'surge');
  }

  // (Con su color en el borde de la chapa del aviso: ver G.Spawner.say.)
  function say(text, secs, col) { G.Spawner.say(text, secs, true, col ? { col } : null); }

  function end() {
    if (!cur) return;
    cur = null;
    if (G.Coop.isHost) G.Coop.broadcast(['ev', 'e']);
  }

  /** Lo que sale durante una horda (lo usa G.Enemies.bagAt). */
  function bag() { return cur && cur.id === 'horde' && cur.defs.length ? cur.defs : null; }

  // ---------------- duende del tesoro ----------------

  const THIEF = { col: '#F2C35A' };

  /** at: su sitio fijo (bloque N; sin él, cerca de un jugador: sólo para pruebas). */
  function spawnThief(players, time, at = null) {
    const dex = at ? spotDex(at) : Math.random() < THIEF_GOLD ? 1000 : 52, gold = dex === 1000;
    const mon = G.DEX_BY[dex];
    if (!mon || !G.SPRITE_META[dex]) return;
    const pl = G.U.pick(players.filter(p => !p.dead).length ? players.filter(p => !p.dead) : players);
    G.Sprites.preload([dex]);
    // (Cooperativo: vida ×N, como todos los enemigos; G.Coop.scale.)
    const def = { dex, name: mon.name, behavior: 'thief', hp: Math.round(60 * (1 + time / 95) * (gold ? 1.5 : 1) * G.Coop.scale(players.length)),
                  spd: 92, dmg: 0, xp: 10, loot: gold ? 'gold' : 'coins' };
    for (let i = 0; i < 12; i++) {
      const a = Math.random() * 6.2832, d = G.U.rand(230, 300);
      const x = at && !i ? at.x : pl.x + Math.cos(a) * d, y = at && !i ? at.y : pl.y + Math.sin(a) * d * 0.8;
      if (!G.World.isFree(x, y, 14)) continue;
      const e = new G.Enemy(def, x, y, { hp: 1, spd: 1, dmg: 1 });
      e.life = THIEF_LIFE;
      G.EnemyMgr.add(e);
      G.FX.ring(x, y, 4, 40, '#ffd23f', 0.5, 3);
      G.Spawner.say('¡Un ' + mon.name + ' cargado de monedas! ¡Atrápalo antes de que huya!', 3, false, THIEF);
      G.Audio.sfx('shiny');
      return;
    }
  }

  // ---------------- Pokémon perdido ----------------

  function makeLost(o) {
    const mon = G.DEX_BY[o.dex];
    lost = Object.assign({ name: mon ? mon.name : '', maxHp: 100, t: 0, hitCd: 0, netT: 0, follow: null,
                           anim: new G.Sprites.Animator(o.dex, 1), r: G.Sprites.bodyRadius(o.dex) }, o);
  }

  function lostTick(dt, players) {
    const L = lost;
    L.t += dt;
    L.anim.update(dt);
    if (!authority()) { L.anim.loop(L.moving ? 'Walk' : 'Idle'); return; }

    if (L.state === 'wait') {
      const p = players.find(o => !o.dead && G.U.dist2(o.x, o.y, L.x, L.y) < (o.r + L.r + 18) ** 2);
      if (p) { L.state = 'follow'; L.follow = p; say('¡' + L.name + ' te sigue! Llévalo a la marca verde', 3, '#7dffb0'); G.Audio.sfx('confirm'); }
      L.moving = false;
    } else {
      const p = L.follow && !L.follow.dead ? L.follow : players.find(o => !o.dead) || L.follow;
      const d = G.U.dist(L.x, L.y, p.x, p.y), keep = p.r + L.r + 14;
      L.moving = d > keep;
      if (L.moving) {
        const sp = Math.min(d - keep, Math.max(120, p.spd * 1.15) * dt);
        const [nx, ny] = G.U.norm(p.x - L.x, p.y - L.y);
        L.x += nx * sp; L.y += ny * sp;
        G.World.collide(L);
        L.anim.dir = G.Sprites.dirFromAngle(Math.atan2(ny, nx));
      }
      if (G.U.dist2(L.x, L.y, L.tx, L.ty) < 56 * 56) return rescued();
    }
    L.anim.loop(L.moving ? 'Walk' : 'Idle');

    // Los enemigos que lo tocan le hacen daño.
    if ((L.hitCd -= dt) <= 0) {
      const hits = G.EnemyMgr.queryCircle(L.x, L.y, L.r).filter(e => !e.dead && e.behavior !== 'thief');
      if (hits.length) {
        L.hitCd = 0.5;
        L.hp -= Math.min(30, hits.reduce((a, e) => a + 4 + e.dmg * 0.12, 0));
        L.flash = 0.1;
        G.FX.burst(L.x, L.y - 10, '#ff5f6d', 4, 60);
        if (L.hp <= 0) return gone('¡' + L.name + ' se ha asustado y ha huido…!');
      }
    }
    if (L.flash > 0) L.flash -= dt;
    if (L.t > LOST_TIME) return gone(L.name + ' se ha cansado de esperar y se ha ido…');   // (bloque N: desde que te sigue)

    if (G.Coop.isHost && (L.netT -= dt) <= 0) {
      L.netT = 0.1;
      G.Coop.broadcast(['ev', 'lp', L.dex, Math.round(L.x), Math.round(L.y), Math.round(L.hp), L.state === 'follow' ? 1 : 0,
                        Math.round(L.tx), Math.round(L.ty), L.anim.dir, L.moving ? 1 : 0]);
    }
  }

  function rescued() {
    const L = lost;
    for (let i = 0; i < 12; i++) G.Pickups.drop('coin', L.tx + G.U.rand(-40, 40), L.ty + G.U.rand(-30, 30), 5);
    // (2.0, bloque 5: antes también un ticket; ahora sus 25 monedas, systems/tickets.js.)
    for (let i = 0; i < 5; i++) G.Pickups.drop('coin', L.tx + G.U.rand(-30, 30), L.ty + G.U.rand(-22, 22), 5);
    if (G.Coop.isHost) G.Coop.broadcast(['ev', 'rw', L.dex, L.grant ? 1 : 0]);
    reward(L.dex, L.grant);
    lost = null;
  }

  /** En cada ordenador: cura, y si toca, el Pokémon se une a tu colección. */
  function reward(dex, grant) {
    const pl = G.Game.player;
    if (pl && !pl.dead) { pl.heal(pl.maxHp * 0.5, 'suceso'); G.FX.ring(pl.x, pl.y, 6, 70, '#5fe08a', 0.5, 3); }
    const name = (G.DEX_BY[dex] || {}).name || '';
    G.FX.burst(lost ? lost.tx : pl.x, lost ? lost.ty - 10 : pl.y, '#7dffb0', 24, 180);
    G.Audio.sfx('legend');
    if (grant && G.onRescue) G.onRescue(dex, name);
    else say('¡Has llevado a ' + name + ' a casa! Te lo agradece', 3.2, '#7dffb0');
  }

  function gone(msg) {
    if (G.Coop.isHost) G.Coop.broadcast(['ev', 'lx', msg]);
    say(msg, 3);
    lost = null;
  }

  // ---------------- red ----------------

  function onNet(ev) {
    switch (ev[1]) {
      case 's': cur = { id: ev[2], t: 0, dur: ev[2] === 'lost' ? Infinity : DUR, type: ev[3] || null }; break;
      case 'e': cur = null; break;
      case 'lp': {
        const [, , dex, x, y, hp, follow, tx, ty, dir, moving] = ev;
        if (!lost || lost.dex !== dex) makeLost({ dex, x, y, tx, ty, hp, state: follow ? 'follow' : 'wait' });
        Object.assign(lost, { x, y, hp, tx, ty, moving: !!moving, state: follow ? 'follow' : 'wait' });
        lost.anim.dir = dir;
        break;
      }
      case 'rw': reward(ev[2], !!ev[3]); lost = null; break;
      case 'lx': say(ev[2], 3); lost = null; break;
      // (Bloque N) El anfitrión: el perdido de ese sitio ya te sigue / el de las monedas de ese sitio ha despertado.
      case 'lu': case 'tu': { const s = spots().find(o => o.id === ev[2]); if (s) s.used = true; break; }
    }
  }

  // ---------------- dibujo ----------------

  /** (Bloque N) Los que esperan en su sitio y se ven: el perdido con su «!» y el de las monedas con una moneda que bota. */
  function waiting() {
    const out = [], now = performance.now() / 1000;
    for (const s of spots()) {
      if (s.used || (s.type !== 'lost' && s.type !== 'thief') || !(G.Camera.sees && G.Camera.sees(s.x, s.y, 120))) continue;
      const a = animOf(s), dex = spotDex(s);
      out.push({ x: s.x, y: s.y, r: G.Sprites.bodyRadius(dex), draw(ctx) {
        G.Sprites.drawShadow(ctx, dex, s.x, s.y, 1);
        a.draw(ctx, s.x, s.y, {});
        const by = s.y - G.Sprites.bodyHeight(dex, 1) - 14 - Math.abs(Math.sin(now * 5 + s.id)) * 6;
        if (s.type === 'thief') { G.Icons.draw(ctx, 'coin', Math.round(s.x - 8), Math.round(by - 12), 16); return; }
        ctx.save();
        ctx.font = '700 16px Grenze,"Segoe UI",system-ui,sans-serif'; ctx.textAlign = 'center'; ctx.lineJoin = 'round';
        ctx.lineWidth = 4; ctx.strokeStyle = 'rgba(4,10,6,.9)'; ctx.strokeText('!', s.x, by);
        ctx.fillStyle = '#7dffb0'; ctx.fillText('!', s.x, by);
        ctx.restore();
      } });
    }
    return out;
  }

  /** El Pokémon perdido y la marca, para ordenarlos por Y con el resto (y, bloque N, los que esperan en su sitio). */
  function drawables() {
    if (!lost) return waiting();
    const L = lost;
    const now = performance.now() / 1000;
    // (1.5, bloque A: parpadeo) Los dos, con su x y su y de verdad: el dibujo con perspectiva (game.js, place) los usa para
    //  ponerlos en la pantalla; sin x salían con la colocación de lo dibujado antes (o no se veían). La marca va «flat»:
    //  game.js la ordena debajo de todo (antes con y - 4000, que en 3D la ponía 4000 más arriba, fuera de la pantalla).
    const goal = {
      x: L.tx, y: L.ty, flat: true,      // en el suelo, debajo de todo
      draw(ctx) {
        const k = 0.5 + Math.sin(now * 4) * 0.5;
        ctx.save();
        ctx.globalAlpha = 0.25 + k * 0.15;
        ctx.fillStyle = '#5fe08a';
        ctx.beginPath(); ctx.ellipse(L.tx, L.ty, 56, 40, 0, 0, 6.2832); ctx.fill();
        ctx.globalAlpha = 0.9;
        ctx.strokeStyle = '#7dffb0'; ctx.lineWidth = 2; ctx.setLineDash([6, 5]);
        ctx.beginPath(); ctx.ellipse(L.tx, L.ty, 56, 40, 0, 0, 6.2832); ctx.stroke();
        ctx.restore();
        G.Icons.draw(ctx, 'heart', Math.round(L.tx - 8), Math.round(L.ty - 30 - k * 6), 16);
      }
    };
    const mon = {
      x: L.x, y: L.y, r: L.r,
      draw(ctx) {
        ctx.save();
        ctx.globalAlpha = 0.3;
        ctx.fillStyle = '#7dffb0';
        ctx.beginPath(); ctx.ellipse(L.x, L.y, L.r * 1.5, L.r * 0.6, 0, 0, 6.2832); ctx.fill();
        ctx.restore();
        G.Sprites.drawShadow(ctx, L.dex, L.x, L.y, 1);
        L.anim.draw(ctx, L.x, L.y, { flash: L.flash > 0 });
        const h = G.Sprites.bodyHeight(L.dex, 1);
        if (L.state === 'wait') {
          // "!" que bota encima: está esperando a que lo toques.
          const by = L.y - h - 14 - Math.abs(Math.sin(now * 5)) * 6;
          ctx.save();
          ctx.font = '700 16px Grenze,"Segoe UI",system-ui,sans-serif'; ctx.textAlign = 'center';
          ctx.lineJoin = 'round';
          ctx.lineWidth = 4; ctx.strokeStyle = 'rgba(4,10,6,.9)'; ctx.strokeText('!', L.x, by);
          ctx.fillStyle = '#7dffb0'; ctx.fillText('!', L.x, by);
          ctx.restore();
        }
        const w = 30, y = L.y - h - 6;
        ctx.fillStyle = 'rgba(0,0,0,.6)'; ctx.fillRect(L.x - w / 2, y, w, 3.4);
        ctx.fillStyle = '#5fe08a'; ctx.fillRect(L.x - w / 2, y, w * Math.max(0, L.hp / L.maxHp), 3.4);
      }
    };
    return [goal, mon, ...waiting()];
  }

  /** ¿Hay cuenta atrás de un evento en pantalla? (hud.js le guarda su sitio en la pila de arriba) */
  function hasPill() { return !!cur && cur.id !== 'lost' && !G.Rift.inArena && !G.Judgment.active; }

  /**
   * Flecha en el borde hacia el Pokémon perdido (o hacia la marca, si ya te sigue) y
   * la cuenta atrás de la horda o la hora dorada. py: la línea de su chapa (la
   * pone hud.js, en la pila de arriba, debajo del reloj y de los jefes).
   */
  function drawHud(ctx, w, h, pl, F, py = 112) {
    if (G.Rift.inArena || G.Judgment.active) return;     // en pausa (ver update)
    const cam = G.Camera;
    if (lost) {
      const L = lost, to = L.state === 'wait' ? [L.x, L.y - 10] : [L.tx, L.ty];
      edgeArrow(ctx, w, h, cam, to[0], to[1], '#7DFFB0', (L.state === 'wait' ? L.name : 'Marca') + ' · ' +
                Math.round(G.U.dist(pl.x, pl.y, to[0], to[1]) / 32) + ' m', F, 'heart');
    }
    for (const e of G.EnemyMgr.all()) {
      if (e.behavior === 'thief' && !e.dead) edgeArrow(ctx, w, h, cam, e.x, e.y - 10, '#F2C35A', e.name, F, 'coin');
    }
    if (hasPill()) {
      // Cuenta atrás en una chapa redonda del color del evento (estilo de hud.js).
      const left = Math.max(0, Math.ceil(cur.dur - cur.t));
      const txt = (cur.id === 'gold' ? 'HORA DORADA' : 'HORDA ' + G.U.TYPE_NAME[cur.type].toUpperCase()) + ' · ' + left + ' s';
      ctx.save();
      G.HUD.pill(ctx, txt, w, py, cur.id === 'gold' ? '#F2C35A' : G.U.TYPE_COLOR[cur.type] || '#fff', 12 * (G.HUD.lay.k || 1));
      ctx.restore();
    }
  }

  /** Flecha del borde (chapa redonda con punta, como las de hud.js) con un icono y el nombre. */
  function edgeArrow(ctx, w, h, cam, x, y, col, label, F, icon) {
    const { x: sx, y: sy } = cam.toScreen(x, y);   // (con Ultra, con la perspectiva)
    if (sx > 0 && sx < w && sy > 0 && sy < h) return;
    // (Lejos de la muesca, sin pisar el HUD ni las otras flechas: ver G.HUD.place.)
    const M = 44, p = G.HUD.place(G.HUD.edgeX(sx, M, w), G.HUD.edgeY(sy, M + 70, h - M - 80), w, h);
    const ex = p.x, ey = p.y;
    const a = Math.atan2(sy - ey, sx - ex), ca = Math.cos(a), sa = Math.sin(a);
    const pulse = 0.65 + Math.sin(performance.now() / 160) * 0.35;
    ctx.save();
    ctx.translate(ex, ey);
    G.HUD.arrow(ctx, a, col, 15, pulse);
    if (G.HUD.lay.cmp) G.Icons.draw(ctx, icon, -8, -8, 16); else G.Icons.draw(ctx, icon, -9, -9, 18);
    ctx.font = F(600, G.HUD.lay.cmp ? 11 : 12);
    ctx.textAlign = ca > 0.3 ? 'right' : ca < -0.3 ? 'left' : 'center';
    G.HUD.outlined(ctx, label, -ca * 28, -sa * 26 + 4, col, 3.5);
    ctx.restore();
  }

  return {
    reset, update, bag, onNet, drawables, drawHud, hasPill,
    get golden() { return !!cur && cur.id === 'gold'; },
    get current() { return cur ? cur.id : null; },
    /** (1.5, bloque L) El Pokémon perdido, para el mapa de la pausa: { dex, x, y, tx, ty (su marca), follow } o null. */
    get lostAt() { return lost && { dex: lost.dex, x: lost.x, y: lost.y, tx: lost.tx, ty: lost.ty, follow: lost.state === 'follow' }; },
    /** Para pruebas. */
    debugStart(id) { start(id, G.Game.st.time, G.Game.everyone()); },
    debugThief() { spawnThief(G.Game.everyone(), G.Game.st.time); },
    _dbg() { return lost && { x: lost.x, y: lost.y, tx: lost.tx, ty: lost.ty, state: lost.state, hp: lost.hp }; }
  };
})();
