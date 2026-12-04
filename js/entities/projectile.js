/* ============ projectile.js — proyectiles y orbes ============
 * Una sola lista para todo lo que vuela: disparos del jugador, disparos
 * enemigos y los orbes que giran alrededor del Pokémon (los orbes son
 * proyectiles con `orb`, anclados al jugador y que vuelven a golpear cada
 * `rehit` segundos).
 *
 * Viven en el plano del SUELO (como los pies de las entidades) y se dibujan
 * elevados G.LIFT unidades con su sombra debajo. Las paredes y los objetos
 * sólidos los paran (ver combat.js).
 *
 * Familias del 22-10-2026: `grav` (parábola, van por el aire: `air`, sin
 * sombra), `curl` (aspas en espiral), `ricochet` (rebota en una caja
 * alrededor de su dueño y vuelve a golpear cada `rehit` s) y `sway` (la
 * lluvia, que cae con vaivén). `alpha`: algo transparentes (la lluvia).
 *
 * Ataques únicos (26-10-2026, ver el motor común en combat.js), todo opcional: `upd3(p, dt)`
 * antes de moverse (lo que cambia su rumbo o su tamaño), `upd(p, dt)` después de moverse (su
 * trayectoria propia), los dos con true = se acaba; `end(p)` al acabar su vida; `still`
 * (quieto un momento); `drawFn(ctx, p, alpha)` su propio dibujo y `ds`, la escala a la que
 * se dibuja (0 o sin poner: la de siempre).
 */
