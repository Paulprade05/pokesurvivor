/* ============ props3d.js — los modelos 3D de los objetos de la partida (para ultra3d.js) ============
 * Pedido del dueño (13-11-2026): «haz que las rocas, las setas, los cofres, grietas y más elementos de la partida también
 * sean en 3D nítido». Aquí están las piezas (geometrías y materiales) de lo que sobresale del mapa: árboles (y, según el
 * bioma, cristales, árboles secos o agujas de basalto), torres de poder, manantiales, setas explosivas, la
 * flora suelta (setas que brillan y cristales) y el portal de la grieta. ultra3d.js los dibuja con instancing
 * (una malla por modelo y su contorno: 2 llamadas de dibujo por modelo a la vista, con cualquier número de objetos).
 * Es sólo dibujo: ni choques ni reparto cambian (world.js manda).
 *
 * Estilo (como la aldea, village3d.js): formas lisas, texturas suaves pintadas una vez (corteza, hojas, piedra del bioma;
 * G.Village3D.paint), luz de cielo y suelo, sombras y un contorno del tono oscuro del mapa («casco invertido»).
 *
 * Ejes del juego: x al este, y al sur, z arriba. Las piezas se hacen con las de three.js (Y arriba) y se pasan (como las
 * rocas de ultra3d.js). Con la cámara del juego (lo alto sube en la pantalla igual que lo del sur baja), lo redondo se ve
 * alargado: los modelos van aplastados de fondo (DEPTH), como las rocas.
 *
 * Atributos de cada vértice: color (tono de la pieza), flex (cuánto se mece con el viento: 0 en el pie, 1 en lo alto) y
 * glow (cuánto brilla solo, del color de la pieza). Un solo material por bioma (atlas de texturas) para todos.
 */
G.Props3D = (() => {
  const DEPTH = 0.62;                // fondo (y del juego) respecto al ancho
  const ORB = ['#ff5f6d', '#5fd4ff', '#ff8ad8', '#ffd23f'];
  let T = null, mob = false, kit = null, stexF = null, uni = null;
  const kits = new Map();            // bi -> { mat, hullMat, fadeMat, fadeHull, geos: Map(key -> { g, hg, w, h, cast }) }

  function H(x, y, s) {
    let h = Math.imul(x | 0, 374761393) ^ Math.imul(y | 0, 668265263) ^ Math.imul(s | 0, 2246822519);
    h = Math.imul(h ^ (h >>> 13), 1274126177);
    h ^= h >>> 16;
    return (h >>> 0) / 4294967296;
  }
  const arr = c => Array.isArray(c) ? c : [c];
  const hexRgb = h => { const n = parseInt(String(h).slice(1, 7), 16); return [(n >> 16 & 255) / 255, (n >> 8 & 255) / 255, (n & 255) / 255]; };
  const lin = c => c.map(v => Math.pow(v, 2.2));            // (los colores de vértice van en lineal, como la luz)
  const shadeH = (h, k) => kit ? kit.shade(h, k) : h;

  /** Prepara el módulo (ultra3d.js, al arrancar three.js). stex: textura suave; u: uniformes compartidos (uTime). */
  function init(three, isMob, stex, u) { T = three; mob = isMob; stexF = stex; uni = u; kit = G.Village3D && G.Village3D.paint; }

  // ---------------- texturas (atlas por bioma) ----------------
  /*
   * 256×256 (móvil 128): corteza | hojas / piedra | sombrero de seta (arriba) y blanco (abajo, para lo que va de un color).
   */
  const REG = { bark: [0, 0, 0.5], leaf: [0.5, 0, 0.5], stone: [0, 0.5, 0.5], cap: [0.5, 0.5, 0.25], white: [0.5, 0.75, 0.25] };
  function atlas(B, pal) { const it = atlasSteps(B, pal); let r; while (!(r = it.next()).done); return r.value; }
  /** (tirones, 20-11-2026) El atlas en 4 pasos (corteza, hojas, piedra, setas: ~20 ms cada uno en el PC), para prepararlo
   *  repartido en el túnel de la grieta (prepare). Mismo resultado que de una vez. */
  function* atlasSteps(B, pal) {
    const S = mob ? 128 : 256, h = S / 2, cv = document.createElement('canvas');
    cv.width = cv.height = S;
    const g = cv.getContext('2d');
    if (!g) return null;
    const trunk = arr(B.trunk), leaf = arr(B.leaf), rock = pal && pal.rock ? pal.rock : arr(B.rock || '#8a8a8a');
    const r4 = a => a.length >= 4 ? a.slice(0, 4) : kit ? kit.ramp(a[a.length > 1 ? 1 : 0]) : [a[0], a[0], a[0], a[0]];
    g.fillStyle = '#ffffff'; g.fillRect(0, 0, S, S);
    if (kit) {
      // (1.5, bloque J) Cada textura a trozos (softG: cede cada ~2 ms). De una vez eran 15-33 ms cada una: tirones en la absorción.
      const b = yield* kit.softG(h, h, kit.barkPx(h, r4(trunk.length > 1 ? [shadeH(trunk[0], -0.2), trunk[0], trunk[1], shadeH(trunk[1], 0.2)] : trunk), 9));
      const f = yield* kit.softG(h, h, kit.foliagePx(h, r4(leaf.length > 1 ? leaf : kit.ramp(leaf[0])), 23));
      const st = yield* kit.softG(h, h, (x, y) => {
        const n = kit.pn(x, y, h / 4, 41, h), d = kit.pn(x, y, h / 12, 43, h);
        return kit.tone(r4(rock), 0.2 + n * 0.7 + (d - 0.5) * 0.45);
      });
      const cap = yield* kit.softG(h, h / 2, (x, y) => {
        // Sombrero rojo de seta con lunares blancos suaves (las setas explosivas).
        const t = y / (h / 2);
        let c = kit.tone(['#5a1410', '#a8281c', '#e04a2e', '#ff8a5e'], 0.9 - t * 0.7 + (kit.pn(x, y, 10, 71, h) - 0.5) * 0.2);
        const cw = h / 6, cx = Math.floor(x / cw), cy = Math.floor(y / (h / 8)), hh = H(cx, cy, 72);
        if (hh > 0.4) {
          const px = cx * cw + cw * (0.3 + H(cx, cy, 73) * 0.4), py = cy * h / 8 + h / 16, rr = cw * 0.22;
          c = kit.mixc(c, [255, 248, 236], (1 - kit.sstep(rr - 0.8, rr + 0.8, Math.hypot(x - px, y - py))) * 0.95);
        }
        return c;
      });
      yield;
      g.drawImage(b, 0, 0); g.drawImage(f, h, 0); g.drawImage(st, 0, h); g.drawImage(cap, h, h);
      for (const c of [b, f, st, cap]) G.U.freeCanvas(c);
    } else {
      g.fillStyle = trunk[0]; g.fillRect(0, 0, h, h);
      g.fillStyle = leaf[Math.min(1, leaf.length - 1)]; g.fillRect(h, 0, h, h);
      g.fillStyle = rock[1] || rock[0]; g.fillRect(0, h, h, h);
      g.fillStyle = '#c8321e'; g.fillRect(h, h, h, h / 2);
    }
    g.fillStyle = '#ffffff'; g.fillRect(h, h * 1.5, h, h / 2);
    return stexF(cv);
  }

  /*
   * El material de todo (Lambert con el atlas y el tono de cada vértice) con dos añadidos en el shader:
   *  - viento: lo alto se mece (fase según el sitio de cada objeto: instanceMatrix), tanto como diga flex;
   *  - brillo propio: glow × el color de la pieza (cristales, setas que brillan, orbes, agua del manantial).
   * El contorno (MeshBasic, caras de dentro) se mece igual.
   */
  function shaderOf(m, glow) {
    m.onBeforeCompile = sh => {
      sh.uniforms.uTime = uni.time;
      sh.vertexShader = 'uniform float uTime;\nattribute float flex;\nattribute float glow;\nvarying float vGlow;\n' + sh.vertexShader.replace('#include <begin_vertex>', [
        '#include <begin_vertex>',
        'vGlow = glow;',
        '#ifdef USE_INSTANCING',
        '  float ph = instanceMatrix[3].x * 0.013 + instanceMatrix[3].y * 0.021;',
        '  transformed.x += (sin(uTime * 1.1 + ph) * 0.9 + sin(uTime * 2.7 + ph * 3.0) * 0.25) * flex * 2.6;',
        '  transformed.y += cos(uTime * 0.8 + ph * 1.7) * flex * 0.9;',
        '#endif'].join('\n'));
      if (glow) sh.fragmentShader = 'varying float vGlow;\n' + sh.fragmentShader.replace('#include <emissivemap_fragment>',
        '#include <emissivemap_fragment>\n  totalEmissiveRadiance += diffuseColor.rgb * vGlow * 1.6;');
      else sh.fragmentShader = 'varying float vGlow;\n' + sh.fragmentShader;
    };
    m.customProgramCacheKey = () => 'p3d' + (glow ? 1 : 0);
    return m;
  }

  function kitOf(bi) {
    let k = kits.get(bi);
    if (k) return k;
    const B = G.Tiles.BIOMES[bi], pal = G.Tileset.pal(bi);
    if (!B) return null;
    // (Si se estaba preparando en el túnel, se acaba ese.)
    const it = pend.get(bi);
    pend.delete(bi);
    let map;
    if (it) { let r; while (!(r = it.next()).done); map = r.value; } else map = atlas(B, pal);
    return makeKit(bi, B, pal, map);
  }
  /**
   * (tirones, 20-11-2026) Prepara el kit del bioma bi un paso cada vez (rift.js, en el túnel de la grieta): true cuando está.
   * Espera a la paleta del tileset (con ella se pinta el atlas: si no, saldría con otros tonos que el de siempre).
   */
  const pend = new Map();
  // (1.5, bloque J) until: sigue dando pasos (cortos, ver atlasSteps) hasta esa hora; sin él, uno.
  function prepare(bi, until = 0) {
    if (kits.has(bi) || !T) return true;
    const B = G.Tiles.BIOMES[bi], pal = G.Tileset.pal(bi);
    if (!B) return true;
    if (!pal) return false;
    let it = pend.get(bi);
    if (!it) pend.set(bi, it = atlasSteps(B, pal));
    let r = it.next();
    while (!r.done && performance.now() < until) r = it.next();
    if (!r.done) return false;
    pend.delete(bi);
    makeKit(bi, B, pal, r.value);
    return true;
  }
  function makeKit(bi, B, pal, map) {
    let k;
    const mat = shaderOf(new T.MeshLambertMaterial({ map, vertexColors: true, side: T.FrontSide, shadowSide: T.DoubleSide }), true);
    const edge = pal && pal.edge ? pal.edge : '#141010';
    const hullMat = shaderOf(new T.MeshBasicMaterial({ color: edge, side: T.BackSide }), false);
    // (Si tu Pokémon queda detrás de un árbol, ese árbol se transparenta un poco: como el Ultra 2D.)
    const fadeMat = shaderOf(mat.clone(), true); fadeMat.transparent = true; fadeMat.opacity = 0.5; fadeMat.depthWrite = false;
    const fadeHull = shaderOf(hullMat.clone(), false); fadeHull.transparent = true; fadeHull.opacity = 0.35; fadeHull.depthWrite = false;
    k = { bi, B, pal, mat, hullMat, fadeMat, fadeHull, geos: new Map(), edge };
    kits.set(bi, k);
    return k;
  }

  // ---------------- piezas ----------------
  const Mx = () => new T.Matrix4();
  /** Coloca una pieza (three.js, Y arriba): at = { x, y, z, sx, sy, sz, rx, ry, rz }. reg: trozo del atlas; col: tono. */
  function part(g, at, reg, col, o = {}) {
    const q = g.index ? g.toNonIndexed() : g;
    if (q !== g) g.dispose();
    const e = new T.Euler(at.rx || 0, at.ry || 0, at.rz || 0);
    const m = Mx().compose(new T.Vector3(at.x || 0, at.y || 0, at.z || 0), new T.Quaternion().setFromEuler(e),
      new T.Vector3(at.sx || at.s || 1, at.sy || at.s || 1, at.sz || at.s || 1));
    q.applyMatrix4(m);
    const n = q.attributes.position.count, uv = q.attributes.uv, [u0, v0, vh] = REG[reg || 'white'], mg = 4 / 256;
    // (uk / vk: la textura repetida menos o más en la pieza; sin ellos, de 0 a 1 justo, sin dar la vuelta en el borde.)
    const fu = (x, k) => k ? Math.min(0.999, x * k) : x;
    if (uv) for (let i = 0; i < n; i++) uv.setXY(i, u0 + mg + fu(uv.getX(i), o.uk) * (0.5 - 2 * mg), 1 - (v0 + mg + (1 - fu(uv.getY(i), o.vk)) * (vh - 2 * mg)));
    else { const a = new Float32Array(n * 2); for (let i = 0; i < n; i++) { a[i * 2] = 0.75; a[i * 2 + 1] = 0.1; } q.setAttribute('uv', new T.BufferAttribute(a, 2)); }
    const c = lin(hexRgb(col || '#ffffff')), cols = new Float32Array(n * 3), fl = new Float32Array(n), gl = new Float32Array(n);
    const p = q.attributes.position, nr = q.attributes.normal;
    // (up: las normales, inclinadas hacia arriba. La hierba y las hojas finas se ven con la luz del cielo y no negras.)
    if (o.up) for (let i = 0; i < n; i++) {
      const x = nr.getX(i) * (1 - o.up), y = nr.getY(i) * (1 - o.up) + o.up, z = nr.getZ(i) * (1 - o.up), l = Math.hypot(x, y, z) || 1;
      nr.setXYZ(i, x / l, y / l, z / l);
    }
    for (let i = 0; i < n; i++) {
      // Tono: algo más oscuro al pie de cada pieza (oclusión suave), salvo lo que brilla.
      const y = p.getY(i), k = o.ao === false ? 1 : 0.72 + 0.28 * Math.min(1, Math.max(0, y / (o.aoH || 40)));
      cols[i * 3] = c[0] * k; cols[i * 3 + 1] = c[1] * k; cols[i * 3 + 2] = c[2] * k;
      fl[i] = o.flex ? o.flex * Math.max(0, (y - (o.fy || 6)) / (o.fh || 50)) : 0;
      gl[i] = o.glow || 0;
      // (Edificios 3D) fill: luz de relleno, brillo propio en lo que mira de lado (no arriba): la fachada no queda negra.
      if (o.fill) gl[i] = Math.max(gl[i], o.fill * (1 - Math.max(0, nr.getY(i))));
    }
    // (Muros de rocas) moss: lo que mira arriba, del color del musgo; lava: el pie, de lava que brilla.
    if (o.moss) for (let i = 0; i < n; i++) {
      const t = Math.min(1, Math.max(0, (nr.getY(i) - 0.42) / 0.3));
      for (let j = 0; j < 3; j++) cols[i * 3 + j] += (o.moss[j] - cols[i * 3 + j]) * t * 0.85;
    }
    if (o.lava) for (let i = 0; i < n; i++) {
      const t = Math.max(0, 1 - p.getY(i) / 7);
      if (t <= 0) continue;
      for (let j = 0; j < 3; j++) cols[i * 3 + j] += (o.lava[j] - cols[i * 3 + j]) * t;
      gl[i] = Math.max(gl[i], t * 0.9);
    }
    q.setAttribute('color', new T.BufferAttribute(cols, 3));
    q.setAttribute('flex', new T.BufferAttribute(fl, 1));
    q.setAttribute('glow', new T.BufferAttribute(gl, 1));
    return q;
  }
  /** Junta piezas (no indexadas, con los mismos atributos) en una sola geometría, en los ejes del juego y aplastada de fondo. */
  function merge(list, depth = DEPTH) {
    const keys = ['position', 'normal', 'uv', 'color', 'flex', 'glow'], out = {};
    for (const k of keys) out[k] = [];
    for (const g of list) {
      for (const k of keys) out[k].push(g.attributes[k].array);
      g.dispose();
    }
    const geo = new T.BufferGeometry(), size = { position: 3, normal: 3, uv: 2, color: 3, flex: 1, glow: 1 };
    for (const k of keys) {
      const n = out[k].reduce((a, b) => a + b.length, 0), a = new Float32Array(n);
      let o = 0;
      for (const b of out[k]) { a.set(b, o); o += b.length; }
      geo.setAttribute(k, new T.BufferAttribute(a, size[k]));
    }
    // (X, Y, Z) de three.js → (X, Z·fondo, Y) del juego; las normales, con la inversa del aplastado.
    const p = geo.attributes.position, nr = geo.attributes.normal;
    for (let i = 0; i < p.count; i++) {
      const y = p.getY(i), z = p.getZ(i);
      p.setXYZ(i, p.getX(i), z * depth, y);
      const nx = nr.getX(i), ny = nr.getY(i), nz = nr.getZ(i) / depth, l = Math.hypot(nx, ny, nz) || 1;
      nr.setXYZ(i, nx / l, nz / l, ny / l);
    }
    geo.computeBoundingBox();
    return geo;
  }
  /** El contorno: la misma forma hinchada un poco por sus normales. */
  function hullOf(g, d) {
    const h = g.clone(), p = h.attributes.position, n = h.attributes.normal;
    for (let i = 0; i < p.count; i++) p.setXYZ(i, p.getX(i) + n.getX(i) * d, p.getY(i) + n.getY(i) * d * DEPTH, p.getZ(i) + n.getZ(i) * d);
    return h;
  }

  const seg = (pc, mobile) => mob ? mobile : pc;
  const CY = (rt, rb, h, n) => new T.CylinderGeometry(rt, rb, h, n, 1, false);
  const CO = (r, h, n) => new T.ConeGeometry(r, h, n, 1, false);
  const BL = (r, q) => new T.IcosahedronGeometry(r, q);
  const SP = (r, w, hh) => new T.SphereGeometry(r, w, hh);
  const HEMI = (r, w, hh) => new T.SphereGeometry(r, w, hh, 0, Math.PI * 2, 0, Math.PI / 2);

  /*
   * Cada modelo: piezas → { g (geometría), hg (contorno o null), w (medio ancho), h (alto), cast (da sombra) }.
   * (Medidas de mundo: una casilla mide 48. Los pies del objeto en su casilla, en el origen.)
   */
  const MODELS = {
    // Árbol de hojas (2 formas): tronco corto y copa de matas redondas que se mecen.
    tree0: k => {
      const q = seg(1, 0);
      // (Las texturas del atlas ya van del tono del bioma: el color de la pieza, blanco o casi.)
      return [part(CY(3.6, 5.4, 22, seg(8, 5)), { y: 11 }, 'bark', '#ffffff', { vk: 0.5 }),
        part(BL(19, q), { y: 40 }, 'leaf', '#ffffff', { flex: 1, aoH: 60 }),
        part(BL(14, q), { x: -13, y: 33, z: 5 }, 'leaf', '#e8e8e8', { flex: 0.9, aoH: 60 }),
        part(BL(14, q), { x: 13, y: 35, z: -3 }, 'leaf', '#f2f2f2', { flex: 0.9, aoH: 60 }),
        part(BL(12, q), { x: 2, y: 53, z: -2 }, 'leaf', '#ffffff', { flex: 1.1, aoH: 60 })];
    },
    tree1: k => {
      const n = seg(12, 7);
      return [part(CY(3.2, 5, 20, seg(8, 5)), { y: 10 }, 'bark', '#ffffff', { vk: 0.5 }),
        part(CO(22, 26, n), { y: 26 }, 'leaf', '#e4e4e4', { flex: 0.8, aoH: 70 }),
        part(CO(17, 24, n), { y: 40, ry: 0.6 }, 'leaf', '#f2f2f2', { flex: 1, aoH: 70 }),
        part(CO(11, 20, n), { y: 54, ry: 1.2 }, 'leaf', '#ffffff', { flex: 1.2, aoH: 70 })];
    },
    // Árbol seco: tronco torcido y ramas desnudas (arenas de fuego, veneno, tierra, roca, fantasma, siniestro).
    dead: k => {
      const t = '#ffffff', t2 = '#d8d8d8', n = seg(7, 5);
      return [part(CY(3, 5.6, 34, n), { y: 17, rz: 0.06 }, 'bark', t, { vk: 0.6, flex: 0.15 }),
        part(CY(1.4, 2.6, 18, n), { x: -8, y: 34, rz: 0.75 }, 'bark', t2, { flex: 0.5 }),
        part(CY(1.2, 2.4, 16, n), { x: 8, y: 38, rz: -0.8, ry: 0.4 }, 'bark', t2, { flex: 0.5 }),
        part(CY(1, 2, 14, n), { x: 1, y: 42, z: -4, rx: -0.5 }, 'bark', t, { flex: 0.6 }),
        part(CY(0.8, 1.4, 9, n), { x: -14, y: 42, rz: 0.2 }, 'bark', t2, { flex: 0.7 })];
    },
    // Cristales (cuevas y arenas de agua, eléctrico, hielo, psíquico, dragón, acero): prismas con punta que brillan algo.
    crystal: k => {
      const L = arr(k.B.leaf), c0 = L[0], c1 = L[Math.min(1, L.length - 1)], c2 = L[Math.min(2, L.length - 1)], r = arr(k.B.rock || '#7a7a8a');
      const out = [part(new T.DodecahedronGeometry(13, 0), { y: 2, sy: 0.45 }, 'stone', '#ffffff', { aoH: 10 })];
      const S = [[0, 0, 0, 7, 34, 0, 0], [-10, 2, 3, 5, 22, 0.35, 0.2], [10, 1, -2, 5.4, 26, -0.3, -0.15], [4, 0, 7, 4, 16, -0.15, 0.45], [-5, 0, -7, 3.6, 15, 0.2, -0.4]];
      S.forEach(([x, y, z, rr, h, rz, rx], i) => {
        const col = [c0, c1, c2, c1, c0][i];
        out.push(part(CY(rr, rr * 1.05, h, 6), { x, y: y + h / 2, z, rz, rx }, 'white', col, { glow: 0.28, aoH: h }));
        const tip = h * 0.32, dx = -Math.sin(rz) * (h / 2 + tip / 2), dy = Math.cos(rz) * (h / 2 + tip / 2);
        out.push(part(CO(rr * 1.05, tip, 6), { x: x + dx, y: y + h / 2 + dy, z: z + Math.sin(rx) * (h / 2 + tip / 2), rz, rx }, 'white', shadeH(col, 0.25), { glow: 0.4, ao: false }));
      });
      return out;
    },
    // Agujas de basalto (volcán): prismas oscuros con una grieta de lava que brilla al pie.
    basalt: k => {
      const t = arr(k.B.trunk), r = (k.pal && k.pal.rock) || ['#5a514c', '#776c66', '#968a83'];
      const out = [];
      [[0, 0, 7.5, 44], [-10, 3, 5.5, 30], [10, -2, 6, 34], [3, 7, 4.5, 20]].forEach(([x, z, rr, h], i) => {
        out.push(part(CY(rr * 0.85, rr, h, 6), { x, y: h / 2, z, ry: i * 0.5 }, 'stone', i % 2 ? '#f0f0f0' : '#d0d0d0', { aoH: h, vk: 0.5 }));
        out.push(part(CY(rr * 0.6, rr * 0.85, 3, 6), { x, y: h + 1.5, z, ry: i * 0.5 }, 'stone', '#e0e0e0', { ao: false }));
      });
      out.push(part(new T.TorusGeometry(12, 1.6, 4, seg(16, 10)), { y: 0.8, rx: Math.PI / 2, sy: 1 }, 'white', '#ff7a2a', { glow: 1, ao: false }));
      return out;
    },
    // Torre de poder: escalones, columna de piedra con runas del color de su poder, capitel y el orbe que brilla.
    altar0: k => altar(k, 0, false), altar1: k => altar(k, 1, false), altar2: k => altar(k, 2, false), altar3: k => altar(k, 3, false),
    altarU: k => altar(k, 0, true),
    // Manantial: aro de piedras y el agua que brilla un poco (seco: sin agua).
    spring: k => spring(k, false), springD: k => spring(k, true),
    // Setas explosivas (trampa): tres setas rojas con lunares.
    boom: () => {
      const out = [];
      [[0, 0, 1], [-11, 4, 0.7], [10, 5, 0.62]].forEach(([x, z, s], i) => {
        out.push(part(CY(2.6 * s, 3.4 * s, 12 * s, seg(8, 5)), { x, y: 6 * s, z }, 'white', '#f0e6d2', { aoH: 12 }));
        out.push(part(HEMI(9 * s, seg(14, 8), seg(6, 3)), { x, y: 11 * s, z, sy: 0.75 }, 'cap', '#ffffff', { ao: false }));
      });
      return out;
    },
    // (Templos 3D, 27-11-2026) Encuentros del mapa (systems/encounters.js): templo, santuario de reto, santuario maldito
    // y las piedras con runa del borde de su zona. U: ya usado (apagado).
    temple: k => temple(k, false), templeU: k => temple(k, true),
    shrine: k => shrine(k, false), shrineU: k => shrine(k, true),
    curse: k => curse(k, false), curseU: k => curse(k, true),
    // (1.5, bloque D) Decoración de los Pokémon de encuentro: nido de Chansey, carro de Kecleon y terminal de Porygon.
    nest: () => nest(), cart: () => cart(), terminal: () => terminal(),
    zst_t: k => zstone('#ffc23a'), zst_c: k => zstone('#ff5a3a'), zst_k: k => zstone('#b56cff'), zst_u: k => zstone(null),
    wall0: k => wallPile(k, 0), wall1: k => wallPile(k, 1), wall2: k => wallPile(k, 2), wall3: k => wallPile(k, 3),
    wallI0: k => wallInner(k, 0), wallI1: k => wallInner(k, 1),
    // Flora suelta: seta que brilla y cristal pequeño.
    fshroom: k => {
      const fl = arr(k.B.flowers || '#8fe3ff'), out = [];
      [[0, 0, 1, 0], [-7, 3, 0.65, 1], [6, 4, 0.55, 2]].forEach(([x, z, s, i]) => {
        const c = fl[i % fl.length];
        out.push(part(CY(1.6 * s, 2.2 * s, 11 * s, seg(7, 5)), { x, y: 5.5 * s, z }, 'white', '#e8e4f0', { aoH: 11, glow: 0.1 }));
        out.push(part(HEMI(6.5 * s, seg(12, 7), seg(5, 3)), { x, y: 10 * s, z, sy: 0.6 }, 'white', c, { glow: 0.9, ao: false }));
      });
      return out;
    },
    fcrystal: k => {
      const L = arr(k.B.leaf), out = [];
      [[0, 0, 4, 18, 0], [-5, 2, 2.8, 11, 0.4], [5, 1, 3, 13, -0.35]].forEach(([x, z, rr, h, rz], i) => {
        const col = L[i % L.length];
        out.push(part(CY(rr, rr, h, 6), { x, y: h / 2, z, rz }, 'white', col, { glow: 0.35, aoH: h }));
        out.push(part(CO(rr, h * 0.35, 6), { x: x - Math.sin(rz) * h * 0.66, y: h + h * 0.17 - (1 - Math.cos(rz)) * h, z, rz }, 'white', shadeH(col, 0.3), { glow: 0.5, ao: false }));
      });
      return out;
    }
  };
  function altar(k, eff, used) {
    const col = used ? '#6b7380' : ORB[eff], out = [];
    out.push(part(new T.BoxGeometry(34, 4, 30), { y: 2 }, 'stone', '#c8c8c8', { aoH: 8 }));
    out.push(part(new T.BoxGeometry(26, 4, 24), { y: 6 }, 'stone', '#e2e2e2', { aoH: 8 }));
    out.push(part(CY(7, 8.5, 32, seg(8, 6)), { y: 24 }, 'stone', '#ffffff', { aoH: 40, vk: 0.5 }));
    // Runas: un aro fino que brilla del color de su poder.
    for (const y of [16, 26]) out.push(part(CY(8.4, 8.4, 1.6, seg(8, 6)), { y }, 'white', col, { glow: used ? 0 : 0.8, ao: false }));
    out.push(part(CY(12, 9, 4, seg(10, 6)), { y: 42 }, 'stone', '#f0f0f0', { ao: false }));
    for (const sx of [-1, 1]) out.push(part(CO(2.2, 9, 5), { x: sx * 8.5, y: 48, rz: -sx * 0.35 }, 'stone', '#dcdcdc', { ao: false }));
    out.push(part(SP(6.4, seg(16, 8), seg(12, 6)), { y: 51 }, 'white', col, { glow: used ? 0 : 1.1, ao: false }));
    return out;
  }
  /*
   * (Templos 3D, 27-11-2026, el dueño: «los templos y santuarios quiero que sean en 3d y abarquen una zona más grande»)
   * (Edificios 3D, 28-11-2026, el dueño: «mejora los diseños de los nuevos edificios en 3d ya que se ven raros un poco»;
   *  eligió «3D fiel al pixel art», menhires bajos y gordos, y apagados grises sin brillo.)
   * El mismo diseño que su pixel art (tools/pxl/encuentros.px.js, maldicion.px.js), en 3D liso y nítido:
   *  - piedra de colores fijos (la del pixel art, no la del mapa, que la dejaba parda y sucia) y caras planas (low-poly: cada
   *    cara con su tono, como los tres tonos del pixel art);
   *  - luz de relleno en lo que mira de lado (FILL): la luz viene del norte y la fachada, que es lo que se ve, quedaba negra;
   *  - tejados de pagoda curvos (lathe de 4 lados), farol de piedra con sus ventanas encendidas, estela con el ojo y las
   *    etiquetas de papel; lo que brilla (frasco, fuego, llama fantasma, runas) con brillo propio;
   *  - apagado (U): el mismo edificio en piedra gris, sin brillo, fuego ni llama.
   * Delante es +z (el sur, hacia la cámara).
   */
  const BX = (w, h, d) => new T.BoxGeometry(w, h, d);
  /** Caras planas (cada cara, su tono): sin índices y con las normales de cada triángulo. */
  const flat = g => { const q = g.index ? g.toNonIndexed() : g; if (q !== g) g.dispose(); q.computeVertexNormals(); return q; };
  /** Tejado de pagoda: lathe de n lados con los faldones curvos (cóncavos) y el alero que se levanta. r0 arriba, r1 alero. */
  function pagoda(r0, r1, h, n = 4) {
    const pts = [new T.Vector2(0.01, h), new T.Vector2(r0, h)];
    for (let i = 1; i <= 6; i++) { const t = i / 6; pts.push(new T.Vector2(r0 + (r1 - r0) * t, h * (1 - Math.pow(t, 0.62)) + (t > 0.8 ? (t - 0.8) * h * 0.35 : 0))); }
    pts.push(new T.Vector2(r1 * 0.96, -h * 0.06));
    // (De abajo arriba: con el perfil al revés las caras miran adentro y se ve el contorno negro.)
    return flat(new T.LatheGeometry(pts.reverse(), n, Math.PI / n));
  }
  // Piedra (la del pixel art, más clara: la textura del mapa ya no la oscurece) y la del maldito; apagada, gris.
  const STONE = { a: '#7e7890', s: '#a29cb6', S: '#bfb9d0', W: '#d8d3e4' };
  const STONE_K = { a: '#5c536e', s: '#7a7090', S: '#9a90b0', W: '#bab0cc' };
  const STONE_U = { a: '#6e6c72', s: '#8a888e', S: '#a4a2a8', W: '#b8b6bc' };
  const ROOF = ['#1f5a4a', '#2f8a6a', '#5cc89a'], ROOF_U = ['#3e4644', '#566060', '#748080'];
  // Luz de relleno: brillo propio sólo en lo que mira de lado (la fachada); lo de arriba ya lo ilumina el sol.
  const FILL = { fill: 0.2, ao: false };
  function temple(k, used) {
    const out = [], q = seg(10, 6), g = used ? 0 : 1, P = used ? STONE_U : STONE, R = used ? ROOF_U : ROOF;
    const vit = used ? '#8a8890' : '#ff8ab4', vitL = used ? '#a6a4aa' : '#ffd0e2';
    const st = (geo, at, c, o) => out.push(part(flat(geo), at, 'white', c, { ...FILL, ...o }));
    // Plataforma (losa clara arriba, cara de delante) y tres escalones, cada uno más bajo y más ancho.
    st(BX(104, 9, 80), { y: 4.5 }, P.S);
    st(BX(100, 1.6, 76), { y: 9.8 }, P.W);
    [[52, 2, 48], [44, 5, 44], [36, 8, 40]].forEach(([w, y, z]) => st(BX(w, 3, 8), { y: y - 1.5, z }, P.S));
    // Suelo de dentro, en penumbra.
    st(BX(80, 1, 58), { y: 10.8 }, P.a);
    // Columnas cuadradas (cuatro) con su pie y su capitel.
    for (const sx of [-1, 1]) for (const sz of [-1, 1]) {
      st(BX(8, 40, 8), { x: sx * 40, y: 31, z: sz * 27 }, P.S);
      st(BX(12, 3, 12), { x: sx * 40, y: 12.5, z: sz * 27 }, P.W);
      st(BX(11, 3, 11), { x: sx * 40, y: 50.5, z: sz * 27 }, P.W);
    }
    // Altar y el frasco de vitamina que flota sobre él: cuerpo, etiqueta, hombro, cuello y tapón.
    st(BX(26, 14, 18), { y: 18, z: 6 }, P.S);
    st(BX(28, 2, 20), { y: 26, z: 6 }, P.W);
    out.push(part(CY(7, 7, 13, q), { y: 37, z: 8 }, 'white', vit, { glow: 1.1 * g, ao: false }));
    out.push(part(CY(7.3, 7.3, 4, q), { y: 36, z: 8 }, 'white', used ? '#9a96a0' : '#ffffff', { glow: 0.6 * g, ao: false }));
    out.push(part(CY(3.4, 7, 4, q), { y: 45.5, z: 8 }, 'white', vitL, { glow: 0.9 * g, ao: false }));
    out.push(part(CY(3.6, 3.6, 4, q), { y: 49.5, z: 8 }, 'white', used ? '#8a8690' : '#ffffff', { glow: 0.5 * g, ao: false }));
    // Viga y tejado de abajo (pagoda de 4 lados, alero más oscuro y las puntas levantadas).
    st(BX(92, 5, 66), { y: 54.5 }, P.s);
    st(BX(92, 1.4, 66), { y: 57.4 }, P.W);
    out.push(part(pagoda(30, 62, 15), { y: 58, sz: 0.8 }, 'white', R[1], { ao: false }));
    // Piso de arriba: muro con su ventana que brilla y su tejado.
    st(BX(38, 12, 26), { y: 79 }, P.S);
    out.push(part(BX(11, 7, 27), { y: 79 }, 'white', vit, { glow: 0.9 * g, ao: false }));
    out.push(part(pagoda(10, 38, 15), { y: 85, sz: 0.8 }, 'white', R[1], { ao: false }));
    // Puntas de los aleros (las esquinas, levantadas) y el remate: vástago y la bola rosa.
    for (const [r, y] of [[43.5, 60.5], [27, 87.5]]) for (const sx of [-1, 1]) for (const sz of [-1, 1])
      out.push(part(CO(2.8, 8, 4), { x: sx * r, y, z: sz * r * 0.8, rz: -sx * 0.7, rx: sz * 0.7 }, 'white', R[2], { ao: false }));
    st(CY(1.8, 1.8, 8, 6), { y: 103 }, P.S);
    out.push(part(SP(4.4, q, seg(8, 5)), { y: 109.5 }, 'white', vit, { glow: 1 * g, ao: false }));
    return out;
  }
  function shrine(k, used) {
    const out = [], g = used ? 0 : 1, P = used ? STONE_U : STONE, n = 6;
    const fire = used ? '#4a4450' : '#ffa020', fireL = used ? '#5a5460' : '#fff0a0', rope = used ? '#7a7276' : '#d84a34';
    const st = (geo, at, c, o) => out.push(part(flat(geo), at, 'white', c, { ...FILL, ...o }));
    // Base de dos pisos (seis lados, como el sombrero).
    st(CY(30, 32, 7, n), { y: 3.5 }, P.S);
    st(CY(22, 24, 6, n), { y: 10 }, P.S);
    // Columna (ocho lados) con la cuerda roja de los retos, sus borlas y el emblema de brasa delante.
    st(CY(7, 8, 30, 8), { y: 28 }, P.S);
    out.push(part(flat(CY(8.6, 8.6, 2.8, 8)), { y: 34 }, 'white', rope, { ao: false }));
    for (const sx of [-1, 1]) out.push(part(flat(BX(1.6, 7, 1.6)), { x: sx * 6.5, y: 29, z: 6.4 }, 'white', rope, { ao: false }));
    out.push(part(BX(5, 5, 2), { y: 24, z: 7.6 }, 'white', fire, { glow: 0.9 * g, ao: false }));
    // Piso del medio y la caja del fuego: piedra con las ventanas (delante, la grande con su barra de piedra) encendidas.
    st(CY(19, 20, 5, n), { y: 45.5 }, P.W);
    st(BX(26, 20, 22), { y: 58 }, P.S);
    out.push(part(BX(16, 12, 23), { y: 58 }, 'white', fire, { glow: 1.1 * g, ao: false }));
    out.push(part(BX(27, 12, 12), { y: 58 }, 'white', fire, { glow: 1.1 * g, ao: false }));
    out.push(part(BX(8, 6, 23.4), { y: 58 }, 'white', fireL, { glow: 1.3 * g, ao: false }));
    st(BX(2.4, 13, 24), { y: 58 }, P.s);
    // Sombrero: seis lados, curvo y con el alero levantado; la bola de la punta y la llama.
    out.push(part(pagoda(6, 27, 15, n), { y: 68 }, 'white', P.S, { ...FILL }));
    st(CY(26, 26, 1.6, n), { y: 67.4 }, P.a);
    st(SP(4.2, seg(8, 6), seg(6, 4)), { y: 85 }, P.W);
    if (!used) {
      out.push(part(CO(6, 15, 6), { y: 95.5 }, 'white', '#ff7a1a', { glow: 1.2, ao: false }));
      out.push(part(CO(3.2, 9, 6), { y: 93, z: 1 }, 'white', '#fff0a0', { glow: 1.4, ao: false }));
    }
    return out;
  }
  function curse(k, used) {
    const out = [], g = used ? 0 : 1, P = used ? STONE_U : STONE_K;
    const ghost = used ? '#5a5464' : '#9a4ae0', ghostL = used ? '#6a6474' : '#d8a8ff';
    const st = (geo, at, c, o) => out.push(part(flat(geo), at, 'white', c, { ...FILL, ...o }));
    // Base de dos pisos.
    st(BX(62, 9, 42), { y: 4.5 }, P.S);
    st(BX(42, 8, 30), { y: 13 }, P.S);
    st(BX(44, 1.2, 32), { y: 17.4 }, P.W);
    // Estela algo torcida, con su losa de remate.
    st(BX(22, 58, 14), { y: 47, rz: 0.035 }, P.S);
    st(BX(30, 5, 20), { y: 78.5, rz: 0.035 }, P.W);
    // Grieta (raja oscura que asoma por delante).
    for (const [x, y, r] of [[1, 70, 0.3], [-1, 64, -0.4], [0.5, 58, 0.25]]) out.push(part(BX(1.4, 6, 14.6), { x, y, rz: r }, 'white', P.a, { ao: false }));
    // Ojo grabado que brilla (cuenca oscura, el ojo y la pupila).
    out.push(part(BX(14, 8, 14.4), { y: 44 }, 'white', P.a, { ao: false }));
    out.push(part(SP(6.5, seg(12, 8), seg(6, 4)), { y: 44, z: 6.6, sy: 0.45, sz: 0.25 }, 'white', ghost, { glow: 1.3 * g, ao: false }));
    out.push(part(SP(2.2, seg(8, 6), seg(5, 4)), { y: 44, z: 8.1, sz: 0.4 }, 'white', used ? '#4a4452' : '#ffffff', { glow: 1.2 * g, ao: false }));
    // Cuerda y las dos etiquetas de papel con su sello.
    out.push(part(flat(BX(25, 2.6, 15)), { y: 68 }, 'white', used ? '#7a7276' : '#d84a34', { ao: false }));
    for (const sx of [-1, 1]) {
      out.push(part(flat(BX(5.5, 14, 1)), { x: sx * 13.5, y: 60, z: 8, rz: sx * 0.1 }, 'white', used ? '#9a988e' : '#f0e8cc', { fill: 0.4, ao: false }));
      out.push(part(BX(2.2, 2.2, 1.2), { x: sx * 13.8, y: 60, z: 8.3 }, 'white', used ? '#6a6466' : '#d84a34', { ao: false }));
    }
    // Piedras rotas al lado.
    out.push(part(flat(new T.DodecahedronGeometry(6.5, 0)), { x: -34, y: 3, z: 14, sy: 0.6 }, 'white', P.s, { ...FILL }));
    out.push(part(flat(new T.DodecahedronGeometry(5, 0)), { x: 33, y: 2.4, z: 16, sy: 0.6, ry: 1 }, 'white', P.s, { ...FILL }));
    if (!used) {
      // Llama fantasma: dos lenguas que se separan arriba y la luz de dentro.
      out.push(part(CO(7, 20, seg(8, 6)), { x: -3, y: 93, rz: 0.22 }, 'white', ghost, { glow: 1.2, ao: false }));
      out.push(part(CO(6, 17, seg(8, 6)), { x: 3.5, y: 92, rz: -0.25 }, 'white', ghost, { glow: 1.2, ao: false }));
      out.push(part(CO(5, 12, seg(8, 6)), { y: 89, z: 2 }, 'white', ghostL, { glow: 1.5, ao: false }));
    }
    return out;
  }
  /** Piedra del borde de la zona: menhir bajo y gordo, con la runa que brilla en la cara de delante (col; null: apagada). */
  const ZST = { a: '#7e7890', S: '#c4bfd2', W: '#dedae8' };
  function zstone(col) {
    const P = col ? ZST : { a: '#66646c', S: '#9a989e', W: '#b2b0b6' }, rc = col || '#86848a';
    return [part(flat(CY(6.5, 9, 15, 6)), { y: 7.5, ry: 0.3, rz: 0.06 }, 'white', P.S, { ...FILL }),
      part(flat(CO(6.5, 5, 6)), { y: 17.4, ry: 0.3, rz: 0.06, x: -0.6 }, 'white', P.W, { ...FILL }),
      // La runa: un rombo que asoma por delante (con raya debajo parecía una lápida).
      part(BX(5, 5, 2), { y: 9.5, z: 7.6, rz: Math.PI / 4 }, 'white', rc, { glow: col ? 1.2 : 0, ao: false }),
      part(flat(new T.DodecahedronGeometry(3.4, 0)), { x: 10, y: 1.4, z: 4, sy: 0.6 }, 'white', P.a, { ...FILL })];
  }
  /*
   * (1.5, bloque D, 02-12-2026) Decoración de los Pokémon de encuentro (systems/encounters.js decorOf), fiel a su pixel art
   * (tools/pxl/marcas.px.js): mismos colores, caras planas y luz de relleno, como los templos. Sólo dibujo.
   */
  const WOOD = { b: '#4a2a14', B: '#7a4a22', C: '#a8743a', D: '#d6a45a' };
  /** Nido de ramas con tres huevos (Chansey). */
  function nest() {
    const out = [], st = (geo, at, c, o) => out.push(part(flat(geo), at, 'white', c, { ...FILL, ...o }));
    st(CY(19, 15, 7, seg(10, 7)), { y: 3.5 }, WOOD.B);
    out.push(part(new T.TorusGeometry(17, 4.6, seg(5, 4), seg(12, 8)), { y: 7, rx: Math.PI / 2 }, 'white', WOOD.C, { ...FILL }));
    st(CY(13, 13, 1, seg(10, 7)), { y: 7.2 }, WOOD.b);
    [[-6, 9, 2, 0, false], [6, 8.6, -1, 0.5, true], [0, 10.4, -6, 1, false]].forEach(([x, y, z, ry, spot]) => {
      out.push(part(SP(4.6, seg(10, 7), seg(8, 5)), { x, y, z, sy: 1.32, ry }, 'white', '#fff6ec', { fill: 0.5, ao: false }));
      if (spot) out.push(part(SP(1.4, 6, 4), { x: x + 1.5, y: y + 1, z: z + 4.4 }, 'white', '#ff9ab8', { ao: false }));
    });
    for (const [x, z, rz, ry] of [[-18, 4, 0.9, 0.2], [17, -2, -0.8, -0.4], [4, 15, 0.5, 1.4]])
      out.push(part(flat(CY(0.9, 1.2, 12, 4)), { x, y: 7, z, rz, ry }, 'white', WOOD.D, { ao: false }));
    return out;
  }
  /** Carro de Kecleon: caja de tablas sobre cuatro ruedas, toldo de rayas en cuatro postes, cajas de fruta, un saco y la vara. */
  function cart() {
    const out = [], st = (geo, at, c, o) => out.push(part(flat(geo), at, 'white', c, { ...FILL, ...o }));
    // Caja del carro: frente de tablas con juntas oscuras, borde de arriba claro y el letrero de la moneda.
    st(BX(74, 18, 36), { y: 27 }, WOOD.B);
    st(BX(76, 3, 38), { y: 37.5 }, WOOD.D);
    for (const y of [22, 29]) st(BX(74.4, 1.2, 36.4), { y }, WOOD.b);
    for (const x of [-22, 0, 22]) st(BX(1.6, 18, 36.4), { x, y: 27 }, WOOD.b);
    st(BX(14, 10, 1.4), { x: -9, y: 28, z: 18.4 }, WOOD.D);
    out.push(part(CY(3, 3, 1, 8), { x: -9, y: 28, z: 19.3, rx: Math.PI / 2 }, 'white', '#ffc85a', { glow: 0.5, ao: false }));
    // Ruedas: aro de hierro, madera, radios y el cubo.
    for (const x of [-26, 26]) for (const z of [-19, 19]) {
      out.push(part(flat(CY(13, 13, 3.4, seg(12, 8))), { x, y: 13, z, rx: Math.PI / 2 }, 'white', '#3e3846', { fill: 0.15, ao: false }));
      out.push(part(flat(CY(10.6, 10.6, 3.8, seg(12, 8))), { x, y: 13, z, rx: Math.PI / 2 }, 'white', WOOD.b, { ao: false }));
      for (const r of [0, 1.05, 2.1]) out.push(part(BX(1.8, 20, 4), { x, y: 13, z, rz: r }, 'white', WOOD.C, { ...FILL }));
      out.push(part(flat(CY(2.8, 2.8, 4.6, 6)), { x, y: 13, z, rx: Math.PI / 2 }, 'white', WOOD.D, { ao: false }));
    }
    // La vara, a la derecha.
    st(BX(20, 3, 4), { x: 46, y: 22, z: 8 }, WOOD.C);
    // Cajas de fruta encima y el saco.
    [[-22, 15, 14, '#e88a2a'], [-3, 18, 16, '#e0483c'], [16, 14, 12, '#ffc85a']].forEach(([x, w, h, fr], i) => {
      st(BX(w, h, 16), { x, y: 39 + h / 2, z: i === 1 ? -4 : 2 }, WOOD.C);
      st(BX(w + 0.4, 1.4, 16.4), { x, y: 39 + h * 0.55, z: i === 1 ? -4 : 2 }, WOOD.B);
      for (let j = 0; j < 3; j++) out.push(part(SP(3.2, seg(8, 6), seg(6, 4)), { x: x - w / 3 + j * w / 3, y: 39 + h + 2, z: (i === 1 ? -4 : 2) + (j % 2 ? 2 : -2) }, 'white', fr, { fill: 0.25, ao: false }));
      out.push(part(SP(2.2, 6, 4), { x: x + w / 4, y: 39 + h + 4, z: i === 1 ? -4 : 2, sy: 0.5 }, 'white', '#3a9a42', { ao: false }));
    });
    out.push(part(SP(8, seg(10, 7), seg(8, 5)), { x: 31, y: 46, z: 4, sy: 1.15 }, 'white', '#b89c6c', { fill: 0.25, ao: false }));
    out.push(part(flat(CY(2.4, 4, 4, 6)), { x: 31, y: 55, z: 4 }, 'white', '#8a7250', { ao: false }));
    // Postes y toldo de rayas rojas y blancas (cae hacia delante) con su faldón de picos.
    for (const x of [-34, 34]) for (const z of [-15, 15]) st(BX(3, 44, 3), { x, y: 58, z }, WOOD.C);
    const N = 8, W = 84 / N;
    for (let i = 0; i < N; i++) {
      const x = -42 + W * (i + 0.5), red = i % 2 === 0;
      out.push(part(flat(BX(W + 0.2, 2.6, 46)), { x, y: 82, z: 1, rx: 0.32 }, 'white', red ? '#e0483c' : '#f6eee2', { fill: 0.3, ao: false }));
      out.push(part(flat(BX(W + 0.2, 7, 1.6)), { x, y: 74.5, z: 23.6 }, 'white', red ? '#a82c26' : '#c9bcac', { fill: 0.3, ao: false }));
      out.push(part(flat(CO(W / 2, 4, 4)), { x, y: 69, z: 23.6, rz: Math.PI, ry: Math.PI / 4 }, 'white', red ? '#a82c26' : '#c9bcac', { fill: 0.3, ao: false }));
    }
    return out;
  }
  /** Terminal de Porygon: base con teclado, monitor con la pantalla que brilla y sus líneas, luces rosa y azul y la antena. */
  function terminal() {
    const out = [], st = (geo, at, c, o) => out.push(part(flat(geo), at, 'white', c, { ...FILL, ...o }));
    const CS = { c: '#2c3446', s: '#4a5a76', S: '#7488a8', T: '#aebcd4' };
    st(BX(48, 18, 32), { y: 9 }, CS.s);
    st(BX(48.4, 2, 32.4), { y: 18 }, CS.T);
    st(BX(38, 2, 14), { y: 19.4, z: 7 }, CS.c);
    for (let i = 0; i < 9; i++) out.push(part(BX(2.6, 1.2, 2.6), { x: -16 + i * 4, y: 20.6, z: 4 + (i % 2) * 5 }, 'white', CS.S, { ao: false }));
    out.push(part(BX(3, 3, 1), { x: -18, y: 9, z: 16.2 }, 'white', '#ff7aa0', { glow: 1.2, ao: false }));
    out.push(part(BX(3, 3, 1), { x: -13, y: 9, z: 16.2 }, 'white', '#6aaaff', { glow: 1.2, ao: false }));
    st(BX(10, 8, 8), { y: 22, z: -6 }, CS.s);
    // Monitor y pantalla.
    st(BX(46, 34, 24), { y: 43, z: -6 }, CS.s);
    st(BX(46.4, 2, 24.4), { y: 59.4, z: -6 }, CS.T);
    st(BX(3, 34, 24.2), { x: -21.6, y: 43, z: -6 }, CS.S);
    out.push(part(BX(34, 24, 1), { y: 44, z: 6.2 }, 'white', '#0e5866', { glow: 0.7, ao: false }));
    for (const [y, w] of [[52, 18], [48, 12], [44, 22], [40, 8], [36, 16]]) out.push(part(BX(w, 1.6, 0.6), { x: -14 + w / 2, y, z: 6.9 }, 'white', '#28b8cc', { glow: 1.2, ao: false }));
    out.push(part(BX(2, 2, 0.6), { x: -14, y: 54.4, z: 6.9 }, 'white', '#a8fff4', { glow: 1.5, ao: false }));
    for (const [x, c] of [[-12, '#ff7aa0'], [-8, '#6aaaff'], [-4, '#ffe05a']]) out.push(part(BX(2, 2, 0.8), { x, y: 29.6, z: 6.4 }, 'white', c, { glow: 1.3, ao: false }));
    // Antena con su luz.
    st(CY(0.8, 0.8, 10, 5), { x: 14, y: 65, z: -6 }, CS.S);
    out.push(part(SP(2, 8, 6), { x: 14, y: 71, z: -6 }, 'white', '#ff7aa0', { glow: 1.4, ao: false }));
    return out;
  }
  function spring(k, dry) {
    const out = [], n = seg(14, 9);
    for (let i = 0; i < n; i++) {
      const a = i / n * Math.PI * 2, s = 0.85 + H(i, 3, 61) * 0.3;
      out.push(part(new T.DodecahedronGeometry(5.2 * s, 0), { x: Math.cos(a) * 20, y: 2.4, z: Math.sin(a) * 20, sy: 0.6, ry: a }, 'stone', i % 2 ? '#e8e8e8' : '#c4c4c4', { ao: false }));
    }
    out.push(part(CY(19, 19, 1.2, seg(24, 12)), { y: 1.2 }, 'white', dry ? '#2f5f68' : '#3ec8d8', { glow: dry ? 0 : 0.55, ao: false }));
    return out;
  }

  /*
   * (14-11-2026, el dueño: «los muros que sean trozos de roca amontonados») Un montón de rocas para una casilla de pared:
   * una roca grande y 2-3 más pequeñas hacia los bordes (sobresalen un poco: con las de al lado, el muro se ve seguido).
   * Rocas lisas (esfera con ruido suave, vértices juntados: sombreado continuo), con la piedra del bioma; en los de hierba,
   * con musgo encima; en las cuevas, algún cristal; en el volcán, el pie con lava que brilla. 4 formas por bioma.
   */
  function n3(x, y, z, sd) {
    const x0 = Math.floor(x), y0 = Math.floor(y), z0 = Math.floor(z), fx = x - x0, fy = y - y0, fz = z - z0;
    const u = fx * fx * (3 - 2 * fx), v = fy * fy * (3 - 2 * fy), w = fz * fz * (3 - 2 * fz);
    const h = (a, b, c) => H(x0 + a + (z0 + c) * 131, y0 + b, sd);
    const l = (a, b, t) => a + (b - a) * t;
    return l(l(l(h(0, 0, 0), h(1, 0, 0), u), l(h(0, 1, 0), h(1, 1, 0), u), v), l(l(h(0, 0, 1), h(1, 0, 1), u), l(h(0, 1, 1), h(1, 1, 1), u), v), w);
  }
  /** Una roca lisa de radio 1 (indexada, con las normales suaves), con la base algo plana. */
  function boulder(sd) {
    const src = new T.IcosahedronGeometry(1, 1), p = src.attributes.position, map = new Map(), pos = [], idx = [];
    for (let i = 0; i < p.count; i++) {
      const x = p.getX(i), y = p.getY(i), z = p.getZ(i), key = Math.round(x * 1e4) + ',' + Math.round(y * 1e4) + ',' + Math.round(z * 1e4);
      let j = map.get(key);
      if (j === undefined) {
        j = pos.length / 3; map.set(key, j);
        const r = 0.78 + 0.34 * n3(x * 1.6 + sd, y * 1.6, z * 1.6, 93) + 0.12 * n3(x * 4, y * 4, z * 4 + sd, 94);
        pos.push(x * r, Math.max(-0.35, y * r), z * r);
      }
      idx.push(j);
    }
    src.dispose();
    const g = new T.BufferGeometry();
    g.setAttribute('position', new T.Float32BufferAttribute(pos, 3));
    // (uv: de la posición, para la textura de piedra; se repite poco.)
    const uv = []; for (let i = 0; i < pos.length; i += 3) uv.push(0.5 + (pos[i] + pos[i + 2] * 0.4) * 0.3, 0.5 + pos[i + 1] * 0.3);
    g.setAttribute('uv', new T.Float32BufferAttribute(uv, 2));
    g.setIndex(idx);
    g.computeVertexNormals();
    return g;
  }
  /** (Las casillas de dentro de un muro, rodeadas de pared: se ven sólo por arriba) Dos rocas anchas, sin sombra. */
  /** El tono de las rocas de los muros: el de la pared del bioma (o de la arena), aclarado (la textura de piedra lo oscurece). */
  function wallTint(B) {
    const c = B.wallTop ? arr(B.wallTop)[1] || arr(B.wallTop)[0] : B.wall || '#8a7f6a';
    return shadeH(c, 0.55);
  }
  function wallInner(k, v) {
    const B = k.B, gd = B.ground, gr = arr(B.grass || '#3a9a42');
    const moss = gd === 'grass' || gd === 'wood' ? lin(hexRgb(gr[gr.length - 1] || '#82d266')).map(c => Math.min(1, c * 1.15)) : null;
    const o = { aoH: 30, moss }, out = [], tint = wallTint(B);
    [[(H(v, 1, 83) - 0.5) * 10, (H(v, 2, 83) - 0.5) * 10, 24, 24 + H(v, 3, 83) * 6], [(H(v, 4, 83) - 0.5) * 30, (H(v, 5, 83) - 0.5) * 30, 15, 18 + H(v, 6, 83) * 6]]
      .forEach(([x, z, r, h], i) => out.push(part(boulder(v * 5 + i + 40), { x, y: h * 0.3, z, sx: r, sy: h * 0.55, sz: r, ry: H(v, 7 + i, 83) * 6.28 }, 'stone', i ? shadeH(tint, -0.06) : tint, o)));
    return out;
  }
  function wallPile(k, v) {
    const B = k.B, gd = B.ground, out = [];
    const gr = arr(B.grass || '#3a9a42'), moss = gd === 'grass' || gd === 'wood' ? lin(hexRgb(gr[gr.length - 1] || '#82d266')).map(c => Math.min(1, c * 1.15)) : null;
    const lava = gd === 'ash' ? lin(hexRgb('#ff7a2a')) : null;
    const o = { aoH: 36, moss, lava }, tint = wallTint(B);
    // [x, z, radio, alto] (z de three.js = y del juego, el fondo). La grande, cerca del centro.
    const R = [[(H(v, 1, 81) - 0.5) * 8, (H(v, 2, 81) - 0.5) * 8, 18 + H(v, 3, 81) * 4, 24 + H(v, 4, 81) * 8]];
    const nS = 3 + (H(v, 5, 81) * 2 | 0);
    for (let i = 0; i < nS; i++) {
      const a = (i / nS + H(v, 6 + i, 81) * 0.3) * Math.PI * 2, d = 13 + H(v, 18 + i, 81) * 4;
      R.push([Math.cos(a) * d, Math.sin(a) * d, 10 + H(v, 10 + i, 81) * 5, 12 + H(v, 14 + i, 81) * 9]);
    }
    R.forEach(([x, z, r, h], i) => {
      out.push(part(boulder(v * 7 + i * 3), { x, y: h * 0.3, z, sx: r, sy: h * 0.55, sz: r * 0.95, ry: H(v, 20 + i, 81) * 6.28 }, 'stone', i ? shadeH(tint, -0.06) : tint, o));
    });
    // (Cuevas: un cristal que asoma entre las rocas en algunas formas.)
    if (B.prop === 'crystal' && gd !== 'ash' && v % 2 === 1) {
      const c = arr(B.leaf)[1] || arr(B.leaf)[0];
      out.push(part(CY(3.6, 3.8, 20, 6), { x: 6, y: 26, z: -4, rz: -0.3, rx: 0.2 }, 'white', c, { glow: 0.35, aoH: 20 }));
      out.push(part(CO(3.8, 8, 6), { x: 9.2, y: 39.5, z: -6, rz: -0.3, rx: 0.2 }, 'white', shadeH(c, 0.3), { glow: 0.5, ao: false }));
    }
    return out;
  }

  /** Alto, medio ancho, si da sombra y grosor del contorno de cada modelo. */
  const META = {
    wall0: [36, 26, true, 1.1], wall1: [36, 26, true, 1.1], wall2: [36, 26, true, 1.1], wall3: [36, 26, true, 1.1],
    wallI0: [32, 28, false, 1.1], wallI1: [32, 28, false, 1.1],
    tree0: [64, 30, true, 1.6], tree1: [66, 24, true, 1.6], dead: [52, 22, true, 1.2], crystal: [46, 20, true, 1.3], basalt: [50, 20, true, 1.3],
    altar0: [58, 18, true, 1.3], altar1: [58, 18, true, 1.3], altar2: [58, 18, true, 1.3], altar3: [58, 18, true, 1.3], altarU: [58, 18, true, 1.3],
    spring: [6, 26, false, 1], springD: [6, 26, false, 1], boom: [18, 18, true, 0.9],
    fshroom: [14, 12, false, 0.8], fcrystal: [22, 10, false, 0.8],
    temple: [116, 52, true, 1.4], templeU: [116, 52, true, 1.4], shrine: [104, 28, true, 1.3], shrineU: [104, 28, true, 1.3],
    curse: [106, 32, true, 1.3], curseU: [106, 32, true, 1.3],
    nest: [18, 24, true, 0.9], cart: [92, 52, true, 1.2], terminal: [74, 26, true, 1.1],
    zst_t: [21, 10, true, 0.9], zst_c: [21, 10, true, 0.9], zst_k: [21, 10, true, 0.9], zst_u: [21, 10, true, 0.9]
  };

  /** La geometría (y su contorno) de un modelo en el bioma bi, o null. */
  function geo(bi, key) {
    const k = kitOf(bi);
    if (!k || !MODELS[key]) return null;
    let o = k.geos.get(key);
    if (o) return o;
    // (Los muros, casi sin aplastar de fondo: llenan su casilla como un bloque y las filas se tocan.)
    const g = merge(MODELS[key](k), key.startsWith('wall') ? 0.95 : DEPTH), [h, w, cast, hd] = META[key];
    // (Las de dentro de un muro, sin contorno: no se ve.)
    o = { g, hg: hd > 0 && !key.startsWith('wallI') ? hullOf(g, hd) : null, w, h, cast, mat: k.mat, hullMat: k.hullMat, fadeMat: k.fadeMat, fadeHull: k.fadeHull };
    k.geos.set(key, o);
    return o;
  }

  /** El modelo de un objeto de world.js en el bioma bi (o null: ese va en 2D). */
  function keyOf(p, bi) {
    switch (p.type) {
      case 'tree': {
        const B = G.Tiles.BIOMES[bi];
        if (!B) return null;
        if (B.ground === 'ash') return 'basalt';
        if (B.prop === 'crystal') return 'crystal';
        if (B.prop === 'dead') return 'dead';
        return p.look % 3 === 1 ? 'tree1' : 'tree0';
      }
      // (La hierba alta, en su pixel art de siempre: es del suelo. El dueño, 13-11-2026: «no me gusta la hierba como se ve».)
      case 'grass': return null;
      case 'altar': return p.used ? 'altarU' : 'altar' + (p.kind & 3);
      case 'spring': return p.charge < 0.15 ? 'springD' : 'spring';
      case 'trap': return p.kind === 2 ? 'boom' : null;
      default: return null;
    }
  }
  /** La flora de ambient.js (fila de flora.png) que va en 3D: 4 seta que brilla, 5 cristal (el helecho, como la hierba, en 2D). */
  const FLORA = { 4: 'fshroom', 5: 'fcrystal' };

  /** Suelta todo menos el bioma (o los biomas) keep (al perder el contexto: gone, sin dispose: ya no existe en la GPU). */
  function free(gone = false, keep = -1) {
    const ks = Array.isArray(keep) ? keep : [keep];
    for (const bi of [...pend.keys()]) if (gone || !ks.includes(bi)) pend.delete(bi);
    for (const [bi, k] of [...kits]) {
      if (ks.includes(bi)) continue;
      if (!gone) {
        for (const o of k.geos.values()) { o.g.dispose(); if (o.hg) o.hg.dispose(); }
        if (k.mat.map) k.mat.map.dispose();
        for (const m of [k.mat, k.hullMat, k.fadeMat, k.fadeHull]) m.dispose();
      }
      kits.delete(bi);
    }
  }

  /*
   * El portal de la grieta: un desgarro de pie (de cara a la cámara) con un remolino violeta que gira y brilla (shader
   * propio: sin luz, se suma algo de blanco en el centro) y un aro de esquirlas de cristal oscuro que brillan algo.
   * Un objeto suelto (sólo hay uno): { obj, h, r, set(t, k) } (t: segundos; k: 0..1 lo abierto que está).
   */
  function portal(bi) {
    const k = kitOf(bi);
    if (!k) return null;
    const out = [], n = seg(11, 8);
    for (let i = 0; i < n; i++) {
      const a = i / n * Math.PI * 2, rr = 1 + (H(i, 1, 91) - 0.5) * 0.25, len = 12 + H(i, 2, 91) * 12;
      // Esquirla: cono de 4 lados que apunta hacia fuera del borde del remolino (en el plano de pie x–y de three.js).
      out.push(part(CO(3.4, len, 4), { x: Math.cos(a) * 33 * rr, y: 58 + Math.sin(a) * 52 * rr, z: (H(i, 3, 91) - 0.5) * 6, rz: a - Math.PI / 2 }, 'white', i % 2 ? '#5a32a0' : '#8048d8', { glow: 0.55, ao: false }));
    }
    const g = merge(out, 0.8), obj = new T.Group(), sh = new T.Mesh(g, k.mat);
    // El remolino: un óvalo de pie (x, z del juego), mirando al sur (a la cámara).
    const S = seg(40, 24), pos = [0, 0, 58], uv = [0.5, 0.5], idx = [];
    for (let i = 0; i <= S; i++) { const a = i / S * Math.PI * 2; pos.push(Math.cos(a) * 32, 0, 58 + Math.sin(a) * 51); uv.push(0.5 + Math.cos(a) * 0.5, 0.5 + Math.sin(a) * 0.5); }
    for (let i = 1; i <= S; i++) idx.push(0, i + 1, i);
    const dg = new T.BufferGeometry();
    dg.setAttribute('position', new T.Float32BufferAttribute(pos, 3));
    dg.setAttribute('uv', new T.Float32BufferAttribute(uv, 2));
    dg.setIndex(idx);
    const u = { uTime: uni.time, uK: { value: 1 } };
    const dm = new T.ShaderMaterial({
      uniforms: u, transparent: true, depthWrite: false, side: T.DoubleSide,
      vertexShader: 'varying vec2 vUv; void main() { vUv = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }',
      fragmentShader: ['uniform float uTime; uniform float uK; varying vec2 vUv;',
        'void main() {',
        '  vec2 p = vUv * 2.0 - 1.0; float r = length(p); if (r > 1.0) discard;',
        '  float a = atan(p.y, p.x);',
        '  float sw = sin(a * 3.0 - r * 11.0 + uTime * 3.2) * 0.5 + 0.5, sw2 = sin(a * 5.0 + r * 7.0 - uTime * 2.1) * 0.5 + 0.5;',
        '  vec3 c = mix(vec3(0.42, 0.16, 0.82), vec3(0.86, 0.66, 1.0), sw * (1.0 - r * 0.5));',
        '  c = mix(c, vec3(1.0, 0.94, 1.0), sw2 * pow(1.0 - r, 1.5) * 0.7) + vec3(1.0, 0.95, 1.0) * pow(1.0 - r, 5.0);',
        '  c += vec3(0.7, 0.45, 1.0) * smoothstep(0.75, 0.97, r);',          // (el borde, encendido)
        '  gl_FragColor = vec4(c, smoothstep(1.0, 0.9, r) * uK);',
        '}'].join('\n')
    });
    const disk = new T.Mesh(dg, dm);
    disk.renderOrder = 1;
    obj.add(sh, disk);
    return {
      obj, h: 118, r: 46,
      set(t, kk) { u.uK.value = kk; const s = 0.3 + 0.7 * kk; obj.scale.set(s, 1, s); obj.updateMatrixWorld(true); },
      dispose() { g.dispose(); dg.dispose(); dm.dispose(); }
    };
  }

  return { init, geo, keyOf, portal, FLORA, free, ORB, prepare, get DEPTH() { return DEPTH; } };
})();