G.Projectiles = (() => {
  let list = [];
  let nextId = 1;

  function clear() { list = []; }
  function all() { return list; }

  /** Proyectil del jugador. */
  function spawn(o) {
    const p = Object.assign({
      id: nextId++, x: 0, y: 0, vx: 0, vy: 0,
      dmg: 10, r: 6, life: 1.4, t: 0,
      pierce: 0, hits: null, friendly: true,
      color: '#fff', homing: 0, slow: 0, burn: 0, poison: 0, knock: 0,
      orb: false, rehit: 0.34, hitLog: null, phits: null
    }, o);
    // (fps-60, 21-11-2026) phits (los objetos del mapa ya golpeados) se crea al primer golpe a uno (combat.js resolve): casi
    //  ningún disparo toca objetos y era un Set nuevo por disparo.
    list.push(p);
    return p;
  }

  /** Orbe anclado a un jugador (`owner`): vive mientras el movimiento esté activo. */
  function spawnOrb(o) {
    return spawn(Object.assign({
      orb: true, life: Infinity, pierce: Infinity, hitLog: new Map()
    }, o));
  }

  /** Borra los orbes de un jugador (o todos) al cambiar de movimiento activo. */
  function clearOrbs(owner) { list = list.filter(p => !p.orb || (owner && p.owner !== owner)); }

  function update(dt, player, enemies) {
    for (let i = list.length - 1; i >= 0; i--) {
      const p = list[i];
      p.t += dt;

      if (p.orb) {
        // Gira alrededor de su jugador.
        const o = p.owner || player;
        p.oa += p.ospeed * dt;
        p.x = o.x + Math.cos(p.oa) * p.orad;
        p.y = o.y + Math.sin(p.oa) * p.orad * 0.7;
        continue;
      }

      // (end: lo que hace al acabar su vida; upd3: lo suyo antes de moverse —ataques únicos, combat.js—.)
      if (p.t >= p.life) { if (p.end) p.end(p); list.splice(i, 1); continue; }
      if (p.upd3 && p.upd3(p, dt) === true) { list.splice(i, 1); continue; }
      if (p.still) { p.px = p.x; p.py = p.y; continue; }        // (quieto un momento: Meteoros)

      // Bumerán: a los `boom` segundos se da la vuelta (y puede volver a
      // golpear a los mismos) y vuelve a su dueño; al llegar, desaparece.
      if (p.boom) {
        const o = p.owner || player;
        if (!p.back && p.t >= p.boom) { p.back = true; p.hits = new Set(); }
        if (p.back) {
          const [dx, dy] = G.U.norm(o.x - p.x, o.y - p.y);
          p.vx = G.U.damp(p.vx, dx * p.bsp, 7, dt);
          p.vy = G.U.damp(p.vy, dy * p.bsp, 7, dt);
          if (G.U.dist2(p.x, p.y, o.x, o.y) < (o.r + 8) ** 2) { list.splice(i, 1); continue; }
        }
      }

      // Parábola (lob): cae con gravedad (en pantalla, +y).
      if (p.grav) p.vy += p.grav * dt;
      // Lluvia (dusting): vaivén a los lados mientras cae (los que persiguen, no).
      if (p.sway != null && !p.homing) p.vx = 30 * Math.sin(4 * p.t + p.sway);
      // Aspas (cross): la velocidad gira curl rad/s (espiral en sentido horario).
      if (p.curl) {
        const c = Math.cos(p.curl * dt), s = Math.sin(p.curl * dt), vx = p.vx;
        p.vx = vx * c - p.vy * s; p.vy = vx * s + p.vy * c;
      }

      // Teledirigido: curva la velocidad hacia el enemigo más cercano.
      // (La carambola, sólo a los de cerca: si no, se pegaba al borde de su caja.)
      if (p.homing > 0 && p.friendly) {
        const tg = nearest(enemies, p.x, p.y, p.ricochet ? 150 : 340);
        if (tg) {
          const [dx, dy] = G.U.norm(tg.x - p.x, tg.cy() - p.y);
          const sp = Math.hypot(p.vx, p.vy);
          p.vx = G.U.damp(p.vx, dx * sp, p.homing, dt);
          p.vy = G.U.damp(p.vy, dy * sp, p.homing, dt);
        }
        // La carambola no se frena al girar (si no, a los 3 s apenas se movía).
        if (p.ricochet && p.spd) {
          const s = Math.hypot(p.vx, p.vy);
          if (s > 1) { p.vx *= p.spd / s; p.vy *= p.spd / s; }
        }
      }

      p.px = p.x; p.py = p.y;          // para la colisión barrida (ver combat.js)
      if (p.vis && p.vis.trail && G.Camera.sees(p.x, p.y, 20)) {
        p.trailT = (p.trailT || 0) - dt;
        if (p.trailT <= 0) { p.trailT = 0.04; G.FX.trail(p.vis.trail, p.vis.pal, p.x, p.y - G.LIFT, p.vx, p.vy); }
      }
      if (p.ricochet) ricochet(p, dt, player);
      else {
        p.x += p.vx * dt;
        p.y += p.vy * dt;
      }
      // Trayectoria propia (ataques únicos, combat.js: onda, péndulo, botes...). true = se acaba.
      if (p.upd && p.upd(p, dt)) { list.splice(i, 1); continue; }
      // (1.5, bloque K) Fuera del mapa, se acaba (los que cruzan paredes no salen por el borde).
      if (G.World.outside(p.x, p.y)) { list.splice(i, 1); continue; }

      // Fuera de la vista con margen generoso -> se descarta.
      // (Zoom: con la vista sin zoom, así con cualquier zoom llegan igual de lejos.)
      if (!(G.Camera.seesBase ? G.Camera.seesBase(p.x, p.y, 260) : G.Camera.sees(p.x, p.y, 260))) { list.splice(i, 1); continue; }
    }
  }

  /** ¿Para a una carambola? Las paredes y los objetos sólidos que no se rompen. */
  function hard(x, y, r) {
    const b = G.World.projectileBlock(x, y, r);
    return b === 'wall' || (!!b && !b.destructible);
  }

  /**
   * Carambola (ricochet): avanza rebotando en las paredes y en los bordes de una
   * caja fija de ±box alrededor de su dueño (no depende de la cámara: es igual en
   * todos los aparatos). En cada rebote deja p.bounced para combat.js (chispa,
   * sonido y la explosión de la evolución).
   */
  function ricochet(p, dt, player) {
    const o = p.owner || player, B = p.box || 200;
    let nx = p.x + p.vx * dt, ny = p.y + p.vy * dt, hit = false;
    // Paredes: primero x y luego y. Si ya está dentro de una (la caja se movió), sale sin rebotar.
    if (!hard(p.x, p.y, p.r)) {
      if (hard(nx, p.y, p.r)) { p.vx = -p.vx; nx = p.x; hit = true; }
      if (hard(nx, ny, p.r)) { p.vy = -p.vy; ny = p.y; hit = true; }
    }
    // Bordes de la caja: se devuelve dentro y, si iba hacia fuera, rebota.
    if (nx > o.x + B) { nx = o.x + B; if (p.vx > 0) { p.vx = -p.vx; hit = true; } }
    else if (nx < o.x - B) { nx = o.x - B; if (p.vx < 0) { p.vx = -p.vx; hit = true; } }
    if (ny > o.y + B) { ny = o.y + B; if (p.vy > 0) { p.vy = -p.vy; hit = true; } }
    else if (ny < o.y - B) { ny = o.y - B; if (p.vy < 0) { p.vy = -p.vy; hit = true; } }
    p.x = nx; p.y = ny;
    // Un rebote «cuenta» como mucho cada 0,1 s (en una esquina rebota dos veces seguidas).
    if (hit && p.t - (p.bt || -1) >= 0.1) { p.bt = p.t; p.bounced = true; p.bx = nx; p.by = ny; }
  }

  function nearest(enemies, x, y, maxDist) {
    let best = null, bd = maxDist * maxDist;
    for (const e of enemies) {
      if (e.dead || (G.EnemyAI && G.EnemyAI.hidden(e))) continue;      // (bajo tierra: no vale de blanco)
      const d = G.U.dist2(x, y, e.x, e.cy());
      if (d < bd) { bd = d; best = e; }
    }
    return best;
  }

  function remove(p) {
    const i = list.indexOf(p);
    if (i >= 0) list.splice(i, 1);
  }

  // (fps-60, 21-11-2026) Las opciones de VFX.draw en un objeto reutilizado (VFX.draw no lo guarda): uno nuevo por disparo y
  //  fotograma era lo que más basura hacía con una lluvia de disparos.
  const VO = { angle: 0, alpha: 1, scale: 1, frame: 0 }, HO = { alpha: 1, frame: 0, scale: 1 };
  // Las elipses del lote (x, y, rx, ry, transparencia), en un arreglo que sólo crece.
  // (Se escribe en el bucle, sin llamar a una función por disparo: en V8 cada número con decimales que se pasa a una función
  //  que no se mete en línea va en una caja nueva, y eso era la basura del dibujo de una lluvia de disparos.)
  let OVB = new Float64Array(5 * 512);
  const grow = n => { if ((n + 1) * 5 > OVB.length) { const b = new Float64Array(OVB.length * 2); b.set(OVB); OVB = b; } };

  function draw(ctx) {
    const L = G.LIFT;
    // ¿Se ve? (con su sombra, su halo y lo que sube: G.LIFT): la cuenta de G.Camera.sees, con la vista leída una vez.
    // Lo de fuera de la pantalla no se dibuja.
    const cam = G.Camera, K = cam.persp, f = K ? K / (1 - K) : 0, cw = cam.w, ch = cam.h;
    const vx0 = cam.x - cw / 2 - cw / 2 * f, vx1 = cam.x + cw / 2 + cw / 2 * f, vy0 = cam.y - ch / 2 - ch / 2 * f, vy1 = cam.y + ch / 2;
    const shown = p => { const pad = 60 + L + p.r * 4 * (p.ds || 1); return p.x > vx0 - pad && p.x < vx1 + pad && p.y > vy0 - pad && p.y < vy1 + pad; };
    // «Transparencia de tus ataques»: los tuyos (y su sombra), más suaves; los enemigos, igual.
    const own = G.FX.ownAlpha();
    // (fps-60) Con el motor WebGL2, todas las elipses de una vez (ctx.fillOvals: la misma forma, el mismo orden); con Canvas 2D,
    //  una a una como siempre.
    const ov = typeof ctx.fillOvals === 'function';
    // Sombras primero, todas juntas.
    ctx.fillStyle = 'rgba(0,0,0,.25)';
    let n = 0;
    for (const p of list) {
      if (p.noShadow || !shown(p)) continue;      // va por el aire (parábola): sin sombra
      if (ov) { grow(n); const o = n++ * 5; OVB[o] = p.x; OVB[o + 1] = p.y; OVB[o + 2] = p.r * 0.9; OVB[o + 3] = p.r * 0.38; OVB[o + 4] = p.friendly ? own : 1; continue; }
      ctx.globalAlpha = p.friendly ? own : 1;
      ctx.beginPath(); ctx.ellipse(p.x, p.y, p.r * 0.9, p.r * 0.38, 0, 0, 6.2832); ctx.fill();
    }
    if (n) { ctx.globalAlpha = 1; ctx.fillOvals(OVB, n); }      // (la transparencia de cada una va en el lote)
    ctx.globalAlpha = 1;
    // Los disparos enemigos llevan un aro rojo en el suelo: "esto te hace daño".
    // Con «Avisos de alto contraste», amarillo con borde negro (el rojo sobre la
    // hierba es lo que peor ven los daltónicos).
    const hi = G.Settings.get('hazardHi');
    ctx.fillStyle = hi ? 'rgba(255,225,77,.6)' : 'rgba(255,60,80,.35)';
    if (hi) { ctx.strokeStyle = 'rgba(0,0,0,.85)'; ctx.lineWidth = 1.5; }
    n = 0;
    for (const p of list) {
      if (p.friendly || !shown(p)) continue;
      if (ov && !hi) { grow(n); const o = n++ * 5; OVB[o] = p.x; OVB[o + 1] = p.y; OVB[o + 2] = p.r * 1.5; OVB[o + 3] = p.r * 0.6; OVB[o + 4] = 1; continue; }
      ctx.beginPath(); ctx.ellipse(p.x, p.y, p.r * 1.5, p.r * 0.6, 0, 0, 6.2832); ctx.fill();
      if (hi) ctx.stroke();
    }
    if (n) ctx.fillOvals(OVB, n);
    let glowN = G.Settings.fx > 1 ? (G.Settings.max ? 140 : 70) : 28;
    for (const p of list) {
      // (Ataques únicos: su propio dibujo, p.drawFn(ctx, p, alpha).)
      if (p.drawFn) { p.drawFn(ctx, p, p.friendly ? own : 1); continue; }
      if (!shown(p)) continue;
      const v = p.vis || G.VFX.forType('normal');
      const shape = v.proj;
      // (La lluvia aparece poco a poco: en vertical nace ya dentro de la pantalla.)
      const a = p.orb ? 1 : Math.min(1, (p.life - p.t) * 4, p.sway != null ? p.t * 8 : 1);
      let angle = 0;
      if (G.VFX.isDir(shape)) angle = p.orb ? p.oa + Math.PI / 2 : Math.atan2(p.vy, p.vx);
      else if (G.VFX.spins(shape)) angle = p.t * 9;
      // (Arte animado) Un halo tramado que late debajo: el disparo se lee como luz. Sólo los tuyos y en calidad media o alta.
      // (Pulido 12-11-2026) Ahora es luz de verdad: un halo suave que se suma (G.FX.glowAt), con tope por fotograma.
      if (p.friendly && !p.orb && G.Anim.on && G.Settings.fx > 0) {
        const pc = G.VFX.PAL[v.pal];
        if (glowN-- > 0 && pc) { const R = p.r >= 8 ? (p.ds || 1.5) * 16 : 18; G.FX.glowAt(ctx, p.x, p.y - L, R, R * 0.78, pc[3], 0.5 * a * own); }
        else { HO.alpha = 0.45 * a * own; HO.frame = (p.t * 10) | 0; HO.scale = p.r >= 8 ? 1.25 : 1; G.VFX.draw(ctx, 'halo', v.pal, p.x, p.y - L, HO); }
      }
      // (Los de un movimiento Z, del tamaño de lo que golpean: las bolas de fuego gigantes se ven gigantes.)
      VO.angle = angle; VO.alpha = (p.friendly ? a * own : a) * (p.alpha || 1);
      VO.scale = p.ds || (p.r >= 8 ? (p.src && p.src.z ? Math.max(1.5, p.r / 6) : 1.5) : 1); VO.frame = Math.floor(p.t * 12);
      G.VFX.draw(ctx, shape, v.pal, p.x, p.y - L, VO);
    }
  }

  return { clear, all, spawn, spawnOrb, clearOrbs, update, remove, draw, nearest,
           get count() { return list.length; } };
})();
